//! Rendering kit: a resolution-independent design space, batched SDF shapes, cards,
//! textures, backgrounds and text.
//!
//! Design space: the screen is `w × h` design units with `h` ≈ 900 (`w` adapts to the
//! window's aspect ratio, never below 1280). A phone's screen is shorter: there `h` is
//! [`PHONE_H`] to [`DESIGN_H`], by its size (see [`crate::touch::design_h`]), so that
//! everything is drawn larger. Everything is converted to macroquad points
//! when vertices are emitted, so text and shapes stay crisp at any size or DPI.

pub mod color;
pub mod shaders;
pub mod text;

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams, UniformType};
use macroquad::models::Vertex;
use macroquad::prelude::*;

pub use color::*;
pub use text::{Align, Fonts, Style, TextOpts};

/// Reference design height.
pub const DESIGN_H: f32 = 900.0;
/// Minimum design width (narrow windows are scaled down to keep this).
pub const MIN_W: f32 = 1280.0;
/// The design height of a phone's screen (landscape): every screen works down to it.
pub const PHONE_H: f32 = 600.0;
/// The narrowest design width on a phone (a phone held sideways is wider still).
pub const PHONE_MIN_W: f32 = 960.0;

#[derive(Clone, Copy, Debug)]
struct Xf {
    a: f32,
    tx: f32,
    ty: f32,
    alpha: f32,
}

impl Xf {
    const ID: Xf = Xf { a: 1.0, tx: 0.0, ty: 0.0, alpha: 1.0 };
}

/// What the frames cost the graphics card, for `ESCOVA_PERF`: the pixels shaded by each
/// material in a frame (overdraw included). Off, it costs one relaxed load per quad.
pub mod fill {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Slots: the materials in their order, then text, then plain textures.
    pub const SLOTS: usize = 12;
    pub const NAMES: [&str; SLOTS] = ["plain", "shape", "stroke", "card", "glow", "backdrop", "felt", "masked", "tinted", "warp", "text", "image"];
    pub const TEXT: usize = 10;
    pub const IMAGE: usize = 11;

    static ON: AtomicBool = AtomicBool::new(false);
    thread_local! {
        static PX: [Cell<f64>; SLOTS] = Default::default();
    }

    pub fn enable() {
        ON.store(true, Ordering::Relaxed);
    }

    pub fn on() -> bool {
        ON.load(Ordering::Relaxed)
    }

    /// Counts `px` physical pixels shaded in `slot`.
    pub fn add(slot: usize, px: f32) {
        if on() {
            PX.with(|p| p[slot].set(p[slot].get() + px as f64));
        }
    }

    /// The area of the part of a convex quad (corners in order, in points) that lies on the
    /// screen: what the graphics card shades of it.
    pub fn quad_area(p: [(f32, f32); 4]) -> f32 {
        let (sw, sh) = (macroquad::prelude::screen_width(), macroquad::prelude::screen_height());
        // clipped against each edge of the screen in turn (Sutherland–Hodgman; a quad clipped
        // by four edges keeps at most eight corners)
        let (mut poly, mut n) = ([(0.0f32, 0.0f32); 8], 4);
        poly[..4].copy_from_slice(&p);
        let edges: [(usize, f32, bool); 4] = [(0, 0.0, true), (0, sw, false), (1, 0.0, true), (1, sh, false)];
        for (axis, at, keep_above) in edges {
            let inside = |q: (f32, f32)| {
                let v = if axis == 0 { q.0 } else { q.1 };
                if keep_above { v >= at } else { v <= at }
            };
            let (mut out, mut m) = ([(0.0f32, 0.0f32); 8], 0);
            for i in 0..n {
                let (a, b) = (poly[i], poly[(i + 1) % n]);
                if inside(a) && m < 8 {
                    out[m] = a;
                    m += 1;
                }
                if inside(a) != inside(b) && m < 8 {
                    let (va, vb) = if axis == 0 { (a.0, b.0) } else { (a.1, b.1) };
                    let t = (at - va) / (vb - va);
                    out[m] = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    m += 1;
                }
            }
            (poly, n) = (out, m);
            if n == 0 {
                return 0.0;
            }
        }
        let mut a = 0.0;
        for i in 0..n {
            let (x0, y0) = poly[i];
            let (x1, y1) = poly[(i + 1) % n];
            a += x0 * y1 - x1 * y0;
        }
        (a * 0.5).abs()
    }

    /// [`quad_area`] of an upright rectangle from `a` to `b` (points).
    pub fn rect_area(a: (f32, f32), b: (f32, f32)) -> f32 {
        quad_area([a, (b.0, a.1), b, (a.0, b.1)])
    }

    /// The pixels counted since the last call.
    pub fn take() -> [f64; SLOTS] {
        PX.with(|p| std::array::from_fn(|i| p[i].replace(0.0)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mat {
    Default,
    Shape,
    Stroke,
    Card,
    Additive,
    Backdrop,
    Felt,
    Masked,
    Tinted,
    Warp,
}

/// How far inside its edge an outline of corner radius `r` and thickness `thick` reaches
/// (design units, `aa` = one pixel): its straight sides reach `thick`, its rounded corners
/// cut in further, to where the square hole left inside them touches the inner arc.
fn stroke_band(r: f32, thick: f32, aa: f32) -> f32 {
    let inner = (r - thick - aa * 2.0).max(0.0);
    (thick + aa * 2.0).max(r - inner * std::f32::consts::FRAC_1_SQRT_2) + aa
}

/// Corner colors of a gradient fill: top-left, top-right, bottom-right, bottom-left.
#[derive(Clone, Copy, Debug)]
pub struct Fill(pub [Color; 4]);

impl Fill {
    pub fn solid(c: Color) -> Fill {
        Fill([c; 4])
    }
    pub fn v(top: Color, bottom: Color) -> Fill {
        Fill([top, top, bottom, bottom])
    }
    pub fn h(left: Color, right: Color) -> Fill {
        Fill([left, right, right, left])
    }
}

impl From<Color> for Fill {
    fn from(c: Color) -> Fill {
        Fill::solid(c)
    }
}

/// Parameters of the table felt.
#[derive(Clone, Copy, Debug)]
pub struct FeltStyle {
    pub base: Color,
    pub light: Color,
    pub pattern: Color,
    pub kind: f32,
}

pub struct Gfx {
    /// Design units → macroquad points.
    pub s: f32,
    /// Design width / height.
    pub w: f32,
    pub h: f32,
    /// Physical pixels per point.
    pub dpi: f32,
    /// Seconds since start, and last frame time.
    pub t: f32,
    pub dt: f32,
    stack: Vec<Xf>,
    cur: Xf,
    mat: Mat,
    /// Fills, outlines, glows and text: one material (see [`shaders::SHAPE`]), so they batch.
    m_shape: Material,
    /// The texture shapes are drawn with, which they don't read: the first page of the
    /// glyph atlas, so that text and the shapes around it are one batch.
    shape_tex: Texture2D,
    m_card: Material,
    m_backdrop: Material,
    m_felt: Material,
    m_masked: Material,
    m_tinted: Material,
    m_warp: Material,
    pub fonts: Fonts,
    clips: Vec<(f32, f32, f32, f32)>,
    /// Screen shake offset applied on top of everything (design units).
    pub shake: Vec2,
    /// How far everything is slid up (design units): a text field kept above the on-screen
    /// keyboard of a phone.
    pub lift: f32,
    /// Text size setting (1.0 = normal): small text grows by it, titles keep their size.
    pub text_scale: f32,
    /// High contrast setting: dim text is drawn brighter, on paper darker.
    pub contrast: bool,
    /// Graphics setting: 0 low, 1 medium, 2 high, 3 ultra. The lower ones shade the
    /// backgrounds more simply and leave out the faintest, widest glows.
    pub quality: u8,
    /// Word-wrapped lines by text and layout (see [`Gfx::wrap`]).
    wraps: std::cell::RefCell<std::collections::HashMap<WrapKey, Box<[String]>>>,
}

/// What a word wrap depends on: the text, the size, style and width, and the scales that
/// change how wide the glyphs are.
#[derive(Clone, PartialEq, Eq, Hash)]
struct WrapKey {
    text: u64,
    len: usize,
    size: u32,
    style: Style,
    max_w: u32,
    scale: u32,
    text_scale: u32,
}

/// The `prm` of a flat-coloured triangle drawn by the shapes' material (see
/// [`shaders::SHAPE`]): at uv (0, 0), deep inside a rectangle of no softness.
const SOLID: Vec4 = Vec4::new(1.0e4, 1.0e4, 0.0, 0.0);

fn alpha_blend() -> PipelineParams {
    PipelineParams {
        color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
        alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
        ..Default::default()
    }
}

fn load(frag: &str, params: PipelineParams, uniforms: &[(&str, UniformType)]) -> Material {
    load_material(
        ShaderSource::Glsl { vertex: shaders::VERTEX, fragment: frag },
        MaterialParams {
            pipeline_params: params,
            uniforms: uniforms.iter().map(|(n, t)| UniformDesc::new(n, *t)).collect(),
            textures: vec![],
        },
    )
    .unwrap_or_else(|e| panic!("shader error: {e:?}"))
}

impl Gfx {
    pub fn new(fonts: Fonts) -> Gfx {
        // premultiplied colour: a shape covers what is under it as alpha blending does, and a
        // glow, which covers nothing (alpha 0), adds its light to it; both in one draw call
        let premultiplied = PipelineParams {
            color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        };
        let mut g = Gfx {
            wraps: Default::default(),
            text_scale: 1.0,
            contrast: false,
            quality: 3,
            s: 1.0,
            w: 1600.0,
            h: 900.0,
            dpi: 1.0,
            t: 0.0,
            dt: 0.016,
            stack: vec![],
            cur: Xf::ID,
            mat: Mat::Default,
            m_shape: load(shaders::SHAPE, premultiplied, &[("Aa", UniformType::Float1)]),
            shape_tex: fonts.first_page(),
            m_card: load(shaders::CARD, alpha_blend(), &[("Aa", UniformType::Float1), ("Edge", UniformType::Float1), ("Gloss", UniformType::Float1), ("Screen", UniformType::Float2)]),
            m_backdrop: load(
                shaders::BACKDROP,
                alpha_blend(),
                &[
                    ("Top", UniformType::Float4),
                    ("Bottom", UniformType::Float4),
                    ("Accent", UniformType::Float4),
                    ("Detail", UniformType::Float1),
                    ("Size", UniformType::Float2),
                ],
            ),
            m_felt: load(
                shaders::FELT,
                alpha_blend(),
                &[
                    ("Base", UniformType::Float4),
                    ("Light", UniformType::Float4),
                    ("Pattern", UniformType::Float4),
                    ("Size", UniformType::Float2),
                    ("Kind", UniformType::Float1),
                    ("Radius", UniformType::Float1),
                    ("Aa", UniformType::Float1),
                    ("Detail", UniformType::Float1),
                ],
            ),
            m_masked: load(shaders::MASKED, alpha_blend(), &[("Aa", UniformType::Float1), ("Round", UniformType::Float1)]),
            m_tinted: load(shaders::TINTED, alpha_blend(), &[]),
            m_warp: load(shaders::WARP, alpha_blend(), &[("Time", UniformType::Float1)]),
            fonts,
            clips: vec![],
            shake: Vec2::ZERO,
            lift: 0.0,
        };
        g.begin_frame(0.0);
        g
    }

    /// A phone's short screen (design height under 800): the pages lay themselves out for it.
    pub fn compact(&self) -> bool {
        self.h < 800.0
    }

    /// Call at the start of every frame.
    pub fn begin_frame(&mut self, dt: f32) {
        let (sw, sh) = (screen_width(), screen_height());
        self.dpi = screen_dpi_scale();
        let design_h = crate::touch::design_h(sh * self.dpi);
        let mut s = sh / design_h;
        if design_h >= DESIGN_H && sw / s < MIN_W {
            s = sw / MIN_W;
        } else if sw / s < PHONE_MIN_W {
            // a phone's window made narrow (split screen, a folding phone's cover): the
            // layout keeps the width it needs, and grows taller instead
            s = sw / PHONE_MIN_W;
        }
        self.s = s.max(0.05);
        self.w = sw / self.s;
        self.h = sh / self.s;
        self.dt = dt;
        self.t += self.dt;
        self.stack.clear();
        self.fonts.begin_frame();
        self.cur = Xf { a: 1.0, tx: self.shake.x, ty: self.shake.y - self.lift, alpha: 1.0 };
        self.mat = Mat::Default;
        gl_use_default_material();
        let aa = 0.75 / self.dpi;
        self.m_shape.set_uniform("Aa", aa);
        self.m_card.set_uniform("Aa", aa);
        self.m_masked.set_uniform("Aa", aa);
        self.m_card.set_uniform("Edge", 1.0f32);
        // ultra: the lamp glides across the cards' lacquer as they move
        self.m_card.set_uniform("Gloss", if self.quality >= 3 { 1.0f32 } else { 0.0 });
        self.m_card.set_uniform("Screen", vec2(sw * self.dpi, sh * self.dpi).max(Vec2::ONE));
        self.m_warp.set_uniform("Time", self.t);
    }

    /// Restores the default material at the end of the frame (before macroquad's own drawing).
    pub fn end_frame(&mut self) {
        self.use_mat(Mat::Default);
    }

    // ───────────── transforms ─────────────

    /// Translates subsequent drawing by (dx, dy) design units.
    pub fn push_offset(&mut self, dx: f32, dy: f32) {
        self.push_xf(1.0, dx, dy, 1.0);
    }

    /// Scales subsequent drawing by `k` around (cx, cy).
    pub fn push_scale(&mut self, k: f32, cx: f32, cy: f32) {
        self.push_xf(k, cx * (1.0 - k), cy * (1.0 - k), 1.0);
    }

    /// Multiplies the opacity of subsequent drawing.
    pub fn push_alpha(&mut self, a: f32) {
        self.push_xf(1.0, 0.0, 0.0, a);
    }

    fn push_xf(&mut self, a: f32, tx: f32, ty: f32, alpha: f32) {
        self.stack.push(self.cur);
        let c = self.cur;
        self.cur = Xf { a: c.a * a, tx: c.a * tx + c.tx, ty: c.a * ty + c.ty, alpha: c.alpha * alpha };
    }

    pub fn pop(&mut self) {
        if let Some(x) = self.stack.pop() {
            self.cur = x;
        }
    }

    /// Current opacity multiplier.
    pub fn opacity(&self) -> f32 {
        self.cur.alpha
    }

    /// Current scale multiplier (design units).
    pub fn zoom(&self) -> f32 {
        self.cur.a
    }

    /// Design point → screen point.
    pub fn pt(&self, x: f32, y: f32) -> Vec2 {
        vec2((x * self.cur.a + self.cur.tx) * self.s, (y * self.cur.a + self.cur.ty) * self.s)
    }

    /// Design length → screen points.
    pub fn len(&self, l: f32) -> f32 {
        l * self.cur.a * self.s
    }

    fn col(&self, c: Color) -> [u8; 4] {
        [
            (c.r.clamp(0.0, 1.0) * 255.0) as u8,
            (c.g.clamp(0.0, 1.0) * 255.0) as u8,
            (c.b.clamp(0.0, 1.0) * 255.0) as u8,
            (c.a.clamp(0.0, 1.0) * self.cur.alpha * 255.0) as u8,
        ]
    }

    fn use_mat(&mut self, m: Mat) {
        // outlines and glows are shapes (see [`shaders::SHAPE`])
        let m = if matches!(m, Mat::Stroke | Mat::Additive) { Mat::Shape } else { m };
        if self.mat == m {
            return;
        }
        self.mat = m;
        match m {
            Mat::Default => gl_use_default_material(),
            Mat::Shape | Mat::Stroke | Mat::Additive => gl_use_material(&self.m_shape),
            Mat::Card => gl_use_material(&self.m_card),
            Mat::Backdrop => gl_use_material(&self.m_backdrop),
            Mat::Felt => gl_use_material(&self.m_felt),
            Mat::Masked => gl_use_material(&self.m_masked),
            Mat::Tinted => gl_use_material(&self.m_tinted),
            Mat::Warp => gl_use_material(&self.m_warp),
        }
    }

    fn emit(&mut self, mat: Mat, tex: Option<&Texture2D>, v: &[Vertex; 4]) {
        if fill::on() {
            let a = fill::quad_area(v.map(|p| (p.position.x, p.position.y)));
            fill::add(mat as usize, a * self.dpi * self.dpi);
        }
        self.use_mat(mat);
        let tex = tex.or(if self.mat == Mat::Shape { Some(&self.shape_tex) } else { None });
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(tex);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(v, &[0, 1, 2, 0, 2, 3]);
    }

    /// Generic SDF quad. Center (cx, cy), half size (hw, hh), all in design units.
    #[allow(clippy::too_many_arguments)]
    fn sdf_quad(&mut self, mat: Mat, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, margin: f32, p2: f32, p3: f32, fill: Fill) {
        self.sdf_frame(mat, cx, cy, hw, hh, rot, margin, p2, p3, fill, 0.0);
    }

    /// [`Self::sdf_quad`] for a shape that is empty more than `hole` design units inside its
    /// edge (an outline): only the band along the edge is drawn, as a frame of four strips,
    /// so a large outline does not shade every pixel it encloses.
    #[allow(clippy::too_many_arguments)]
    fn sdf_frame(&mut self, mat: Mat, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, margin: f32, p2: f32, p3: f32, fill: Fill, hole: f32) {
        self.sdf_frame_on(mat, None, cx, cy, hw, hh, rot, margin, p2, p3, fill, hole);
    }

    /// [`Self::sdf_frame`] with `tex` bound (a card's shadow, drawn with the card).
    #[allow(clippy::too_many_arguments)]
    fn sdf_frame_on(&mut self, mat: Mat, tex: Option<&Texture2D>, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, margin: f32, p2: f32, p3: f32, fill: Fill, hole: f32) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let k = self.cur.a * self.s;
        let (phw, phh) = (hw * k, hh * k);
        let m = margin * k;
        let c = self.pt(cx, cy);
        let (sn, cs) = rot.sin_cos();
        let mut prm = vec4(phw, phh, p2 * k, p3 * k);
        // what kind of shape the one material draws (see [`shaders::SHAPE`]): an outline gives
        // its thickness as a softness below -1, a glow its radius below -1
        match mat {
            Mat::Stroke => prm.w = -(prm.w.max(0.0) + 1.0),
            Mat::Additive => prm.z = -(prm.z.max(0.0) + 1.0),
            // a card's shadow (see [`shaders::CARD`]): its softness below 0
            Mat::Card => prm.w = -prm.w.max(0.001),
            _ => {}
        }
        let (ow, oh) = (phw + m, phh + m);
        // the fill's corner colors, blended for any point of the quad
        let at = |lx: f32, ly: f32| {
            let (u, v) = ((lx / ow + 1.0) * 0.5, (ly / oh + 1.0) * 0.5);
            let [c0, c1, c2, c3] = fill.0;
            let top = Color::new(c0.r + (c1.r - c0.r) * u, c0.g + (c1.g - c0.g) * u, c0.b + (c1.b - c0.b) * u, c0.a + (c1.a - c0.a) * u);
            let bot = Color::new(c3.r + (c2.r - c3.r) * u, c3.g + (c2.g - c3.g) * u, c3.b + (c2.b - c3.b) * u, c3.a + (c2.a - c3.a) * u);
            Color::new(top.r + (bot.r - top.r) * v, top.g + (bot.g - top.g) * v, top.b + (bot.b - top.b) * v, top.a + (bot.a - top.a) * v)
        };
        let vert = |g: &Self, lx: f32, ly: f32, col: Color| Vertex {
            position: vec3(c.x + lx * cs - ly * sn, c.y + lx * sn + ly * cs, 0.0),
            uv: vec2(lx, ly),
            color: g.col(col),
            normal: prm,
        };
        let outer = [(-ow, -oh), (ow, -oh), (ow, oh), (-ow, oh)];
        let (iw, ih) = (phw - hole * k, phh - hole * k);
        // a hole only pays off when it is large
        if hole <= 0.0 || iw * ih < 0.25 * phw * phh || iw < 8.0 || ih < 8.0 {
            let v = std::array::from_fn(|i| vert(self, outer[i].0, outer[i].1, fill.0[i]));
            self.emit(mat, tex, &v);
            return;
        }
        let inner = [(-iw, -ih), (iw, -ih), (iw, ih), (-iw, ih)];
        if fill::on() {
            let corners = |pts: [(f32, f32); 4]| pts.map(|(lx, ly)| (c.x + lx * cs - ly * sn, c.y + lx * sn + ly * cs));
            fill::add(mat as usize, (fill::quad_area(corners(outer)) - fill::quad_area(corners(inner))) * self.dpi * self.dpi);
        }
        let v: [Vertex; 8] = std::array::from_fn(|i| {
            if i < 4 { vert(self, outer[i].0, outer[i].1, fill.0[i]) } else { vert(self, inner[i - 4].0, inner[i - 4].1, at(inner[i - 4].0, inner[i - 4].1)) }
        });
        let mut idx = [0u16; 24];
        for e in 0..4u16 {
            let (a, b) = (e, (e + 1) % 4);
            idx[e as usize * 6..e as usize * 6 + 6].copy_from_slice(&[a, b, 4 + b, a, 4 + b, 4 + a]);
        }
        self.use_mat(mat);
        let tex = tex.or(if self.mat == Mat::Shape { Some(&self.shape_tex) } else { None });
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(tex);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&v, &idx);
    }

    // ───────────── shapes ─────────────

    /// Filled rounded rectangle with crisp edges.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: impl Into<Fill>) {
        // a large square-cornered rectangle (a band of ground, a sky) needs no distance
        // field: a plain quad is far cheaper to shade, and the fraction of a pixel of
        // smoothing its edges lose does not show at that size
        if r <= 0.0 && w.min(h) >= 32.0 {
            self.quad([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], fill.into().0);
            return;
        }
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let aa = 0.7 / (self.dpi * self.s * self.cur.a);
        self.sdf_quad(Mat::Shape, x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, 0.0, aa * 2.0, r, aa, fill.into());
    }

    /// Rotated filled rounded rectangle centered at (cx, cy).
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_rot(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, fill: impl Into<Fill>) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let aa = 0.7 / (self.dpi * self.s * self.cur.a);
        self.sdf_quad(Mat::Shape, cx, cy, w * 0.5, h * 0.5, rot, aa * 2.0, r, aa, fill.into());
    }

    /// Soft (blurred) rounded rectangle: shadows and glows. `soft` = blur radius.
    #[allow(clippy::too_many_arguments)]
    pub fn soft_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, soft: f32, c: Color) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.sdf_quad(Mat::Shape, x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, 0.0, soft, r, soft, Fill::solid(c));
    }

    /// [`Self::soft_rect`] for the shadow of something opaque drawn over it: what lies more
    /// than `covered` design units inside the shadow's edge is hidden anyway, and is not
    /// shaded.
    #[allow(clippy::too_many_arguments)]
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, soft: f32, covered: f32, c: Color) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        self.sdf_frame(Mat::Shape, x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, 0.0, soft, r, soft, Fill::solid(c), covered + soft);
    }

    /// [`Self::rrect`] whose middle is covered by something opaque (a table's rail around its
    /// felt): only the band `band` design units wide along its edge is drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_band(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, band: f32, fill: impl Into<Fill>) {
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let aa = 0.7 / (self.dpi * self.s * self.cur.a);
        self.sdf_frame(Mat::Shape, x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, 0.0, aa * 2.0, r, aa, fill.into(), band);
    }

    /// [`Self::soft_rect_rot`] for the shadow of something opaque drawn over it (a card):
    /// what lies more than `covered` design units inside its edge is not shaded.
    #[allow(clippy::too_many_arguments)]
    pub fn shadow_rot(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, soft: f32, covered: f32, c: Color) {
        self.sdf_frame(Mat::Shape, cx, cy, w * 0.5, h * 0.5, rot, soft, r.min(w * 0.5).min(h * 0.5), soft, Fill::solid(c), covered + soft);
    }

    /// [`Self::shadow_rot`] of a card drawn next with [`Self::card_quad`] and the texture `tex`:
    /// drawn by the cards' own material, with their texture, so that a card and its shadow
    /// are one batch, and a pile of backs one draw call.
    #[allow(clippy::too_many_arguments)]
    pub fn card_shadow(&mut self, tex: &Texture2D, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, soft: f32, covered: f32, c: Color) {
        self.sdf_frame_on(Mat::Card, Some(tex), cx, cy, w * 0.5, h * 0.5, rot, soft, r.min(w * 0.5).min(h * 0.5), soft, Fill::solid(c), covered + soft);
    }

    /// Soft shadow under a rotated card-like rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn soft_rect_rot(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, soft: f32, c: Color) {
        self.sdf_quad(Mat::Shape, cx, cy, w * 0.5, h * 0.5, rot, soft, r.min(w * 0.5).min(h * 0.5), soft, Fill::solid(c));
    }

    /// Rounded rectangle outline (band inside the edge).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: impl Into<Fill>) {
        let (thick, c) = self.contrast_line(thick, c.into());
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let aa = 1.0 / (self.dpi * self.s * self.cur.a);
        self.sdf_frame(Mat::Stroke, x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, 0.0, aa * 2.0, r, thick, c, stroke_band(r, thick, aa));
    }

    /// Rotated outline centered at (cx, cy).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_rot(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, thick: f32, c: Color) {
        let (thick, c) = self.contrast_line(thick, Fill::solid(c));
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let aa = 1.0 / (self.dpi * self.s * self.cur.a);
        self.sdf_frame(Mat::Stroke, cx, cy, w * 0.5, h * 0.5, rot, aa * 2.0, r, thick, c, stroke_band(r, thick, aa));
    }

    /// High contrast: a fine light outline (the rim of an empty place on the felt, the edge of
    /// a tile, the focus ring) drawn heavier and less faint. Dark outlines (shadows) and wide
    /// bands keep theirs.
    fn contrast_line(&self, thick: f32, fill: Fill) -> (f32, Fill) {
        let light = |c: &Color| c.a > 0.0 && c.r * 0.3 + c.g * 0.59 + c.b * 0.11 > 0.35;
        if !self.contrast || thick > 3.0 || !fill.0.iter().any(light) {
            return (thick, fill);
        }
        // faint ones gain the most (0.16 → 0.32, 0.5 → 0.8), and none appears from nothing
        let lift = |c: Color| if light(&c) { Color::new(c.r, c.g, c.b, (c.a * (2.2 - 1.2 * c.a)).min(1.0)) } else { c };
        ((thick * 1.6).min(thick + 1.5), Fill(fill.0.map(lift)))
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, fill: impl Into<Fill>) {
        let aa = 0.7 / (self.dpi * self.s * self.cur.a);
        self.sdf_quad(Mat::Shape, cx, cy, r, r, 0.0, aa * 2.0, r, aa, fill.into());
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, thick: f32, c: Color) {
        self.stroke(cx - r, cy - r, r * 2.0, r * 2.0, r, thick, c);
    }

    /// How finely the backgrounds are shaded: 3 with the ultra-only touches (the nap of the
    /// cloth catching the lamp, the pores of the wood), 2 in full, 1 without the finest
    /// noise, 0 plain (the light and the patterns stay).
    fn detail(&self) -> f32 {
        self.quality.min(3) as f32
    }

    /// Additive soft glow disc.
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        // low graphics: the wide, faint halos go (they cover much of the screen for little)
        if self.quality == 0 && (r > 140.0 || c.a < 0.1) {
            return;
        }
        self.sdf_quad(Mat::Additive, cx, cy, r * 0.5, r * 0.5, 0.0, r * 0.5, r * 0.5, r * 0.5, Fill::solid(c));
    }

    /// Additive soft glow rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn glow_rect(&mut self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, soft: f32, c: Color) {
        // low graphics: the wide, faint halos go, as in [`Self::glow`]
        if self.quality == 0 && (w.max(h) > 280.0 || c.a < 0.1) {
            return;
        }
        self.sdf_quad(Mat::Additive, cx, cy, w * 0.5, h * 0.5, rot, soft, r, soft, Fill::solid(c));
    }

    /// Any convex quad, corners in order, each with its own color (smooth gradients between
    /// them). Edges rely on multisampling: for trapezoids, light rays and bevels.
    pub fn quad(&mut self, p: [(f32, f32); 4], cols: [Color; 4]) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let v = std::array::from_fn(|i| {
            let s = self.pt(p[i].0, p[i].1);
            Vertex { position: vec3(s.x, s.y, 0.0), uv: vec2(0.0, 0.0), color: self.col(cols[i]), normal: SOLID }
        });
        self.emit(Mat::Shape, None, &v);
    }

    /// A flat quad (corners in screen points) drawn by the shapes' material, so that it
    /// batches with them.
    fn solid(&mut self, p: [Vec2; 4], col: Color) {
        let col: [u8; 4] = col.into();
        let v = p.map(|s| Vertex { position: vec3(s.x, s.y, 0.0), uv: Vec2::ZERO, color: col, normal: SOLID });
        self.emit(Mat::Shape, None, &v);
    }

    /// Circular arc (progress rings). Angles in radians, 0 = right, clockwise.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, thick: f32, a0: f32, a1: f32, c: Color) {
        let segs = (((a1 - a0).abs() * r * self.s * self.cur.a / 6.0).ceil() as usize).clamp(6, 160);
        let col = alpha(c, self.cur.alpha);
        let (ri, ro) = (r - thick * 0.5, r + thick * 0.5);
        for i in 0..segs {
            let t0 = a0 + (a1 - a0) * i as f32 / segs as f32;
            let t1 = a0 + (a1 - a0) * (i + 1) as f32 / segs as f32;
            let p = |a: f32, rr: f32| self.pt(cx + a.cos() * rr, cy + a.sin() * rr);
            let q = [p(t0, ri), p(t0, ro), p(t1, ro), p(t1, ri)];
            self.solid(q, col);
        }
    }

    /// The outline of an ellipse (ripples spreading on water seen at an angle).
    pub fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, thick: f32, c: Color) {
        if self.cur.alpha <= 0.002 || c.a <= 0.002 {
            return;
        }
        let segs = ((rx.max(ry) * self.s * self.cur.a / 3.0).ceil() as usize).clamp(10, 48);
        let col = alpha(c, c.a * self.cur.alpha);
        let h = thick * 0.5;
        for i in 0..segs {
            let t0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let t1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let p = |a: f32, d: f32| self.pt(cx + a.cos() * (rx + d), cy + a.sin() * (ry + d));
            let q = [p(t0, -h), p(t0, h), p(t1, h), p(t1, -h)];
            self.solid(q, col);
        }
    }

    // ───────────── textures ─────────────

    /// Draws a texture centered at (cx, cy) with rotation.
    #[allow(clippy::too_many_arguments)]
    pub fn image_rot(&mut self, tex: &Texture2D, cx: f32, cy: f32, w: f32, h: f32, rot: f32, tint: Color) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        self.use_mat(Mat::Default);
        let p = self.pt(cx, cy);
        let (pw, ph) = (self.len(w), self.len(h));
        if fill::on() {
            let (sn, cs) = rot.sin_cos();
            let corner = |lx: f32, ly: f32| (p.x + lx * cs - ly * sn, p.y + lx * sn + ly * cs);
            let (hx, hy) = (pw * 0.5, ph * 0.5);
            fill::add(fill::IMAGE, fill::quad_area([corner(-hx, -hy), corner(hx, -hy), corner(hx, hy), corner(-hx, hy)]) * self.dpi * self.dpi);
        }
        draw_texture_ex(
            tex,
            p.x - pw * 0.5,
            p.y - ph * 0.5,
            alpha(tint, self.cur.alpha),
            DrawTextureParams { dest_size: Some(vec2(pw, ph)), rotation: rot, ..Default::default() },
        );
    }

    /// A texture filling the box at (x, y), `w` × `h`, cut into `rows` horizontal strips shaded
    /// one by one: `shade(v)` gives the tint and how much colour to drain (0..1) at height `v`
    /// of the texture (0 = top, 1 = bottom), blended smoothly between strips.
    #[allow(clippy::too_many_arguments)]
    pub fn image_shaded(&mut self, tex: &Texture2D, x: f32, y: f32, w: f32, h: f32, rows: usize, shade: impl Fn(f32) -> (Color, f32)) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let (a, b) = (self.pt(x, y), self.pt(x + w, y + h));
        let rows = rows.max(1);
        let mut top = shade(0.0);
        for i in 0..rows {
            let (v0, v1) = (i as f32 / rows as f32, (i + 1) as f32 / rows as f32);
            let bottom = shade(v1);
            let (y0, y1) = (a.y + (b.y - a.y) * v0, a.y + (b.y - a.y) * v1);
            let (ct, cb) = (self.col(top.0), self.col(bottom.0));
            let (nt, nb) = (vec4(top.1, 0.0, 0.0, 0.0), vec4(bottom.1, 0.0, 0.0, 0.0));
            let v = [
                Vertex { position: vec3(a.x, y0, 0.0), uv: vec2(0.0, v0), color: ct, normal: nt },
                Vertex { position: vec3(b.x, y0, 0.0), uv: vec2(1.0, v0), color: ct, normal: nt },
                Vertex { position: vec3(b.x, y1, 0.0), uv: vec2(1.0, v1), color: cb, normal: nb },
                Vertex { position: vec3(a.x, y1, 0.0), uv: vec2(0.0, v1), color: cb, normal: nb },
            ];
            self.emit(Mat::Tinted, Some(tex), &v);
            top = bottom;
        }
        self.use_mat(Mat::Default);
    }

    /// The part `uv` (u0, v0, u1, v1) of a Journey region's texture drawn into the box at
    /// (x, y), `w` × `h`, displaced in place (see [`shaders::WARP`]): `kind` 0 sways, 1 waves
    /// (a flag; a negative `amp` puts the pole on the right), 2 stirs, 3 ripples, 4 rocks,
    /// 5 streams down.
    /// `amp` is in region units and `phase` in 0..1.
    #[allow(clippy::too_many_arguments)]
    pub fn warp(&mut self, tex: &Texture2D, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], kind: u8, amp: f32, phase: f32, tint: Color) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let (a, b) = (self.pt(x, y), self.pt(x + w, y + h));
        let col = self.col(tint);
        let kp = kind as f32 + phase.rem_euclid(1.0).min(0.999);
        let corner = |px: f32, py: f32, lu: f32, lv: f32| Vertex {
            position: vec3(px, py, 0.0),
            uv: vec2(uv[0] + (uv[2] - uv[0]) * lu, uv[1] + (uv[3] - uv[1]) * lv),
            color: col,
            normal: vec4(lu, lv, amp, kp),
        };
        let v = [corner(a.x, a.y, 0.0, 0.0), corner(b.x, a.y, 1.0, 0.0), corner(b.x, b.y, 1.0, 1.0), corner(a.x, b.y, 0.0, 1.0)];
        self.emit(Mat::Warp, Some(tex), &v);
    }

    /// A card-shaped textured quad: rounded corners, border, edge shading.
    /// `flip` ∈ 0..1 squeezes the card horizontally (for flip animations), `edge` toggles
    /// the printed border line.
    #[allow(clippy::too_many_arguments)]
    pub fn card_quad(&mut self, tex: &Texture2D, cx: f32, cy: f32, w: f32, h: f32, rot: f32, squeeze: f32, tint: Color) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let k = self.cur.a * self.s;
        let (hw, hh) = (w * 0.5 * k, h * 0.5 * k);
        let sx = squeeze.clamp(0.0, 1.0);
        let c = self.pt(cx, cy);
        let (sn, cs) = rot.sin_cos();
        let corners = [(-hw, -hh, 0.0, 0.0), (hw, -hh, 1.0, 0.0), (hw, hh, 1.0, 1.0), (-hw, hh, 0.0, 1.0)];
        let col = self.col(tint);
        let mut v = [Vertex::new(0.0, 0.0, 0.0, 0.0, 0.0, WHITE); 4];
        for i in 0..4 {
            let (lx, ly, u, vv) = corners[i];
            let x = lx * sx;
            let px = c.x + x * cs - ly * sn;
            let py = c.y + x * sn + ly * cs;
            v[i] = Vertex { position: vec3(px, py, 0.0), uv: vec2(u, vv), color: col, normal: vec4(lx, ly, hw, hh) };
        }
        self.emit(Mat::Card, Some(tex), &v);
    }

    /// Texture sub-rectangle `uv` (0..1 coordinates: u0, v0, u1, v1) drawn into a rounded
    /// rectangle centered at (cx, cy). `round` = corner radius as a fraction of the half of
    /// the smaller side (1.0 = circle / pill).
    #[allow(clippy::too_many_arguments)]
    pub fn masked(&mut self, tex: &Texture2D, uv: [f32; 4], cx: f32, cy: f32, w: f32, h: f32, round: f32, tint: Color) {
        if self.cur.alpha <= 0.002 {
            return;
        }
        let k = self.cur.a * self.s;
        let (hw, hh) = (w * 0.5 * k, h * 0.5 * k);
        let c = self.pt(cx, cy);
        let col = self.col(tint);
        let corners = [(-hw, -hh, uv[0], uv[1]), (hw, -hh, uv[2], uv[1]), (hw, hh, uv[2], uv[3]), (-hw, hh, uv[0], uv[3])];
        let v = corners.map(|(lx, ly, u, vv)| Vertex { position: vec3(c.x + lx, c.y + ly, 0.0), uv: vec2(u, vv), color: col, normal: vec4(lx, ly, hw, hh) });
        self.use_mat(Mat::Masked);
        self.m_masked.set_uniform("Round", round);
        self.emit(Mat::Masked, Some(tex), &v);
    }

    // ───────────── backgrounds ─────────────

    /// Full-screen backdrop: dark wood with a warm lamp light. `accent.a` = grain strength.
    pub fn backdrop(&mut self, top: Color, bottom: Color, accent: Color) {
        self.backdrop_shaded(top, bottom, accent, None);
    }

    /// [`Self::backdrop`] behind something opaque: the rounded rectangle at (x, y), `w` × `h`
    /// (design units, corners of radius `r`) hides the room, which is shaded only around it
    /// (beside a table that fills the screen, a few hundredths of it instead of all of it).
    #[allow(clippy::too_many_arguments)]
    pub fn backdrop_around(&mut self, top: Color, bottom: Color, accent: Color, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.backdrop_shaded(top, bottom, accent, Some((x, y, w, h, r)));
    }

    fn backdrop_shaded(&mut self, top: Color, bottom: Color, accent: Color, hole: Option<(f32, f32, f32, f32, f32)>) {
        self.use_mat(Mat::Backdrop);
        self.m_backdrop.set_uniform("Top", vec4(top.r, top.g, top.b, 1.0));
        self.m_backdrop.set_uniform("Bottom", vec4(bottom.r, bottom.g, bottom.b, 1.0));
        self.m_backdrop.set_uniform("Accent", vec4(accent.r, accent.g, accent.b, accent.a));
        self.m_backdrop.set_uniform("Detail", self.detail());
        self.m_backdrop.set_uniform("Size", vec2(self.w, self.h));
        let (sw, sh) = (screen_width(), screen_height());
        // the parts of the screen to shade, in points: all of it, or the frame around the
        // hole (its sides, and squares behind its rounded corners)
        let mut parts = [(0.0, 0.0, sw, sh); 8];
        let mut count = 1;
        if let Some((x, y, w, h, r)) = hole {
            let (a, b) = (self.pt(x, y), self.pt(x + w, y + h));
            // a pixel inside its edge, which is smoothed
            let px = 1.0 / self.dpi;
            let (x0, y0, x1, y1) = (a.x + px, a.y + px, b.x - px, b.y - px);
            let rr = self.len(r).max(0.0) + px;
            if x1 - x0 > 2.0 * rr && y1 - y0 > 2.0 * rr {
                parts = [
                    (0.0, 0.0, sw, y0),
                    (0.0, y1, sw, sh),
                    (0.0, y0, x0, y1),
                    (x1, y0, sw, y1),
                    (x0, y0, x0 + rr, y0 + rr),
                    (x1 - rr, y0, x1, y0 + rr),
                    (x0, y1 - rr, x0 + rr, y1),
                    (x1 - rr, y1 - rr, x1, y1),
                ];
                count = 8;
            }
        }
        let col = [255, 255, 255, 255];
        let corner = |x: f32, y: f32| Vertex { position: vec3(x, y, 0.0), uv: vec2(x / sw.max(1.0), y / sh.max(1.0)), color: col, normal: Vec4::ZERO };
        let mut v = [corner(0.0, 0.0); 32];
        let mut idx = [0u16; 48];
        let mut m = 0;
        for &(x0, y0, x1, y1) in &parts[..count] {
            let (x0, y0, x1, y1) = (x0.clamp(0.0, sw), y0.clamp(0.0, sh), x1.clamp(0.0, sw), y1.clamp(0.0, sh));
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            v[m * 4..m * 4 + 4].copy_from_slice(&[corner(x0, y0), corner(x1, y0), corner(x1, y1), corner(x0, y1)]);
            let k = (m * 4) as u16;
            idx[m * 6..m * 6 + 6].copy_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
            fill::add(Mat::Backdrop as usize, (x1 - x0) * (y1 - y0) * self.dpi * self.dpi);
            m += 1;
        }
        // uniforms change per call: flush before and after
        if m > 0 {
            let gl = unsafe { get_internal_gl() }.quad_gl;
            gl.texture(None);
            gl.draw_mode(DrawMode::Triangles);
            gl.geometry(&v[..m * 4], &idx[..m * 6]);
        }
        self.use_mat(Mat::Default);
    }

    /// Table felt with rounded corners of radius `r` (follows the current alpha).
    pub fn felt_round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, st: &FeltStyle) {
        self.use_mat(Mat::Felt);
        let c4 = |c: Color| vec4(c.r, c.g, c.b, c.a);
        self.m_felt.set_uniform("Base", c4(st.base));
        self.m_felt.set_uniform("Light", c4(st.light));
        self.m_felt.set_uniform("Pattern", c4(st.pattern));
        self.m_felt.set_uniform("Size", vec2(w, h));
        self.m_felt.set_uniform("Kind", st.kind);
        self.m_felt.set_uniform("Detail", self.detail());
        self.m_felt.set_uniform("Radius", r.min(w.min(h) * 0.5));
        self.m_felt.set_uniform("Aa", 0.75 / (self.len(1.0) * self.dpi).max(0.01));
        let (a, b) = (self.pt(x, y), self.pt(x + w, y + h));
        if fill::on() {
            fill::add(Mat::Felt as usize, fill::rect_area((a.x.min(b.x), a.y.min(b.y)), (a.x.max(b.x), a.y.max(b.y))) * self.dpi * self.dpi);
        }
        let col = self.col(WHITE);
        let n = Vec4::ZERO;
        let v = [
            Vertex { position: vec3(a.x, a.y, 0.0), uv: vec2(0.0, 0.0), color: col, normal: n },
            Vertex { position: vec3(b.x, a.y, 0.0), uv: vec2(1.0, 0.0), color: col, normal: n },
            Vertex { position: vec3(b.x, b.y, 0.0), uv: vec2(1.0, 1.0), color: col, normal: n },
            Vertex { position: vec3(a.x, b.y, 0.0), uv: vec2(0.0, 1.0), color: col, normal: n },
        ];
        let gl = unsafe { get_internal_gl() }.quad_gl;
        gl.texture(None);
        gl.draw_mode(DrawMode::Triangles);
        gl.geometry(&v, &[0, 1, 2, 0, 2, 3]);
        self.use_mat(Mat::Default);
    }

    // ───────────── clipping ─────────────

    /// Restricts drawing to a design-space rectangle (combined with the current clip).
    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let a = self.pt(x, y);
        let b = self.pt(x + w, y + h);
        let mut r = (a.x, a.y, b.x, b.y);
        if let Some(&(px0, py0, px1, py1)) = self.clips.last() {
            r = (r.0.max(px0), r.1.max(py0), r.2.min(px1), r.3.min(py1));
        }
        self.clips.push(r);
        self.apply_clip();
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
        self.apply_clip();
    }

    fn apply_clip(&mut self) {
        crate::a11y::clip(self.clips.last().copied());
        let d = self.dpi;
        let gl = unsafe { get_internal_gl() }.quad_gl;
        match self.clips.last() {
            Some(&(x0, y0, x1, y1)) => {
                let w = (x1 - x0).max(0.0);
                let h = (y1 - y0).max(0.0);
                gl.scissor(Some(((x0 * d) as i32, (y0 * d) as i32, (w * d).ceil() as i32, (h * d).ceil() as i32)));
            }
            None => gl.scissor(None),
        }
    }

    // ───────────── text ─────────────

    /// Draws text; returns its width in design units.
    pub fn text(&mut self, s: &str, x: f32, y: f32, o: TextOpts) -> f32 {
        self.use_mat(Mat::Shape);
        text::draw(self, s, x, y, &o)
    }

    pub fn measure(&self, s: &str, size: f32, style: Style) -> f32 {
        text::measure(self, s, size, style)
    }

    /// Width of `s` drawn with `o` (letter spacing included).
    pub fn measure_o(&self, s: &str, o: &TextOpts) -> f32 {
        text::measure_opts(self, s, o)
    }

    /// Word-wraps `s` into lines no wider than `max_w`. Wraps are remembered: dialogs wrap
    /// the same paragraphs every frame (the rules text alone cost ~0.45 ms a frame).
    pub fn wrap(&self, s: &str, size: f32, style: Style, max_w: f32) -> Vec<String> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut h);
        let key = WrapKey {
            text: h.finish(),
            len: s.len(),
            size: size.to_bits(),
            // (high contrast may draw it in another face)
            style: text::face(self, style, size),
            max_w: max_w.to_bits(),
            scale: self.s.to_bits(),
            text_scale: self.text_scale.to_bits(),
        };
        if let Some(lines) = self.wraps.borrow().get(&key) {
            return lines.to_vec();
        }
        let lines = text::wrap(self, s, size, style, max_w);
        let mut wraps = self.wraps.borrow_mut();
        if wraps.len() >= 512 {
            // a resize or a new text size makes every key new: start over
            wraps.clear();
        }
        wraps.insert(key, lines.as_slice().into());
        lines
    }

    /// Lays `s` out in at most `max_lines` lines no wider than `max_w`: one line at `size`
    /// when it fits, else word-wrapped lines, shrinking down to 75% of `size` until they
    /// fit. Text that still does not fit ends its last line with "…", so it never spills
    /// out of its box or turns unreadably small. Returns the size and the lines.
    pub fn fit_lines(&self, s: &str, size: f32, style: Style, max_w: f32, max_lines: usize) -> (f32, Vec<String>) {
        let max_lines = max_lines.max(1);
        let floor = size * 0.75;
        let mut fs = size;
        loop {
            let lines = if self.measure(s, fs, style) <= max_w { vec![s.to_string()] } else { self.wrap(s, fs, style, max_w) };
            let fits = lines.len() <= max_lines && lines.iter().all(|l| self.measure(l, fs, style) <= max_w);
            if fits {
                if lines.len() == 2 && !s.contains('\n') {
                    let even = self.balance(s, fs, style);
                    if even.iter().all(|l| self.measure(l, fs, style) <= max_w) {
                        return (fs, even);
                    }
                }
                return (fs, lines);
            }
            if fs <= floor {
                #[cfg(debug_assertions)]
                crate::debug::squeezed(s, 0.0);
                let mut lines = lines;
                let rest = lines.split_off(max_lines.min(lines.len())).join(" ");
                if let Some(last) = lines.last_mut() {
                    let full = if rest.is_empty() { last.clone() } else { format!("{last} {rest}") };
                    *last = self.ellipsize(&full, fs, style, max_w);
                }
                return (fs, lines);
            }
            fs = (fs * 0.93).max(floor);
        }
    }

    /// `s` split in two lines of the most even width, so a wrapped label does not leave one
    /// word alone on its second line.
    fn balance(&self, s: &str, size: f32, style: Style) -> Vec<String> {
        let words: Vec<&str> = s.split_whitespace().collect();
        (1..words.len())
            .map(|k| (words[..k].join(" "), words[k..].join(" ")))
            .min_by(|a, b| {
                let wa = self.measure(&a.0, size, style).max(self.measure(&a.1, size, style));
                let wb = self.measure(&b.0, size, style).max(self.measure(&b.1, size, style));
                wa.total_cmp(&wb)
            })
            .map(|(a, b)| vec![a, b])
            .unwrap_or_else(|| vec![s.to_string()])
    }

    /// `s`, or as much of it as fits in `max_w` followed by "…".
    pub fn ellipsize(&self, s: &str, size: f32, style: Style, max_w: f32) -> String {
        if self.measure(s, size, style) <= max_w {
            return s.to_string();
        }
        let mut cut: Vec<char> = s.chars().collect();
        while !cut.is_empty() {
            cut.pop();
            let t: String = cut.iter().collect::<String>().trim_end().to_string() + "…";
            if self.measure(&t, size, style) <= max_w {
                return t;
            }
        }
        "…".to_string()
    }

    /// Largest size ≤ `o.size` at which `s`, drawn with `o` (style and letter spacing
    /// included, as caps labels are), fits in `max_w`.
    pub fn fit_o(&self, s: &str, o: &TextOpts, max_w: f32) -> f32 {
        let w = self.measure_o(s, o);
        if w <= max_w || w <= 0.0 {
            return o.size;
        }
        #[cfg(debug_assertions)]
        crate::debug::squeezed(s, max_w / w);
        // as in `fit`: shrink on until the scaled text really fits
        let mut o = *o;
        let floor = o.size * 0.45;
        o.size = (o.size * max_w / w).max(floor);
        for _ in 0..3 {
            let m = self.measure_o(s, &o);
            if m <= max_w || o.size <= floor {
                break;
            }
            o.size = (o.size * max_w / m).max(floor);
        }
        o.size
    }

    /// Largest size ≤ `size` at which `s` fits in `max_w`.
    pub fn fit(&self, s: &str, size: f32, style: Style, max_w: f32) -> f32 {
        let w = self.measure(s, size, style);
        if w <= max_w || w <= 0.0 {
            return size;
        }
        #[cfg(debug_assertions)]
        crate::debug::squeezed(s, max_w / w);
        // the player's text size grows small text more than large (see `text::scaled`), so
        // a size scaled down in proportion can still come out too wide: shrink on until not
        let mut fs = (size * max_w / w).max(size * 0.45);
        for _ in 0..3 {
            let m = self.measure(s, fs, style);
            if m <= max_w || fs <= size * 0.45 {
                break;
            }
            fs = (fs * max_w / m).max(size * 0.45);
        }
        fs
    }
}
