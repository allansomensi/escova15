//! Online session: connection lifecycle (including waking the free server), login,
//! matchmaking, rooms, leaderboards and the stream of match messages.

use std::collections::{HashMap, VecDeque};

use escova_core::engine::MatchConfig;
use escova_core::protocol::*;

use crate::desk::{Errand, Reply};
use crate::net::{server_url, Net, NetEvent};
use crate::save::Save;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not connected and not trying.
    Offline,
    /// Opening the connection (`waking` once it takes long: the server was asleep).
    Connecting,
    /// Connected, waiting for Welcome.
    LoggingIn,
    Online,
    /// Last attempt failed.
    Failed,
}

/// Messages for the match scene.
#[derive(Clone, Debug)]
pub enum MatchMsg {
    Start { kind: MatchKind, cfg: MatchConfig, seat: usize, seats: Vec<SeatInfo> },
    Resume { kind: MatchKind, cfg: MatchConfig, seat: usize, seats: Vec<SeatInfo>, snap: Box<escova_core::engine::Snapshot>, clock: Option<Clock> },
    Game(escova_core::engine::Event),
    Clock(usize, u32),
    Chat(usize, u16),
    /// A typed message from a seat.
    Said(usize, String),
    Seats(Vec<SeatInfo>),
    Over(MatchResult),
    /// The rematch offer after the match, as it stands.
    Rematch(RematchOffer),
    /// The rematch is off.
    RematchOff,
}

/// Something the player asked for that needs the connection.
#[derive(Clone, Debug)]
enum Pending {
    Queue(QueueMode),
    CreateRoom(MatchConfig),
    JoinRoom(String),
}

/// The account's friends and the players it met lately, as the server last told them.
#[derive(Clone, Debug, Default)]
pub struct Friends {
    pub friends: Vec<FriendRow>,
    pub recent: Vec<RecentRow>,
    /// When they came (seconds of this session).
    pub at: f64,
}

/// An invitation to play that waits for its answer: the other player, whether the match is
/// rated, and until when it waits (seconds of this session).
#[derive(Clone, Debug)]
pub struct Invitation {
    pub who: OnlinePlayer,
    pub ranked: bool,
    pub until: f64,
    /// This player said yes: the match is about to start.
    pub accepted: bool,
}

pub struct Online {
    net: Option<Net>,
    pub status: Status,
    /// Seconds spent in the current connection attempt.
    pub connecting_for: f32,
    /// Last failure reason (technical).
    pub error: Option<String>,
    pub me: Option<PublicProfile>,
    pub players_online: u32,
    /// The name asked of the server and not answered yet (a paid change of name).
    pub renaming: Option<String>,
    /// When the change of name was asked (seconds of this session): with no answer for
    /// `RENAME_WAIT` the screen stops waiting.
    renaming_at: f64,
    /// The name last asked for, until the server takes it or refuses it: an acceptance that
    /// comes after the screen stopped waiting (a slow answer, a dropped connection) is still
    /// paid for.
    rename_asked: Option<String>,
    /// How the last change of name ended, until the profile screen reads it.
    pub renamed: Option<bool>,
    /// Why the last change of name did not go through, for the profile screen to say.
    pub rename_refused: Option<ErrorCode>,
    pub queued: Option<QueueMode>,
    pub queued_for: f32,
    pub room: Option<RoomInfo>,
    pub in_match: bool,
    pub inbox: VecDeque<MatchMsg>,
    pub boards: HashMap<Scope, (Vec<RankRow>, Option<RankRow>, u32, f64)>,
    pub profiles: HashMap<String, PublicProfile>,
    /// Errors for the UI to show (consumed by scenes).
    pub errors: VecDeque<ErrorCode>,
    pending: Option<Pending>,
    retry_in: f32,
    fails: u32,
    /// Keep the connection while something needs it; disconnect after a while idle.
    idle: f32,
    ping_t: f32,
    pub rtt_ms: Option<u32>,
    time: f64,
    /// The server replaced this session (same account elsewhere).
    pub replaced: bool,
    /// The phone's app is off the screen for a while: out of the server until it is back
    /// (unless a match or a search keeps it).
    pub asleep: bool,
    /// The phone's app is off the screen (asleep or not yet).
    pub hidden: bool,
    /// A made-up match fed by the screenshot tools (`ESCOVA_GO=online`): no server to lose.
    pub simulated: bool,
    /// This player's seat in the current match, and the seats that already agreed to a
    /// rematch (only someone else's new "yes" is worth a notification).
    seat: Option<usize>,
    rematch_yes: Vec<usize>,
    /// The player left a match while the connection was down: the forfeit goes out once
    /// signed in again, and the match's resume that comes with the sign-in is not taken.
    forfeit_later: bool,
    pub version_mismatch: bool,
    /// The account's cloud save.
    pub cloud: crate::cloud::Sync,
    /// A message to the developers, and the deletion of the account, on their way.
    pub feedback: Errand,
    pub deletion: Errand,
    /// The account was deleted (its token): the game is still to start over.
    pub deleted: Option<Option<String>>,
    /// The online Arena as last reported, and when it came (seconds of this session).
    pub arena: Option<(ArenaInfo, f64)>,
    /// Podiums the server announced, waiting to be celebrated: (place, points).
    pub podiums: VecDeque<(u8, u32)>,
    /// Who is online as last reported (at most `PLAYERS_MAX`), and when it came (seconds of
    /// this session).
    pub players: Option<(Vec<OnlinePlayer>, f64)>,
    /// When the list of players was last asked for.
    players_asked: f64,
    /// The account's friends and the players it met lately (forgotten with the connection:
    /// the next one may be another account's).
    pub friends: Option<Friends>,
    /// When they were last asked for.
    friends_asked: f64,
    /// Friends added or taken off whose answer has not come yet (lower-case name → on the
    /// list): the lists show them so at once.
    friend_wish: HashMap<String, bool>,
    /// Players the server would not add as friends, for the list of friends to say: the
    /// name and why.
    pub friend_refusals: VecDeque<(String, FriendRefusal)>,
    /// The invitation this player sent, and the one they hold.
    pub invite_out: Option<Invitation>,
    pub invite_in: Option<Invitation>,
    /// Invitations that ended without a match, for the screen to tell: the other player's
    /// name, why, and whether this player was the one who invited.
    pub invite_ends: VecDeque<(String, InviteEnd, bool)>,
    /// A user name and password message waiting for the connection.
    pending_auth: Option<ClientMsg>,
    /// A table on the local network (its address) instead of the online server: no account,
    /// nothing of the save goes there and nothing it says changes the save.
    lan: Option<String>,
    /// The identity the table gave this player, for reconnecting to it (never saved).
    lan_token: Option<String>,
    /// Players in the current (or last) match: what the server says of it must fit them.
    players_n: usize,
    /// The stamp of the ping sent after signing in again during a match: the server sends
    /// the match (or its result) before it answers, so an answer with no match before it
    /// means the match is gone (the server restarted).
    probe: Option<u64>,
    /// The match this player was in is gone from the server (it restarted): nothing more
    /// will come of it, and the table should say so and leave.
    pub match_gone: bool,
}

/// Disconnect after this long without online activity (lets the free server sleep).
const IDLE_DISCONNECT: f32 = 180.0;
/// How long a change of name waits for the server's answer (seconds).
const RENAME_WAIT: f64 = 12.0;

/// Seconds to wait before connecting again after `fails` failed attempts in a row: soon
/// after a connection that worked dropped, then doubling up to a cap (short during a match,
/// which the server holds for a while). `jitter` (0 to 1) spreads the attempts of everyone a
/// server restart dropped at once, so they do not all come back in the same instant.
fn retry_delay(fails: u32, was_online: bool, in_match: bool, jitter: f32) -> f32 {
    let first = if was_online { 1.0 } else { 2.0 };
    let cap = if in_match { 6.0 } else { 15.0 };
    let base = (first * 2f32.powi(fails.saturating_sub(1).min(8) as i32)).min(cap);
    base * (0.5 + 0.5 * jitter.clamp(0.0, 1.0))
}

/// A number from 0 to 1 that differs from call to call (no generator to keep for it).
fn jitter() -> f32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    (h.finish() >> 40) as f32 / (1u64 << 24) as f32
}

impl Online {
    pub fn new() -> Online {
        Online {
            net: None,
            status: Status::Offline,
            connecting_for: 0.0,
            error: None,
            me: None,
            players_online: 0,
            renaming: None,
            renaming_at: 0.0,
            rename_asked: None,
            renamed: None,
            rename_refused: None,
            queued: None,
            queued_for: 0.0,
            room: None,
            in_match: false,
            inbox: VecDeque::new(),
            boards: HashMap::new(),
            profiles: HashMap::new(),
            errors: VecDeque::new(),
            pending: None,
            retry_in: 0.0,
            fails: 0,
            idle: 0.0,
            ping_t: 0.0,
            rtt_ms: None,
            time: 0.0,
            replaced: false,
            version_mismatch: false,
            asleep: false,
            hidden: false,
            simulated: false,
            seat: None,
            rematch_yes: vec![],
            forfeit_later: false,
            cloud: crate::cloud::Sync::new(),
            feedback: Errand::default(),
            deletion: Errand::default(),
            deleted: None,
            arena: None,
            podiums: VecDeque::new(),
            players: None,
            players_asked: f64::NEG_INFINITY,
            friends: None,
            friends_asked: f64::NEG_INFINITY,
            friend_wish: HashMap::new(),
            friend_refusals: VecDeque::new(),
            invite_out: None,
            invite_in: None,
            invite_ends: VecDeque::new(),
            pending_auth: None,
            lan: None,
            lan_token: None,
            players_n: 0,
            probe: None,
            match_gone: false,
        }
    }

    /// A session with the table at `url` on the local network.
    pub fn lan(url: String) -> Online {
        Online { lan: Some(url), ..Online::new() }
    }

    /// A session with a table on the local network.
    pub fn is_lan(&self) -> bool {
        self.lan.is_some()
    }

    /// The table on the local network cannot be reached any more (it closed, or the network
    /// went away): several attempts failed in a row.
    pub fn lan_lost(&self) -> bool {
        self.lan.is_some() && self.net.is_none() && self.status == Status::Failed && self.fails >= 3
    }

    pub fn is_online(&self) -> bool {
        self.status == Status::Online
    }

    /// Whether the connection attempt is slow enough to show "waking the server".
    pub fn waking(&self) -> bool {
        matches!(self.status, Status::Connecting | Status::LoggingIn) && self.connecting_for > 3.5
    }

    /// Starts connecting if needed (call when the player opens something online).
    pub fn ensure(&mut self, save: &Save) {
        // in the background (Android) nothing on screen can want a new connection: a list
        // that keeps asking would only wake the radio and the server
        if self.asleep {
            return;
        }
        self.idle = 0.0;
        self.replaced = false;
        if self.net.is_none() {
            self.open(save);
        }
    }

    fn open(&mut self, save: &Save) {
        let url = self.lan.clone().unwrap_or_else(|| server_url(&save.settings.server));
        self.net = Some(Net::connect(url));
        self.status = Status::Connecting;
        self.connecting_for = 0.0;
        self.error = None;
    }

    pub fn disconnect(&mut self) {
        self.net = None;
        self.cloud.on_closed();
        self.status = Status::Offline;
        self.renaming = None;
        // (the next sign-in may be another account's, whose name is not this request's)
        self.rename_asked = None;
        self.queued = None;
        self.room = None;
        self.pending = None;
        // a sign-in typed before must not go through on some later connection
        self.pending_auth = None;
        self.invite_out = None;
        self.invite_in = None;
        self.friends = None;
        self.friend_wish.clear();
        self.friend_refusals.clear();
    }

    /// Invites a player who is online to a match, rated or friendly.
    pub fn invite(&mut self, who: OnlinePlayer, ranked: bool) {
        if !self.is_online() || self.lan.is_some() {
            return;
        }
        #[cfg(target_os = "android")]
        crate::android::ask_notification_permission();
        self.idle = 0.0;
        self.send(ClientMsg::Invite { name: who.name.clone(), ranked });
        // a little longer than the server waits: its word comes first
        self.invite_out = Some(Invitation { who, ranked, until: self.time + f64::from(INVITE_SECONDS) + 4.0, accepted: false });
    }

    /// Takes the invitation back.
    pub fn invite_cancel(&mut self) {
        if self.invite_out.take().is_some() {
            self.send(ClientMsg::InviteCancel);
        }
    }

    /// Answers the invitation this player holds. A "yes" keeps it until the match starts.
    pub fn invite_answer(&mut self, accept: bool) {
        self.idle = 0.0;
        match &mut self.invite_in {
            Some(i) if accept => {
                i.accepted = true;
                i.until = self.time + 8.0;
            }
            Some(_) => self.invite_in = None,
            None => return,
        }
        self.send(ClientMsg::InviteAnswer { accept });
    }

    /// An invitation is waiting, either way (the connection stays for it).
    pub fn inviting(&self) -> bool {
        self.invite_out.is_some() || self.invite_in.is_some()
    }

    pub fn send(&mut self, m: ClientMsg) {
        // before the sign-in only the greeting may go: anything else would reach the server
        // first and come back as "not signed in" (a move is sent again from the resumed match)
        if !self.is_online() && !matches!(m, ClientMsg::Hello { .. }) {
            return;
        }
        if let Some(n) = &self.net {
            n.send(m);
        }
    }

    // ───────────── actions ─────────────

    /// Sends a typed chat message (cleaned as the server will). Returns what the others see.
    /// Sends a reaction (one of the picker's emoji) to the table.
    pub fn react(&mut self, r: char) {
        self.send(ClientMsg::Say { text: r.to_string() });
    }

    /// Gives up the match on the server (now, or as soon as the connection is back).
    pub fn forfeit(&mut self) {
        if self.is_online() {
            self.send(ClientMsg::Forfeit);
        } else {
            self.forfeit_later = true;
        }
        self.in_match = false;
    }

    /// Answers the rematch offer.
    pub fn rematch(&mut self, accept: bool) {
        self.idle = 0.0;
        self.send(ClientMsg::Rematch { accept });
    }

    pub fn queue(&mut self, save: &Save, mode: QueueMode) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        // a phone tells "match found" with a notification when the game is in the background:
        // Android 13 and later ask the player once, the first time it matters
        #[cfg(target_os = "android")]
        crate::android::ask_notification_permission();
        self.ensure(save);
        if self.is_online() {
            self.send(ClientMsg::Queue { mode });
            self.queued = Some(mode);
            self.queued_for = 0.0;
        } else {
            self.pending = Some(Pending::Queue(mode));
            self.queued = Some(mode);
            self.queued_for = 0.0;
        }
    }

    pub fn cancel_queue(&mut self) {
        if self.queued.is_some() {
            if self.is_online() {
                self.send(ClientMsg::CancelQueue);
            }
            self.queued = None;
            self.pending = None;
        }
    }

    pub fn create_room(&mut self, save: &Save, cfg: MatchConfig) {
        self.ensure(save);
        if self.is_online() {
            self.send(ClientMsg::CreateRoom { cfg });
        } else {
            self.pending = Some(Pending::CreateRoom(cfg));
        }
    }

    pub fn join_room(&mut self, save: &Save, code: String) {
        self.ensure(save);
        if self.is_online() {
            self.send(ClientMsg::JoinRoom { code });
        } else {
            self.pending = Some(Pending::JoinRoom(code));
        }
    }

    pub fn leave_room(&mut self) {
        if self.room.take().is_some() {
            self.send(ClientMsg::LeaveRoom);
        }
        if matches!(self.pending, Some(Pending::CreateRoom(_)) | Some(Pending::JoinRoom(_))) {
            self.pending = None;
        }
    }

    pub fn request_board(&mut self, save: &Save, scope: Scope) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        self.ensure(save);
        let fresh = self.boards.get(&scope).is_some_and(|b| self.time - b.3 < 30.0);
        if self.is_online() && !fresh {
            self.send(ClientMsg::Leaderboard { scope: scope.clone() });
            // mark as requested so we don't spam
            let e = self.boards.entry(scope).or_insert((vec![], None, 0, 0.0));
            e.3 = self.time;
        }
    }

    pub fn request_profile(&mut self, name: &str) {
        if self.is_online() && !self.profiles.contains_key(name) {
            self.send(ClientMsg::GetProfile { name: name.to_string() });
        }
    }

    /// Sends the current name/country/look to the server.
    pub fn push_profile(&mut self, save: &Save) {
        if self.is_online() {
            self.send(ClientMsg::SetProfile { name: save.profile.name.clone(), country: save.profile.country.clone(), look: save.look() });
        }
    }

    /// Asks the server for a new name. The coins are charged when it accepts (`renamed`).
    pub fn request_rename(&mut self, save: &Save, name: String) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        if !self.is_online() {
            // nothing would go out: refused now rather than waited on for ever
            self.renamed = Some(false);
            self.rename_refused = Some(ErrorCode::Internal);
            return;
        }
        self.send(ClientMsg::SetProfile { name: name.clone(), country: save.profile.country.clone(), look: save.look() });
        self.rename_asked = Some(name.clone());
        self.renaming = Some(name);
        self.renaming_at = self.time;
        self.renamed = None;
        self.rename_refused = None;
    }

    /// No answer to a change of name (lost with a dropped connection, or a message the server
    /// turned away): the profile screen stops waiting.
    fn rename_wait(&mut self) {
        if self.renaming.is_some() && self.time - self.renaming_at > RENAME_WAIT {
            self.rename_failed(ErrorCode::Internal);
        }
    }

    /// The change of name is not waited on any more: refused (`code`), or with no answer.
    fn rename_failed(&mut self, code: ErrorCode) {
        if self.renaming.take().is_some() {
            self.renamed = Some(false);
            self.rename_refused = Some(code);
        }
    }

    pub fn cancel_pending(&mut self) {
        self.pending = None;
        self.queued = None;
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    // ───────────── per frame ─────────────

    /// Processes network events. `busy` = the UI is showing something online (keeps the
    /// connection alive).
    pub fn update(&mut self, dt: f32, save: &mut Save, busy: bool) {
        self.time += dt as f64;
        if matches!(self.status, Status::Connecting | Status::LoggingIn) {
            self.connecting_for += dt;
        }
        if self.queued.is_some() {
            self.queued_for += dt;
        }
        self.rename_wait();
        let needed = busy || self.queued.is_some() || self.room.is_some() || self.in_match || self.pending.is_some() || self.inviting() || self.feedback.waiting() || self.deletion.waiting();
        // an invitation the server said nothing more about (an older server, a lost message)
        if self.invite_out.as_ref().is_some_and(|i| self.time >= i.until)
            && let Some(i) = self.invite_out.take()
        {
            self.invite_ends.push_back((i.who.name, InviteEnd::Expired, true));
        }
        if self.invite_in.as_ref().is_some_and(|i| self.time >= i.until) {
            self.invite_in = None;
        }
        if needed {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
        let kept = self.in_match || self.queued.is_some() || self.room.is_some() || self.inviting();
        if self.asleep && !kept {
            if self.net.is_some() {
                self.disconnect();
                // back on screen, a screen that wants the connection opens it again at once
                self.status = Status::Failed;
                self.retry_in = 0.0;
            }
            return;
        }
        // retry after failures while something needs the connection (a screen showing
        // something online included: it says it is retrying)
        if self.net.is_none() && self.status == Status::Failed && (self.pending.is_some() || self.in_match || busy || self.feedback.waiting() || self.deletion.waiting()) {
            self.retry_in -= dt;
            if self.retry_in <= 0.0 {
                self.open(save);
            }
        }
        if self.net.is_some() && self.idle > IDLE_DISCONNECT && self.is_online() {
            self.disconnect();
            return;
        }
        // progress to upload while offline: connect for it now and then (never to take the
        // account back from a device that replaced this one)
        if self.lan.is_none() && self.net.is_none() && !self.replaced && !self.version_mismatch && self.cloud.wants_connection(dt, save) {
            self.open(save);
        }
        let mut events = vec![];
        if let Some(n) = &self.net {
            let playing = self.in_match && !self.hidden;
            // a move leaves at once; elsewhere what is sent can wait a little (what comes in
            // never waits), which wakes the phone less often
            n.set_wait(if self.hidden {
                300
            } else if playing {
                5
            } else if kept {
                20
            } else {
                40
            });
            // during a match a dead connection (a phone moving from Wi-Fi to mobile data) is
            // found in seconds and the match resumed, instead of a minute of a frozen table
            if playing {
                n.set_liveness(4000, 15_000);
            } else {
                n.set_liveness(0, crate::net::SILENCE_MS);
            }
            while let Ok(e) = n.rx.try_recv() {
                events.push(e);
            }
        }
        for e in events {
            match e {
                NetEvent::Connected => {
                    self.status = Status::LoggingIn;
                    let p = &save.profile;
                    let hello = ClientMsg::Hello {
                        version: PROTOCOL_VERSION,
                        token: if self.lan.is_some() { self.lan_token.clone() } else { save.online.token.clone() },
                        name: p.name.clone(),
                        country: p.country.clone(),
                        look: save.look(),
                    };
                    self.send(hello);
                }
                NetEvent::Msg(m) => {
                    let linked = matches!(m, ServerMsg::Linked { .. }) && self.cloud.sign_in == crate::cloud::Auth::Waiting;
                    self.handle(m, save);
                    if linked {
                        // what is left came for the account this device just left
                        break;
                    }
                }
                NetEvent::Closed(reason) => {
                    self.net = None;
                    self.pending_auth = None;
                    self.cloud.on_closed();
                    self.feedback.closed();
                    self.deletion.closed();
                    let was_online = self.status == Status::Online;
                    self.status = if self.replaced || self.version_mismatch { Status::Offline } else { Status::Failed };
                    self.error = Some(reason);
                    self.fails += 1;
                    self.probe = None;
                    self.retry_in = retry_delay(self.fails, was_online, self.in_match, jitter());
                    // queues and rooms do not survive a reconnect
                    if self.queued.is_some() && self.pending.is_none() {
                        self.pending = self.queued.map(Pending::Queue);
                    }
                    self.room = None;
                    self.invite_out = None;
                    self.invite_in = None;
                    if self.replaced || self.version_mismatch {
                        self.pending = None;
                        self.queued = None;
                    }
                    break;
                }
            }
        }
        let mut out = vec![];
        let busy = self.in_match || self.queued.is_some() || self.room.is_some();
        if self.lan.is_none() {
            self.cloud.tick(dt, save, self.is_online(), busy, &mut out);
        }
        out.extend(self.feedback.tick(self.time, self.is_online()));
        out.extend(self.deletion.tick(self.time, self.is_online()));
        for m in out {
            self.send(m);
        }
        if self.is_online() {
            self.ping_t += dt;
            if self.ping_t > 10.0 {
                self.ping_t = 0.0;
                let stamp = (self.time * 1000.0) as u64;
                self.send(ClientMsg::Ping { stamp });
            }
        }
    }

    fn handle(&mut self, m: ServerMsg, save: &mut Save) {
        if self.lan.is_some() && !self.lan_handle(&m) {
            return;
        }
        if !self.fits(&m) {
            // a broken (or hostile) server: what does not fit the match is not taken, rather
            // than let the table index out of range or deal endless cards
            eprintln!("ignoring a message that does not fit the match of {} players", self.players_n);
            return;
        }
        if matches!(m, ServerMsg::Resume { .. } | ServerMsg::MatchStart { .. } | ServerMsg::MatchOver { .. }) {
            // the match is there (or its result): the probe has its answer
            self.probe = None;
        }
        match m {
            ServerMsg::Welcome { token, me, online, login } => {
                self.status = Status::Online;
                self.players_asked = f64::NEG_INFINITY;
                self.friends_asked = f64::NEG_INFINITY;
                if save.cloud.login != login {
                    save.cloud.login = login;
                    self.cloud.changed = true;
                }
                self.fails = 0;
                self.players_online = online;
                if save.online.token.as_deref().is_some_and(|t| t != token) {
                    // the server did not know this device's account and made a new one: what
                    // the device knew of the old one's cloud save is not this one's
                    self.cloud.forget_account(save);
                }
                save.online.token = Some(token);
                save.online.registered = true;
                self.apply_me(me, save);
                let mut out = vec![];
                if self.forfeit_later {
                    out.push(ClientMsg::Forfeit);
                } else if self.in_match {
                    // back during a match: its state comes right after this greeting, and
                    // before the answer to this ping (see `probe`)
                    let stamp = (self.time * 1000.0) as u64;
                    self.probe = Some(stamp);
                    out.push(ClientMsg::Ping { stamp });
                }
                self.cloud.on_welcome(&mut out);
                // a user name and password typed while the connection was coming up
                out.extend(self.pending_auth.take());
                for m in out {
                    self.send(m);
                }
                if let Some(p) = self.pending.take() {
                    match p {
                        Pending::Queue(mode) => {
                            self.send(ClientMsg::Queue { mode });
                            self.queued = Some(mode);
                        }
                        Pending::CreateRoom(cfg) => self.send(ClientMsg::CreateRoom { cfg }),
                        Pending::JoinRoom(code) => self.send(ClientMsg::JoinRoom { code }),
                    }
                }
            }
            ServerMsg::Error { code } => {
                match code {
                    ErrorCode::Replaced => {
                        self.replaced = true;
                        self.in_match = false;
                    }
                    ErrorCode::Version => self.version_mismatch = true,
                    // cloud answers stay out of the error queue: the cloud screen shows them
                    ErrorCode::CloudUnavailable => {
                        self.cloud.on_unavailable();
                        return;
                    }
                    ErrorCode::BadLogin if self.cloud.on_auth_error(crate::cloud::Auth::Bad) => return,
                    ErrorCode::LoginTaken if self.cloud.on_auth_error(crate::cloud::Auth::Taken) => return,
                    ErrorCode::RateLimited if self.cloud.on_auth_error(crate::cloud::Auth::Limited) => return,
                    ErrorCode::RateLimited if self.cloud.on_rate_limited() => return,
                    ErrorCode::RateLimited if self.feedback.sent() => {
                        self.feedback.answer(Reply::Limited);
                        return;
                    }
                    ErrorCode::Busy if self.deletion.sent() => {
                        self.deletion.answer(Reply::Busy);
                        return;
                    }
                    _ => {}
                }
                if matches!(code, ErrorCode::NameTaken | ErrorCode::BadName) {
                    // refused: nothing was charged and the name stays (and a late acceptance
                    // of this name cannot come any more)
                    self.rename_asked = None;
                    if self.renaming.is_some() {
                        // the profile screen says it, where the player is
                        self.rename_failed(code);
                        return;
                    }
                }
                if matches!(code, ErrorCode::RateLimited | ErrorCode::Internal | ErrorCode::NotLogged) && self.renaming.is_some() {
                    // likely the answer to the change of name (a server error names no
                    // message): the screen stops waiting, the name asked may still be taken
                    self.rename_failed(code);
                    return;
                }
                if matches!(code, ErrorCode::RoomNotFound | ErrorCode::RoomFull | ErrorCode::RoomPlaying) {
                    self.pending = None;
                }
                if code == ErrorCode::RateLimited && !self.friend_wish.is_empty() {
                    // perhaps a change of friends turned away: the lists show the server's
                    // word again, asked for at once
                    self.friend_wish.clear();
                    self.friends_asked = f64::NEG_INFINITY;
                    if let Some(f) = &mut self.friends {
                        f.at = f64::NEG_INFINITY;
                    }
                }
                self.errors.push_back(code);
            }
            ServerMsg::Online { count } => self.players_online = count,
            ServerMsg::Players { players, total } => {
                self.players_online = total;
                self.players = Some((players, self.time));
            }
            ServerMsg::Friends { friends, recent } => {
                self.friend_wish.clear();
                self.friends = Some(Friends { friends, recent, at: self.time });
            }
            ServerMsg::FeedbackDone { ok } => self.feedback.answer(if ok { Reply::Done } else { Reply::Failed }),
            ServerMsg::AccountDeleted => {
                // nothing of it goes back up: the connection closes, and the game starts over
                // (see `overlays::account_events`)
                self.sign_out();
                self.deleted = Some(save.online.token.take());
            }
            ServerMsg::FriendRefused { name, why } => {
                self.friend_wish.remove(&name.to_lowercase());
                self.friend_refusals.push_back((name, why));
            }
            ServerMsg::Me { me } => self.apply_me(me, save),
            ServerMsg::Queued { mode } => self.queued = Some(mode),
            ServerMsg::QueueLeft => self.queued = None,
            ServerMsg::Room { room } => self.room = Some(room),
            ServerMsg::RoomLeft => self.room = None,
            ServerMsg::MatchStart { seat, ref seats, cfg, .. } | ServerMsg::Resume { seat, ref seats, cfg, .. }
                if seat >= seats.len() || seats.len() != cfg.sanitized().players =>
            {
                // a broken (or hostile) server: refuse the match rather than index out of range
                eprintln!("ignoring a match with seat {seat} of {} for {} players", seats.len(), cfg.players);
                self.errors.push_back(ErrorCode::Internal);
            }
            ServerMsg::MatchStart { kind, cfg, seat, seats } => {
                // (the rules as the server plays them: a server sends them so already)
                let cfg = cfg.sanitized();
                self.queued = None;
                self.invite_out = None;
                self.invite_in = None;
                if kind == MatchKind::Arena {
                    self.send(ClientMsg::Arena);
                }
                self.in_match = true;
                self.match_gone = false;
                self.forfeit_later = false;
                self.seat = Some(seat);
                self.players_n = seats.len();
                self.rematch_yes.clear();
                self.inbox.clear();
                self.inbox.push_back(MatchMsg::Start { kind, cfg, seat, seats });
                // the player may have left the game in the background while searching
                crate::attention::request(crate::i18n::tr("notify_match"), crate::i18n::tr("notify_match_text"));
            }
            ServerMsg::Resume { .. } if self.forfeit_later => {
                // the match the player already left
                self.forfeit_later = false;
            }
            ServerMsg::Resume { kind, cfg, seat, seats, snap, clock } => {
                let cfg = cfg.sanitized();
                self.queued = None;
                self.in_match = true;
                self.match_gone = false;
                self.seat = Some(seat);
                self.players_n = seats.len();
                self.rematch_yes.clear();
                self.inbox.push_back(MatchMsg::Resume { kind, cfg, seat, seats, snap: Box::new(snap), clock });
            }
            ServerMsg::Game { ev } => self.inbox.push_back(MatchMsg::Game(ev)),
            ServerMsg::Clock { player, ms } => self.inbox.push_back(MatchMsg::Clock(player, ms)),
            ServerMsg::Chat { seat, id } => self.inbox.push_back(MatchMsg::Chat(seat, id)),
            ServerMsg::Said { seat, text } => self.inbox.push_back(MatchMsg::Said(seat, text)),
            ServerMsg::Rematch { offer } => {
                // the offer opening, or this player's own "yes" echoed back, asks nothing of them
                let other = offer.accepted.iter().any(|&s| Some(s) != self.seat && !self.rematch_yes.contains(&s));
                if other {
                    crate::attention::request(crate::i18n::tr("notify_rematch"), crate::i18n::tr("notify_rematch_text"));
                }
                self.rematch_yes = offer.accepted.clone();
                self.inbox.push_back(MatchMsg::Rematch(offer));
            }
            ServerMsg::RematchOff => {
                self.rematch_yes.clear();
                self.inbox.push_back(MatchMsg::RematchOff);
            }
            ServerMsg::Seats { seats } => self.inbox.push_back(MatchMsg::Seats(seats)),
            ServerMsg::MatchOver { result } => {
                self.in_match = false;
                self.forfeit_later = false;
                // the Arena line moves with the result, before the standings are asked again
                if let (Some(g), Some((info, _))) = (result.arena, self.arena.as_mut())
                    && let Some(me) = info.me.as_mut()
                {
                    me.points = g.points;
                    me.streak = g.streak;
                    me.rank = g.rank;
                }
                self.inbox.push_back(MatchMsg::Over(result));
            }
            ServerMsg::Leaderboard { scope, rows, me, total } => {
                self.boards.insert(scope, (rows, me, total, self.time));
            }
            ServerMsg::Profile { profile } => {
                self.profiles.insert(profile.name.clone(), profile);
            }
            ServerMsg::Arena { info } => self.arena = Some((info, self.time)),
            ServerMsg::ArenaPodium { place, points, .. } => self.podiums.push_back((place, points)),
            ServerMsg::Cloud { save: remote } => {
                let busy = self.in_match || self.queued.is_some() || self.room.is_some();
                let mut out = vec![];
                self.cloud.on_cloud(remote, save, busy, &mut out);
                for m in out {
                    self.send(m);
                }
            }
            ServerMsg::CloudSaved { rev, at } => {
                let mut out = vec![];
                self.cloud.on_saved(rev, at, save, &mut out);
                for m in out {
                    self.send(m);
                }
            }
            // codes are no longer asked for (signing in with a user name and password took
            // their place)
            ServerMsg::LinkCode { .. } => {}
            ServerMsg::LoginSet { user } => {
                save.cloud.login = Some(user);
                self.cloud.changed = true;
                self.cloud.set_login = crate::cloud::Auth::Done;
            }
            // (a sign-in the player called off, by closing its dialog, does not go through)
            ServerMsg::Linked { token } if self.cloud.sign_in == crate::cloud::Auth::Waiting => {
                self.cloud.on_linked(token, save);
                // sign in again as the linked account
                self.disconnect();
                self.ensure(save);
            }
            ServerMsg::Linked { .. } => {}
            ServerMsg::Invited { from, ranked, secs } => {
                let key = if ranked { "invite_from_rated" } else { "invite_from_friendly" };
                crate::attention::request(crate::i18n::tr("notify_invite"), &crate::i18n::trf(key, &[&from.name]));
                self.invite_in = Some(Invitation { who: from, ranked, until: self.time + f64::from(secs), accepted: false });
            }
            ServerMsg::Inviting { name, secs, .. } => {
                if let Some(i) = self.invite_out.as_mut().filter(|i| i.who.name.eq_ignore_ascii_case(&name)) {
                    i.who.name = name;
                    i.until = self.time + f64::from(secs) + 4.0;
                }
            }
            ServerMsg::InviteOff { name, why } => {
                let same = |i: &Invitation| name.is_empty() || i.who.name.to_lowercase() == name.to_lowercase();
                if self.invite_out.as_ref().is_some_and(same) {
                    self.invite_out = None;
                    self.invite_ends.push_back((name, why, true));
                } else if let Some(i) = self.invite_in.take_if(|i| same(i)) {
                    self.invite_ends.push_back((i.who.name, why, false));
                }
            }
            ServerMsg::Pong { stamp } => {
                let now = (self.time * 1000.0) as u64;
                self.rtt_ms = Some(now.saturating_sub(stamp) as u32);
                if self.probe.take() == Some(stamp) && self.in_match {
                    // signed in again and the server had no match for this player, nor its
                    // result: it restarted and the match is lost
                    self.in_match = false;
                    self.match_gone = true;
                    self.errors.push_back(ErrorCode::NotInMatch);
                }
            }
        }
    }

    /// Whether a message about a match fits it (or, for a room, is one that can be shown):
    /// seats and sides in range, counts no larger than the deck. Everything else fits.
    fn fits(&self, m: &ServerMsg) -> bool {
        let n = self.players_n;
        let seat = |s: usize| s < n;
        match m {
            ServerMsg::Game { ev } => event_fits(ev, n),
            ServerMsg::Clock { player, .. } => seat(*player),
            ServerMsg::Chat { seat: s, .. } | ServerMsg::Said { seat: s, .. } => seat(*s),
            ServerMsg::Seats { seats } => seats.len() == n,
            ServerMsg::Rematch { offer } => offer.accepted.len() <= n && offer.accepted.iter().all(|&s| seat(s)),
            // (a result can come with no match known: one that ended while offline)
            ServerMsg::MatchOver { result } => result.winner_team < if n == 0 { escova_core::rules::MAX_SIDES } else { escova_core::rules::sides(n) },
            ServerMsg::Resume { cfg, snap, clock, .. } => {
                let players = cfg.sanitized().players;
                snapshot_fits(snap, players) && clock.as_ref().is_none_or(|k| k.player < players)
            }
            ServerMsg::Room { room } => room_fits(room),
            _ => true,
        }
    }

    /// At a table on the local network: takes what concerns the table only. Returns whether
    /// the message goes on to the usual handling (the room and the match).
    fn lan_handle(&mut self, m: &ServerMsg) -> bool {
        match m {
            ServerMsg::Welcome { token, me, online, .. } => {
                self.status = Status::Online;
                self.fails = 0;
                self.players_online = *online;
                self.lan_token = Some(token.clone());
                self.me = Some(me.clone());
                if self.forfeit_later {
                    self.send(ClientMsg::Forfeit);
                }
                if let Some(p) = self.pending.take() {
                    match p {
                        Pending::Queue(_) => {}
                        Pending::CreateRoom(cfg) => self.send(ClientMsg::CreateRoom { cfg }),
                        Pending::JoinRoom(code) => self.send(ClientMsg::JoinRoom { code }),
                    }
                }
                false
            }
            ServerMsg::Me { me } => {
                self.me = Some(me.clone());
                false
            }
            // nothing of the account at a table on the local network
            ServerMsg::Cloud { .. } | ServerMsg::CloudSaved { .. } | ServerMsg::LoginSet { .. } | ServerMsg::Linked { .. } | ServerMsg::LinkCode { .. } => false,
            ServerMsg::Leaderboard { .. } | ServerMsg::Arena { .. } | ServerMsg::ArenaPodium { .. } | ServerMsg::Profile { .. } | ServerMsg::Players { .. } => false,
            ServerMsg::Invited { .. } | ServerMsg::Inviting { .. } | ServerMsg::InviteOff { .. } => false,
            ServerMsg::Friends { .. } | ServerMsg::FriendRefused { .. } | ServerMsg::FeedbackDone { .. } | ServerMsg::AccountDeleted => false,
            ServerMsg::Error { code: ErrorCode::CloudUnavailable } => false,
            _ => true,
        }
    }

    fn apply_me(&mut self, me: PublicProfile, save: &mut Save) {
        // the server's own numbers (trophies, record, name) are not progress made on this
        // device: progress that matched the cloud still does after taking them
        let mut clean = crate::cloud::fingerprint(save) == save.cloud.hash;
        // the server took the new name: only now it is paid for. The coins paid are progress
        // made here, to upload: the save is no longer the cloud's
        if (self.renaming.is_some() || self.rename_asked.is_some()) && !me.name.is_empty() && me.name != save.online.name {
            self.renaming = None;
            self.rename_asked = None;
            self.renamed = Some(save.rename(me.name.clone()));
            clean = false;
        }
        save.online.name = me.name.clone();
        save.online.trophies = me.trophies;
        save.online.best_trophies = save.online.best_trophies.max(me.best_trophies);
        save.online.wins = me.wins;
        save.online.losses = me.losses;
        save.tour.online_podiums = me.arena_podiums;
        save.tour.online_arena_best = save.tour.online_arena_best.max(me.arena_best);
        if !me.name.is_empty() && me.name != save.profile.name {
            // the server may have adjusted the name (taken / sanitized)
            save.profile.name = me.name.clone();
        }
        self.me = Some(me);
        if clean && save.cloud.rev != 0 {
            save.cloud.hash = crate::cloud::fingerprint(save);
        }
    }

    /// Asks for the Arena event and its standings (connecting if needed).
    pub fn request_arena(&mut self, save: &Save) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        self.ensure(save);
        if self.is_online() {
            self.send(ClientMsg::Arena);
        }
    }

    /// Keeps the list of who is online fresh while it is on screen: connects (and tries
    /// again every few seconds while the connection is down), then asks again every `every`
    /// seconds.
    pub fn watch_players(&mut self, save: &Save, every: f64) {
        if !self.is_online() {
            if self.net.is_none() && self.time - self.players_asked >= 5.0 {
                self.players_asked = self.time;
                self.ensure(save);
            }
            return;
        }
        let stale = self.players.as_ref().is_none_or(|(_, at)| self.time - at >= every);
        if stale && self.time - self.players_asked >= every.min(4.0) {
            self.players_asked = self.time;
            self.send(ClientMsg::Players);
        }
    }

    /// Keeps the lists of friends and of the players met fresh while they are on screen, as
    /// [`Online::watch_players`] does the list of who is online.
    pub fn watch_friends(&mut self, save: &Save, every: f64) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        if !self.is_online() {
            if self.net.is_none() && self.time - self.friends_asked >= 5.0 {
                self.friends_asked = self.time;
                self.ensure(save);
            }
            return;
        }
        let stale = self.friends.as_ref().is_none_or(|f| self.time - f.at >= every);
        if stale && self.time - self.friends_asked >= every.min(4.0) {
            self.friends_asked = self.time;
            self.send(ClientMsg::Friends);
        }
    }

    /// Whether the player called `name` is on the list of friends, counting the changes
    /// asked for and not answered yet.
    pub fn is_friend(&self, name: &str) -> bool {
        let key = name.trim().to_lowercase();
        match self.friend_wish.get(&key) {
            Some(&on) => on,
            None => self.friends.as_ref().is_some_and(|f| f.friends.iter().any(|r| r.name.to_lowercase() == key)),
        }
    }

    /// Puts the player called `name` on the list of friends, or takes them off. The answer
    /// is the lists again (or, for a name that cannot be added, a refusal in
    /// `friend_refusals`).
    pub fn set_friend(&mut self, name: &str, on: bool) {
        let name = name.trim();
        if !self.is_online() || self.lan.is_some() || name.is_empty() {
            return;
        }
        self.idle = 0.0;
        self.friend_wish.insert(name.to_lowercase(), on);
        let name = name.to_string();
        self.send(if on { ClientMsg::AddFriend { name } } else { ClientMsg::RemoveFriend { name } });
    }

    /// Seconds of this session (the clock the lists are stamped with).
    pub fn clock(&self) -> f64 {
        self.time
    }

    /// Server time now, by the last Arena report (falls back to this computer's clock).
    pub fn arena_now(&self) -> u64 {
        match &self.arena {
            Some((info, at)) => info.now + (self.time - at).max(0.0) as u64,
            None => escova_core::protocol::now_secs(),
        }
    }

    /// Cloud save: asks the server for the account's save again (connecting if needed).
    pub fn cloud_refresh(&mut self, save: &Save) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        self.ensure(save);
        if self.is_online() {
            let mut out = vec![];
            self.cloud.refresh(&mut out);
            for m in out {
                self.send(m);
            }
        }
    }

    /// Cloud save: the game is back on the screen after a while away. Another device may have
    /// played meanwhile: the account's progress is looked at again (never by taking the
    /// account back from a device that replaced this one).
    pub fn cloud_wake(&mut self, save: &Save) {
        if self.lan.is_some() || self.replaced || self.version_mismatch || save.online.token.is_none() {
            return;
        }
        if self.is_online() {
            let mut out = vec![];
            self.cloud.refresh(&mut out);
            for m in out {
                self.send(m);
            }
        } else if self.net.is_none() {
            self.cloud.wake();
        }
    }

    /// Cloud save: sends the progress the account does not have yet, now if the server can
    /// take it (the game closes, or the phone's app leaves the screen). Whether an answer is
    /// still awaited.
    pub fn cloud_flush(&mut self, save: &mut Save) -> bool {
        if self.lan.is_some() || !self.is_online() {
            return false;
        }
        let mut out = vec![];
        let busy = self.cloud.flush(save, &mut out);
        for m in out {
            self.send(m);
        }
        busy
    }

    /// Calls off a sign-in still waiting for its answer (its dialog was closed): should the
    /// answer come, the device stays on its account.
    pub fn cancel_sign_in(&mut self) {
        if self.cloud.sign_in == crate::cloud::Auth::Waiting {
            self.cloud.sign_in = crate::cloud::Auth::Idle;
            if matches!(self.pending_auth, Some(ClientMsg::Login { .. })) {
                self.pending_auth = None;
            }
        }
    }

    /// Gives the account a user name and a password, or changes them.
    /// (Sent as soon as the connection is up: the screen shows it waiting meanwhile.)
    pub fn set_login(&mut self, save: &Save, user: String, pass: String) {
        self.cloud.set_login = crate::cloud::Auth::Waiting;
        self.send_auth(save, ClientMsg::SetLogin { user, pass });
    }

    /// Signs in to an account with its user name and password (as soon as the connection
    /// is up).
    pub fn sign_in(&mut self, save: &Save, user: String, pass: String) {
        self.cloud.sign_in = crate::cloud::Auth::Waiting;
        self.send_auth(save, ClientMsg::Login { user, pass });
    }

    /// Sends a message to the developers (as soon as the connection is up).
    pub fn ask_feedback(&mut self, save: &Save, m: ClientMsg) {
        self.ensure(save);
        self.feedback.ask(m, self.time);
    }

    /// Deletes the account, and everything the server keeps with it.
    pub fn delete_account(&mut self, save: &Save) {
        self.ensure(save);
        self.deletion.ask(ClientMsg::DeleteAccount, self.time);
    }

    fn send_auth(&mut self, save: &Save, m: ClientMsg) {
        // the account's business, never a table on the local network's
        if self.lan.is_some() {
            return;
        }
        self.ensure(save);
        if self.is_online() {
            self.send(m);
        } else {
            self.pending_auth = Some(m);
        }
    }

    /// Leaves the account on this device: the connection closes and everything this session
    /// knew of the account is forgotten (the caller keeps a backup of the progress and
    /// resets it).
    pub fn sign_out(&mut self) {
        self.disconnect();
        self.forfeit_later = false;
        self.status = Status::Offline;
        self.me = None;
        self.players_online = 0;
        self.renaming = None;
        self.rename_asked = None;
        self.renamed = None;
        self.rename_refused = None;
        self.queued = None;
        self.room = None;
        self.in_match = false;
        self.inbox.clear();
        self.boards.clear();
        self.profiles.clear();
        self.errors.clear();
        self.pending = None;
        self.pending_auth = None;
        self.replaced = false;
        self.cloud = crate::cloud::Sync::new();
        self.feedback = Errand::default();
        self.deletion = Errand::default();
        self.arena = None;
        self.podiums.clear();
        self.players = None;
        self.invite_ends.clear();
    }

    pub fn take_error(&mut self) -> Option<ErrorCode> {
        self.errors.pop_front()
    }
}

/// Text for a server error code.
pub fn error_text(code: ErrorCode) -> &'static str {
    use crate::i18n::tr;
    match code {
        ErrorCode::Version => tr("err_version"),
        ErrorCode::NotLogged => tr("err_generic"),
        ErrorCode::BadName => tr("err_bad_name"),
        ErrorCode::NameTaken => tr("err_name_taken"),
        ErrorCode::RoomNotFound => tr("err_room_not_found"),
        ErrorCode::RoomFull => tr("err_room_full"),
        ErrorCode::RoomPlaying => tr("err_room_playing"),
        ErrorCode::NotHost => tr("err_not_host"),
        ErrorCode::BadMove => tr("err_bad_move"),
        ErrorCode::NotInMatch => tr("err_generic"),
        ErrorCode::Busy => tr("err_busy"),
        ErrorCode::RateLimited => tr("err_rate"),
        ErrorCode::Replaced => tr("err_replaced"),
        ErrorCode::ServerFull => tr("err_server_full"),
        ErrorCode::Internal => tr("err_generic"),
        ErrorCode::BadLinkCode => tr("cloud_bad_code"),
        ErrorCode::BadLogin => tr("login_wrong"),
        ErrorCode::LoginTaken => tr("login_taken"),
        ErrorCode::CloudUnavailable => tr("cloud_failed"),
        ErrorCode::ArenaClosed => tr("err_arena_closed"),
    }
}

/// What to tell the player when an invitation ended without a match (None: nothing, they
/// know). `mine`: this player was the one who invited.
pub fn invite_end_text(name: &str, why: InviteEnd, mine: bool) -> Option<String> {
    use crate::i18n::{tr, trf};
    let key = match (why, mine) {
        (InviteEnd::Declined, _) => "invite_declined",
        (InviteEnd::Expired, true) => "invite_expired",
        (InviteEnd::Expired, false) => "invite_missed",
        (InviteEnd::Cancelled, true) => return None,
        (InviteEnd::Cancelled, false) => "invite_cancelled",
        (InviteEnd::Busy, _) => "invite_busy",
        (InviteEnd::Gone, _) => "invite_gone",
        (InviteEnd::Limit, _) => return Some(tr("invite_limit").to_string()),
    };
    (!name.is_empty()).then(|| trf(key, &[&name]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconnecting_backs_off_with_jitter() {
        // soon after a drop, then doubling, capped (shorter during a match)
        assert_eq!(retry_delay(1, true, true, 1.0), 1.0);
        assert_eq!(retry_delay(2, false, true, 1.0), 4.0);
        assert_eq!(retry_delay(3, false, true, 1.0), 6.0);
        assert_eq!(retry_delay(5, false, false, 1.0), 15.0);
        assert_eq!(retry_delay(u32::MAX, false, false, 1.0), 15.0);
        assert_eq!(retry_delay(1, true, false, 0.0), 0.5);
        for _ in 0..100 {
            let j = jitter();
            assert!((0.0..=1.0).contains(&j));
        }
        let spread: std::collections::HashSet<u32> = (0..20).map(|_| (jitter() * 1000.0) as u32).collect();
        assert!(spread.len() > 1, "the attempts are spread");
    }

    fn in_match(o: &mut Online, save: &mut Save) {
        let cfg = MatchConfig::default();
        let seats = vec![SeatInfo::default(), SeatInfo::default()];
        o.status = Status::Online;
        o.handle(ServerMsg::MatchStart { kind: MatchKind::Friendly, cfg, seat: 0, seats }, save);
        assert!(o.in_match);
        o.inbox.clear();
    }

    #[test]
    fn what_does_not_fit_the_match_is_not_taken() {
        let mut save = Save::default();
        let mut o = Online::new();
        in_match(&mut o, &mut save);
        let c = escova_core::card::Card::new(1, escova_core::card::Suit::Cups);
        o.handle(ServerMsg::Game { ev: escova_core::engine::Event::Turn { player: 1 } }, &mut save);
        o.handle(ServerMsg::Game { ev: escova_core::engine::Event::Turn { player: 2 } }, &mut save);
        o.handle(ServerMsg::Game { ev: escova_core::engine::Event::Play { player: 0, card: c, taken: vec![c; 500], escova: false, auto: false } }, &mut save);
        o.handle(ServerMsg::Clock { player: usize::MAX, ms: 1 }, &mut save);
        o.handle(ServerMsg::Chat { seat: 9, id: 0 }, &mut save);
        o.handle(ServerMsg::Said { seat: 2, text: "x".into() }, &mut save);
        o.handle(ServerMsg::Seats { seats: vec![SeatInfo::default(); 7] }, &mut save);
        o.handle(ServerMsg::Rematch { offer: RematchOffer { accepted: vec![0, 5], ms: 1 } }, &mut save);
        assert_eq!(o.inbox.len(), 1, "{:?}", o.inbox);
        assert!(matches!(o.inbox[0], MatchMsg::Game(escova_core::engine::Event::Turn { player: 1 })));
        // a result for a side the match does not have
        let result = |winner_team| MatchResult { winner_team, scores: [0; 3], trophy_delta: 0, trophies: 0, forfeit: false, arena: None, early: false };
        o.handle(ServerMsg::MatchOver { result: result(2) }, &mut save);
        assert!(o.in_match);
        o.handle(ServerMsg::MatchOver { result: result(1) }, &mut save);
        assert!(!o.in_match);
        // a room whose seats do not hold the player
        let room = RoomInfo { code: "ABCDE".into(), cfg: MatchConfig::default(), seats: vec![None, None], host: 0, you: 4 };
        o.handle(ServerMsg::Room { room }, &mut save);
        assert!(o.room.is_none());
        // a match whose rules and seats disagree
        let cfg = MatchConfig { players: 7, ..Default::default() };
        o.handle(ServerMsg::MatchStart { kind: MatchKind::Friendly, cfg, seat: 0, seats: vec![SeatInfo::default(); 7] }, &mut save);
        assert!(!o.in_match);
    }

    #[test]
    fn what_was_asked_of_the_developers_server_is_answered() {
        let (mut o, mut save) = (Online::new(), Save::default());
        o.status = Status::Online;
        save.online.token = Some("a".repeat(32));
        // too many messages: the dialog says it, not the error queue
        o.ask_feedback(&save, ClientMsg::Friends);
        assert!(o.feedback.tick(0.0, true).is_some());
        o.handle(ServerMsg::Error { code: ErrorCode::RateLimited }, &mut save);
        assert_eq!((o.feedback.reply, o.errors.len()), (Reply::Limited, 0));
        o.ask_feedback(&save, ClientMsg::Friends);
        o.handle(ServerMsg::FeedbackDone { ok: true }, &mut save);
        assert_eq!(o.feedback.reply, Reply::Done);
        // during a match the account stays
        o.delete_account(&save);
        assert_eq!(o.deletion.tick(0.0, true), Some(ClientMsg::DeleteAccount));
        o.handle(ServerMsg::Error { code: ErrorCode::Busy }, &mut save);
        assert_eq!(o.deletion.reply, Reply::Busy);
        assert!(save.online.token.is_some() && o.deleted.is_none());
        // once deleted, its token is forgotten with it
        o.handle(ServerMsg::AccountDeleted, &mut save);
        assert_eq!(o.deleted, Some(Some("a".repeat(32))));
        assert!(save.online.token.is_none() && o.status == Status::Offline);
    }

    #[test]
    fn friends_show_as_asked_until_the_server_answers() {
        let mut save = Save::default();
        let mut o = Online::new();
        o.status = Status::Online;
        let row = |name: &str| FriendRow { name: name.into(), friend: true, ..Default::default() };
        o.handle(ServerMsg::Friends { friends: vec![row("Vera")], recent: vec![] }, &mut save);
        assert!(o.is_friend("vera") && !o.is_friend("Zé"));
        // a star pressed shows at once, and the answer has the last word
        o.set_friend("Zé", true);
        o.set_friend("Vera", false);
        assert!(o.is_friend("zé") && !o.is_friend("Vera"));
        o.handle(ServerMsg::Friends { friends: vec![row("Zé")], recent: vec![] }, &mut save);
        assert!(o.is_friend("Zé") && !o.is_friend("Vera"));
        // a name the server would not add is not shown as a friend, and the refusal is told
        o.set_friend("Lucas", true);
        o.handle(ServerMsg::FriendRefused { name: "Lucas".into(), why: FriendRefusal::Bot }, &mut save);
        assert!(!o.is_friend("Lucas"));
        assert_eq!(o.friend_refusals.pop_front(), Some(("Lucas".to_string(), FriendRefusal::Bot)));
        // nothing of one account's friends is left for the next
        o.disconnect();
        assert!(o.friends.is_none() && !o.is_friend("Zé"));
    }

    #[test]
    fn a_change_of_name_is_never_waited_on_for_ever() {
        let mut save = Save { coins: 10 * crate::data::RENAME_PRICE, ..Save::default() };
        save.online.name = "Ana".into();
        save.profile.name = "Ana".into();
        let mut o = Online::new();
        // offline: refused at once
        o.request_rename(&save, "Bia".into());
        assert_eq!((o.renaming.is_some(), o.renamed), (false, Some(false)));
        o.status = Status::Online;
        // a server error that names no message ends the wait; the name may still be taken
        o.request_rename(&save, "Bia".into());
        assert!(o.renaming.is_some() && o.renamed.is_none());
        o.handle(ServerMsg::Error { code: ErrorCode::RateLimited }, &mut save);
        assert_eq!((o.renaming.is_some(), o.renamed.take(), o.rename_refused.take()), (false, Some(false), Some(ErrorCode::RateLimited)));
        let coins = save.coins;
        o.handle(ServerMsg::Me { me: PublicProfile { name: "Bia".into(), ..Default::default() } }, &mut save);
        assert_eq!((o.renamed.take(), save.profile.name.as_str()), (Some(true), "Bia"));
        assert_eq!(save.coins, coins - crate::data::RENAME_PRICE, "a late acceptance is paid for");
        // no answer at all: the wait ends
        o.request_rename(&save, "Carla".into());
        o.time += RENAME_WAIT + 1.0;
        o.rename_wait();
        assert_eq!((o.renaming.is_some(), o.renamed), (false, Some(false)));
        // a name refused is not charged, nor shown later on the home screen
        o.status = Status::Online;
        o.request_rename(&save, "Dora".into());
        o.handle(ServerMsg::Error { code: ErrorCode::NameTaken }, &mut save);
        assert_eq!((o.renamed, o.rename_refused), (Some(false), Some(ErrorCode::NameTaken)));
        assert!(o.errors.is_empty() && o.rename_asked.is_none());
    }

    #[test]
    fn a_match_lost_by_a_server_restart_is_noticed() {
        let mut save = Save::default();
        let mut o = Online::new();
        in_match(&mut o, &mut save);
        // the connection dropped and came back: the server greets, and has no match
        o.status = Status::LoggingIn;
        let welcome = || ServerMsg::Welcome { token: "t".into(), me: PublicProfile::default(), online: 1, login: None };
        o.handle(welcome(), &mut save);
        let stamp = o.probe.expect("a probe after signing in again during a match");
        o.handle(ServerMsg::Pong { stamp }, &mut save);
        assert!(!o.in_match && o.match_gone);
        // with the match there, the probe's answer means nothing
        let mut o = Online::new();
        in_match(&mut o, &mut save);
        o.handle(welcome(), &mut save);
        let stamp = o.probe.expect("probe");
        let mut m = escova_core::engine::Match::new(MatchConfig::default(), 0);
        m.start_round(&mut escova_core::card::Rng::new(1));
        let seats = vec![SeatInfo::default(), SeatInfo::default()];
        o.handle(ServerMsg::Resume { kind: MatchKind::Friendly, cfg: MatchConfig::default(), seat: 0, seats, snap: m.snapshot(Some(0)), clock: None }, &mut save);
        o.handle(ServerMsg::Pong { stamp }, &mut save);
        assert!(o.in_match && !o.match_gone);
    }
}
