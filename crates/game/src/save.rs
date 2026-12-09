//! Persistent player data (settings, profile, economy, progression), stored as JSON in the
//! user's application data folder and written atomically.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::data::{Item, Kind, QuestKind};
use crate::i18n::Lang;

pub const SAVE_VERSION: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Option<Lang>,
    pub music: f32,
    pub sfx: f32,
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
}

/// The text size factor of a [`Settings::text_size`] choice.
pub fn text_scale(size: u8) -> f32 {
    [1.0, 1.15, 1.3][size.min(2) as usize]
}

impl Default for Settings {
    fn default() -> Self {
        Settings { lang: None, music: 0.55, sfx: 0.85, fullscreen: false, value_badges: true, reduce_motion: false, offline_timer: false, high_contrast: false, text_size: 0, server: String::new() }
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
    /// Free replacements used today.
    pub rerolls: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stats {
    pub matches: u32,
    pub wins: u32,
    pub losses: u32,
    pub escovas: u32,
    pub settebello: u32,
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
    pub seconds_played: u64,
    pub coins_earned: i64,
    pub items_bought: u32,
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
    pub sevens: bool,
}

impl Default for PracticeCfg {
    fn default() -> Self {
        PracticeCfg { level: 1, target: 21, players: 2, sevens: true }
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
    /// Hints already shown (by key).
    pub hints: BTreeSet<String>,
    pub coins: i64,
    pub xp: u32,
    pub level: u32,
    pub owned: BTreeSet<Item>,
    /// Items not looked at yet in the collection.
    pub fresh: BTreeSet<Item>,
    pub daily: Daily,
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
}

impl Default for Save {
    fn default() -> Self {
        let mut s = Save {
            version: SAVE_VERSION,
            settings: Settings::default(),
            profile: Profile::default(),
            onboarded: false,
            tutorial_done: false,
            hints: BTreeSet::new(),
            coins: 250,
            xp: 0,
            level: 1,
            owned: BTreeSet::new(),
            fresh: BTreeSet::new(),
            daily: Daily::default(),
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
        };
        s.fix();
        s
    }
}

impl Save {
    /// Repairs invariants after loading (new content, resized arrays).
    pub fn fix(&mut self) {
        self.version = SAVE_VERSION;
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

/// Folder for the save file.
pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("ESCOVA_DATA_DIR") {
        return PathBuf::from(d);
    }
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return PathBuf::from(a).join("Escova15");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(h) = std::env::var("HOME") {
            return PathBuf::from(h).join("Library/Application Support/Escova15");
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(x).join("escova15");
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".local/share/escova15");
    }
    PathBuf::from(".")
}

fn save_path() -> PathBuf {
    data_dir().join("save.json")
}

pub fn load() -> Save {
    let p = save_path();
    let read = |p: &PathBuf| std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Save>(&s).ok());
    let mut s = read(&p).or_else(|| read(&p.with_extension("json.bak"))).unwrap_or_default();
    s.fix();
    s
}

/// Writes the save on a background thread (atomic replace, keeps one backup).
pub fn store(s: &Save) {
    let Ok(json) = serde_json::to_string(s) else { return };
    std::thread::spawn(move || {
        let _ = write_atomic(&json);
    });
}

/// Writes synchronously (used on exit).
pub fn store_now(s: &Save) {
    if let Ok(json) = serde_json::to_string(s) {
        let _ = write_atomic(&json);
    }
}

fn write_atomic(json: &str) -> std::io::Result<()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock();
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let p = save_path();
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    if p.exists() {
        let _ = std::fs::copy(&p, p.with_extension("json.bak"));
    }
    std::fs::rename(&tmp, &p)
}
