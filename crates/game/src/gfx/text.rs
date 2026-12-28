//! Text rendering with the game fonts: Playfair Display for titles and numbers that matter,
//! Source Sans 3 for the interface. Optional soft shadow and letter spacing.
//!
//! Glyphs are rasterized with fontdue into atlas pages the game owns. A page is only ever
//! filled in place, and the atlas starts over only at the start of a frame. (macroquad's own
//! font atlases replace their texture when they fill up, in the middle of a frame, while text
//! drawn earlier waits to be drawn with the old one: text glitched, and on some drivers the
//! screen flickered.)

use std::cell::RefCell;
use std::collections::HashMap;

use fontdue::{Font as Face, FontSettings};
use macroquad::models::Vertex;
use macroquad::prelude::*;

use super::Gfx;
use crate::emoji;

/// Side of an atlas page, in texels.
const PAGE: u16 = 2048;
/// Pages the atlas may fill before it starts over, at the start of the next frame.
const MAX_PAGES: usize = 3;
/// Transparent texels around each glyph, so filtering never reads a neighbour.
const PAD: u16 = 1;

/// A glyph at one pixel size: its metrics and, once drawn, where it sits in the atlas.
#[derive(Clone, Copy)]
struct Glyph {
    advance: f32,
    xmin: f32,
    ymin: f32,
    w: u16,
    h: u16,
    /// Page, and texel of the glyph's top-left corner.
    at: Option<(u16, u16, u16)>,
    /// The face it is drawn from: the style's own, or another bundled face when the style's
    /// lacks the character (see [`Fonts::glyph`]).
    face: u8,
}

/// The faces asked, in turn, for a character a style's face lacks: the other cut of the same
/// family first, then the other family.
const FALLBACK: [[u8; 4]; 5] = [[1, 2, 3, 4], [0, 2, 3, 4], [3, 4, 0, 1], [2, 4, 0, 1], [3, 2, 0, 1]];

/// The advance of a blank character `ch` (a space, or an invisible mark) that `face` has no
/// glyph for, at `px` pixels: from the face's own space, a narrow space narrow, a mark nothing.
/// None for any other character. (Playfair has no narrow no-break space, which [`fmt_num`]
/// puts between thousands, and drew a box there.)
///
/// [`fmt_num`]: crate::ui::widgets::fmt_num
fn blank_advance(face: &Face, ch: char, px: f32) -> Option<f32> {
    let space = || face.metrics(' ', px).advance_width;
    Some(match ch {
        // zero-width spaces and joiners, direction marks, variation selectors, soft hyphen
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{00AD}' => 0.0,
        '\u{200A}' => space() * 0.3,
        // thin and narrow no-break spaces, as Source Sans draws them (0.6 of its space)
        '\u{2009}' | '\u{202F}' | '\u{2006}' => space() * 0.6,
        '\u{2007}' => face.metrics('0', px).advance_width,
        '\u{2008}' => face.metrics('.', px).advance_width,
        '\u{2002}' => px * 0.5,
        '\u{2003}' | '\u{3000}' => px,
        '\u{2004}' => px / 3.0,
        '\u{2005}' => px / 4.0,
        c if c.is_whitespace() || c.is_control() => space(),
        _ => return None,
    })
}

/// A row of glyph cells in a page.
struct Shelf {
    y: u16,
    h: u16,
    /// Where the next cell goes.
    x: u16,
}

struct Page {
    tex: Texture2D,
    shelves: Vec<Shelf>,
    /// First row below the shelves.
    bottom: u16,
}

impl Page {
    fn new() -> Page {
        let tex = crate::assets::texture_plain(PAGE, PAGE, &vec![0; PAGE as usize * PAGE as usize * 4]);
        Page { tex, shelves: vec![], bottom: 0 }
    }

    /// Room for a cell of `w` × `h` texels: its top-left corner.
    fn alloc(&mut self, w: u16, h: u16) -> Option<(u16, u16)> {
        if w > PAGE {
            return None;
        }
        // the lowest shelf the cell fits in, if it isn't much taller than the cell
        let shelf = self.shelves.iter_mut().filter(|s| s.h >= h && s.h <= h + h / 4 + 2 && PAGE - s.x >= w).min_by_key(|s| s.h);
        if let Some(s) = shelf {
            let at = (s.x, s.y);
            s.x += w;
            return Some(at);
        }
        if PAGE - self.bottom < h {
            return None;
        }
        let y = self.bottom;
        self.bottom += h;
        self.shelves.push(Shelf { y, h, x: w });
        Some((0, y))
    }
}

struct Atlas {
    /// By (style, char, pixel size).
    glyphs: HashMap<(u8, char, u16), Glyph>,
    pages: Vec<Page>,
    /// Scratch for uploads.
    cell: Vec<u8>,
}

pub struct Fonts {
    /// Indexed by [`Style`].
    faces: [Face; 5],
    atlas: RefCell<Atlas>,
}

/// The bundled faces, in [`Style`] order.
fn faces() -> [Face; 5] {
    let f = |b: &[u8]| Face::from_bytes(b, FontSettings::default()).expect("font");
    [
        f(include_bytes!("../../../../assets/fonts/PlayfairDisplay_700Bold.ttf")),
        f(include_bytes!("../../../../assets/fonts/PlayfairDisplay_700Bold_Italic.ttf")),
        f(include_bytes!("../../../../assets/fonts/SourceSans3_700Bold.ttf")),
        f(include_bytes!("../../../../assets/fonts/SourceSans3_600SemiBold.ttf")),
        f(include_bytes!("../../../../assets/fonts/SourceSans3_400Regular.ttf")),
    ]
}

impl Fonts {
    pub fn load() -> Fonts {
        Fonts { faces: faces(), atlas: RefCell::new(Atlas { glyphs: HashMap::new(), pages: vec![Page::new()], cell: vec![] }) }
    }

    /// The atlas's first page, which is never replaced (see [`Self::begin_frame`]).
    pub(super) fn first_page(&self) -> Texture2D {
        self.atlas.borrow().pages[0].tex.clone()
    }

    /// Call at the start of every frame, before anything is drawn. An atlas that has grown
    /// past its pages starts over here, while no text waits to be drawn from it.
    pub fn begin_frame(&mut self) {
        let a = self.atlas.get_mut();
        if a.pages.len() > MAX_PAGES {
            for p in a.pages.drain(1..) {
                crate::assets::release_texture(p.tex);
            }
            a.pages[0].shelves.clear();
            a.pages[0].bottom = 0;
            for g in a.glyphs.values_mut() {
                g.at = None;
            }
        }
    }

    /// The glyph of `ch` at `px` pixels. A character the style's face lacks is never drawn as
    /// a box: a blank one keeps the face's spacing ([`blank_advance`]), any other is drawn
    /// from the first bundled face that has it ([`FALLBACK`]).
    fn glyph(&self, style: Style, ch: char, px: u16) -> Glyph {
        let key = (style as u8, ch, px);
        if let Some(g) = self.atlas.borrow().glyphs.get(&key) {
            return *g;
        }
        let own = style as u8;
        let g = if emoji::svg(ch).is_some() {
            // a square picture sitting a little below the baseline
            let em = px as f32;
            let side = (em * 0.9).round().max(1.0);
            Glyph { advance: em * 1.02, xmin: (em * 0.06).round(), ymin: -(em * 0.12).round(), w: side as u16, h: side as u16, at: None, face: own }
        } else {
            let has = |f: u8| self.faces[f as usize].lookup_glyph_index(ch) != 0;
            let blank = if has(own) { None } else { blank_advance(&self.faces[own as usize], ch, px as f32) };
            match blank {
                Some(advance) => Glyph { advance, xmin: 0.0, ymin: 0.0, w: 0, h: 0, at: None, face: own },
                None => {
                    // (a character no face has keeps the style's own missing-glyph box)
                    let face = if has(own) { own } else { FALLBACK[own as usize].into_iter().find(|&f| has(f)).unwrap_or(own) };
                    let m = self.faces[face as usize].metrics(ch, px as f32);
                    Glyph { advance: m.advance_width, xmin: m.xmin as f32, ymin: m.ymin as f32, w: m.width as u16, h: m.height as u16, at: None, face }
                }
            }
        };
        self.atlas.borrow_mut().glyphs.insert(key, g);
        g
    }

    /// Width of `s` at `px` pixels, in pixels.
    fn advance(&self, style: Style, s: &str, px: u16) -> f32 {
        s.chars().map(|ch| self.glyph(style, ch, px).advance).sum()
    }

    /// Where the glyph sits in the atlas, rasterizing it the first time. None for glyphs
    /// with nothing to draw (spaces).
    fn place(&self, style: Style, ch: char, px: u16, g: Glyph) -> Option<(u16, u16, u16)> {
        if g.at.is_some() || g.w == 0 || g.h == 0 {
            return g.at;
        }
        // emoji: their own colors; letters: white, the coverage in alpha
        let picture = emoji::svg(ch).and_then(|svg| emoji::raster(svg, g.w as u32)).filter(|(w, h, _)| *w == g.w as u32 && *h == g.h as u32);
        let (coverage, gw, gh) = match &picture {
            Some((w, h, _)) => (vec![], *w as u16, *h as u16),
            None => {
                let (m, cov) = self.faces[g.face as usize].rasterize(ch, px as f32);
                (cov, m.width as u16, m.height as u16)
            }
        };
        let (cw, ch_) = (gw + PAD * 2, gh + PAD * 2);
        let a = &mut *self.atlas.borrow_mut();
        let mut spot = a.pages.iter_mut().enumerate().find_map(|(i, p)| p.alloc(cw, ch_).map(|xy| (i, xy)));
        if spot.is_none() {
            a.pages.push(Page::new());
            let i = a.pages.len() - 1;
            spot = a.pages[i].alloc(cw, ch_).map(|xy| (i, xy));
        }
        let (i, (x, y)) = spot?;
        // white, the coverage in alpha, with a clear border (written too: a page that starts
        // over keeps its old pixels)
        a.cell.clear();
        a.cell.resize(cw as usize * ch_ as usize * 4, 255);
        for row in 0..ch_ as usize {
            for col in 0..cw as usize {
                let inside = (PAD as usize..(PAD + gw) as usize).contains(&col) && (PAD as usize..(PAD + gh) as usize).contains(&row);
                let o = (row * cw as usize + col) * 4;
                if !inside {
                    a.cell[o + 3] = 0;
                    continue;
                }
                let src = (row - PAD as usize) * gw as usize + col - PAD as usize;
                match &picture {
                    Some((_, _, rgba)) => a.cell[o..o + 4].copy_from_slice(&rgba[src * 4..src * 4 + 4]),
                    None => a.cell[o + 3] = coverage[src],
                }
            }
        }
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.texture_update_part(a.pages[i].tex.raw_miniquad_id(), x as i32, y as i32, cw as i32, ch_ as i32, &a.cell);
        let at = (i as u16, x + PAD, y + PAD);
        if let Some(g) = a.glyphs.get_mut(&(style as u8, ch, px)) {
            g.at = Some(at);
        }
        Some(at)
    }

    /// Batches the glyph quads of `s` with its baseline starting at (x, y) (screen points),
    /// `px` pixels scaled by `scale`, turned by `rot` around that point.
    #[allow(clippy::too_many_arguments)]
    fn run(&self, s: &str, x: f32, y: f32, style: Style, px: u16, scale: f32, rot: f32, color: Color, natural: bool) {
        let dpi = macroquad::miniquad::window::dpi_scale();
        let (sn, cs) = rot.sin_cos();
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.draw_mode(DrawMode::Triangles);
        let mut pen = 0.0;
        for ch in s.chars() {
            let g = self.glyph(style, ch, px);
            if let Some((page, tx, ty)) = self.place(style, ch, px, g) {
                // as macroquad lays out text: the glyph's top-left corner, turned with the
                // baseline, and the quad turned around that corner
                let (ox, oy) = (g.xmin * scale + pen, g.ymin * scale);
                let gh = g.h as f32 * scale;
                let x0 = (ox * cs + (gh + oy) * sn) / dpi + x;
                let y0 = (ox * sn - (gh + oy) * cs) / dpi + y;
                let (w, h) = (g.w as f32 * scale / dpi, gh / dpi);
                let corner = |u: f32, v: f32| (x0 + u * cs - v * sn, y0 + u * sn + v * cs);
                let k = 1.0 / PAGE as f32;
                let (u0, v0, u1, v1) = (tx as f32 * k, ty as f32 * k, (tx + g.w) as f32 * k, (ty + g.h) as f32 * k);
                let quad = [(corner(0.0, 0.0), u0, v0), (corner(w, 0.0), u1, v0), (corner(w, h), u1, v1), (corner(0.0, h), u0, v1)];
                let col = if natural && emoji::svg(ch).is_some() { Color::new(1.0, 1.0, 1.0, color.a) } else { color };
                // drawn by the shapes' material (see [`super::shaders::SHAPE`]): prm.x = -1
                let v = quad.map(|((px, py), u, v)| Vertex { normal: vec4(-1.0, 0.0, 0.0, 0.0), ..Vertex::new(px, py, 0.0, u, v, col) });
                if super::fill::on() {
                    super::fill::add(super::fill::TEXT, super::fill::quad_area(quad.map(|(p, _, _)| p)) * dpi * dpi);
                }
                gl.texture(Some(&self.atlas.borrow().pages[page as usize].tex));
                gl.geometry(&v, &[0, 1, 2, 0, 2, 3]);
            }
            pen += g.advance * scale;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// The pixel size glyphs of font size `fs` are rasterized at.
fn pixels(fs: u16) -> u16 {
    (fs as f32 * dpi()).ceil() as u16
}

fn dpi() -> f32 {
    macroquad::miniquad::window::dpi_scale()
}

/// Height of capital letters relative to the font size.
fn cap_ratio(style: Style) -> f32 {
    match style {
        Style::Display | Style::Italic => 0.708,
        _ => 0.66,
    }
}

/// A font size with the player's text size setting: small text grows by the whole factor,
/// sizes from 32 up (titles, big numbers) keep theirs, so layouts built around them hold.
pub fn scaled(g: &Gfx, size: f32) -> f32 {
    if g.text_scale == 1.0 {
        return size;
    }
    let k = ((32.0 - size) / 12.0).clamp(0.0, 1.0);
    size * (1.0 + (g.text_scale - 1.0) * k)
}

/// High contrast: the dim text tones drawn close to full ivory (or ink, on paper), however
/// faded they were asked for.
fn contrast(c: Color) -> Color {
    let same = |a: Color, b: Color| (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() < 0.004;
    let base = Color::new(c.r, c.g, c.b, 1.0);
    let to = if same(base, super::TEXT_DIM) {
        super::mix(super::TEXT_DIM, super::TEXT, 0.8)
    } else if same(base, super::TEXT_FAINT) {
        super::mix(super::TEXT_FAINT, super::TEXT, 0.7)
    } else if same(base, super::TEXT_MUTED) {
        super::mix(super::TEXT_MUTED, super::TEXT_DARK, 0.75)
    } else {
        return c;
    };
    Color::new(to.r, to.g, to.b, c.a.max(0.92))
}

/// The face text of `style` at `size` (before the text size setting) is drawn in: high
/// contrast sets the small serif italic of hints, captions and quotes upright and heavier,
/// which reads far better on the felt; titles keep theirs. Measuring goes through it too, so
/// layouts fit what is drawn.
pub fn face(g: &Gfx, style: Style, size: f32) -> Style {
    if g.contrast && style == Style::Italic && size < 24.0 { Style::Bold } else { style }
}

pub fn measure(g: &Gfx, s: &str, size: f32, style: Style) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let style = face(g, style, size);
    let size = scaled(g, size);
    let (fs, sc) = quantize(size * g.s);
    let px = pixels(fs);
    g.fonts.advance(style, s, px) * sc / dpi() / g.s
}

/// Width including letter spacing.
pub fn measure_opts(g: &Gfx, s: &str, o: &TextOpts) -> f32 {
    let w = measure(g, s, o.size, o.style);
    if o.track == 0.0 {
        return w;
    }
    let n = s.chars().count().saturating_sub(1) as f32;
    w + n * o.track * scaled(g, o.size)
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
    let mut o = *o;
    o.style = face(g, o.style, o.size);
    o.size = scaled(g, o.size);
    if g.contrast {
        o.color = contrast(o.color);
    }
    let o = &o;
    let zoom = g.zoom();
    let pts = o.size * zoom * g.s;
    let (fs, sc) = quantize(pts);
    let px = pixels(fs);
    let fonts = &g.fonts;
    let width = |s: &str| fonts.advance(o.style, s, px) * sc / dpi();
    let tracking = if o.rot == 0.0 { o.track * pts } else { 0.0 };
    let w = width(s) + tracking * s.chars().count().saturating_sub(1) as f32;
    let anchor = g.pt(x, y);
    let dx = match o.align {
        Align::Left => 0.0,
        Align::Center => -w * 0.5,
        Align::Right => -w,
    };
    if crate::a11y::on() && g.opacity() > 0.2 && o.color.a > 0.2 {
        crate::a11y::text(s, Rect::new(anchor.x + dx, anchor.y - pts * 0.5, w, pts));
    }
    let cap = pts * cap_ratio(o.style);
    let (sn, cs) = o.rot.sin_cos();
    // baseline origin, rotated around the anchor
    let lx = dx;
    let ly = cap * 0.5;
    let bx = anchor.x + lx * cs - ly * sn;
    let by = anchor.y + lx * sn + ly * cs;
    let a = g.opacity();
    let k = zoom * g.s;
    // `natural`: emoji keep their own colors (the text itself); shadows and outlines tint them
    let text = |s: &str, x: f32, y: f32, c: Color, natural: bool| fonts.run(s, x, y, o.style, px, sc, o.rot, Color::new(c.r, c.g, c.b, c.a * a), natural);
    // letter-spaced text: one glyph run per character
    let run = |x: f32, y: f32, c: Color, natural: bool| {
        if tracking == 0.0 {
            text(s, x, y, c, natural);
        } else {
            let mut cx = x;
            let mut buf = [0u8; 4];
            for ch in s.chars() {
                let t: &str = ch.encode_utf8(&mut buf);
                text(t, cx, y, c, natural);
                cx += width(t) + tracking;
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
                text(s, bx + ang.cos() * ow - sn * off, by + ang.sin() * ow + cs * off, sc_col, false);
            }
        } else {
            run(bx - sn * off, by + cs * off, sc_col, false);
        }
    }
    if let Some((oc, ow)) = o.outline {
        let r = ow * k;
        let n = if r > 3.0 { 16 } else { 10 };
        for i in 0..n {
            let ang = i as f32 * std::f32::consts::TAU / n as f32;
            text(s, bx + ang.cos() * r, by + ang.sin() * r, oc, false);
        }
        if r > 3.0 {
            for i in 0..8 {
                let ang = (i as f32 + 0.5) * std::f32::consts::TAU / 8.0;
                text(s, bx + ang.cos() * r * 0.55, by + ang.sin() * r * 0.55, oc, false);
            }
        }
    }
    run(bx, by, o.color, true);
    w / g.s / zoom.max(0.0001)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character the interface writes is drawn from some face, or as a blank, in every
    /// style: no translation and no number falls into a missing-glyph box.
    #[test]
    fn every_interface_character_has_a_glyph() {
        let faces = faces();
        let texts = [
            include_str!("../strings.rs"),
            include_str!("../strings_it.rs"),
            include_str!("../strings_fr.rs"),
            include_str!("../strings_talk.rs"),
            include_str!("../strings_talk_it.rs"),
            include_str!("../strings_talk_fr.rs"),
        ];
        // what the code writes itself: the separators of numbers, its marks and quotes
        let code = "\u{202F}\u{00A0}·–—…×•“”«»";
        let chars = texts.iter().flat_map(|s| s.chars()).chain(code.chars()).filter(|c| !c.is_ascii() && emoji::svg(*c).is_none());
        for ch in chars {
            for (style, face) in faces.iter().enumerate() {
                let has = |f: &Face| f.lookup_glyph_index(ch) != 0;
                let drawn = has(face) || blank_advance(face, ch, 20.0).is_some() || FALLBACK[style].iter().any(|&f| has(&faces[f as usize]));
                assert!(drawn, "U+{:04X} has no glyph for style {style}", ch as u32);
            }
        }
    }

    /// The narrow space between thousands is narrower than a space in the serif, which lacks it.
    #[test]
    fn narrow_space_is_narrow() {
        let faces = faces();
        let serif = &faces[Style::Display as usize];
        assert_eq!(serif.lookup_glyph_index('\u{202F}'), 0);
        let (narrow, space) = (blank_advance(serif, '\u{202F}', 40.0), serif.metrics(' ', 40.0).advance_width);
        assert!(narrow.is_some_and(|w| w > 0.0 && w < space));
        assert_eq!(blank_advance(serif, 'a', 40.0), None);
    }
}
