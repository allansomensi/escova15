//! The air of the Journey map: what each venue's hour and weather put between the eye and
//! its land. Shafts of sun and motes of dust in the morning, gulls wheeling over the harbour,
//! leaves and butterflies over the vineyard, confetti and streamers over the carnival,
//! jacaranda petals in Buenos Aires, lanterns rising over the Riviera, frost glinting in the
//! mountains, mist in the valley of the night express, searchlights and camera flashes at the
//! opera, fireworks over the royal palace.
//!
//! [`over`] lies on the map, under the stops. [`near`] passes in front of everything, out of
//! focus and faster than the map as it scrolls, which gives the map depth.

use std::sync::OnceLock;

use escova_art::journey::{self as map, OVERLAP, REGION_H, REGION_W};
use macroquad::prelude::*;

use super::alive::Lit;
use crate::app::Ctx;
use crate::gfx::*;
use crate::ui::anim::*;

const TAU: f32 = std::f32::consts::TAU;
/// The heights of a region clear of the faded bands, where its neighbours show through.
const Y0: f32 = OVERLAP + 60.0;
const Y1: f32 = REGION_H - OVERLAP - 40.0;
/// The whole of a region clear of those bands.
const FULL: [f32; 4] = [30.0, Y0, REGION_W - 30.0, Y1];
/// How much faster than the map the near layer passes as it scrolls, and how much wider it
/// spreads.
pub const NEAR: f32 = 1.35;
const NEAR_X: f32 = 1.12;

/// 1 clear of the faded bands, easing to 0 inside them.
fn band(y: f32) -> f32 {
    smooth((y - Y0 + 40.0) / 90.0) * smooth((Y1 + 40.0 - y) / 90.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// A speck of dust or pollen catching the light: it twinkles.
    Mote,
    /// A petal turning as it falls.
    Petal,
    /// A leaf rocking down.
    Leaf,
    /// A scrap of coloured paper tumbling, bright on one side.
    Confetti,
    /// A paper lantern with its flame.
    Lantern,
    /// A snowflake.
    Flake,
}

/// Small things carried by the air over an area of a region; they wrap around it.
struct Drift {
    seed: u64,
    count: u64,
    /// The area, in region units: x0, y0, x1, y1.
    area: [f32; 4],
    /// Region units a second: the wind and the fall (negative rises).
    vx: f32,
    vy: f32,
    /// How far they swing from side to side.
    wobble: f32,
    /// Smallest and largest, in region units.
    size: (f32, f32),
    cols: &'static [u32],
    alpha: f32,
    shape: Shape,
    /// In front of the map, out of focus (see [`near`]).
    near: bool,
}

fn drift(c: &mut Ctx, d: &Drift, top: f32, k: f32, t: f32, lit: Lit) {
    let (w, h) = (c.g.w, c.g.h);
    let (aw, ah) = (d.area[2] - d.area[0], d.area[3] - d.area[1]);
    for i in 0..d.count {
        let r = |j: u64| hash01(d.seed.wrapping_mul(977) + i * 16 + j);
        let pace = 0.6 + 0.8 * r(0);
        let y = d.area[1] + (r(1) * ah + t * d.vy * pace).rem_euclid(ah);
        let mut sy = top + y * k;
        if d.near {
            sy = h * 0.5 + (sy - h * 0.5) * NEAR;
        }
        if sy < -40.0 || sy > h + 40.0 {
            continue;
        }
        let sway = (t * (0.5 + 0.7 * r(3)) + r(4) * TAU).sin();
        let x = d.area[0] + (r(2) * aw + t * d.vx * pace + sway * d.wobble).rem_euclid(aw);
        let edge = smooth((y - d.area[1]) / 70.0) * smooth((d.area[3] - y) / 70.0) * smooth((x - d.area[0]) / 50.0) * smooth((d.area[2] - x) / 50.0);
        let a = d.alpha * edge * band(y);
        if a < 0.01 {
            continue;
        }
        let mut sx = x * k;
        if d.near {
            sx = w * 0.5 + (sx - w * 0.5) * NEAR_X;
        }
        let s = (lerp(d.size.0, d.size.1, r(5)) * k).max(if d.near { 3.0 } else { 0.9 });
        let col = lit(y, hexa(d.cols[(r(6) * d.cols.len() as f32) as usize % d.cols.len()], a));
        let spin = t * (1.2 + 2.0 * r(7)) + r(8) * TAU;
        // near things are out of focus: soft edges, half as strong
        let piece = |c: &mut Ctx, pw: f32, ph: f32, rot: f32, col: Color| {
            if d.near {
                c.g.soft_rect_rot(sx, sy, pw * 1.25, ph * 1.25, pw.min(ph) * 0.6, rot, pw.min(ph) * 0.55, alpha(col, col.a * 0.55));
            } else {
                c.g.rrect_rot(sx, sy, pw, ph, pw.min(ph) * 0.45, rot, col);
            }
        };
        match d.shape {
            Shape::Mote => {
                let tw = 0.45 + 0.55 * (t * (0.8 + 1.8 * r(9)) + r(10) * TAU).sin().max(0.0);
                if d.near {
                    c.g.glow(sx, sy, s * 5.0, alpha(col, col.a * 0.30 * tw));
                } else {
                    c.g.glow(sx, sy, s * 7.0, alpha(col, col.a * 0.42 * tw));
                    c.g.circle(sx, sy, s * 0.55, alpha(col, col.a * tw));
                }
            }
            Shape::Flake => {
                if d.near {
                    c.g.soft_rect(sx - s, sy - s, s * 2.0, s * 2.0, s, s * 0.8, alpha(col, col.a * 0.5));
                } else {
                    c.g.circle(sx, sy, s, col);
                }
            }
            Shape::Petal => piece(c, s * 2.0 * (spin * 0.8).cos().abs().max(0.3), s * 1.1, spin * 0.4 + sway * 0.7, col),
            Shape::Leaf => {
                let turn = (spin * 0.9).sin();
                piece(c, s * 2.6, s * 1.25 * (0.3 + 0.7 * turn.abs()), sway * 0.9 + spin * 0.12, if turn < 0.0 { darken(col, 0.18) } else { col });
            }
            Shape::Confetti => {
                let turn = (spin * 2.2).cos();
                piece(c, s * 1.7, s * 1.05 * turn.abs().max(0.14), spin, if turn < 0.0 { darken(col, 0.28) } else { col });
            }
            Shape::Lantern => {
                let flame = 0.8 + 0.2 * (t * 6.0 + r(9) * 9.0).sin();
                c.g.glow(sx, sy, s * 10.0, alpha(col, col.a * 0.30 * flame));
                if !d.near {
                    c.g.rrect(sx - s * 0.55, sy - s * 0.75, s * 1.1, s * 1.5, s * 0.35, alpha(col, col.a * 0.92));
                    c.g.rrect(sx - s * 0.3, sy + s * 0.15, s * 0.6, s * 0.5, s * 0.2, alpha(lit(y, hexa(0xfff6d8, a)), a * flame));
                }
            }
        }
    }
}

/// Shafts of light slanting over the land, sliding slowly: the sun through broken cloud.
#[allow(clippy::too_many_arguments)]
fn shafts(c: &mut Ctx, seed: u64, top: f32, k: f32, t: f32, col: u32, a: f32, tilt: f32, lit: Lit) {
    for i in 0..5u64 {
        let r = |j: u64| hash01(seed * 31 + i * 8 + j);
        let x = (r(0) * (REGION_W + 400.0) + t * (3.0 + 4.0 * r(1))).rem_euclid(REGION_W + 400.0) - 200.0;
        let y = 600.0 + 400.0 * r(2);
        let (bw, len) = (70.0 + 130.0 * r(3), 820.0 + 240.0 * r(4));
        let breath = 0.65 + 0.35 * (t * (0.2 + 0.2 * r(5)) + r(6) * TAU).sin();
        c.g.glow_rect(x * k, top + y * k, bw * k, len * k, bw * 0.5 * k, tilt, bw * 0.6 * k, lit(y, hexa(col, a * breath)));
    }
}

/// A bird seen from above, wings spread: gliding or beating.
fn bird(c: &mut Ctx, x: f32, y: f32, span: f32, flap: f32, heading: f32, col: Color) {
    for side in [-1.0f32, 1.0] {
        let rot = heading + side * (0.3 + 0.32 * flap);
        let (dx, dy) = (heading.cos() * side * span * 0.45, heading.sin() * side * span * 0.45);
        c.g.rrect_rot(x + dx, y + dy - span * 0.1 * flap, span, (span * 0.2).max(1.4), span * 0.1, rot, col);
    }
}

/// Gulls wheeling over the water, each with its shadow sliding below.
#[allow(clippy::too_many_arguments)]
fn wheel(c: &mut Ctx, seed: u64, count: u64, centre: (f32, f32), radius: (f32, f32), top: f32, k: f32, t: f32, lit: Lit) {
    for i in 0..count {
        let r = |j: u64| hash01(seed * 53 + i * 8 + j);
        let dir = if r(0) < 0.5 { 1.0 } else { -1.0 };
        let a = dir * t * (0.22 + 0.12 * r(1)) + r(2) * TAU;
        let wide = 0.75 + 0.5 * r(3);
        let (x, y) = (centre.0 + a.cos() * radius.0 * wide + (t * 0.11 + r(4) * 6.0).sin() * 60.0, centre.1 + a.sin() * radius.1 * wide);
        let fade = band(y);
        if fade < 0.02 {
            continue;
        }
        // mostly gliding, a few beats now and then
        let beats = ((t * 0.31 + r(5) * 9.0).sin() - 0.55).max(0.0) / 0.45;
        let flap = (t * 8.0 + r(6) * 6.0).sin() * beats + 0.25 * (t * 1.3 + r(7) * 6.0).sin();
        let span = (11.0 + 3.0 * r(7)) * k.max(0.75);
        let (sx, sy) = (x * k, top + y * k);
        c.g.soft_rect(sx + 22.0 * k - span, sy + 30.0 * k - span * 0.3, span * 2.0, span * 0.6, span * 0.3, span * 0.4, lit(y, hexa(0x10202c, 0.16 * fade)));
        bird(c, sx, sy, span, flap, 0.0, lit(y, hexa(0xf7f6f0, 0.95 * fade)));
        c.g.circle(sx, sy, (span * 0.16).max(1.0), lit(y, hexa(0xf7f6f0, 0.95 * fade)));
    }
}

/// Butterflies wandering over a meadow in short loops, wings beating.
#[allow(clippy::too_many_arguments)]
fn butterflies(c: &mut Ctx, seed: u64, count: u64, cols: &[u32], top: f32, k: f32, t: f32, lit: Lit) {
    for i in 0..count {
        let r = |j: u64| hash01(seed * 71 + i * 8 + j);
        let (hx, hy) = (120.0 + r(0) * (REGION_W - 240.0), Y0 + 60.0 + r(1) * (Y1 - Y0 - 120.0));
        let a = t * (0.3 + 0.25 * r(2)) + r(3) * TAU;
        let (x, y) = (hx + a.sin() * 90.0 + (a * 2.3 + 1.0).sin() * 30.0, hy + (a * 0.8).cos() * 50.0 + (a * 3.1).sin() * 12.0);
        let fade = band(y);
        if fade < 0.02 {
            continue;
        }
        let s = (5.2 + 1.6 * r(4)) * k.max(0.8);
        let flap = (t * (10.0 + 5.0 * r(5)) + r(6) * TAU).sin().abs();
        let tilt = a.cos() * 0.5;
        let col = lit(y, hexa(cols[(r(7) * cols.len() as f32) as usize % cols.len()], 0.95 * fade));
        let (sx, sy) = (x * k, top + y * k);
        c.g.soft_rect(sx + 5.0 * k - s, sy + 9.0 * k - s * 0.4, s * 2.0, s * 0.8, s * 0.4, s * 0.5, lit(y, hexa(0x1a1420, 0.14 * fade)));
        let ww = s * (0.3 + 0.7 * flap);
        for side in [-1.0f32, 1.0] {
            let (dx, dy) = (tilt.cos() * side * ww * 0.5, tilt.sin() * side * ww * 0.5);
            c.g.rrect_rot(sx + dx, sy + dy, ww, s * 1.25, s * 0.45, tilt, col);
        }
        c.g.rrect_rot(sx, sy, (s * 0.28).max(1.0), s * 1.2, s * 0.14, tilt, lit(y, hexa(0x2a2018, fade)));
    }
}

/// Paper streamers snaking down over the carnival.
#[allow(clippy::too_many_arguments)]
fn streamers(c: &mut Ctx, seed: u64, count: u64, cols: &[u32], top: f32, k: f32, t: f32, lit: Lit) {
    const LINKS: usize = 10;
    let span = Y1 - Y0;
    for i in 0..count {
        let r = |j: u64| hash01(seed * 89 + i * 8 + j);
        let head = Y0 + (r(0) * span + t * (26.0 + 16.0 * r(1))).rem_euclid(span);
        let x0 = 80.0 + r(2) * (REGION_W - 160.0) + (t * 0.3 + r(3) * 6.0).sin() * 30.0;
        let col = hexa(cols[(r(4) * cols.len() as f32) as usize % cols.len()], 0.95);
        let wave = |j: usize| x0 + ((t * 2.4 + j as f32 * 0.75 + r(5) * TAU).sin()) * (5.0 + j as f32 * 0.9);
        for j in 0..LINKS {
            let (ya, yb) = (head - j as f32 * 8.0, head - (j + 1) as f32 * 8.0);
            let fade = band(ya) * smooth((ya - Y0) / 70.0) * smooth((Y1 - ya) / 70.0) * (1.0 - j as f32 / LINKS as f32 * 0.5);
            if fade < 0.02 {
                continue;
            }
            let (xa, xb) = (wave(j), wave(j + 1));
            let (dx, dy) = (xb - xa, yb - ya);
            let len = (dx * dx + dy * dy).sqrt();
            c.g.rrect_rot((xa + xb) * 0.5 * k, top + (ya + yb) * 0.5 * k, (len + 1.5) * k, (2.6 * k).max(1.4), 1.0 * k, dy.atan2(dx), lit(ya, alpha(col, col.a * fade)));
        }
    }
}

/// Frost glinting on the snow under the lamps and the moon.
fn frost(c: &mut Ctx, seed: u64, count: u64, top: f32, k: f32, t: f32, lit: Lit) {
    let h = c.g.h;
    for i in 0..count {
        let r = |j: u64| hash01(seed * 97 + i * 8 + j);
        let (x, y) = (40.0 + r(0) * (REGION_W - 80.0), Y0 + r(1) * (Y1 - Y0));
        let sy = top + y * k;
        if sy < -10.0 || sy > h + 10.0 {
            continue;
        }
        let a = ((t * (0.5 + 1.2 * r(2)) + r(3) * TAU).sin().max(0.0)).powf(14.0) * band(y);
        if a < 0.03 {
            continue;
        }
        let col = lit(y, hexa(0xeaf2ff, a));
        let len = (5.0 + 4.0 * r(4)) * k.max(0.8);
        let sx = x * k;
        c.g.glow(sx, sy, len * 2.4, alpha(col, col.a * 0.4));
        c.g.rrect_rot(sx, sy, len, 1.2, 0.6, 0.0, col);
        c.g.rrect_rot(sx, sy, len, 1.2, 0.6, TAU * 0.25, col);
    }
}

/// Banks of mist sliding along a valley floor.
#[allow(clippy::too_many_arguments)]
fn mist(c: &mut Ctx, seed: u64, count: u64, col: u32, a: f32, top: f32, k: f32, t: f32, lit: Lit) {
    for i in 0..count {
        let r = |j: u64| hash01(seed * 101 + i * 8 + j);
        let (mw, mh) = (620.0 + 380.0 * r(0), 110.0 + 70.0 * r(1));
        let run = REGION_W + mw * 2.0;
        let dir = if r(2) < 0.5 { 1.0 } else { -1.0 };
        let x = (r(3) * run + dir * t * (7.0 + 7.0 * r(4))).rem_euclid(run) - mw;
        let y = Y0 + 120.0 + r(5) * (Y1 - Y0 - 240.0);
        let breath = 0.7 + 0.3 * (t * 0.17 + r(6) * TAU).sin();
        c.g.soft_rect((x - mw * 0.5) * k, top + (y - mh * 0.5) * k, mw * k, mh * k, mh * 0.5 * k, mh * 0.55 * k, lit(y, hexa(col, a * breath * band(y))));
    }
}

/// Where the photographers stand along the opera's red carpet: beside the upper path.
fn press() -> &'static [(f32, f32)] {
    static AT: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    AT.get_or_init(|| {
        (0..16u64)
            .map(|j| {
                let u = 0.5 + 0.44 * hash01(j * 5 + 1);
                let (a, b) = (map::point(8, u), map::point(8, u + 0.01));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let l = (dx * dx + dy * dy).sqrt().max(1e-3);
                let off = if j % 2 == 0 { 1.0 } else { -1.0 } * (62.0 + 46.0 * hash01(j * 5 + 2));
                (a.0 - dy / l * off, a.1 + dx / l * off)
            })
            .collect()
    })
}

/// The opening night: searchlights sweeping from beside the opera house, and the press's
/// flashes popping along the carpet.
fn premiere(c: &mut Ctx, top: f32, k: f32, t: f32, lit: Lit) {
    let (ax, ay, aw, ah) = map::venue_area(8);
    for (i, fx) in [0.06f32, 0.94].into_iter().enumerate() {
        let (ox, oy) = (ax + aw * fx, ay + ah * 0.62);
        let a = -TAU * 0.25 + (t * (0.33 + 0.09 * i as f32) + i as f32 * 2.4).sin() * 0.62 + if i == 0 { -0.2 } else { 0.2 };
        let (dx, dy) = (a.cos(), a.sin());
        let len = 640.0;
        let (ex, ey) = (ox + dx * len, oy + dy * len);
        let (nx, ny) = (-dy, dx);
        let beam = lit(oy, hexa(0xeef2ff, 1.0));
        let (near_a, far_a) = (alpha(beam, 0.26), alpha(beam, 0.0));
        let p = |x: f32, y: f32| (x * k, top + y * k);
        c.g.quad([p(ox - nx * 5.0, oy - ny * 5.0), p(ox + nx * 5.0, oy + ny * 5.0), p(ex + nx * 58.0, ey + ny * 58.0), p(ex - nx * 58.0, ey - ny * 58.0)], [near_a, near_a, far_a, far_a]);
        c.g.glow(ox * k, top + oy * k, 46.0 * k, alpha(beam, 0.5));
        c.g.circle(ox * k, top + oy * k, (4.0 * k).max(2.0), lit(oy, hexa(0xffffff, 0.95)));
    }
    for (j, &(x, y)) in press().iter().enumerate() {
        let period = 2.6 + 5.0 * hash01(j as u64 * 13 + 3);
        let age = (t + hash01(j as u64 * 13 + 4) * period).rem_euclid(period);
        if age > 0.2 {
            continue;
        }
        let a = (1.0 - age / 0.2).powi(2) * band(y);
        let col = lit(y, hexa(0xffffff, a));
        let (sx, sy) = (x * k, top + (y - 22.0) * k);
        c.g.glow(sx, sy, 70.0 * k, alpha(col, col.a * 0.55));
        c.g.rrect_rot(sx, sy, 22.0 * k, 1.6, 0.8, 0.0, col);
        c.g.rrect_rot(sx, sy, 22.0 * k, 1.6, 0.8, TAU * 0.25, col);
    }
}

/// Fireworks over the royal palace: a rocket climbs, bursts and its sparks fall away.
fn fireworks(c: &mut Ctx, top: f32, k: f32, t: f32, lit: Lit) {
    const COLS: [u32; 6] = [0xf3dfa2, 0xfff6dc, 0xf0a0a8, 0xa8d8ff, 0xf6c36a, 0xc8b0ff];
    let (ax, _, aw, _) = map::venue_area(9);
    let (period, climb, life) = (1.45f32, 0.55f32, 2.4f32);
    let now = (t / period).floor() as i64;
    for b in (now - 3)..=now {
        if b < 0 {
            continue;
        }
        let age = t - b as f32 * period;
        let seed = b as u64 * 37 + 11;
        let r = |j: u64| hash01(seed + j);
        let (bx, by) = (ax - 60.0 + (aw + 120.0) * r(0), -120.0 + 330.0 * r(1));
        let col = lit(by.max(Y0), hex(COLS[(r(2) * COLS.len() as f32) as usize % COLS.len()]));
        let p = |x: f32, y: f32| (x * k, top + y * k);
        if age < climb {
            // the rocket: a spark climbing with a short tail
            let q = out_cubic(age / climb);
            let (x, y) = (bx + (1.0 - q) * (r(3) - 0.5) * 60.0, by + (1.0 - q) * 360.0);
            let (sx, sy) = p(x, y);
            c.g.glow_rect(sx, sy + 14.0 * k, 3.0 * k, 34.0 * k, 1.5 * k, 0.0, 6.0 * k, alpha(col, 0.5 * (1.0 - q * 0.6)));
            c.g.circle(sx, sy, (1.8 * k).max(1.2), alpha(col, 0.95));
            continue;
        }
        let age = age - climb;
        if age > life {
            continue;
        }
        let spread = out_cubic(age / life);
        let fade = 1.0 - smooth((age - life * 0.5) / (life * 0.5));
        let (cx, cy) = p(bx, by);
        if age < 0.14 {
            c.g.glow(cx, cy, 300.0 * k, alpha(col, 0.42 * (1.0 - age / 0.14)));
        }
        let size = 110.0 + 70.0 * r(4);
        let sparks = 30u64;
        for s in 0..sparks {
            let ang = s as f32 / sparks as f32 * TAU + r(5) * 2.0;
            let reach = size * (0.72 + 0.28 * hash01(seed + 20 + s));
            let (x, y) = (bx + ang.cos() * reach * spread, by + ang.sin() * reach * spread + age * age * 34.0);
            let (sx, sy) = p(x, y);
            let tw = 0.7 + 0.3 * (t * 22.0 + s as f32 * 1.7).sin();
            c.g.circle(sx, sy, (2.4 * k).max(1.4), alpha(col, 0.98 * fade * tw));
            c.g.glow(sx, sy, 24.0 * k, alpha(col, 0.5 * fade));
            // the trail back toward the burst
            let (tx, ty) = p(bx + ang.cos() * reach * spread * 0.86, by + ang.sin() * reach * spread * 0.86 + age * age * 28.0);
            c.g.circle(tx, ty, (1.3 * k).max(1.0), alpha(col, 0.4 * fade));
        }
    }
}

const WARM: &[u32] = &[0xfff2c8, 0xffe6a8, 0xfff8e0];
const COOL: &[u32] = &[0xf2f8ff, 0xe4f0ff];
const AUTUMN: &[u32] = &[0xd9a23a, 0xc8662a, 0xa8402a, 0xe0c060, 0x8a9a3a];
const CARNIVAL: &[u32] = &[0xf2c230, 0xe0437a, 0x2fa8a0, 0xf4ece0, 0x3a78d8, 0xf07a2a, 0x7ac84a];
const LILAC: &[u32] = &[0xb79ae0, 0x9a7fd0, 0xd0b8f0, 0x8468c0];
const LANTERN: &[u32] = &[0xffc470, 0xffb050, 0xffd890];
const SNOW: &[u32] = &[0xf4f6ff, 0xe6ecfa];
const GOLD: &[u32] = &[0xffe08a, 0xf6c36a, 0xfff0c0];

/// What the air carries over region `n`, on the map: `t` is the page's clock and `lit` the
/// light at a height of the region. `still` keeps only what does not move.
pub fn over(c: &mut Ctx, n: usize, top: f32, k: f32, t: f32, still: bool, lit: Lit) {
    let field = |seed: u64, count: u64, shape: Shape, cols: &'static [u32]| Drift { seed, count, area: FULL, vx: 0.0, vy: 0.0, wobble: 0.0, size: (1.0, 2.0), cols, alpha: 1.0, shape, near: false };
    let clock = if still { 0.0 } else { t };
    match n {
        0 => shafts(c, 11, top, k, clock, 0xfff0c8, 0.10, 0.42, lit),
        1 => shafts(c, 12, top, k, clock, 0xf2f8ff, 0.07, 0.36, lit),
        2 => shafts(c, 13, top, k, clock, 0xffe2a0, 0.11, -0.5, lit),
        3 => shafts(c, 14, top, k, clock, 0xffc8a0, 0.09, -0.62, lit),
        _ => {}
    }
    if still {
        return;
    }
    match n {
        0 => drift(c, &Drift { vx: 6.0, vy: -9.0, wobble: 18.0, size: (1.2, 2.4), alpha: 0.8, ..field(100, 46, Shape::Mote, WARM) }, top, k, t, lit),
        1 => {
            drift(c, &Drift { vx: 9.0, vy: -5.0, wobble: 14.0, size: (1.1, 2.0), alpha: 0.55, ..field(110, 26, Shape::Mote, COOL) }, top, k, t, lit);
            wheel(c, 21, 4, (700.0, 1020.0), (300.0, 110.0), top, k, t, lit);
            wheel(c, 22, 2, (1300.0, 560.0), (200.0, 80.0), top, k, t, lit);
        }
        2 => {
            drift(c, &Drift { vx: 5.0, vy: -6.0, wobble: 20.0, size: (1.1, 2.2), alpha: 0.7, ..field(120, 30, Shape::Mote, WARM) }, top, k, t, lit);
            drift(c, &Drift { vx: 24.0, vy: 34.0, wobble: 30.0, size: (3.0, 5.0), alpha: 0.95, ..field(121, 34, Shape::Leaf, AUTUMN) }, top, k, t, lit);
            butterflies(c, 23, 8, &[0xfff6e0, 0xf6d24a, 0xf0903a, 0xffffff], top, k, t, lit);
        }
        3 => {
            drift(c, &Drift { vx: 10.0, vy: 46.0, wobble: 26.0, size: (2.6, 4.2), alpha: 0.95, ..field(130, 110, Shape::Confetti, CARNIVAL) }, top, k, t, lit);
            streamers(c, 24, 7, CARNIVAL, top, k, t, lit);
        }
        4 => drift(c, &Drift { vx: 16.0, vy: 26.0, wobble: 34.0, size: (2.2, 3.6), alpha: 0.9, ..field(140, 56, Shape::Petal, LILAC) }, top, k, t, lit),
        5 => {
            drift(c, &Drift { vx: 5.0, vy: -15.0, wobble: 16.0, size: (3.0, 4.2), alpha: 0.95, ..field(150, 12, Shape::Lantern, LANTERN) }, top, k, t, lit);
            drift(c, &Drift { vx: 3.0, vy: -3.0, wobble: 12.0, size: (1.0, 1.9), alpha: 0.5, ..field(151, 30, Shape::Mote, COOL) }, top, k, t, lit);
        }
        6 => frost(c, 25, 70, top, k, t, lit),
        7 => mist(c, 26, 6, 0xa8b8e0, 0.17, top, k, t, lit),
        8 => {
            premiere(c, top, k, t, lit);
            let (ax, ay, aw, ah) = map::venue_area(8);
            drift(c, &Drift { area: [ax - 40.0, ay + ah * 0.3, ax + aw + 40.0, ay + ah + 160.0], vx: 3.0, vy: -8.0, wobble: 14.0, size: (1.1, 2.0), alpha: 0.75, ..field(180, 34, Shape::Mote, GOLD) }, top, k, t, lit);
        }
        9 => {
            fireworks(c, top, k, t, lit);
            drift(c, &Drift { vx: 4.0, vy: -18.0, wobble: 16.0, size: (1.1, 2.2), alpha: 0.8, ..field(190, 44, Shape::Mote, GOLD) }, top, k, t, lit);
        }
        _ => {}
    }
}

/// Whether region `n` (its top at screen height `top`) has anything of its near layer on
/// screen: nearer than the map, the layer reaches the view sooner and leaves it sooner.
pub fn near_in_view(c: &Ctx, top: f32, k: f32) -> bool {
    let h = c.g.h;
    let at = |y: f32| h * 0.5 + (top + y * k - h * 0.5) * NEAR;
    at(Y0) < h + 40.0 && at(Y1) > -40.0
}

/// What passes in front of region `n`, out of focus: the same weather, nearer the eye.
pub fn near(c: &mut Ctx, n: usize, top: f32, k: f32, t: f32, lit: Lit) {
    let field = |seed: u64, count: u64, shape: Shape, cols: &'static [u32]| Drift { seed, count, area: FULL, vx: 0.0, vy: 0.0, wobble: 0.0, size: (6.0, 10.0), cols, alpha: 1.0, shape, near: true };
    let d = match n {
        0 => Drift { vx: 9.0, vy: -12.0, wobble: 24.0, size: (5.0, 9.0), alpha: 0.5, ..field(200, 12, Shape::Mote, WARM) },
        1 => Drift { vx: 12.0, vy: -8.0, wobble: 20.0, size: (5.0, 8.0), alpha: 0.4, ..field(210, 9, Shape::Mote, COOL) },
        2 => Drift { vx: 40.0, vy: 56.0, wobble: 44.0, size: (9.0, 14.0), alpha: 0.75, ..field(220, 9, Shape::Leaf, AUTUMN) },
        3 => Drift { vx: 18.0, vy: 78.0, wobble: 40.0, size: (8.0, 12.0), alpha: 0.8, ..field(230, 18, Shape::Confetti, CARNIVAL) },
        4 => Drift { vx: 28.0, vy: 44.0, wobble: 50.0, size: (7.0, 11.0), alpha: 0.7, ..field(240, 12, Shape::Petal, LILAC) },
        5 => Drift { vx: 8.0, vy: -22.0, wobble: 22.0, size: (5.0, 7.0), alpha: 0.6, ..field(250, 5, Shape::Lantern, LANTERN) },
        6 => Drift { vx: 26.0, vy: 96.0, wobble: 30.0, size: (5.0, 9.0), alpha: 0.7, ..field(260, 26, Shape::Flake, SNOW) },
        7 => Drift { vx: 6.0, vy: -6.0, wobble: 30.0, size: (4.0, 6.0), alpha: 0.5, ..field(270, 8, Shape::Mote, &[0xe9ff9a, 0xd8f27a]) },
        8 => Drift { vx: 5.0, vy: -12.0, wobble: 22.0, size: (4.0, 7.0), alpha: 0.5, ..field(280, 10, Shape::Mote, GOLD) },
        _ => Drift { vx: 6.0, vy: -24.0, wobble: 24.0, size: (4.0, 7.0), alpha: 0.6, ..field(290, 12, Shape::Mote, GOLD) },
    };
    drift(c, &d, top, k, t, lit);
}
