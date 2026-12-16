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
    /// The graphics setting (0 low .. 3 ultra): the lower ones throw fewer particles, ultra
    /// a few more.
    pub detail: u8,
}

impl Fx {
    pub fn new() -> Fx {
        Fx { parts: vec![], flyers: vec![], texts: vec![], rng: Rng::from_time(), flash: 0.0, flash_color: WHITE, trauma: 0.0, arrivals: vec![], reduce_motion: false, detail: 3 }
    }

    /// How many of `n` particles the graphics setting keeps (each one is a soft sprite
    /// blended over the screen, and a burst of them is a burst of shading work).
    fn thin(&self, n: usize) -> usize {
        match self.detail {
            0 => n.div_ceil(3),
            1 => (n * 2).div_ceil(3),
            2 => n,
            // ultra: a fuller burst
            _ => n + n / 3,
        }
    }

    /// Whether the scenery keeps still: dust in the light, swaying trees, drifting clouds and
    /// every other motion that is only there for the look. Reduce motion asks for it, and the
    /// low graphics setting too (a still screen is drawn at a few frames a second).
    pub fn still(&self) -> bool {
        self.reduce_motion || self.detail == 0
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
        for _ in 0..self.thin(n) {
            let ang = self.r(-std::f32::consts::PI, 0.0) + self.r(-0.4, 0.4);
            let sp = self.r(300.0, 900.0) * power;
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(x + self.r(-20.0, 20.0), y + self.r(-10.0, 10.0)),
                vel: vec2(ang.cos() * sp, ang.sin() * sp - self.r(100.0, 300.0) * power),
                rot: self.r(0.0, std::f32::consts::TAU),
                vrot: self.r(-12.0, 12.0),
                size: self.r(9.0, 16.0),
                color: col,
                life: self.r(1.6, 2.8),
                age: 0.0,
                delay: self.r(0.0, 0.08),
                shape: Shape::Confetti,
                gravity: 900.0,
                drag: 1.6,
            };
            self.parts.push(p);
        }
    }

    /// Bright sparks around a point.
    pub fn sparks(&mut self, x: f32, y: f32, n: usize, color: Color, power: f32) {
        for _ in 0..self.thin(n) {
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
            };
            self.parts.push(p);
        }
    }

    /// Soft glowing motes drifting up (magic, rewards).
    pub fn motes(&mut self, x: f32, y: f32, w: f32, n: usize, color: Color) {
        for _ in 0..self.thin(n) {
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
            };
            self.parts.push(p);
        }
    }

    /// Art bursting out (coins, stars). `tint` colors monochrome icons.
    #[allow(clippy::too_many_arguments)]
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
            };
            self.parts.push(p);
        }
    }

    /// Petals drifting down and sideways (slow, elegant).
    pub fn petals(&mut self, x: f32, y: f32, n: usize, palette: &[u32]) {
        for _ in 0..self.thin(n) {
            let ang = self.r(-std::f32::consts::PI, 0.0);
            let sp = self.r(120.0, 420.0);
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(x + self.r(-60.0, 60.0), y + self.r(-20.0, 20.0)),
                vel: vec2(ang.cos() * sp, ang.sin() * sp - 120.0),
                rot: self.r(0.0, std::f32::consts::TAU),
                vrot: self.r(-3.0, 3.0),
                size: self.r(12.0, 20.0),
                color: col,
                life: self.r(2.2, 3.4),
                age: 0.0,
                delay: self.r(0.0, 0.25),
                shape: Shape::Confetti,
                gravity: 140.0,
                drag: 1.2,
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
                });
            }
            self.parts.push(Particle { pos: vec2(x, y), vel: Vec2::ZERO, rot: 0.0, vrot: 0.0, size: 160.0, color: alpha(col, 0.8), life: 0.5, age: 0.0, delay, shape: Shape::Glow, gravity: 0.0, drag: 0.0 });
        }
    }

    /// Embers rising from a fire, flickering out as they climb.
    /// Mist: wide, slow, faint clouds that spread out from the point and linger.
    pub fn mist(&mut self, x: f32, y: f32, n: usize, color: Color) {
        for _ in 0..self.thin(n) {
            let p = Particle {
                pos: vec2(x + self.r(-90.0, 90.0), y + self.r(-24.0, 24.0)),
                vel: vec2(self.r(-150.0, 150.0), self.r(-40.0, 10.0)),
                rot: 0.0,
                vrot: 0.0,
                size: self.r(70.0, 130.0),
                color: alpha(color, color.a * self.r(0.16, 0.3)),
                life: self.r(1.8, 2.8),
                age: 0.0,
                delay: self.r(0.0, 0.3),
                shape: Shape::Glow,
                gravity: -8.0,
                drag: 1.1,
            };
            self.parts.push(p);
        }
    }

    /// Lantern lights rising slowly from the bottom of the screen, swaying a little, as
    /// over the water of a harbour at night.
    pub fn lanterns(&mut self, w: f32, h: f32, n: usize, palette: &[u32]) {
        for _ in 0..self.thin(n) {
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(self.r(w * 0.05, w * 0.95), h + self.r(10.0, 80.0)),
                vel: vec2(self.r(-18.0, 18.0), self.r(-210.0, -120.0)),
                rot: 0.0,
                vrot: 0.0,
                size: self.r(14.0, 26.0),
                color: col,
                life: self.r(2.4, 3.6),
                age: 0.0,
                delay: self.r(0.0, 0.9),
                shape: Shape::Glow,
                gravity: 10.0,
                drag: 0.2,
            };
            self.parts.push(p);
        }
    }

    pub fn embers(&mut self, x: f32, y: f32, n: usize, palette: &[u32]) {
        for _ in 0..self.thin(n) {
            let col = hex(palette[self.rng.below(palette.len())]);
            let p = Particle {
                pos: vec2(x + self.r(-140.0, 140.0), y + self.r(-30.0, 40.0)),
                vel: vec2(self.r(-70.0, 70.0), self.r(-340.0, -120.0)),
                rot: 0.0,
                vrot: 0.0,
                size: self.r(8.0, 18.0),
                color: col,
                life: self.r(1.2, 2.4),
                age: 0.0,
                delay: self.r(0.0, 0.5),
                shape: Shape::Glow,
                gravity: -60.0,
                drag: 0.9,
            };
            self.parts.push(p);
        }
    }

    /// A snowflake of ice: six arms of crystals flung out from the point.
    pub fn snowflake(&mut self, x: f32, y: f32, color: Color) {
        let turn = self.r(0.0, std::f32::consts::TAU);
        let steps = self.thin(6);
        for arm in 0..6 {
            let ang = turn + arm as f32 * std::f32::consts::TAU / 6.0;
            for k in 0..steps {
                let sp = 140.0 + k as f32 * 75.0;
                self.parts.push(Particle {
                    pos: vec2(x, y),
                    vel: vec2(ang.cos() * sp, ang.sin() * sp),
                    rot: ang,
                    vrot: 0.0,
                    size: 7.0 - k as f32 * 0.6,
                    color,
                    life: 0.9 + k as f32 * 0.08,
                    age: 0.0,
                    delay: k as f32 * 0.03,
                    shape: Shape::Streak,
                    gravity: 0.0,
                    drag: 2.4,
                });
            }
        }
    }

    /// Confetti (or a piece of art) raining down from the top of a screen `w` wide.
    pub fn rain(&mut self, w: f32, n: usize, palette: &[u32], art: Option<Art>) {
        for _ in 0..self.thin(n) {
            let col = hex(palette[self.rng.below(palette.len())]);
            let (shape, size, color) = match art {
                Some(a) => (Shape::Art(a), self.r(26.0, 40.0), WHITE),
                None => (Shape::Confetti, self.r(10.0, 17.0), col),
            };
            let p = Particle {
                pos: vec2(self.r(0.0, w), self.r(-80.0, -20.0)),
                vel: vec2(self.r(-60.0, 60.0), self.r(160.0, 420.0)),
                rot: self.r(0.0, std::f32::consts::TAU),
                vrot: self.r(-6.0, 6.0),
                size,
                color,
                life: self.r(2.2, 3.2),
                age: 0.0,
                delay: self.r(0.0, 0.9),
                shape,
                gravity: 260.0,
                drag: 0.7,
            };
            self.parts.push(p);
        }
    }

    /// Curtains of soft light swaying across the top of a screen `w` × `h`.
    pub fn aurora(&mut self, w: f32, h: f32, palette: &[u32]) {
        let n = self.thin(22);
        let phase = self.r(0.0, std::f32::consts::TAU);
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32;
            let col = hex(palette[i % palette.len()]);
            let y = h * (0.2 + 0.08 * (u * 7.0 + phase).sin());
            let p = Particle {
                pos: vec2(w * u, y + self.r(-30.0, 30.0)),
                vel: vec2(self.r(-25.0, 25.0), self.r(-12.0, 12.0)),
                rot: 0.0,
                vrot: 0.0,
                size: self.r(150.0, 240.0),
                color: alpha(col, 0.32),
                life: self.r(2.4, 3.4),
                age: 0.0,
                delay: u * 0.6,
                shape: Shape::Glow,
                gravity: 0.0,
                drag: 0.0,
            };
            self.parts.push(p);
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
            // embers
            6 => {
                self.embers(x, y, 60, pal);
                self.sparks(x, y, 34, hex(0xffb04a), 1.2);
            }
            // frost
            7 => {
                self.snowflake(x, y, hex(0xe8f6ff));
                self.motes(x, y, 420.0, 30, hexa(0xd6eeff, 0.6));
                self.flash(0.12, hex(0xd6eeff));
            }
            // green and gold: a shower from above, and a burst
            8 => {
                self.rain(w, 110, pal, None);
                self.confetti(x, y, 40, pal, 1.0);
            }
            // carnival: the biggest burst, and small fireworks
            9 => {
                self.confetti(x, y, 130, pal, 1.25);
                self.sparks(x, y, 30, hex(pal[1]), 1.4);
            }
            // aurora
            10 => {
                self.aurora(w, h, pal);
                self.motes(x, y, 380.0, 26, hexa(0xd6fff0, 0.55));
                self.sparks(x, y, 22, hex(0x9ff6dc), 1.1);
            }
            // a shower of coins
            11 => {
                self.rain(w, 46, pal, Some(Art::Coin));
                self.icons(x, y, 14, Art::Coin, WHITE, 44.0, 1.1);
            }
            // the secret masters' prizes. Mist off the mountain, and frost
            12 => {
                self.mist(x, y, 22, hex(0xeaf4ff));
                self.snowflake(x, y, hex(0xeaf4ff));
                self.motes(x, y, 440.0, 28, hexa(0xd8ecff, 0.55));
                self.flash(0.1, hex(0xd8ecff));
            }
            // lanterns rising over the harbour, and a few sparks
            13 => {
                self.lanterns(w, h, 30, pal);
                self.sparks(x, y, 26, hex(0xffc65a), 1.15);
                self.motes(x, y, 360.0, 18, hexa(0xffe6a8, 0.5));
            }
            // the settebello: gold coins from above, red petals, its card's suit
            14 => {
                self.rain(w, 40, pal, Some(Art::Coin));
                self.petals(x, y, 56, &[0xc81e3a, 0x9a1428, 0xe8506a]);
                self.icons(x, y, 6, Art::Icon(Icon::SetteBello), hex(0xe2bd62), 46.0, 1.0);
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
