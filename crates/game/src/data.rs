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

    /// Price in the shop (decks have a price of their own: [`DECK_PRICE`]).
    pub fn price(self) -> i64 {
        match self {
            Rarity::Common => 600,
            Rarity::Rare => 1500,
            Rarity::Epic => 4000,
            Rarity::Legendary => 9500,
        }
    }
}

// ───────────────────────── economy ─────────────────────────
//
// Coins are scarce on purpose. A day of play (about ten matches against the Medium
// computer, half of them won, and the three daily challenges) pays about two hundred: a
// Common piece takes a few such days, a deck or an Epic piece a few weeks, a Legendary one
// well over a month. Coins can also be put at stake (a quick match played for coins, the
// entry to the higher Cups and Arenas), so a good player earns faster and a reckless one
// loses what they saved.

/// Every deck sold in the shop costs the same: they differ in look, not in worth.
pub const DECK_PRICE: i64 = 3500;

/// Coins for each change of the player's name (the name chosen on the first launch is free).
pub const RENAME_PRICE: i64 = 1000;

/// Coins for replacing a daily challenge: the first replacement of the day is free, then
/// these, one after the other.
pub const REROLL_PRICES: [i64; 2] = [50, 100];

/// What a quick match can be played for: nothing, or one of these stakes, each open from
/// an account level.
pub const STAKES: [(i64, u32); 5] = [(25, 1), (50, 3), (100, 8), (250, 15), (500, 25)];

/// What a won stake returns, in tenths of the stake, by the computer's level: the harder the
/// opponent, the better the odds paid. Three players at the table pay half as much again.
pub fn stake_payout(stake: i64, level: escova_core::ai::Level, players: usize) -> i64 {
    let tenths = [13, 16, 20, 25][level.index()];
    let tenths = if players == 3 { tenths * 3 / 2 } else { tenths };
    stake * tenths / 10
}

/// Coins for the day's first win.
pub const FIRST_WIN_COINS: i64 = 30;

/// Coins and experience for finishing the tutorial, paid once.
pub const TUTORIAL_REWARD: (i64, u32) = (40, 30);

/// The bonus on a won match's coins for a run of wins: +10% for each win in a row after
/// the first, up to +50%.
pub fn streak_bonus_pct(streak: u32) -> i64 {
    (streak.saturating_sub(1).min(5) * 10) as i64
}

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
    /// Beating this secret master (see [`Hidden`]) for the first time.
    Hidden(u8),
}

impl Source {
    pub fn describe(self) -> String {
        match self {
            Source::Start => tr("unlock_start").to_string(),
            Source::Shop => tr("unlock_shop").to_string(),
            Source::Level(l) => trf("unlock_level", &[&l]),
            Source::Venue(v) => trf("unlock_venue", &[&venue_name(v)]),
            Source::League(t) => trf("unlock_league", &[&league_name(t)]),
            Source::Stage(i) => trf("unlock_stage", &[&stage_name(i)]),
            // a riddle, not a name: the master is found by working it out
            Source::Hidden(k) => Hidden::ALL[(k as usize).min(Hidden::ALL.len() - 1)].hint().to_string(),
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
            Kind::Fx if self.id >= HIDDEN_FX => Source::Hidden((self.id - HIDDEN_FX) as u8),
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
        (self.source() == Source::Shop).then(|| if self.kind == Kind::Deck { DECK_PRICE } else { self.rarity().price() })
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
    TableDef { name: "table_slate", rarity: Rarity::Common, venue: None, felt: felt(0x26313a, 0x3a4854, 0xffffff, 0.025, 3.0), rail: hex(0x2a2420), accent: hex(0x5a6c7c) },
    TableDef { name: "table_sapphire", rarity: Rarity::Rare, venue: None, felt: felt(0x0f2a5c, 0x1d4488, 0xf3dfa2, 0.04, 1.0), rail: hex(0x1c1410), accent: hex(0x3060b0) },
    TableDef { name: "table_tobacco", rarity: Rarity::Rare, venue: None, felt: felt(0x4a3018, 0x6a4626, 0xf3dfa2, 0.035, 3.0), rail: hex(0x24160c), accent: hex(0x9a6a36) },
    TableDef { name: "table_rosewood", rarity: Rarity::Epic, venue: None, felt: felt(0x4c1430, 0x6e2046, 0xf6d6e0, 0.05, 2.0), rail: hex(0x22100c), accent: hex(0xa03a68) },
    TableDef { name: "table_copper", rarity: Rarity::Epic, venue: None, felt: felt(0x5a2a12, 0x7e3c1c, 0xf3c890, 0.06, 1.0), rail: hex(0x2c1810), accent: hex(0xc06a30) },
    TableDef { name: "table_jade", rarity: Rarity::Legendary, venue: None, felt: felt(0x0b3a30, 0x16604e, 0xe2bd62, 0.16, 4.0), rail: hex(0x1a120c), accent: hex(0x2fa082) },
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
pub const AVATARS: [(&str, Rarity, Source); 24] = [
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
    ("avatar_16", Rarity::Rare, Source::Shop),
    ("avatar_17", Rarity::Common, Source::Shop),
    ("avatar_18", Rarity::Common, Source::Shop),
    ("avatar_19", Rarity::Rare, Source::Shop),
    ("avatar_20", Rarity::Epic, Source::Shop),
    ("avatar_21", Rarity::Rare, Source::Level(20)),
    ("avatar_22", Rarity::Legendary, Source::Shop),
    ("avatar_23", Rarity::Epic, Source::Shop),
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
    ("fx_6", Rarity::Common),
    ("fx_7", Rarity::Rare),
    ("fx_8", Rarity::Rare),
    ("fx_9", Rarity::Epic),
    ("fx_10", Rarity::Epic),
    ("fx_11", Rarity::Legendary),
    // the secret masters' prizes, never sold
    ("fx_12", Rarity::Legendary),
    ("fx_13", Rarity::Legendary),
    ("fx_14", Rarity::Legendary),
];

/// The first escova effect won from a secret master (one each, in [`Hidden::ALL`] order).
pub const HIDDEN_FX: u16 = 12;

/// Particle colors of each escova effect.
pub fn fx_palette(id: u16) -> &'static [u32] {
    match id {
        1 => &[0xf6eedb, 0xe8dcc0, 0xffffff, 0xd9c7a0],
        2 => &[0x3fbf8a, 0x1f8a62, 0xbff0d8, 0xf3dfa2],
        3 => &[0xd04050, 0x9a1f2e, 0xffb8c0, 0xf3dfa2],
        4 => &[0x6f9bd8, 0x2e4a8a, 0xd6e6ff, 0xf3dfa2],
        5 => &[0xffffff, 0xf3dfa2, 0xd6e6ff, 0xe2bd62, 0xb48ad8],
        // embers
        6 => &[0xff9a3c, 0xe05a1c, 0xffd27a, 0xb8321a],
        // frost
        7 => &[0xe8f6ff, 0xb8dcf6, 0x8ab8e6, 0xffffff],
        // green and gold
        8 => &[0x1f9a4a, 0xf2d22e, 0x2a4fa8, 0xffffff],
        // carnival
        9 => &[0xe0405a, 0xf2c230, 0x3aa8e0, 0x7ac04a, 0xb060d0, 0xff8a3c],
        // aurora
        10 => &[0x5ff0c8, 0x7a8af0, 0xb46ae6, 0xd6fff0],
        // shower of coins
        11 => &[0xf3dfa2, 0xe2bd62, 0xc9a24a, 0xfff6d8],
        // mountain mist: frost and a cold, pale light
        12 => &[0xeaf4ff, 0xc4dcf0, 0x9ab8d8, 0xffffff, 0x7a96b8],
        // harbour lanterns: warm lights over dark water
        13 => &[0xffc65a, 0xff9a3c, 0xffe6a8, 0x3a6a8a, 0xf3dfa2],
        // the settebello: gold coins and red rose petals
        14 => &[0xe2bd62, 0xf3dfa2, 0xc81e3a, 0x9a1428, 0xfff6d8],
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
    [0, 100, 200, 350, 550, 800, 1200][tier.min(6) as usize]
}

// ───────────────────────── levels ─────────────────────────

pub const MAX_LEVEL: u32 = escova_core::protocol::LEVEL_MAX as u32;

/// XP needed to go from `level` to `level + 1`.
pub fn xp_need(level: u32) -> u32 {
    40 + level * 20
}

/// Coins for reaching `level`: more the higher it is, and a round level pays a bonus.
pub fn level_reward(level: u32) -> i64 {
    20 + 4 * level as i64 + if level.is_multiple_of(10) { 150 } else if level.is_multiple_of(5) { 60 } else { 0 }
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
    // the prizes as written are of an easier economy: each pays half of it
    Stage { name, avatar, frame, level, target, players, escovas, margin, coins: coins / 2, guest: "", guest_line: "" }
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

    /// How this temper plays its cards: small leanings on the close calls, so the same
    /// level feels different against the cautious Sage and the bold Proud one.
    pub fn style(self) -> escova_core::ai::Style {
        use escova_core::ai::Style;
        let s = Style::NEUTRAL;
        match self {
            // likes the coins and the company, takes a chance now and then
            Persona::Warm => Style { coins: 1.2, whim: 6, ..s },
            // goes for the big hauls and is not afraid of what is left on the table
            Persona::Proud => Style { caution: 0.75, cards: 1.25, whim: 3, ..s },
            // never leaves a gift on the table, keeps the sevens close
            Persona::Stern => Style { caution: 1.3, sevens: 1.2, whim: 1, ..s },
            // plays fast and on a hunch
            Persona::Playful => Style { caution: 0.7, whim: 14, ..s },
            // careful, and an eye on the coins
            Persona::Sly => Style { caution: 1.2, coins: 1.3, whim: 4, ..s },
            // the beautiful cards: sevens and coins
            Persona::Elegant => Style { sevens: 1.3, coins: 1.15, whim: 3, ..s },
            // takes all it can carry
            Persona::Gruff => Style { cards: 1.4, caution: 0.85, whim: 5, ..s },
            // patient: the primiera and a tidy table
            Persona::Sage => Style { caution: 1.25, sevens: 1.25, ..s },
        }
    }

    /// How often this temper speaks with the turns of phrase of their place, when they have
    /// one: the easy-going ones often, the formal ones only now and then.
    pub fn regional(self) -> f32 {
        match self {
            Persona::Playful | Persona::Warm => 0.42,
            Persona::Gruff => 0.38,
            Persona::Sly => 0.32,
            Persona::Proud => 0.26,
            Persona::Sage => 0.22,
            Persona::Elegant | Persona::Stern => 0.18,
        }
    }

    /// How quickly this temper plays (a factor on the time a computer player takes).
    pub fn tempo(self) -> f32 {
        match self {
            Persona::Playful => 0.75,
            Persona::Proud | Persona::Gruff => 0.85,
            Persona::Warm | Persona::Sly => 1.0,
            Persona::Elegant => 1.1,
            Persona::Stern => 1.15,
            Persona::Sage => 1.25,
        }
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
    /// The match starts, and the player beat them the last time: they want it back.
    Revenge,
    /// The match starts, and they beat the player the last time.
    Again,
}

impl Cue {
    #[cfg(test)]
    pub const ALL: [Cue; 14] = [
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
        Cue::Revenge,
        Cue::Again,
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
            Cue::Revenge => "revenge",
            Cue::Again => "again",
        }
    }
}

/// The way the opponent of Journey stage `stage` talks.
pub fn stage_persona(stage: usize) -> Persona {
    PERSONAS[stage.min(PERSONAS.len() - 1)]
}

/// A place whose people have their own turns of phrase, said now and then by the Journey
/// characters who live there (`strings_region.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// The Naples café.
    Napoli,
    /// The Serra Gaúcha: the vineyard terrace and the Gramado lodge.
    Gaucho,
    /// The Rio carnival.
    Carioca,
    /// Buenos Aires, in the tango years.
    Lunfardo,
}

impl Region {
    #[cfg(test)]
    pub const ALL: [Region; 4] = [Region::Napoli, Region::Gaucho, Region::Carioca, Region::Lunfardo];

    /// The region of a Journey venue, if its people speak with one.
    pub fn of_venue(v: u8) -> Option<Region> {
        match v {
            0 => Some(Region::Napoli),
            2 | 6 => Some(Region::Gaucho),
            3 => Some(Region::Carioca),
            4 => Some(Region::Lunfardo),
            _ => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Region::Napoli => "r_napoli",
            Region::Gaucho => "r_gaucho",
            Region::Carioca => "r_carioca",
            Region::Lunfardo => "r_lunfardo",
        }
    }
}

/// Whose wordings a computer player says: a persona's, a place's, or a secret master's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voice {
    Persona(Persona),
    Region(Region),
    Hidden(Hidden),
}

impl Voice {
    const ALL: [Voice; 15] = [
        Voice::Persona(Persona::Warm),
        Voice::Persona(Persona::Proud),
        Voice::Persona(Persona::Stern),
        Voice::Persona(Persona::Playful),
        Voice::Persona(Persona::Sly),
        Voice::Persona(Persona::Elegant),
        Voice::Persona(Persona::Gruff),
        Voice::Persona(Persona::Sage),
        Voice::Region(Region::Napoli),
        Voice::Region(Region::Gaucho),
        Voice::Region(Region::Carioca),
        Voice::Region(Region::Lunfardo),
        Voice::Hidden(Hidden::Ghost),
        Voice::Hidden(Hidden::Stranger),
        Voice::Hidden(Hidden::Lady),
    ];

    /// The part of the string keys `line_<key>_<cue>_<n>` that names the voice.
    fn key(self) -> &'static str {
        match self {
            Voice::Persona(p) => p.key(),
            Voice::Region(r) => r.key(),
            Voice::Hidden(h) => h.line_key(),
        }
    }
}

impl From<Persona> for Voice {
    fn from(p: Persona) -> Voice {
        Voice::Persona(p)
    }
}

/// How many wordings a voice has for a moment (numbered from 0 in the talk tables).
pub fn line_count(v: impl Into<Voice>, cue: Cue) -> usize {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    const CUES: [Cue; 14] = [Cue::Hello, Cue::Escova, Cue::Hurt, Cue::Sette, Cue::Lead, Cue::Behind, Cue::Win, Cue::Lose, Cue::Think, Cue::Sopro, Cue::Caught, Cue::Praise, Cue::Revenge, Cue::Again];
    static COUNTS: OnceLock<HashMap<(Voice, Cue), usize>> = OnceLock::new();
    let counts = COUNTS.get_or_init(|| {
        let mut m = HashMap::new();
        for v in Voice::ALL {
            for c in CUES {
                let n = (0..).take_while(|n| crate::i18n::has(&format!("line_{}_{}_{n}", v.key(), c.key()))).count();
                m.insert((v, c), n);
            }
        }
        m
    });
    counts.get(&(v.into(), cue)).copied().unwrap_or(0)
}

/// What a voice says at a moment (`variant` picks a wording). Empty if nothing is written.
pub fn line(v: impl Into<Voice>, cue: Cue, variant: usize) -> &'static str {
    let v = v.into();
    match line_count(v, cue) {
        0 => "",
        n => crate::i18n::tr_dyn(&format!("line_{}_{}_{}", v.key(), cue.key(), variant % n)),
    }
}

/// The name of the opponent of stage `stage` as the player's language says it (a title such
/// as Captain or Count is translated; a plain name stays as it is).
pub fn stage_name(stage: usize) -> &'static str {
    let i = stage.min(JOURNEY.len() - 1);
    let key = format!("char_name_{i}");
    if crate::i18n::has(&key) { crate::i18n::tr_dyn(&key) } else { JOURNEY[i].name }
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

// ───────────────────────── secret masters ─────────────────────────

/// The secret masters: Journey characters who are not on the road, and come to the map only
/// when something rare is true (`strings_hidden.rs` holds their texts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hidden {
    /// An old player of the Serra Gaúcha, by the fire of the Mountain Lodge, at midnight by
    /// the player's own clock.
    Ghost,
    /// A seafarer in a dark cape, at the Harbor Tavern, for whoever found every treasure
    /// hidden on its map.
    Stranger,
    /// A lady devoted to the settebello, at the Corner Café, on the seventh of July only.
    Lady,
}

impl Hidden {
    pub const ALL: [Hidden; 3] = [Hidden::Ghost, Hidden::Stranger, Hidden::Lady];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn key(self) -> &'static str {
        match self {
            Hidden::Ghost => "ghost",
            Hidden::Stranger => "stranger",
            Hidden::Lady => "lady",
        }
    }

    fn line_key(self) -> &'static str {
        match self {
            Hidden::Ghost => "h_ghost",
            Hidden::Stranger => "h_stranger",
            Hidden::Lady => "h_lady",
        }
    }

    pub fn name(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("hidden_{}", self.key()))
    }

    /// The album page.
    pub fn story(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("hidden_story_{}", self.key()))
    }

    pub fn quote(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("hidden_quote_{}", self.key()))
    }

    /// A riddle that tells, without naming them, when and where they come.
    pub fn hint(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("hidden_hint_{}", self.key()))
    }

    /// A line on the map while they are there.
    pub fn teaser(self) -> &'static str {
        crate::i18n::tr_dyn(&format!("hidden_here_{}", self.key()))
    }

    /// The venue where they show themselves.
    pub fn venue(self) -> u8 {
        match self {
            Hidden::Ghost => 6,
            Hidden::Stranger => 1,
            Hidden::Lady => 0,
        }
    }

    /// The turns of phrase of their place, now and then.
    pub fn region(self) -> Option<Region> {
        match self {
            Hidden::Ghost => Some(Region::Gaucho),
            Hidden::Stranger => None,
            Hidden::Lady => Some(Region::Napoli),
        }
    }

    /// How they talk and play.
    pub fn persona(self) -> Persona {
        match self {
            Hidden::Ghost => Persona::Sage,
            Hidden::Stranger => Persona::Sly,
            Hidden::Lady => Persona::Elegant,
        }
    }

    /// Their leanings at the table: a little more of their persona's.
    pub fn style(self) -> escova_core::ai::Style {
        use escova_core::ai::Style;
        let s = self.persona().style();
        match self {
            // patient: never leaves a fifteen on the table for the player
            Hidden::Ghost => Style { caution: 1.45, sevens: 1.3, whim: 0, ..s },
            // after the coins, and a hand that is hard to read
            Hidden::Stranger => Style { coins: 1.4, caution: 1.2, whim: 5, ..s },
            // the sevens above all, the settebello first
            Hidden::Lady => Style { sevens: 1.7, coins: 1.3, whim: 2, ..s },
        }
    }

    pub fn level(self) -> Level {
        Level::Master
    }

    /// The avatar id of their portrait (after the Journey's characters and guests).
    pub fn portrait(self) -> u16 {
        PORTRAIT_BASE + escova_art::portraits::HIDDEN_BASE + self.index() as u16
    }

    /// The frame around their portrait.
    pub fn frame(self) -> u16 {
        match self {
            Hidden::Ghost => 7,
            Hidden::Stranger => 6,
            Hidden::Lady => 8,
        }
    }

    /// The escova effect the first win over them gives (never sold).
    pub fn prize(self) -> Item {
        Item::new(Kind::Fx, HIDDEN_FX + self.index() as u16)
    }

    /// Coins for the first win over them (besides the prize).
    pub fn coins(self) -> i64 {
        300
    }

    /// Whether they are on the map now: their venue reached and their moment come.
    pub fn present(self, j: &crate::save::Journey, now: &crate::clock::Local) -> bool {
        if j.venue() < self.venue() {
            return false;
        }
        match self {
            Hidden::Ghost => now.hour == 0,
            Hidden::Stranger => (0..SECRETS_PER_VENUE).all(|s| j.secrets.contains(&((self.venue() as usize * SECRETS_PER_VENUE + s) as u16))),
            Hidden::Lady => now.month == 7 && now.day == 7,
        }
    }
}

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
        SecretKind::Purse => 8 + v * 3,
        SecretKind::Chest => 40 + v * 15,
    }
}

pub fn venue_star_reward(venue: u8, milestone: usize) -> i64 {
    let v = venue as i64;
    match milestone {
        0 => 30 + v * 12,
        1 => 60 + v * 18,
        _ => 100 + v * 36,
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
                    Cue::Sopro | Cue::Caught | Cue::Praise | Cue::Revenge | Cue::Again => 4,
                    _ => 5,
                };
                assert!(line_count(p, c) >= want, "{p:?} {c:?}: {} lines, want {want}", line_count(p, c));
            }
        }
        // every place and every secret master has a word for every moment of a rival
        for v in Region::ALL.map(Voice::Region).into_iter().chain(Hidden::ALL.map(Voice::Hidden)) {
            for c in Cue::ALL.into_iter().filter(|&c| c != Cue::Praise) {
                let want = 2;
                assert!(line_count(v, c) >= want, "{v:?} {c:?}: {} lines, want {want}", line_count(v, c));
            }
        }
        for h in Hidden::ALL {
            for k in ["hidden", "hidden_story", "hidden_quote", "hidden_hint", "hidden_here"] {
                assert!(crate::i18n::has(&format!("{k}_{}", h.key())), "{k} {h:?}");
            }
            assert!(h.prize().source() == Source::Hidden(h.index() as u8) && h.prize().price().is_none(), "{h:?}'s prize is theirs alone");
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

    /// (coins, xp) for a target: a bigger target pays more, the hardest kinds a bonus.
    pub fn reward(self, n: u32) -> (i64, u32) {
        let hard = matches!(self, QuestKind::WinOnline | QuestKind::WinHard | QuestKind::SetteBello);
        let base = match self {
            QuestKind::Play => 30,
            QuestKind::Coins | QuestKind::Sevens => 10,
            QuestKind::Escovas | QuestKind::Primiera => 30,
            QuestKind::Stars => 50,
            _ => 60,
        } as i64;
        let coins = (base * n as i64 / 5).clamp(25, 70) + if hard { 15 } else { 0 };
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
    AchDef { key: "ach_bello", desc: "ach_bello_d", icon: Icon::SetteBello, tiers: [1, 10, 50] },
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
    AchDef { key: "ach_visitor", desc: "ach_visitor_d", icon: Icon::Map, tiers: [5, 30, 100] },
    AchDef { key: "ach_hidden", desc: "ach_hidden_d", icon: Icon::Eye, tiers: [1, 2, 3] },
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
    [40, 120, 300][t.min(2)]
}
