//! Test client and helpers for the integration tests.
#![allow(dead_code)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use escova_core::card::Card;
use escova_core::engine::{Event, MatchConfig, Snapshot};
use escova_core::protocol::{
    ClientMsg, ErrorCode, Look, MatchKind, MatchResult, PROTOCOL_VERSION, PublicProfile, SeatInfo,
    ServerMsg,
};
use escova_core::rules::find_captures;
use escova_server::Config;
use escova_server::store::{Account, Store};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

pub type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const RECV_TIMEOUT: Duration = Duration::from_secs(20);

/// A fast configuration: no animation grace, instant bots, short targets.
pub fn test_config(data_file: PathBuf) -> Config {
    let fast = |players| MatchConfig {
        players,
        target: 3,
        sevens: false,
        hand_size: 3,
    };
    Config {
        bind: "127.0.0.1".parse().unwrap(),
        port: 0,
        data_file,
        queue_bots: Some(Duration::from_millis(1500)),
        turn_time: Duration::from_secs(5),
        round_ready_timeout: Duration::from_secs(2),
        flush_interval: Duration::from_millis(300),
        abandon_after: Duration::from_secs(1),
        hello_timeout: Duration::from_secs(2),
        online_interval: Duration::from_millis(200),
        leaderboard_refresh: Duration::ZERO,
        tick: Duration::from_millis(10),
        anim_scale: 0.0,
        bot_think: (Duration::from_millis(1), Duration::from_millis(5)),
        chat_interval: Duration::from_millis(1500),
        ranked_cfg: fast(2),
        duo_cfg: fast(4),
        // test players answer instantly, far faster than people
        msg_rate: 1000.0,
        msg_burst: 1000.0,
        max_conns_per_ip: 32,
        new_accounts_per_ip_hour: 10_000,
        ..Config::default()
    }
}

/// A unique temporary data file path (the file itself is not created).
pub fn temp_file(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "escova-it-{tag}-{}-{nanos}.json",
        std::process::id()
    ))
}

/// Writes accounts (name, trophies) to the store of `cfg` before the server starts and
/// returns their tokens.
pub async fn seed(cfg: &Config, players: &[(&str, i32)]) -> Vec<String> {
    let store = Store::open(cfg).await.expect("open store");
    let rows: Vec<(String, Account)> = players
        .iter()
        .enumerate()
        .map(|(i, &(name, trophies))| {
            let profile = PublicProfile {
                name: name.into(),
                country: "BR".into(),
                trophies,
                best_trophies: trophies,
                since: 1_700_000_000 + i as u64,
                ..PublicProfile::default()
            };
            let acc = Account {
                profile,
                ranked_games: 1,
                ..Account::default()
            };
            (format!("{:032x}", i + 1), acc)
        })
        .collect();
    let tokens = rows.iter().map(|(t, _)| t.clone()).collect();
    store.save(rows).await.expect("seed store");
    tokens
}

/// Loads the accounts the server persisted.
pub async fn stored(cfg: &Config) -> Vec<(String, Account)> {
    Store::open(cfg)
        .await
        .expect("open store")
        .load()
        .await
        .expect("load store")
}

pub async fn ws_connect(addr: SocketAddr, forwarded_for: Option<&str>) -> Ws {
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    if let Some(ip) = forwarded_for {
        req.headers_mut()
            .insert("x-forwarded-for", ip.parse().unwrap());
    }
    connect_async(req).await.expect("websocket connect").0
}

/// Next text frame as a server message; `None` when the server closed the socket.
pub async fn next_msg(ws: &mut Ws) -> Option<ServerMsg> {
    loop {
        let frame = tokio::time::timeout(RECV_TIMEOUT, ws.next())
            .await
            .expect("timed out waiting for the server");
        match frame {
            Some(Ok(Message::Text(t))) => {
                return Some(serde_json::from_str(t.as_str()).expect("valid server message"));
            }
            Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return None,
            Some(Ok(_)) => continue,
        }
    }
}

/// True when the server closes the socket within `wait` (messages before that are skipped).
pub async fn closed_within(ws: &mut Ws, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        match tokio::time::timeout_at(deadline, ws.next()).await {
            Err(_) => return false,
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) => return true,
            Ok(Some(Ok(_))) => continue,
        }
    }
}

pub fn hello(token: Option<&str>, name: &str, country: &str) -> ClientMsg {
    ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        token: token.map(str::to_string),
        name: name.into(),
        country: country.into(),
        look: Look {
            avatar: 3,
            frame: 1,
            card_back: 2,
            level: 7,
        },
    }
}

pub struct Client {
    pub ws: Ws,
    pub token: String,
    pub me: PublicProfile,
    pub online: u32,
    /// The account's user name, when it has one.
    pub login: Option<String>,
}

impl Client {
    pub async fn login(addr: SocketAddr, token: Option<&str>, name: &str, country: &str) -> Client {
        let mut ws = ws_connect(addr, None).await;
        send_ws(&mut ws, &hello(token, name, country)).await;
        loop {
            match next_msg(&mut ws)
                .await
                .expect("socket closed before Welcome")
            {
                ServerMsg::Welcome { token, me, online, login } => {
                    return Client {
                        ws,
                        token,
                        me,
                        online,
                        login,
                    };
                }
                ServerMsg::Error { code } => panic!("login failed: {code:?}"),
                _ => {}
            }
        }
    }

    pub async fn send(&mut self, msg: &ClientMsg) {
        send_ws(&mut self.ws, msg).await;
    }

    pub async fn send_text(&mut self, text: &str) {
        self.ws
            .send(Message::Text(text.into()))
            .await
            .expect("send");
    }

    /// Next message; keeps `me` up to date. Panics if the socket closes.
    pub async fn recv(&mut self) -> ServerMsg {
        let m = next_msg(&mut self.ws)
            .await
            .unwrap_or_else(|| panic!("{}: socket closed", self.me.name));
        if let ServerMsg::Me { me } = &m {
            self.me = me.clone();
        }
        m
    }

    /// Skips messages until `f` matches.
    pub async fn recv_until(&mut self, mut f: impl FnMut(&ServerMsg) -> bool) -> ServerMsg {
        loop {
            let m = self.recv().await;
            if f(&m) {
                return m;
            }
        }
    }

    pub async fn expect_error(&mut self, code: ErrorCode) {
        let m = self
            .recv_until(|m| matches!(m, ServerMsg::Error { .. }))
            .await;
        assert_eq!(m, ServerMsg::Error { code }, "{}", self.me.name);
    }

    pub async fn match_start(&mut self) -> (MatchKind, MatchConfig, usize, Vec<SeatInfo>) {
        match self
            .recv_until(|m| matches!(m, ServerMsg::MatchStart { .. } | ServerMsg::Error { .. }))
            .await
        {
            ServerMsg::MatchStart {
                kind,
                cfg,
                seat,
                seats,
            } => (kind, cfg, seat, seats),
            m => panic!("expected MatchStart, got {m:?}"),
        }
    }

    pub async fn room(&mut self) -> escova_core::protocol::RoomInfo {
        match self
            .recv_until(|m| matches!(m, ServerMsg::Room { .. } | ServerMsg::Error { .. }))
            .await
        {
            ServerMsg::Room { room } => room,
            m => panic!("{}: expected Room, got {m:?}", self.me.name),
        }
    }

    pub async fn me_update(&mut self) -> PublicProfile {
        self.recv_until(|m| matches!(m, ServerMsg::Me { .. })).await;
        self.me.clone()
    }
}

pub async fn send_ws(ws: &mut Ws, msg: &ClientMsg) {
    ws.send(Message::Text(serde_json::to_string(msg).unwrap().into()))
        .await
        .expect("send");
}

/// What a player knows of the table, rebuilt from the event stream.
#[derive(Clone, Debug)]
pub struct Mirror {
    pub seat: usize,
    /// Points needed to win (to recognise the final round).
    pub target: u32,
    pub hand: Vec<Card>,
    pub table: Vec<Card>,
    /// The card the last player laid although it made 15 (the sopro).
    pub forgotten: Option<Card>,
}

impl Mirror {
    pub fn new(seat: usize, target: u32) -> Mirror {
        Mirror {
            seat,
            target,
            hand: vec![],
            table: vec![],
            forgotten: None,
        }
    }

    pub fn from_snapshot(seat: usize, s: &Snapshot) -> Mirror {
        Mirror {
            seat,
            target: s.cfg.target,
            hand: s.hand.clone(),
            table: s.table.clone(),
            forgotten: s.forgotten,
        }
    }

    /// The round that just ended was the last one (a `GameEnd` follows): no `Ready` then,
    /// because in a room lobby `Ready` is a rematch vote.
    pub fn is_final(&self, scores: escova_core::rules::PerSide<u32>) -> bool {
        let top = *scores.iter().max().unwrap();
        top >= self.target && scores.iter().filter(|&&s| s == top).count() == 1
    }

    pub fn apply(&mut self, ev: &Event) {
        match ev {
            Event::RoundStart { .. } => {
                self.hand.clear();
                self.table.clear();
            }
            Event::Deal { hands, table, .. } => {
                let mine = &hands[self.seat];
                assert!(
                    mine.iter().all(|c| c.is_some()),
                    "own cards must be visible"
                );
                for (p, h) in hands.iter().enumerate() {
                    if p != self.seat {
                        assert!(h.iter().all(|c| c.is_none()), "other hands must be hidden");
                    }
                }
                self.hand.extend(mine.iter().flatten());
                self.table.extend(table);
            }
            Event::InitialEscova { cards, .. } | Event::Leftovers { cards, .. } => {
                self.table.retain(|c| !cards.contains(c))
            }
            Event::Play {
                player,
                card,
                taken,
                ..
            } => {
                if *player == self.seat {
                    self.hand.retain(|c| c != card);
                }
                self.forgotten = (taken.is_empty() && !find_captures(*card, &self.table).is_empty())
                    .then_some(*card);
                if taken.is_empty() {
                    self.table.push(*card);
                } else {
                    self.table.retain(|c| !taken.contains(c));
                }
            }
            Event::Collect { card, taken, .. } => {
                self.table.retain(|c| c != card && !taken.contains(c));
                self.forgotten = None;
            }
            _ => {}
        }
    }

    /// The sopro: the 15 the previous player left on the table, forgotten card included.
    pub fn sopro(&mut self) -> Option<Vec<Card>> {
        let card = self.forgotten.take()?;
        let rest: Vec<Card> = self.table.iter().copied().filter(|c| *c != card).collect();
        let cap = find_captures(card, &rest).into_iter().next()?;
        let mut take = vec![card];
        take.extend(cap.iter().map(|&i| rest[i]));
        self.table.retain(|c| !take.contains(c));
        Some(take)
    }

    /// Captures when possible (exercises the server's validation), else lays a card.
    pub fn choose(&self) -> (Card, Vec<Card>) {
        for &c in &self.hand {
            if let Some(cap) = find_captures(c, &self.table).into_iter().next() {
                return (c, cap.iter().map(|&i| self.table[i]).collect());
            }
        }
        (
            *self.hand.first().expect("a card in hand on my turn"),
            vec![],
        )
    }
}

pub struct Played {
    pub result: MatchResult,
    /// Every non-game message received during the match (Clock, Seats, Chat...).
    pub others: Vec<ServerMsg>,
}

/// Plays as `mirror.seat` until `MatchOver`, sending `Ready` after each round.
pub async fn play_from(c: &mut Client, mut mirror: Mirror) -> Played {
    let mut others = Vec::new();
    loop {
        match c.recv().await {
            ServerMsg::Game { ev } => {
                mirror.apply(&ev);
                match ev {
                    Event::Turn { player } if player == mirror.seat => {
                        if let Some(take) = mirror.sopro() {
                            c.send(&ClientMsg::Collect { take }).await;
                        }
                        let (card, take) = mirror.choose();
                        c.send(&ClientMsg::Play { card, take }).await;
                    }
                    Event::RoundEnd { scores, .. } if !mirror.is_final(scores) => {
                        c.send(&ClientMsg::Ready).await
                    }
                    _ => {}
                }
            }
            ServerMsg::MatchOver { result } => return Played { result, others },
            ServerMsg::Error { code } => panic!("{}: unexpected error {code:?}", c.me.name),
            m => others.push(m),
        }
    }
}

pub async fn play_match(c: &mut Client, seat: usize, target: u32) -> Played {
    play_from(c, Mirror::new(seat, target)).await
}

/// Minimal HTTP/1.1 GET: (status, headers, body).
pub async fn http_get(addr: SocketAddr, path: &str) -> (u16, String, String) {
    http_get_with(addr, path, "").await
}

/// The same with extra header lines (each ending in `\r\n`).
pub async fn http_get_with(addr: SocketAddr, path: &str, more: &str) -> (u16, String, String) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    s.write_all(
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{more}\r\n").as_bytes(),
    )
    .await
    .unwrap();
    let mut buf = Vec::new();
    tokio::time::timeout(RECV_TIMEOUT, s.read_to_end(&mut buf))
        .await
        .unwrap()
        .unwrap();
    let text = String::from_utf8(buf).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_string(), body.to_string())
}
