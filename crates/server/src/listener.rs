//! The TCP side of the server, before HTTP: a cap on open connections, no Nagle delay, and
//! no connection kept that the server has nothing to say on.
//!
//! The HTTP layer has no deadline of its own for a request to arrive, so a client that
//! opens connections and sends nothing (or a header a byte at a time) would hold them for
//! ever. Here every connection must be answered within [`FIRST_ANSWER`] of being accepted,
//! and a connection on which the server has written nothing for `quiet` is closed: a
//! WebSocket hears a ping from the server every `cfg.ping_interval`, so only dead or idle
//! ones reach it. A table on the local network also turns away whoever is not on the local
//! network (see [`crate::proxy::is_local_peer`]).

use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, Sleep};

use crate::config::Config;

/// How long a new connection may take to send its request: the server answers as soon as it
/// has it (a page, or the switch to a WebSocket).
pub const FIRST_ANSWER: Duration = Duration::from_secs(20);

/// The address of the peer of a connection (what `ConnectInfo` gives the handlers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer(pub SocketAddr);

impl Connected<IncomingStream<'_, Guarded>> for Peer {
    fn connect_info(stream: IncomingStream<'_, Guarded>) -> Self {
        Peer(*stream.remote_addr())
    }
}

/// The server's listening socket.
pub struct Guarded {
    inner: TcpListener,
    slots: Arc<Semaphore>,
    /// [`FIRST_ANSWER`] (shorter in tests).
    first: Duration,
    quiet: Duration,
    lan: bool,
}

impl Guarded {
    pub fn new(inner: TcpListener, cfg: &Config) -> Guarded {
        // the WebSocket cap is checked after the upgrade: leave room for pages and health
        // checks besides
        let slots = cfg.max_conns.saturating_add(cfg.max_conns / 4).saturating_add(16);
        let quiet = cfg.idle_timeout.max(cfg.ping_interval.saturating_mul(2)) + Duration::from_secs(30);
        Guarded { inner, slots: Arc::new(Semaphore::new(slots)), first: FIRST_ANSWER, quiet, lan: cfg.lan }
    }
}

impl Listener for Guarded {
    type Io = GuardedIo;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (GuardedIo, SocketAddr) {
        loop {
            // at the cap, new connections wait in the system's backlog
            let Ok(slot) = self.slots.clone().acquire_owned().await else {
                // never closed; should it be, nothing more is accepted
                return std::future::pending().await;
            };
            let (tcp, peer) = match self.inner.accept().await {
                Ok(c) => c,
                Err(e) => {
                    if !matches!(e.kind(), io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset) {
                        // out of file descriptors or the like: give the others time to close
                        tracing::error!("accept error: {e}");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                    continue;
                }
            };
            if self.lan && !crate::proxy::is_local_peer(peer.ip(), tcp.local_addr().ok().map(|a| a.ip())) {
                tracing::debug!("turned away a connection from outside the local network");
                continue;
            }
            // small messages (a move, a card) go out at once instead of waiting to be merged
            // with the next one (Nagle's algorithm), which can hold them back for tens of ms
            let _ = tcp.set_nodelay(true);
            return (GuardedIo::new(tcp, slot, self.first, self.quiet), peer);
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }
}

/// An accepted connection: closed once the server has had nothing to write on it for a
/// while, and counted against the cap until it is dropped.
pub struct GuardedIo {
    io: TcpStream,
    /// When the connection is given up unless the server writes before.
    deadline: Pin<Box<Sleep>>,
    quiet: Duration,
    _slot: OwnedSemaphorePermit,
}

impl GuardedIo {
    fn new(io: TcpStream, slot: OwnedSemaphorePermit, first: Duration, quiet: Duration) -> GuardedIo {
        GuardedIo { io, deadline: Box::pin(tokio::time::sleep(first)), quiet, _slot: slot }
    }

    fn wrote(&mut self, n: usize) {
        if n > 0 {
            let at = Instant::now() + self.quiet;
            self.deadline.as_mut().reset(at);
        }
    }
}

impl AsyncRead for GuardedIo {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.deadline.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::TimedOut, "nothing to say on this connection")));
        }
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for GuardedIo {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.io).poll_write(cx, buf);
        if let Poll::Ready(Ok(n)) = r {
            self.wrote(n);
        }
        r
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.io).poll_write_vectored(cx, bufs);
        if let Poll::Ready(Ok(n)) = r {
            self.wrote(n);
        }
        r
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn guarded(max_conns: usize) -> Guarded {
        let cfg = Config { max_conns, idle_timeout: Duration::ZERO, ping_interval: Duration::ZERO, ..Config::default() };
        let mut g = Guarded::new(TcpListener::bind("127.0.0.1:0").await.unwrap(), &cfg);
        g.first = Duration::from_millis(300);
        g.quiet = Duration::from_millis(600);
        g
    }

    #[tokio::test]
    async fn a_connection_that_says_nothing_is_closed() {
        let mut g = guarded(100).await;
        let addr = g.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let (mut io, _) = g.accept().await;
        assert!(io.io.nodelay().unwrap());
        let started = std::time::Instant::now();
        let mut buf = [0u8; 16];
        let err = io.read(&mut buf).await.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() >= Duration::from_millis(250));
        // what the server writes keeps it open a while longer
        let mut client2 = TcpStream::connect(addr).await.unwrap();
        let (mut io, _) = g.accept().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        io.write_all(b"hi").await.unwrap();
        client2.write_all(b"x").await.unwrap();
        assert_eq!(io.read(&mut buf).await.unwrap(), 1, "still open past the first deadline");
        let started = std::time::Instant::now();
        assert!(io.read(&mut buf).await.is_err());
        assert!(started.elapsed() >= Duration::from_millis(400), "{:?}", started.elapsed());
        let _ = client.shutdown().await;
    }

    #[tokio::test]
    async fn connections_past_the_cap_wait() {
        // max_conns 0: only the room left for pages (16)
        let mut g = guarded(0).await;
        let addr = g.local_addr().unwrap();
        let mut clients = vec![];
        let mut open = vec![];
        for _ in 0..17 {
            clients.push(TcpStream::connect(addr).await.unwrap());
        }
        for _ in 0..16 {
            open.push(g.accept().await);
        }
        assert!(tokio::time::timeout(Duration::from_millis(200), g.accept()).await.is_err(), "the cap is reached");
        open.pop();
        assert!(tokio::time::timeout(Duration::from_secs(2), g.accept()).await.is_ok(), "a slot came free");
    }
}
