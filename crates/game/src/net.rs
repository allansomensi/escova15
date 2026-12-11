//! WebSocket connection to the online server, run on a background thread.

use std::io::ErrorKind;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use escova_core::protocol::{ClientMsg, ServerMsg};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// Default server address (set ESCOVA_SERVER_URL at build time to override).
pub const DEFAULT_URL: &str = match option_env!("ESCOVA_SERVER_URL") {
    Some(u) => u,
    None => "wss://escova15.onrender.com/ws",
};

/// Server address in use: runtime override (ESCOVA_SERVER env var or settings) or the
/// default.
pub fn server_url(setting: &str) -> String {
    if let Ok(u) = std::env::var("ESCOVA_SERVER")
        && !u.is_empty() {
            return u;
        }
    if !setting.trim().is_empty() {
        return secure_url(setting.trim());
    }
    DEFAULT_URL.to_string()
}

/// `url` with `ws://` turned into `wss://` unless the host is on this machine or the local
/// network: the account token travels in the first message, and must not cross the
/// internet in clear text.
fn secure_url(url: &str) -> String {
    let Some(rest) = url.strip_prefix("ws://") else {
        return url.to_string();
    };
    let authority = rest.split(['/', '?']).next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.rsplit_once(':').map_or(authority, |(h, _)| h),
    };
    let local = host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".local")
        || match host.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
            Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
            Err(_) => false,
        };
    if local { url.to_string() } else { format!("wss://{rest}") }
}

#[cfg(test)]
mod url_tests {
    use super::secure_url;

    #[test]
    fn clear_text_only_on_the_local_network() {
        assert_eq!(secure_url("ws://127.0.0.1:8080/ws"), "ws://127.0.0.1:8080/ws");
        assert_eq!(secure_url("ws://localhost:8080/ws"), "ws://localhost:8080/ws");
        assert_eq!(secure_url("ws://192.168.1.20:8080/ws"), "ws://192.168.1.20:8080/ws");
        assert_eq!(secure_url("ws://[::1]:8080/ws"), "ws://[::1]:8080/ws");
        assert_eq!(secure_url("ws://mesa.local/ws"), "ws://mesa.local/ws");
        assert_eq!(secure_url("ws://example.com/ws"), "wss://example.com/ws");
        assert_eq!(secure_url("ws://203.0.113.5:80/ws"), "wss://203.0.113.5:80/ws");
        assert_eq!(secure_url("wss://example.com/ws"), "wss://example.com/ws");
    }
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // one event per message, moved straight to the app
pub enum NetEvent {
    /// TCP/TLS/WebSocket handshake done.
    Connected,
    Msg(ServerMsg),
    /// Connection ended (with a short technical reason).
    Closed(String),
}

pub struct Net {
    tx: Sender<ClientMsg>,
    pub rx: Receiver<NetEvent>,
    stop: Arc<AtomicBool>,
    /// How long the network thread waits for a message before it looks at what there is
    /// to send (ms): what a move waits before it leaves.
    wait: Arc<AtomicU32>,
}

impl Net {
    /// Short while a match is played (a move leaves at once), longer otherwise, which
    /// wakes the phone less often.
    pub fn set_wait(&self, ms: u32) {
        self.wait.store(ms.max(1), Ordering::Relaxed);
    }

    pub fn connect(url: String) -> Net {
        let (out_tx, out_rx) = channel::<ClientMsg>();
        let (in_tx, in_rx) = channel::<NetEvent>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let wait = Arc::new(AtomicU32::new(30));
        let wait2 = wait.clone();
        std::thread::Builder::new()
            .name("net".into())
            .spawn(move || {
                let reason = match run(&url, &out_rx, &in_tx, &stop2, &wait2) {
                    Ok(()) => "closed".to_string(),
                    Err(e) => e,
                };
                let _ = in_tx.send(NetEvent::Closed(reason));
            })
            .expect("net thread");
        Net { tx: out_tx, rx: in_rx, stop, wait }
    }

    pub fn send(&self, m: ClientMsg) {
        let _ = self.tx.send(m);
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn set_timeout(ws: &WebSocket<MaybeTlsStream<TcpStream>>, d: Option<Duration>) {
    match ws.get_ref() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_read_timeout(d);
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.get_ref().set_read_timeout(d);
        }
        _ => {}
    }
}

fn run(url: &str, out_rx: &Receiver<ClientMsg>, in_tx: &Sender<NetEvent>, stop: &AtomicBool, wait: &AtomicU32) -> Result<(), String> {
    let parsed: tungstenite::http::Uri = url.parse().map_err(|_| "bad url".to_string())?;
    let host = parsed.host().ok_or("bad url")?.to_string();
    let tls = parsed.scheme_str() == Some("wss");
    let port = parsed.port_u16().unwrap_or(if tls { 443 } else { 80 });
    let addrs: Vec<_> = (host.as_str(), port).to_socket_addrs().map_err(|e| format!("dns: {e}"))?.collect();
    let mut stream = None;
    for a in &addrs {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Ok(s) = TcpStream::connect_timeout(a, Duration::from_secs(12)) {
            stream = Some(s);
            break;
        }
    }
    let stream = stream.ok_or("connect failed")?;
    let _ = stream.set_nodelay(true);
    // a sleeping free instance can take a while to answer the upgrade request
    let _ = stream.set_read_timeout(Some(Duration::from_secs(100)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let (mut ws, _resp) = tungstenite::client_tls_with_config(url, stream, None, None).map_err(|e| format!("handshake: {e}"))?;
    if in_tx.send(NetEvent::Connected).is_err() {
        return Ok(());
    }
    let mut waits = 0;
    let mut last_rx = Instant::now();
    loop {
        let w = wait.load(Ordering::Relaxed);
        if w != waits {
            waits = w;
            set_timeout(&ws, Some(Duration::from_millis(w as u64)));
        }
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            let _ = ws.flush();
            return Ok(());
        }
        // outgoing
        loop {
            match out_rx.try_recv() {
                Ok(m) => {
                    if let Ok(txt) = serde_json::to_string(&m) {
                        ws.send(Message::text(txt)).map_err(|e| format!("send: {e}"))?;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return Ok(());
                }
            }
        }
        // incoming
        match ws.read() {
            Ok(Message::Text(t)) => {
                last_rx = Instant::now();
                if let Ok(m) = serde_json::from_str::<ServerMsg>(t.as_str())
                    && in_tx.send(NetEvent::Msg(m)).is_err() {
                        return Ok(());
                    }
            }
            Ok(Message::Close(_)) => return Err("closed by server".into()),
            Ok(_) => last_rx = Instant::now(),
            Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::TimedOut => {}
            Err(tungstenite::Error::ConnectionClosed) | Err(tungstenite::Error::AlreadyClosed) => return Err("closed".into()),
            Err(e) => return Err(format!("read: {e}")),
        }
        let _ = ws.flush();
        if last_rx.elapsed() > Duration::from_secs(75) {
            return Err("timeout".into());
        }
    }
}
