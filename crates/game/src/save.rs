//! Persistent player data (settings, profile, economy, progression), stored as JSON in the
//! user's application data folder and written atomically.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::data::{Item, Kind, QuestKind};
use crate::i18n::Lang;

mod legacy;

pub const SAVE_VERSION: u32 = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Option<Lang>,
    pub music: f32,
    pub sfx: f32,
    /// The places' own sound (wind, waves, a café): Journey venues.
    pub ambience: f32,
    pub fullscreen: bool,
    /// Show the card value badge on each card.
    pub value_badges: bool,
    /// Calmer effects: no screen shake or flashes.
    pub reduce_motion: bool,
    /// Turn timer in offline matches.
    pub offline_timer: bool,
    /// High contrast: bold card numbers, brighter secondary text.
    pub high_contrast: bool,
    /// Text size: 0 normal, 1 large, 2 larger.
    pub text_size: u8,
    pub server: String,
    /// Graphics: 0 low, 1 medium, 2 high, 3 ultra (`None`: the device's own, see
    /// [`graphics`]).
    pub graphics: Option<u8>,
    /// Smoothed edges (multisampling): taken when the game starts.
    pub antialias: bool,
    /// Back (or Esc) and the exit button on the main menu ask before closing the game.
    pub confirm_exit: bool,
}

/// The graphics level in use: the chosen one, or medium on a phone (cooler, and the battery
/// lasts) and ultra on a computer.
pub fn graphics(st: &Settings) -> u8 {
    st.graphics.unwrap_or(if crate::touch::on() { 1 } else { 3 }).min(3)
}

impl Settings {
    /// What a new game starts with: larger text and fewer animations for who asked the system
    /// for them (the Android app says so, see `MainActivity.java`).
    fn from_system() -> Self {
        Settings::asked(std::env::var("ESCOVA_FONT_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0), std::env::var_os("ESCOVA_REDUCE_MOTION").is_some())
    }

    fn asked(font_scale: f32, reduce_motion: bool) -> Self {
        let text_size = if font_scale >= 1.5 { 2 } else { (font_scale >= 1.15) as u8 };
        Settings { text_size, reduce_motion, ..Settings::default() }
    }
}

/// The text size factor of a [`Settings::text_size`] choice.
pub fn text_scale(size: u8) -> f32 {
    [1.0, 1.15, 1.3][size.min(2) as usize]
}

impl Default for Settings {
    fn default() -> Self {
        Settings { lang: None, music: 0.55, sfx: 0.85, ambience: 0.85, fullscreen: false, value_badges: true, reduce_motion: false, offline_timer: false, high_contrast: false, text_size: 0, server: String::new(), graphics: None, antialias: true, confirm_exit: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub country: String,
    pub avatar: u16,
    pub frame: u16,
    pub back: u16,
    /// The deck (card faces) in play.
    pub deck: u16,
    /// The decks whose courts the player has numbered the Spanish way, 10, 11 and 12 (see
    /// [`crate::data::numbers_courts`]).
    pub spanish_decks: BTreeSet<u16>,
    /// Table theme (None = the venue's own table).
    pub table: Option<u16>,
    pub fx: u16,
    pub created: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Quest {
    pub kind: Option<QuestKind>,
    pub target: u32,
    pub progress: u32,
    pub claimed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Daily {
    /// Day number (UTC) the challenges belong to.
    pub day: u64,
    pub quests: Vec<Quest>,
    /// Replacements used today (the first is free, the next ones cost coins).
    pub rerolls: u32,
    /// Whether today's first win was already paid its bonus.
    pub first_win: bool,
    /// Today's shop deal, chosen when the day began (so buying it does not bring another).
    pub deal: Option<Item>,
    /// Today's visitor on the Journey's map (a character already beaten, with a challenge),
    /// and whether the challenge was met today.
    pub visitor: Option<crate::progress::Visitor>,
    pub visitor_done: bool,
    /// The last days whose challenges were dealt (see [`DAYS_DEALT`]): a day is dealt once,
    /// however the device's clock moves back and forth.
    pub dealt: Vec<u64>,
}

/// Days kept in [`Daily::dealt`].
pub const DAYS_DEALT: usize = 8;

impl Daily {
    /// Notes `day` as dealt, keeping the last [`DAYS_DEALT`].
    pub fn note_dealt(&mut self, day: u64) {
        self.dealt.push(day);
        self.dealt.sort_unstable();
        self.dealt.dedup();
        let extra = self.dealt.len().saturating_sub(DAYS_DEALT);
        self.dealt.drain(..extra);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stats {
    pub matches: u32,
    pub wins: u32,
    pub losses: u32,
    pub escovas: u32,
    pub settebello: u32,
    /// Escovas that took the settebello ("belo escovado").
    pub bello_escovas: u32,
    pub sevens: u32,
    pub coins: u32,
    pub cards: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub master_wins: u32,
    pub hard_wins: u32,
    pub online_wins: u32,
    pub online_matches: u32,
    pub duo_wins: u32,
    pub perfect_wins: u32,
    pub best_round_escovas: u32,
    pub primiera: u32,
    pub friendly_matches: u32,
    /// Matches played at a table on the local network.
    pub lan_matches: u32,
    pub seconds_played: u64,
    pub coins_earned: i64,
    pub items_bought: u32,
    /// Challenges of the day's visitor met.
    pub visits: u32,
    /// Daily challenges claimed.
    pub quests_done: u32,
    /// Most scopas in one match.
    pub best_match_escovas: u32,
    /// Wins against Master without conceding a point.
    pub master_perfect: u32,
    /// Matches against Master won in a row (a loss against Master ends it), and the best run.
    pub master_streak: u32,
    pub best_master_streak: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Journey {
    /// Stars per stage (0..=3).
    pub stars: Vec<u8>,
    pub cleared: Vec<bool>,
    /// Claimed venue star milestones: venue * 3 + milestone.
    pub milestones: BTreeSet<u16>,
    /// Venues whose arrival was celebrated.
    pub seen_venue: u8,
    /// Next stage when the Journey's map was last shown (the portrait walks on from there).
    pub seen_stage: u16,
    /// Journey characters whose album page was opened.
    pub album_seen: BTreeSet<u16>,
    /// Secrets found on the map (see [`crate::data::secret`]).
    pub secrets: BTreeSet<u16>,
    /// Secret masters met at the table (their album page opens) and beaten (their prize
    /// won), by [`crate::data::Hidden::index`].
    pub hidden_met: BTreeSet<u8>,
    pub hidden_beaten: BTreeSet<u8>,
}

impl Journey {
    pub fn fix(&mut self) {
        self.stars.resize(crate::data::JOURNEY.len(), 0);
        self.cleared.resize(crate::data::JOURNEY.len(), false);
    }

    /// Highest venue reached.
    pub fn venue(&self) -> u8 {
        let per = crate::data::STAGES_PER_VENUE;
        let mut v = 0u8;
        while (v as usize + 1) * per <= self.cleared.len() && self.cleared[(v as usize + 1) * per - 1] && (v + 1) < crate::data::VENUE_COUNT {
            v += 1;
        }
        v
    }

    /// Next stage to play (first not cleared), clamped to the last stage.
    pub fn next_stage(&self) -> usize {
        self.cleared.iter().position(|c| !c).unwrap_or(self.cleared.len().saturating_sub(1))
    }

    pub fn finished(&self) -> bool {
        self.cleared.iter().all(|&c| c)
    }

    /// Characters met (stage won) whose album page is still unread.
    pub fn album_new(&self) -> u32 {
        self.cleared.iter().enumerate().filter(|&(i, &c)| c && !self.album_seen.contains(&(i as u16))).count() as u32
    }

    pub fn total_stars(&self) -> u32 {
        self.stars.iter().map(|&s| s as u32).sum()
    }

    pub fn venue_stars(&self, v: u8) -> u32 {
        let per = crate::data::STAGES_PER_VENUE;
        self.stars.iter().skip(v as usize * per).take(per).map(|&s| s as u32).sum()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct OnlineSave {
    pub token: Option<String>,
    /// Cached profile from the server.
    pub name: String,
    /// Rating points.
    pub trophies: i32,
    pub best_trophies: i32,
    pub wins: u32,
    pub losses: u32,
    /// League tiers whose first-reach reward was given.
    pub leagues_rewarded: BTreeSet<u8>,
    /// Name accepted by the server at least once.
    pub registered: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MatchRecord {
    pub when: u64,
    /// "journey", "practice", "ranked", "duo", "friendly".
    pub mode: String,
    pub opponent: String,
    pub won: bool,
    pub scores: [u32; 2],
    pub trophies: i32,
}

/// One personal best and the match it came from.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Record {
    pub value: u32,
    pub when: u64,
    /// Mode key, as in [`MatchRecord::mode`].
    pub mode: String,
    pub opponent: String,
    /// Points the match was played to.
    pub target: u32,
}

impl Record {
    /// Set in a match no longer than today's (every match is played to 15 points now).
    pub fn current(&self) -> bool {
        self.target <= escova_core::engine::TARGET
    }
}

/// Personal bests, set by finished matches (never by forfeits or the tutorial).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Records {
    /// Most escovas in one match.
    pub escovas_match: Option<Record>,
    /// Most escovas in one round.
    pub escovas_round: Option<Record>,
    /// Most points in one match.
    pub high_score: Option<Record>,
    /// Widest winning margin.
    pub margin: Option<Record>,
    /// Longest run of wins in a row.
    pub streak: Option<Record>,
    /// Fastest win (seconds), for each points target.
    pub fastest: BTreeMap<u32, Record>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PracticeCfg {
    pub level: u8,
    pub target: u32,
    pub players: usize,
    /// The "most sevens" point of older versions (no longer a rule; kept so they load).
    pub sevens: bool,
    /// Cards dealt to each player in 2 vs 2: 3, 9 or 10.
    pub hand: usize,
    /// Coins put at stake on each quick match (0: played for nothing but the usual coins).
    pub stake: i64,
}

impl Default for PracticeCfg {
    fn default() -> Self {
        PracticeCfg { level: 1, target: escova_core::engine::TARGET, players: 2, sevens: false, hand: 3, stake: 0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub version: u32,
    pub settings: Settings,
    pub profile: Profile,
    pub onboarded: bool,
    pub tutorial_done: bool,
    /// Whether the tutorial's one-time reward was paid (it can be replayed, for nothing).
    pub tutorial_paid: bool,
    /// Hints already shown (by key).
    pub hints: BTreeSet<String>,
    pub coins: i64,
    pub xp: u32,
    pub level: u32,
    pub owned: BTreeSet<Item>,
    /// Items not looked at yet in the collection.
    pub fresh: BTreeSet<Item>,
    pub daily: Daily,
    /// The event of the week, and the seals of the past ones.
    pub event: crate::event::EventSave,
    /// Claimed tiers per achievement index.
    pub ach: BTreeMap<u16, u8>,
    pub stats: Stats,
    pub journey: Journey,
    pub online: OnlineSave,
    pub history: VecDeque<MatchRecord>,
    pub practice: PracticeCfg,
    /// Countries faced online (for the globetrotter achievement).
    pub countries_met: BTreeSet<String>,
    pub records: Records,
    /// What the last check for a new version found (builds outside the Store).
    pub updates: crate::update::Updates,
    /// What this device knows of the account's cloud save.
    pub cloud: crate::cloud::CloudMeta,
    /// Cups, Arenas and the trophies they gave.
    pub tour: crate::tour::Tournaments,
    /// The computer players met offline, by name: they remember how the last match went.
    pub rivals: BTreeMap<String, Rival>,
}

/// What a computer player remembers of the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rival {
    /// Matches played against them.
    pub met: u32,
    /// Matches the player won against them.
    pub beaten: u32,
    /// Whether the player won the last one.
    pub last_won: bool,
}

/// How many rivals the save remembers (the least met are forgotten first).
const RIVALS_KEPT: usize = 96;

impl Save {
    /// A match against the computer player `name` ended.
    pub fn met_rival(&mut self, name: &str, won: bool) {
        if name.is_empty() {
            return;
        }
        let r = self.rivals.entry(name.to_string()).or_default();
        r.met = r.met.saturating_add(1);
        r.beaten = r.beaten.saturating_add(won as u32);
        r.last_won = won;
        while self.rivals.len() > RIVALS_KEPT {
            let Some(least) = self.rivals.iter().filter(|(n, _)| n.as_str() != name).min_by_key(|(_, r)| r.met).map(|(n, _)| n.clone()) else { break };
            self.rivals.remove(&least);
        }
    }
}

impl Default for Save {
    fn default() -> Self {
        let mut s = Save {
            version: SAVE_VERSION,
            settings: Settings::from_system(),
            profile: Profile::default(),
            onboarded: false,
            tutorial_done: false,
            tutorial_paid: false,
            hints: BTreeSet::new(),
            coins: 100,
            xp: 0,
            level: 1,
            owned: BTreeSet::new(),
            fresh: BTreeSet::new(),
            daily: Daily::default(),
            event: Default::default(),
            ach: BTreeMap::new(),
            stats: Stats::default(),
            journey: Journey::default(),
            online: OnlineSave::default(),
            history: VecDeque::new(),
            practice: PracticeCfg::default(),
            countries_met: BTreeSet::new(),
            records: Records::default(),
            updates: Default::default(),
            cloud: Default::default(),
            tour: Default::default(),
            rivals: BTreeMap::new(),
        };
        s.fix();
        s
    }
}

impl Save {
    /// Repairs invariants after loading (new content, resized arrays).
    pub fn fix(&mut self) {
        // version 3 made coins scarcer and the shop dearer: what was saved under the old
        // prices keeps its worth
        if self.version < 3 {
            self.coins = self.coins * 3 / 2;
        }
        self.tour.fix(self.version);
        // (a save from a newer version keeps its number: its migrations must not run again
        // when that version reads it back)
        self.version = self.version.max(SAVE_VERSION);
        self.journey.fix();
        for it in Item::all() {
            if it.source() == crate::data::Source::Start {
                self.owned.insert(it);
            }
        }
        self.owned.retain(|it| it.id < it.kind.count());
        self.fresh.retain(|it| it.id < it.kind.count());
        self.level = self.level.clamp(1, crate::data::MAX_LEVEL);
        let fixes = [
            (Kind::Avatar, &mut self.profile.avatar),
            (Kind::Frame, &mut self.profile.frame),
            (Kind::Back, &mut self.profile.back),
            (Kind::Deck, &mut self.profile.deck),
            (Kind::Fx, &mut self.profile.fx),
        ];
        for (k, v) in fixes {
            if !self.owned.contains(&Item::new(k, *v)) {
                *v = 0;
            }
        }
        if let Some(t) = self.profile.table
            && !self.owned.contains(&Item::new(Kind::Table, t)) {
                self.profile.table = None;
            }
        self.profile.spanish_decks.retain(|&d| d < Kind::Deck.count() && crate::data::numbers_courts(d));
        while self.history.len() > 30 {
            self.history.pop_back();
        }
    }

    pub fn owns(&self, it: Item) -> bool {
        self.owned.contains(&it)
    }

    pub fn look(&self) -> escova_core::protocol::Look {
        escova_core::protocol::Look { avatar: self.profile.avatar, frame: self.profile.frame, card_back: self.profile.back, level: self.level as u16 }
    }
}

/// Folder for the save file. A build from the sources keeps its own, apart from the
/// official game's: their seals differ (see [`crate::seal`]), and each would take the
/// other's files for damaged ones.
pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("ESCOVA_DATA_DIR") {
        return PathBuf::from(d);
    }
    let named = |name: &str| if crate::seal::official() { name.to_string() } else { format!("{name}-dev") };
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return PathBuf::from(a).join(named("Escova15"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(h) = std::env::var("HOME") {
            return PathBuf::from(h).join("Library/Application Support").join(named("Escova15"));
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(x).join(named("escova15"));
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".local/share").join(named("escova15"));
    }
    PathBuf::from(".")
}

fn save_path() -> PathBuf {
    data_dir().join("save.json")
}

/// What the seal of the save file is for (see [`crate::seal`]).
const SEAL: &str = "save";

/// What reading one save file found.
enum Read {
    Missing,
    Good(Box<Save>),
    /// Sealed by the game, but unreadable as a save (written by a newer version): its JSON.
    Broken(Option<serde_json::Value>),
    /// Not sealed: written by a version from before seals (or by hand). Its JSON, which is
    /// taken once, within bounds, on a device that has no sealed save (see [`legacy`]).
    Plain(serde_json::Value),
    /// Not the game's: changed since it was sealed, sealed by another build, or not even
    /// JSON. Nothing in it is taken as progress.
    Foreign,
}

fn read_save(p: &Path) -> Read {
    let Ok(text) = std::fs::read_to_string(p) else { return Read::Missing };
    let json = match crate::seal::open(SEAL, &text) {
        crate::seal::Opened::Good(json) => json,
        crate::seal::Opened::Plain => {
            let Ok(v) = serde_json::from_str(&text) else { return Read::Foreign };
            eprintln!("{} is not sealed (from a version before seals, or written by hand); it is kept as {}", p.display(), aside(p).display());
            return Read::Plain(v);
        }
        crate::seal::Opened::Bad => {
            eprintln!("{} was not written by the game (or was changed since); it is kept as {}", p.display(), aside(p).display());
            return Read::Foreign;
        }
    };
    match serde_json::from_str::<Save>(&json) {
        Ok(s) => Read::Good(Box::new(s)),
        Err(e) => {
            eprintln!("{} cannot be read ({e}); it is kept as {}", p.display(), aside(p).display());
            Read::Broken(serde_json::from_str(&json).ok())
        }
    }
}

/// What a save file the game did not write may still give: the device's settings and the
/// account it plays with (whose progress then comes back from the server). Its progress
/// (coins, pieces, levels, stars...) is not taken.
fn device_part(p: &Path) -> Option<Save> {
    let text = std::fs::read_to_string(p).ok()?;
    let json = match crate::seal::open(SEAL, &text) {
        crate::seal::Opened::Good(json) => json,
        crate::seal::Opened::Plain => text,
        crate::seal::Opened::Bad => return None,
    };
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    let mut s = Save::default();
    if let Some(settings) = v.get("settings").and_then(|x| serde_json::from_value(x.clone()).ok()) {
        s.settings = settings;
    }
    s.online.token = v.get("online").and_then(|o| o.get("token")).and_then(|t| t.as_str()).filter(|t| !t.is_empty() && t.len() <= 128).map(str::to_string);
    s.onboarded = s.online.token.is_some();
    Some(s)
}

/// Where an unreadable save is kept, untouched, for a later version (or a person) to
/// recover: `save.json` → `save-unreadable-<unix time>.json`.
fn aside(p: &Path) -> PathBuf {
    let stem = p.file_name().and_then(|n| n.to_str()).unwrap_or("save").replace('.', "-");
    p.with_file_name(format!("{stem}-unreadable-{}.json", escova_core::protocol::now_secs()))
}

/// The parts of an unreadable save that still read: every top-level field (and failing
/// that, every field one level down) that makes sense on its own. A value this version
/// does not know (an achievement of a newer version, say) then costs only its own field,
/// not the coins, the progress and the online account.
pub(crate) fn salvage(v: serde_json::Value) -> Save {
    use serde_json::{Map, Value};
    let Value::Object(top) = v else { return Save::default() };
    let fits = |k: &str, v: &Value| serde_json::from_value::<Save>(Value::Object(Map::from_iter([(k.to_string(), v.clone())]))).is_ok();
    let mut keep = Map::new();
    for (k, v) in top {
        if fits(&k, &v) {
            keep.insert(k, v);
        } else if let Value::Object(inner) = v {
            let part: Map<String, Value> = inner.into_iter().filter(|(k2, v2)| fits(&k, &Value::Object(Map::from_iter([(k2.clone(), v2.clone())])))).collect();
            let part = Value::Object(part);
            if fits(&k, &part) {
                keep.insert(k, part);
            }
        }
    }
    serde_json::from_value(Value::Object(keep)).unwrap_or_default()
}

/// Whether the window opens with smoothed edges: read before the game's window exists (the
/// save itself is loaded later). On by default, and off at the low graphics setting, which
/// is made for weak graphics chips (multisampling shades every edge pixel four times).
pub fn antialias_at_start() -> bool {
    let settings = std::fs::read_to_string(save_path())
        .ok()
        .and_then(|t| match crate::seal::open(SEAL, &t) {
            crate::seal::Opened::Good(json) => Some(json),
            crate::seal::Opened::Plain => Some(t),
            crate::seal::Opened::Bad => None,
        })
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("settings").cloned());
    let get = |k: &str| settings.as_ref().and_then(|s| s.get(k).cloned());
    let low = get("graphics").and_then(|g| g.as_u64()) == Some(0);
    !low && get("antialias").and_then(|a| a.as_bool()).unwrap_or(true)
}

/// Loads the save. An unreadable `save.json` is never lost: it is moved aside (see
/// [`aside`]) before anything is written, the backup of the previous write is used if it
/// reads, and otherwise whatever still reads in either file is kept. A file the game did not
/// write (or that was changed since) is moved aside too, and gives no progress: only the
/// device's settings and its account, whose progress then comes back from the server. The
/// one exception is a save from before seals on a device with no sealed save: it is taken
/// once, within bounds (see [`legacy`]).
pub fn load() -> Save {
    load_from(&data_dir())
}

fn load_from(dir: &Path) -> Save {
    load_at(dir, escova_core::protocol::now_secs())
}

fn load_at(dir: &Path, now: u64) -> Save {
    let p = dir.join("save.json");
    let bak = p.with_extension("json.bak");
    let main = read_save(&p);
    let device = matches!(main, Read::Foreign | Read::Plain(_)).then(|| device_part(&p)).flatten();
    if matches!(main, Read::Broken(_) | Read::Foreign | Read::Plain(_)) {
        // moved, not copied: the next write then leaves the backup as it is
        let _ = std::fs::rename(&p, aside(&p));
    }
    let backup = read_save(&bak);
    // a save from before seals is taken only where no sealed save was ever written (the
    // game's every write is sealed, and keeps the one before as the backup)
    let unsealed = |r: &Read| matches!(r, Read::Missing | Read::Plain(_));
    let legacy = unsealed(&main) && unsealed(&backup) && legacy::open(now);
    if legacy && matches!(backup, Read::Plain(_)) {
        // moved too: taken once, it must not be taken again
        let _ = std::fs::rename(&bak, aside(&bak));
    } else if matches!(backup, Read::Broken(_) | Read::Foreign | Read::Plain(_)) {
        let _ = std::fs::copy(&bak, aside(&bak));
    }
    let mut s = match (main, backup) {
        (Read::Good(s), _) | (_, Read::Good(s)) => *s,
        (Read::Broken(Some(v)), _) | (_, Read::Broken(Some(v))) => salvage(v),
        (Read::Plain(v), _) | (_, Read::Plain(v)) if legacy => {
            eprintln!("taking the progress of a save from before seals, once");
            legacy::import(serde_json::from_value(v.clone()).unwrap_or_else(|_| salvage(v)))
        }
        _ => device.unwrap_or_default(),
    };
    s.fix();
    s
}

/// Order of the snapshots handed to [`write_atomic`]: each background write runs on its
/// own thread, so an older one could otherwise land after a newer one.
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Writes the save on a background thread (atomic replace, keeps one backup).
pub fn store(s: &Save) {
    let Ok(json) = serde_json::to_string(s) else { return };
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let _ = write_atomic(&json, seq);
    });
}

/// Writes synchronously (used on exit).
pub fn store_now(s: &Save) {
    if let Ok(json) = serde_json::to_string(s) {
        let _ = write_atomic(&json, SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1);
    }
}

fn write_atomic(json: &str, seq: u64) -> std::io::Result<()> {
    // the sequence number of the last snapshot written
    static LOCK: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
    let mut written = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if seq <= *written {
        return Ok(()); // a newer snapshot is already on disk
    }
    *written = seq;
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let p = save_path();
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, crate::seal::seal(SEAL, json))?;
    if p.exists() {
        let _ = std::fs::copy(&p, p.with_extension("json.bak"));
    }
    std::fs::rename(&tmp, &p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_changed_by_hand_gives_no_progress() {
        let dir = std::env::temp_dir().join(format!("escova-sealed-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Save { coins: 777, level: 9, ..Default::default() };
        s.settings.music = 0.3;
        s.online.token = Some("t".repeat(32));
        let json = serde_json::to_string(&s).unwrap();
        let main = dir.join("save.json");
        let bak = dir.join("save.json.bak");
        // written by the game: it loads, and cannot be read in the file
        let sealed = crate::seal::seal(SEAL, &json);
        assert!(!sealed.contains("coins"));
        std::fs::write(&main, &sealed).unwrap();
        assert_eq!((load_from(&dir).coins, load_from(&dir).level), (777, 9));
        // the coins changed by hand in a file in the clear, where the game had written (its
        // every write keeps the one before as the backup): nothing from it, the game's own
        // backup is used; the file is set aside, not deleted
        std::fs::write(&bak, &sealed).unwrap();
        std::fs::write(&main, json.replace("777", "999999")).unwrap();
        assert_eq!(load_from(&dir).coins, 777);
        assert!(!main.exists());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("unreadable")));
        // a sealed file with a byte changed: the backup of the previous write is used
        let mut bad = sealed.clone().into_bytes();
        let i = bad.len() - 6;
        bad[i] = if bad[i] == b'A' { b'B' } else { b'A' };
        std::fs::write(&main, &bad).unwrap();
        assert_eq!(load_from(&dir).coins, 777);
        // nor does a backup in the clear count next to a sealed file
        std::fs::write(&bak, json.replace("777", "999999")).unwrap();
        std::fs::write(&main, &bad).unwrap();
        let back = load_from(&dir);
        assert_eq!((back.coins, back.level), (Save::default().coins, 1));
        // with both of the game's files deleted, a file in the clear cannot be told from a
        // save from before seals: it is taken, but within bounds
        let _ = std::fs::remove_file(&bak);
        std::fs::write(&main, json.replace("777", "999999")).unwrap();
        let back = load_from(&dir);
        assert_eq!((back.coins, back.level), (legacy::COINS_MAX, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A save of 0.2.8 (in the clear, as was every save before seals) keeps its progress,
    /// once: the original is set aside, and once the game has written, it is never taken
    /// again.
    #[test]
    fn a_save_from_before_seals_is_taken_once() {
        let dir = std::env::temp_dir().join(format!("escova-legacy-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Save { coins: 2_400, level: 11, tutorial_done: true, ..Default::default() };
        s.settings.music = 0.4;
        s.online.token = Some("k".repeat(32));
        s.journey.cleared[0] = true;
        s.journey.stars[0] = 3;
        let json = serde_json::to_string(&s).unwrap();
        let (main, bak) = (dir.join("save.json"), dir.join("save.json.bak"));
        std::fs::write(&main, &json).unwrap();
        std::fs::write(&bak, &json).unwrap();
        let got = load_from(&dir);
        assert_eq!(got.level, 11);
        assert!(got.coins >= 2_400, "the stars' milestones are paid on top");
        assert_eq!((got.journey.stars[0], got.settings.music), (3, 0.4));
        // both files in the clear are set aside, not deleted
        assert!(!main.exists() && !bak.exists());
        let aside = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("unreadable")).count();
        assert_eq!(aside, 2);
        // the game writes (sealed); a file in the clear put back is not taken again: the
        // game's own backup is used
        std::fs::write(&main, crate::seal::seal(SEAL, &serde_json::to_string(&got).unwrap())).unwrap();
        std::fs::copy(&main, &bak).unwrap();
        std::fs::write(&main, json.replace("\"level\":11", "\"level\":20")).unwrap();
        assert_eq!(load_from(&dir).level, 11);
        // and past the date, a file in the clear gives no progress at all: only the settings
        // and the account (whose progress comes back from the server)
        let _ = std::fs::remove_file(&bak);
        std::fs::write(&main, &json).unwrap();
        let late = load_at(&dir, legacy::UNTIL);
        assert_eq!((late.coins, late.level), (Save::default().coins, 1));
        assert_eq!((late.settings.music, late.online.token), (0.4, s.online.token.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_value_costs_only_its_own_field() {
        let mut s = Save { coins: 4321, level: 17, ..Default::default() };
        s.settings.music = 0.25;
        s.online.token = Some("0123456789abcdef0123456789abcdef".into());
        let mut v = serde_json::to_value(&s).unwrap();
        // what a newer version could have written: a language and an owned piece this one
        // does not know
        v["settings"]["lang"] = "Klingon".into();
        v["owned"] = serde_json::json!([{ "kind": "Hologram", "id": 1 }]);
        let text = v.to_string();
        assert!(serde_json::from_str::<Save>(&text).is_err());
        let back = salvage(serde_json::from_str(&text).unwrap());
        assert_eq!((back.coins, back.level), (4321, 17));
        assert_eq!(back.settings.music, 0.25, "the rest of a struct with a bad field is kept");
        assert_eq!(back.settings.lang, None);
        assert_eq!(back.online.token, s.online.token, "the online account survives");
        assert_eq!(back.owned, Save::default().owned, "the unknown piece is dropped");
    }

    #[test]
    fn the_numbering_of_the_courts_is_kept_by_deck() {
        let mut s = Save::default();
        // the Spanish deck and the Neapolitan, the French one (letters, no numbers) and a
        // deck that does not exist
        s.profile.spanish_decks.extend([5, 0, 2, 999]);
        let mut back: Save = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        back.fix();
        assert_eq!(back.profile.spanish_decks.into_iter().collect::<Vec<_>>(), [0, 5]);
        // a save from before the choice numbers every deck by its values
        let mut v = serde_json::to_value(&s).unwrap();
        v["profile"].as_object_mut().unwrap().remove("spanish_decks");
        assert!(serde_json::from_value::<Save>(v).unwrap().profile.spanish_decks.is_empty());
    }

    #[test]
    fn unreadable_saves_are_set_aside_by_name() {
        let p = Path::new("/data/save.json");
        let a = aside(p);
        assert_eq!(a.parent(), p.parent());
        let name = a.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("save-json-unreadable-") && name.ends_with(".json"), "{name}");
        assert!(aside(Path::new("/data/save.json.bak")).to_str().unwrap().contains("save-json-bak-unreadable-"));
    }
}
