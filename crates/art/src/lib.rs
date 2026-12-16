//! Escova 15 vector art.
//!
//! Every function returns a complete, self-contained SVG document (`<svg xmlns=... width=...
//! height=... viewBox=...>`) as a `String`. The game rasterizes them with resvg at the exact
//! pixel size it needs, so they stay crisp on every screen.
//!
//! Art direction, "Classic Table" (shared by every module):
//! * A refined card room: green baize, dark walnut, antique brass, ivory paper, deep enamels.
//!   Think engraved medals, banknote guilloche, letterpress and old café card clubs.
//! * Never cartoonish: no thick black outlines, no bubbly shapes, no glossy plastic
//!   highlights, no faces or mascots, no candy colors. Shapes are precise and restrained.
//! * Outlines, where needed, are a darker shade of the fill (e.g. dark brass `#5a4218`),
//!   1 to 3 units wide. Metals use subtle gradients with a thin bright bevel on the inner edge.
//! * Ornament comes from fine detail: beaded rims, hatch engraving, laurel leaves, rosettes.
//! * No `<text>` except in the logo (font-family "Playfair Display"). No images, no CSS, no
//!   filters resvg cannot render. Gradient / clip ids are unique inside each document.
//! * Transparent background unless stated otherwise.

pub mod appicon;
pub mod avatars;
pub mod backs;
pub mod coin;
pub mod decks;
pub mod flags;
pub mod frames;
pub mod icons;
pub mod journey;
pub mod kit;
pub mod leagues;
pub mod logo;
pub mod portraits;
pub mod venues;

#[cfg(test)]
pub(crate) mod testkit;

/// Shared palette (SVG color strings).
pub mod palette {
    pub const BRASS_HI: &str = "#f3dfa2";
    pub const BRASS: &str = "#c9a24a";
    pub const BRASS_LO: &str = "#7a5a22";
    pub const BRASS_LINE: &str = "#5a4218";
    pub const SILVER_HI: &str = "#f4f4f1";
    pub const SILVER: &str = "#b9bdc5";
    pub const SILVER_LO: &str = "#5d636e";
    pub const COPPER_HI: &str = "#f2c6a0";
    pub const COPPER: &str = "#b5703f";
    pub const COPPER_LO: &str = "#5a2e14";
    pub const IVORY: &str = "#f4ecd8";
    pub const IVORY_LO: &str = "#ddd0b0";
    pub const INK: &str = "#1a1410";
    pub const FELT: &str = "#1a5c43";
    pub const FELT_DEEP: &str = "#0f3d2e";
    pub const WALNUT: &str = "#3a2418";
    pub const WALNUT_HI: &str = "#6b4430";
    pub const EMERALD: &str = "#1f5c46";
    pub const BURGUNDY: &str = "#6e1a26";
    pub const NAVY: &str = "#1c2c4c";
    pub const PLUM: &str = "#43213f";
}

/// Builds the outer `<svg>` element.
pub fn doc(w: u32, h: u32, body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>"#)
}

// ───────────────────────── icons (icons.rs) ─────────────────────────

/// Monochrome line icons. viewBox 128×128, drawn in pure white (`#fff`) so the game can tint
/// them; strokes 9 units wide with round caps and joins, filling roughly 104×104 in the middle.
/// A few icons use small solid parts where a line alone would not read (pips, dots, `Star`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    // navigation
    Home,
    /// Right-pointing play triangle.
    Play,
    /// Folded map with a dotted route (the Journey).
    Map,
    Globe,
    /// Open album / binder (the Collection).
    Album,
    /// Three-step podium (Ranking).
    Podium,
    User,
    Users,
    /// Simple robot head (bots / practice).
    Robot,
    Gear,
    /// Closed book (rules).
    Book,
    /// Paper list with check marks (daily challenges).
    Scroll,
    Gift,
    Handshake,
    Key,
    Link,
    // actions and status
    Close,
    Check,
    Plus,
    Minus,
    ArrowLeft,
    ArrowRight,
    ChevronDown,
    ChevronUp,
    Lock,
    Info,
    Question,
    Warning,
    Refresh,
    Copy,
    Pencil,
    /// Door with an arrow (leave).
    Exit,
    Clock,
    Hourglass,
    Calendar,
    /// Speech bubble (quick chat).
    Chat,
    SoundOn,
    SoundOff,
    MusicOn,
    MusicOff,
    Wifi,
    WifiOff,
    Fullscreen,
    Eye,
    Bell,
    /// Cloud (cloud save).
    Cloud,
    // progression
    /// Coin seen from the front, a ring with a small rosette.
    Coin,
    /// Solid five-pointed star.
    Star,
    /// Outlined five-pointed star.
    StarOutline,
    Trophy,
    /// Laurel wreath (rating).
    Laurel,
    Crown,
    /// Round medal on a ribbon.
    Medal,
    Flame,
    Target,
    /// Four-pointed sparkle.
    Sparkle,
    Bolt,
    Heart,
    Shield,
    /// Two crossed swords (ranked).
    Swords,
    // game
    /// Open hand taking cards (capture).
    Hand,
    /// Two playing cards fanned.
    Cards,
    /// Stack of card backs.
    Deck,
    /// A table top seen from above (felt cloth).
    Felt,
    /// Ornate ring (avatar frames).
    Ring,
    /// Broom (escova).
    Broom,
    /// The seven of coins: a card with a small coin and "7" pips (paths only).
    SetteBello,
    /// Four small cards fanned (most sevens).
    Sevens,
    /// Balance scale (primiera).
    Primiera,
    /// Spanish suit: coin (oro) with a rosette.
    SuitCoins,
    /// Spanish suit: chalice (copa).
    SuitCups,
    /// Spanish suit: straight sword (espada).
    SuitSwords,
    /// Spanish suit: knotted cudgel (basto).
    SuitClubs,
}

impl Icon {
    pub const ALL: &'static [Icon] = &[
        Icon::Home, Icon::Play, Icon::Map, Icon::Globe, Icon::Album, Icon::Podium, Icon::User, Icon::Users, Icon::Robot,
        Icon::Gear, Icon::Book, Icon::Scroll, Icon::Gift, Icon::Handshake, Icon::Key, Icon::Link, Icon::Close, Icon::Check,
        Icon::Plus, Icon::Minus, Icon::ArrowLeft, Icon::ArrowRight, Icon::ChevronDown, Icon::ChevronUp, Icon::Lock,
        Icon::Info, Icon::Question, Icon::Warning, Icon::Refresh, Icon::Copy, Icon::Pencil, Icon::Exit, Icon::Clock,
        Icon::Hourglass, Icon::Calendar, Icon::Chat, Icon::SoundOn, Icon::SoundOff, Icon::MusicOn, Icon::MusicOff,
        Icon::Wifi, Icon::WifiOff, Icon::Fullscreen, Icon::Eye, Icon::Bell, Icon::Cloud, Icon::Coin, Icon::Star, Icon::StarOutline,
        Icon::Trophy, Icon::Laurel, Icon::Crown, Icon::Medal, Icon::Flame, Icon::Target, Icon::Sparkle, Icon::Bolt,
        Icon::Heart, Icon::Shield, Icon::Swords, Icon::Hand, Icon::Cards, Icon::Deck, Icon::Felt, Icon::Ring, Icon::Broom,
        Icon::SetteBello, Icon::Sevens, Icon::Primiera, Icon::SuitCoins, Icon::SuitCups, Icon::SuitSwords, Icon::SuitClubs,
    ];
}

pub fn icon(i: Icon) -> String {
    icons::svg(i)
}

// ───────────────────────── coin (coin.rs) ─────────────────────────

/// The game currency in full color: an antique brass coin, front view, beaded rim, an
/// engraved rosette (the oro of the Spanish deck) in the middle. viewBox 128×128.
pub fn coin() -> String {
    coin::svg()
}

// ───────────────────────── flags (flags.rs) ─────────────────────────

/// Supported country codes (ISO 3166-1 alpha-2).
pub const COUNTRIES: &[&str] = &[
    "BR", "PT", "ES", "AR", "UY", "PY", "CL", "BO", "PE", "EC", "CO", "VE", "MX", "CU", "DO", "PR", "GT", "HN", "SV", "NI",
    "CR", "PA", "US", "CA", "GB", "IE", "FR", "IT", "DE", "NL", "BE", "CH", "AT", "PL", "SE", "NO", "DK", "FI", "AO", "MZ",
    "CV", "JP", "KR", "CN", "IN", "AU", "ZA", "MA", "TR", "RU", "UA", "GR", "RO", "IL", "PH",
];

/// Simplified, recognizable flag. viewBox 60×40, rectangular, no outline (the game rounds the
/// corners and draws the border). `None` for unknown codes.
pub fn flag(code: &str) -> Option<String> {
    flags::svg(code)
}

// ───────────────────────── leagues (leagues.rs) ─────────────────────────

/// Online leagues, named after the deck: 0 Clubs, 1 Cups, 2 Swords, 3 Coins, 4 Knight,
/// 5 King, 6 Settebello.
pub const LEAGUE_COUNT: u8 = 7;

/// League medallion for `tier` 0..7. Ornament grows with the tier. viewBox 240×240.
pub fn league(tier: u8) -> String {
    leagues::svg(tier.min(LEAGUE_COUNT - 1))
}

// ───────────────────────── venues (venues.rs) ─────────────────────────

/// Journey venues: 0 Corner Café (cup), 1 Harbor Tavern (anchor), 2 Vineyard Terrace (grapes),
/// 3 Carnival Hall (Venetian mask), 4 Grand Hotel (ornate key), 5 Riviera Club (sun over
/// waves), 6 Mountain Lodge (peaks and fir), 7 Night Express (crescent moon over rails),
/// 8 Opera House (lyre), 9 Hall of Masters (crown in a laurel wreath).
pub const VENUE_COUNT: u8 = 10;

/// Venue emblem: a round enamel medallion in the venue's color with a brass rim and an
/// engraved brass symbol. viewBox 240×240.
pub fn venue(n: u8) -> String {
    venues::svg(n.min(VENUE_COUNT - 1))
}

/// A venue's illustrated region of the Journey map (see [`journey`]).
pub fn journey_region(n: u8) -> String {
    journey::region(n.min(VENUE_COUNT - 1))
}

// ───────────────────────── frames (frames.rs) ─────────────────────────

pub const FRAME_COUNT: u16 = 10;

/// Avatar frame `id`: 0 Walnut, 1 Bronze, 2 Silver, 3 Gold, 4 Emerald, 5 Ruby, 6 Sapphire,
/// 7 Pearl, 8 Laurel, 9 Settebello. A circular ring; the inner disc of radius 76 around
/// (100,100) MUST stay fully transparent (the avatar is drawn below it). viewBox 200×200.
pub fn frame(id: u16) -> String {
    frames::svg(id % FRAME_COUNT)
}

// ───────────────────────── avatars (avatars.rs) ─────────────────────────

pub const AVATAR_COUNT: u16 = 24;

/// Portrait `id` of a Journey character (0..40 the opponents in order, 40..50 the guests),
/// on the same canvas as [`avatar`].
pub fn portrait(id: u16) -> String {
    portraits::svg(id)
}

/// Player avatar `id`: one object from the card room on an enamel field. 0 Broom, 1 Fan of
/// Cards, 2 Settebello, 3 Gold Coin, 4 Cup, 5 Sword, 6 Club, 7 Crown, 8 Knight, 9 Plumed Cap,
/// 10 Score Pad, 11 Pocket Watch, 12 Wine Glass, 13 Card-Room Lamp, 14 Card Case,
/// 15 Candlestick, 16 Cornicello, 17 Chimarrão, 18 Espresso, 19 Mandolin, 20 Carnival Mask,
/// 21 Hourglass, 22 Gramophone, 23 Rose (English names in `avatars::NAMES`). A full opaque
/// disc of radius 100 around (100,100), transparent corners; the object stays inside radius 64
/// so a frame (radius 78 to 97) can be drawn on top. viewBox 200×200.
pub fn avatar(id: u16) -> String {
    avatars::svg(id % AVATAR_COUNT)
}

// ───────────────────────── card backs (backs.rs) ─────────────────────────

/// Number of designed card backs (the classic photographed back is separate).
pub const BACK_COUNT: u16 = 16;

/// Card back design `id`. viewBox 640×1000, opaque, full bleed (the game rounds the corners
/// with a mask: keep important detail 36 px away from the edges).
pub fn card_back(id: u16) -> String {
    backs::svg(id % BACK_COUNT)
}

// ───────────────────────── app icon (appicon.rs) ─────────────────────────

/// Square application icon (window, taskbar, Store tiles). viewBox 256×256, transparent
/// outside the rounded tile.
pub fn app_icon() -> String {
    appicon::svg()
}

/// Simplified app icon for 16 to 32 px (same picture, fewer details).
pub fn app_icon_small() -> String {
    appicon::svg_small()
}

/// Android's adaptive icon, back layer (108 dp, viewBox 256×256): the felt to every edge.
pub fn app_icon_background() -> String {
    appicon::adaptive_background()
}

/// Android's adaptive icon, front layer (108 dp, viewBox 256×256): the medallion inside the
/// safe zone; `small` is the bolder one of tiny sizes (the notification icon).
pub fn app_icon_foreground(small: bool) -> String {
    appicon::adaptive_foreground(small)
}

// ───────────────────────── logo (logo.rs) ─────────────────────────

/// Game wordmark "Escova 15". viewBox 1000×360, transparent background.
pub fn logo() -> String {
    logo::svg()
}
