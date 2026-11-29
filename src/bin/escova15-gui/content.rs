//! Catálogos do jogo: loja, reações, conquistas, missões, arenas, torneios, países.

use escova15::ai::Level;
use escova15::card::Rng;

use crate::gfx::Icon;
use crate::save::{Mission, Profile, Stats};

// ───────────────────────── loja ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat {
    Felt,
    Back,
    React,
    Color,
    Fx,
    Avatar,
}

impl Cat {
    pub const ALL: [Cat; 6] = [Cat::Felt, Cat::Back, Cat::Avatar, Cat::React, Cat::Color, Cat::Fx];
    pub fn key(self) -> &'static str {
        match self {
            Cat::Felt => "felt",
            Cat::Back => "back",
            Cat::React => "react",
            Cat::Color => "color",
            Cat::Fx => "fx",
            Cat::Avatar => "avatar",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Cat::Felt => "shop_felts",
            Cat::Back => "shop_backs",
            Cat::React => "shop_reacts",
            Cat::Color => "shop_colors",
            Cat::Fx => "shop_fx",
            Cat::Avatar => "shop_avatars",
        }
    }
}

pub struct Item {
    pub cat: Cat,
    pub id: u32,
    pub name: &'static str,
    pub price: u32,
    pub level: u32,
}

pub const ITEMS: &[Item] = &[
    Item { cat: Cat::Felt, id: 0, name: "felt_0", price: 0, level: 1 },
    Item { cat: Cat::Felt, id: 1, name: "felt_1", price: 800, level: 1 },
    Item { cat: Cat::Felt, id: 2, name: "felt_2", price: 800, level: 2 },
    Item { cat: Cat::Felt, id: 7, name: "felt_7", price: 1200, level: 3 },
    Item { cat: Cat::Felt, id: 5, name: "felt_5", price: 1500, level: 4 },
    Item { cat: Cat::Felt, id: 3, name: "felt_3", price: 2500, level: 6 },
    Item { cat: Cat::Felt, id: 6, name: "felt_6", price: 3000, level: 8 },
    Item { cat: Cat::Felt, id: 4, name: "felt_4", price: 6000, level: 12 },
    Item { cat: Cat::Back, id: 0, name: "back_0", price: 0, level: 1 },
    Item { cat: Cat::Back, id: 1, name: "back_1", price: 600, level: 1 },
    Item { cat: Cat::Back, id: 2, name: "back_2", price: 600, level: 2 },
    Item { cat: Cat::Back, id: 4, name: "back_4", price: 900, level: 3 },
    Item { cat: Cat::Back, id: 5, name: "back_5", price: 1400, level: 5 },
    Item { cat: Cat::Back, id: 3, name: "back_3", price: 2200, level: 8 },
    Item { cat: Cat::Back, id: 6, name: "back_6", price: 4000, level: 12 },
    Item { cat: Cat::React, id: 0, name: "pack_0", price: 0, level: 1 },
    Item { cat: Cat::React, id: 1, name: "pack_1", price: 1000, level: 2 },
    Item { cat: Cat::React, id: 2, name: "pack_2", price: 1500, level: 4 },
    Item { cat: Cat::React, id: 3, name: "pack_3", price: 3500, level: 10 },
    Item { cat: Cat::Color, id: 0, name: "color_0", price: 0, level: 1 },
    Item { cat: Cat::Color, id: 2, name: "color_2", price: 500, level: 1 },
    Item { cat: Cat::Color, id: 3, name: "color_3", price: 500, level: 1 },
    Item { cat: Cat::Color, id: 4, name: "color_4", price: 700, level: 2 },
    Item { cat: Cat::Color, id: 5, name: "color_5", price: 700, level: 2 },
    Item { cat: Cat::Color, id: 6, name: "color_6", price: 900, level: 3 },
    Item { cat: Cat::Color, id: 7, name: "color_7", price: 900, level: 3 },
    Item { cat: Cat::Color, id: 1, name: "color_1", price: 2500, level: 6 },
    Item { cat: Cat::Color, id: 98, name: "color_98", price: 5000, level: 10 },
    Item { cat: Cat::Color, id: 99, name: "color_99", price: 9000, level: 15 },
    Item { cat: Cat::Fx, id: 0, name: "fx_0", price: 0, level: 1 },
    Item { cat: Cat::Fx, id: 1, name: "fx_1", price: 1500, level: 3 },
    Item { cat: Cat::Fx, id: 2, name: "fx_2", price: 2500, level: 5 },
    Item { cat: Cat::Fx, id: 3, name: "fx_3", price: 3500, level: 8 },
    Item { cat: Cat::Fx, id: 4, name: "fx_4", price: 6000, level: 12 },
];

/// Avatares: os 12 primeiros de cada baralho custam/precisam de nível.
pub fn avatar_price(id: u32) -> (u32, u32) {
    if id < 6 || (12..18).contains(&id) {
        (0, 1) // grátis: 6 rostos e os 4 naipes, o sete belo e a vassoura
    } else if id < 12 {
        (500 + (id - 6) * 250, 2 + (id - 6) * 2)
    } else {
        (300 + (id - 18) * 150, 1 + (id - 18) / 2)
    }
}

pub fn items_of(cat: Cat) -> Vec<&'static Item> {
    ITEMS.iter().filter(|i| i.cat == cat).collect()
}

// ───────────────────────── reações ─────────────────────────

pub struct Reaction {
    pub id: u32,
    pub pack: u32,
    pub icon: Icon,
    pub key: &'static str,
    pub color: u32,
}

pub const REACTIONS: &[Reaction] = &[
    Reaction { id: 0, pack: 0, icon: Icon::Thumb, key: "r_nice", color: 0x6dd36d },
    Reaction { id: 1, pack: 0, icon: Icon::Laugh, key: "r_haha", color: 0xffd23f },
    Reaction { id: 2, pack: 0, icon: Icon::Star, key: "r_wow", color: 0xffc83f },
    Reaction { id: 3, pack: 0, icon: Icon::Clock, key: "r_hurry", color: 0x8fb8ff },
    Reaction { id: 4, pack: 0, icon: Icon::Medal, key: "r_gg", color: 0xf2c443 },
    Reaction { id: 5, pack: 0, icon: Icon::Bolt, key: "r_oops", color: 0xffa040 },
    Reaction { id: 6, pack: 1, icon: Icon::Heart, key: "r_love", color: 0xff5a7a },
    Reaction { id: 7, pack: 1, icon: Icon::Fire, key: "r_fire", color: 0xff6a1a },
    Reaction { id: 8, pack: 1, icon: Icon::Crown, key: "r_king", color: 0xf2c443 },
    Reaction { id: 9, pack: 1, icon: Icon::Sleep, key: "r_zzz", color: 0xb0c4ff },
    Reaction { id: 10, pack: 2, icon: Icon::Target, key: "r_lucky", color: 0xff7070 },
    Reaction { id: 11, pack: 2, icon: Icon::Cards, key: "r_coming", color: 0xffffff },
    Reaction { id: 12, pack: 2, icon: Icon::Laugh, key: "r_easy", color: 0x9cff7a },
    Reaction { id: 13, pack: 2, icon: Icon::Bolt, key: "r_boom", color: 0xffe040 },
    Reaction { id: 14, pack: 3, icon: Icon::Trophy, key: "r_champ", color: 0xf2c443 },
    Reaction { id: 15, pack: 3, icon: Icon::Medal, key: "r_respect", color: 0xc0d0ff },
    Reaction { id: 16, pack: 3, icon: Icon::Star, key: "r_belo", color: 0xffd23f },
    Reaction { id: 17, pack: 3, icon: Icon::Globe, key: "r_world", color: 0x5fd3ff },
];

pub fn reaction(id: u32) -> &'static Reaction {
    REACTIONS.iter().find(|r| r.id == id).unwrap_or(&REACTIONS[0])
}

// ───────────────────────── conquistas ─────────────────────────

#[derive(Clone, Copy)]
pub enum Metric {
    Wins,
    Escovas,
    Belos,
    BestStreak,
    MaxEscovasRound,
    Shutouts,
    Comebacks,
    BigWins,
    TournPlayed,
    TournWon,
    ArenasWon,
    OnlineGames,
    OnlineWins,
    MasterWins,
    FourWins,
    Level,
    ItemsBought,
    CoinsEarned,
    AllPointsRound,
    Games,
}

pub struct Achievement {
    pub key: &'static str,
    pub metric: Metric,
    pub goal: u64,
    pub reward: u32,
    pub icon: Icon,
}

macro_rules! ach {
    ($k:expr, $m:ident, $g:expr, $r:expr, $i:ident) => {
        Achievement { key: $k, metric: Metric::$m, goal: $g, reward: $r, icon: Icon::$i }
    };
}

pub const ACHIEVEMENTS: &[Achievement] = &[
    ach!("a_first_game", Games, 1, 50, Cards),
    ach!("a_first_win", Wins, 1, 100, Trophy),
    ach!("a_wins_10", Wins, 10, 300, Trophy),
    ach!("a_wins_50", Wins, 50, 800, Trophy),
    ach!("a_wins_100", Wins, 100, 1500, Trophy),
    ach!("a_wins_500", Wins, 500, 5000, Crown),
    ach!("a_escova_1", Escovas, 1, 50, Star),
    ach!("a_escova_50", Escovas, 50, 400, Star),
    ach!("a_escova_250", Escovas, 250, 1200, Star),
    ach!("a_escova_1000", Escovas, 1000, 3500, Star),
    ach!("a_belo_10", Belos, 10, 300, Heart),
    ach!("a_belo_50", Belos, 50, 1000, Heart),
    ach!("a_streak_3", BestStreak, 3, 200, Fire),
    ach!("a_streak_5", BestStreak, 5, 500, Fire),
    ach!("a_streak_10", BestStreak, 10, 1500, Fire),
    ach!("a_triple", MaxEscovasRound, 3, 500, Bolt),
    ach!("a_shutout", Shutouts, 1, 400, Target),
    ach!("a_comeback", Comebacks, 1, 500, Medal),
    ach!("a_bigwin", BigWins, 1, 300, Medal),
    ach!("a_allpoints", AllPointsRound, 1, 600, Crown),
    ach!("a_tourn_play", TournPlayed, 1, 100, Bracket),
    ach!("a_tourn_win", TournWon, 1, 800, Bracket),
    ach!("a_tourn_win5", TournWon, 5, 2500, Bracket),
    ach!("a_arena_1", ArenasWon, 1, 300, Arena),
    ach!("a_arena_all", ArenasWon, 6, 3000, Arena),
    ach!("a_online_1", OnlineGames, 1, 200, Wifi),
    ach!("a_online_win", OnlineWins, 1, 400, Wifi),
    ach!("a_online_25", OnlineWins, 25, 2000, Globe),
    ach!("a_master", MasterWins, 1, 1000, Robot),
    ach!("a_four", FourWins, 1, 300, User),
    ach!("a_level_5", Level, 5, 300, Medal),
    ach!("a_level_10", Level, 10, 800, Medal),
    ach!("a_level_25", Level, 25, 2500, Crown),
    ach!("a_shop_1", ItemsBought, 1, 100, Cart),
    ach!("a_shop_10", ItemsBought, 10, 1500, Cart),
    ach!("a_rich", CoinsEarned, 10_000, 1000, Coin),
];

pub fn metric_value(m: Metric, p: &Profile) -> u64 {
    let s: &Stats = &p.stats;
    (match m {
        Metric::Wins => s.wins,
        Metric::Escovas => s.escovas,
        Metric::Belos => s.belos,
        Metric::BestStreak => s.best_streak,
        Metric::MaxEscovasRound => s.max_escovas_round,
        Metric::Shutouts => s.shutouts,
        Metric::Comebacks => s.comebacks,
        Metric::BigWins => s.big_wins,
        Metric::TournPlayed => s.tournaments_played,
        Metric::TournWon => s.tournaments_won,
        Metric::ArenasWon => p.arenas_won.len() as u32,
        Metric::OnlineGames => s.online_games,
        Metric::OnlineWins => s.online_wins,
        Metric::MasterWins => s.master_wins,
        Metric::FourWins => s.four_player_wins,
        Metric::Level => p.level(),
        Metric::ItemsBought => s.items_bought,
        Metric::CoinsEarned => return s.coins_earned,
        Metric::AllPointsRound => s.rounds_all_points,
        Metric::Games => s.games,
    }) as u64
}

// ───────────────────────── missões ─────────────────────────

/// Tipos de missão diária: (chave, metas possíveis, recompensa por unidade).
pub const MISSION_KINDS: &[(&str, &[u32], u32)] = &[
    ("m_win", &[1, 2, 3], 150),
    ("m_play", &[2, 3, 5], 70),
    ("m_escovas", &[3, 5, 8], 60),
    ("m_belo", &[1, 2], 200),
    ("m_setes", &[4, 6], 50),
    ("m_hard", &[1], 350),
    ("m_cards", &[40, 60, 100], 5),
    ("m_tourn", &[1], 300),
    ("m_arena", &[1], 300),
    ("m_online", &[1], 250),
];

pub fn new_missions(day: u64) -> Vec<Mission> {
    let mut rng = Rng::new(day * 2654435761 + 17);
    let mut kinds: Vec<u32> = (0..MISSION_KINDS.len() as u32).collect();
    rng.shuffle(&mut kinds);
    kinds
        .into_iter()
        .take(4)
        .map(|k| {
            let (_, goals, per) = MISSION_KINDS[k as usize];
            let goal = goals[rng.below(goals.len())];
            Mission { kind: k, goal, progress: 0, reward: (goal * per).max(100), claimed: false }
        })
        .collect()
}

// ───────────────────────── arenas e torneios ─────────────────────────

pub struct Arena {
    pub key: &'static str,
    pub felt: u32,
    pub entry: u32,
    pub prize: u32,
    pub level: u32,
    pub bot: Level,
    pub target: u32,
    pub boss: &'static str,
    pub avatar: u32,
}

pub const ARENAS: &[Arena] = &[
    Arena { key: "arena_0", felt: 0, entry: 0, prize: 120, level: 1, bot: Level::Facil, target: 11, boss: "Seu Zé", avatar: 9 },
    Arena { key: "arena_1", felt: 7, entry: 100, prize: 320, level: 2, bot: Level::Medio, target: 15, boss: "Dona Cida", avatar: 4 },
    Arena { key: "arena_2", felt: 2, entry: 300, prize: 900, level: 4, bot: Level::Medio, target: 21, boss: "Don Gennaro", avatar: 5 },
    Arena { key: "arena_3", felt: 1, entry: 800, prize: 2400, level: 7, bot: Level::Dificil, target: 21, boss: "Doña Carmen", avatar: 7 },
    Arena { key: "arena_4", felt: 6, entry: 2000, prize: 6000, level: 10, bot: Level::Dificil, target: 21, boss: "Malandro", avatar: 23 },
    Arena { key: "arena_5", felt: 4, entry: 5000, prize: 16000, level: 15, bot: Level::Mestre, target: 31, boss: "O Mestre", avatar: 18 },
];

pub struct Tourn {
    pub key: &'static str,
    pub entry: u32,
    pub prize1: u32,
    pub prize2: u32,
    pub level: u32,
    pub bots: [Level; 2],
    pub target: u32,
    pub color: u32,
}

pub const TOURNAMENTS: &[Tourn] = &[
    Tourn { key: "t_bronze", entry: 100, prize1: 550, prize2: 200, level: 1, bots: [Level::Facil, Level::Medio], target: 11, color: 0xc8834a },
    Tourn { key: "t_silver", entry: 400, prize1: 1900, prize2: 700, level: 3, bots: [Level::Medio, Level::Dificil], target: 11, color: 0xc9d2dc },
    Tourn { key: "t_gold", entry: 1500, prize1: 6800, prize2: 2500, level: 6, bots: [Level::Dificil, Level::Dificil], target: 15, color: 0xf2c443 },
    Tourn { key: "t_diamond", entry: 4000, prize1: 18500, prize2: 7000, level: 12, bots: [Level::Dificil, Level::Mestre], target: 15, color: 0x8fe8ff },
];

pub const BOT_NAMES: &[&str] = &[
    "Beto", "Lia", "Rui", "Téo", "Nina", "Caio", "Duda", "Gael", "Iris", "Juca", "Lola", "Malu", "Otto", "Pipo", "Rosa", "Zeca", "Tonho", "Sofia", "Pepe", "Carmela", "Nico", "Vavá", "Lúcia", "Marcos",
];

pub fn level_key(l: Level) -> &'static str {
    match l {
        Level::Facil => "lvl_easy",
        Level::Medio => "lvl_med",
        Level::Dificil => "lvl_hard",
        Level::Mestre => "lvl_master",
    }
}

// ───────────────────────── países ─────────────────────────

/// (código, nome pt, nome es, nome en, bandeira: orientação 'h'/'v'/'b'(Brasil)/'x' + 3 cores)
pub const COUNTRIES: &[(&str, &str, &str, &str, char, [u32; 3])] = &[
    ("BR", "Brasil", "Brasil", "Brazil", 'b', [0x009c3b, 0xffdf00, 0x002776]),
    ("AR", "Argentina", "Argentina", "Argentina", 'h', [0x74acdf, 0xffffff, 0x74acdf]),
    ("UY", "Uruguai", "Uruguay", "Uruguay", 'h', [0xffffff, 0x0038a8, 0xffffff]),
    ("PY", "Paraguai", "Paraguay", "Paraguay", 'h', [0xd52b1e, 0xffffff, 0x0038a8]),
    ("CL", "Chile", "Chile", "Chile", 'h', [0xffffff, 0xffffff, 0xd52b1e]),
    ("BO", "Bolívia", "Bolivia", "Bolivia", 'h', [0xd52b1e, 0xf9e300, 0x007934]),
    ("PE", "Peru", "Perú", "Peru", 'v', [0xd91023, 0xffffff, 0xd91023]),
    ("CO", "Colômbia", "Colombia", "Colombia", 'h', [0xfcd116, 0x003893, 0xce1126]),
    ("VE", "Venezuela", "Venezuela", "Venezuela", 'h', [0xffcc00, 0x00247d, 0xcf142b]),
    ("EC", "Equador", "Ecuador", "Ecuador", 'h', [0xffdd00, 0x034ea2, 0xed1c24]),
    ("MX", "México", "México", "Mexico", 'v', [0x006847, 0xffffff, 0xce1126]),
    ("ES", "Espanha", "España", "Spain", 'h', [0xaa151b, 0xf1bf00, 0xaa151b]),
    ("PT", "Portugal", "Portugal", "Portugal", 'v', [0x006600, 0xff0000, 0xff0000]),
    ("IT", "Itália", "Italia", "Italy", 'v', [0x009246, 0xffffff, 0xce2b37]),
    ("FR", "França", "Francia", "France", 'v', [0x0055a4, 0xffffff, 0xef4135]),
    ("DE", "Alemanha", "Alemania", "Germany", 'h', [0x000000, 0xdd0000, 0xffce00]),
    ("US", "Estados Unidos", "Estados Unidos", "United States", 'h', [0xb22234, 0xffffff, 0x3c3b6e]),
    ("GB", "Reino Unido", "Reino Unido", "United Kingdom", 'x', [0x012169, 0xffffff, 0xc8102e]),
    ("CA", "Canadá", "Canadá", "Canada", 'v', [0xff0000, 0xffffff, 0xff0000]),
    ("JP", "Japão", "Japón", "Japan", 'x', [0xffffff, 0xbc002d, 0xffffff]),
    ("AO", "Angola", "Angola", "Angola", 'h', [0xcc092f, 0xcc092f, 0x000000]),
    ("MZ", "Moçambique", "Mozambique", "Mozambique", 'h', [0x009a44, 0x000000, 0xfce100]),
    ("CV", "Cabo Verde", "Cabo Verde", "Cape Verde", 'h', [0x003893, 0xcf2027, 0x003893]),
    ("CU", "Cuba", "Cuba", "Cuba", 'h', [0x002a8f, 0xffffff, 0x002a8f]),
    ("DO", "Rep. Dominicana", "Rep. Dominicana", "Dominican Rep.", 'v', [0x002d62, 0xffffff, 0xce1126]),
    ("CR", "Costa Rica", "Costa Rica", "Costa Rica", 'h', [0x002b7f, 0xce1126, 0x002b7f]),
    ("NL", "Holanda", "Países Bajos", "Netherlands", 'h', [0xae1c28, 0xffffff, 0x21468b]),
    ("BE", "Bélgica", "Bélgica", "Belgium", 'v', [0x000000, 0xfdda24, 0xef3340]),
    ("CH", "Suíça", "Suiza", "Switzerland", 'x', [0xff0000, 0xffffff, 0xff0000]),
    ("AU", "Austrália", "Australia", "Australia", 'x', [0x00008b, 0xffffff, 0xff0000]),
];

pub fn country(code: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, char, [u32; 3])> {
    COUNTRIES.iter().find(|c| c.0 == code)
}
