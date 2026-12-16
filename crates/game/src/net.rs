//! WebSocket connection to the online server, run on a background thread.

use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use escova_core::protocol::{ClientMsg, ServerMsg};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// Default server address (set ESCOVA_SERVER_URL at build time to override).
pub const DEFAULT_URL: &str = match option_env!("ESCOVA_SERVER_URL") {
    Some(u) => u,
    None => "wss://escova15.onrender.com/ws",
};

/// Server address in use: the default, or (in a build from the sources) a runtime override,
/// the `ESCOVA_SERVER` env var or the settings. An official build talks only to the server it
/// was built for: another one could hand it progress the game never made (the account's
/// progress from before signatures is taken unsigned, see [`crate::cloud`]).
pub fn server_url(setting: &str) -> String {
    if crate::debug::hooks() {
        if let Some(u) = crate::debug::var("ESCOVA_SERVER") {
            return u;
        }
        if !setting.trim().is_empty() {
            return secure_url(setting.trim());
        }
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

    #[test]
    fn address_families_take_turns() {
        use super::interleaved;
        let a: Vec<std::net::SocketAddr> = ["[2001:db8::1]:443", "[2001:db8::2]:443", "192.0.2.1:443", "[2001:db8::3]:443", "192.0.2.2:443"].iter().map(|s| s.parse().unwrap()).collect();
        let got: Vec<String> = interleaved(a).iter().map(|s| s.to_string()).collect();
        assert_eq!(got, ["[2001:db8::1]:443", "192.0.2.1:443", "[2001:db8::2]:443", "192.0.2.2:443", "[2001:db8::3]:443"]);
        assert!(interleaved(vec![]).is_empty());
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
    /// What the network thread is told by the session (see [`Tuning`]).
    tuning: Arc<Tuning>,
}

/// How the network thread paces itself, set by the session as the player moves between the
/// menus and a match.
struct Tuning {
    /// How long the thread waits for a message before it looks at what there is to send
    /// (ms): what a move waits before it leaves.
    wait: AtomicU32,
    /// How often the thread pings the server (ms, 0: never; the server pings every 25 s).
    ping: AtomicU32,
    /// How long the connection may stay silent before it counts as lost (ms).
    silence: AtomicU32,
}

/// Largest message accepted from the server (the longest ones, lists of players and cloud
/// saves, take tens of KB): a broken or hostile server must not fill the memory.
const MAX_MESSAGE: usize = 1 << 20;
/// Silence after which a connection counts as lost, when nothing faster was asked for.
pub const SILENCE_MS: u32 = 75_000;

impl Net {
    /// Short while a match is played (a move leaves at once), longer otherwise, which
    /// wakes the phone less often.
    pub fn set_wait(&self, ms: u32) {
        self.tuning.wait.store(ms.max(1), Ordering::Relaxed);
    }

    /// How quickly a dead connection is noticed: the thread pings every `ping_ms` (0: it
    /// leaves that to the server) and gives the connection up after `silence_ms` without a
    /// word. Short during a match, so a dropped network is found and the match resumed in
    /// seconds instead of a minute.
    pub fn set_liveness(&self, ping_ms: u32, silence_ms: u32) {
        self.tuning.ping.store(ping_ms, Ordering::Relaxed);
        self.tuning.silence.store(silence_ms.max(1000), Ordering::Relaxed);
    }

    pub fn connect(url: String) -> Net {
        let (out_tx, out_rx) = channel::<ClientMsg>();
        let (in_tx, in_rx) = channel::<NetEvent>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let tuning = Arc::new(Tuning { wait: AtomicU32::new(30), ping: AtomicU32::new(0), silence: AtomicU32::new(SILENCE_MS) });
        let tuning2 = tuning.clone();
        std::thread::Builder::new()
            .name("net".into())
            .spawn(move || {
                let reason = match run(&url, &out_rx, &in_tx, &stop2, &tuning2) {
                    Ok(()) => "closed".to_string(),
                    Err(e) => e,
                };
                let _ = in_tx.send(NetEvent::Closed(reason));
            })
            .expect("net thread");
        Net { tx: out_tx, rx: in_rx, stop, tuning }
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

/// The addresses to try, the two families taking turns from the one the system put first:
/// a network whose IPv6 (or IPv4) is broken costs one short attempt, not every address of it.
fn interleaved(addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let first_v6 = addrs.first().is_some_and(SocketAddr::is_ipv6);
    let (a, b): (Vec<_>, Vec<_>) = addrs.into_iter().partition(|x| x.is_ipv6() == first_v6);
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter(), b.into_iter());
    loop {
        match (a.next(), b.next()) {
            (None, None) => return out,
            (x, y) => out.extend(x.into_iter().chain(y)),
        }
    }
}

fn run(url: &str, out_rx: &Receiver<ClientMsg>, in_tx: &Sender<NetEvent>, stop: &AtomicBool, tuning: &Tuning) -> Result<(), String> {
    let parsed: tungstenite::http::Uri = url.parse().map_err(|_| "bad url".to_string())?;
    let host = parsed.host().ok_or("bad url")?.to_string();
    let tls = parsed.scheme_str() == Some("wss");
    let port = parsed.port_u16().unwrap_or(if tls { 443 } else { 80 });
    let addrs = interleaved((host.as_str(), port).to_socket_addrs().map_err(|e| format!("dns: {e}"))?.collect());
    let mut stream = None;
    for (i, a) in addrs.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        // an address that does not answer soon is passed over while others are left; the
        // last one gets the time a slow network needs
        let patience = if i + 1 < addrs.len() { 4 } else { 12 };
        if let Ok(s) = TcpStream::connect_timeout(a, Duration::from_secs(patience)) {
            stream = Some(s);
            break;
        }
    }
    let stream = stream.ok_or("connect failed")?;
    let _ = stream.set_nodelay(true);
    // a sleeping free instance can take a while to answer the upgrade request
    let _ = stream.set_read_timeout(Some(Duration::from_secs(100)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let config = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
    let (mut ws, _resp) = tungstenite::client_tls_with_config(url, stream, Some(config), None).map_err(|e| format!("handshake: {e}"))?;
    if in_tx.send(NetEvent::Connected).is_err() {
        return Ok(());
    }
    let mut waits = 0;
    let mut last_rx = Instant::now();
    let mut last_ping = Instant::now();
    let mut silence = SILENCE_MS;
    loop {
        let w = tuning.wait.load(Ordering::Relaxed);
        if w != waits {
            waits = w;
            set_timeout(&ws, Some(Duration::from_millis(w as u64)));
        }
        let s = tuning.silence.load(Ordering::Relaxed);
        if s != silence {
            // a shorter limit counts from now, not from the last word heard under the old one
            silence = s;
            last_rx = Instant::now();
        }
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            let _ = ws.flush();
            return Ok(());
        }
        let ping = tuning.ping.load(Ordering::Relaxed);
        if ping > 0 && last_ping.elapsed() >= Duration::from_millis(ping.into()) {
            // the server answers at once with a pong, which counts as hearing from it
            last_ping = Instant::now();
            ws.send(Message::Ping(Default::default())).map_err(|e| format!("send: {e}"))?;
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
        if last_rx.elapsed() > Duration::from_millis(silence.into()) {
            return Err("timeout".into());
        }
    }
}
