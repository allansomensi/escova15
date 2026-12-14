//! Online session: connection lifecycle (including waking the free server), login,
//! matchmaking, rooms, leaderboards and the stream of match messages.

use std::collections::{HashMap, VecDeque};

use escova_core::engine::MatchConfig;
use escova_core::protocol::*;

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
    /// How the last change of name ended, until the profile screen reads it.
    pub renamed: Option<bool>,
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
    /// The player is using this device right now (touched it lately, on the screen): only
    /// then does the sync connect by itself to upload, as that takes the account over from
    /// whichever device had it.
    pub active: bool,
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
    /// The online Arena as last reported, and when it came (seconds of this session).
    pub arena: Option<(ArenaInfo, f64)>,
    /// Podiums the server announced, waiting to be celebrated: (place, points).
    pub podiums: VecDeque<(u8, u32)>,
    /// Who is online as last reported (at most `PLAYERS_MAX`), and when it came (seconds of
    /// this session).
    pub players: Option<(Vec<OnlinePlayer>, f64)>,
    /// When the list of players was last asked for.
    players_asked: f64,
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
}

/// Disconnect after this long without online activity (lets the free server sleep).
const IDLE_DISCONNECT: f32 = 180.0;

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
            renamed: None,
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
            active: true,
            simulated: false,
            seat: None,
            rematch_yes: vec![],
            forfeit_later: false,
            cloud: crate::cloud::Sync::new(),
            arena: None,
            podiums: VecDeque::new(),
            players: None,
            players_asked: f64::NEG_INFINITY,
            invite_out: None,
            invite_in: None,
            invite_ends: VecDeque::new(),
            pending_auth: None,
            lan: None,
            lan_token: None,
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
        self.queued = None;
        self.room = None;
        self.pending = None;
        // a sign-in typed before must not go through on some later connection
        self.pending_auth = None;
        self.invite_out = None;
        self.invite_in = None;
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
        self.send(ClientMsg::SetProfile { name: name.clone(), country: save.profile.country.clone(), look: save.look() });
        self.renaming = Some(name);
        self.renamed = None;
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
        let needed = busy || self.queued.is_some() || self.room.is_some() || self.in_match || self.pending.is_some() || self.inviting();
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
        if self.net.is_none() && self.status == Status::Failed && (self.pending.is_some() || self.in_match || busy) {
            self.retry_in -= dt;
            if self.retry_in <= 0.0 {
                self.open(save);
            }
        }
        if self.net.is_some() && self.idle > IDLE_DISCONNECT && self.is_online() {
            self.disconnect();
            return;
        }
        // progress to upload while offline: connect for it while the player is here (a device
        // that another one took the account from waits until the player comes back to it)
        if self.lan.is_none() && self.net.is_none() && !self.replaced && !self.version_mismatch && self.cloud.wants_connection(dt, save, self.active) {
            self.open(save);
        }
        let mut events = vec![];
        if let Some(n) = &self.net {
            n.set_wait(if self.hidden {
                300
            } else if kept {
                5
            } else {
                40
            });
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
                    let linked = matches!(m, ServerMsg::Linked { .. });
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
                    let was_online = self.status == Status::Online;
                    self.status = if self.replaced || self.version_mismatch { Status::Offline } else { Status::Failed };
                    self.error = Some(reason);
                    self.fails += 1;
                    self.retry_in = if was_online { 1.0 } else { (2.0 * self.fails as f32).min(10.0) };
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
        match m {
            ServerMsg::Welcome { token, me, online, login } => {
                self.status = Status::Online;
                self.players_asked = f64::NEG_INFINITY;
                if save.cloud.login != login {
                    save.cloud.login = login;
                    self.cloud.changed = true;
                }
                self.fails = 0;
                self.players_online = online;
                save.online.token = Some(token);
                save.online.registered = true;
                self.apply_me(me, save);
                let mut out = vec![];
                if self.forfeit_later {
                    out.push(ClientMsg::Forfeit);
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
                    _ => {}
                }
                if matches!(code, ErrorCode::NameTaken | ErrorCode::BadName) && self.renaming.take().is_some() {
                    // refused: nothing was charged and the name stays
                    self.renamed = Some(false);
                }
                if matches!(code, ErrorCode::RoomNotFound | ErrorCode::RoomFull | ErrorCode::RoomPlaying) {
                    self.pending = None;
                }
                self.errors.push_back(code);
            }
            ServerMsg::Online { count } => self.players_online = count,
            ServerMsg::Players { players, total } => {
                self.players_online = total;
                self.players = Some((players, self.time));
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
                self.queued = None;
                self.invite_out = None;
                self.invite_in = None;
                if kind == MatchKind::Arena {
                    self.send(ClientMsg::Arena);
                }
                self.in_match = true;
                self.forfeit_later = false;
                self.seat = Some(seat);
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
                self.queued = None;
                self.in_match = true;
                self.seat = Some(seat);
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
            ServerMsg::CloudSaved { rev, at } => self.cloud.on_saved(rev, at, save),
            // codes are no longer asked for (signing in with a user name and password took
            // their place)
            ServerMsg::LinkCode { .. } => {}
            ServerMsg::LoginSet { user } => {
                save.cloud.login = Some(user);
                self.cloud.changed = true;
                self.cloud.set_login = crate::cloud::Auth::Done;
            }
            ServerMsg::Linked { token } => {
                self.cloud.on_linked(token, save);
                // sign in again as the linked account
                self.disconnect();
                self.ensure(save);
            }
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
            }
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
        if self.renaming.is_some() && !me.name.is_empty() && me.name != save.online.name {
            self.renaming = None;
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

    /// Cloud save: the player kept this device's progress over the account's `remote` (the
    /// pieces owned there are kept too).
    pub fn cloud_keep_local(&mut self, remote: &CloudSave, save: &mut Save) {
        if self.lan.is_some() {
            return;
        }
        crate::cloud::keep_items(save, &remote.data);
        if !self.is_online() {
            // nothing would go out now: the choice waits for the connection
            self.cloud.keep_local_later(remote.rev);
            self.ensure(save);
            return;
        }
        let mut out = vec![];
        self.cloud.keep_local(remote.rev, save, &mut out);
        for m in out {
            self.send(m);
        }
    }

    /// Cloud save: the player took the account's progress (the pieces owned here are kept).
    pub fn cloud_take(&mut self, remote: CloudSave, save: &mut Save) {
        let mut out = vec![];
        self.cloud.adopt(remote, save, &mut out);
        if self.is_online() {
            for m in out {
                self.send(m);
            }
        }
    }

    /// The player came back to this device (from another app, or after a while away): the
    /// account's progress is looked at again, in case another device moved it on. A device
    /// that another one took the account from takes it back now.
    pub fn cloud_wake(&mut self, save: &Save) {
        if self.lan.is_some() || self.asleep || save.online.token.is_none() || save.cloud.login.is_none() {
            return;
        }
        self.replaced = false;
        let mut out = vec![];
        let online = self.is_online();
        self.cloud.wake(&mut out, online);
        for m in out {
            self.send(m);
        }
    }

    /// The game is closing or going to the background: what changed goes to the account now.
    /// True while an upload is on its way.
    pub fn cloud_flush(&mut self, save: &mut Save) -> bool {
        if self.lan.is_some() || !self.is_online() {
            return false;
        }
        let mut out = vec![];
        let waiting = self.cloud.flush(save, &mut out);
        for m in out {
            self.send(m);
        }
        waiting
    }

    /// An upload started by [`Online::cloud_flush`] has not been answered yet.
    pub fn cloud_flushing(&self) -> bool {
        self.lan.is_none() && self.is_online() && self.cloud.flushing()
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
    /// knew of the account is forgotten (the caller resets the progress).
    pub fn sign_out(&mut self) {
        self.disconnect();
        self.cloud.forget_choice();
        self.forfeit_later = false;
        self.status = Status::Offline;
        self.me = None;
        self.players_online = 0;
        self.renaming = None;
        self.renamed = None;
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
