//! The energy of the Journey's road: light running along the walked trail into the stop where
//! the player stands, the beacon that marks that stop, the glints on what was won, the pulse
//! of the ground under the player's pin and the title a venue takes as it comes into view.
//! Everything here is drawn in screen units, over the map.

use std::f32::consts::TAU;

use macroquad::prelude::*;

use crate::app::Ctx;
use crate::gfx::*;
use crate::ui::anim::*;

const GOLD: u32 = 0xffe7a0;
const PALE: u32 = 0xfff6dc;

/// How brightly the light running up the walked trail passes route position `u` at time `t`:
/// a sharp head with a tail behind it, one every 0.9 of a venue.
pub fn wave(u: f32, t: f32) -> f32 {
    ((u - t * 0.32).rem_euclid(0.9) / 0.9).powi(7)
}

/// The road ahead beckons: a faint ripple leaving the player's stop, `d` further up the route.
pub fn beckon(d: f32, t: f32) -> f32 {
    let ph = (d * 2.4 - t * 0.55).rem_euclid(1.0);
    (1.0 - ph).powi(5) * (1.0 - smooth(d / 0.9))
}

/// A four-pointed glint of size `s`, as on polished metal.
pub fn glint(c: &mut Ctx, x: f32, y: f32, s: f32, rot: f32, col: Color) {
    c.g.glow(x, y, s * 1.5, alpha(col, col.a * 0.45));
    c.g.rrect_rot(x, y, s * 2.0, (s * 0.16).max(1.2), s * 0.08, rot, col);
    c.g.rrect_rot(x, y, s * 2.0, (s * 0.16).max(1.2), s * 0.08, rot + TAU * 0.25, col);
    c.g.circle(x, y, (s * 0.2).max(1.0), col);
}

/// A glint that shows now and then (`seed` sets when): grows, turns a little and goes.
pub fn twinkle(c: &mut Ctx, x: f32, y: f32, s: f32, t: f32, seed: u64, every: (f32, f32)) {
    let period = lerp(every.0, every.1, hash01(seed * 7 + 1));
    let age = (t + hash01(seed * 7 + 2) * period).rem_euclid(period);
    if age > 0.7 {
        return;
    }
    let p = age / 0.7;
    let swell = (p * TAU * 0.5).sin();
    glint(c, x, y, s * (0.4 + 0.6 * swell), p * 0.6, hexa(PALE, swell));
}

/// A spark of light that runs up the trail into the player's stop: `at` gives the screen
/// point a fraction of the way (0 to 1) along its run. Returns how brightly it has just
/// landed (the stop flares with it).
pub fn comet(c: &mut Ctx, t: f32, at: &dyn Fn(f32) -> (f32, f32)) -> f32 {
    const PERIOD: f32 = 3.4;
    const RUN: f32 = 1.5;
    let age = t.rem_euclid(PERIOD);
    if age < RUN {
        let p = in_out_cubic(age / RUN);
        let show = smooth(age / 0.25);
        for j in (0..14).rev() {
            let q = p - j as f32 * 0.016;
            if q < 0.0 {
                continue;
            }
            let (x, y) = at(q);
            let f = 1.0 - j as f32 / 14.0;
            c.g.glow(x, y, 6.0 + 16.0 * f, hexa(GOLD, 0.34 * f * f * show));
            if j < 5 {
                c.g.circle(x, y, 1.2 + 2.4 * f, hexa(PALE, 0.9 * f * show));
            }
        }
        let (x, y) = at(p);
        c.g.glow(x, y, 46.0, hexa(GOLD, 0.4 * show));
        return 0.0;
    }
    (1.0 - (age - RUN) / 0.9).max(0.0).powi(2)
}

/// Behind the stop where the player stands: a warm breath of light, rays turning slowly and
/// rings spreading over the ground. `flare` is the comet's landing.
pub fn beacon(c: &mut Ctx, x: f32, y: f32, r: f32, t: f32, flare: f32, still: bool) {
    let breath = if still { 0.5 } else { 0.5 + 0.5 * (t * 2.6).sin() };
    c.g.glow(x, y, r * 5.0, hexa(GOLD, 0.13 + 0.06 * breath + 0.16 * flare));
    let turn = if still { 0.0 } else { t * 0.22 };
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU + turn;
        let long = i % 2 == 0;
        let len = r * if long { 3.3 } else { 2.5 } * (1.0 + 0.06 * (t * 1.7 + i as f32).sin()) * (1.0 + 0.15 * flare);
        let half = if long { 0.085 } else { 0.06 };
        let col = hexa(GOLD, if long { 0.13 } else { 0.08 } + 0.08 * flare);
        let clear = alpha(col, 0.0);
        let (sx, sy) = (x + a.cos() * r * 0.9, y + a.sin() * r * 0.9);
        c.g.quad([(sx, sy), (sx, sy), (x + (a + half).cos() * len, y + (a + half).sin() * len), (x + (a - half).cos() * len, y + (a - half).sin() * len)], [col, col, clear, clear]);
    }
    if still {
        return;
    }
    for i in 0..2 {
        let p = (t / 2.4 + i as f32 * 0.5).fract();
        let rad = r + 6.0 + p * r * 1.9;
        c.g.ring(x, y, rad, 2.2 * (1.0 - p) + 0.6, hexa(GOLD, 0.5 * (1.0 - p).powi(2)));
    }
    if flare > 0.0 {
        let p = 1.0 - flare.sqrt();
        c.g.ring(x, y, r + 4.0 + p * r * 2.6, 3.0 * (1.0 - p) + 0.6, hexa(PALE, 0.7 * (1.0 - p)));
    }
}

/// In front of the player's stop: sparks circling the medallion and a highlight running
/// round its rim.
pub fn orbit(c: &mut Ctx, x: f32, y: f32, r: f32, t: f32) {
    for i in 0..6 {
        let a = t * 1.15 + i as f32 / 6.0 * TAU;
        let rad = r + 10.0 + 3.0 * (t * 2.1 + i as f32 * 1.9).sin();
        let (sx, sy) = (x + a.cos() * rad, y + a.sin() * rad);
        let tw = 0.6 + 0.4 * (t * 5.0 + i as f32 * 2.3).sin();
        c.g.glow(sx, sy, 13.0, hexa(GOLD, 0.5 * tw));
        c.g.circle(sx, sy, 2.1, hexa(PALE, 0.95 * tw));
        // a short tail behind each
        for j in 1..4 {
            let b = a - j as f32 * 0.09;
            c.g.circle(x + b.cos() * rad, y + b.sin() * rad, 1.6 - j as f32 * 0.3, hexa(GOLD, 0.4 * tw * (1.0 - j as f32 / 4.0)));
        }
    }
    rim(c, x, y, r + 2.0, t * 0.9, 0.55);
}

/// A highlight on a medallion's brass rim, at angle `a`.
pub fn rim(c: &mut Ctx, x: f32, y: f32, r: f32, a: f32, strength: f32) {
    c.g.arc(x, y, r, 2.6, a - 0.5, a + 0.5, hexa(PALE, 0.55 * strength));
    c.g.arc(x, y, r, 2.6, a - 0.18, a + 0.18, hexa(0xffffff, 0.8 * strength));
    c.g.glow(x + a.cos() * r, y + a.sin() * r, 12.0, hexa(GOLD, 0.4 * strength));
}

/// The halo behind a stop won with all three stars: it breathes.
pub fn halo(c: &mut Ctx, x: f32, y: f32, r: f32, t: f32, seed: u64) {
    let ph = hash01(seed * 3 + 5) * TAU;
    c.g.glow(x, y, r * 3.0, hexa(GOLD, 0.11 + 0.05 * (t * 1.3 + ph).sin()));
}

/// A highlight circling the rim of a stop won with all three stars, now and then.
pub fn sweep(c: &mut Ctx, x: f32, y: f32, r: f32, t: f32, seed: u64) {
    let period = 6.0 + 4.0 * hash01(seed * 3 + 6);
    let age = (t + hash01(seed * 3 + 7) * period).rem_euclid(period);
    if age < 1.6 {
        let p = age / 1.6;
        rim(c, x, y, r + 2.0, -TAU * 0.35 + in_out_cubic(p) * TAU, (p * TAU * 0.5).sin());
    }
}

/// A gleam crossing the Play chip, and a soft light behind it.
pub fn chip(c: &mut Ctx, r: Rect, t: f32) {
    let age = t.rem_euclid(2.8);
    if age > 0.9 {
        return;
    }
    let p = age / 0.9;
    c.g.push_clip(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0);
    let x = r.x - 30.0 + (r.w + 60.0) * p;
    c.g.glow_rect(x, r.y + r.h * 0.5, 16.0, r.h * 2.0, 8.0, 0.38, 14.0, hexa(0xffffff, 0.30));
    c.g.pop_clip();
}

/// The ground under the player's pin: rings of light spreading from where it stands.
pub fn footing(c: &mut Ctx, x: f32, y: f32, t: f32) {
    c.g.glow(x, y, 46.0, hexa(GOLD, 0.16 + 0.05 * (t * 1.8).sin()));
    for i in 0..2 {
        let p = (t / 2.2 + i as f32 * 0.5).fract();
        let rx = 14.0 + 50.0 * out_cubic(p);
        c.g.oval(x, y, rx, rx * 0.34, 2.0 * (1.0 - p) + 0.5, hexa(GOLD, 0.6 * (1.0 - p).powi(2)));
    }
}

/// Gold dust left behind the pin as it walks: `at` gives the screen point `back` behind it
/// (0 is where it stands, 1 the far end of the dust).
pub fn dust(c: &mut Ctx, t: f32, at: &dyn Fn(f32) -> (f32, f32)) {
    for j in 0..14u64 {
        let f = (j as f32 + (t * 9.0).fract()) / 14.0;
        let (x, y) = at(f);
        let jx = (hash01(j * 5 + (t * 9.0) as u64) - 0.5) * 22.0;
        let jy = (hash01(j * 5 + 3 + (t * 9.0) as u64) - 0.5) * 12.0 - f * 10.0;
        let a = (1.0 - f).powi(2);
        c.g.glow(x + jx, y + jy, 10.0, hexa(GOLD, 0.35 * a));
        c.g.circle(x + jx, y + jy, 1.0 + 1.6 * (1.0 - f), hexa(PALE, 0.8 * a));
    }
}

/// The title a venue takes as it comes into view: its number, its name between two fine
/// rules and its place, `age` seconds after the view settled on it. Centred on `(x, y)`.
#[allow(clippy::too_many_arguments)]
pub fn title(c: &mut Ctx, x: f32, y: f32, kicker: &str, name: &str, place: &str, age: f32, still: bool) {
    const HOLD: f32 = 2.6;
    if !(0.0..HOLD + 0.8).contains(&age) {
        return;
    }
    let show = smooth(age / 0.5) * (1.0 - smooth((age - HOLD) / 0.8));
    let slide = if still { 0.0 } else { (1.0 - out_cubic((age / 0.7).min(1.0))) * 14.0 };
    let o = TextOpts::title(40.0).color(BRASS_HI);
    let tw = c.g.measure_o(name, &o);
    c.g.push_alpha(show);
    c.g.soft_rect(x - tw * 0.5 - 150.0, y - 52.0, tw + 300.0, 112.0, 56.0, 60.0, hexa(0x06040a, 0.55));
    c.g.text(kicker, x, y - 34.0 - slide * 0.5, TextOpts::caps(12.0, BRASS).track(0.22));
    c.g.text(name, x, y + slide, o);
    // the rules open outward from the name
    let open = if still { 1.0 } else { out_cubic(((age - 0.15) / 0.8).clamp(0.0, 1.0)) };
    for side in [-1.0f32, 1.0] {
        let x0 = x + side * (tw * 0.5 + 18.0);
        let len = 96.0 * open;
        let (near, far) = (alpha(BRASS_HI, 0.8), alpha(BRASS_HI, 0.0));
        let (a, b) = if side < 0.0 { (far, near) } else { (near, far) };
        c.g.rrect(x0.min(x0 + side * len), y + slide, len, 1.4, 0.0, Fill::h(a, b));
        c.g.rrect_rot(x0, y + slide + 0.7, 5.0, 5.0, 0.8, TAU * 0.125, alpha(BRASS_HI, 0.9 * open));
    }
    c.g.text(place, x, y + 36.0 + slide * 1.4, TextOpts::body(17.0, TEXT).style(Style::Italic).center());
    c.g.pop();
}

/// A shooting star crossing a band of sky `h` high from the top of the view, now and then.
pub fn shooting_stars(c: &mut Ctx, t: f32, h: f32) {
    if h < 120.0 {
        return;
    }
    const PERIOD: f32 = 3.7;
    let b = (t / PERIOD).floor();
    let age = t - b * PERIOD;
    let seed = b as u64 * 53 + 17;
    let life = 0.55 + 0.35 * hash01(seed);
    if age > life || hash01(seed + 1) < 0.25 {
        return;
    }
    let w = c.g.w;
    let dir = if hash01(seed + 2) < 0.5 { 1.0 } else { -1.0 };
    let (x0, y0) = ((0.15 + 0.7 * hash01(seed + 3)) * w, (0.08 + 0.6 * hash01(seed + 4)) * h);
    let ang = 0.32 + 0.3 * hash01(seed + 5);
    let reach = (360.0 + 260.0 * hash01(seed + 6)) * (w / 1600.0);
    let p = out_cubic(age / life);
    let (dx, dy) = (dir * ang.cos(), ang.sin());
    let (hx, hy) = (x0 + dx * reach * p, y0 + dy * reach * p);
    let tail = reach * 0.34 * (1.0 - p * 0.5);
    let fade = (1.0 - age / life).powf(0.7) * smooth(age / 0.08);
    let (nx, ny) = (-dy, dx);
    let (head, clear) = (hexa(PALE, 0.9 * fade), hexa(PALE, 0.0));
    c.g.quad([(hx + nx * 1.4, hy + ny * 1.4), (hx - nx * 1.4, hy - ny * 1.4), (hx - dx * tail, hy - dy * tail), (hx - dx * tail, hy - dy * tail)], [head, head, clear, clear]);
    c.g.glow(hx, hy, 22.0, hexa(PALE, 0.6 * fade));
    c.g.circle(hx, hy, 1.8, hexa(0xffffff, fade));
}
