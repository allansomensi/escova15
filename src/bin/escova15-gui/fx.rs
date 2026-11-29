//! Partículas: estouro da escova e efeitos de vitória (loja).

use std::f32::consts::PI;

use escova15::card::Rng;
use macroquad::prelude::*;

use crate::gfx::*;
use crate::gfx::GOLD;

#[derive(Clone, Copy, PartialEq)]
pub enum FxKind {
    Confetti,
    Spark,
    Coin,
    Star,
    Card,
    Rocket,
}

struct P {
    kind: FxKind,
    pos: Vec2,
    vel: Vec2,
    color: Color,
    life: f32,
    max: f32,
    size: f32,
    rot: f32,
    spin: f32,
    gravity: f32,
}

pub struct Fx {
    ps: Vec<P>,
    rng: Rng,
    pub mult: f32,
    spawners: Vec<(u32, f64, f64)>,
    t: f64,
}

const COLORS: [u32; 7] = [0xffd23f, 0xff5a5a, 0x5fd37c, 0x5fb8ff, 0xffffff, 0xc58cff, 0xff9a3c];

impl Fx {
    pub fn new() -> Fx {
        Fx { ps: vec![], rng: Rng::from_time(), mult: 1.0, spawners: vec![], t: 0.0 }
    }

    fn rnd(&mut self) -> f32 {
        self.rng.below(10_000) as f32 / 10_000.0
    }

    pub fn burst(&mut self, at: Vec2, n: usize, _now: f64) {
        let n = (n as f32 * self.mult) as usize;
        for i in 0..n {
            let a = self.rnd() * PI * 2.0;
            let sp = 200.0 + self.rnd() * 480.0;
            let size = 5.0 + self.rnd() * 6.0;
            let life = 1.2 + self.rnd() * 0.9;
            let spin = (self.rnd() - 0.5) * 12.0;
            self.ps.push(P {
                kind: if i % 4 == 0 { FxKind::Spark } else { FxKind::Confetti },
                pos: at,
                vel: vec2(a.cos() * sp, a.sin() * sp - 240.0),
                color: hex(COLORS[i % COLORS.len()]),
                life,
                max: life,
                size,
                rot: a,
                spin,
                gravity: 560.0,
            });
        }
    }

    /// Inicia o efeito de vitória escolhido na loja.
    pub fn victory(&mut self, kind: u32, _now: f64) {
        self.spawners.push((kind, self.t, self.t + 3.5));
    }

    pub fn update(&mut self, dt: f32) {
        self.t += dt as f64;
        let now = self.t;
        let spawners = self.spawners.clone();
        for (kind, _start, end) in &spawners {
            if now > *end {
                continue;
            }
            let rate = (60.0 * self.mult * dt * 60.0 / 60.0) as usize + 1;
            for _ in 0..rate {
                let x = self.rnd() * W;
                let r = self.rnd();
                let r2 = self.rnd();
                match kind {
                    1 => {
                        if r < 0.05 {
                            // foguete
                            let tx = 150.0 + r2 * (W - 300.0);
                            let vy = -650.0 - self.rnd() * 250.0;
                            let vx = (self.rnd() - 0.5) * 80.0;
                            let life = 1.0 + self.rnd() * 0.3;
                            self.ps.push(P { kind: FxKind::Rocket, pos: vec2(tx, H), vel: vec2(vx, vy), color: hex(COLORS[(r2 * 7.0) as usize % 7]), life, max: 1.3, size: 4.0, rot: 0.0, spin: 0.0, gravity: 300.0 });
                        }
                    }
                    2 => {
                        if r < 0.5 {
                            let spin = (r2 - 0.5) * 10.0;
                            self.ps.push(P { kind: FxKind::Coin, pos: vec2(x, -20.0), vel: vec2((r2 - 0.5) * 60.0, 100.0 + r * 200.0), color: GOLD, life: 4.0, max: 4.0, size: 12.0 + r2 * 6.0, rot: 0.0, spin, gravity: 380.0 });
                        }
                    }
                    3 => {
                        if r < 0.45 {
                            let y = self.rnd() * H;
                            self.ps.push(P { kind: FxKind::Star, pos: vec2(x, y), vel: vec2(0.0, -20.0), color: hex(0xffe27a), life: 1.4, max: 1.4, size: 10.0 + r2 * 16.0, rot: r * 6.0, spin: 1.5, gravity: 0.0 });
                        }
                    }
                    4 => {
                        if r < 0.18 {
                            let spin = (r2 - 0.5) * 6.0;
                            self.ps.push(P { kind: FxKind::Card, pos: vec2(x, -60.0), vel: vec2((r2 - 0.5) * 100.0, 80.0 + r * 160.0), color: WHITE, life: 5.0, max: 5.0, size: 0.35 + r2 * 0.15, rot: r * 6.0, spin, gravity: 120.0 });
                        }
                    }
                    _ => {
                        if r < 0.8 {
                            let spin = (r2 - 0.5) * 14.0;
                            self.ps.push(P { kind: FxKind::Confetti, pos: vec2(x, -10.0), vel: vec2((r2 - 0.5) * 120.0, 80.0 + r * 180.0), color: hex(COLORS[(r2 * 7.0) as usize % 7]), life: 4.5, max: 4.5, size: 6.0 + r * 6.0, rot: r * 6.0, spin, gravity: 120.0 });
                        }
                    }
                }
            }
        }
        self.spawners.retain(|s| now <= s.2);
        let mut explode: Vec<(Vec2, Color)> = vec![];
        for p in &mut self.ps {
            p.vel.y += p.gravity * dt;
            if p.kind == FxKind::Confetti || p.kind == FxKind::Card {
                p.vel.x *= 1.0 - 0.6 * dt;
                p.vel.y = p.vel.y.min(260.0);
            } else {
                p.vel *= 1.0 - 0.8 * dt;
            }
            p.pos += p.vel * dt;
            p.rot += p.spin * dt;
            p.life -= dt;
            if p.kind == FxKind::Rocket && (p.life <= 0.0 || p.vel.y > -60.0) {
                explode.push((p.pos, p.color));
                p.life = 0.0;
            }
        }
        self.ps.retain(|p| p.life > 0.0 && p.pos.y < H + 80.0);
        for (pos, c) in explode {
            let n = (70.0 * self.mult) as usize + 10;
            for i in 0..n {
                let a = i as f32 / n as f32 * PI * 2.0;
                let sp = 160.0 + self.rnd() * 220.0;
                let col = if i % 3 == 0 { WHITE } else { c };
                self.ps.push(P { kind: FxKind::Spark, pos, vel: vec2(a.cos() * sp, a.sin() * sp), color: col, life: 1.1, max: 1.1, size: 3.5, rot: 0.0, spin: 0.0, gravity: 160.0 });
            }
        }
        let cap = (2500.0 * self.mult.max(0.3)) as usize;
        if self.ps.len() > cap {
            let extra = self.ps.len() - cap;
            self.ps.drain(0..extra);
        }
    }

    pub fn draw(&self, g: &Gfx) {
        for p in &self.ps {
            let a = (p.life / p.max * 3.0).min(1.0);
            match p.kind {
                FxKind::Confetti => {
                    let (sn, cs) = p.rot.sin_cos();
                    g.rrect_rot(p.pos.x, p.pos.y, p.size * cs.abs().max(0.2), p.size * 0.6 + sn.abs() * 2.0, 1.0, p.rot * 0.3, alpha(p.color, a), alpha(p.color, a));
                }
                FxKind::Spark | FxKind::Rocket => {
                    g.circle(p.pos.x, p.pos.y, p.size, alpha(p.color, a));
                    if g.hi() {
                        g.circle(p.pos.x, p.pos.y, p.size * 2.2, alpha(p.color, a * 0.25));
                    }
                }
                FxKind::Coin => {
                    let w = (p.rot * 2.0).cos().abs().max(0.15);
                    draw_ellipse(g.tx(p.pos.x), g.ty(p.pos.y), p.size * w * g.s, p.size * g.s, 0.0, alpha(hex(0x9a6a10), a));
                    draw_ellipse(g.tx(p.pos.x), g.ty(p.pos.y), p.size * w * 0.82 * g.s, p.size * 0.82 * g.s, 0.0, alpha(hex(0xf2c443), a));
                }
                FxKind::Star => {
                    let s = p.size * (1.0 - (1.0 - p.life / p.max - 0.5).abs() * 2.0).max(0.0);
                    g.icon(Icon::Star, p.pos.x, p.pos.y, s, alpha(p.color, a));
                }
                FxKind::Card => {
                    g.card(None, p.pos.x, p.pos.y, p.size, p.rot, 1.0, 1, None, 0.0);
                }
            }
        }
    }
}
