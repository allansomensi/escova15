//! Configurações e progresso do jogador, salvos em JSON na pasta do usuário.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Quality {
    Baixa,
    Media,
    Alta,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Baixa, Quality::Media, Quality::Alta, Quality::Ultra];
    pub fn msaa(self) -> i32 {
        match self {
            Quality::Baixa => 1,
            Quality::Media => 2,
            Quality::Alta => 4,
            Quality::Ultra => 8,
        }
    }
    pub fn particles(self) -> f32 {
        match self {
            Quality::Baixa => 0.25,
            Quality::Media => 0.6,
            Quality::Alta => 1.0,
            Quality::Ultra => 1.6,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Quality::Baixa => "q_low",
            Quality::Media => "q_med",
            Quality::Alta => "q_high",
            Quality::Ultra => "q_ultra",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Pt,
    Es,
    En,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub quality: Quality,
    pub fullscreen: bool,
    pub vol_master: f32,
    pub vol_sfx: f32,
    pub vol_music: f32,
    pub deck: usize,
    pub indices: bool,
    pub fast: bool,
    /// Tempo por jogada offline (0 = sem tempo).
    pub offline_timer: u32,
    pub server: String,
    pub setes: bool,
    pub first_run: bool,
    pub tutorial_seen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::Pt,
            quality: Quality::Alta,
            fullscreen: false,
            vol_master: 0.8,
            vol_sfx: 0.9,
            vol_music: 0.35,
            deck: 0,
            indices: true,
            fast: false,
            offline_timer: 0,
            server: "127.0.0.1:7515".into(),
            setes: true,
            first_run: true,
            tutorial_seen: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    pub escovas: u32,
    pub belos: u32,
    pub setes: u32,
    pub cards: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub max_escovas_round: u32,
    pub shutouts: u32,
    pub comebacks: u32,
    pub tournaments_played: u32,
    pub tournaments_won: u32,
    pub online_games: u32,
    pub online_wins: u32,
    pub coins_earned: u64,
    pub items_bought: u32,
    pub master_wins: u32,
    pub four_player_wins: u32,
    pub big_wins: u32,
    pub rounds_all_points: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocalMail {
    pub id: u64,
    pub from: String,
    /// Chave de texto (traduzida) ou texto livre (cartas de jogadores).
    pub text: String,
    pub args: Vec<String>,
    pub coins: u32,
    pub claimed: bool,
    pub read: bool,
    pub time: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FeedItem {
    pub key: String,
    pub args: Vec<String>,
    pub time: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mission {
    pub kind: u32,
    pub goal: u32,
    pub progress: u32,
    pub reward: u32,
    pub claimed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub country: String,
    pub avatar: u32,
    pub coins: u64,
    pub xp: u64,
    pub stats: Stats,
    /// Itens comprados por categoria ("felt", "back", "react", "color", "fx", "avatar").
    pub owned: BTreeMap<String, BTreeSet<u32>>,
    pub felt: u32,
    pub back: u32,
    pub name_color: u32,
    pub victory_fx: u32,
    /// Conquistas já resgatadas.
    pub achievements: BTreeSet<String>,
    pub arenas_won: BTreeSet<u32>,
    pub mission_day: u64,
    pub missions: Vec<Mission>,
    pub inbox: Vec<LocalMail>,
    pub next_mail: u64,
    pub feed: Vec<FeedItem>,
    pub online_token: Option<String>,
    pub claimed_server_mail: BTreeSet<u64>,
    pub rating: i32,
}

impl Default for Profile {
    fn default() -> Self {
        let mut owned = BTreeMap::new();
        owned.insert("felt".into(), BTreeSet::from([0]));
        owned.insert("back".into(), BTreeSet::from([0]));
        owned.insert("react".into(), BTreeSet::from([0]));
        owned.insert("color".into(), BTreeSet::from([0]));
        owned.insert("fx".into(), BTreeSet::from([0]));
        owned.insert("avatar".into(), (0..6).chain(12..18).collect());
        Profile {
            name: String::new(),
            country: "BR".into(),
            avatar: 2,
            coins: 1000,
            xp: 0,
            stats: Stats::default(),
            owned,
            felt: 0,
            back: 0,
            name_color: 0,
            victory_fx: 0,
            achievements: BTreeSet::new(),
            arenas_won: BTreeSet::new(),
            mission_day: 0,
            missions: vec![],
            inbox: vec![],
            next_mail: 1,
            feed: vec![],
            online_token: None,
            claimed_server_mail: BTreeSet::new(),
            rating: 1000,
        }
    }
}

impl Profile {
    pub fn level(&self) -> u32 {
        level_for_xp(self.xp).0
    }
    pub fn owns(&self, cat: &str, id: u32) -> bool {
        self.owned.get(cat).map(|s| s.contains(&id)).unwrap_or(false)
    }
    pub fn grant(&mut self, cat: &str, id: u32) {
        self.owned.entry(cat.to_string()).or_default().insert(id);
    }
    pub fn mail(&mut self, from: &str, key: &str, args: Vec<String>, coins: u32) {
        let id = self.next_mail;
        self.next_mail += 1;
        self.inbox.insert(0, LocalMail { id, from: from.into(), text: key.into(), args, coins, claimed: coins == 0, read: false, time: escova15::protocol::now_secs() });
        self.inbox.truncate(150);
    }
    pub fn feed(&mut self, key: &str, args: Vec<String>) {
        self.feed.insert(0, FeedItem { key: key.into(), args, time: escova15::protocol::now_secs() });
        self.feed.truncate(100);
    }
    pub fn unread(&self) -> usize {
        self.inbox.iter().filter(|m| !m.read || (!m.claimed && m.coins > 0)).count()
    }
}

/// (nível, xp no nível, xp para o próximo).
pub fn level_for_xp(xp: u64) -> (u32, u64, u64) {
    let mut lvl = 1u32;
    let mut rest = xp;
    loop {
        let need = 120 + 60 * lvl as u64;
        if rest < need {
            return (lvl, rest, need);
        }
        rest -= need;
        lvl += 1;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveFile {
    pub settings: Settings,
    pub profile: Profile,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Escova15");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn load() -> SaveFile {
    let path = data_dir().join("save.json");
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn store(sf: &SaveFile) {
    let path = data_dir().join("save.json");
    if let Ok(json) = serde_json::to_string_pretty(sf) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(tmp, path);
        }
    }
}

pub fn today() -> u64 {
    escova15::protocol::now_secs() / 86_400
}
