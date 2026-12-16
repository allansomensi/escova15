//! Playing on the local network: one player's game hosts the table (the game's own server,
//! [`escova_server::lan::LanServer`]) and the others find it on the network and sit down,
//! with no internet and no account.
//!
//! * The session swaps `Ctx.online` for a session with the table: the room and the match
//!   screens work as they do online, while the online session waits aside (disconnected)
//!   until the table is left.
//! * Finding tables: a game looking for one sends a small UDP query to the network's
//!   broadcast addresses now and then; the host's game answers it directly with a
//!   [`Beacon`]. A table can also be joined by typing the host's address.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use escova_core::engine::MatchConfig;
use escova_core::protocol::PROTOCOL_VERSION;
use escova_server::lan::{LanServer, LAN_PORT};
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::online::Online;

/// The UDP port the host listens on for queries.
pub const DISCOVERY_PORT: u16 = LAN_PORT + 1;
/// What a game looking for tables sends.
const QUERY: &[u8] = b"ESCOVA15?";
/// How often a game looking for tables asks again, and how long a table that stopped
/// answering stays listed.
const ASK_EVERY: f64 = 1.5;
const FORGET_AFTER: f64 = 5.0;
/// Tables listed at most: anything on the network can answer, from as many ports as it likes.
const FOUND_MAX: usize = 32;

/// A host's answer: what the table is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Beacon {
    /// The protocol version (a table of another version is listed, but cannot be joined).
    pub v: u32,
    /// The host's name.
    pub name: String,
    /// The table's port.
    pub port: u16,
    /// Seats taken and seats in all.
    pub taken: u8,
    pub seats: u8,
    /// Cards each.
    pub hand: u8,
    /// A match is being played.
    pub playing: bool,
}

/// A table found on the network.
#[derive(Clone, Debug)]
pub struct Found {
    pub ip: Ipv4Addr,
    pub beacon: Beacon,
    /// When it last answered (seconds of [`Scan`]'s clock).
    seen: f64,
}

impl Found {
    pub fn joinable(&self) -> bool {
        self.beacon.v == PROTOCOL_VERSION && !self.beacon.playing && self.beacon.taken < self.beacon.seats
    }
}

/// Looks for tables on the network while a screen shows them.
pub struct Scan {
    sock: Option<UdpSocket>,
    time: f64,
    asked: f64,
    pub found: Vec<Found>,
}

impl Scan {
    pub fn new() -> Scan {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok().filter(|s| s.set_broadcast(true).is_ok() && s.set_nonblocking(true).is_ok());
        Scan { sock, time: 0.0, asked: f64::NEG_INFINITY, found: vec![] }
    }

    /// Asks the network now and then and takes the answers.
    pub fn update(&mut self, dt: f32) {
        self.time += dt as f64;
        let Some(sock) = &self.sock else { return };
        if self.time - self.asked >= ASK_EVERY {
            self.asked = self.time;
            for to in broadcast_targets() {
                let _ = sock.send_to(QUERY, SocketAddrV4::new(to, DISCOVERY_PORT));
            }
        }
        let mut buf = [0u8; 1024];
        while let Ok((n, from)) = sock.recv_from(&mut buf) {
            let (SocketAddr::V4(from), Ok(mut beacon)) = (from, serde_json::from_slice::<Beacon>(&buf[..n])) else { continue };
            // whatever answered is listed by a name that fits the list
            beacon.name = listed_name(&beacon.name);
            if beacon.port == 0 || beacon.name.is_empty() {
                continue;
            }
            let ip = *from.ip();
            let full = self.found.len() >= FOUND_MAX;
            match self.found.iter_mut().find(|f| f.ip == ip && f.beacon.port == beacon.port) {
                Some(f) => {
                    f.beacon = beacon;
                    f.seen = self.time;
                }
                None if !full => self.found.push(Found { ip, beacon, seen: self.time }),
                None => {}
            }
        }
        let now = self.time;
        self.found.retain(|f| now - f.seen < FORGET_AFTER);
        self.found.sort_by(|a, b| a.beacon.name.to_lowercase().cmp(&b.beacon.name.to_lowercase()).then(a.ip.cmp(&b.ip)));
    }

    /// Whether this device can look for tables at all (a socket could be opened).
    pub fn works(&self) -> bool {
        self.sock.is_some()
    }
}

/// A table's name as the list shows it: no control characters, no longer than a player's.
fn listed_name(raw: &str) -> String {
    let name: String = raw.chars().filter(|c| !c.is_control()).take(escova_core::protocol::NAME_MAX).collect();
    name.trim().to_string()
}

/// Where queries go: everyone on the network, and the network of this device's address
/// (some routers do not pass the first one on).
fn broadcast_targets() -> Vec<Ipv4Addr> {
    let mut v = vec![Ipv4Addr::BROADCAST];
    if let Some(ip) = local_ip() {
        let o = ip.octets();
        v.push(Ipv4Addr::new(o[0], o[1], o[2], 255));
    }
    v
}

/// This device's address on the local network (the one its traffic leaves from), if any.
pub fn local_ip() -> Option<Ipv4Addr> {
    // a UDP socket "connected" to an outside address sends nothing, but takes the address
    // of the way out
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

/// The address the others type to join: "192.168.0.12", with the port when it is not the
/// usual one.
pub fn address_label(ip: Option<Ipv4Addr>, port: u16) -> Option<String> {
    let ip = ip?;
    Some(if port == LAN_PORT { ip.to_string() } else { format!("{ip}:{port}") })
}

/// "192.168.0.12" or "192.168.0.12:7520" typed by a player: the address and port of a table.
pub fn parse_address(text: &str) -> Option<(Ipv4Addr, u16)> {
    let t = text.trim();
    let (ip, port) = match t.rsplit_once(':') {
        Some((ip, port)) => (ip, port.parse::<u16>().ok().filter(|&p| p != 0)?),
        None => (t, LAN_PORT),
    };
    Some((ip.parse::<Ipv4Addr>().ok()?, port))
}

/// Answers the queries of the games looking for tables, on a thread of its own.
struct Responder {
    stop: Arc<AtomicBool>,
}

impl Responder {
    fn start(beacon: Arc<Mutex<Beacon>>) -> Option<Responder> {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT)).ok()?;
        sock.set_read_timeout(Some(Duration::from_millis(250))).ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        std::thread::Builder::new()
            .name("lan-discovery".into())
            .spawn(move || {
                let mut buf = [0u8; 64];
                while !stop2.load(Ordering::Relaxed) {
                    let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
                    // only the local network is answered: the answer is larger than the query,
                    // which must not make this device a reflector for a forged sender
                    if &buf[..n] != QUERY || !escova_server::proxy::is_local_peer(from.ip(), local_ip().map(IpAddr::V4)) {
                        continue;
                    }
                    let answer = beacon.lock().ok().and_then(|b| serde_json::to_vec(&*b).ok());
                    if let Some(bytes) = answer {
                        let _ = sock.send_to(&bytes, from);
                    }
                }
            })
            .ok()?;
        Some(Responder { stop })
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The table this game hosts.
struct Host {
    server: LanServer,
    beacon: Arc<Mutex<Beacon>>,
    /// None when another program holds the discovery port: the table can still be joined
    /// by its address.
    _responder: Option<Responder>,
}

/// A session at a table on the local network.
pub struct Lan {
    /// The online session, waiting aside.
    parked: Online,
    host: Option<Host>,
    /// The table's address, as the others type it (joined tables).
    joined: Option<String>,
    /// Seconds with nothing going on at the table (no room, no match, nothing asked).
    idle: f32,
}

impl Lan {
    /// The address of the hosted table, as the others type it.
    pub fn address(&self) -> Option<String> {
        match &self.host {
            Some(h) => address_label(local_ip(), h.server.port()),
            None => self.joined.clone(),
        }
    }
}

/// Opens a table on this device and sits down at it.
pub fn host(c: &mut Ctx, cfg: MatchConfig) -> Result<(), String> {
    leave(c);
    #[cfg(target_os = "android")]
    crate::android::lan_lock(true);
    let server = match LanServer::start() {
        Ok(s) => s,
        Err(e) => {
            #[cfg(target_os = "android")]
            crate::android::lan_lock(false);
            return Err(e);
        }
    };
    let beacon = Arc::new(Mutex::new(Beacon { v: PROTOCOL_VERSION, name: host_name(c), port: server.port(), taken: 1, seats: cfg.players as u8, hand: cfg.hand_size as u8, playing: false }));
    let responder = Responder::start(beacon.clone());
    let url = format!("ws://127.0.0.1:{}/ws", server.port());
    enter(c, url, Some(Host { server, beacon, _responder: responder }), None);
    c.online.create_room(&c.save, cfg);
    Ok(())
}

/// The name the table is listed under: the host's, as the table knows it (a profile not
/// named yet gets one there).
fn host_name(c: &Ctx) -> String {
    let at_table = c.online.me.as_ref().map(|m| m.name.clone());
    let name = at_table.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| c.save.profile.name.clone());
    if name.trim().is_empty() { "Escova 15".into() } else { name }
}

/// Sits down at the table at `ip:port`.
pub fn join(c: &mut Ctx, ip: Ipv4Addr, port: u16) {
    leave(c);
    enter(c, format!("ws://{ip}:{port}/ws"), None, address_label(Some(ip), port));
    // the one table there is: no code
    c.online.join_room(&c.save, String::new());
}

fn enter(c: &mut Ctx, url: String, host: Option<Host>, joined: Option<String>) {
    let mut parked = std::mem::replace(&mut c.online, Online::lan(url));
    parked.disconnect();
    c.online.ensure(&c.save);
    c.lan = Some(Box::new(Lan { parked, host, joined, idle: 0.0 }));
}

/// Leaves the table (closing it, when hosted here) and brings the online session back.
pub fn leave(c: &mut Ctx) {
    let Some(lan) = c.lan.take() else { return };
    c.online.leave_room();
    c.online.disconnect();
    let mut parked = lan.parked;
    // what the table knew of the players online is not the online server's count
    parked.players_online = 0;
    c.online = parked;
    #[cfg(target_os = "android")]
    if lan.host.is_some() {
        crate::android::lan_lock(false);
    }
    drop(lan.host);
}

/// Every frame: keeps the hosted table's answer up to date, and ends the session once there
/// is nothing more at the table (left, closed or out of reach). `at_table`: a match screen is
/// up (its results included), which keeps the session. Returns a message for the player when
/// the table was lost.
pub fn update(c: &mut Ctx, dt: f32, at_table: bool) -> Option<&'static str> {
    let name = host_name(c);
    let lan = c.lan.as_mut()?;
    if let Some(h) = &lan.host {
        let b = Beacon {
            v: PROTOCOL_VERSION,
            name,
            port: h.server.port(),
            taken: c.online.room.as_ref().map_or(1, |r| r.seats.iter().filter(|s| s.is_some()).count() as u8),
            seats: c.online.room.as_ref().map_or(2, |r| r.seats.len() as u8),
            hand: c.online.room.as_ref().map_or(3, |r| r.cfg.hand_size as u8),
            playing: c.online.in_match,
        };
        if let Ok(mut cur) = h.beacon.lock()
            && *cur != b
        {
            *cur = b;
        }
    }
    if c.online.lan_lost() {
        let hosted = lan.host.is_some();
        leave(c);
        // a match at that table cannot go on
        if at_table {
            c.go(crate::scenes::Go::Home);
        }
        return Some(if hosted { "lan_failed" } else { "lan_lost" });
    }
    // a connection that broke is tried again (until the table counts as lost)
    let busy = at_table || c.online.room.is_some() || c.online.in_match || c.online.has_pending() || !c.online.is_online();
    lan.idle = if busy { 0.0 } else { lan.idle + dt };
    if lan.idle > 0.6 {
        leave(c);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses() {
        let ip = Ipv4Addr::new(192, 168, 0, 12);
        assert_eq!(parse_address("192.168.0.12"), Some((ip, LAN_PORT)));
        assert_eq!(parse_address(" 192.168.0.12:7520 "), Some((ip, 7520)));
        assert_eq!(parse_address("192.168.0.12:0"), None);
        assert_eq!(parse_address("192.168.0"), None);
        assert_eq!(parse_address(""), None);
        assert_eq!(address_label(Some(ip), LAN_PORT).as_deref(), Some("192.168.0.12"));
        assert_eq!(address_label(Some(ip), 7520).as_deref(), Some("192.168.0.12:7520"));
    }

    #[test]
    fn a_host_answers_who_asks() {
        let beacon = Arc::new(Mutex::new(Beacon { v: PROTOCOL_VERSION, name: "Ana".into(), port: 7515, taken: 1, seats: 4, hand: 10, playing: false }));
        // another test (or a game) may hold the port: then there is nothing to check here
        let Some(_r) = Responder::start(beacon.clone()) else { return };
        let s = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        s.send_to(b"hello", (Ipv4Addr::LOCALHOST, DISCOVERY_PORT)).unwrap();
        s.send_to(QUERY, (Ipv4Addr::LOCALHOST, DISCOVERY_PORT)).unwrap();
        let mut buf = [0u8; 1024];
        let (n, _) = s.recv_from(&mut buf).unwrap();
        let got: Beacon = serde_json::from_slice(&buf[..n]).unwrap();
        assert_eq!(got, *beacon.lock().unwrap());
        let found = Found { ip: Ipv4Addr::LOCALHOST, beacon: got, seen: 0.0 };
        assert!(found.joinable());
    }

    #[test]
    fn names_from_the_network_fit_the_list() {
        assert_eq!(listed_name("  Ana\u{7}\n "), "Ana");
        assert_eq!(listed_name(&"x".repeat(900)).chars().count(), escova_core::protocol::NAME_MAX);
        assert_eq!(listed_name("\u{0}\u{1b}"), "");
    }
}
