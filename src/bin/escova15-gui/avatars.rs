//! Avatares desenhados: universo das cartas (naipes, sete belo, vassoura,
//! ficha, dado, coringa…) e temas variados (gato, violão, chimarrão, foguete…).
//! Os 12 primeiros avatares do jogo são os rostos das figuras do baralho.

use std::f32::consts::PI;

use macroquad::prelude::*;

use crate::gfx::*;
use crate::gfx::{GOLD, GREEN, RED};

pub const FACE_AVATARS: u32 = 12;

#[derive(Clone, Copy)]
enum Em {
    Coin,
    Cup,
    Sword,
    Club,
    Seven,
    Broom,
    Crown,
    Fan,
    Ace,
    Chip,
    Dice,
    Jester,
    Trophy,
    Star,
    Clover,
    Horseshoe,
    Cat,
    Ball,
    Guitar,
    Coffee,
    Sun,
    Gem,
    Mate,
    Rocket,
}

/// (emblema, cor de cima do fundo, cor de baixo do fundo)
const EMBLEMS: [(Em, u32, u32); 24] = [
    (Em::Coin, 0x2f9e57, 0x0f4a26),
    (Em::Cup, 0x3f6fd8, 0x16306e),
    (Em::Sword, 0x596a7c, 0x1f2a36),
    (Em::Club, 0xe0b25a, 0x8a5a1a),
    (Em::Seven, 0xc0433a, 0x5e1712),
    (Em::Broom, 0x7d55c7, 0x351e66),
    (Em::Crown, 0x8a1f2c, 0x3a0a12),
    (Em::Fan, 0x1f8a80, 0x0a3d38),
    (Em::Ace, 0x2a2f38, 0x0c0e12),
    (Em::Chip, 0xf0e6c8, 0xb8a676),
    (Em::Dice, 0xd0503f, 0x6e1d14),
    (Em::Jester, 0x35206a, 0x130a2e),
    (Em::Trophy, 0x2f6fd0, 0x122c5c),
    (Em::Star, 0x3b2a6e, 0x150d33),
    (Em::Clover, 0xf4e9c4, 0xc9b67c),
    (Em::Horseshoe, 0x2f9e57, 0x0f4a26),
    (Em::Cat, 0xffc86a, 0xd98a2a),
    (Em::Ball, 0x49b85f, 0x1c6b30),
    (Em::Guitar, 0x8fd0ff, 0x3f7fd0),
    (Em::Coffee, 0x6b4a36, 0x2e1c12),
    (Em::Sun, 0x5fc3ff, 0x2a79c9),
    (Em::Gem, 0x2a2f38, 0x0c0e12),
    (Em::Mate, 0xf2d27a, 0xc79a2e),
    (Em::Rocket, 0x1d2452, 0x070a1f),
];

pub const AVATAR_COUNT: u32 = FACE_AVATARS + EMBLEMS.len() as u32;

impl Gfx {
    /// Avatar circular: rostos das figuras (0–11) ou emblemas desenhados (12+).
    pub fn avatar(&self, id: u32, x: f32, y: f32, r: f32, ring: Color) {
        let id = id % AVATAR_COUNT;
        if id < FACE_AVATARS {
            self.avatar_face(id, x, y, r, ring);
            return;
        }
        let (em, top, bot) = EMBLEMS[(id - FACE_AVATARS) as usize];
        self.circle(x, y, r + 3.0, ring);
        self.circle(x, y, r, hex(bot));
        // falso degradê radial: luz vindo de cima
        self.circle(x - r * 0.08, y - r * 0.12, r * 0.86, mix(hex(bot), hex(top), 0.6));
        self.circle(x - r * 0.14, y - r * 0.2, r * 0.66, hex(top));
        self.emblem(em, x, y, r);
        // brilho de vidro
        self.arc(x, y, r * 0.86, r * 0.07, -PI * 0.92, -PI * 0.58, rgba(1.0, 1.0, 1.0, 0.28));
    }

    fn ell(&self, x: f32, y: f32, rx: f32, ry: f32, rot_deg: f32, c: Color) {
        draw_ellipse(self.tx(x), self.ty(y), rx * self.s, ry * self.s, rot_deg, c);
    }

    fn quad(&self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    fn emblem(&self, em: Em, x: f32, y: f32, r: f32) {
        let p = |u: f32, v: f32| vec2(x + u * r, y + v * r);
        let gold = hex(0xf6c945);
        let gold_d = hex(0x9a6a10);
        let dark = rgba(0.0, 0.0, 0.0, 0.28);
        match em {
            Em::Coin => {
                self.circle(x + r * 0.04, y + r * 0.06, r * 0.56, dark);
                self.circle(x, y, r * 0.56, gold_d);
                self.circle(x, y, r * 0.49, gold);
                self.circle(x, y, r * 0.36, hex(0xe0a92a));
                self.circle(x, y, r * 0.31, hex(0xffdf70));
                for k in 0..8 {
                    let a = k as f32 * PI / 4.0;
                    self.tri(p(0.0, 0.0), p(0.26 * a.cos(), 0.26 * a.sin()), p(0.1 * (a + 0.45).cos(), 0.1 * (a + 0.45).sin()), hex(0xc8791a));
                }
                self.circle(x, y, r * 0.07, hex(0xb3261e));
            }
            Em::Cup => {
                self.ell(x, y + r * 0.5, r * 0.34, r * 0.1, 0.0, gold_d);
                self.rect(x - r * 0.07, y + r * 0.1, r * 0.14, r * 0.4, gold_d);
                self.ell(x, y + r * 0.26, r * 0.13, r * 0.08, 0.0, gold);
                self.quad(p(-0.46, -0.42), p(0.46, -0.42), p(0.2, 0.12), p(-0.2, 0.12), hex(0xb3261e));
                self.ell(x, y + r * 0.1, r * 0.21, r * 0.1, 0.0, hex(0xb3261e));
                self.quad(p(-0.4, -0.4), p(0.4, -0.4), p(0.3, -0.2), p(-0.3, -0.2), hex(0xd9453a));
                self.rect(x - r * 0.33, y - r * 0.16, r * 0.66, r * 0.07, gold);
                self.ell(x, y - r * 0.42, r * 0.47, r * 0.1, 0.0, gold);
                self.ell(x, y - r * 0.43, r * 0.39, r * 0.065, 0.0, hex(0x6e120d));
            }
            Em::Sword => {
                let a = PI / 4.0;
                self.rrect_rot(x + r * 0.1, y - r * 0.1, r * 0.17, r * 1.05, r * 0.08, a, hex(0xeef3f8), hex(0xaab8c8));
                self.rrect_rot(x + r * 0.1, y - r * 0.1, r * 0.04, r * 0.95, 1.0, a, hex(0x8fa2b8), hex(0x8fa2b8));
                self.tri(p(0.47, -0.61), p(0.6, -0.36), p(0.36, -0.47), hex(0xeef3f8));
                self.rrect_rot(x - r * 0.24, y + r * 0.24, r * 0.56, r * 0.13, r * 0.05, a, gold, gold_d);
                self.rrect_rot(x - r * 0.38, y + r * 0.38, r * 0.14, r * 0.34, r * 0.05, a, hex(0x7a4a22), hex(0x4a2a10));
                self.circle(x - r * 0.52, y + r * 0.52, r * 0.1, gold);
            }
            Em::Club => {
                let a = -PI / 5.0;
                self.rrect_rot(x + r * 0.02, y + r * 0.04, r * 0.3, r * 1.2, r * 0.14, a, hex(0x8a5a2a), hex(0x4f2f12));
                self.rrect_rot(x + r * 0.02, y + r * 0.04, r * 0.1, r * 1.05, r * 0.05, a, hex(0xb07a3e), hex(0x7a4a20));
                self.circle(x + r * 0.34, y - r * 0.42, r * 0.22, hex(0x8a5a2a));
                self.circle(x + r * 0.3, y - r * 0.46, r * 0.1, hex(0xb07a3e));
                self.ell(x - r * 0.32, y - r * 0.2, r * 0.2, r * 0.09, 35.0, hex(0x3fae4f));
                self.ell(x + r * 0.42, y + r * 0.22, r * 0.2, r * 0.09, 35.0, hex(0x3fae4f));
                self.ell(x - r * 0.05, y + r * 0.12, r * 0.07, r * 0.05, 0.0, hex(0x4f2f12));
            }
            Em::Seven => {
                self.rrect_rot(x + r * 0.05, y + r * 0.07, r * 0.86, r * 1.22, r * 0.1, -0.12, dark, dark);
                self.rrect_rot(x, y, r * 0.86, r * 1.22, r * 0.1, -0.12, hex(0xfffdf5), hex(0xeee6d0));
                self.text_c_rot("7", x - r * 0.02, y - r * 0.06, r * 1.05, hex(0xb3261e), F::Serif, -0.12, 1.0);
                for (u, v) in [(0.24, 0.36), (-0.3, -0.42)] {
                    self.circle(x + u * r, y + v * r, r * 0.14, gold_d);
                    self.circle(x + u * r, y + v * r, r * 0.1, gold);
                }
            }
            Em::Broom => {
                // a "escova": cabo, amarração e as cerdas
                self.line(p(-0.56, -0.56), p(0.08, 0.08), r * 0.12, hex(0x6b4320));
                self.line(p(-0.54, -0.58), p(0.06, 0.02), r * 0.04, hex(0xa87242));
                self.tri(p(-0.08, 0.12), p(0.12, -0.08), p(0.66, 0.34), hex(0xf2c443));
                self.tri(p(-0.08, 0.12), p(0.66, 0.34), p(0.34, 0.66), hex(0xe0a92a));
                for k in 0..5 {
                    let t = k as f32 / 4.0;
                    self.line(p(0.02, 0.02), p(0.66 - 0.32 * t, 0.34 + 0.32 * t), r * 0.025, hex(0xa87210));
                }
                self.quad(p(-0.12, 0.08), p(0.08, -0.12), p(0.2, 0.0), p(0.0, 0.2), hex(0xc0392b));
            }
            Em::Crown => {
                self.icon(Icon::Crown, x + r * 0.03, y + r * 0.08, r * 1.15, dark);
                self.icon(Icon::Crown, x, y + r * 0.03, r * 1.15, gold);
                for (u, c) in [(-0.46, 0x5fd3ff), (0.0, 0xff5a5a), (0.46, 0x6dd36d)] {
                    self.circle(x + u * r, y - r * if u == 0.0 { 0.44 } else { 0.33 }, r * 0.08, hex(c));
                }
                self.rect(x - r * 0.52, y + r * 0.22, r * 1.04, r * 0.08, gold_d);
            }
            Em::Fan => {
                for (k, rot) in [-0.5f32, -0.17, 0.17, 0.5].iter().enumerate() {
                    let cx = x + rot.sin() * r * 0.42;
                    let cy = y + r * 0.1 - rot.cos() * r * 0.08;
                    self.rrect_rot(cx, cy, r * 0.48, r * 0.76, r * 0.06, *rot, hex(0xfffdf5), hex(0xe8dfc8));
                    let c = [0xb3261e, 0x1d1d28, 0xb3261e, 0xf2c443][k];
                    self.circle(cx - rot.sin() * r * 0.02, cy - r * 0.12, r * 0.08, hex(c));
                }
            }
            Em::Ace => {
                self.rrect_rot(x + r * 0.05, y + r * 0.07, r * 0.84, r * 1.2, r * 0.1, 0.1, dark, dark);
                self.rrect_rot(x, y, r * 0.84, r * 1.2, r * 0.1, 0.1, hex(0xfffdf5), hex(0xeee6d0));
                self.text_c_rot("A", x, y - r * 0.12, r * 0.8, hex(0x1d1d28), F::Serif, 0.1, 1.0);
                self.icon(Icon::Heart, x - r * 0.03, y + r * 0.34, r * 0.3, hex(0xb3261e));
            }
            Em::Chip => {
                self.circle(x + r * 0.04, y + r * 0.06, r * 0.62, dark);
                self.circle(x, y, r * 0.62, hex(0xc0392b));
                for k in 0..8 {
                    let a = k as f32 * PI / 4.0;
                    self.rrect_rot(x + a.cos() * r * 0.52, y + a.sin() * r * 0.52, r * 0.16, r * 0.2, 1.0, a + PI / 2.0, WHITE, WHITE);
                }
                self.circle(x, y, r * 0.42, WHITE);
                self.circle(x, y, r * 0.36, hex(0xc0392b));
                self.text_c("15", x, y, r * 0.4, WHITE, F::Bold);
            }
            Em::Dice => {
                self.rrect_rot(x + r * 0.05, y + r * 0.07, r * 0.98, r * 0.98, r * 0.18, 0.2, dark, dark);
                self.rrect_rot(x, y, r * 0.98, r * 0.98, r * 0.18, 0.2, hex(0xffffff), hex(0xe2e2e2));
                let (sn, cs) = 0.2f32.sin_cos();
                for (u, v) in [(-0.27, -0.27), (0.27, -0.27), (0.0, 0.0), (-0.27, 0.27), (0.27, 0.27)] {
                    self.circle(x + (u * cs - v * sn) * r, y + (u * sn + v * cs) * r, r * 0.095, hex(0x1d1d28));
                }
            }
            Em::Jester => {
                self.tri(p(-0.4, 0.22), p(-0.62, -0.42), p(-0.05, 0.22), hex(0xd9453a));
                self.tri(p(-0.22, 0.22), p(0.0, -0.66), p(0.22, 0.22), hex(0xf2c443));
                self.tri(p(0.4, 0.22), p(0.62, -0.42), p(0.05, 0.22), hex(0x3f8fe0));
                self.rrect(x - r * 0.5, y + r * 0.16, r, r * 0.22, r * 0.08, hex(0xfffdf5));
                for (u, v) in [(-0.62, -0.44), (0.0, -0.68), (0.62, -0.44)] {
                    self.circle(x + u * r, y + v * r, r * 0.1, gold);
                    self.circle(x + u * r - r * 0.02, y + v * r - r * 0.02, r * 0.04, hex(0xfff0b0));
                }
                for u in [-0.3f32, 0.0, 0.3] {
                    self.circle(x + u * r, y + r * 0.27, r * 0.05, hex(0xd9453a));
                }
            }
            Em::Trophy => {
                self.icon(Icon::Trophy, x + r * 0.03, y + r * 0.07, r * 1.2, dark);
                self.icon(Icon::Trophy, x, y + r * 0.02, r * 1.2, gold);
                self.rrect(x - r * 0.12, y - r * 0.42, r * 0.08, r * 0.36, r * 0.04, rgba(1.0, 1.0, 1.0, 0.5));
            }
            Em::Star => {
                self.icon(Icon::Star, x + r * 0.03, y + r * 0.06, r * 1.25, dark);
                self.icon(Icon::Star, x, y, r * 1.25, gold);
                self.icon(Icon::Star, x, y, r * 0.6, hex(0xfff0b0));
            }
            Em::Clover => {
                self.line(p(0.02, 0.1), p(0.2, 0.62), r * 0.09, hex(0x1f7a35));
                for k in 0..4 {
                    let a = PI / 4.0 + k as f32 * PI / 2.0;
                    self.circle(x + a.cos() * r * 0.26, y - r * 0.08 + a.sin() * r * 0.26, r * 0.25, hex(0x2f9e4a));
                    self.circle(x + a.cos() * r * 0.24, y - r * 0.1 + a.sin() * r * 0.24, r * 0.13, hex(0x4fc46a));
                }
                self.circle(x, y - r * 0.08, r * 0.1, hex(0x1f7a35));
            }
            Em::Horseshoe => {
                self.arc(x + r * 0.03, y + r * 0.03, r * 0.42, r * 0.24, PI * 0.72, PI * 2.28, dark);
                self.arc(x, y - r * 0.02, r * 0.42, r * 0.24, PI * 0.72, PI * 2.28, hex(0xd8dde4));
                self.arc(x, y - r * 0.02, r * 0.5, r * 0.05, PI * 0.72, PI * 2.28, hex(0xffffff));
                for k in 0..5 {
                    let a = PI * 0.85 + k as f32 * PI * 1.3 / 4.0;
                    self.circle(x + a.cos() * r * 0.42, y - r * 0.02 + a.sin() * r * 0.42, r * 0.045, hex(0x5a6470));
                }
            }
            Em::Cat => {
                let fur = hex(0x2a2a33);
                self.tri(p(-0.52, -0.12), p(-0.46, -0.66), p(-0.08, -0.4), fur);
                self.tri(p(0.52, -0.12), p(0.46, -0.66), p(0.08, -0.4), fur);
                self.tri(p(-0.42, -0.26), p(-0.4, -0.52), p(-0.2, -0.38), hex(0xff9aa8));
                self.tri(p(0.42, -0.26), p(0.4, -0.52), p(0.2, -0.38), hex(0xff9aa8));
                self.ell(x, y + r * 0.08, r * 0.56, r * 0.48, 0.0, fur);
                for u in [-0.22f32, 0.22] {
                    self.ell(x + u * r, y, r * 0.12, r * 0.14, 0.0, hex(0xb8f060));
                    self.ell(x + u * r, y, r * 0.035, r * 0.12, 0.0, hex(0x10141a));
                }
                self.tri(p(-0.06, 0.18), p(0.06, 0.18), p(0.0, 0.26), hex(0xff9aa8));
                for s in [-1.0f32, 1.0] {
                    self.line(p(0.14 * s, 0.26), p(0.56 * s, 0.2), r * 0.025, rgba(1.0, 1.0, 1.0, 0.8));
                    self.line(p(0.14 * s, 0.3), p(0.54 * s, 0.36), r * 0.025, rgba(1.0, 1.0, 1.0, 0.8));
                }
            }
            Em::Ball => {
                self.circle(x + r * 0.04, y + r * 0.06, r * 0.58, dark);
                self.circle(x, y, r * 0.58, WHITE);
                draw_poly(self.tx(x), self.ty(y), 5, r * 0.22 * self.s, -90.0, hex(0x1d1d28));
                for k in 0..5 {
                    let a = -PI / 2.0 + k as f32 * 2.0 * PI / 5.0;
                    self.line(p(0.22 * a.cos(), 0.22 * a.sin()), p(0.4 * a.cos(), 0.4 * a.sin()), r * 0.04, hex(0x1d1d28));
                    let b = a + PI / 5.0;
                    self.tri(p(0.58 * (b - 0.28).cos(), 0.58 * (b - 0.28).sin()), p(0.58 * (b + 0.28).cos(), 0.58 * (b + 0.28).sin()), p(0.42 * b.cos(), 0.42 * b.sin()), hex(0x1d1d28));
                }
            }
            Em::Guitar => {
                let a = PI / 4.0;
                self.rrect_rot(x + r * 0.3, y - r * 0.3, r * 0.13, r * 0.8, r * 0.03, a, hex(0x5a3418), hex(0x3a200c));
                self.rrect_rot(x + r * 0.58, y - r * 0.58, r * 0.2, r * 0.22, r * 0.05, a, hex(0x3a200c), hex(0x3a200c));
                self.circle(x - r * 0.24, y + r * 0.26, r * 0.38, hex(0xa85a22));
                self.circle(x + r * 0.02, y, r * 0.27, hex(0xa85a22));
                self.circle(x - r * 0.24, y + r * 0.26, r * 0.32, hex(0xd98a3a));
                self.circle(x + r * 0.02, y, r * 0.21, hex(0xd98a3a));
                self.circle(x - r * 0.1, y + r * 0.12, r * 0.11, hex(0x2a1608));
                self.line(p(-0.36, 0.38), p(0.62, -0.6), r * 0.02, rgba(1.0, 1.0, 1.0, 0.7));
                self.line(p(-0.32, 0.42), p(0.66, -0.56), r * 0.02, rgba(1.0, 1.0, 1.0, 0.7));
            }
            Em::Coffee => {
                self.arc(x + r * 0.34, y + r * 0.12, r * 0.2, r * 0.08, -PI / 2.0, PI / 2.0, WHITE);
                self.rrect_grad(x - r * 0.42, y - r * 0.12, r * 0.76, r * 0.56, r * 0.16, hex(0xffffff), hex(0xd8d8d8));
                self.ell(x - r * 0.04, y - r * 0.1, r * 0.36, r * 0.08, 0.0, hex(0x3a2212));
                self.ell(x - r * 0.04, y + r * 0.54, r * 0.52, r * 0.07, 0.0, hex(0xe8e8e8));
                for (k, u) in [-0.22f32, -0.04, 0.14].iter().enumerate() {
                    let ph = k as f32 * 0.8;
                    for j in 0..5 {
                        let t = j as f32 / 5.0;
                        let (a, b) = (t, t + 0.2);
                        self.line(p(u + 0.05 * (a * 6.0 + ph).sin(), -0.22 - a * 0.42), p(u + 0.05 * (b * 6.0 + ph).sin(), -0.22 - b * 0.42), r * 0.035, rgba(1.0, 1.0, 1.0, 0.55 * (1.0 - t)));
                    }
                }
            }
            Em::Sun => {
                for k in 0..10 {
                    let a = k as f32 * PI / 5.0;
                    self.tri(p(0.42 * (a - 0.2).cos(), 0.42 * (a - 0.2).sin()), p(0.42 * (a + 0.2).cos(), 0.42 * (a + 0.2).sin()), p(0.72 * a.cos(), 0.72 * a.sin()), hex(0xffd23f));
                }
                self.circle(x, y, r * 0.42, hex(0xffb020));
                self.circle(x, y, r * 0.36, hex(0xffe066));
                for u in [-0.13f32, 0.13] {
                    self.circle(x + u * r, y - r * 0.06, r * 0.04, hex(0x7a4a00));
                }
                self.arc(x, y + r * 0.02, r * 0.16, r * 0.04, 0.3, PI - 0.3, hex(0x7a4a00));
            }
            Em::Gem => {
                let c1 = hex(0x7fe8ff);
                let c2 = hex(0x2fb4e8);
                let c3 = hex(0x1a7fb8);
                self.tri(p(-0.56, -0.14), p(0.0, 0.6), p(0.56, -0.14), c2);
                self.quad(p(-0.56, -0.14), p(-0.32, -0.46), p(0.32, -0.46), p(0.56, -0.14), c1);
                self.tri(p(-0.2, -0.14), p(0.0, 0.6), p(0.2, -0.14), c1);
                self.tri(p(0.2, -0.14), p(0.0, 0.6), p(0.56, -0.14), c3);
                self.tri(p(-0.32, -0.46), p(-0.2, -0.14), p(0.0, -0.46), hex(0xd8f8ff));
                self.tri(p(0.32, -0.46), p(0.2, -0.14), p(0.56, -0.14), c2);
                self.icon(Icon::Star, x + r * 0.42, y - r * 0.5, r * 0.3, WHITE);
            }
            Em::Mate => {
                // cuia de chimarrão
                self.line(p(0.1, -0.2), p(0.5, -0.66), r * 0.06, hex(0xd8dde4));
                self.circle(x + r * 0.5, y - r * 0.66, r * 0.06, hex(0xf0f3f6));
                self.ell(x, y + r * 0.2, r * 0.46, r * 0.42, 0.0, hex(0x5a3418));
                self.ell(x - r * 0.1, y + r * 0.14, r * 0.26, r * 0.28, 0.0, hex(0x7a4a22));
                self.ell(x, y - r * 0.14, r * 0.4, r * 0.12, 0.0, hex(0xc8ccd2));
                self.ell(x, y - r * 0.15, r * 0.33, r * 0.085, 0.0, hex(0x3f8f2f));
                self.ell(x - r * 0.08, y - r * 0.17, r * 0.16, r * 0.04, 0.0, hex(0x6fbf4a));
                self.ell(x, y + r * 0.6, r * 0.24, r * 0.05, 0.0, hex(0x3a200c));
            }
            Em::Rocket => {
                let a = PI / 4.0;
                self.tri(p(-0.5, 0.5), p(-0.14, 0.42), p(-0.42, 0.14), hex(0xffb020));
                self.tri(p(-0.62, 0.62), p(-0.26, 0.42), p(-0.42, 0.26), hex(0xff5a3a));
                self.tri(p(-0.3, -0.06), p(-0.5, 0.16), p(-0.14, 0.14), hex(0xd9453a));
                self.tri(p(0.06, 0.3), p(-0.16, 0.5), p(-0.14, 0.14), hex(0xd9453a));
                self.rrect_rot(x + r * 0.06, y - r * 0.06, r * 0.36, r * 0.8, r * 0.16, a, hex(0xffffff), hex(0xd8dde4));
                self.tri(p(0.52, -0.52), p(0.2, -0.46), p(0.46, -0.2), hex(0xd9453a));
                self.circle(x + r * 0.12, y - r * 0.12, r * 0.12, hex(0x2a79c9));
                self.circle(x + r * 0.1, y - r * 0.14, r * 0.05, hex(0x9fd6ff));
                for (u, v, s) in [(-0.5, -0.4, 0.05), (0.5, 0.36, 0.04), (-0.2, -0.6, 0.03), (0.3, 0.6, 0.035)] {
                    self.circle(x + u * r, y + v * r, r * s, WHITE);
                }
            }
        }
        let _ = (GREEN, RED, GOLD);
    }
}
