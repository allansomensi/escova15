//! Static game content: cosmetics and how to get them, Journey venues and stages, daily
//! challenges, achievements, leagues and the coin economy.

use escova_art::Icon;
use escova_core::ai::Level;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf};

// ───────────────────────── rarity ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    /// Accent color (thin rules, gem dots, labels).
    pub fn color(self) -> Color {
        match self {
            Rarity::Common => hex(0xb8ad94),
            Rarity::Rare => hex(0x6f9bd8),
            Rarity::Epic => hex(0xb48ad8),
            Rarity::Legendary => hex(0xe2bd62),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Rarity::Common => tr("rarity_common"),
            Rarity::Rare => tr("rarity_rare"),
            Rarity::Epic => tr("rarity_epic"),
            Rarity::Legendary => tr("rarity_legendary"),
        }
    }

    /// Price in the shop.
    pub fn price(self) -> i64 {
        match self {
            Rarity::Common => 1200,
            Rarity::Rare => 4000,
            Rarity::Epic => 11000,
            Rarity::Legendary => 28000,
        }
    }
}

/// Coins for each change of the player's name (the name chosen on the first launch is free).
pub const RENAME_PRICE: i64 = 2000;

// ───────────────────────── items ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Back,
    Table,
    Avatar,
    Frame,
    Fx,
    /// The card faces.
    Deck,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Deck, Kind::Back, Kind::Table, Kind::Avatar, Kind::Frame, Kind::Fx];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Back => tr("kind_back"),
            Kind::Table => tr("kind_table"),
            Kind::Avatar => tr("kind_avatar"),
            Kind::Frame => tr("kind_frame"),
            Kind::Fx => tr("kind_fx"),
            Kind::Deck => tr("kind_deck"),
        }
    }

    pub fn count(self) -> u16 {
        match self {
            Kind::Back => BACKS.len() as u16,
            Kind::Table => TABLES.len() as u16,
            Kind::Avatar => AVATAR_COUNT,
            Kind::Frame => escova_art::FRAME_COUNT,
            Kind::Fx => FXS.len() as u16,
            Kind::Deck => DECKS.len() as u16,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Kind::Back => Icon::Deck,
            Kind::Table => Icon::Felt,
            Kind::Avatar => Icon::User,
            Kind::Frame => Icon::Ring,
            Kind::Fx => Icon::Sparkle,
            Kind::Deck => Icon::Cards,
        }
    }
}

/// How an item is obtained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Owned from the start.
    Start,
    /// Bought in the shop for its rarity's price.
    Shop,
    /// Reaching this account level.
    Level(u32),
    /// Reaching this Journey venue.
    Venue(u8),
    /// Reaching this league online (0 Clubs .. 6 Settebello).
    League(u8),
    /// Winning this Journey stage (the exclusive prize of the last one).
    Stage(usize),
}

impl Source {
    pub fn describe(self) -> String {
        match self {
            Source::Start => tr("unlock_start").to_string(),
            Source::Shop => tr("unlock_shop").to_string(),
            Source::Level(l) => trf("unlock_level", &[&l]),
            Source::Venue(v) => trf("unlock_venue", &[&venue_name(v)]),
            Source::League(t) => trf("unlock_league", &[&league_name(t)]),
            Source::Stage(i) => trf("unlock_stage", &[&JOURNEY[i.min(JOURNEY.len() - 1)].name]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    pub id: u16,
}

impl Item {
    pub const fn new(kind: Kind, id: u16) -> Item {
        Item { kind, id }
    }

    pub fn rarity(self) -> Rarity {
        match self.kind {
            Kind::Back => BACKS.get(self.id as usize).map(|b| b.1).unwrap_or(Rarity::Common),
            Kind::Table => TABLES.get(self.id as usize).map(|t| t.rarity).unwrap_or(Rarity::Common),
            Kind::Avatar => AVATARS.get(self.id as usize).map(|a| a.1).unwrap_or(Rarity::Common),
            Kind::Frame => FRAMES.get(self.id as usize).map(|f| f.1).unwrap_or(Rarity::Common),
            Kind::Fx => FXS.get(self.id as usize).map(|f| f.1).unwrap_or(Rarity::Common),
            Kind::Deck => DECKS.get(self.id as usize).map(|d| d.1).unwrap_or(Rarity::Common),
        }
    }

    pub fn name(self) -> String {
        match self.kind {
            Kind::Back => tr(BACKS.get(self.id as usize).map(|b| b.0).unwrap_or("back_0")).to_string(),
            Kind::Table => tr(TABLES.get(self.id as usize).map(|t| t.name).unwrap_or("venue_0")).to_string(),
            Kind::Avatar => tr(AVATARS.get(self.id as usize).map(|a| a.0).unwrap_or("avatar_0")).to_string(),
            Kind::Frame => tr(FRAMES.get(self.id as usize).map(|f| f.0).unwrap_or("frame_0")).to_string(),
            Kind::Fx => tr(FXS.get(self.id as usize).map(|f| f.0).unwrap_or("fx_0")).to_string(),
            Kind::Deck => tr(DECKS.get(self.id as usize).map(|d| d.0).unwrap_or("deck_0")).to_string(),
        }
    }

    pub fn source(self) -> Source {
        match self.kind {
            Kind::Back => match self.id {
                0 | 1 => Source::Start,
                11 => Source::Level(20),
                14 => Source::League(5),
                LEGEND_BACK => Source::Stage(JOURNEY.len() - 1),
                _ => Source::Shop,
            },
            Kind::Table => match TABLES.get(self.id as usize).and_then(|t| t.venue) {
                Some(0) => Source::Start,
                Some(v) => Source::Venue(v),
                None => Source::Shop,
            },
            Kind::Avatar => AVATARS.get(self.id as usize).map(|a| a.2).unwrap_or(Source::Start),
            Kind::Frame => FRAMES.get(self.id as usize).map(|f| f.2).unwrap_or(Source::Start),
            Kind::Fx | Kind::Deck => {
                if self.id == 0 {
                    Source::Start
                } else {
                    Source::Shop
                }
            }
        }
    }

    /// Shop price, for items sold in the shop.
    pub fn price(self) -> Option<i64> {
        (self.source() == Source::Shop).then(|| self.rarity().price())
    }

    pub fn all() -> Vec<Item> {
        Kind::ALL.iter().flat_map(|&k| (0..k.count()).map(move |i| Item::new(k, i))).collect()
    }
}

// ───────────────────────── decks ─────────────────────────

/// The decks (card faces), by the ids `assets::CardTextures` makes them from: the
/// Neapolitan scans, the same scans aged, the French deck, a modern deck of numerals, the
/// French deck in gold on black, the scans of two Spanish decks, printed in 1860 and in
/// 1878, those of an Italian one of 1827, those of three more Spanish decks, of Burgos, of
/// Cádiz and of Igualada, and those of an Italian one of Bologna. Saves keep the id: a new
/// deck goes at the end.
pub const DECKS: &[(&str, Rarity)] = &[
    ("deck_0", Rarity::Common),
    ("deck_1", Rarity::Common),
    ("deck_2", Rarity::Rare),
    ("deck_3", Rarity::Rare),
    ("deck_4", Rarity::Legendary),
    ("deck_5", Rarity::Rare),
    ("deck_6", Rarity::Rare),
    ("deck_7", Rarity::Rare),
    ("deck_8", Rarity::Rare),
    ("deck_9", Rarity::Rare),
    ("deck_10", Rarity::Rare),
    ("deck_11", Rarity::Rare),
];

/// Whether the courts of `deck` carry numbers, which the player has either way: 8, 9 and 10,
/// what the page, the knight and the king are worth, or 10, 11 and 12, as Spanish decks
/// number them (see [`crate::save::Profile::spanish_decks`]). Every deck but the French
/// ones, whose courts carry letters.
pub fn numbers_courts(deck: u16) -> bool {
    !matches!(deck, 2 | 4)
}

// ───────────────────────── card backs ─────────────────────────

/// Card backs, one per design of `escova_art::card_back` (same ids).
pub const BACKS: &[(&str, Rarity)] = &[
    ("back_0", Rarity::Common),
    ("back_1", Rarity::Common),
    ("back_2", Rarity::Common),
    ("back_3", Rarity::Common),
    ("back_4", Rarity::Rare),
    ("back_5", Rarity::Rare),
    ("back_6", Rarity::Rare),
    ("back_7", Rarity::Rare),
    ("back_8", Rarity::Rare),
    ("back_9", Rarity::Epic),
    ("back_10", Rarity::Epic),
    ("back_11", Rarity::Epic),
    ("back_12", Rarity::Legendary),
    ("back_13", Rarity::Legendary),
    ("back_14", Rarity::Legendary),
    ("back_15", Rarity::Legendary),
];

/// The card back only The Legend gives: beat the Journey's last stage to own it.
pub const LEGEND_BACK: u16 = 15;

/// Art for a card back id.
pub fn back_art(id: u16) -> Option<Art> {
    Some(Art::Back(id % escova_art::BACK_COUNT))
}

// ───────────────────────── tables and venues ─────────────────────────

pub struct TableDef {
    pub name: &'static str,
    pub rarity: Rarity,
    /// The Journey venue this table belongs to (None = sold in the shop).
    pub venue: Option<u8>,
    pub felt: FeltStyle,
    /// Wood around the felt.
    pub rail: Color,
    /// Accent of the venue (postcards, headers).
    pub accent: Color,
}

const fn felt(base: u32, light: u32, pattern: u32, pa: f32, kind: f32) -> FeltStyle {
    FeltStyle { base: hex(base), light: hex(light), pattern: hexa(pattern, pa), kind }
}

pub const TABLES: &[TableDef] = &[
    TableDef { name: "venue_0", rarity: Rarity::Common, venue: Some(0), felt: felt(0x1b5439, 0x2a7350, 0xffffff, 0.025, 1.0), rail: hex(0x3a2418), accent: hex(0x2f7a55) },
    TableDef { name: "venue_1", rarity: Rarity::Common, venue: Some(1), felt: felt(0x183a52, 0x245676, 0xffffff, 0.03, 3.0), rail: hex(0x2e2016), accent: hex(0x3a6a96) },
    TableDef { name: "venue_2", rarity: Rarity::Common, venue: Some(2), felt: felt(0x521826, 0x732636, 0xf3dfa2, 0.035, 2.0), rail: hex(0x3a2214), accent: hex(0x8a2a40) },
    TableDef { name: "venue_3", rarity: Rarity::Rare, venue: Some(3), felt: felt(0x3a1d46, 0x552b66, 0xf3dfa2, 0.04, 2.0), rail: hex(0x1a1214), accent: hex(0x6e3a86) },
    TableDef { name: "venue_4", rarity: Rarity::Rare, venue: Some(4), felt: felt(0x621a1e, 0x82292a, 0xf3dfa2, 0.04, 1.0), rail: hex(0x4a1e12), accent: hex(0x9a2e2e) },
    TableDef { name: "venue_5", rarity: Rarity::Rare, venue: Some(5), felt: felt(0x145452, 0x1f7672, 0xffffff, 0.03, 3.0), rail: hex(0x5a3a22), accent: hex(0x2a8a84) },
    TableDef { name: "venue_6", rarity: Rarity::Epic, venue: Some(6), felt: felt(0x2b3a48, 0x405466, 0xffffff, 0.04, 4.0), rail: hex(0x4a3220), accent: hex(0x5a7490) },
    TableDef { name: "venue_7", rarity: Rarity::Epic, venue: Some(7), felt: felt(0x131a31, 0x202e55, 0xf3dfa2, 0.12, 4.0), rail: hex(0x16100c), accent: hex(0x34477e) },
    TableDef { name: "venue_8", rarity: Rarity::Epic, venue: Some(8), felt: felt(0x6a1620, 0x8e2230, 0xf3dfa2, 0.05, 2.0), rail: hex(0x3a2414), accent: hex(0xa8303c) },
    TableDef { name: "venue_9", rarity: Rarity::Legendary, venue: Some(9), felt: felt(0x15130e, 0x2a2720, 0xe2bd62, 0.07, 1.0), rail: hex(0x2a1e10), accent: hex(0xb08a3a) },
    TableDef { name: "table_emerald", rarity: Rarity::Rare, venue: None, felt: felt(0x0e4f42, 0x1b7562, 0xbfffe0, 0.035, 2.0), rail: hex(0x3a2a1a), accent: hex(0x1f8a70) },
    TableDef { name: "table_bordeaux", rarity: Rarity::Epic, venue: None, felt: felt(0x44121e, 0x641c2e, 0xf3dfa2, 0.05, 1.0), rail: hex(0x24120c), accent: hex(0x80283c) },
    TableDef { name: "table_midnight", rarity: Rarity::Legendary, venue: None, felt: felt(0x0d1322, 0x1a2644, 0xcfe0ff, 0.2, 4.0), rail: hex(0x14101a), accent: hex(0x3a4a8a) },
];

pub const VENUE_COUNT: u8 = escova_art::VENUE_COUNT;

pub fn venue_name(v: u8) -> String {
    tr(TABLES[v.min(VENUE_COUNT - 1) as usize].name).to_string()
}

/// Where and when a venue stands on the Journey's map.
pub fn venue_place(v: u8) -> &'static str {
    tr(["venue_p0", "venue_p1", "venue_p2", "venue_p3", "venue_p4", "venue_p5", "venue_p6", "venue_p7", "venue_p8", "venue_p9"][v.min(VENUE_COUNT - 1) as usize])
}

/// A venue's page of the game's history.
pub fn venue_lore(v: u8) -> &'static str {
    tr(["venue_lore0", "venue_lore1", "venue_lore2", "venue_lore3", "venue_lore4", "venue_lore5", "venue_lore6", "venue_lore7", "venue_lore8", "venue_lore9"][v.min(VENUE_COUNT - 1) as usize])
}

/// One-line description of a venue.
pub fn venue_blurb(v: u8) -> &'static str {
    tr(["venue_d0", "venue_d1", "venue_d2", "venue_d3", "venue_d4", "venue_d5", "venue_d6", "venue_d7", "venue_d8", "venue_d9"][v.min(VENUE_COUNT - 1) as usize])
}

// ───────────────────────── quick chat ─────────────────────────

/// Quick chat phrases (sent by index online).
pub const CHAT: [&str; 12] = ["chat_hello", "chat_luck", "chat_nice", "chat_thanks", "chat_oops", "chat_wow", "chat_think", "chat_gg", "chat_escova", "chat_close", "chat_partner", "chat_again"];

// ───────────────────────── avatars ─────────────────────────

/// Avatars, one per object of `escova_art::avatar` (same ids): (name, rarity, how to get it).
pub const AVATARS: [(&str, Rarity, Source); 16] = [
    ("avatar_0", Rarity::Common, Source::Start),
    ("avatar_1", Rarity::Common, Source::Start),
    ("avatar_2", Rarity::Legendary, Source::League(6)),
    ("avatar_3", Rarity::Common, Source::Start),
    ("avatar_4", Rarity::Common, Source::Start),
    ("avatar_5", Rarity::Common, Source::Shop),
    ("avatar_6", Rarity::Common, Source::Shop),
    ("avatar_7", Rarity::Legendary, Source::Venue(9)),
    ("avatar_8", Rarity::Rare, Source::Shop),
    ("avatar_9", Rarity::Rare, Source::Shop),
    ("avatar_10", Rarity::Rare, Source::Level(10)),
    ("avatar_11", Rarity::Epic, Source::Shop),
    ("avatar_12", Rarity::Common, Source::Shop),
    ("avatar_13", Rarity::Epic, Source::Shop),
    ("avatar_14", Rarity::Rare, Source::Shop),
    ("avatar_15", Rarity::Epic, Source::Level(30)),
];

pub const AVATAR_COUNT: u16 = AVATARS.len() as u16;

/// Avatar ids from here on are the portraits of the Journey's characters (computer players
/// only: they are never owned).
pub const PORTRAIT_BASE: u16 = 1000;

/// The portrait of the opponent of Journey stage `i`.
pub fn stage_portrait(i: usize) -> u16 {
    PORTRAIT_BASE + i as u16
}

/// The portrait of the guest of Journey stage `i` (the guests come after the 40 opponents).
pub fn guest_portrait(i: usize) -> u16 {
    PORTRAIT_BASE + JOURNEY.len() as u16 + JOURNEY[..i].iter().filter(|s| !s.guest.is_empty()).count() as u16
}

/// Draws avatar `id` as a disc of diameter `d` centered at (cx, cy).
pub fn draw_avatar(c: &mut Ctx, id: u16, cx: f32, cy: f32, d: f32) {
    let art = if id >= PORTRAIT_BASE { Art::Portrait(id - PORTRAIT_BASE) } else { Art::Avatar(id % AVATAR_COUNT) };
    c.art.draw(&mut c.g, art, cx, cy, d, WHITE);
}

// ───────────────────────── frames ─────────────────────────

/// Avatar frames: (name, rarity, how to get it). All are earned, none are sold.
pub const FRAMES: [(&str, Rarity, Source); 10] = [
    ("frame_0", Rarity::Common, Source::Start),
    ("frame_1", Rarity::Common, Source::Level(5)),
    ("frame_2", Rarity::Rare, Source::Level(12)),
    ("frame_3", Rarity::Rare, Source::Venue(4)),
    ("frame_4", Rarity::Epic, Source::League(2)),
    ("frame_5", Rarity::Epic, Source::Level(25)),
    ("frame_6", Rarity::Epic, Source::League(3)),
    ("frame_7", Rarity::Legendary, Source::Venue(9)),
    ("frame_8", Rarity::Legendary, Source::League(5)),
    ("frame_9", Rarity::Legendary, Source::League(6)),
];

// ───────────────────────── escova effects ─────────────────────────

pub const FXS: &[(&str, Rarity)] = &[
    ("fx_0", Rarity::Common),
    ("fx_1", Rarity::Rare),
    ("fx_2", Rarity::Rare),
    ("fx_3", Rarity::Epic),
    ("fx_4", Rarity::Epic),
    ("fx_5", Rarity::Legendary),
];

/// Particle colors of each escova effect.
pub fn fx_palette(id: u16) -> &'static [u32] {
    match id {
        1 => &[0xf6eedb, 0xe8dcc0, 0xffffff, 0xd9c7a0],
        2 => &[0x3fbf8a, 0x1f8a62, 0xbff0d8, 0xf3dfa2],
        3 => &[0xd04050, 0x9a1f2e, 0xffb8c0, 0xf3dfa2],
        4 => &[0x6f9bd8, 0x2e4a8a, 0xd6e6ff, 0xf3dfa2],
        5 => &[0xffffff, 0xf3dfa2, 0xd6e6ff, 0xe2bd62, 0xb48ad8],
        _ => &[0xf3dfa2, 0xc9a24a, 0xfff6d8, 0xe2bd62],
    }
}

// ───────────────────────── leagues ─────────────────────────

pub fn league_name(tier: u8) -> String {
    tr(["league_0", "league_1", "league_2", "league_3", "league_4", "league_5", "league_6"][tier.min(6) as usize]).to_string()
}

/// "1 vs 1", "1 vs 1 vs 1" or "2 vs 2".
pub fn players_label(players: usize) -> &'static str {
    crate::i18n::tr(match players {
        3 => "mode_1v1v1",
        4 => "mode_2v2",
        _ => "mode_1v1",
    })
}

pub fn league_label(l: escova_core::ranking::League) -> String {
    let t = l.tier.index() as u8;
    if l.division > 0 {
        let roman = ["", "I", "II", "III", "IV"][l.division.min(4) as usize];
        format!("{} {}", league_name(t), roman)
    } else {
        league_name(t)
    }
}

/// Coins for reaching a league tier for the first time.
pub fn league_reward(tier: u8) -> i64 {
    [0, 60, 120, 200, 320, 500, 800][tier.min(6) as usize]
}

// ───────────────────────── levels ─────────────────────────

pub const MAX_LEVEL: u32 = escova_core::protocol::LEVEL_MAX as u32;

/// XP needed to go from `level` to `level + 1`.
pub fn xp_need(level: u32) -> u32 {
    40 + level * 20
}

/// Coins for reaching `level`.
pub fn level_reward(level: u32) -> i64 {
    12 + 3 * level as i64 + if level.is_multiple_of(5) { 30 } else { 0 }
}

// ───────────────────────── journey ─────────────────────────

pub const STAGES_PER_VENUE: usize = 4;

pub struct Stage {
    pub name: &'static str,
    pub avatar: u16,
    pub frame: u16,
    pub level: Level,
    pub target: u32,
    pub players: usize,
    /// Star 2: make this many escovas.
    pub escovas: u32,
    /// Star 3: win by this many points.
    pub margin: u32,
    /// Coins for the first win.
    pub coins: i64,
    /// A visitor at the table (empty: none): the local player's partner in 2 vs 2, or a
    /// third player on their own.
    pub guest: &'static str,
    /// String key of the line that introduces the guest.
    pub guest_line: &'static str,
}

impl Stage {
    const fn with_guest(self, guest: &'static str, guest_line: &'static str) -> Stage {
        Stage { guest, guest_line, ..self }
    }
}

#[allow(clippy::too_many_arguments)]
const fn st(name: &'static str, avatar: u16, frame: u16, level: Level, target: u32, players: usize, escovas: u32, margin: u32, coins: i64) -> Stage {
    // the prizes as written are of an easier economy: each pays a third of it
    Stage { name, avatar, frame, level, target, players, escovas, margin, coins: coins / 3, guest: "", guest_line: "" }
}

use Level::{Easy as E, Hard as H, Master as M, Medium as Md};

pub const JOURNEY: [Stage; 40] = [
    // 0 Corner Café
    st("Nico", 0, 0, E, 15, 2, 1, 3, 30),
    st("Lola", 3, 0, E, 15, 2, 1, 3, 35),
    st("Beppe", 6, 1, E, 15, 3, 1, 3, 40).with_guest("Hans", "guest_hans"),
    st("Tonico", 2, 1, Md, 15, 2, 2, 4, 75),
    // 1 Harbor Tavern
    st("Marina", 12, 1, E, 15, 2, 1, 3, 45),
    st("Salvatore", 7, 1, Md, 15, 2, 1, 3, 50),
    st("Rui & Pipo", 10, 1, Md, 15, 4, 1, 3, 55).with_guest("Tom", "guest_tom"),
    st("Captain Rosa", 5, 2, Md, 15, 2, 2, 4, 100),
    // 2 Vineyard Terrace
    st("Chiara", 4, 1, Md, 15, 2, 2, 4, 55),
    st("Enzo", 9, 2, Md, 15, 2, 2, 4, 60),
    st("Gemma", 13, 2, Md, 15, 3, 2, 4, 65).with_guest("Odile", "guest_odile"),
    st("Don Bacco", 8, 3, H, 15, 2, 2, 5, 120),
    // 3 Carnival Hall
    st("Arlecchino", 1, 2, Md, 15, 2, 2, 4, 65),
    st("Colombina", 15, 2, H, 15, 2, 2, 4, 70),
    st("Pierrot & Lia", 11, 3, H, 15, 4, 2, 4, 75).with_guest("Bauta", "guest_bauta"),
    st("Signor Domino", 14, 3, H, 15, 2, 2, 5, 140),
    // 4 Grand Hotel
    st("Isadora", 3, 3, H, 15, 2, 2, 5, 75),
    st("Duarte", 1, 3, H, 15, 3, 2, 5, 80).with_guest("Ada", "guest_ada"),
    st("Concierge Lino", 6, 3, H, 15, 2, 2, 5, 85),
    st("Count Alfonso", 2, 4, H, 15, 2, 3, 6, 160),
    // 5 Riviera Club
    st("Zahra", 12, 3, H, 15, 2, 2, 5, 85),
    st("Omar", 4, 4, H, 15, 2, 2, 5, 90),
    st("Sol & Mar", 13, 4, H, 15, 4, 2, 5, 95).with_guest("Leo", "guest_leo"),
    st("Karim", 5, 5, M, 15, 2, 3, 6, 180),
    // 6 Mountain Lodge
    st("Freya", 15, 4, H, 15, 2, 3, 6, 95),
    st("Yuki", 9, 4, M, 15, 3, 3, 6, 100).with_guest("Anouk", "guest_anouk"),
    st("Bjorn", 7, 5, M, 15, 2, 3, 6, 105),
    st("Madame Elsa", 8, 5, M, 15, 2, 3, 7, 200),
    // 7 Night Express
    st("Ash", 14, 5, M, 15, 2, 3, 6, 105),
    st("Rex", 10, 5, M, 15, 2, 3, 6, 110),
    st("The Night Owls", 0, 6, M, 15, 4, 3, 6, 115).with_guest("Pim", "guest_pim"),
    st("Lord Ember", 11, 6, M, 15, 2, 3, 7, 220),
    // 8 Opera House
    st("Luna", 3, 6, M, 15, 2, 3, 7, 115),
    st("Orion", 1, 6, M, 15, 3, 3, 7, 120).with_guest("Vale", "guest_vale"),
    st("Stella", 6, 7, M, 15, 2, 3, 7, 125),
    st("Maestro Astor", 5, 7, M, 15, 2, 3, 8, 240),
    // 9 Hall of Masters
    st("Golden Hand", 12, 7, M, 15, 2, 3, 7, 130),
    st("The Twins", 9, 8, M, 15, 4, 3, 7, 135).with_guest("Aldo", "guest_aldo"),
    st("Grand Master", 8, 8, M, 15, 2, 3, 7, 140),
    st("The Legend", 2, 9, M, 15, 2, 4, 9, 400),
];

// ───────────────────────── characters ─────────────────────────

/// How a Journey opponent talks at the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Persona {
    Warm,
    Proud,
    Stern,
    Playful,
    Sly,
    Elegant,
    Gruff,
    Sage,
}

impl Persona {
    pub const ALL: [Persona; 8] = [Persona::Warm, Persona::Proud, Persona::Stern, Persona::Playful, Persona::Sly, Persona::Elegant, Persona::Gruff, Persona::Sage];

    pub fn key(self) -> &'static str {
        match self {
            Persona::Warm => "warm",
            Persona::Proud => "proud",
            Persona::Stern => "stern",
            Persona::Playful => "playful",
            Persona::Sly => "sly",
            Persona::Elegant => "elegant",
            Persona::Gruff => "gruff",
            Persona::Sage => "sage",
        }
    }

    /// How a computer player who is not a Journey character talks: always the same for a
    /// name, so a player met again keeps their temper.
    pub fn of_name(name: &str) -> Persona {
        // FNV-1a: stable across runs and platforms, unlike the std hasher
        let h = name.to_lowercase().bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        Persona::ALL[h as usize % Persona::ALL.len()]
    }

    /// The trait shown in the album.
    pub fn name(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("persona_{}", self.key()))
    }
}

/// Moments a computer player comments on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// The match starts.
    Hello,
    /// They swept the table.
    Escova,
    /// The player swept the table.
    Hurt,
    /// They took the settebello.
    Sette,
    /// They lead after a round.
    Lead,
    /// They trail after a round.
    Behind,
    /// They won the match.
    Win,
    /// They lost the match.
    Lose,
    /// Their turn, now and then: thinking aloud.
    Think,
    /// They collected the 15 the player forgot to take.
    Sopro,
    /// The player collected the 15 they forgot to take.
    Caught,
    /// The player's partner applauds the player's escova or settebello.
    Praise,
}

impl Cue {
    #[cfg(test)]
    pub const ALL: [Cue; 12] = [
        Cue::Hello,
        Cue::Escova,
        Cue::Hurt,
        Cue::Sette,
        Cue::Lead,
        Cue::Behind,
        Cue::Win,
        Cue::Lose,
        Cue::Think,
        Cue::Sopro,
        Cue::Caught,
        Cue::Praise,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Cue::Hello => "hello",
            Cue::Escova => "escova",
            Cue::Hurt => "hurt",
            Cue::Sette => "sette",
            Cue::Lead => "lead",
            Cue::Behind => "behind",
            Cue::Win => "win",
            Cue::Lose => "lose",
            Cue::Think => "think",
            Cue::Sopro => "sopro",
            Cue::Caught => "caught",
            Cue::Praise => "praise",
        }
    }
}

/// The way the opponent of Journey stage `stage` talks.
pub fn stage_persona(stage: usize) -> Persona {
    PERSONAS[stage.min(PERSONAS.len() - 1)]
}

/// How many wordings a persona has for a moment (`strings_talk.rs`, numbered from 0).
pub fn line_count(p: Persona, cue: Cue) -> usize {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static COUNTS: OnceLock<HashMap<(&'static str, &'static str), usize>> = OnceLock::new();
    let counts = COUNTS.get_or_init(|| {
        let mut m = HashMap::new();
        for p in Persona::ALL {
            for c in [Cue::Hello, Cue::Escova, Cue::Hurt, Cue::Sette, Cue::Lead, Cue::Behind, Cue::Win, Cue::Lose, Cue::Think, Cue::Sopro, Cue::Caught, Cue::Praise] {
                let n = (0..).take_while(|v| crate::i18n::has(&format!("line_{}_{}_{v}", p.key(), c.key()))).count();
                m.insert((p.key(), c.key()), n);
            }
        }
        m
    });
    counts.get(&(p.key(), cue.key())).copied().unwrap_or(0)
}

/// What a persona says at a moment (`variant` picks a wording). Empty if nothing is written.
pub fn line(p: Persona, cue: Cue, variant: usize) -> &'static str {
    match line_count(p, cue) {
        0 => "",
        n => crate::i18n::tr_dyn(&format!("line_{}_{}_{}", p.key(), cue.key(), variant % n)),
    }
}

/// The album page of the opponent of stage `stage`: a short story and a catchphrase.
pub fn character_story(stage: usize) -> &'static str {
    crate::i18n::tr_dyn(&format!("char_story_{stage}"))
}

pub fn character_quote(stage: usize) -> &'static str {
    crate::i18n::tr_dyn(&format!("char_quote_{stage}"))
}

use Persona::{Elegant as PE, Gruff as PG, Playful as PP, Proud as PR, Sage as PS, Sly as PY, Stern as PT, Warm as PW};

/// Each Journey opponent's way of talking, in stage order.
pub const PERSONAS: [Persona; 40] = [
    PP, PW, PG, PY, // Corner Café
    PW, PG, PP, PT, // Harbor Tavern
    PW, PP, PS, PR, // Vineyard Terrace
    PP, PE, PW, PY, // Carnival Hall
    PE, PY, PW, PR, // Grand Hotel
    PS, PP, PW, PE, // Riviera Club
    PP, PS, PG, PT, // Mountain Lodge
    PG, PY, PP, PR, // Night Express
    PE, PP, PR, PT, // Opera House
    PR, PY, PT, PS, // Hall of Masters
];

/// Star milestones within a venue.
pub const STAR_MILESTONES: [u32; 3] = [4, 8, 12];

/// Coins for a venue's star milestone.
/// What is hidden in the scenery of a Journey venue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    /// A purse of coins tucked away somewhere.
    Purse,
    /// The venue's treasure chest.
    Chest,
}

/// Secrets hidden on each venue's map.
pub const SECRETS_PER_VENUE: usize = 3;

/// Where the secrets of each venue hide, in region units: the chest first, then two purses.
/// Each spot is tucked beside something in the region's art, away from the road and its stops.
const SECRET_SPOTS: [[(f32, f32); SECRETS_PER_VENUE]; VENUE_COUNT as usize] = [
    [(1064.0, 1293.0), (686.0, 743.0), (1736.0, 543.0)],   // behind the market stalls, under a café table, in the orange grove
    [(1064.0, 907.0), (257.0, 843.0), (1586.0, 1407.0)],   // among the casks on the quay, under the lighthouse pine, on the shipyard timber
    [(1050.0, 1164.0), (1807.0, 386.0), (143.0, 1186.0)],  // between the haystacks, behind the chapel, by the barn
    [(1657.0, 1229.0), (250.0, 550.0), (255.0, 1052.0)],   // in the garden, under the palm of the old square, on top of the Sugarloaf
    [(143.0, 1000.0), (1114.0, 1379.0), (1790.0, 845.0)],  // at the foot of the palm, under a jacaranda, in a flower bed
    [(236.0, 793.0), (1643.0, 374.0), (1050.0, 1214.0)],   // under the pine among the flowers, by the tennis court, in the bandstand garden
    [(1696.0, 1232.0), (1486.0, 857.0), (322.0, 1212.0)],  // by the boathouse, behind the market stalls, by a woodpile
    [(1679.0, 1385.0), (1064.0, 471.0), (214.0, 671.0)],   // on the drying yard, by the signal box, in the forest
    [(356.0, 962.0), (1000.0, 1407.0), (1840.0, 640.0)],   // at Leonardo's feet, by a clipped tree, on the cathedral steps
    [(190.0, 1304.0), (1836.0, 1300.0), (716.0, 786.0)],   // among the yew cones, behind a statue, under the cypresses
];

/// Secret `i` (venue * 3 + slot): its venue, its spot in that region and what it is.
pub fn secret(i: usize) -> (u8, (f32, f32), SecretKind) {
    let (v, s) = (i / SECRETS_PER_VENUE, i % SECRETS_PER_VENUE);
    let kind = if s == 0 { SecretKind::Chest } else { SecretKind::Purse };
    (v as u8, SECRET_SPOTS[v][s], kind)
}

pub const SECRET_COUNT: usize = SECRETS_PER_VENUE * VENUE_COUNT as usize;

/// Coins found in secret `i`: chests hold more, and the treasure grows up the map.
pub fn secret_coins(i: usize) -> i64 {
    let (v, _, kind) = secret(i);
    let v = v as i64;
    match kind {
        SecretKind::Purse => 4 + v * 2,
        SecretKind::Chest => 20 + v * 10,
    }
}

pub fn venue_star_reward(venue: u8, milestone: usize) -> i64 {
    let v = venue as i64;
    match milestone {
        0 => 20 + v * 8,
        1 => 40 + v * 12,
        _ => 70 + v * 24,
    }
}

#[cfg(test)]
mod character_tests {

    /// The secrets hide in the scenery: none lies on the road or under a stop's medallion.
    #[test]
    fn secrets_keep_off_the_road() {
        use escova_art::journey::{point, STOP_T};
        let mut bad = vec![];
        for i in 0..SECRET_COUNT {
            let (v, (x, y), _) = secret(i);
            let road = (0..=400).map(|k| point(v, k as f32 / 400.0)).map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()).fold(f32::MAX, f32::min);
            let stop = STOP_T.iter().map(|t| point(v, *t)).map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()).fold(f32::MAX, f32::min);
            if road < 96.0 || stop < 150.0 {
                bad.push((i, v, x, y, road as i32, stop as i32));
            }
        }
        assert!(bad.is_empty(), "secrets too close to the road or a stop: {bad:?}");
    }

    use super::*;

    #[test]
    fn every_character_has_texts() {
        for i in 0..JOURNEY.len() {
            assert!(crate::i18n::has(&format!("char_story_{i}")), "story {i}");
            assert!(crate::i18n::has(&format!("char_quote_{i}")), "quote {i}");
        }
        for p in Persona::ALL {
            assert!(crate::i18n::has(&format!("persona_{}", p.key())), "persona {p:?}");
            for c in Cue::ALL {
                // the moments that come up most have the most wordings, so they rarely repeat
                let want = match c {
                    Cue::Hello | Cue::Escova | Cue::Hurt | Cue::Think => 6,
                    Cue::Sopro | Cue::Caught | Cue::Praise => 4,
                    _ => 5,
                };
                assert!(line_count(p, c) >= want, "{p:?} {c:?}: {} lines, want {want}", line_count(p, c));
            }
        }
        // a quick-match name always talks the same way, and every way of talking is used
        assert_eq!(Persona::of_name("Luca"), Persona::of_name("luca"));
        let used: std::collections::HashSet<_> = crate::scenes::BOT_NAMES.iter().map(|n| Persona::of_name(n)).collect();
        assert!(used.len() >= 6, "bot names cover only {} personas", used.len());
    }
}

// ───────────────────────── daily challenges ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuestKind {
    Win,
    Play,
    Escovas,
    SetteBello,
    Coins,
    Sevens,
    WinOnline,
    Stars,
    WinHard,
    Primiera,
}

impl QuestKind {
    pub const ALL: [QuestKind; 10] = [
        QuestKind::Win,
        QuestKind::Play,
        QuestKind::Escovas,
        QuestKind::SetteBello,
        QuestKind::Coins,
        QuestKind::Sevens,
        QuestKind::WinOnline,
        QuestKind::Stars,
        QuestKind::WinHard,
        QuestKind::Primiera,
    ];

    /// Possible targets (one is picked).
    pub fn targets(self) -> &'static [u32] {
        match self {
            QuestKind::Win => &[2, 3],
            QuestKind::Play => &[3, 5],
            QuestKind::Escovas => &[3, 5, 8],
            QuestKind::SetteBello => &[1, 2],
            QuestKind::Coins => &[12, 20],
            QuestKind::Sevens => &[4, 6],
            QuestKind::WinOnline => &[1, 2],
            QuestKind::Stars => &[2, 3],
            QuestKind::WinHard => &[1],
            QuestKind::Primiera => &[2, 3],
        }
    }

    pub fn text(self, n: u32) -> String {
        let key = match self {
            QuestKind::Win => "q_win",
            QuestKind::Play => "q_play",
            QuestKind::Escovas => "q_escovas",
            QuestKind::SetteBello => "q_settebello",
            QuestKind::Coins => "q_coins",
            QuestKind::Sevens => "q_sevens",
            QuestKind::WinOnline => "q_win_online",
            QuestKind::Stars => "q_stars",
            QuestKind::WinHard => "q_win_hard",
            QuestKind::Primiera => "q_primiera",
        };
        trf(key, &[&n])
    }

    pub fn icon(self) -> Icon {
        match self {
            QuestKind::Win => Icon::Trophy,
            QuestKind::Play => Icon::Cards,
            QuestKind::Escovas => Icon::Broom,
            QuestKind::SetteBello => Icon::SetteBello,
            QuestKind::Coins => Icon::SuitCoins,
            QuestKind::Sevens => Icon::Sevens,
            QuestKind::WinOnline => Icon::Globe,
            QuestKind::Stars => Icon::Star,
            QuestKind::WinHard => Icon::Swords,
            QuestKind::Primiera => Icon::Primiera,
        }
    }

    /// (coins, xp) for a target.
    pub fn reward(self, n: u32) -> (i64, u32) {
        let hard = matches!(self, QuestKind::WinOnline | QuestKind::WinHard | QuestKind::SetteBello);
        let base = match self {
            QuestKind::Play => 20,
            QuestKind::Coins | QuestKind::Sevens => 6,
            QuestKind::Escovas | QuestKind::Primiera => 18,
            QuestKind::Stars => 35,
            _ => 40,
        } as i64;
        let coins = (base * n as i64 / 5).clamp(12, 32) + if hard { 8 } else { 0 };
        (coins, if hard { 40 } else { 25 })
    }
}

// ───────────────────────── achievements ─────────────────────────

pub struct AchDef {
    pub key: &'static str,
    /// Description, with the next tier's target as {0}.
    pub desc: &'static str,
    pub icon: Icon,
    pub tiers: [u32; 3],
}

/// The achievements, each with three tiers (bronze, silver, gold). Their place in this list
/// is what the save records claims by: new ones go at the end.
pub const ACHIEVEMENTS: &[AchDef] = &[
    AchDef { key: "ach_sweeper", desc: "ach_sweeper_d", icon: Icon::Broom, tiers: [25, 250, 1500] },
    AchDef { key: "ach_settebello", desc: "ach_settebello_d", icon: Icon::SetteBello, tiers: [10, 100, 500] },
    AchDef { key: "ach_wins", desc: "ach_wins_d", icon: Icon::Trophy, tiers: [25, 250, 1000] },
    AchDef { key: "ach_online", desc: "ach_online_d", icon: Icon::Swords, tiers: [10, 100, 500] },
    AchDef { key: "ach_master", desc: "ach_master_d", icon: Icon::Crown, tiers: [3, 25, 100] },
    AchDef { key: "ach_collector", desc: "ach_collector_d", icon: Icon::Album, tiers: [20, 40, 60] },
    AchDef { key: "ach_stars", desc: "ach_stars_d", icon: Icon::Star, tiers: [30, 75, 120] },
    AchDef { key: "ach_streak", desc: "ach_streak_d", icon: Icon::Flame, tiers: [5, 10, 20] },
    AchDef { key: "ach_duo", desc: "ach_duo_d", icon: Icon::Handshake, tiers: [10, 50, 250] },
    AchDef { key: "ach_coins", desc: "ach_coins_d", icon: Icon::SuitCoins, tiers: [250, 2500, 10000] },
    AchDef { key: "ach_biground", desc: "ach_biground_d", icon: Icon::Target, tiers: [2, 3, 4] },
    AchDef { key: "ach_trophies", desc: "ach_trophies_d", icon: Icon::Laurel, tiers: [600, 1500, 2850] },
    AchDef { key: "ach_veteran", desc: "ach_veteran_d", icon: Icon::Cards, tiers: [50, 500, 2500] },
    AchDef { key: "ach_perfect", desc: "ach_perfect_d", icon: Icon::Sparkle, tiers: [3, 15, 50] },
    AchDef { key: "ach_level", desc: "ach_level_d", icon: Icon::Medal, tiers: [10, 30, 60] },
    AchDef { key: "ach_globe", desc: "ach_globe_d", icon: Icon::Globe, tiers: [3, 20, 60] },
    AchDef { key: "ach_secrets", desc: "ach_secrets_d", icon: Icon::Key, tiers: [3, 15, 30] },
    AchDef { key: "ach_primiera", desc: "ach_primiera_d", icon: Icon::Hand, tiers: [25, 250, 1000] },
    AchDef { key: "ach_sevens", desc: "ach_sevens_d", icon: Icon::SuitCups, tiers: [100, 1000, 4000] },
    AchDef { key: "ach_cards", desc: "ach_cards_d", icon: Icon::Deck, tiers: [1000, 10000, 50000] },
    AchDef { key: "ach_hard", desc: "ach_hard_d", icon: Icon::Shield, tiers: [25, 250, 1000] },
    AchDef { key: "ach_hours", desc: "ach_hours_d", icon: Icon::Hourglass, tiers: [10, 100, 400] },
    AchDef { key: "ach_cups", desc: "ach_cups_d", icon: Icon::Trophy, tiers: [1, 10, 40] },
    AchDef { key: "ach_masters_cup", desc: "ach_masters_cup_d", icon: Icon::Crown, tiers: [1, 5, 20] },
    AchDef { key: "ach_arena", desc: "ach_arena_d", icon: Icon::Podium, tiers: [1, 10, 30] },
    AchDef { key: "ach_podiums", desc: "ach_podiums_d", icon: Icon::Laurel, tiers: [1, 10, 30] },
    AchDef { key: "ach_big_match", desc: "ach_big_match_d", icon: Icon::Bolt, tiers: [5, 8, 12] },
    AchDef { key: "ach_untouchable", desc: "ach_untouchable_d", icon: Icon::Sparkle, tiers: [1, 5, 15] },
    AchDef { key: "ach_master_streak", desc: "ach_master_streak_d", icon: Icon::Flame, tiers: [3, 5, 10] },
    AchDef { key: "ach_quests", desc: "ach_quests_d", icon: Icon::Calendar, tiers: [10, 100, 500] },
    AchDef { key: "ach_regular", desc: "ach_regular_d", icon: Icon::Users, tiers: [50, 500, 2000] },
    AchDef { key: "ach_lan", desc: "ach_lan_d", icon: Icon::Wifi, tiers: [5, 50, 200] },
    AchDef { key: "ach_fortune", desc: "ach_fortune_d", icon: Icon::Coin, tiers: [1000, 10000, 50000] },
    AchDef { key: "ach_patron", desc: "ach_patron_d", icon: Icon::Gift, tiers: [3, 8, 13] },
];

/// Medal metal of an achievement tier: (light, dark).
pub fn tier_metal(tier: usize) -> (Color, Color) {
    match tier {
        0 => (hex(0xf0c09a), hex(0x8a4a24)),
        1 => (hex(0xf4f4f1), hex(0x7d838e)),
        _ => (hex(0xf6e3a6), hex(0x9a7426)),
    }
}

/// Coins for claiming tier `t` (0..3) of an achievement.
pub fn ach_reward(t: usize) -> i64 {
    [30, 80, 200][t.min(2)]
}
