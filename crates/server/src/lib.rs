//! Escova 15 online server.
//!
//! One process, one central [`State`] behind a mutex. Connection tasks parse client
//! messages and call into the state; a timer task drives clocks, bots and matchmaking every
//! `cfg.tick`; a flush task writes changed accounts to the store every `cfg.flush_interval`
//! and once more on shutdown.
#![forbid(unsafe_code)]

pub mod arena;
pub mod auth;
pub mod bots;
pub mod config;
pub mod friends;
pub mod game;
pub mod invite;
pub mod lan;
pub mod leaderboard;
pub mod listener;
pub mod lobby;
pub mod proxy;
pub mod rematch;
pub mod state;
pub mod store;
pub mod web;
pub mod ws;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

pub use config::Config;
pub use state::State;
use store::Store;

/// Everything the tasks share.
pub struct Shared {
    pub cfg: Arc<Config>,
    state: Mutex<State>,
    store: Store,
    flush_lock: tokio::sync::Mutex<()>,
}

impl Shared {
    /// Locks the central state. A panic while locked must not take the server down, so a
    /// poisoned lock is recovered.
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Writes the accounts changed since the last flush. Returns how many were written.
    pub async fn flush(&self) -> Result<usize, String> {
        let _one_at_a_time = self.flush_lock.lock().await;
        // the accounts deleted go first: a name they had may have been taken since
        let doomed: Vec<String> = self.lock().doomed.iter().cloned().collect();
        let deleted = doomed.len();
        if deleted > 0 {
            self.store.delete(doomed.clone()).await?;
            if !self.store.wants_full_snapshot() {
                self.lock().doomed.retain(|t| !doomed.contains(t));
            }
        }
        let (rows, tokens) = {
            let mut st = self.lock();
            // (a full snapshot is what takes a deleted account out of the file)
            if st.dirty.is_empty() && st.doomed.is_empty() {
                return Ok(deleted);
            }
            let tokens: Vec<String> = st.dirty.drain().collect();
            let rows: Vec<store::Row> = if self.store.wants_full_snapshot() {
                st.accounts
                    .iter()
                    .map(|(t, a)| (t.clone(), a.clone()))
                    .collect()
            } else {
                tokens
                    .iter()
                    .filter_map(|t| st.accounts.get(t).map(|a| (t.clone(), a.clone())))
                    .collect()
            };
            (rows, tokens)
        };
        // Until the store confirms the save, the accounts stay owed: on an error, and also if
        // this future is dropped half-way (a cancelled task), they go back to `dirty`.
        let mut owed = Owed { shared: self, tokens };
        match self.store.save(rows).await {
            Ok(()) => {
                self.lock().doomed.retain(|t| !doomed.contains(t));
                Ok(std::mem::take(&mut owed.tokens).len() + deleted)
            }
            Err(e) => Err(e),
        }
    }
}

/// Accounts taken out of `dirty` for a save that has not been confirmed yet.
struct Owed<'a> {
    shared: &'a Shared,
    tokens: Vec<String>,
}

impl Drop for Owed<'_> {
    fn drop(&mut self) {
        if !self.tokens.is_empty() {
            self.shared.lock().dirty.extend(self.tokens.drain(..));
        }
    }
}

/// A running server.
pub struct Server {
    addr: SocketAddr,
    shared: Arc<Shared>,
    stop: Option<oneshot::Sender<()>>,
    serve: JoinHandle<()>,
    background: Vec<JoinHandle<()>>,
}

/// Opens the store, loads every account, binds the port and starts serving.
pub async fn start(mut cfg: Config) -> Result<Server, String> {
    let started = Instant::now();
    // the queues seat exactly 2 (ranked), 4 (duo) and 3 (trio) players
    cfg.ranked_cfg = escova_core::engine::MatchConfig {
        players: 2,
        ..cfg.ranked_cfg
    }
    .sanitized();
    cfg.duo_cfg = escova_core::engine::MatchConfig {
        players: 4,
        ..cfg.duo_cfg
    }
    .sanitized();
    cfg.trio_cfg = escova_core::engine::MatchConfig {
        players: 3,
        ..cfg.trio_cfg
    }
    .sanitized();
    cfg.arena_cfg = escova_core::engine::MatchConfig {
        players: 2,
        ..cfg.arena_cfg
    }
    .sanitized();
    let store = Store::open(&cfg).await?;
    let rows = store.load().await?;
    let loaded = rows.len();
    let where_ = store.describe();
    if matches!(store, Store::File(_)) && cfg.database_url.is_none() {
        tracing::warn!(
            "no DATABASE_URL: using a local JSON file, which does not survive restarts on Render"
        );
    }
    let cfg = Arc::new(cfg);
    let state = State::new(cfg.clone(), rows);
    let shared = Arc::new(Shared {
        cfg: cfg.clone(),
        state: Mutex::new(state),
        store,
        flush_lock: tokio::sync::Mutex::new(()),
    });

    let listener = TcpListener::bind((cfg.bind, cfg.port))
        .await
        .map_err(|e| format!("cannot bind {}:{}: {e}", cfg.bind, cfg.port))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let (stop, stopped) = oneshot::channel::<()>();
    let app = web::router(shared.clone()).into_make_service_with_connect_info::<listener::Peer>();
    // (no Nagle delay, a cap on connections, and none kept that has nothing to say)
    let listener = listener::Guarded::new(listener, &cfg);
    let serve = tokio::spawn(async move {
        let graceful = async {
            let _ = stopped.await;
        };
        if let Err(e) = axum::serve(listener, app)
            .with_graceful_shutdown(graceful)
            .await
        {
            tracing::error!("HTTP server error: {e}");
        }
    });

    let ticker = {
        let shared = shared.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(shared.cfg.tick);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                every.tick().await;
                // a bug in one match must not stop the clock of every other: the tick is
                // caught, logged and the next one runs (the lock recovers from the panic)
                let tick = std::panic::AssertUnwindSafe(|| shared.lock().tick(Instant::now()));
                if std::panic::catch_unwind(tick).is_err() {
                    tracing::error!("a server tick panicked; carrying on");
                }
            }
        })
    };
    let flusher = {
        let shared = shared.clone();
        tokio::spawn(async move {
            let period = shared.cfg.flush_interval;
            let mut every = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                match shared.flush().await {
                    Ok(0) => {}
                    Ok(n) => tracing::debug!("saved {n} accounts"),
                    Err(e) => tracing::warn!("saving accounts failed (will retry): {e}"),
                }
            }
        })
    };

    tracing::info!(
        "listening on {addr}; {loaded} accounts loaded from {where_} in {} ms",
        started.elapsed().as_millis()
    );
    Ok(Server {
        addr,
        shared,
        stop: Some(stop),
        serve,
        background: vec![ticker, flusher],
    })
}

impl Server {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// Stops accepting players, closes every connection and saves all pending changes.
    /// Matches in progress are dropped without results.
    pub async fn shutdown(mut self) -> Result<(), String> {
        {
            // let a save under way finish before stopping its task: a store write cut off
            // half-way (a file written by a detached thread) must not race the final save
            let _no_save_running = self.shared.flush_lock.lock().await;
            for t in &self.background {
                t.abort();
            }
        }
        self.shared.lock().begin_shutdown();
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let saved = match tokio::time::timeout(Duration::from_secs(20), self.shared.flush()).await {
            Ok(Ok(n)) => {
                tracing::info!("saved {n} accounts");
                Ok(())
            }
            Ok(Err(e)) => Err(format!("final save failed: {e}")),
            Err(_) => Err("final save timed out".to_string()),
        };
        if tokio::time::timeout(Duration::from_secs(5), &mut self.serve)
            .await
            .is_err()
        {
            self.serve.abort();
        }
        saved
    }
}
