//! The central server state: connections, accounts, sessions and the dispatcher for
//! client messages. It lives behind one mutex (see [`crate::Shared`]); every method runs
//! with the lock held and never awaits, so locks stay short. Outbound messages go into
//! each connection's bounded channel with `try_send`; a client whose buffer is full is
//! dropped instead of slowing everybody down.
//!
//! Matchmaking and rooms live in `lobby.rs`, the match runtime in `game.rs` and the
//! leaderboard in `leaderboard.rs`; they are further `impl State` blocks.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message};
use escova_core::card::Rng;
use escova_core::protocol::{
    ClientMsg, ErrorCode, LINK_CODE_LEN, LINK_SECONDS, Look, MatchResult, NAME_MAX,
    OnlinePlayer, PLAYERS_MAX, PROTOCOL_VERSION, Presence, PublicProfile, QueueMode,
    ROOM_ALPHABET, ServerMsg, clean_country,
    clean_link_code, now_secs, sanitize_name,
};
use escova_core::ranking::START_TROPHIES;
use tokio::sync::{Notify, mpsc};

use crate::config::Config;
use crate::game::Game;
use crate::leaderboard::Board;
use crate::lobby::{QueueEntry, Room};
use crate::store::{Account, Row, name_key};

pub type ConnId = u64;

/// How long the result of a match that ended while the player was offline is kept for them.
pub const UNSEEN_RESULT_TTL: Duration = Duration::from_secs(24 * 3600);

/// One WebSocket connection.
pub struct Conn {
    pub ip: IpAddr,
    pub tx: mpsc::Sender<Message>,
    /// Wakes the connection task so it closes the socket.
    pub kill: Arc<Notify>,
    /// Account token once `Hello` succeeded (cleared when another login replaces it).
    pub token: Option<String>,
}

/// What a logged-in player is doing. At most one at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activity {
    Queue(QueueMode),
    /// In a private room's lobby.
    Room(String),
    /// Seated in a match (also for friendly matches started from a room).
    Match(u64),
}

/// What the connection task should do after a message was handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    LoggedIn,
    Close,
}

pub fn encode(msg: &ServerMsg) -> Message {
    Message::Text(serde_json::to_string(msg).unwrap_or_default().into())
}

pub fn error(code: ErrorCode) -> ServerMsg {
    ServerMsg::Error { code }
}

/// Account tokens are 32 lower-case hex characters.
pub fn is_token(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Fills `bytes` from the operating system's CSPRNG. Should never fail on a supported OS;
/// fails closed rather than hand out guessable tokens, codes or deals.
fn os_random(bytes: &mut [u8]) {
    if let Err(e) = getrandom::fill(bytes) {
        tracing::error!("OS random generator failed: {e}");
        std::process::abort();
    }
}

/// A fresh account token from the operating system's CSPRNG.
pub fn new_token() -> String {
    let mut bytes = [0u8; 16];
    os_random(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A seed from the operating system's CSPRNG. Every match, and every round of a match,
/// is dealt from its own secret seed: the game's xorshift generator is fast but its
/// outputs give its state away, so one generator must never serve two secrets.
pub fn secure_seed() -> u64 {
    let mut b = [0u8; 8];
    os_random(&mut b);
    u64::from_le_bytes(b)
}

/// A code of `len` letters of [`ROOM_ALPHABET`] from the operating system's CSPRNG (room
/// codes and device link codes, which must not be predictable from earlier ones).
pub fn secure_code(len: usize) -> String {
    const _: () = assert!(256 % ROOM_ALPHABET.len() == 0, "unbiased only for an alphabet dividing 256");
    let mut b = vec![0u8; len];
    os_random(&mut b);
    b.iter().map(|&x| ROOM_ALPHABET[x as usize % ROOM_ALPHABET.len()] as char).collect()
}

pub struct State {
    pub cfg: Arc<Config>,
    pub rng: Rng,
    /// token → account
    pub accounts: HashMap<String, Account>,
    /// name key → token
    pub names: HashMap<String, String>,
    /// user name → token, for the accounts that have one
    logins: HashMap<String, String>,
    /// Accounts changed since the last flush.
    pub dirty: HashSet<String>,
    pub conns: HashMap<ConnId, Conn>,
    next_conn: ConnId,
    per_ip: HashMap<IpAddr, usize>,
    /// Accounts created per IP: (window start, count).
    signups: HashMap<IpAddr, (Instant, u32)>,
    /// token → live connection (one per account)
    pub sessions: HashMap<String, ConnId>,
    pub activity: HashMap<String, Activity>,
    pub ranked_queue: Vec<QueueEntry>,
    pub duo_queue: Vec<QueueEntry>,
    pub trio_queue: Vec<QueueEntry>,
    pub arena_queue: Vec<QueueEntry>,
    pub rooms: HashMap<String, Room>,
    pub games: HashMap<u64, Game>,
    /// Rematch offers by the id of the match that ended, and the offer each player is in.
    pub rematches: HashMap<u64, crate::rematch::Rematch>,
    pub rematch_of: HashMap<String, u64>,
    /// Invitations waiting for their answer.
    pub(crate) invites: Vec<crate::invite::Invite>,
    /// (inviter, invited) → until when a "no" keeps that inviter away.
    pub(crate) invite_snubs: HashMap<(String, String), Instant>,
    /// Rated matches by invitation of a pair of players: (window start, count).
    pub(crate) invite_pairs: HashMap<(String, String), (Instant, u32)>,
    pub next_game: u64,
    pub board: Board,
    /// Results of matches that ended while the player was offline, delivered at their
    /// next login (kept for [`UNSEEN_RESULT_TTL`]).
    pub unseen_results: HashMap<String, (Instant, MatchResult)>,
    /// Connections whose outbound buffer overflowed; disconnected by [`State::reap`].
    dead: Vec<ConnId>,
    /// Accounts deleted here and still to be deleted from the store (see `Shared::flush`).
    pub(crate) doomed: HashSet<String>,
    online_sent: u32,
    online_at: Instant,
    housekeeping_at: Instant,
    /// Device link codes: code → (account token, expiry). One live code per account.
    link_codes: HashMap<String, (String, Instant)>,
    /// Failed link code redemptions per IP: (window start, count).
    link_fails: HashMap<IpAddr, (Instant, u32)>,
    /// Wrong passwords per IP and per user name: (window start, count).
    login_fails: HashMap<IpAddr, (Instant, u32)>,
    login_name_fails: HashMap<String, (Instant, u32)>,
    /// Accounts created lately, from every address: (window start, count).
    signups_all: (Instant, u32),
    /// The answer to `Players` as last built, and when (see [`PLAYERS_FRESH`]).
    players_cache: Option<(Instant, Message)>,
    /// What each account has used of its budgets: (window start, count). See [`Budget`].
    budgets: HashMap<(Budget, String), (Instant, u32)>,
    /// Joins with a room code that names no room, per IP: (window start, count).
    pub(crate) room_fails: HashMap<IpAddr, (Instant, u32)>,
    /// The standings of an Arena event, best first (see `State::with_standings`).
    pub(crate) arena_cache: std::cell::RefCell<Option<(u64, Vec<String>)>>,
    /// Start of the latest Arena event whose podium was decided (events close in order).
    pub(crate) arena_closed: u64,
    pub shutting_down: bool,
}

/// How long the answer to `Players` is served again before it is built anew.
const PLAYERS_FRESH: Duration = Duration::from_secs(1);
/// Wrong link codes an IP may try per hour.
const LINK_FAILS_PER_HOUR: u32 = 10;
/// Wrong passwords an IP may try per hour, and wrong passwords one user name takes per hour
/// from everywhere (which slows a guesser who changes address; the account's own devices
/// stay signed in meanwhile, since they hold its token).
const LOGIN_FAILS_PER_HOUR: u32 = 10;
const LOGIN_NAME_FAILS_PER_HOUR: u32 = 30;
/// Wrong room codes an IP may try per hour: plenty for typos, far too few to find rooms
/// by guessing (32⁵ codes).
pub(crate) const ROOM_FAILS_PER_HOUR: u32 = 30;

/// Failures counted in `map` for `ip` within the last hour.
pub(crate) fn fails_in_hour<K: std::hash::Hash + Eq>(map: &HashMap<K, (Instant, u32)>, ip: K, now: Instant) -> u32 {
    match map.get(&ip) {
        Some(&(start, n)) if now.duration_since(start) < Duration::from_secs(3600) => n,
        _ => 0,
    }
}

/// Counts one more failure for `ip` in `map` (hourly windows).
pub(crate) fn count_fail<K: std::hash::Hash + Eq>(map: &mut HashMap<K, (Instant, u32)>, ip: K, now: Instant) {
    let e = map.entry(ip).or_insert((now, 0));
    if now.duration_since(e.0) >= Duration::from_secs(3600) {
        *e = (now, 0);
    }
    e.1 += 1;
}

/// What an account may do only so many times in a while, however many connections it
/// opens (each connection also keeps its own pace, see `ws`): a loop that reconnects to
/// start afresh meets this.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Budget {
    CloudGet,
    CloudPut,
    /// Passwords set or checked: each is a slow hash on the server.
    Password,
    /// Invitations to play sent to other players.
    Invite,
    /// Players put on or taken off the list of friends.
    Friends,
    /// Messages to the developers.
    Feedback,
}

impl Budget {
    /// How many, in how long.
    fn limit(self) -> (u32, Duration) {
        match self {
            Budget::CloudGet => (40, Duration::from_secs(600)),
            Budget::CloudPut => (40, Duration::from_secs(600)),
            Budget::Password => (12, Duration::from_secs(600)),
            Budget::Invite => (20, Duration::from_secs(600)),
            Budget::Friends => (60, Duration::from_secs(600)),
            Budget::Feedback => (5, Duration::from_secs(3600)),
        }
    }
}

impl State {
    /// Whether the account `token` has used up its `what` for now; when not, this one is
    /// counted.
    pub(crate) fn over_budget(&mut self, what: Budget, token: &str) -> bool {
        let now = Instant::now();
        let (max, window) = what.limit();
        let e = self.budgets.entry((what, token.to_string())).or_insert((now, 0));
        if now.duration_since(e.0) >= window {
            *e = (now, 0);
        }
        if e.1 >= max {
            return true;
        }
        e.1 += 1;
        false
    }

    pub fn new(cfg: Arc<Config>, rows: Vec<Row>) -> State {
        let now = Instant::now();
        let mut st = State {
            cfg,
            rng: Rng::new(secure_seed()),
            accounts: HashMap::with_capacity(rows.len()),
            names: HashMap::with_capacity(rows.len()),
            logins: HashMap::new(),
            dirty: HashSet::new(),
            conns: HashMap::new(),
            next_conn: 1,
            per_ip: HashMap::new(),
            signups: HashMap::new(),
            sessions: HashMap::new(),
            activity: HashMap::new(),
            ranked_queue: Vec::new(),
            duo_queue: Vec::new(),
            trio_queue: Vec::new(),
            arena_queue: Vec::new(),
            rooms: HashMap::new(),
            games: HashMap::new(),
            rematches: HashMap::new(),
            rematch_of: HashMap::new(),
            invites: Vec::new(),
            invite_snubs: HashMap::new(),
            invite_pairs: HashMap::new(),
            next_game: 1,
            board: Board::default(),
            unseen_results: HashMap::new(),
            dead: Vec::new(),
            doomed: HashSet::new(),
            online_sent: 0,
            online_at: now,
            housekeeping_at: now,
            link_codes: HashMap::new(),
            link_fails: HashMap::new(),
            login_fails: HashMap::new(),
            login_name_fails: HashMap::new(),
            signups_all: (now, 0),
            players_cache: None,
            budgets: HashMap::new(),
            room_fails: HashMap::new(),
            arena_cache: std::cell::RefCell::new(None),
            arena_closed: 0,
            shutting_down: false,
        };
        let mut rows = rows;
        rows.sort_by_key(|(_, a)| a.profile.since);
        for (token, mut acc) in rows {
            if !is_token(&token) || st.accounts.contains_key(&token) {
                continue;
            }
            // names must stay unique; repair a hand-edited store instead of failing
            if st.names.contains_key(&name_key(&acc.profile.name))
                || acc.profile.name.trim().is_empty()
            {
                let base = sanitize_name(&acc.profile.name).unwrap_or_else(|| "Player".to_string());
                acc.profile.name = st.unique_name(&base);
                st.dirty.insert(token.clone());
            }
            st.names.insert(name_key(&acc.profile.name), token.clone());
            // a user name opens one account: a repeat in a hand-edited store loses its login
            match acc.login.clone() {
                Some(user) if acc.pass.is_some() && !st.logins.contains_key(&user) => {
                    st.logins.insert(user, token.clone());
                }
                None if acc.pass.is_none() => {}
                _ => {
                    acc.login = None;
                    acc.pass = None;
                    st.dirty.insert(token.clone());
                }
            }
            st.accounts.insert(token, acc);
        }
        st.forget_missing_friends();
        st.board.dirty = true;
        st
    }

    // ───────────────────────── connections ─────────────────────────

    /// Admits a new connection, enforcing the per-IP and global caps.
    pub fn register(
        &mut self,
        ip: IpAddr,
        tx: mpsc::Sender<Message>,
        kill: Arc<Notify>,
    ) -> Result<ConnId, ErrorCode> {
        if self.shutting_down || self.conns.len() >= self.cfg.max_conns {
            return Err(ErrorCode::ServerFull);
        }
        let n = self.per_ip.entry(ip).or_insert(0);
        if *n >= self.cfg.max_conns_per_ip {
            return Err(ErrorCode::ServerFull);
        }
        *n += 1;
        let cid = self.next_conn;
        self.next_conn += 1;
        self.conns.insert(
            cid,
            Conn {
                ip,
                tx,
                kill,
                token: None,
            },
        );
        Ok(cid)
    }

    /// Forgets a connection (idempotent). A seat in a match survives for a reconnect.
    pub fn disconnect(&mut self, cid: ConnId) {
        let Some(conn) = self.conns.remove(&cid) else {
            return;
        };
        conn.kill.notify_one();
        if let Some(n) = self.per_ip.get_mut(&conn.ip) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                self.per_ip.remove(&conn.ip);
            }
        }
        if let Some(token) = conn.token
            && self.sessions.get(&token) == Some(&cid)
        {
            self.sessions.remove(&token);
            if let Some(acc) = self.accounts.get(&token) {
                tracing::info!(name = %acc.profile.name, "logout");
            }
            self.leave_rematch(&token);
            match self.activity.get(&token).cloned() {
                Some(Activity::Queue(_)) => {
                    self.queue_remove(&token);
                    self.activity.remove(&token);
                }
                Some(Activity::Room(code)) => self.room_leave(&token, &code, false),
                Some(Activity::Match(id)) => self.game_seats_changed(id),
                None => {}
            }
        }
    }

    /// Disconnects the clients whose outbound buffer overflowed.
    pub fn reap(&mut self) {
        while let Some(cid) = self.dead.pop() {
            if self.conns.contains_key(&cid) {
                tracing::info!("dropping a client whose outbound buffer is full");
            }
            self.disconnect(cid);
        }
    }

    /// Closes every connection (server shutdown).
    pub fn begin_shutdown(&mut self) {
        self.shutting_down = true;
        let frame = Message::Close(Some(CloseFrame {
            code: 1012,
            reason: "server restarting".into(),
        }));
        for c in self.conns.values() {
            let _ = c.tx.try_send(frame.clone());
            c.kill.notify_one();
        }
    }

    pub fn online(&self) -> u32 {
        self.sessions.len() as u32
    }

    pub fn is_online(&self, token: &str) -> bool {
        self.sessions.contains_key(token)
    }

    // ───────────────────────── sending ─────────────────────────

    pub fn send(&mut self, cid: ConnId, msg: &ServerMsg) {
        self.send_raw(cid, encode(msg));
    }

    pub fn send_raw(&mut self, cid: ConnId, m: Message) {
        if let Some(c) = self.conns.get(&cid)
            && c.tx.try_send(m).is_err()
        {
            c.kill.notify_one();
            if !self.dead.contains(&cid) {
                self.dead.push(cid);
            }
        }
    }

    /// Sends to the live session of an account, if any.
    pub fn send_to(&mut self, token: &str, msg: &ServerMsg) {
        if let Some(&cid) = self.sessions.get(token) {
            self.send(cid, msg);
        }
    }

    pub fn fail(&mut self, token: &str, code: ErrorCode) {
        self.send_to(token, &error(code));
    }

    pub fn mark_dirty(&mut self, token: &str) {
        self.dirty.insert(token.to_string());
        self.board.dirty = true;
    }

    // ───────────────────────── dispatch ─────────────────────────

    pub fn handle(&mut self, cid: ConnId, msg: ClientMsg) -> Flow {
        let Some(conn) = self.conns.get(&cid) else {
            return Flow::Close;
        };
        let token = conn.token.clone();
        let flow = match msg {
            ClientMsg::Hello {
                version,
                token: t,
                name,
                country,
                look,
            } => match token {
                // already logged in on this socket: ignore the repeat
                Some(_) => Flow::Continue,
                None => self.hello(cid, version, t, &name, &country, look),
            },
            ClientMsg::Ping { stamp } => {
                self.send(cid, &ServerMsg::Pong { stamp });
                Flow::Continue
            }
            msg => {
                match token {
                    None => self.send(cid, &error(ErrorCode::NotLogged)),
                    Some(t) => self.handle_player(cid, &t, msg),
                }
                Flow::Continue
            }
        };
        self.reap();
        flow
    }

    fn handle_player(&mut self, cid: ConnId, token: &str, msg: ClientMsg) {
        match msg {
            ClientMsg::SetProfile {
                name,
                country,
                look,
            } => self.set_profile(cid, token, &name, &country, look),
            // moving on to something else turns a pending rematch down (a request turned down,
            // a mistyped room code, moves on to nothing)
            ClientMsg::Queue { mode } => {
                self.queue_join(token, mode);
                self.left_for_other(token);
            }
            ClientMsg::CancelQueue => self.queue_cancel(token),
            ClientMsg::CreateRoom { cfg } => {
                self.room_create(token, cfg);
                self.left_for_other(token);
            }
            ClientMsg::JoinRoom { code } => {
                self.room_join(token, &code);
                self.left_for_other(token);
            }
            ClientMsg::RoomAddBot => self.room_add_bot(token),
            ClientMsg::RoomStart => self.room_start(token),
            ClientMsg::LeaveRoom => self.room_leave_request(token),
            ClientMsg::Play { card, take } => self.game_play(token, card, take),
            ClientMsg::Collect { take } => self.game_collect(token, take),
            ClientMsg::Chat { id } => self.game_chat(token, id),
            ClientMsg::Say { text } => self.game_say(token, &text),
            ClientMsg::Rematch { accept } => self.rematch_answer(token, accept),
            ClientMsg::Ready => self.ready(token),
            ClientMsg::Forfeit => self.game_forfeit(token),
            ClientMsg::Leaderboard { scope } => {
                let m = self.leaderboard_msg(scope, Some(token));
                self.send(cid, &m);
            }
            ClientMsg::GetProfile { name } => {
                let found = self
                    .token_named(&name)
                    .and_then(|t| self.accounts.get(&t))
                    .map(|a| a.profile.clone());
                let m = match found {
                    Some(profile) => ServerMsg::Profile { profile },
                    // the protocol has no "not found" code
                    None => error(ErrorCode::BadName),
                };
                self.send(cid, &m);
            }
            ClientMsg::Arena => {
                let info = self.arena_info(token);
                self.send(cid, &ServerMsg::Arena { info });
            }
            ClientMsg::Players => {
                // the list is built and encoded at most once a second, however many ask: it
                // sorts everyone online, under the lock every connection waits on
                let now = Instant::now();
                let m = match &self.players_cache {
                    Some((at, m)) if now.duration_since(*at) < PLAYERS_FRESH => m.clone(),
                    _ => {
                        let m = encode(&self.players_msg());
                        self.players_cache = Some((now, m.clone()));
                        m
                    }
                };
                self.send_raw(cid, m);
            }
            ClientMsg::Invite { name, ranked } => self.invite(token, &name, ranked),
            ClientMsg::InviteCancel => self.invite_cancel(token),
            ClientMsg::InviteAnswer { accept } => self.invite_answer(token, accept),
            ClientMsg::Friends => {
                let m = self.friends_msg(token);
                self.send(cid, &m);
            }
            ClientMsg::AddFriend { name } => self.add_friend(cid, token, &name),
            ClientMsg::RemoveFriend { name } => self.remove_friend(cid, token, &name),
            ClientMsg::LinkCode => self.link_code(cid, token),
            ClientMsg::Redeem { code } => self.redeem(cid, token, &code),
            // need the store or a password hash; answered by the connection task (see
            // `crate::ws`)
            ClientMsg::CloudGet
            | ClientMsg::CloudPut { .. }
            | ClientMsg::SetLogin { .. }
            | ClientMsg::Login { .. }
            | ClientMsg::Feedback { .. }
            | ClientMsg::DeleteAccount => {}
            ClientMsg::Hello { .. } | ClientMsg::Ping { .. } => {}
        }
    }

    /// Issues a code another device can redeem to sign in to this account, replacing any
    /// earlier code of the account.
    fn link_code(&mut self, cid: ConnId, token: &str) {
        let now = Instant::now();
        self.link_codes.retain(|_, (t, exp)| t != token && *exp > now);
        let code = loop {
            let code = secure_code(LINK_CODE_LEN);
            if !self.link_codes.contains_key(&code) {
                break code;
            }
        };
        let secs = LINK_SECONDS;
        self.link_codes.insert(code.clone(), (token.to_string(), now + Duration::from_secs(secs.into())));
        self.send(cid, &ServerMsg::LinkCode { code, secs });
    }

    /// Answers a link code with the token of the account that issued it. Codes are single
    /// use, and wrong guesses are limited per IP.
    fn redeem(&mut self, cid: ConnId, token: &str, raw: &str) {
        let now = Instant::now();
        let Some(ip) = self.conns.get(&cid).map(|c| c.ip) else {
            return;
        };
        if fails_in_hour(&self.link_fails, ip, now) >= LINK_FAILS_PER_HOUR {
            self.send(cid, &error(ErrorCode::RateLimited));
            return;
        }
        let found = clean_link_code(raw).and_then(|code| {
            let (t, exp) = self.link_codes.get(&code)?.clone();
            (exp > now).then_some((code, t))
        });
        match found {
            Some((code, t)) => {
                self.link_codes.remove(&code);
                if t != token {
                    tracing::info!("device linked to an account");
                }
                self.send(cid, &ServerMsg::Linked { token: t });
            }
            None => {
                count_fail(&mut self.link_fails, ip, now);
                self.send(cid, &error(ErrorCode::BadLinkCode));
            }
        }
    }

    /// Whether `user` is free for the account `token` to take (or already its own).
    pub fn login_free(&self, user: &str, token: &str) -> bool {
        self.logins.get(user).is_none_or(|t| t == token)
    }

    /// Gives the account `token` the user name `user` and the password hashed as `phc`.
    /// False when another account took the name meanwhile, or the account is gone.
    pub fn set_login(&mut self, token: &str, user: &str, phc: String) -> bool {
        if !self.login_free(user, token) {
            return false;
        }
        let Some(acc) = self.accounts.get_mut(token) else {
            return false;
        };
        if let Some(old) = acc.login.replace(user.to_string())
            && old != user
        {
            self.logins.remove(&old);
        }
        acc.pass = Some(phc);
        self.logins.insert(user.to_string(), token.to_string());
        self.mark_dirty(token);
        tracing::info!("an account set its user name and password");
        true
    }

    /// The user name of the account `token`, when it has one.
    pub fn login_of(&self, token: &str) -> Option<String> {
        self.accounts.get(token).and_then(|a| a.login.clone())
    }

    /// The account that signs in as `user` and its password hash (`Some(None)`: no such
    /// user name). None when `ip` or the name had too many wrong passwords this hour.
    ///
    /// The attempt counts as a wrong password from now on (`login_ok` takes it back): the
    /// hash takes a while, and attempts still waiting for theirs must count against the limit.
    pub fn login_lookup(&mut self, user: &str, ip: IpAddr) -> Option<Option<(String, String)>> {
        let now = Instant::now();
        if fails_in_hour(&self.login_fails, ip, now) >= LOGIN_FAILS_PER_HOUR
            || fails_in_hour(&self.login_name_fails, user.to_string(), now) >= LOGIN_NAME_FAILS_PER_HOUR
        {
            return None;
        }
        count_fail(&mut self.login_fails, ip, now);
        // only names that exist are worth a counter: made-up ones would fill the map
        if self.logins.contains_key(user) {
            count_fail(&mut self.login_name_fails, user.to_string(), now);
        }
        Some(self.logins.get(user).and_then(|token| {
            let phc = self.accounts.get(token)?.pass.clone()?;
            Some((token.clone(), phc))
        }))
    }

    /// The password was right, or could not be checked (too many hashes under way): the
    /// attempt `login_lookup` counted is taken back.
    pub fn login_ok(&mut self, user: &str, ip: IpAddr) {
        for n in [self.login_fails.get_mut(&ip), self.login_name_fails.get_mut(user)].into_iter().flatten() {
            n.1 = n.1.saturating_sub(1);
        }
    }

    /// Deletes the account of this connection, on the player's request: everything kept about
    /// it here goes now, and what the store holds goes with the next flush. The connection
    /// stays, no longer signed in. Returns false (and says so) during a match.
    pub fn delete_account(&mut self, cid: ConnId) -> bool {
        let Some(token) = self.conns.get(&cid).and_then(|c| c.token.clone()) else {
            self.send(cid, &error(ErrorCode::NotLogged));
            return false;
        };
        match self.activity.get(&token).cloned() {
            Some(Activity::Match(_)) => {
                self.send(cid, &error(ErrorCode::Busy));
                return false;
            }
            Some(Activity::Room(code)) => self.room_leave(&token, &code, false),
            Some(Activity::Queue(_)) => self.queue_remove(&token),
            None => {}
        }
        self.activity.remove(&token);
        self.leave_rematch(&token);
        self.invite_cancel(&token);
        if self.in_invite(&token) {
            self.invite_answer(&token, false);
        }
        self.sessions.remove(&token);
        if let Some(c) = self.conns.get_mut(&cid) {
            c.token = None;
        }
        if let Some(acc) = self.accounts.remove(&token) {
            self.names.remove(&name_key(&acc.profile.name));
            if let Some(user) = acc.login {
                self.logins.remove(&user);
                self.login_name_fails.remove(&user);
            }
        }
        for (other, acc) in &mut self.accounts {
            let before = acc.friends.len() + acc.recent.len();
            acc.friends.retain(|t| *t != token);
            acc.recent.retain(|r| r.token != token);
            if acc.friends.len() + acc.recent.len() != before {
                self.dirty.insert(other.clone());
            }
        }
        self.link_codes.retain(|_, (t, _)| *t != token);
        self.unseen_results.remove(&token);
        self.budgets.retain(|(_, t), _| *t != token);
        self.invite_snubs.retain(|(a, b), _| *a != token && *b != token);
        self.invite_pairs.retain(|(a, b), _| *a != token && *b != token);
        self.arena_cache.replace(None);
        self.players_cache = None;
        self.board.dirty = true;
        self.dirty.remove(&token);
        self.doomed.insert(token);
        tracing::info!("an account was deleted by its player");
        true
    }

    /// The player is now in a queue, a room or a match: a rematch offer they were in is off.
    fn left_for_other(&mut self, token: &str) {
        if self.activity.contains_key(token) {
            self.leave_rematch(token);
        }
    }

    /// `Ready` means "next round" inside a match and "rematch" in a room lobby.
    fn ready(&mut self, token: &str) {
        match self.activity.get(token).cloned() {
            Some(Activity::Match(id)) => self.game_ready(token, id),
            Some(Activity::Room(code)) => self.room_ready(token, &code),
            _ => {}
        }
    }

    // ───────────────────────── accounts ─────────────────────────

    fn hello(
        &mut self,
        cid: ConnId,
        version: u32,
        token: Option<String>,
        name: &str,
        country: &str,
        look: Look,
    ) -> Flow {
        if version != PROTOCOL_VERSION {
            self.send(cid, &error(ErrorCode::Version));
            return Flow::Close;
        }
        if self.shutting_down {
            self.send(cid, &error(ErrorCode::ServerFull));
            return Flow::Close;
        }
        let now = now_secs();
        let known = token.filter(|t| is_token(t) && self.accounts.contains_key(t));
        let token = match known {
            Some(t) => {
                if let Some(acc) = self.accounts.get_mut(&t) {
                    acc.profile.country = clean_country(country);
                    acc.profile.look = look.clean();
                    acc.last_seen = now;
                }
                t
            }
            None => {
                let ip = self.conns.get(&cid).map(|c| c.ip);
                if ip.is_some_and(|ip| !self.allow_signup(ip)) {
                    self.send(cid, &error(ErrorCode::RateLimited));
                    return Flow::Close;
                }
                self.create_account(name, country, look)
            }
        };
        self.mark_dirty(&token);

        // one live session per account: the newest connection wins
        let replaced = match self.sessions.insert(token.clone(), cid) {
            Some(old) if old != cid => {
                self.send(old, &error(ErrorCode::Replaced));
                if let Some(c) = self.conns.get_mut(&old) {
                    c.token = None;
                    c.kill.notify_one();
                }
                true
            }
            _ => false,
        };
        if let Some(c) = self.conns.get_mut(&cid) {
            c.token = Some(token.clone());
        }
        let me = self
            .accounts
            .get(&token)
            .map(|a| a.profile.clone())
            .unwrap_or_default();
        tracing::info!(name = %me.name, replaced, "login");
        let online = self.online();
        let login = self.login_of(&token);
        self.send(
            cid,
            &ServerMsg::Welcome {
                token: token.clone(),
                me,
                online,
                login,
            },
        );

        // a match that ended while offline (e.g. a ranked match lost by abandonment)
        if let Some((_, result)) = self.unseen_results.remove(&token) {
            self.send(cid, &ServerMsg::MatchOver { result });
            if let Some(me) = self.accounts.get(&token).map(|a| a.profile.clone()) {
                self.send(cid, &ServerMsg::Me { me });
            }
        }

        match self.activity.get(&token).cloned() {
            Some(Activity::Match(id)) => self.game_resume(cid, &token, id, !replaced),
            Some(Activity::Room(code)) => self.room_send(&code, &token),
            Some(Activity::Queue(mode)) => self.send(cid, &ServerMsg::Queued { mode }),
            None => {}
        }
        Flow::LoggedIn
    }

    /// Whether `ip` may create an account now; when it may, the account is counted. Besides
    /// each address (an IPv6 /64), an IPv6 /48 may create a few times as many, and every
    /// address together `cfg.new_accounts_per_hour`: accounts are never deleted, so many
    /// addresses (a /48 holds 65 536 networks of /64) must not fill the memory with them.
    fn allow_signup(&mut self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let hour = Duration::from_secs(3600);
        let per_ip = self.cfg.new_accounts_per_ip_hour;
        let site = crate::proxy::site_key(ip);
        let mut checks = vec![(ip, per_ip)];
        if site != ip {
            checks.push((site, per_ip.saturating_mul(4)));
        }
        let all = &mut self.signups_all;
        if now.duration_since(all.0) >= hour {
            *all = (now, 0);
        }
        if all.1 >= self.cfg.new_accounts_per_hour
            || checks.iter().any(|&(key, max)| fails_in_hour(&self.signups, key, now) >= max)
        {
            return false;
        }
        all.1 += 1;
        for (key, _) in checks {
            count_fail(&mut self.signups, key, now);
        }
        true
    }

    fn create_account(&mut self, name: &str, country: &str, look: Look) -> String {
        let token = loop {
            let t = new_token();
            if !self.accounts.contains_key(&t) {
                break t;
            }
        };
        let base =
            sanitize_name(name).unwrap_or_else(|| format!("Player{:04}", self.rng.below(10_000)));
        let name = self.unique_name(&base);
        let now = now_secs();
        let profile = PublicProfile {
            name,
            country: clean_country(country),
            look: look.clean(),
            trophies: START_TROPHIES,
            best_trophies: START_TROPHIES,
            since: now,
            ..Default::default()
        };
        tracing::info!(name = %profile.name, "new account");
        self.names.insert(name_key(&profile.name), token.clone());
        self.accounts.insert(
            token.clone(),
            Account {
                profile,
                last_seen: now,
                ..Default::default()
            },
        );
        token
    }

    /// `base`, or `base` with digits appended when the name is taken (case-insensitive).
    pub fn unique_name(&mut self, base: &str) -> String {
        if !self.names.contains_key(&name_key(base)) {
            return base.to_string();
        }
        for attempt in 0..400u32 {
            let digits = 2 + (attempt / 100) as usize;
            let suffix = format!("{:0digits$}", self.rng.below(10usize.pow(digits as u32)));
            let stem: String = base.chars().take(NAME_MAX - digits).collect();
            let candidate = format!("{}{suffix}", stem.trim_end());
            if !self.names.contains_key(&name_key(&candidate)) {
                return candidate;
            }
        }
        loop {
            let candidate = format!("Player{}", self.rng.next_u64() % 1_000_000_000);
            if !self.names.contains_key(&name_key(&candidate)) {
                return candidate;
            }
        }
    }

    fn set_profile(&mut self, cid: ConnId, token: &str, name: &str, country: &str, look: Look) {
        let Some(name) = sanitize_name(name) else {
            self.send(cid, &error(ErrorCode::BadName));
            return;
        };
        let key = name_key(&name);
        if self.names.get(&key).is_some_and(|owner| owner != token) {
            self.send(cid, &error(ErrorCode::NameTaken));
            return;
        }
        let Some(acc) = self.accounts.get_mut(token) else {
            return;
        };
        let old_key = name_key(&acc.profile.name);
        acc.profile.name = name;
        acc.profile.country = clean_country(country);
        acc.profile.look = look.clean();
        let me = acc.profile.clone();
        if old_key != key {
            self.names.remove(&old_key);
            self.names.insert(key, token.to_string());
        }
        self.mark_dirty(token);
        self.send(cid, &ServerMsg::Me { me });
        if let Some(Activity::Room(code)) = self.activity.get(token).cloned() {
            self.room_refresh_human(&code, token);
        }
    }

    /// The account called `raw` (as typed: case, spaces and symbols are evened out as in
    /// stored names).
    pub fn token_named(&self, raw: &str) -> Option<String> {
        let key = sanitize_name(raw).map(|n| name_key(&n)).unwrap_or_else(|| name_key(raw));
        self.names.get(&key).cloned()
    }

    /// What the account `token` is doing, while it is online.
    pub fn presence_of(&self, token: &str) -> Option<Presence> {
        if !self.is_online(token) {
            return None;
        }
        Some(match self.activity.get(token) {
            Some(Activity::Queue(_)) => Presence::Searching,
            Some(Activity::Room(_)) => Presence::Room,
            Some(Activity::Match(_)) => Presence::Playing,
            None => Presence::Menu,
        })
    }

    /// Who is online and what they are doing, the highest rated first.
    pub fn players_msg(&self) -> ServerMsg {
        let mut players: Vec<OnlinePlayer> = self
            .sessions
            .keys()
            .filter_map(|t| {
                let a = self.accounts.get(t)?;
                Some(OnlinePlayer {
                    name: a.profile.name.clone(),
                    country: a.profile.country.clone(),
                    look: a.profile.look.clone(),
                    trophies: a.profile.trophies,
                    presence: self.presence_of(t)?,
                })
            })
            .collect();
        let total = players.len() as u32;
        players.sort_by(|a, b| b.trophies.cmp(&a.trophies).then_with(|| a.name.cmp(&b.name)));
        players.truncate(PLAYERS_MAX);
        ServerMsg::Players { players, total }
    }

    /// Lower-case names of everybody online (bots avoid them).
    pub fn online_names(&self) -> HashSet<String> {
        self.sessions
            .keys()
            .filter_map(|t| self.accounts.get(t))
            .map(|a| name_key(&a.profile.name))
            .collect()
    }

    // ───────────────────────── timers ─────────────────────────

    /// Runs every `cfg.tick`: matchmaking, clocks, bots, online count.
    pub fn tick(&mut self, now: Instant) {
        self.tick_queues(now);
        self.tick_games(now);
        self.tick_rematches(now);
        self.tick_invites(now);
        if now.duration_since(self.online_at) >= self.cfg.online_interval {
            self.online_at = now;
            let n = self.online();
            if n != self.online_sent {
                self.online_sent = n;
                let m = encode(&ServerMsg::Online { count: n });
                let cids: Vec<ConnId> = self.sessions.values().copied().collect();
                for cid in cids {
                    self.send_raw(cid, m.clone());
                }
            }
        }
        if now.duration_since(self.housekeeping_at) >= Duration::from_secs(60) {
            self.housekeeping_at = now;
            self.signups
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
            self.unseen_results
                .retain(|_, (at, _)| now.duration_since(*at) < UNSEEN_RESULT_TTL);
            self.link_codes.retain(|_, (_, exp)| *exp > now);
            self.link_fails
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
            self.room_fails
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
            self.login_fails
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
            self.login_name_fails
                .retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
            self.budgets.retain(|(what, _), (start, _)| now.duration_since(*start) < what.limit().1);
            self.invite_housekeeping(now);
            self.arena_award();
        }
        self.reap();
    }
}
