//! A table on the local network: the server run inside the game by the player who hosts it,
//! on a thread of its own with its own runtime. The other players' games connect to it as
//! they would to the online server (a private room, no account).

use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::Config;

/// The port a table on the local network listens on, when it is free.
pub const LAN_PORT: u16 = crate::config::DEFAULT_PORT;

/// A running table server. Dropping it closes the table (every player is disconnected).
pub struct LanServer {
    addr: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
}

impl LanServer {
    /// Starts the server on [`LAN_PORT`], or the next ports when it is taken, or any free
    /// port at last. Returns once it listens.
    pub fn start() -> Result<LanServer, String> {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<SocketAddr, String>>();
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        std::thread::Builder::new()
            .name("lan-server".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("lan-server")
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = ready_tx.send(Err(format!("runtime: {e}")));
                        return;
                    }
                };
                rt.block_on(async move {
                    let mut last = String::new();
                    let ports = (LAN_PORT..LAN_PORT + 10).chain(std::iter::once(0));
                    for port in ports {
                        match crate::start(Config::lan(port)).await {
                            Ok(server) => {
                                let _ = ready_tx.send(Ok(server.addr()));
                                // until the host closes the table (or the game ends)
                                let _ = stop_rx.await;
                                let _ = server.shutdown().await;
                                return;
                            }
                            Err(e) => last = e,
                        }
                    }
                    let _ = ready_tx.send(Err(last));
                });
                rt.shutdown_timeout(Duration::from_secs(2));
            })
            .map_err(|e| format!("thread: {e}"))?;
        let addr = ready_rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "the table did not start".to_string())??;
        Ok(LanServer { addr, stop: Some(stop_tx) })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.addr.port()
    }
}

impl Drop for LanServer {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}
