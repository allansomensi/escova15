//! Text rendering with the game fonts: Playfair Display for titles and numbers that matter,
//! Source Sans 3 for the interface. Optional soft shadow and letter spacing.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use macroquad::prelude::*;

use super::Gfx;

pub struct Fonts {
    /// Playfair Display Bold: titles.
    pub display: Font,
    /// Playfair Display Bold Italic.
    pub italic: Font,
    /// Source Sans 3 Bold: buttons, labels, numbers.
    pub black: Font,
    /// Source Sans 3 SemiBold: body text.
    pub bold: Font,
    /// Source Sans 3 Regular.
    pub regular: Font,
    /// Glyphs each font has been asked for: (style, char, pixel size).
    seen: RefCell<HashSet<(u8, char, u16)>>,
    /// Fonts whose glyph atlas may have grown since they last drew (one bit per style).
    stale: Cell<u8>,
}

impl Fonts {
    pub fn load() -> Fonts {
        let f = |b: &[u8]| {
            let mut f = load_ttf_font_from_bytes(b).expect("font");
            f.set_filter(FilterMode::Linear);
            f
        };
        Fonts {
            display: f(include_bytes!("../../../../assets/fonts/PlayfairDisplay_700Bold.ttf")),
            italic: f(include_bytes!("../../../../assets/fonts/PlayfairDisplay_700Bold_Italic.ttf")),
            black: f(include_bytes!("../../../../assets/fonts/SourceSans3_700Bold.ttf")),
            bold: f(include_bytes!("../../../../assets/fonts/SourceSans3_600SemiBold.ttf")),
            regular: f(include_bytes!("../../../../assets/fonts/SourceSans3_400Regular.ttf")),
            seen: RefCell::new(HashSet::new()),
            stale: Cell::new(0),
        }
    }

    /// Records the glyphs `s` needs at font size `fs`. A glyph the font hasn't drawn yet goes
    /// into its atlas, which may then grow.
    fn note(&self, style: Style, s: &str, fs: u16) {
        // the size macroquad caches glyphs at
        let px = (fs as f32 * macroquad::miniquad::window::dpi_scale()).ceil() as u16;
        let mut seen = self.seen.borrow_mut();
        let mut new = false;
        for ch in s.chars() {
            new |= seen.insert((style as u8, ch, px));
        }
        if new {
            self.stale.set(self.stale.get() | 1 << style as u8);
        }
    }

    /// Whether the atlas of `style` may grow when its text draws next, and clears the mark.
    /// When macroquad grows a font's atlas it deletes the old texture at once: text drawn
    /// earlier in the frame must be drawn before that (it still waits in the batch to be
    /// drawn with the old texture), and the old texture must not be left bound (see
    /// [`Gfx::park_textures`]).
    fn take_stale(&self, style: Style) -> bool {
        let bit = 1 << style as u8;
        let stale = self.stale.get() & bit != 0;
        self.stale.set(self.stale.get() & !bit);
        stale
    }

    fn get(&self, s: Style) -> &Font {
        match s {
            Style::Display => &self.display,
            Style::Italic => &self.italic,
            Style::Black => &self.black,
            Style::Bold => &self.bold,
            Style::Regular => &self.regular,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Serif titles.
    Display,
    /// Serif italic (accents, quotes).
    Italic,
    /// Sans bold (buttons, labels, numbers).
    Black,
    Bold,
    Regular,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// How to draw a string. `(x, y)` passed to [`Gfx::text`] is the anchor: horizontal per
/// `align`, vertical = middle of the capital letters.
#[derive(Clone, Copy, Debug)]
pub struct TextOpts {
    pub size: f32,
    pub style: Style,
    pub color: Color,
    pub align: Align,
    /// Outline color and width (design units).
    pub outline: Option<(Color, f32)>,
    /// Drop shadow color and vertical offset (design units).
    pub shadow: Option<(Color, f32)>,
    pub rot: f32,
    /// Extra space between letters, in ems.
    pub track: f32,
}

impl TextOpts {
    /// Plain body text.
    pub fn body(size: f32, color: Color) -> TextOpts {
        TextOpts { size, style: Style::Bold, color, align: Align::Left, outline: None, shadow: None, rot: 0.0, track: 0.0 }
    }

    /// Serif title in ivory with a soft shadow.
    pub fn title(size: f32) -> TextOpts {
        TextOpts {
            size,
            style: Style::Display,
            color: super::TEXT,
            align: Align::Center,
            outline: None,
            shadow: Some((Color::new(0.0, 0.0, 0.0, 0.45), (size * 0.05).max(1.0))),
            rot: 0.0,
            track: 0.0,
        }
    }

    /// Sans bold label (numbers, short labels) in ivory with a faint shadow.
    pub fn label(size: f32) -> TextOpts {
        TextOpts {
            size,
            style: Style::Black,
            color: super::TEXT,
            align: Align::Center,
            outline: None,
            shadow: Some((Color::new(0.0, 0.0, 0.0, 0.35), (size * 0.05).max(1.0))),
            rot: 0.0,
            track: 0.0,
        }
    }

    /// Small capitals label with letter spacing (section headers, buttons).
    pub fn caps(size: f32, color: Color) -> TextOpts {
        TextOpts { size, style: Style::Black, color, align: Align::Center, outline: None, shadow: None, rot: 0.0, track: 0.12 }
    }

    pub fn style(mut self, s: Style) -> Self {
        self.style = s;
        self
    }
    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn left(self) -> Self {
        self.align(Align::Left)
    }
    pub fn center(self) -> Self {
        self.align(Align::Center)
    }
    pub fn right(self) -> Self {
        self.align(Align::Right)
    }
    pub fn shadow(mut self, c: Color, dy: f32) -> Self {
        self.shadow = Some((c, dy));
        self
    }
    pub fn no_shadow(mut self) -> Self {
        self.shadow = None;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn rot(mut self, r: f32) -> Self {
        self.rot = r;
        self
    }
    pub fn track(mut self, t: f32) -> Self {
        self.track = t;
        self
    }
}

/// Quantizes a point size to limit glyph cache growth during zoom animations:
/// returns (font_size, font_scale).
fn quantize(pts: f32) -> (u16, f32) {
    let pts = pts.max(1.0);
    let q = (pts.log2() * 16.0).round() / 16.0;
    let base = 2f32.powf(q).round().clamp(1.0, 600.0);
    (base as u16, pts / base)
}

/// Height of capital letters relative to the font size.
fn cap_ratio(style: Style) -> f32 {
    match style {
        Style::Display | Style::Italic => 0.708,
        _ => 0.66,
    }
}

pub fn measure(g: &Gfx, s: &str, size: f32, style: Style) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let pts = size * g.s;
    let (fs, sc) = quantize(pts);
    g.fonts.note(style, s, fs);
    let d = measure_text(s, Some(g.fonts.get(style)), fs, sc);
    d.width / g.s
}

/// Width including letter spacing.
pub fn measure_opts(g: &Gfx, s: &str, o: &TextOpts) -> f32 {
    let w = measure(g, s, o.size, o.style);
    if o.track == 0.0 {
        return w;
    }
    let n = s.chars().count().saturating_sub(1) as f32;
    w + n * o.track * o.size
}

pub fn wrap(g: &Gfx, s: &str, size: f32, style: Style, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if measure(g, &cand, size, style) > max_w && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = cand;
            }
        }
        lines.push(cur);
    }
    lines
}

pub fn draw(g: &mut Gfx, s: &str, x: f32, y: f32, o: &TextOpts) -> f32 {
    if s.is_empty() || g.opacity() <= 0.002 {
        return 0.0;
    }
    let zoom = g.zoom();
    let pts = o.size * zoom * g.s;
    let (fs, sc) = quantize(pts);
    g.fonts.note(o.style, s, fs);
    if g.fonts.take_stale(o.style) {
        g.park_textures();
    }
    let font = g.fonts.get(o.style);
    let dims = measure_text(s, Some(font), fs, sc);
    let tracking = if o.rot == 0.0 { o.track * pts } else { 0.0 };
    let w = dims.width + tracking * s.chars().count().saturating_sub(1) as f32;
    let anchor = g.pt(x, y);
    let dx = match o.align {
        Align::Left => 0.0,
        Align::Center => -w * 0.5,
        Align::Right => -w,
    };
    let cap = pts * cap_ratio(o.style);
    let (sn, cs) = o.rot.sin_cos();
    // baseline origin, rotated around the anchor
    let lx = dx;
    let ly = cap * 0.5;
    let bx = anchor.x + lx * cs - ly * sn;
    let by = anchor.y + lx * sn + ly * cs;
    let a = g.opacity();
    let k = zoom * g.s;
    let params = |c: Color| TextParams {
        font: Some(font),
        font_size: fs,
        font_scale: sc,
        font_scale_aspect: 1.0,
        rotation: o.rot,
        color: Color::new(c.r, c.g, c.b, c.a * a),
    };
    // letter-spaced text: one glyph run per character
    let run = |x: f32, y: f32, c: Color| {
        if tracking == 0.0 {
            draw_text_ex(s, x, y, params(c));
        } else {
            let mut cx = x;
            let mut buf = [0u8; 4];
            for ch in s.chars() {
                let t: &str = ch.encode_utf8(&mut buf);
                draw_text_ex(t, cx, y, params(c));
                cx += measure_text(t, Some(font), fs, sc).width + tracking;
            }
        }
    };
    if let Some((sc_col, dy)) = o.shadow {
        let off = dy * k;
        let ow = o.outline.map(|(_, w)| w * k).unwrap_or(0.0);
        // shadow follows the outline silhouette
        if ow > 0.0 {
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::TAU / 8.0;
                draw_text_ex(s, bx + ang.cos() * ow - sn * off, by + ang.sin() * ow + cs * off, params(sc_col));
            }
        } else {
            run(bx - sn * off, by + cs * off, sc_col);
        }
    }
    if let Some((oc, ow)) = o.outline {
        let r = ow * k;
        let n = if r > 3.0 { 16 } else { 10 };
        for i in 0..n {
            let ang = i as f32 * std::f32::consts::TAU / n as f32;
            draw_text_ex(s, bx + ang.cos() * r, by + ang.sin() * r, params(oc));
        }
        if r > 3.0 {
            for i in 0..8 {
                let ang = (i as f32 + 0.5) * std::f32::consts::TAU / 8.0;
                draw_text_ex(s, bx + ang.cos() * r * 0.55, by + ang.sin() * r * 0.55, params(oc));
            }
        }
    }
    run(bx, by, o.color);
    w / g.s / zoom.max(0.0001)
}
