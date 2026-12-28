//! Durable account storage. The in-memory state is the source of truth while the server
//! runs; this module only loads everything at startup and writes changed accounts back.
//!
//! * [`FileStore`]: one JSON file, rewritten atomically (temp file + rename). For local
//!   development; Render's filesystem is ephemeral.
//! * [`PgStore`]: Postgres via `tokio-postgres`, TLS through rustls (ring) with the
//!   Mozilla roots, so hosted providers such as Neon, Supabase or Render work.
//!
//! Cloud saves (the players' progress, compressed by the game) are not kept in memory: they
//! are read and written one at a time, next to the data file (a `cloud` folder with a file
//! per account) or in their own Postgres table.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use escova_core::protocol::{CloudSave, FeedbackKind, PublicProfile};
use serde::{Deserialize, Serialize};

use crate::config::Config;

/// Everything the server keeps about a player. Stored as JSON (the token is the key).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub profile: PublicProfile,
    /// Finished matches of any kind.
    pub games: u32,
    /// Finished ranked matches (the leaderboard lists players with at least one).
    pub ranked_games: u32,
    /// Last login (unix seconds).
    pub last_seen: u64,
    /// The line of the last Arena event played.
    pub arena: crate::arena::ArenaEntry,
    /// User name the account signs in with from a new device, when it has one (lower case,
    /// unique).
    pub login: Option<String>,
    /// The password that goes with it, as an Argon2id PHC string (see `crate::auth`).
    pub pass: Option<String>,
    /// The players this account keeps as friends, by token, in the order they were added (at
    /// most `FRIENDS_MAX`; see `crate::friends`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub friends: Vec<String>,
    /// The humans this account met in online matches lately, the latest first (at most
    /// `RECENT_MAX`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<crate::friends::Recent>,
}

/// A message a player wrote to the developers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feedback {
    /// Unix seconds.
    pub at: u64,
    /// The account that wrote it (its messages go with it), and its name then.
    pub token: String,
    pub name: String,
    pub kind: FeedbackKind,
    pub text: String,
    pub app: String,
    pub platform: String,
    pub lang: String,
}

impl Default for Feedback {
    fn default() -> Self {
        let s = String::new;
        Feedback { at: 0, token: s(), name: s(), kind: FeedbackKind::Idea, text: s(), app: s(), platform: s(), lang: s() }
    }
}

/// Messages kept: past this, the oldest make room.
pub const FEEDBACK_KEPT: usize = 5000;

/// Case-insensitive key that makes names unique.
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

pub type Row = (String, Account);

pub enum Store {
    File(FileStore),
    /// Nothing written anywhere: the accounts live as long as the server (a table on the
    /// local network).
    Memory,
    #[cfg(feature = "postgres")]
    Pg(Box<PgStore>),
}

impl Store {
    /// Opens the store selected by the configuration (Postgres when `database_url` is set).
    pub async fn open(cfg: &Config) -> Result<Store, String> {
        if cfg.lan {
            return Ok(Store::Memory);
        }
        match &cfg.database_url {
            #[cfg(feature = "postgres")]
            Some(url) => Ok(Store::Pg(Box::new(PgStore::connect(url, None).await?))),
            #[cfg(not(feature = "postgres"))]
            Some(_) => Err("this build has no Postgres support (the `postgres` feature)".into()),
            None => Ok(Store::File(FileStore::new(cfg.data_file.clone()))),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Store::File(f) => format!("JSON file {}", f.path.display()),
            Store::Memory => "memory".to_string(),
            #[cfg(feature = "postgres")]
            Store::Pg(_) => "Postgres".to_string(),
        }
    }

    pub async fn load(&self) -> Result<Vec<Row>, String> {
        match self {
            Store::File(f) => f.load().await,
            Store::Memory => Ok(Vec::new()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.load().await,
        }
    }

    /// Whether [`Store::save`] wants every account (file) or only the changed ones.
    pub fn wants_full_snapshot(&self) -> bool {
        matches!(self, Store::File(_))
    }

    pub async fn save(&self, rows: Vec<Row>) -> Result<(), String> {
        match self {
            Store::File(f) => f.save(rows).await,
            Store::Memory => Ok(()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.save(rows).await,
        }
    }

    /// Deletes what is kept beside the accounts for these ones (cloud saves, messages) and,
    /// in a store that takes only changes, the accounts themselves.
    pub async fn delete(&self, tokens: Vec<String>) -> Result<(), String> {
        match self {
            Store::File(f) => f.delete(tokens).await,
            Store::Memory => Ok(()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.delete(tokens).await,
        }
    }

    /// Keeps a player's message to the developers.
    pub async fn feedback_add(&self, f: Feedback) -> Result<(), String> {
        match self {
            Store::File(s) => s.feedback_edit(move |all| all.push(f)).await,
            Store::Memory => Err("no messages kept here".into()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.feedback_add(f).await,
        }
    }

    /// The latest messages, newest first.
    pub async fn feedback_list(&self, max: usize) -> Result<Vec<Feedback>, String> {
        match self {
            Store::File(s) => s.feedback_list(max).await,
            Store::Memory => Ok(Vec::new()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.feedback_list(max).await,
        }
    }

    /// The cloud save of an account (`token` is a valid token).
    pub async fn cloud_get(&self, token: &str) -> Result<Option<CloudSave>, String> {
        match self {
            Store::File(f) => f.cloud_get(token).await,
            Store::Memory => Err("no cloud saves here".into()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.cloud_get(token).await,
        }
    }

    /// Stores `data` as revision `base + 1` if the account's save is still at `base` (0 =
    /// none). Returns the stored save, or Err(the newer one) when another device got there
    /// first.
    pub async fn cloud_put(&self, token: &str, base: u64, data: String, at: u64) -> Result<Result<CloudSave, Option<CloudSave>>, String> {
        match self {
            Store::File(f) => f.cloud_put(token, base, data, at).await,
            Store::Memory => Err("no cloud saves here".into()),
            #[cfg(feature = "postgres")]
            Store::Pg(p) => p.cloud_put(token, base, data, at).await,
        }
    }
}

// ───────────────────────── JSON file ─────────────────────────

#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    accounts: BTreeMap<&'a str, &'a Account>,
}

#[derive(Deserialize)]
struct FileIn {
    #[serde(default)]
    accounts: BTreeMap<String, Account>,
}

pub struct FileStore {
    path: PathBuf,
    /// One cloud write at a time (the revision check and the write go together).
    cloud: tokio::sync::Mutex<()>,
    /// One change to the messages at a time.
    feedback: tokio::sync::Mutex<()>,
}

impl FileStore {
    pub fn new(path: PathBuf) -> FileStore {
        FileStore { path, cloud: tokio::sync::Mutex::new(()), feedback: tokio::sync::Mutex::new(()) }
    }

    fn dir(&self) -> &Path {
        self.path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
    }

    fn feedback_path(&self) -> PathBuf {
        self.dir().join("feedback.json")
    }

    /// Changes the list of messages (oldest first) with `f`.
    async fn feedback_edit(&self, f: impl FnOnce(&mut Vec<Feedback>) + Send + 'static) -> Result<(), String> {
        let _one = self.feedback.lock().await;
        let path = self.feedback_path();
        tokio::task::spawn_blocking(move || {
            let mut all = read_feedback(&path)?;
            let before = all.clone();
            f(&mut all);
            all.drain(..all.len().saturating_sub(FEEDBACK_KEPT));
            if all == before {
                return Ok(());
            }
            let bytes = serde_json::to_vec(&all).map_err(|e| e.to_string())?;
            write_atomic(&path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn feedback_list(&self, max: usize) -> Result<Vec<Feedback>, String> {
        let path = self.feedback_path();
        tokio::task::spawn_blocking(move || Ok(read_feedback(&path)?.into_iter().rev().take(max).collect()))
            .await
            .map_err(|e| e.to_string())?
    }

    async fn delete(&self, tokens: Vec<String>) -> Result<(), String> {
        {
            let _one = self.cloud.lock().await;
            for t in &tokens {
                match std::fs::remove_file(self.cloud_path(t)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("cannot delete a cloud save: {e}")),
                    _ => {}
                }
            }
        }
        self.feedback_edit(move |all| all.retain(|f| !tokens.contains(&f.token))).await
    }

    fn cloud_path(&self, token: &str) -> PathBuf {
        let dir = self.dir();
        // tokens are 32 hex characters (checked at login), safe as file names
        dir.join("cloud").join(format!("{token}.json"))
    }

    async fn cloud_get(&self, token: &str) -> Result<Option<CloudSave>, String> {
        let path = self.cloud_path(token);
        tokio::task::spawn_blocking(move || read_cloud(&path)).await.map_err(|e| e.to_string())?
    }

    async fn cloud_put(&self, token: &str, base: u64, data: String, at: u64) -> Result<Result<CloudSave, Option<CloudSave>>, String> {
        let _one = self.cloud.lock().await;
        let path = self.cloud_path(token);
        tokio::task::spawn_blocking(move || {
            let cur = read_cloud(&path)?;
            if cur.as_ref().map_or(0, |c| c.rev) != base {
                return Ok(Err(cur));
            }
            let save = CloudSave { rev: base + 1, at, data };
            let bytes = serde_json::to_vec(&save).map_err(|e| e.to_string())?;
            write_atomic(&path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            Ok(Ok(save))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn load(&self) -> Result<Vec<Row>, String> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || match std::fs::read(&path) {
            Ok(bytes) => {
                let data: FileIn = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("{} is not a valid data file ({e}); refusing to start so it is not overwritten", path.display()))?;
                Ok(data.accounts.into_iter().collect())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        })
        .await
        .map_err(|e| e.to_string())?
    }

    async fn save(&self, rows: Vec<Row>) -> Result<(), String> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            let out = FileOut {
                version: 1,
                accounts: rows.iter().map(|(t, a)| (t.as_str(), a)).collect(),
            };
            let bytes = serde_json::to_vec(&out).map_err(|e| e.to_string())?;
            write_atomic(&path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

fn read_feedback(path: &Path) -> Result<Vec<Feedback>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn read_cloud(path: &Path) -> Result<Option<CloudSave>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Writes `bytes` to a temporary file next to `path`, syncs it and renames it over `path`.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    #[cfg(unix)]
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        // make the rename itself durable (best effort)
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

// ───────────────────────── Postgres ─────────────────────────

#[cfg(feature = "postgres")]
pub use pg::PgStore;

/// Postgres (the online server's store): left out of a build without the `postgres` feature,
/// such as the game's own table for the local network.
#[cfg(feature = "postgres")]
mod pg {
use std::sync::Arc;
use std::time::Duration;

use escova_core::protocol::CloudSave;
use tokio_postgres::config::{Host, SslMode};
use tokio_postgres::{Client, NoTls};

use super::{Account, FEEDBACK_KEPT, Feedback, Row, name_key};


const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS accounts (
    token TEXT PRIMARY KEY,
    name_key TEXT UNIQUE NOT NULL,
    data JSONB NOT NULL,
    trophies INT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS cloud_saves (
    token TEXT PRIMARY KEY,
    rev BIGINT NOT NULL,
    at BIGINT NOT NULL,
    data TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS feedback (
    id BIGSERIAL PRIMARY KEY,
    token TEXT NOT NULL,
    data TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
)";

/// Rows per upsert statement.
const BATCH: usize = 500;

pub struct PgStore {
    cfg: tokio_postgres::Config,
    tls: bool,
    /// Tests run inside a private schema.
    schema: Option<String>,
    pub(super) client: tokio::sync::Mutex<Option<Client>>,
}

impl PgStore {
    /// Connects, creates the schema and keeps the connection for later flushes.
    /// Retries a few times so a database that is still waking up does not fail the boot.
    pub async fn connect(url: &str, schema: Option<String>) -> Result<PgStore, String> {
        let (cfg, tls) = parse_url(url)?;
        let store = PgStore {
            cfg,
            tls,
            schema,
            client: tokio::sync::Mutex::new(None),
        };
        let mut delay = Duration::from_millis(500);
        let mut attempt = 1;
        loop {
            match store.open_client().await {
                Ok(c) => {
                    *store.client.lock().await = Some(c);
                    tracing::info!(
                        "connected to Postgres ({})",
                        if tls { "TLS" } else { "no TLS" }
                    );
                    return Ok(store);
                }
                Err(e) if attempt < 5 => {
                    tracing::warn!("Postgres connection attempt {attempt} failed: {e}; retrying");
                    tokio::time::sleep(delay).await;
                    delay *= 2;
                    attempt += 1;
                }
                Err(e) => return Err(format!("cannot connect to Postgres: {e}")),
            }
        }
    }

    async fn open_client(&self) -> Result<Client, String> {
        let client = if self.tls {
            let (client, conn) = self.cfg.connect(make_tls()?).await.map_err(|e| chain(&e))?;
            tokio::spawn(async move {
                if let Err(e) = conn.await {
                    tracing::warn!("Postgres connection closed: {}", chain(&e));
                }
            });
            client
        } else {
            let (client, conn) = self.cfg.connect(NoTls).await.map_err(|e| chain(&e))?;
            tokio::spawn(async move {
                if let Err(e) = conn.await {
                    tracing::warn!("Postgres connection closed: {}", chain(&e));
                }
            });
            client
        };
        if let Some(schema) = &self.schema {
            let q = format!(
                "CREATE SCHEMA IF NOT EXISTS \"{schema}\"; SET search_path TO \"{schema}\""
            );
            client.batch_execute(&q).await.map_err(|e| chain(&e))?;
        }
        client.batch_execute(SCHEMA).await.map_err(|e| chain(&e))?;
        Ok(client)
    }

    /// Runs `f` with a live client, reconnecting once if the connection was lost
    /// (hosted databases close idle connections).
    pub(super) async fn with_client<T, F>(&self, f: F) -> Result<T, String>
    where
        F: for<'c> Fn(
            &'c mut Client,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<T, tokio_postgres::Error>> + Send + 'c>,
        >,
    {
        let mut guard = self.client.lock().await;
        for attempt in 0..2 {
            if guard.as_ref().is_none_or(|c| c.is_closed()) {
                *guard = Some(self.open_client().await?);
            }
            let client = guard.as_mut().expect("client");
            match f(client).await {
                Ok(v) => return Ok(v),
                Err(e) if attempt == 0 && (e.is_closed() || client.is_closed()) => {
                    tracing::warn!("Postgres connection lost ({}); reconnecting", chain(&e));
                    *guard = None;
                }
                Err(e) => return Err(chain(&e)),
            }
        }
        Err("Postgres unavailable".into())
    }

    pub(super) async fn load(&self) -> Result<Vec<Row>, String> {
        let rows = self
            .with_client(|c| {
                Box::pin(
                    async move { c.query("SELECT token, data::text FROM accounts", &[]).await },
                )
            })
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let token: String = r.get(0);
            let data: String = r.get(1);
            match serde_json::from_str::<Account>(&data) {
                Ok(a) => out.push((token, a)),
                Err(e) => tracing::warn!("skipping an unreadable account row: {e}"),
            }
        }
        Ok(out)
    }

    pub(super) async fn save(&self, rows: Vec<Row>) -> Result<(), String> {
        if rows.is_empty() {
            return Ok(());
        }
        let tokens: Vec<String> = rows.iter().map(|(t, _)| t.clone()).collect();
        let keys: Vec<String> = rows
            .iter()
            .map(|(_, a)| name_key(&a.profile.name))
            .collect();
        let mut data = Vec::with_capacity(rows.len());
        for (_, a) in &rows {
            data.push(serde_json::to_string(a).map_err(|e| e.to_string())?);
        }
        let trophies: Vec<i32> = rows.iter().map(|(_, a)| a.profile.trophies).collect();
        let (tokens, keys, data, trophies) = (
            Arc::new(tokens),
            Arc::new(keys),
            Arc::new(data),
            Arc::new(trophies),
        );
        self.with_client(move |c| {
            let (tokens, keys, data, trophies) = (tokens.clone(), keys.clone(), data.clone(), trophies.clone());
            Box::pin(async move {
                let tx = c.transaction().await?;
                // Names may move between accounts within one batch (A renames, B takes A's old
                // name). Park the keys of the accounts whose name changes first so the UNIQUE
                // constraint never sees a transient duplicate. '#' never appears in a real name.
                // Only renamed rows are touched: parking every row wrote each account twice.
                tx.execute(
                    "UPDATE accounts AS a SET name_key = '#' || a.token
                     FROM unnest($1::text[], $2::text[]) AS u(t, k)
                     WHERE a.token = u.t AND a.name_key <> u.k",
                    &[&*tokens, &*keys],
                )
                .await?;
                let upsert = tx
                    .prepare(
                        "INSERT INTO accounts (token, name_key, data, trophies, updated_at)
                         SELECT t, k, d::jsonb, tr, now()
                         FROM unnest($1::text[], $2::text[], $3::text[], $4::int4[]) AS u(t, k, d, tr)
                         ON CONFLICT (token) DO UPDATE SET name_key = EXCLUDED.name_key, data = EXCLUDED.data,
                             trophies = EXCLUDED.trophies, updated_at = now()",
                    )
                    .await?;
                for start in (0..tokens.len()).step_by(BATCH) {
                    let end = (start + BATCH).min(tokens.len());
                    let (t, k, d, tr): (&[String], &[String], &[String], &[i32]) =
                        (&tokens[start..end], &keys[start..end], &data[start..end], &trophies[start..end]);
                    tx.execute(&upsert, &[&t, &k, &d, &tr]).await?;
                }
                tx.commit().await
            })
        })
        .await
    }

    pub(super) async fn delete(&self, tokens: Vec<String>) -> Result<(), String> {
        let tokens = Arc::new(tokens);
        self.with_client(move |c| {
            let tokens = tokens.clone();
            Box::pin(async move {
                let tx = c.transaction().await?;
                for q in [
                    "DELETE FROM feedback WHERE token = ANY($1::text[])",
                    "DELETE FROM cloud_saves WHERE token = ANY($1::text[])",
                    "DELETE FROM accounts WHERE token = ANY($1::text[])",
                ] {
                    tx.execute(q, &[&*tokens]).await?;
                }
                tx.commit().await
            })
        })
        .await
    }

    pub(super) async fn feedback_add(&self, f: Feedback) -> Result<(), String> {
        let data = serde_json::to_string(&f).map_err(|e| e.to_string())?;
        let args = Arc::new((f.token, data));
        self.with_client(move |c| {
            let a = args.clone();
            Box::pin(async move {
                c.execute("INSERT INTO feedback (token, data) VALUES ($1, $2)", &[&a.0, &a.1]).await?;
                c.execute(
                    "DELETE FROM feedback WHERE id <= (SELECT max(id) FROM feedback) - $1",
                    &[&(FEEDBACK_KEPT as i64)],
                )
                .await?;
                Ok(())
            })
        })
        .await
    }

    pub(super) async fn feedback_list(&self, max: usize) -> Result<Vec<Feedback>, String> {
        let max = max as i64;
        let rows = self
            .with_client(move |c| Box::pin(async move { c.query("SELECT data FROM feedback ORDER BY id DESC LIMIT $1", &[&max]).await }))
            .await?;
        Ok(rows.iter().filter_map(|r| serde_json::from_str(r.get(0)).ok()).collect())
    }

    pub(super) async fn cloud_get(&self, token: &str) -> Result<Option<CloudSave>, String> {
        let token = Arc::new(token.to_string());
        let row = self
            .with_client(move |c| {
                let token = token.clone();
                Box::pin(async move { c.query_opt("SELECT rev, at, data FROM cloud_saves WHERE token = $1", &[&*token]).await })
            })
            .await?;
        Ok(row.map(|r| CloudSave { rev: r.get::<_, i64>(0) as u64, at: r.get::<_, i64>(1) as u64, data: r.get(2) }))
    }

    pub(super) async fn cloud_put(&self, token: &str, base: u64, data: String, at: u64) -> Result<Result<CloudSave, Option<CloudSave>>, String> {
        let args = Arc::new((token.to_string(), base as i64, data.clone(), at as i64));
        // insert the first revision, or move rev `base` to `base + 1`; nothing when another
        // device wrote in between
        let stored = self
            .with_client(move |c| {
                let a = args.clone();
                Box::pin(async move {
                    let (token, base, data, at) = (&a.0, a.1, &a.2, a.3);
                    if base == 0 {
                        c.execute(
                            "INSERT INTO cloud_saves (token, rev, at, data) VALUES ($1, 1, $2, $3) ON CONFLICT (token) DO NOTHING",
                            &[token, &at, data],
                        )
                        .await
                    } else {
                        c.execute(
                            "UPDATE cloud_saves SET rev = rev + 1, at = $3, data = $4, updated_at = now() WHERE token = $1 AND rev = $2",
                            &[token, &base, &at, data],
                        )
                        .await
                    }
                })
            })
            .await?;
        if stored == 1 {
            Ok(Ok(CloudSave { rev: base + 1, at, data }))
        } else {
            Ok(Err(self.cloud_get(token).await?))
        }
    }

    /// Drops the private schema of a test run.
    #[cfg(test)]
    pub(super) async fn drop_schema(&self) -> Result<(), String> {
        let Some(schema) = self.schema.clone() else {
            return Ok(());
        };
        self.with_client(move |c| {
            let q = format!("DROP SCHEMA IF EXISTS \"{schema}\" CASCADE");
            Box::pin(async move { c.batch_execute(&q).await })
        })
        .await
    }
}

/// An error with all its causes ("error performing TLS handshake: invalid peer certificate: …").
fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut cur = e.source();
    while let Some(s) = cur {
        let msg = s.to_string();
        if !out.ends_with(&msg) {
            out.push_str(": ");
            out.push_str(&msg);
        }
        cur = s.source();
    }
    out
}

/// Parses a Postgres URL and decides whether to use TLS.
///
/// TLS (rustls + Mozilla roots, certificate and host name verified) is used unless
/// `sslmode=disable`, or the URL sets no `sslmode` and the host is local or internal
/// (localhost, a loopback address, a Unix socket, or a single-label host name such as
/// Render's internal `dpg-…-a` hosts). `sslmode=verify-ca` / `verify-full` are accepted
/// and treated as `require` (rustls always verifies the certificate).
pub(super) fn parse_url(url: &str) -> Result<(tokio_postgres::Config, bool), String> {
    let mut url = url.trim().to_string();
    for strict in ["sslmode=verify-full", "sslmode=verify-ca"] {
        url = url.replace(strict, "sslmode=require");
    }
    let explicit_mode = url.contains("sslmode=");
    let mut cfg: tokio_postgres::Config = url
        .parse()
        .map_err(|e| format!("invalid DATABASE_URL: {e}"))?;
    cfg.connect_timeout(Duration::from_secs(10));
    cfg.application_name("escova-server");
    let tls = match cfg.get_ssl_mode() {
        SslMode::Disable => false,
        _ if !explicit_mode && cfg.get_hosts().iter().all(is_internal_host) => {
            cfg.ssl_mode(SslMode::Disable);
            false
        }
        _ => true,
    };
    Ok((cfg, tls))
}

fn is_internal_host(h: &Host) -> bool {
    match h {
        Host::Tcp(name) => {
            let n = name.trim_matches(|c| c == '[' || c == ']');
            n == "localhost"
                || n.parse::<std::net::IpAddr>()
                    .map(|ip| ip.is_loopback())
                    .unwrap_or(false)
                || !n.contains('.') && !n.contains(':')
        }
        #[cfg(unix)]
        Host::Unix(_) => true,
    }
}

fn make_tls() -> Result<tokio_postgres_rustls::MakeRustlsConnect, String> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    // ring is deliberate: it keeps the build free of cmake/aws-lc. rustls deprecates it only
    // because it lacks post-quantum key exchange, which this database link does not need.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(tokio_postgres_rustls::MakeRustlsConnect::new(config))
}

}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(name: &str, trophies: i32) -> Account {
        Account {
            profile: PublicProfile {
                name: name.into(),
                country: "BR".into(),
                trophies,
                since: 1,
                ..Default::default()
            },
            games: 1,
            ranked_games: 1,
            last_seen: 2,
            // friends and the players met are kept by token, whatever their names become
            friends: vec!["d".repeat(32), "e".repeat(32)],
            recent: vec![crate::friends::Recent {
                token: "e".repeat(32),
                at: 3,
                kind: escova_core::protocol::MatchKind::Duo,
                won: true,
                partner: true,
            }],
            ..Default::default()
        }
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn tls_decision() {
        let tls = |u: &str| pg::parse_url(u).unwrap().1;
        assert!(!tls("postgres://u:p@localhost/db"));
        assert!(!tls("postgres://u:p@127.0.0.1:5432/db"));
        assert!(!tls("postgres://u:p@dpg-abc123-a/db"));
        assert!(tls("postgres://u:p@dpg-abc123-a/db?sslmode=require"));
        assert!(!tls(
            "postgres://u:p@ep-cool-1.eu-central-1.aws.neon.tech/db?sslmode=disable"
        ));
        assert!(tls(
            "postgres://u:p@ep-cool-1.eu-central-1.aws.neon.tech/db?sslmode=require&channel_binding=require"
        ));
        assert!(tls("postgresql://u:p@db.abcdef.supabase.co:5432/postgres"));
        assert!(tls(
            "postgres://u:p@dpg-x.oregon-postgres.render.com/db?sslmode=verify-full"
        ));
        assert!(pg::parse_url("not a url").is_err());
    }

    #[tokio::test]
    async fn file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("escova-store-test-{}", std::process::id()));
        let path = dir.join("data.json");
        let store = FileStore::new(path.clone());
        assert!(store.load().await.unwrap().is_empty());
        let rows = vec![
            ("a".repeat(32), account("Ana", 10)),
            ("b".repeat(32), account("Bia", 20)),
        ];
        store.save(rows.clone()).await.unwrap();
        let mut back = store.load().await.unwrap();
        back.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(back, rows);
        assert_eq!((back[0].1.friends.len(), back[0].1.recent.len()), (2, 1));
        // an account stored before friends existed reads with none
        let old = r#"{"version":1,"accounts":{"ffffffffffffffffffffffffffffffff":{"profile":{"name":"Old"}}}}"#;
        std::fs::write(&path, old).unwrap();
        let back = store.load().await.unwrap();
        assert!(back[0].1.friends.is_empty() && back[0].1.recent.is_empty());
        // and one without any keeps its JSON as it was
        let plain = serde_json::to_string(&back[0].1).unwrap();
        assert!(!plain.contains("friends") && !plain.contains("recent"), "{plain}");
        // cloud saves: revisions count up, a stale base loses to the newer save
        let t = "c".repeat(32);
        assert_eq!(store.cloud_get(&t).await.unwrap(), None);
        let one = store.cloud_put(&t, 0, "AAAA".into(), 5).await.unwrap().unwrap();
        assert_eq!((one.rev, one.at), (1, 5));
        let two = store.cloud_put(&t, 1, "BBBB".into(), 6).await.unwrap().unwrap();
        assert_eq!(two.rev, 2);
        let lost = store.cloud_put(&t, 1, "CCCC".into(), 7).await.unwrap().unwrap_err();
        assert_eq!(lost, Some(two.clone()));
        assert_eq!(store.cloud_get(&t).await.unwrap(), Some(two));
        // messages come back newest first, and go with their account, like its cloud save
        let msg = |t: &str, text: &str| Feedback { token: t.into(), text: text.into(), ..Feedback::default() };
        store.feedback_edit({ let m = msg(&t, "one"); move |all| all.push(m) }).await.unwrap();
        store.feedback_edit(move |all| all.push(msg("other", "two"))).await.unwrap();
        assert_eq!(store.feedback_list(9).await.unwrap().iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["two", "one"]);
        store.delete(vec![t.clone()]).await.unwrap();
        assert_eq!(store.feedback_list(9).await.unwrap().len(), 1);
        assert_eq!(store.cloud_get(&t).await.unwrap(), None);
        std::fs::write(&path, b"{ broken").unwrap();
        assert!(
            store.load().await.is_err(),
            "a corrupt file must not be treated as empty"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Runs against a real database when `TEST_DATABASE_URL` is set, inside a private
    /// schema that is dropped at the end.
    #[cfg(feature = "postgres")]
    #[tokio::test]
    async fn postgres_roundtrip() {
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("TEST_DATABASE_URL not set; skipping the Postgres store test");
            return;
        };
        let mut seed = [0u8; 4];
        getrandom::fill(&mut seed).unwrap();
        let schema = format!("escova_test_{}", u32::from_le_bytes(seed));
        let store = PgStore::connect(&url, Some(schema)).await.expect("connect");
        let (ta, tb) = ("a".repeat(32), "b".repeat(32));
        let result = async {
            assert!(store.load().await?.is_empty());
            store
                .save(vec![
                    (ta.clone(), account("Ana", 10)),
                    (tb.clone(), account("Bia", 20)),
                ])
                .await?;
            // swap names within one batch: must not trip the UNIQUE(name_key) constraint
            store
                .save(vec![
                    (ta.clone(), account("Bia", 11)),
                    (tb.clone(), account("Ana", 21)),
                ])
                .await?;
            let mut back = store.load().await?;
            back.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(
                back,
                vec![
                    (ta.clone(), account("Bia", 11)),
                    (tb.clone(), account("Ana", 21))
                ]
            );
            // a second store instance sees the same data (fresh connection)
            let rows = store
                .with_client(|c| {
                    Box::pin(async move {
                        c.query(
                            "SELECT name_key, trophies FROM accounts ORDER BY name_key",
                            &[],
                        )
                        .await
                    })
                })
                .await?;
            let got: Vec<(String, i32)> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
            assert_eq!(got, vec![("ana".to_string(), 21), ("bia".to_string(), 11)]);
            // a lost connection is re-opened transparently
            *store.client.lock().await = None;
            assert_eq!(store.load().await?.len(), 2);
            // messages come back newest first, and go with their account
            let msg = |t: &str, text: &str| Feedback { token: t.into(), text: text.into(), ..Feedback::default() };
            store.feedback_add(msg(&ta, "one")).await?;
            store.feedback_add(msg(&tb, "two")).await?;
            store.cloud_put(&ta, 0, "AAAA".into(), 5).await?.expect("first save");
            assert_eq!(store.feedback_list(9).await?, [msg(&tb, "two"), msg(&ta, "one")]);
            store.delete(vec![ta.clone()]).await?;
            assert_eq!(store.feedback_list(9).await?, [msg(&tb, "two")]);
            assert_eq!(store.cloud_get(&ta).await?, None);
            assert_eq!(store.load().await?.len(), 1);
            Ok::<_, String>(())
        }
        .await;
        store.drop_schema().await.expect("drop schema");
        result.expect("postgres roundtrip");
    }
}
