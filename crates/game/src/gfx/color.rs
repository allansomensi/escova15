//! Colors and the game palette.

use macroquad::color::Color;

pub const fn hex(h: u32) -> Color {
    Color::new(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 1.0)
}

pub const fn hexa(h: u32, a: f32) -> Color {
    Color::new(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a)
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

pub fn lighten(c: Color, t: f32) -> Color {
    mix(c, Color::new(1.0, 1.0, 1.0, c.a), t)
}

pub fn darken(c: Color, t: f32) -> Color {
    mix(c, Color::new(0.0, 0.0, 0.0, c.a), t)
}


// ───────────── Classic Table palette ─────────────

/// Deepest shade: shadows and fine dark lines.
pub const INK: Color = hex(0x120e0a);

// Wood, felt and leather
/// Dialogs and dark panels (charcoal leather).
pub const PANEL_TOP: Color = hex(0x2b241e);
pub const PANEL_BOTTOM: Color = hex(0x1b1713);
/// Raised surfaces inside panels (tiles, rows).
pub const SURFACE_TOP: Color = hex(0x332b24);
pub const SURFACE_BOTTOM: Color = hex(0x26201b);
/// Ivory paper (notes, cards).
pub const PAPER_TOP: Color = hex(0xf6eedb);
pub const PAPER_BOTTOM: Color = hex(0xe6d8b8);
pub const PAPER_LINE: Color = hex(0xc4ad7e);

// Brass
pub const BRASS_HI: Color = hex(0xf3dfa2);
pub const BRASS: Color = hex(0xc9a24a);
pub const BRASS_LO: Color = hex(0x8a6a2a);

// Text
pub const TEXT: Color = hex(0xf4ecd8);
pub const TEXT_DIM: Color = hex(0xb3a68b);
pub const TEXT_FAINT: Color = hex(0x7d725f);
/// Text on paper.
pub const TEXT_DARK: Color = hex(0x2a2018);
pub const TEXT_MUTED: Color = hex(0x7a6a52);

// Accents (muted, enamel-like)
pub const GOLD: Color = hex(0xe2bd62);
pub const EMERALD_DEEP: Color = hex(0x1d5a3d);
pub const WINE: Color = hex(0x9a2f36);
pub const WINE_DEEP: Color = hex(0x641c22);
pub const GOOD: Color = hex(0x7cc79a);
pub const BAD: Color = hex(0xe07a6e);

// Teams
pub const TEAM_US: Color = hex(0x7fa8e0);
pub const TEAM_THEM: Color = hex(0xd9776a);
