//! Messages exchanged between the game client and the online server.
//!
//! Transport: WebSocket text frames, one JSON message per frame. Every message is an
//! internally tagged enum (`{"t": "Variant", ...fields}`).

use serde::{Deserialize, Serialize};

use crate::card::Card;
use crate::engine::{Event, MatchConfig, Snapshot};

/// 3: three-player matches; per-side arrays have three entries.
/// 4: free-text chat (`Say` / `Said`) and instant rematches (`Rematch`). User names and
///    passwords (`SetLogin`, `Login`) came later without a new number: they only add
///    messages, which a client sends when the player asks for them.
/// 5: the sopro (`Collect`, `Event::Collect`, `Snapshot::forgotten`). Invitations (`Invite`,
///    `Invited`) came later without a new number: a client that does not know them never
///    answers one, and it runs out.
/// 6: cloud saves are signed by the game ([`CLOUD_SIGNED`]); the server stores no other.
///    Friends came with it (`Friends`, `AddFriend`, `RemoveFriend`, `FriendRefused`): a list
///    of players kept on the account, and the humans met in online matches lately.
pub const PROTOCOL_VERSION: u32 = 6;
/// Seconds per move in online matches.
pub const TURN_SECONDS: u32 = 20;
/// Largest accepted client frame, in bytes.
pub const MAX_FRAME: usize = 4096;
/// Longest chat message, in characters.
pub const CHAT_MAX: usize = 120;
/// Longest message to the developers (`Feedback`), in characters.
pub const FEEDBACK_MAX: usize = 600;
/// Seconds the players of a finished match have to agree on a rematch.
pub const REMATCH_SECONDS: u32 = 30;
/// Seconds an invitation to play waits for its answer.
pub const INVITE_SECONDS: u32 = 30;
/// Largest cloud save the server keeps (characters of base64, about 9 KB compressed).
pub const CLOUD_MAX: usize = 12_000;
/// What a cloud save's data starts with since the game signs them (protocol 6). The server
/// stores no other since, so one without it was stored before, by a version that did not
/// sign (`.` is not a base64 letter: no older upload starts with it).
pub const CLOUD_SIGNED: &str = "s1.";
/// Largest frame a `CloudPut` may use (the other messages stay under `MAX_FRAME`).
pub const CLOUD_FRAME: usize = CLOUD_MAX + 256;
/// Letters of a device link code and how long it lasts.
pub const LINK_CODE_LEN: usize = 8;
pub const LINK_SECONDS: u32 = 600;
/// Characters of an account's user name and of its password.
pub const LOGIN_MIN: usize = 3;
pub const LOGIN_MAX: usize = 20;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 64;
pub const NAME_MIN: usize = 3;
pub const NAME_MAX: usize = 16;
/// Alphabet of private room codes (no 0/O/1/I to avoid confusion).
pub const ROOM_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub const ROOM_CODE_LEN: usize = 5;
/// Online Arena events start every `ARENA_EVERY` seconds (from 00:00 UTC) and stay open for
/// `ARENA_LENGTH`.
pub const ARENA_EVERY: u64 = 3 * 3600;
pub const ARENA_LENGTH: u64 = 90 * 60;
/// Arena points for a win; from the `ARENA_STREAK_FROM`th win in a row each win is worth one more.
pub const ARENA_WIN_POINTS: u32 = 2;
pub const ARENA_STREAK_FROM: u32 = 3;
/// Rows of the Arena standings sent to the clients.
pub const ARENA_TOP: usize = 10;
/// Most players listed in an answer to `ClientMsg::Players`.
pub const PLAYERS_MAX: usize = 100;
/// Most players on an account's list of friends.
pub const FRIENDS_MAX: usize = 100;
/// Most players kept on an account's list of those it met lately.
pub const RECENT_MAX: usize = 20;

/// The Arena event that `now` falls in or after: (start, end). It is open while
/// `start <= now < end`; the next one starts at `start + ARENA_EVERY`.
pub fn arena_event(now: u64) -> (u64, u64) {
    let start = now - now % ARENA_EVERY;
    (start, start + ARENA_LENGTH)
}

/// Points for an Arena win after `streak` wins in a row.
pub fn arena_win_points(streak: u32) -> u32 {
    ARENA_WIN_POINTS + u32::from(streak + 1 >= ARENA_STREAK_FROM)
}

/// Cosmetics other players can see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub avatar: u16,
    pub frame: u16,
    pub card_back: u16,
    /// Account level (shown in the level badge).
    pub level: u16,
}

/// Highest account level (the client's progression caps there).
pub const LEVEL_MAX: u16 = 60;

impl Look {
    /// The look with every field in a range the client can show: the level no higher than
    /// [`LEVEL_MAX`] and the ids within generous bounds (avatars 0–63 or portraits from
    /// 1000), so a hand-made client cannot show an impossible badge to others or make
    /// them build endless art. Which pieces were earned is the client's business.
    pub fn clean(mut self) -> Look {
        self.level = self.level.min(LEVEL_MAX);
        if !(self.avatar < 64 || (1000..1064).contains(&self.avatar)) {
            self.avatar = 0;
        }
        if self.frame >= 64 {
            self.frame = 0;
        }
        if self.card_back >= 64 {
            self.card_back = 0;
        }
        self
    }
}

/// A player's public profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PublicProfile {
    pub name: String,
    /// ISO 3166-1 alpha-2 code, upper case; may be empty.
    pub country: String,
    pub look: Look,
    pub trophies: i32,
    pub best_trophies: i32,
    pub wins: u32,
    pub losses: u32,
    pub escovas: u32,
    pub streak: u32,
    pub best_streak: u32,
    /// Account creation time (unix seconds).
    pub since: u64,
    /// Online Arena podiums: first, second and third places.
    pub arena_podiums: [u32; 3],
    /// Most points scored in one Arena event.
    pub arena_best: u32,
}

/// What a player who is online is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Presence {
    /// In the menus.
    #[default]
    Menu,
    /// Looking for an opponent.
    Searching,
    /// In a private room's lobby.
    Room,
    /// Playing a match.
    Playing,
}

/// A player connected right now, as the list of who is online shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlinePlayer {
    pub name: String,
    pub country: String,
    pub look: Look,
    pub trophies: i32,
    pub presence: Presence,
}

/// A player on the list of friends, or among those met lately, as they are now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FriendRow {
    pub name: String,
    pub country: String,
    pub look: Look,
    pub trophies: i32,
    /// What they are doing while they are online; `None` while they are not.
    pub online: Option<Presence>,
    /// Whether they are on the asking player's list of friends.
    pub friend: bool,
}

/// A human the asking player met in an online match lately, and how that match went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentRow {
    pub player: FriendRow,
    /// When the match ended (unix seconds).
    pub at: u64,
    pub kind: MatchKind,
    /// Whether the asking player's side won it.
    pub won: bool,
    /// Whether they played on the asking player's side (a Duo partner).
    #[serde(default)]
    pub partner: bool,
}

/// Why a player was not added to the list of friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FriendRefusal {
    /// No player has that name.
    Unknown,
    /// That is the name of one of the computer's players.
    Bot,
    /// That is the asking player's own name.
    Yourself,
    /// The list already holds [`FRIENDS_MAX`] players.
    Full,
}

/// How an invitation to play ended without a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InviteEnd {
    /// The invited player said no.
    Declined,
    /// Nobody answered in time.
    Expired,
    /// The inviter took it back, or went on to something else.
    Cancelled,
    /// The other player is playing, searching, in a room or already answering an invitation.
    Busy,
    /// The other player is not online any more.
    Gone,
    /// These two have played all the rated matches by invitation they may for today.
    Limit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QueueMode {
    /// 1v1, changes trophies.
    Ranked,
    /// 2v2 with random partners, casual.
    Duo,
    /// Three players, each on their own, casual.
    Trio,
    /// 1v1 in the Arena event that is open.
    Arena,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MatchKind {
    Ranked,
    Duo,
    Friendly,
    Trio,
    Arena,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatInfo {
    pub name: String,
    pub country: String,
    pub look: Look,
    pub trophies: i32,
    pub bot: bool,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    Global,
    /// ISO 3166-1 alpha-2 country code.
    Country(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankRow {
    pub pos: u32,
    pub name: String,
    pub country: String,
    pub look: Look,
    pub trophies: i32,
    pub wins: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchResult {
    pub winner_team: usize,
    pub scores: crate::rules::PerSide<u32>,
    /// Trophy change for the receiving player (0 outside ranked).
    pub trophy_delta: i32,
    /// Trophies after the match.
    pub trophies: i32,
    /// The match ended because a player forfeited or left.
    pub forfeit: bool,
    /// What an Arena match scored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arena: Option<ArenaGain>,
    /// Given up before the first round was over: the winner is paid nothing for it (two
    /// accounts cannot farm each other by quitting at once).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
}

/// Arena points won by a match and the player's standing after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaGain {
    pub gained: u32,
    pub points: u32,
    pub streak: u32,
    /// Place in the event's standings (1 = first).
    pub rank: u32,
}

/// One line of the Arena standings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaRow {
    pub rank: u32,
    pub name: String,
    pub country: String,
    pub look: Look,
    pub points: u32,
    pub wins: u32,
    pub played: u32,
    pub streak: u32,
}

/// The Arena event as the server sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaInfo {
    /// Server time (unix seconds) and the event's start and end.
    pub now: u64,
    pub start: u64,
    pub end: u64,
    pub top: Vec<ArenaRow>,
    /// The asking player's line, when they have played in this event.
    pub me: Option<ArenaRow>,
    /// Players with at least one match in this event.
    pub players: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInfo {
    pub code: String,
    pub cfg: MatchConfig,
    pub seats: Vec<Option<SeatInfo>>,
    /// Seat of the host (the only one who can add bots and start).
    pub host: usize,
    /// Seat of the receiving player.
    pub you: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    pub player: usize,
    pub ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    Version,
    NotLogged,
    BadName,
    NameTaken,
    RoomNotFound,
    RoomFull,
    RoomPlaying,
    NotHost,
    BadMove,
    NotInMatch,
    Busy,
    RateLimited,
    /// The same account connected from somewhere else.
    Replaced,
    ServerFull,
    Internal,
    /// A device link code that is wrong or expired.
    BadLinkCode,
    /// Cloud saves are not kept by this server right now, or the save is too big.
    CloudUnavailable,
    /// The Arena is between events.
    ArenaClosed,
    /// Another account already has that user name.
    LoginTaken,
    /// Wrong user name or password, or ones that cannot be used.
    BadLogin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ClientMsg {
    /// First message. `token` = None creates a new account.
    Hello { version: u32, token: Option<String>, name: String, country: String, look: Look },
    SetProfile { name: String, country: String, look: Look },
    Queue { mode: QueueMode },
    CancelQueue,
    CreateRoom { cfg: MatchConfig },
    JoinRoom { code: String },
    /// Host only: fill the next empty seat with a bot.
    RoomAddBot,
    /// Host only: start the match (empty seats are filled with bots).
    RoomStart,
    LeaveRoom,
    Play { card: Card, take: Vec<Card> },
    /// The sopro: collects the 15 the previous player left on the table (`take`: the card
    /// they laid and table cards adding up to 15 with it), before playing a card.
    Collect { take: Vec<Card> },
    /// Quick-chat phrase (index into the client's phrase list).
    Chat { id: u16 },
    /// A chat message typed by the player (see [`clean_chat`]).
    Say { text: String },
    /// Answer to a rematch offer after a ranked, duo or trio match.
    Rematch { accept: bool },
    /// Ready for the next round, or for a rematch in a friendly room.
    Ready,
    /// Leave the current match (counts as a loss in ranked).
    Forfeit,
    Leaderboard { scope: Scope },
    GetProfile { name: String },
    Ping { stamp: u64 },
    /// The account's cloud save (answered with `Cloud`).
    CloudGet,
    /// Stores the progress as revision `base + 1`, if the cloud is still at `base` (0 = no
    /// save yet); otherwise the answer is `Cloud` with the newer save.
    CloudPut { base: u64, data: String },
    /// A code that moves this account to another device (answered with `LinkCode`).
    LinkCode,
    /// Takes over the account of another device with its code (answered with `Linked`).
    Redeem { code: String },
    /// The Arena event and its standings (answered with `Arena`).
    Arena,
    /// Gives this account a user name and a password, or changes them (answered with
    /// `LoginSet`). Any device signed in to the account may do it: there is no e-mail to
    /// recover a password, so a device that still holds the account can set a new one.
    SetLogin { user: String, pass: String },
    /// Signs in to the account with that user name and password (answered with `Linked`).
    Login { user: String, pass: String },
    /// Who is online (answered with `Players`).
    Players,
    /// Invites the player called `name`, who is online and in the menus, to a match of two:
    /// rated like a ranked one, or friendly (answered with `Inviting`, or `InviteOff`). A
    /// player has one invitation out at a time: a new one takes the place of the old.
    Invite { name: String, ranked: bool },
    /// Takes the invitation back.
    InviteCancel,
    /// The invited player's answer to the invitation they hold.
    InviteAnswer { accept: bool },
    /// The list of friends and of the players met lately (answered with `Friends`).
    Friends,
    /// Puts the player called `name` on the list of friends (answered with `Friends`, or
    /// `FriendRefused`). Nobody is asked or told: the list goes one way, like favourites.
    AddFriend { name: String },
    /// Takes the player called `name` off the list of friends (answered with `Friends`).
    RemoveFriend { name: String },
    /// A message to the developers, with the version, the system and the language it was
    /// written from (answered with `FeedbackDone`). A server older than this message does
    /// not answer it: the client gives up after a while.
    Feedback { kind: FeedbackKind, text: String, app: String, platform: String, lang: String },
    /// Deletes this account and everything kept with it, for good (answered with
    /// `AccountDeleted`; `Busy` during a match). As with `Feedback`, an older server does
    /// not answer.
    DeleteAccount,
}

/// What a message to the developers is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FeedbackKind {
    Idea,
    Problem,
    Praise,
}

/// Progress kept on the server for an account: compressed by the client, opaque here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudSave {
    /// Revision, counting up from 1 with every upload.
    pub rev: u64,
    /// When it was uploaded (unix seconds).
    pub at: u64,
    pub data: String,
}

/// Whether `data` can be stored as a cloud save: [`CLOUD_SIGNED`] then base64, not empty,
/// not too long. (The server cannot check the signature, only that the game put one: an
/// upload without it, from a client of its own, is not stored.)
pub fn valid_cloud_data(data: &str) -> bool {
    let Some(body) = data.strip_prefix(CLOUD_SIGNED) else {
        return false;
    };
    !body.is_empty() && data.len() <= CLOUD_MAX && body.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

/// A user name as typed: lower case, None unless it has [`LOGIN_MIN`] to [`LOGIN_MAX`]
/// letters, digits, dots, dashes or underscores.
pub fn clean_login(raw: &str) -> Option<String> {
    let user = raw.trim().to_ascii_lowercase();
    ((LOGIN_MIN..=LOGIN_MAX).contains(&user.len()) && user.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')))
        .then_some(user)
}

/// Whether `pass` can be an account's password: [`PASSWORD_MIN`] to [`PASSWORD_MAX`]
/// characters, none of them a control character.
pub fn valid_password(pass: &str) -> bool {
    (PASSWORD_MIN..=PASSWORD_MAX).contains(&pass.chars().count()) && !pass.chars().any(char::is_control)
}

/// A link code as typed: upper case, without spaces or dashes; None unless it has the right
/// length and letters.
pub fn clean_link_code(raw: &str) -> Option<String> {
    let code: String = raw.chars().filter(|c| !c.is_whitespace() && *c != '-').flat_map(char::to_uppercase).collect();
    (code.len() == LINK_CODE_LEN && code.bytes().all(|b| ROOM_ALPHABET.contains(&b))).then_some(code)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ServerMsg {
    Welcome {
        token: String,
        me: PublicProfile,
        online: u32,
        /// The account's user name, when it has one (see `ClientMsg::SetLogin`).
        #[serde(default)]
        login: Option<String>,
    },
    Error { code: ErrorCode },
    /// Players connected right now (sent periodically).
    Online { count: u32 },
    Me { me: PublicProfile },
    Queued { mode: QueueMode },
    QueueLeft,
    Room { room: RoomInfo },
    RoomLeft,
    MatchStart { kind: MatchKind, cfg: MatchConfig, seat: usize, seats: Vec<SeatInfo> },
    /// Sent instead of `MatchStart` when reconnecting into a match in progress.
    Resume { kind: MatchKind, cfg: MatchConfig, seat: usize, seats: Vec<SeatInfo>, snap: Snapshot, clock: Option<Clock> },
    Game { ev: Event },
    /// Move timer: whose turn it is and how many ms are left.
    Clock { player: usize, ms: u32 },
    Chat { seat: usize, id: u16 },
    /// A chat message from the player at `seat`, already cleaned by the server.
    Said { seat: usize, text: String },
    /// The players of the match that just ended may play again together: who has agreed
    /// so far (bots always agree) and how long the offer lasts. Sent again on each answer.
    Rematch { offer: RematchOffer },
    /// The rematch is off (someone declined, left or the offer ran out).
    RematchOff,
    /// Seat changes (connection lost/back, bot took over).
    Seats { seats: Vec<SeatInfo> },
    MatchOver { result: MatchResult },
    Leaderboard { scope: Scope, rows: Vec<RankRow>, me: Option<RankRow>, total: u32 },
    Profile { profile: PublicProfile },
    Pong { stamp: u64 },
    /// The account's cloud save (None: nothing stored yet). Also the answer to a `CloudPut`
    /// that lost to a newer save.
    Cloud { save: Option<CloudSave> },
    /// A `CloudPut` was stored as this revision.
    CloudSaved { rev: u64, at: u64 },
    /// The code to enter on the other device, and how many seconds it lasts.
    LinkCode { code: String, secs: u32 },
    /// The account the code or the password belonged to: log in again with this token.
    Linked { token: String },
    /// The account now signs in with this user name and the password just sent.
    LoginSet { user: String },
    Arena { info: ArenaInfo },
    /// An Arena event ended with the player on its podium (place 1 to 3).
    ArenaPodium { place: u8, points: u32, start: u64 },
    /// The players online, at most [`PLAYERS_MAX`] of them (the highest rated first), and
    /// how many there are in all.
    Players { players: Vec<OnlinePlayer>, total: u32 },
    /// `from` invites this player to a match, rated or friendly; it waits `secs` seconds.
    Invited { from: OnlinePlayer, ranked: bool, secs: u32 },
    /// This player's invitation reached `name` and waits `secs` seconds for the answer.
    Inviting { name: String, ranked: bool, secs: u32 },
    /// The invitation between this player and `name` is off (to both, but the one who
    /// declined or took it back). When it is accepted, `MatchStart` comes instead.
    InviteOff { name: String, why: InviteEnd },
    /// The asking player's friends (at most [`FRIENDS_MAX`]: those in the menus first, then
    /// the others online, then those offline, each by name) and the humans they met in
    /// online matches lately (at most [`RECENT_MAX`], the latest first, each once).
    Friends { friends: Vec<FriendRow>, recent: Vec<RecentRow> },
    /// `AddFriend` did not add the player called `name`, and why.
    FriendRefused { name: String, why: FriendRefusal },
    /// Whether the message to the developers was kept (`false`: try again later).
    FeedbackDone { ok: bool },
    /// The account is gone; this connection is not signed in any more.
    AccountDeleted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RematchOffer {
    /// Seats that agreed.
    pub accepted: Vec<usize>,
    /// Milliseconds left to answer.
    pub ms: u32,
}

/// Cards in the deck: no count a server sends can be larger.
const DECK: usize = 40;

/// Whether an engine event from a server fits a match of `players` players (2 to 4): seats
/// and sides in range, card counts no larger than the deck. A client acts only on events that
/// fit, so a broken or hostile server (and a table on the local network can be any device
/// there) cannot make it index out of range, overflow a count or loop for ever.
pub fn event_fits(ev: &Event, players: usize) -> bool {
    let seat = |p: usize| p < players;
    let deck = |n: usize| n <= DECK;
    match ev {
        Event::RoundStart { dealer, .. } => seat(*dealer),
        Event::Deal { hands, table, deck_left } => {
            hands.len() == players && hands.iter().all(|h| deck(h.len())) && deck(hands.iter().map(Vec::len).sum::<usize>() + table.len()) && deck(*deck_left)
        }
        // the four table cards make at most two fifteens
        Event::InitialEscova { dealer, count, cards } => seat(*dealer) && *count <= 2 && deck(cards.len()),
        Event::Turn { player } => seat(*player),
        Event::Play { player, taken, .. } | Event::Collect { player, taken, .. } => seat(*player) && deck(taken.len()),
        Event::Leftovers { player, cards } => seat(*player) && deck(cards.len()),
        // (a handful of score lines: cards, coins, the settebello, the primiera…)
        Event::RoundEnd { lines, primiera, .. } => lines.len() <= 16 && primiera.iter().all(|p| deck(p.len())),
        Event::GameEnd { winner, .. } => *winner < crate::rules::sides(players),
    }
}

/// Whether a match snapshot from a server fits a match of `players` players (see
/// [`event_fits`]).
pub fn snapshot_fits(s: &Snapshot, players: usize) -> bool {
    let deck = |n: usize| n <= DECK;
    s.cfg.sanitized().players == players
        && s.turn < players
        && s.dealer < players
        && s.hand_counts.len() == players
        && s.hand_counts.iter().all(|&n| deck(n))
        && deck(s.hand_counts.iter().sum::<usize>() + s.table.len())
        && deck(s.hand.len())
        && deck(s.deck_left)
        && s.captured_counts.iter().all(|&n| deck(n))
        && s.escova_cards.iter().all(|v| deck(v.len()))
}

/// Whether a room from a server is one a client can show: 2 to 4 seats as its rules say,
/// and the host and the receiving player seated in it.
pub fn room_fits(r: &RoomInfo) -> bool {
    let n = r.seats.len();
    r.cfg.sanitized().players == n && r.host < n && r.you < n
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Cleans a player name. Returns `None` when it is too short, too long once trimmed,
/// or contains forbidden words.
pub fn sanitize_name(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut last_space = true;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
            last_space = false;
        }
    }
    let out = out.trim().to_string();
    let n = out.chars().count();
    if !(NAME_MIN..=NAME_MAX).contains(&n) || is_offensive(&out) {
        return None;
    }
    Some(out)
}

/// Very small multilingual blocklist (EN / PT / ES / IT / FR).
const PROFANITY: &[&str] = &[
    "fuck", "shit", "bitch", "cunt", "nigg", "fag", "whore", "slut", "rape", "nazi", "hitler", "porra", "caralh", "buceta",
    "puta", "viado", "cuzao", "merda", "foda", "piroca", "xoxota", "coño", "cono", "joder", "polla", "mierda", "pendej",
    "cabron", "maricon", "verga", "chinga", "cazzo", "stronz", "vaffancul", "troia", "merde", "connard", "salope", "encule",
];

/// Words a name may not pretend to be.
const RESERVED: &[&str] = &["admin", "moderator"];

fn has_profanity(low: &str) -> bool {
    PROFANITY.iter().any(|b| low.contains(b))
}

/// Whether a name is offensive or impersonates staff.
pub fn is_offensive(s: &str) -> bool {
    let low: String = s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    has_profanity(&low) || RESERVED.iter().any(|b| low.contains(b)) || low.contains("pinto")
}

/// The reactions a player can send at the table (the emoji of the picker). Typed messages
/// are not relayed any more: a `Say` goes through only when it is one of these.
pub const REACTIONS: [char; 16] = [
    '\u{1f602}', '\u{1f60d}', '\u{1f60e}', '\u{1f914}', '\u{1f62e}', '\u{1f62d}', '\u{1f621}', '\u{1f62c}',
    '\u{1f973}', '\u{1f92f}', '\u{1f44d}', '\u{1f44f}', '\u{1f64f}', '\u{1f525}', '\u{1f340}', '\u{1f3c6}',
];

/// The reaction a message is, if it is exactly one of [`REACTIONS`].
pub fn reaction(text: &str) -> Option<char> {
    let mut it = text.trim().chars().filter(|&c| c != '\u{fe0f}');
    let c = it.next()?;
    (it.next().is_none() && REACTIONS.contains(&c)).then_some(c)
}

/// Cleans a chat message: no control characters, single spaces, at most [`CHAT_MAX`]
/// characters, offensive words masked with asterisks. `None` when nothing is left.
pub fn clean_chat(raw: &str) -> Option<String> {
    let mut out = Vec::new();
    for word in raw.split_whitespace() {
        let word: String = word.chars().filter(|&c| !invisible(c)).collect();
        if word.is_empty() {
            continue;
        }
        let low: String = word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        if has_profanity(&low) {
            out.push("*".repeat(word.chars().count().min(12)));
        } else {
            out.push(word);
        }
    }
    let text: String = out.join(" ").chars().take(CHAT_MAX).collect();
    let text = text.trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// Cleans a message to the developers: no control or invisible characters, single spaces, at
/// most [`FEEDBACK_MAX`] characters. `None` when nothing is left. (Nothing is masked: only
/// the developers read it.)
pub fn clean_feedback(raw: &str) -> Option<String> {
    let words: Vec<String> = raw
        .split_whitespace()
        .map(|w| w.chars().filter(|&c| !invisible(c)).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect();
    let text: String = words.join(" ").chars().take(FEEDBACK_MAX).collect();
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Control characters, and those that show nothing or turn the text around.
fn invisible(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// Upper-cases and validates a room code.
pub fn clean_room_code(raw: &str) -> Option<String> {
    let code: String = raw.trim().to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() == ROOM_CODE_LEN && code.bytes().all(|b| ROOM_ALPHABET.contains(&b)) { Some(code) } else { None }
}

pub fn clean_country(raw: &str) -> String {
    let c: String = raw.trim().to_uppercase().chars().filter(|c| c.is_ascii_uppercase()).take(2).collect();
    if c.len() == 2 { c } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_kept_in_range() {
        let ok = Look { avatar: 1012, frame: 9, card_back: 15, level: 60 };
        assert_eq!(ok.clone().clean(), ok);
        let bad = Look { avatar: 500, frame: 9000, card_back: 70, level: 65535 }.clean();
        assert_eq!(bad, Look { avatar: 0, frame: 0, card_back: 0, level: LEVEL_MAX });
    }

    #[test]
    fn logins_and_passwords() {
        assert_eq!(clean_login("  Vera.Lima_7 ").as_deref(), Some("vera.lima_7"));
        assert_eq!(clean_login("ab"), None);
        assert_eq!(clean_login(&"a".repeat(LOGIN_MAX + 1)), None);
        assert_eq!(clean_login("vera lima"), None);
        assert_eq!(clean_login("verá"), None);
        assert!(valid_password("correct horse"));
        assert!(valid_password("señal-ção8"));
        assert!(!valid_password("short7!"));
        assert!(!valid_password(&"x".repeat(PASSWORD_MAX + 1)));
        assert!(!valid_password("tab\tinside"));
        // a server that knows no user names still greets
        let old = r#"{"t":"Welcome","token":"t","me":{"name":"A"},"online":1}"#;
        let Ok(ServerMsg::Welcome { login, .. }) = serde_json::from_str(old) else {
            panic!("the old greeting no longer parses")
        };
        assert_eq!(login, None);
    }

    #[test]
    fn names() {
        assert_eq!(sanitize_name("  João   Silva "), Some("João Silva".into()));
        assert_eq!(sanitize_name("ab"), None);
        assert_eq!(sanitize_name("x".repeat(17).as_str()), None);
        assert_eq!(sanitize_name("<b>Ana</b>"), Some("bAnab".into()));
        assert_eq!(sanitize_name("Puta Madre"), None);
    }

    #[test]
    fn arena_events_follow_the_clock() {
        // 2026-12-09 12:16 UTC: inside the 12:00 event
        let t = 1_796_818_560;
        let (start, end) = arena_event(t);
        assert_eq!(start % ARENA_EVERY, 0);
        assert!(start <= t && t < end && end - start == ARENA_LENGTH);
        // after the end, the same event until the next one starts
        assert_eq!(arena_event(end + 5), (start, end));
        assert_eq!(arena_event(start + ARENA_EVERY).0, start + ARENA_EVERY);
        assert_eq!(arena_win_points(0), ARENA_WIN_POINTS);
        assert_eq!(arena_win_points(ARENA_STREAK_FROM - 2), ARENA_WIN_POINTS);
        assert_eq!(arena_win_points(ARENA_STREAK_FROM - 1), ARENA_WIN_POINTS + 1);
    }

    #[test]
    fn link_codes_and_cloud_data() {
        assert_eq!(clean_link_code("abcd-efgh").as_deref(), Some("ABCDEFGH"));
        assert_eq!(clean_link_code(" ABCD EFGH ").as_deref(), Some("ABCDEFGH"));
        assert_eq!(clean_link_code("ABCDEFG"), None);
        assert_eq!(clean_link_code("ABCDEFG0"), None, "0 and O are not in the alphabet");
        assert!(valid_cloud_data("s1.eJzLSM3JyQcABiwCFQ=="));
        assert!(!valid_cloud_data("eJzLSM3JyQcABiwCFQ=="), "not marked as signed");
        assert!(!valid_cloud_data(""));
        assert!(!valid_cloud_data("s1."));
        assert!(!valid_cloud_data("s1.not base64!"));
        assert!(!valid_cloud_data(&format!("s1.{}", "A".repeat(CLOUD_MAX))));
        assert!(valid_cloud_data(&format!("s1.{}", "A".repeat(CLOUD_MAX - 3))));
    }

    #[test]
    fn chat_is_cleaned() {
        assert_eq!(clean_chat("  boa   jogada!\n "), Some("boa jogada!".into()));
        assert_eq!(clean_chat("que merda"), Some("que *****".into()));
        assert_eq!(clean_chat("bem\u{202e}vindo"), Some("bemvindo".into()));
        assert_eq!(clean_chat(" \t "), None);
        assert_eq!(clean_chat(&"a".repeat(500)).unwrap().chars().count(), CHAT_MAX);
        assert_eq!(reaction(" \u{1f525} "), Some('\u{1f525}'));
        assert_eq!(reaction("\u{1f525}\u{1f525}"), None);
        assert_eq!(reaction("hi"), None);
        assert_eq!(reaction(""), None);
        assert_eq!(clean_chat("😀 bravo 👏"), Some("😀 bravo 👏".into()));
        // a name may not say admin, a message may
        assert!(is_offensive("TheAdmin"));
        assert_eq!(clean_chat("ask the admin"), Some("ask the admin".into()));
    }

    #[test]
    fn what_a_server_sends_must_fit_the_match() {
        use crate::card::Rng;
        use crate::engine::{Match, MatchConfig};
        // everything a real match sends fits
        for players in 2..=4 {
            let mut m = Match::new(MatchConfig { players, ..Default::default() }, 0);
            let mut rng = Rng::new(3);
            let mut evs = m.start_round(&mut rng);
            while m.phase == crate::engine::Phase::Playing {
                let p = m.turn;
                let (c, t) = m.ai_move(crate::ai::Level::Hard, &mut rng);
                evs.extend(m.play(p, c, &t, false).unwrap());
            }
            for e in &evs {
                assert!(event_fits(&e.for_viewer(Some(0)), players), "{e:?}");
            }
            assert!(snapshot_fits(&m.snapshot(Some(1)), players));
        }
        let c = Card::new(1, crate::card::Suit::Cups);
        let play = |player| Event::Play { player, card: c, taken: vec![], escova: false, auto: false };
        assert!(event_fits(&play(1), 2));
        assert!(!event_fits(&play(2), 2));
        assert!(!event_fits(&Event::Turn { player: usize::MAX }, 4));
        assert!(!event_fits(&Event::GameEnd { winner: 2, scores: [0; 3] }, 4), "two teams of two");
        assert!(event_fits(&Event::GameEnd { winner: 2, scores: [0; 3] }, 3));
        assert!(!event_fits(&Event::Deal { hands: vec![vec![None; 3]; 3], table: vec![], deck_left: 0 }, 2));
        assert!(!event_fits(&Event::Deal { hands: vec![vec![None; 30]; 2], table: vec![], deck_left: 0 }, 2));
        assert!(!event_fits(&Event::Play { player: 0, card: c, taken: vec![c; 41], escova: false, auto: false }, 2));
        assert!(!event_fits(&Event::InitialEscova { dealer: 0, count: u32::MAX, cards: vec![] }, 2));
        // a snapshot that would deal endless cards, or seat more players than the match has
        let mut m = Match::new(MatchConfig::default(), 0);
        m.start_round(&mut Rng::new(1));
        let good = m.snapshot(Some(0));
        let mut s = good.clone();
        s.hand_counts[1] = usize::MAX;
        assert!(!snapshot_fits(&s, 2));
        let mut s = good.clone();
        s.hand_counts.push(3);
        assert!(!snapshot_fits(&s, 2));
        let mut s = good.clone();
        s.turn = 2;
        assert!(!snapshot_fits(&s, 2));
        assert!(!snapshot_fits(&good, 4), "the rules say two players");
        // rooms
        let seat = Some(SeatInfo::default());
        let room = RoomInfo { code: "ABCDE".into(), cfg: MatchConfig::default(), seats: vec![seat.clone(), None], host: 0, you: 1 };
        assert!(room_fits(&room));
        assert!(!room_fits(&RoomInfo { you: 2, ..room.clone() }));
        assert!(!room_fits(&RoomInfo { host: 7, ..room.clone() }));
        assert!(!room_fits(&RoomInfo { seats: vec![seat; 5], ..room }));
    }

    #[test]
    fn codes() {
        assert_eq!(clean_room_code(" ab2cd "), Some("AB2CD".into()));
        assert_eq!(clean_room_code("AB0CD"), None);
        assert_eq!(clean_country("br"), "BR");
        assert_eq!(clean_country("B"), "");
    }

    #[test]
    fn wire_format() {
        let m = ClientMsg::Play { card: Card::new(7, crate::card::Suit::Coins), take: vec![] };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(s, r#"{"t":"Play","card":6,"take":[]}"#);
        let back: ClientMsg = serde_json::from_str(&s).unwrap();
        assert_eq!(back, m);
        let lb = ClientMsg::Leaderboard { scope: Scope::Country("BR".into()) };
        let s = serde_json::to_string(&lb).unwrap();
        assert_eq!(serde_json::from_str::<ClientMsg>(&s).unwrap(), lb);
        let q: ClientMsg = serde_json::from_str(r#"{"t":"CancelQueue"}"#).unwrap();
        assert_eq!(q, ClientMsg::CancelQueue);
        let r = serde_json::to_string(&ServerMsg::Rematch { offer: RematchOffer { accepted: vec![1], ms: 30_000 } }).unwrap();
        assert_eq!(r, r#"{"t":"Rematch","offer":{"accepted":[1],"ms":30000}}"#);
        assert_eq!(serde_json::to_string(&ClientMsg::Say { text: "oi".into() }).unwrap(), r#"{"t":"Say","text":"oi"}"#);
        assert_eq!(serde_json::to_string(&ClientMsg::Players).unwrap(), r#"{"t":"Players"}"#);
        let p = r#"{"t":"Players","players":[{"name":"Vera","presence":"Playing"}],"total":7}"#;
        let Ok(ServerMsg::Players { players, total }) = serde_json::from_str(p) else { panic!("the list of players no longer parses") };
        assert_eq!((players[0].presence, players[0].name.as_str(), total), (Presence::Playing, "Vera", 7));
        let i = serde_json::to_string(&ClientMsg::Invite { name: "Vera".into(), ranked: true }).unwrap();
        assert_eq!(i, r#"{"t":"Invite","name":"Vera","ranked":true}"#);
        let off = serde_json::to_string(&ServerMsg::InviteOff { name: "Vera".into(), why: InviteEnd::Declined }).unwrap();
        assert_eq!(off, r#"{"t":"InviteOff","name":"Vera","why":"Declined"}"#);
    }

    #[test]
    fn friends_wire_format() {
        assert_eq!(serde_json::to_string(&ClientMsg::Friends).unwrap(), r#"{"t":"Friends"}"#);
        let add = ClientMsg::AddFriend { name: "Vera".into() };
        assert_eq!(serde_json::to_string(&add).unwrap(), r#"{"t":"AddFriend","name":"Vera"}"#);
        for m in [add, ClientMsg::RemoveFriend { name: "Vera Lima".into() }] {
            assert_eq!(serde_json::from_str::<ClientMsg>(&serde_json::to_string(&m).unwrap()).unwrap(), m);
        }
        let vera = FriendRow { name: "Vera".into(), country: "BR".into(), trophies: 840, online: Some(Presence::Room), friend: true, ..Default::default() };
        let ze = FriendRow { name: "Zé".into(), online: None, friend: false, ..Default::default() };
        let m = ServerMsg::Friends {
            friends: vec![vera.clone()],
            recent: vec![
                RecentRow { player: ze, at: 1_796_818_560, kind: MatchKind::Duo, won: true, partner: true },
                RecentRow { player: vera, at: 1_796_818_000, kind: MatchKind::Ranked, won: false, partner: false },
            ],
        };
        let s = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<ServerMsg>(&s).unwrap(), m);
        // offline is a null, and what a row leaves out takes its default
        let short = r#"{"t":"Friends","friends":[{"name":"Vera","online":null}],"recent":[{"player":{"name":"Zé","online":"Playing"},"at":5,"kind":"Arena","won":false}]}"#;
        let Ok(ServerMsg::Friends { friends, recent }) = serde_json::from_str(short) else { panic!("the friends no longer parse") };
        assert_eq!((friends[0].online, friends[0].friend, friends[0].trophies), (None, false, 0));
        assert_eq!((recent[0].player.online, recent[0].kind, recent[0].partner), (Some(Presence::Playing), MatchKind::Arena, false));
        let no = ServerMsg::FriendRefused { name: "Lucas".into(), why: FriendRefusal::Bot };
        let s = serde_json::to_string(&no).unwrap();
        assert_eq!(s, r#"{"t":"FriendRefused","name":"Lucas","why":"Bot"}"#);
        assert_eq!(serde_json::from_str::<ServerMsg>(&s).unwrap(), no);
    }
}
