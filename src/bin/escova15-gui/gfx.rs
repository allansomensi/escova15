//! Desenho: escala lógica 1600×900, primitivas arredondadas (malhas), texto,
//! cartas (imagens reais), panos, avatares e ícones vetoriais.

use std::collections::HashMap;
use std::f32::consts::PI;

use escova15::card::{Card, Rng, Suit};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

use crate::save::Quality;

pub const W: f32 = 1600.0;
pub const H: f32 = 900.0;
pub const CARD_W: f32 = 100.0;
pub const CARD_H: f32 = 165.0;

pub const GOLD: Color = Color::new(0.98, 0.80, 0.32, 1.0);
pub const GOLD_D: Color = Color::new(0.66, 0.48, 0.15, 1.0);
pub const INK: Color = Color::new(0.93, 0.92, 0.88, 1.0);
pub const MUTED: Color = Color::new(0.70, 0.70, 0.68, 1.0);
pub const PANEL: Color = Color::new(0.075, 0.085, 0.10, 0.94);
pub const PANEL2: Color = Color::new(0.11, 0.125, 0.145, 0.96);
pub const GREEN: Color = Color::new(0.30, 0.85, 0.48, 1.0);
pub const RED: Color = Color::new(0.92, 0.30, 0.28, 1.0);
pub const BLUE: Color = Color::new(0.35, 0.62, 0.98, 1.0);

pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::new(r, g, b, a)
}
pub fn hex(h: u32) -> Color {
    Color::new(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 1.0)
}
pub fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
pub fn ease_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum F {
    Sans,
    Bold,
    Serif,
}

/// Recorte do rosto (centro x, centro y, lado) numa imagem 300×496.
const AVATAR_CROPS: [(f32, f32); 24] = [
    (168.0, 88.0), (182.0, 92.0), (155.0, 92.0), (157.0, 104.0), (136.0, 104.0), (166.0, 104.0),
    (148.0, 92.0), (143.0, 92.0), (145.0, 104.0), (172.0, 100.0), (150.0, 110.0), (148.0, 92.0),
    (133.0, 104.0), (180.0, 104.0), (172.0, 106.0), (157.0, 103.0), (162.0, 103.0), (162.0, 108.0),
    (152.0, 103.0), (155.0, 103.0), (145.0, 108.0), (148.0, 103.0), (150.0, 103.0), (152.0, 108.0),
];
pub use crate::avatars::AVATAR_COUNT;

pub struct Gfx {
    pub s: f32,
    pub ox: f32,
    pub oy: f32,
    sans: Font,
    bold: Font,
    serif: Font,
    pub cards: [Vec<Texture2D>; 2],
    pub backs: [Texture2D; 2],
    pub deck: usize,
    pub indices: bool,
    pub quality: Quality,
    felts: HashMap<u32, Texture2D>,
    pub white: Texture2D,
}

impl Gfx {
    pub fn new(sans: Font, bold: Font, serif: Font, cards: [Vec<Texture2D>; 2], backs: [Texture2D; 2], quality: Quality) -> Gfx {
        let white = Texture2D::from_rgba8(1, 1, &[255, 255, 255, 255]);
        Gfx { s: 1.0, ox: 0.0, oy: 0.0, sans, bold, serif, cards, backs, deck: 0, indices: true, quality, felts: HashMap::new(), white }
    }

    pub fn font(&self, f: F) -> &Font {
        match f {
            F::Sans => &self.sans,
            F::Bold => &self.bold,
            F::Serif => &self.serif,
        }
    }

    pub fn view(&mut self) {
        let (sw, sh) = (screen_width(), screen_height());
        self.s = (sw / W).min(sh / H);
        self.ox = (sw - W * self.s) / 2.0;
        self.oy = (sh - H * self.s) / 2.0;
    }

    pub fn tx(&self, x: f32) -> f32 {
        self.ox + x * self.s
    }
    pub fn ty(&self, y: f32) -> f32 {
        self.oy + y * self.s
    }
    pub fn p(&self, v: Vec2) -> Vec2 {
        vec2(self.tx(v.x), self.ty(v.y))
    }
    pub fn mouse(&self) -> Vec2 {
        let (mx, my) = mouse_position();
        vec2((mx - self.ox) / self.s, (my - self.oy) / self.s)
    }
    pub fn hi(&self) -> bool {
        self.quality >= Quality::Alta
    }

    // ───── primitivas ─────

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(self.tx(x), self.ty(y), w * self.s, h * self.s, c);
    }

    pub fn rect_grad_h(&self, x: f32, y: f32, w: f32, h: f32, left: Color, right: Color) {
        let v = |px: f32, py: f32, c: Color| Vertex::new(self.tx(px), self.ty(py), 0.0, 0.0, 0.0, c);
        let verts = vec![v(x, y, left), v(x + w, y, right), v(x + w, y + h, right), v(x, y + h, left)];
        draw_mesh(&Mesh { vertices: verts, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
    }

    fn perimeter(w: f32, h: f32, r: f32) -> Vec<Vec2> {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let seg = if r < 6.0 { 4 } else { 8 };
        let corners = [(w / 2.0 - r, -h / 2.0 + r, -PI / 2.0), (w / 2.0 - r, h / 2.0 - r, 0.0), (-w / 2.0 + r, h / 2.0 - r, PI / 2.0), (-w / 2.0 + r, -h / 2.0 + r, PI)];
        let mut pts = Vec::with_capacity(4 * (seg + 1));
        for (cx, cy, a0) in corners {
            for k in 0..=seg {
                let a = a0 + k as f32 / seg as f32 * PI / 2.0;
                pts.push(vec2(cx + r * a.cos(), cy + r * a.sin()));
            }
        }
        pts
    }

    /// Retângulo arredondado centrado em (cx, cy), rotacionado, com gradiente vertical.
    pub fn rrect_rot(&self, cx: f32, cy: f32, w: f32, h: f32, r: f32, rot: f32, top: Color, bot: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let pts = Self::perimeter(w, h, r);
        let (sn, cs) = rot.sin_cos();
        let tr = |p: Vec2| vec2(self.tx(cx + p.x * cs - p.y * sn), self.ty(cy + p.x * sn + p.y * cs));
        let col = |py: f32| mix(top, bot, ((py + h / 2.0) / h).clamp(0.0, 1.0));
        let mut verts = Vec::with_capacity(pts.len() + 1);
        let c0 = tr(vec2(0.0, 0.0));
        verts.push(Vertex::new(c0.x, c0.y, 0.0, 0.0, 0.0, col(0.0)));
        for p in &pts {
            let q = tr(*p);
            verts.push(Vertex::new(q.x, q.y, 0.0, 0.0, 0.0, col(p.y)));
        }
        let n = pts.len() as u16;
        let mut idx = Vec::with_capacity(pts.len() * 3);
        for i in 0..n {
            idx.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: None });
    }

    pub fn rrect_grad(&self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bot: Color) {
        self.rrect_rot(x + w / 2.0, y + h / 2.0, w, h, r, 0.0, top, bot);
    }
    pub fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.rrect_rot(x + w / 2.0, y + h / 2.0, w, h, r, 0.0, c, c);
    }
    pub fn rrect_line(&self, x: f32, y: f32, w: f32, h: f32, r: f32, th: f32, c: Color) {
        let pts = Self::perimeter(w, h, r);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            draw_line(self.tx(cx + a.x), self.ty(cy + a.y), self.tx(cx + b.x), self.ty(cy + b.y), th * self.s, c);
        }
    }
    /// Sombra suave (várias camadas) — só em qualidade média ou maior.
    pub fn shadow(&self, x: f32, y: f32, w: f32, h: f32, r: f32, strength: f32) {
        match self.quality {
            Quality::Baixa => {}
            Quality::Media => self.rrect(x + 3.0, y + 5.0, w, h, r, rgba(0.0, 0.0, 0.0, 0.30 * strength)),
            _ => {
                for i in 0..4 {
                    let k = i as f32 * 3.0;
                    self.rrect(x - k / 2.0 + 3.0, y - k / 2.0 + 6.0, w + k, h + k, r + k / 2.0, rgba(0.0, 0.0, 0.0, 0.12 * strength));
                }
            }
        }
    }
    pub fn panel(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.shadow(x, y, w, h, r, 1.0);
        self.rrect_grad(x, y, w, h, r, PANEL2, PANEL);
        self.rrect_line(x, y, w, h, r, 1.2, alpha(GOLD, 0.25));
    }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        draw_circle(self.tx(x), self.ty(y), r * self.s, c);
    }
    pub fn circle_line(&self, x: f32, y: f32, r: f32, th: f32, c: Color) {
        draw_circle_lines(self.tx(x), self.ty(y), r * self.s, th * self.s, c);
    }
    pub fn line(&self, a: Vec2, b: Vec2, th: f32, c: Color) {
        draw_line(self.tx(a.x), self.ty(a.y), self.tx(b.x), self.ty(b.y), th * self.s, c);
    }
    pub fn tri(&self, a: Vec2, b: Vec2, c: Vec2, col: Color) {
        draw_triangle(self.p(a), self.p(b), self.p(c), col);
    }
    /// Arco (anel parcial) de `a0` a `a1` radianos.
    pub fn arc(&self, x: f32, y: f32, r: f32, th: f32, a0: f32, a1: f32, c: Color) {
        let seg = ((a1 - a0).abs() / 0.12).ceil().max(2.0) as usize;
        let mut verts = Vec::with_capacity(seg * 2 + 2);
        for k in 0..=seg {
            let a = a0 + (a1 - a0) * k as f32 / seg as f32;
            let (sn, cs) = a.sin_cos();
            verts.push(Vertex::new(self.tx(x + (r - th / 2.0) * cs), self.ty(y + (r - th / 2.0) * sn), 0.0, 0.0, 0.0, c));
            verts.push(Vertex::new(self.tx(x + (r + th / 2.0) * cs), self.ty(y + (r + th / 2.0) * sn), 0.0, 0.0, 0.0, c));
        }
        let mut idx = Vec::new();
        for k in 0..seg as u16 {
            let b = k * 2;
            idx.extend_from_slice(&[b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: None });
    }

    // ───── texto ─────

    fn fs(&self, size: f32) -> u16 {
        ((size * self.s).round() as u16).clamp(2, 400)
    }
    pub fn measure(&self, t: &str, size: f32, f: F) -> TextDimensions {
        let d = measure_text(t, Some(self.font(f)), self.fs(size), 1.0);
        TextDimensions { width: d.width / self.s, height: d.height / self.s, offset_y: d.offset_y / self.s }
    }
    pub fn tw(&self, t: &str, size: f32, f: F) -> f32 {
        self.measure(t, size, f).width
    }
    /// Texto com linha de base em (x, y).
    pub fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color, f: F) {
        draw_text_ex(t, self.tx(x), self.ty(y), TextParams { font: Some(self.font(f)), font_size: self.fs(size), color: c, ..Default::default() });
    }
    /// Texto que encolhe a fonte (até 70%) para caber em `max_w`.
    pub fn text_fit(&self, t: &str, x: f32, y: f32, size: f32, max_w: f32, c: Color, f: F) {
        let mut s = size;
        while s > size * 0.7 && self.tw(t, s, f) > max_w {
            s -= 0.5;
        }
        let t = self.ellipsize(t, s, f, max_w);
        self.text(&t, x, y, s, c, f);
    }
    pub fn text_r(&self, t: &str, xr: f32, y: f32, size: f32, c: Color, f: F) {
        let w = self.tw(t, size, f);
        self.text(t, xr - w, y, size, c, f);
    }
    /// Texto centrado em (cx, cy) (vertical pelo tamanho da fonte).
    pub fn text_c(&self, t: &str, cx: f32, cy: f32, size: f32, c: Color, f: F) {
        let w = self.tw(t, size, f);
        self.text(t, cx - w / 2.0, cy + size * 0.36, size, c, f);
    }
    pub fn text_c_rot(&self, t: &str, cx: f32, cy: f32, size: f32, c: Color, f: F, rot: f32, aspect: f32) {
        let w = self.tw(t, size, f);
        let v = vec2(-w / 2.0 * aspect, size * 0.36);
        let (sn, cs) = rot.sin_cos();
        let rv = vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs);
        draw_text_ex(
            t,
            self.tx(cx + rv.x),
            self.ty(cy + rv.y),
            TextParams { font: Some(self.font(f)), font_size: self.fs(size), font_scale: 1.0, font_scale_aspect: aspect.max(0.01), rotation: rot, color: c },
        );
    }
    pub fn text_shadow_c(&self, t: &str, cx: f32, cy: f32, size: f32, c: Color, f: F) {
        self.text_c(t, cx + size * 0.04, cy + size * 0.06, size, rgba(0.0, 0.0, 0.0, 0.55 * c.a), f);
        self.text_c(t, cx, cy, size, c, f);
    }
    /// Corta o texto com "…" para caber em `max_w`.
    pub fn ellipsize(&self, t: &str, size: f32, f: F, max_w: f32) -> String {
        if self.tw(t, size, f) <= max_w {
            return t.to_string();
        }
        let mut s: String = t.to_string();
        while !s.is_empty() && self.tw(&format!("{}…", s), size, f) > max_w {
            s.pop();
        }
        format!("{}…", s)
    }
    pub fn wrap(&self, t: &str, size: f32, f: F, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in t.split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
                if self.tw(&cand, size, f) > max_w && !cur.is_empty() {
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

    // ───── cartas ─────

    pub fn card_tex(&self, c: Card) -> &Texture2D {
        let s = match c.suit {
            Suit::Ouros => 0,
            Suit::Copas => 1,
            Suit::Espadas => 2,
            Suit::Paus => 3,
        };
        &self.cards[self.deck][s * 10 + c.rank as usize - 1]
    }

    /// Desenha uma carta centrada em (x, y). `face`: carta visível (None = verso).
    /// `flip` ∈ [0,1] achata horizontalmente (giro). `back` = estilo de verso (0 = do baralho).
    #[allow(clippy::too_many_arguments)]
    pub fn card(&self, face: Option<Card>, x: f32, y: f32, scale: f32, rot: f32, flip: f32, back: u32, glow: Option<Color>, lift_shadow: f32) {
        let flip = flip.clamp(0.02, 1.0);
        let w = CARD_W * scale * flip;
        let h = CARD_H * scale;
        let r = 7.0 * scale;
        // sombra
        if self.quality > Quality::Baixa {
            let off = (4.0 + lift_shadow * 10.0) * scale;
            let layers = if self.hi() { 3 } else { 1 };
            for i in 0..layers {
                let k = i as f32 * 2.5 * scale;
                self.rrect_rot(x + off * 0.5, y + off, w + k, h + k, r + k / 2.0, rot, rgba(0.0, 0.0, 0.0, 0.22 / layers as f32 * 1.6), rgba(0.0, 0.0, 0.0, 0.22 / layers as f32 * 1.6));
            }
        }
        if let Some(c) = glow {
            let pulse = 0.7 + 0.3 * (get_time() as f32 * 6.0).sin();
            if self.quality > Quality::Baixa {
                self.rrect_rot(x, y, w + 16.0 * scale, h + 16.0 * scale, r + 8.0, rot, alpha(c, 0.25 * pulse), alpha(c, 0.25 * pulse));
            }
            self.rrect_rot(x, y, w + 7.0 * scale, h + 7.0 * scale, r + 3.5, rot, alpha(c, 0.95 * pulse), alpha(c, 0.95 * pulse));
        }
        let belo = face.map(|c| c.is_sete_belo()).unwrap_or(false);
        let edge = if belo { GOLD_D } else { rgba(0.48, 0.46, 0.43, 1.0) };
        self.rrect_rot(x, y, w, h, r, rot, edge, edge);
        self.rrect_rot(x, y, w - 1.6 * scale * flip, h - 1.6 * scale, r - 0.8, rot, WHITE, WHITE);
        let m = 3.0 * scale;
        let (dw, dh) = ((w - 2.0 * m * flip) * self.s, (h - 2.0 * m) * self.s);
        let center = self.p(vec2(x, y));
        let params = |src: Option<Rect>| DrawTextureParams { dest_size: Some(vec2(dw, dh)), rotation: rot, source: src, pivot: Some(center), ..Default::default() };
        match face {
            Some(c) => {
                draw_texture_ex(self.card_tex(c), center.x - dw / 2.0, center.y - dh / 2.0, WHITE, params(None));
                if self.indices && self.deck == 0 && flip > 0.4 {
                    let col = rgba(0.12, 0.12, 0.16, 0.92);
                    let lbl = c.rank.to_string();
                    let (sn, cs) = rot.sin_cos();
                    let off = |dx: f32, dy: f32| vec2(x + (dx * cs - dy * sn), y + (dx * sn + dy * cs));
                    let a = off(-(CARD_W / 2.0 - 10.0) * scale * flip, -(CARD_H / 2.0 - 13.0) * scale);
                    let b = off((CARD_W / 2.0 - 10.0) * scale * flip, (CARD_H / 2.0 - 13.0) * scale);
                    self.text_c_rot(&lbl, a.x, a.y, 14.0 * scale, col, F::Serif, rot, flip);
                    self.text_c_rot(&lbl, b.x, b.y, 14.0 * scale, col, F::Serif, rot + PI, flip);
                }
            }
            None => {
                if back == 0 {
                    draw_texture_ex(&self.backs[self.deck], center.x - dw / 2.0, center.y - dh / 2.0, WHITE, params(None));
                } else {
                    self.back_pattern(back, x, y, (w - 2.0 * m * flip).max(1.0), h - 2.0 * m, rot, scale);
                }
            }
        }
        // brilho (qualidade ultra)
        if self.quality == Quality::Ultra && face.is_some() && flip > 0.6 {
            let t = (get_time() as f32 * 0.35 + x * 0.002).fract();
            if t < 0.25 {
                let k = t / 0.25;
                let (sn, cs) = rot.sin_cos();
                let dx = (k - 0.5) * w * 1.4;
                let a = vec2(x + dx * cs, y + dx * sn);
                self.rrect_rot(a.x, a.y, 10.0 * scale, h * 0.9, 4.0, rot + 0.35, rgba(1.0, 1.0, 1.0, 0.18), rgba(1.0, 1.0, 1.0, 0.0));
            }
        }
    }

    /// Versos da loja (desenhados).
    fn back_pattern(&self, style: u32, x: f32, y: f32, w: f32, h: f32, rot: f32, scale: f32) {
        let (a, b, line) = match style {
            1 => (hex(0x9c1c28), hex(0x5a0a12), GOLD),
            2 => (hex(0x1d3f8a), hex(0x0c1d47), hex(0xdfe6ff)),
            3 => (hex(0x2a2a2a), hex(0x0b0b0b), GOLD),
            4 => (hex(0x1f6b45), hex(0x0b3a23), hex(0xf4e6b0)),
            5 => (hex(0x5b2a86), hex(0x2a1045), hex(0xffc8f0)),
            _ => (hex(0xd8a530), hex(0x8a5a10), hex(0xfff3c0)),
        };
        self.rrect_rot(x, y, w, h, 5.0 * scale, rot, a, b);
        let (sn, cs) = rot.sin_cos();
        let tp = |dx: f32, dy: f32| vec2(x + dx * cs - dy * sn, y + dx * sn + dy * cs);
        if w > 20.0 {
            let step = 13.0 * scale;
            let nx = (w / step) as i32;
            let ny = (h / step) as i32;
            for j in 0..ny {
                for i in 0..nx {
                    if (i + j) % 2 == 0 {
                        let p = tp(-w / 2.0 + (i as f32 + 0.5) * step + (w - nx as f32 * step) / 2.0, -h / 2.0 + (j as f32 + 0.5) * step + (h - ny as f32 * step) / 2.0);
                        draw_poly(self.tx(p.x), self.ty(p.y), 4, 3.0 * scale * self.s, rot.to_degrees() + 45.0, alpha(line, 0.22));
                    }
                }
            }
            self.rrect_rot(x, y, w - 8.0 * scale, h - 8.0 * scale, 4.0 * scale, rot, alpha(line, 0.0), alpha(line, 0.0));
            let c = tp(0.0, 0.0);
            self.circle(c.x, c.y, 17.0 * scale, alpha(line, 0.9));
            self.circle(c.x, c.y, 14.5 * scale, b);
            self.text_c_rot("15", c.x, c.y, 15.0 * scale, line, F::Bold, rot, 1.0);
        }
    }

    // ───── pano ─────

    pub fn felt_tex(&mut self, id: u32) -> Texture2D {
        if let Some(t) = self.felts.get(&id) {
            return t.clone();
        }
        let t = gen_felt(id, self.quality);
        self.felts.insert(id, t.clone());
        t
    }
    pub fn clear_felts(&mut self) {
        self.felts.clear();
    }

    // ───── avatares ─────

    /// Avatar circular recortado do rosto de uma figura do baralho.
    pub fn avatar_face(&self, id: u32, x: f32, y: f32, r: f32, ring: Color) {
        let id = (id % 12) as usize;
        let deck = id / 12;
        let k = id % 12;
        let suit = k / 3;
        let rank = 8 + k % 3;
        let tex = &self.cards[deck][suit * 10 + rank - 1];
        let (tw, th) = (tex.width(), tex.height());
        let (cx, cy) = AVATAR_CROPS[id];
        let side = 112.0;
        let (u0, v0) = ((cx - side / 2.0) / 300.0, (cy - side / 2.0) / 496.0);
        let (us, vs) = (side / 300.0, side / 496.0);
        let _ = (tw, th);
        self.circle(x, y, r + 3.0, ring);
        self.circle(x, y, r, WHITE);
        let seg = 40;
        let mut verts = Vec::with_capacity(seg + 2);
        verts.push(Vertex::new(self.tx(x), self.ty(y), 0.0, u0 + us / 2.0, v0 + vs / 2.0, WHITE));
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * PI * 2.0;
            let (sn, cs) = a.sin_cos();
            verts.push(Vertex::new(self.tx(x + r * cs), self.ty(y + r * sn), 0.0, u0 + us * (0.5 + 0.5 * cs), v0 + vs * (0.5 + 0.5 * sn), WHITE));
        }
        let mut idx = Vec::new();
        for i in 0..seg as u16 {
            idx.extend_from_slice(&[0, 1 + i, 2 + i]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: Some(tex.clone()) });
    }

    // ───── ícones vetoriais ─────

    pub fn icon(&self, name: Icon, x: f32, y: f32, s: f32, c: Color) {
        let p = |u: f32, v: f32| vec2(x + u * s, y + v * s);
        match name {
            Icon::Coin => {
                self.circle(x, y, s * 0.5, hex(0x9a6a10));
                self.circle(x, y, s * 0.42, hex(0xf2c443));
                self.circle(x, y, s * 0.3, hex(0xe0a92a));
                self.text_c("$", x, y - s * 0.02, s * 0.5, hex(0x8a5a00), F::Bold);
            }
            Icon::Star => {
                let pts: Vec<Vec2> = (0..10)
                    .map(|i| {
                        let a = -PI / 2.0 + i as f32 * PI / 5.0;
                        let r = if i % 2 == 0 { 0.5 } else { 0.22 };
                        p(r * a.cos(), r * a.sin())
                    })
                    .collect();
                for i in 0..10 {
                    self.tri(vec2(x, y), pts[i], pts[(i + 1) % 10], c);
                }
            }
            Icon::Trophy => {
                self.rrect(x - s * 0.3, y - s * 0.42, s * 0.6, s * 0.45, s * 0.2, c);
                self.circle_line(x - s * 0.32, y - s * 0.22, s * 0.13, s * 0.06, c);
                self.circle_line(x + s * 0.32, y - s * 0.22, s * 0.13, s * 0.06, c);
                self.rect(x - s * 0.06, y + s * 0.02, s * 0.12, s * 0.2, c);
                self.rrect(x - s * 0.25, y + s * 0.22, s * 0.5, s * 0.14, s * 0.04, c);
            }
            Icon::Gear => {
                for i in 0..8 {
                    let a = i as f32 * PI / 4.0;
                    let q = p(0.38 * a.cos(), 0.38 * a.sin());
                    self.rrect_rot(q.x, q.y, s * 0.2, s * 0.2, s * 0.04, a, c, c);
                }
                self.circle(x, y, s * 0.34, c);
                self.circle(x, y, s * 0.13, rgba(0.0, 0.0, 0.0, 0.6));
            }
            Icon::Mail => {
                self.rrect(x - s * 0.45, y - s * 0.3, s * 0.9, s * 0.6, s * 0.06, c);
                let d = rgba(0.0, 0.0, 0.0, 0.45);
                self.line(p(-0.42, -0.26), p(0.0, 0.05), s * 0.06, d);
                self.line(p(0.42, -0.26), p(0.0, 0.05), s * 0.06, d);
            }
            Icon::Cart => {
                self.line(p(-0.48, -0.32), p(-0.32, -0.32), s * 0.07, c);
                self.line(p(-0.32, -0.32), p(-0.18, 0.18), s * 0.07, c);
                self.tri(p(-0.28, -0.2), p(0.45, -0.2), p(0.32, 0.12), c);
                self.tri(p(-0.28, -0.2), p(0.32, 0.12), p(-0.18, 0.12), c);
                self.line(p(-0.18, 0.2), p(0.34, 0.2), s * 0.06, c);
                self.circle(x - s * 0.12, y + s * 0.36, s * 0.08, c);
                self.circle(x + s * 0.28, y + s * 0.36, s * 0.08, c);
            }
            Icon::User => {
                self.circle(x, y - s * 0.17, s * 0.2, c);
                self.rrect(x - s * 0.34, y + s * 0.07, s * 0.68, s * 0.38, s * 0.18, c);
            }
            Icon::Globe => {
                self.circle_line(x, y, s * 0.42, s * 0.07, c);
                draw_ellipse_lines(self.tx(x), self.ty(y), s * 0.18 * self.s, s * 0.42 * self.s, 0.0, s * 0.06 * self.s, c);
                self.line(p(-0.42, 0.0), p(0.42, 0.0), s * 0.06, c);
            }
            Icon::Chat => {
                self.rrect(x - s * 0.45, y - s * 0.35, s * 0.9, s * 0.55, s * 0.2, c);
                self.tri(p(-0.2, 0.15), p(0.05, 0.15), p(-0.28, 0.45), c);
            }
            Icon::Play => {
                self.tri(p(-0.3, -0.42), p(-0.3, 0.42), p(0.42, 0.0), c);
            }
            Icon::Back => {
                self.tri(p(-0.45, 0.0), p(-0.05, -0.35), p(-0.05, 0.35), c);
                self.rect(x - s * 0.08, y - s * 0.12, s * 0.5, s * 0.24, c);
            }
            Icon::Lock => {
                self.circle_line(x, y - s * 0.12, s * 0.2, s * 0.08, c);
                self.rrect(x - s * 0.3, y - s * 0.08, s * 0.6, s * 0.48, s * 0.07, c);
            }
            Icon::Check => {
                self.line(p(-0.35, 0.0), p(-0.1, 0.28), s * 0.12, c);
                self.line(p(-0.1, 0.28), p(0.4, -0.3), s * 0.12, c);
            }
            Icon::Close => {
                self.line(p(-0.3, -0.3), p(0.3, 0.3), s * 0.11, c);
                self.line(p(0.3, -0.3), p(-0.3, 0.3), s * 0.11, c);
            }
            Icon::Crown => {
                self.tri(p(-0.45, 0.25), p(-0.4, -0.3), p(-0.1, 0.05), c);
                self.tri(p(-0.2, 0.25), p(0.0, -0.4), p(0.2, 0.25), c);
                self.tri(p(0.45, 0.25), p(0.4, -0.3), p(0.1, 0.05), c);
                self.rect(x - s * 0.45, y + s * 0.15, s * 0.9, s * 0.2, c);
            }
            Icon::Cards => {
                self.rrect_rot(x - s * 0.12, y, s * 0.45, s * 0.65, s * 0.06, -0.25, alpha(c, 0.7), alpha(c, 0.7));
                self.rrect_rot(x + s * 0.12, y, s * 0.45, s * 0.65, s * 0.06, 0.2, c, c);
            }
            Icon::Robot => {
                self.rrect(x - s * 0.35, y - s * 0.25, s * 0.7, s * 0.55, s * 0.12, c);
                self.line(p(0.0, -0.25), p(0.0, -0.42), s * 0.06, c);
                self.circle(x, y - s * 0.44, s * 0.07, c);
                let d = rgba(0.0, 0.0, 0.0, 0.6);
                self.circle(x - s * 0.14, y, s * 0.08, d);
                self.circle(x + s * 0.14, y, s * 0.08, d);
            }
            Icon::Wifi => {
                for (i, r) in [0.15f32, 0.3, 0.45].iter().enumerate() {
                    self.arc(x, y + s * 0.25, r * s, s * 0.08, -PI * 0.78, -PI * 0.22, alpha(c, 1.0 - i as f32 * 0.15));
                }
                self.circle(x, y + s * 0.25, s * 0.07, c);
            }
            Icon::Clock => {
                self.circle_line(x, y, s * 0.42, s * 0.08, c);
                self.line(p(0.0, 0.0), p(0.0, -0.28), s * 0.07, c);
                self.line(p(0.0, 0.0), p(0.2, 0.1), s * 0.07, c);
            }
            Icon::Bracket => {
                for (i, yy) in [-0.32f32, -0.1, 0.1, 0.32].iter().enumerate() {
                    self.line(p(-0.45, *yy), p(-0.15, *yy), s * 0.06, c);
                    if i % 2 == 0 {
                        self.line(p(-0.15, *yy), p(-0.15, yy + 0.22), s * 0.06, c);
                        self.line(p(-0.15, yy + 0.11), p(0.12, yy + 0.11), s * 0.06, c);
                    }
                }
                self.line(p(0.12, -0.21), p(0.12, 0.21), s * 0.06, c);
                self.line(p(0.12, 0.0), p(0.45, 0.0), s * 0.06, c);
            }
            Icon::Arena => {
                self.tri(p(-0.5, -0.1), p(0.0, -0.45), p(0.5, -0.1), c);
                for u in [-0.36f32, -0.12, 0.12, 0.36] {
                    self.rect(x + (u - 0.06) * s, y - s * 0.05, s * 0.12, s * 0.38, c);
                }
                self.rect(x - s * 0.5, y + s * 0.35, s, s * 0.1, c);
            }
            Icon::Heart => {
                self.circle(x - s * 0.18, y - s * 0.1, s * 0.22, c);
                self.circle(x + s * 0.18, y - s * 0.1, s * 0.22, c);
                self.tri(p(-0.39, -0.02), p(0.39, -0.02), p(0.0, 0.42), c);
            }
            Icon::Fire => {
                self.circle(x, y + s * 0.12, s * 0.3, c);
                self.tri(p(-0.3, 0.1), p(0.3, 0.1), p(0.05, -0.5), c);
                self.circle(x, y + s * 0.18, s * 0.15, hex(0xffe27a));
            }
            Icon::Laugh => {
                self.circle(x, y, s * 0.45, c);
                let d = rgba(0.25, 0.12, 0.0, 1.0);
                self.arc(x - s * 0.15, y - s * 0.05, s * 0.08, s * 0.05, PI, 2.0 * PI, d);
                self.arc(x + s * 0.15, y - s * 0.05, s * 0.08, s * 0.05, PI, 2.0 * PI, d);
                self.tri(p(-0.22, 0.08), p(0.22, 0.08), p(0.0, 0.3), d);
            }
            Icon::Thumb => {
                self.rrect(x - s * 0.1, y - s * 0.05, s * 0.45, s * 0.45, s * 0.1, c);
                self.rrect(x - s * 0.38, y + s * 0.0, s * 0.18, s * 0.42, s * 0.04, c);
                self.rrect_rot(x + s * 0.02, y - s * 0.2, s * 0.16, s * 0.4, s * 0.07, -0.3, c, c);
            }
            Icon::Sleep => {
                self.text_c("z", x - s * 0.18, y + s * 0.15, s * 0.45, c, F::Bold);
                self.text_c("Z", x + s * 0.15, y - s * 0.12, s * 0.6, c, F::Bold);
            }
            Icon::Bolt => {
                self.tri(p(0.1, -0.5), p(-0.3, 0.08), p(0.05, 0.08), c);
                self.tri(p(-0.05, -0.08), p(0.3, -0.08), p(-0.1, 0.5), c);
            }
            Icon::Medal => {
                self.tri(p(-0.3, -0.5), p(-0.05, -0.5), p(0.0, -0.05), hex(0x3a6fd8));
                self.tri(p(0.3, -0.5), p(0.05, -0.5), p(0.0, -0.05), hex(0xd83a3a));
                self.circle(x, y + s * 0.15, s * 0.3, c);
                self.circle(x, y + s * 0.15, s * 0.2, mix(c, WHITE, 0.3));
            }
            Icon::Board => {
                self.rrect(x - s * 0.42, y - s * 0.38, s * 0.84, s * 0.7, s * 0.06, c);
                let d = rgba(0.0, 0.0, 0.0, 0.45);
                for k in 0..3 {
                    self.rect(x - s * 0.3, y - s * 0.22 + k as f32 * s * 0.16, s * (0.6 - k as f32 * 0.12), s * 0.07, d);
                }
            }
            Icon::Target => {
                self.circle(x, y, s * 0.45, c);
                self.circle(x, y, s * 0.3, rgba(0.0, 0.0, 0.0, 0.45));
                self.circle(x, y, s * 0.15, c);
            }
            Icon::Plus => {
                self.rect(x - s * 0.06, y - s * 0.35, s * 0.12, s * 0.7, c);
                self.rect(x - s * 0.35, y - s * 0.06, s * 0.7, s * 0.12, c);
            }
            Icon::Speaker => {
                self.rect(x - s * 0.42, y - s * 0.15, s * 0.2, s * 0.3, c);
                self.tri(p(-0.25, -0.15), p(0.08, -0.42), p(0.08, 0.42), c);
                self.tri(p(-0.25, -0.15), p(0.08, 0.42), p(-0.25, 0.15), c);
                self.arc(x + s * 0.1, y, s * 0.25, s * 0.06, -0.9, 0.9, c);
            }
            Icon::Expand => {
                for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    self.line(p(sx * 0.42, sy * 0.42), p(sx * 0.15, sy * 0.42), s * 0.08, c);
                    self.line(p(sx * 0.42, sy * 0.42), p(sx * 0.42, sy * 0.15), s * 0.08, c);
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Coin,
    Star,
    Trophy,
    Gear,
    Mail,
    Cart,
    User,
    Globe,
    Chat,
    Play,
    Back,
    Lock,
    Check,
    Close,
    Crown,
    Cards,
    Robot,
    Wifi,
    Clock,
    Bracket,
    Arena,
    Heart,
    Fire,
    Laugh,
    Thumb,
    Sleep,
    Bolt,
    Medal,
    Board,
    Target,
    Plus,
    Speaker,
    Expand,
}

/// Panos: cor base, cor da trama e padrão (0 liso, 1 damasco, 2 losangos, 3 listras, 4 brasão).
pub fn felt_spec(id: u32) -> ((f32, f32, f32), u32) {
    match id {
        0 => ((0.05, 0.36, 0.21), 0),
        1 => ((0.07, 0.20, 0.45), 0),
        2 => ((0.45, 0.06, 0.09), 0),
        3 => ((0.28, 0.10, 0.40), 1),
        4 => ((0.08, 0.08, 0.09), 4),
        5 => ((0.03, 0.30, 0.33), 2),
        6 => ((0.45, 0.24, 0.08), 3),
        7 => ((0.10, 0.28, 0.12), 1),
        _ => ((0.05, 0.36, 0.21), 0),
    }
}

fn gen_felt(id: u32, q: Quality) -> Texture2D {
    let (w, h) = match q {
        Quality::Baixa => (256u16, 160u16),
        Quality::Media => (512, 320),
        _ => (1024, 640),
    };
    let ((br, bg, bb), pattern) = felt_spec(id);
    let mut rng = Rng::new(id as u64 * 7919 + 13);
    let mut img = Image::gen_image_color(w, h, BLACK);
    let k = 1024.0 / w as f32;
    for y in 0..h {
        for x in 0..w {
            let nx = x as f32 / w as f32 - 0.5;
            let ny = y as f32 / h as f32 - 0.5;
            let d2 = nx * nx * 1.8 + ny * ny * 2.4;
            let mut f = (1.12 - 0.9 * d2).clamp(0.35, 1.2);
            let n = (rng.next_u64() % 1000) as f32 / 1000.0 - 0.5;
            let (fx, fy) = (x as f32 * k, y as f32 * k);
            let weave = ((fx * 1.3).sin() * (fy * 1.3).cos()) * 0.012;
            let pat = match pattern {
                1 => {
                    let u = (fx / 64.0).fract() - 0.5;
                    let v = (fy / 64.0).fract() - 0.5;
                    let r = (u * u + v * v).sqrt();
                    if (0.18..0.22).contains(&r) || (u.abs() < 0.02 && r < 0.18) { 0.07 } else { 0.0 }
                }
                2 => {
                    let u = ((fx + fy) / 56.0).fract();
                    let v = ((fx - fy) / 56.0).fract();
                    if u < 0.04 || v < 0.04 { 0.06 } else { 0.0 }
                }
                3 => {
                    if (fy / 48.0).fract() < 0.08 { 0.06 } else { 0.0 }
                }
                4 => {
                    let r = (nx * nx * 3.0 + ny * ny * 4.0).sqrt();
                    if (0.30..0.315).contains(&r) || (0.34..0.345).contains(&r) { 0.25 } else { 0.0 }
                }
                _ => 0.0,
            };
            if pattern == 4 && pat > 0.0 {
                f = 1.0;
            }
            let gold = if pattern == 4 { pat } else { 0.0 };
            let c = Color::new(
                (br * f + n * 0.02 + weave + if pattern == 4 { gold * 0.9 } else { pat }).clamp(0.0, 1.0),
                (bg * f + n * 0.03 + weave + if pattern == 4 { gold * 0.7 } else { pat }).clamp(0.0, 1.0),
                (bb * f + n * 0.025 + weave + if pattern == 4 { gold * 0.25 } else { pat }).clamp(0.0, 1.0),
                1.0,
            );
            img.set_pixel(x as u32, y as u32, c);
        }
    }
    let t = Texture2D::from_image(&img);
    t.set_filter(FilterMode::Linear);
    t
}

/// Cor do nome (loja). 99 = arco-íris animado, 98 = fogo.
pub fn name_color(id: u32) -> Color {
    let t = get_time() as f32;
    match id {
        1 => GOLD,
        2 => hex(0x5fd3ff),
        3 => hex(0x6dff8e),
        4 => hex(0xff7ad0),
        5 => hex(0xffa040),
        6 => hex(0xb48cff),
        7 => hex(0xff5050),
        98 => mix(hex(0xff4d1a), hex(0xffd23f), 0.5 + 0.5 * (t * 4.0).sin()),
        99 => {
            let h = (t * 0.25).fract();
            hsl_to_rgb(h, 0.9, 0.65)
        }
        _ => INK,
    }
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color {
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Color::new(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0), 1.0)
}
