//! Particles, flying rewards, floating texts, flashes and screen shake.

use escova_art::Icon;
use escova_core::card::Rng;
use macroquad::prelude::*;

use crate::assets::{Art, ArtCache};
use crate::gfx::*;
use crate::ui::anim::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Confetti,
    Spark,
    Glow,
    Art(Art),
    Ring,
    Streak,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub rot: f32,
    pub vrot: f32,
    pub size: f32,
    pub color: Color,
    pub life: f32,
    pub age: f32,
    pub delay: f32,
    pub shape: Shape,
    pub gravity: f32,
    pub drag: f32,
    /// 0 = drawn under overlays, 1 = top.
    pub top: bool,
}

/// Art flying along an arc to a target (coins to the coin counter...).
#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    pub from: Vec2,
    pub to: Vec2,
    pub ctrl: Vec2,
    pub art: Art,
    pub size: f32,
    pub t: f32,
    pub dur: f32,
    pub delay: f32,
    pub arrived: bool,
}

#[derive(Clone, Debug)]
pub struct FloatText {
    pub text: String,
    pub pos: Vec2,
    pub color: Color,
    pub size: f32,
    pub age: f32,
    pub life: f32,
}

pub struct Fx {
    pub parts: Vec<Particle>,
    pub flyers: Vec<Flyer>,
    pub texts: Vec<FloatText>,
    pub rng: Rng,
    /// White flash 0..1.
    pub flash: f32,
    pub flash_color: Color,
    trauma: f32,
    /// Flyers that arrived this frame.
    pub arrivals: Vec<Art>,
    pub reduce_motion: bool,
}

impl Fx {
    pub fn new() -> Fx {
        Fx { parts: vec![], flyers: vec![], texts: vec![], rng: Rng::from_time(), flash: 0.0, flash_color: WHITE, trauma: 0.0, arrivals: vec![], reduce_motion: false }
    }

    pub fn clear(&mut self) {
        self.parts.clear();
        self.flyers.clear();
        self.texts.clear();
        self.flash = 0.0;
        self.trauma = 0.0;
    }

    pub fn shake(&mut self, amount: f32) {
        if !self.reduce_motion {
            self.trauma = (self.trauma + amount).min(1.0);
        }
    }

    pub fn flash(&mut self, a: f32, c: Color) {
        if !self.reduce_motion {
            self.flash = self.flash.max(a);
            self.flash_color = c;
        }
    }

    fn r(&mut self, lo: f32, hi: f32) -> f32 {
        self.rng.range(lo, hi)
    }

    /// Confetti explosion.
    pub fn confetti(&mut self, x: f32, y: f32, n: usize, palette: &[u32], power: f32) {
        for _ in 0..n {
            let ang = self.r(-std::f32::consts::PI, 0.0) + self.r(-0.4, 0.4);
            let sp = self.r(300.0, 900.0) * power;
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(x + self.r(-20.0, 20.0), y + self.r(-10.0, 10.0)),
                vel: vec2(ang.cos() * sp, ang.sin() * sp - self.r(100.0, 300.0) * power),
                rot: self.r(0.0, 6.28),
                vrot: self.r(-12.0, 12.0),
                size: self.r(9.0, 16.0),
                color: col,
                life: self.r(1.6, 2.8),
                age: 0.0,
                delay: self.r(0.0, 0.08),
                shape: Shape::Confetti,
                gravity: 900.0,
                drag: 1.6,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Confetti raining from the top of the screen.
    pub fn confetti_rain(&mut self, w: f32, n: usize, palette: &[u32]) {
        for _ in 0..n {
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(self.r(0.0, w), self.r(-200.0, -20.0)),
                vel: vec2(self.r(-60.0, 60.0), self.r(120.0, 320.0)),
                rot: self.r(0.0, 6.28),
                vrot: self.r(-8.0, 8.0),
                size: self.r(10.0, 17.0),
                color: col,
                life: self.r(3.0, 5.0),
                age: 0.0,
                delay: self.r(0.0, 1.2),
                shape: Shape::Confetti,
                gravity: 60.0,
                drag: 0.2,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Bright sparks around a point.
    pub fn sparks(&mut self, x: f32, y: f32, n: usize, color: Color, power: f32) {
        for _ in 0..n {
            let ang = self.r(0.0, std::f32::consts::TAU);
            let sp = self.r(150.0, 520.0) * power;
            let p = Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * sp, ang.sin() * sp),
                rot: ang,
                vrot: 0.0,
                size: self.r(4.0, 9.0) * power.sqrt(),
                color,
                life: self.r(0.35, 0.8),
                age: 0.0,
                delay: 0.0,
                shape: Shape::Streak,
                gravity: 300.0,
                drag: 3.0,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Soft glowing motes drifting up (magic, rewards).
    pub fn motes(&mut self, x: f32, y: f32, w: f32, n: usize, color: Color) {
        for _ in 0..n {
            let p = Particle {
                pos: vec2(x + self.r(-w * 0.5, w * 0.5), y + self.r(-20.0, 20.0)),
                vel: vec2(self.r(-30.0, 30.0), self.r(-160.0, -60.0)),
                rot: 0.0,
                vrot: 0.0,
                size: self.r(10.0, 26.0),
                color,
                life: self.r(0.8, 1.6),
                age: 0.0,
                delay: self.r(0.0, 0.4),
                shape: Shape::Glow,
                gravity: -40.0,
                drag: 0.5,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Art bursting out (coins, stars). `tint` colors monochrome icons.
    pub fn icons(&mut self, x: f32, y: f32, n: usize, art: Art, tint: Color, size: f32, power: f32) {
        for _ in 0..n {
            let ang = self.r(-std::f32::consts::PI * 0.95, -std::f32::consts::PI * 0.05);
            let sp = self.r(250.0, 700.0) * power;
            let p = Particle {
                pos: vec2(x, y),
                vel: vec2(ang.cos() * sp, ang.sin() * sp),
                rot: self.r(-0.5, 0.5),
                vrot: self.r(-5.0, 5.0),
                size: size * self.r(0.7, 1.1),
                color: tint,
                life: self.r(1.0, 1.6),
                age: 0.0,
                delay: self.r(0.0, 0.1),
                shape: Shape::Art(art),
                gravity: 1300.0,
                drag: 0.8,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Petals drifting down and sideways (slow, elegant).
    pub fn petals(&mut self, x: f32, y: f32, n: usize, palette: &[u32]) {
        for _ in 0..n {
            let ang = self.r(-std::f32::consts::PI, 0.0);
            let sp = self.r(120.0, 420.0);
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(x + self.r(-60.0, 60.0), y + self.r(-20.0, 20.0)),
                vel: vec2(ang.cos() * sp, ang.sin() * sp - 120.0),
                rot: self.r(0.0, 6.28),
                vrot: self.r(-3.0, 3.0),
                size: self.r(12.0, 20.0),
                color: col,
                life: self.r(2.2, 3.4),
                age: 0.0,
                delay: self.r(0.0, 0.25),
                shape: Shape::Confetti,
                gravity: 140.0,
                drag: 1.2,
                top: true,
            };
            self.parts.push(p);
        }
    }

    /// Expanding ring shockwave.
    pub fn ring(&mut self, x: f32, y: f32, size: f32, color: Color) {
        self.parts.push(Particle {
            pos: vec2(x, y),
            vel: Vec2::ZERO,
            rot: 0.0,
            vrot: 0.0,
            size,
            color,
            life: 0.55,
            age: 0.0,
            delay: 0.0,
            shape: Shape::Ring,
            gravity: 0.0,
            drag: 0.0,
            top: true,
        });
    }

    /// Fireworks: several delayed spark bursts.
    pub fn fireworks(&mut self, w: f32, h: f32, palette: &[u32]) {
        for i in 0..6 {
            let x = self.r(w * 0.15, w * 0.85);
            let y = self.r(h * 0.12, h * 0.5);
            let col = hex(palette[self.rng.below(palette.len())]);
            let delay = i as f32 * 0.22;
            for _ in 0..38 {
                let ang = self.r(0.0, std::f32::consts::TAU);
                let sp = self.r(200.0, 460.0);
                let size = self.r(5.0, 9.0);
                let life = self.r(0.7, 1.2);
                self.parts.push(Particle {
                    pos: vec2(x, y),
                    vel: vec2(ang.cos() * sp, ang.sin() * sp),
                    rot: ang,
                    vrot: 0.0,
                    size,
                    color: col,
                    life,
                    age: 0.0,
                    delay,
                    shape: Shape::Streak,
                    gravity: 260.0,
                    drag: 2.2,
                    top: true,
                });
            }
            self.parts.push(Particle { pos: vec2(x, y), vel: Vec2::ZERO, rot: 0.0, vrot: 0.0, size: 160.0, color: alpha(col, 0.8), life: 0.5, age: 0.0, delay, shape: Shape::Glow, gravity: 0.0, drag: 0.0, top: true });
        }
    }

    /// Sends `n` pieces of art flying from `from` to `to` (rewards to counters).
    pub fn fly(&mut self, from: Vec2, to: Vec2, n: usize, art: Art, size: f32) {
        for i in 0..n {
            let spread = vec2(self.r(-60.0, 60.0), self.r(-60.0, 40.0));
            let start = from + spread * 0.4;
            let mid = (start + to) * 0.5 + vec2(self.r(-160.0, 160.0), self.r(-220.0, -60.0));
            let dur = self.r(0.55, 0.8);
            let delay = i as f32 * 0.045 + self.r(0.0, 0.05);
            self.flyers.push(Flyer { from: start, to, ctrl: mid, art, size, t: 0.0, dur, delay, arrived: false });
        }
    }

    pub fn text(&mut self, x: f32, y: f32, s: impl Into<String>, color: Color, size: f32) {
        self.texts.push(FloatText { text: s.into(), pos: vec2(x, y), color, size, age: 0.0, life: 1.3 });
    }

    /// Escova celebration in the chosen style.
    pub fn escova(&mut self, style: u16, x: f32, y: f32, w: f32, h: f32) {
        let pal = crate::data::fx_palette(style);
        match style {
            1 => self.petals(x, y, 70, pal),
            2 => {
                self.sparks(x, y, 46, hex(0x7fdcae), 1.3);
                self.motes(x, y, 360.0, 26, hexa(0x9fe8c4, 0.55));
            }
            3 => self.petals(x, y, 80, pal),
            4 => {
                self.icons(x, y, 20, Art::Icon(Icon::Sparkle), hex(0xd6e6ff), 40.0, 1.1);
                self.sparks(x, y, 30, hex(0xb8d0ff), 1.3);
            }
            5 => {
                self.fireworks(w, h, pal);
                self.icons(x, y, 18, Art::Coin, WHITE, 44.0, 1.15);
            }
            _ => self.confetti(x, y, 90, pal, 1.05),
        }
        self.ring(x, y, 380.0, alpha(hex(pal[0]), 0.7));
        self.motes(x, y, 300.0, 14, hexa(0xffe7a0, 0.45));
    }

    pub fn update(&mut self, dt: f32) {
        self.arrivals.clear();
        for p in &mut self.parts {
            if p.delay > 0.0 {
                p.delay -= dt;
                continue;
            }
            p.age += dt;
            p.vel.y += p.gravity * dt;
            p.vel *= (-p.drag * dt).exp();
            p.pos += p.vel * dt;
            p.rot += p.vrot * dt;
        }
        self.parts.retain(|p| p.age < p.life);
        for f in &mut self.flyers {
            if f.delay > 0.0 {
                f.delay -= dt;
                continue;
            }
            f.t += dt;
            if f.t >= f.dur && !f.arrived {
                f.arrived = true;
                self.arrivals.push(f.art);
            }
        }
        self.flyers.retain(|f| !f.arrived);
        for t in &mut self.texts {
            t.age += dt;
        }
        self.texts.retain(|t| t.age < t.life);
        self.flash = (self.flash - dt * 2.5).max(0.0);
        self.trauma = (self.trauma - dt * 1.6).max(0.0);
        if self.parts.len() > 1600 {
            let n = self.parts.len() - 1600;
            self.parts.drain(0..n);
        }
    }

    /// Screen offset from shake (design units).
    pub fn shake_offset(&self, t: f32) -> Vec2 {
        let s = self.trauma * self.trauma * 22.0;
        if s < 0.05 {
            return Vec2::ZERO;
        }
        vec2((t * 47.0).sin() + (t * 83.0).sin() * 0.5, (t * 59.0).cos() + (t * 97.0).sin() * 0.5) * s * 0.66
    }

    pub fn draw(&mut self, g: &mut Gfx, art: &mut ArtCache) {
        for p in &self.parts {
            if p.delay > 0.0 {
                continue;
            }
            let t = p.age / p.life;
            let a = (1.0 - smooth((t - 0.7) / 0.3)).clamp(0.0, 1.0);
            match p.shape {
                Shape::Confetti => {
                    let flip = (p.age * 9.0 + p.rot).sin().abs().max(0.15);
                    let c = mix(p.color, darken(p.color, 0.35), 1.0 - flip);
                    g.rrect_rot(p.pos.x, p.pos.y, p.size * flip, p.size * 0.6, 1.5, p.rot, alpha(c, a));
                }
                Shape::Spark => g.circle(p.pos.x, p.pos.y, p.size * (1.0 - t * 0.5), alpha(p.color, a)),
                Shape::Streak => {
                    let len = if p.vel.length() > 1.0 { (p.vel.length() * 0.05).clamp(p.size, 60.0) } else { p.size };
                    let ang = if p.vel.length() > 1.0 { p.vel.y.atan2(p.vel.x) } else { p.rot };
                    let th = if p.vel.length() > 1.0 { p.size * 0.6 } else { 5.0 };
                    g.glow_rect(p.pos.x, p.pos.y, len, th, th * 0.5, ang, th * 0.5, alpha(p.color, a));
                }
                Shape::Glow => {
                    let k = bump(t);
                    g.glow(p.pos.x, p.pos.y, p.size * (0.6 + 0.4 * k), alpha(p.color, a * k));
                }
                Shape::Art(x) => {
                    g.push_alpha(a);
                    art.draw_rot(g, x, p.pos.x, p.pos.y, p.size, p.rot, p.color);
                    g.pop();
                }
                Shape::Ring => {
                    let r = p.size * out_cubic(t) * 0.5;
                    let th = 16.0 * (1.0 - t) + 2.0;
                    g.ring(p.pos.x, p.pos.y, r.max(th), th, alpha(p.color, (1.0 - t) * p.color.a));
                }
            }
        }
        for f in &self.flyers {
            if f.delay > 0.0 {
                continue;
            }
            let t = in_out_cubic(f.t / f.dur);
            let a = f.from.lerp(f.ctrl, t);
            let b = f.ctrl.lerp(f.to, t);
            let p = a.lerp(b, t);
            let s = f.size * (1.0 + bump(t) * 0.35 - t * 0.25);
            art.draw_fit(g, f.art, p.x, p.y, s, WHITE);
        }
        for t in &self.texts {
            let k = t.age / t.life;
            let pop = 0.9 + 0.1 * out_cubic(t.age / 0.2);
            let a = 1.0 - smooth((k - 0.65) / 0.35);
            g.push_alpha(a);
            g.push_scale(pop, t.pos.x, t.pos.y);
            g.text(&t.text, t.pos.x, t.pos.y - out_cubic(k) * 70.0, TextOpts::title(t.size).color(t.color));
            g.pop();
            g.pop();
        }
    }

    pub fn draw_flash(&self, g: &mut Gfx) {
        if self.flash > 0.001 {
            let (w, h) = (g.w, g.h);
            g.rrect(-20.0, -20.0, w + 40.0, h + 40.0, 0.0, alpha(self.flash_color, self.flash * 0.55));
        }
    }
}
