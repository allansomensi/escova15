//! The living Journey map: what moves in each venue over its still art. The art records what
//! can move ([`Life`]): trees, flags, cloth, water, boats, chimneys, lights, lanes. Here they
//! come alive: displaced pieces of the region's own texture for what sways, waves and
//! ripples ([`Gfx::warp`]), and small drawn things for the rest: smoke, glints on the water,
//! flickering lamps, windows lighting up and going dark, fountains playing, fish rising,
//! boats sailing by, people strolling up and down the path and the night express on its
//! line.

use escova_art::journey::{self as map, Life, OVERLAP, REGION_H, REGION_W};
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::gfx::*;
use crate::ui::anim::*;

const N: usize = 10;
/// People on each venue's path.
const WALKERS: [usize; N] = [7, 5, 4, 8, 7, 6, 4, 0, 7, 5];
/// How much the lamps show in each venue's hour (none in the morning light).
const DUSK: [f32; N] = [0.0, 0.25, 0.4, 0.8, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
/// The venue whose path is a railway.
const EXPRESS: usize = 7;
/// Samples of each region's path.
const PATH_STEPS: usize = 240;

/// A sailing lane over open water: its height and its two ends.
#[derive(Clone, Copy)]
struct Lane {
    y: f32,
    x0: f32,
    x1: f32,
}

/// What each region's art says moves, digested once it is known.
#[derive(Default)]
struct Region {
    ready: bool,
    lanes: Vec<Lane>,
    /// Where the glints on the water may shine (water boxes less the boats in them).
    glints: Vec<(f32, f32)>,
}

/// The light at a height of a region: `lit(y, colour)`.
pub type Lit<'a> = &'a dyn Fn(f32, Color) -> Color;

pub struct Alive {
    /// Each region's path, sampled evenly by arc length, and its length.
    paths: Vec<(Vec<(f32, f32)>, f32)>,
    regions: std::cell::RefCell<Vec<Region>>,
}

fn length(p: &[(f32, f32)]) -> f32 {
    p.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum()
}

/// Point and unit direction at fraction `u` (0..1) of an evenly sampled polyline.
fn along(p: &[(f32, f32)], u: f32) -> ((f32, f32), (f32, f32)) {
    let last = p.len() - 1;
    let f = u.clamp(0.0, 1.0) * last as f32;
    let i = (f as usize).min(last - 1);
    let k = f - i as f32;
    let (a, b) = (p[i], p[i + 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-4);
    ((a.0 + dx * k, a.1 + dy * k), (dx / l, dy / l))
}

fn phase_of(x: f32, y: f32) -> f32 {
    hash01((x * 7.0) as u64 ^ ((y * 13.0) as u64) << 20)
}

/// Is region height `y` clear of the faded bands, where the neighbours crossfade?
fn inland(y: f32) -> f32 {
    smooth((y - OVERLAP - 30.0) / 60.0) * smooth((REGION_H - OVERLAP - 10.0 - y) / 60.0)
}

impl Alive {
    pub fn new() -> Alive {
        let paths = (0..N as u8)
            .map(|n| {
                let p: Vec<(f32, f32)> = (0..=PATH_STEPS).map(|i| map::point(n, i as f32 / PATH_STEPS as f32)).collect();
                let l = length(&p);
                (p, l)
            })
            .collect();
        Alive { paths, regions: std::cell::RefCell::new((0..N).map(|_| Region::default()).collect()) }
    }

    /// Digests what region `n`'s art recorded, once it is known.
    fn region(&self, n: usize) -> Option<std::cell::Ref<'_, Region>> {
        if !self.regions.borrow()[n].ready {
            let life = map::life(n as u8)?;
            let mut r = Region { ready: true, ..Default::default() };
            let floats: Vec<[f32; 4]> = life.iter().filter_map(|l| if let Life::Float { b } = l { Some(*b) } else { None }).collect();
            let path = &self.paths[n].0;
            let off_path = |x: f32, y: f32, m: f32| path.iter().all(|p| (p.0 - x).powi(2) + (p.1 - y).powi(2) > m * m);
            let clear = |x: f32, y: f32, m: f32| floats.iter().all(|b| x < b[0] - m || x > b[2] + m || y < b[1] - m || y > b[3] + m);
            for (i, l) in life.iter().enumerate() {
                let Life::Water { b } = l else { continue };
                // a few glints per box, away from the boats
                let count = (((b[2] - b[0]) * (b[3] - b[1])) / 5200.0).ceil() as u64;
                for j in 0..count {
                    let s = (n * 1000 + i * 37) as u64 + j * 3;
                    let (x, y) = (b[0] + (b[2] - b[0]) * hash01(s), b[1] + (b[3] - b[1]) * hash01(s + 1));
                    if clear(x, y, 6.0) && off_path(x, y, 100.0) {
                        r.glints.push((x, y));
                    }
                }
                // lanes where the row is long and clear of moored boats and of the path
                // (a boardwalk across a harbour); nobody sails on the palace's canal
                if n == 9 {
                    continue;
                }
                let y = (b[1] + b[3]) * 0.5;
                let free = |x: f32| clear(x, y, 30.0) && off_path(x, y, 130.0);
                let mut run: Option<f32> = None;
                let mut x = b[0] + 40.0;
                while x <= b[2] - 40.0 + 0.1 {
                    match (free(x), run) {
                        (true, None) => run = Some(x),
                        (false, Some(x0)) => {
                            if x - 20.0 - x0 >= 380.0 {
                                r.lanes.push(Lane { y, x0, x1: x - 20.0 });
                            }
                            run = None;
                        }
                        _ => {}
                    }
                    x += 20.0;
                }
                if let Some(x0) = run.filter(|x0| b[2] - 40.0 - x0 >= 380.0) {
                    r.lanes.push(Lane { y, x0, x1: b[2] - 40.0 });
                }
            }
            // keep the two longest lanes, far enough apart
            r.lanes.sort_by(|a, b| (b.x1 - b.x0).total_cmp(&(a.x1 - a.x0)));
            let mut kept: Vec<Lane> = Vec::new();
            for l in r.lanes {
                if kept.len() < 2 && kept.iter().all(|k| (k.y - l.y).abs() > 90.0) {
                    kept.push(l);
                }
            }
            r.lanes = kept;
            self.regions.borrow_mut()[n] = r;
        }
        Some(std::cell::Ref::map(self.regions.borrow(), |v| &v[n]))
    }

    /// The moving pieces of region `n`'s own art (trees, flags, cloth, water, boats), drawn
    /// right over it: its texture `tex` fills the width with its top at screen height `top`,
    /// at `k` screen units per region unit. `light(y)` gives the region's tint and how much
    /// colour is drained at height `y`; nothing moves where the dark of a closed venue lies.
    #[allow(clippy::too_many_arguments)]
    pub fn warps(&self, c: &mut Ctx, n: usize, tex: &Texture2D, top: f32, k: f32, fade: f32, light: &dyn Fn(f32) -> (Color, f32)) {
        let Some(life) = map::life(n as u8) else {
            return;
        };
        let h = c.g.h;
        let (w, hh) = (REGION_W, REGION_H);
        // water first, then what floats on it, then what stands, cloth and flags last
        let order = |l: &Life| match l {
            Life::Water { .. } | Life::Fall { .. } => 0,
            Life::Float { .. } => 1,
            Life::Sway { .. } => 2,
            Life::Hang { .. } => 3,
            _ => 4,
        };
        let mut todo: Vec<&Life> =
            life.iter().filter(|l| matches!(l, Life::Water { .. } | Life::Fall { .. } | Life::Float { .. } | Life::Sway { .. } | Life::Hang { .. } | Life::Flag { .. })).collect();
        todo.sort_by_key(|l| order(l));
        for l in todo {
            let (b, kind, amp) = match l {
                Life::Sway { b, k: s } => (*b, 0u8, 2.4 * s),
                Life::Flag { b, dir } => {
                    let (fw, fh) = (b[2] - b[0], b[3] - b[1]);
                    let bb = if *dir > 0.0 { [b[0], b[1] - fh * 0.6, b[2] + fw * 0.45, b[3] + fh * 0.6] } else { [b[0] - fw * 0.45, b[1] - fh * 0.6, b[2], b[3] + fh * 0.6] };
                    (bb, 1, (fh * 0.16).clamp(1.0, 4.0) * dir.signum())
                }
                Life::Hang { b } => {
                    let fh = b[3] - b[1];
                    ([b[0] - 4.0, b[1], b[2] + 4.0, b[3] + fh * 0.25 + 3.0], 2, (fh * 0.08).clamp(0.6, 1.4))
                }
                Life::Water { b } => (*b, 3, 0.9),
                Life::Fall { b } => (*b, 5, 2.2),
                // a big ship rocks less than a fishing boat
                Life::Float { b } => (*b, 4, (100.0 / (b[3] - b[1]).max(1.0)).clamp(0.35, 1.5)),
                _ => continue,
            };
            let (y0, y1) = (top + b[1] * k, top + b[3] * k);
            if y1 < 0.0 || y0 > h {
                continue;
            }
            let (tint, drain) = light((b[1] + b[3]) * 0.5);
            if drain > 0.02 {
                continue;
            }
            let b = [b[0].max(0.0), b[1].max(0.0), b[2].min(w), b[3].min(hh)];
            if b[2] <= b[0] || b[3] <= b[1] {
                continue;
            }
            let uv = [b[0] / w, b[1] / hh, b[2] / w, b[3] / hh];
            let phase = phase_of(b[0], b[3]);
            c.g.warp(tex, b[0] * k, y0, (b[2] - b[0]) * k, (b[3] - b[1]) * k, uv, kind, amp, phase, alpha(tint, fade));
        }
    }

    /// What is drawn over region `n`: smoke, lights, glints, boats, vehicles and people. `t`
    /// is the page's clock and `day` whether the venue lies in daylight.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Ctx, n: usize, top: f32, k: f32, t: f32, day: bool, lit: Lit) {
        let Some(life) = map::life(n as u8) else {
            return;
        };
        let h = c.g.h;
        let on = |y: f32, m: f32| top + (y + m) * k > 0.0 && top + (y - m) * k < h;
        for (i, l) in life.iter().enumerate() {
            match *l {
                Life::Smoke { x, y, k: s } if on(y - 60.0 * s, 140.0 * s) => smoke(c, x, y, s, top, k, t, day, i as u64, lit),
                Life::Lamp { x, y, r, fire } if on(y, r) && DUSK[n] > 0.0 => lamp(c, x, y, r, fire, DUSK[n], top, k, t, i as u64, lit),
                Life::Window { b, lit: on_art } if on(b[1], 30.0) && DUSK[n] > 0.0 => window(c, b, on_art, top, k, t, (n * 4099 + i) as u64, lit),
                Life::Fountain { x, y, r, top: jet } if on(y, y - jet + 20.0) => fountain(c, x, y, r, jet, top, k, t, (n * 211 + i) as u64, day, lit),
                _ => {}
            }
        }
        let path = &self.paths[n];
        let Some(r) = self.region(n) else { return };
        let (glints, lanes) = (&r.glints, &r.lanes);
        // the light glinting on the water
        let sun = if day { hexa(0xfff6dc, 1.0) } else { hexa(0xdfe8ff, 0.7) };
        for (j, &(x, y)) in glints.iter().enumerate() {
            if !on(y, 10.0) {
                continue;
            }
            let ph = hash01(n as u64 * 7919 + j as u64) * std::f32::consts::TAU;
            let rate = 0.5 + hash01(n as u64 * 31 + j as u64 * 5) * 0.9;
            let a = ((t * rate + ph).sin().max(0.0)).powf(10.0);
            if a < 0.02 {
                continue;
            }
            let col = lit(y, alpha(sun, sun.a * a * 0.85));
            let (sx, sy) = (x * k, top + y * k);
            c.g.glow_rect(sx, sy, 9.0 * k, 1.6 * k, 0.8 * k, 0.0, 1.2 * k, col);
            c.g.glow_rect(sx, sy, 1.4 * k, 5.0 * k, 0.7 * k, 0.0, 1.0 * k, alpha(col, col.a * 0.7));
        }
        // now and then a fish rises: a ring spreads on the water and is gone
        for (j, &(x, y)) in glints.iter().enumerate().filter(|(j, _)| j % 4 == 0) {
            if !on(y, 30.0) {
                continue;
            }
            let period = 9.0 + 8.0 * hash01(n as u64 * 53 + j as u64 * 11);
            let age = (t + hash01(n as u64 * 59 + j as u64 * 13) * period).rem_euclid(period);
            if age > 2.4 {
                continue;
            }
            let p = age / 2.4;
            let foam = if day { hexa(0xf4fbff, 1.0) } else { hexa(0xcfdcf4, 0.8) };
            for (ring, delay) in [(0, 0.0f32), (1, 0.22)] {
                let q = ((p - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                if q <= 0.0 {
                    continue;
                }
                let rx = (4.0 + 22.0 * out_cubic(q)) * k;
                let a = (1.0 - q).powf(1.5) * if ring == 0 { 0.55 } else { 0.35 };
                c.g.oval(x * k, top + y * k, rx, rx * 0.4, (1.4 * k).max(0.8), lit(y, alpha(foam, foam.a * a)));
            }
        }
        // boats sailing across the open water
        for (j, lane) in lanes.iter().enumerate() {
            if on(lane.y, 60.0) {
                sail(c, n, j, lane, top, k, t, lit);
            }
        }
        // the night express runs along the main line, which is the path
        if n == EXPRESS {
            express(c, &path.0, path.1, top, k, t, lit);
        }
        // people strolling up and down the path
        let mut crowd: Vec<(f32, f32, f32, u64)> = Vec::new();
        for j in 0..WALKERS[n] {
            gather(&path.0, path.1, (n * 100 + j) as u64, t, &mut crowd);
        }
        crowd.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (x, y, dir, seed) in crowd {
            if on(y, 40.0) {
                let fade = inland(y);
                if fade > 0.01 {
                    person(c, n, x, y, dir, seed, top, k, t, fade, lit);
                }
            }
        }
    }
}

/// Smoke rising from a chimney, a funnel or a crater, drifting with the breeze.
#[allow(clippy::too_many_arguments)]
fn smoke(c: &mut Ctx, x: f32, y: f32, s: f32, top: f32, k: f32, t: f32, day: bool, seed: u64, lit: Lit) {
    const PUFFS: u64 = 9;
    let period = 7.5 + s * 2.0;
    let base = if day { hexa(0xf2eeea, 0.34) } else { hexa(0xc4cad8, 0.4) };
    for i in 0..PUFFS {
        let a = (t / period + i as f32 / PUFFS as f32 + hash01(seed * 17)).fract();
        let wob = (t * 0.7 + i as f32 * 1.9).sin() * 3.0 * s;
        let px = x + a * a * 70.0 * s + wob * a;
        let py = y - a * 115.0 * s;
        let r = (4.0 + 20.0 * a) * s;
        let op = (1.0 - a).powf(1.4) * smooth(a / 0.12);
        let col = lit(py, alpha(base, base.a * op));
        c.g.soft_rect((px - r) * k, top + (py - r) * k, r * 2.0 * k, r * 2.0 * k, r * k, r * 0.7 * k, col);
    }
}

/// A light that flickers: a gas flame breathes, an open fire dances.
#[allow(clippy::too_many_arguments)]
fn lamp(c: &mut Ctx, x: f32, y: f32, r: f32, fire: bool, dusk: f32, top: f32, k: f32, t: f32, seed: u64, lit: Lit) {
    let ph = hash01(seed * 131) * 40.0;
    // (steady where the scenery keeps still: low graphics, whose glows also go below a
    // brightness, would make a dancing flame's halo blink on and off)
    let f = if c.fx.still() {
        if fire { 0.62 } else { 0.82 }
    } else if fire {
        0.62 + 0.22 * (t * 9.1 + ph).sin() + 0.16 * (t * 15.7 + ph * 1.3).sin()
    } else {
        0.82 + 0.1 * (t * 4.3 + ph).sin() + 0.08 * (t * 11.9 + ph * 0.7).sin()
    };
    let warm = if fire { hexa(0xffa24a, 1.0) } else { hexa(0xffd890, 1.0) };
    let col = lit(y, warm);
    c.g.glow(x * k, top + y * k, r * 1.6 * k, alpha(col, 0.2 * f * dusk));
    c.g.glow(x * k, top + y * k, r * 0.5 * k, alpha(col, 0.22 * f * dusk));
}

/// A window that someone lives behind. Lit in the art, its light breathes like a lamp's and
/// goes out for a while now and then; dark in the art, it lights up for a while.
#[allow(clippy::too_many_arguments)]
fn window(c: &mut Ctx, b: [f32; 4], on_art: bool, top: f32, k: f32, t: f32, seed: u64, lit: Lit) {
    let period = 26.0 + 40.0 * hash01(seed * 7 + 1);
    let u = (t / period + hash01(seed * 7 + 2)).fract();
    // the part of its cycle it spends changed, easing in and out over about a second
    let span = if on_art { 0.22 } else { 0.34 };
    let edge = 1.0 / period;
    let changed = smooth(u / edge) * smooth((span - u) / edge);
    let (x, y, w, h) = (b[0] * k, top + b[1] * k, (b[2] - b[0]) * k, (b[3] - b[1]) * k);
    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
    let my = (b[1] + b[3]) * 0.5;
    let breath = if c.fx.still() { 0.9 } else { 0.8 + 0.2 * (t * (1.1 + hash01(seed * 7 + 3)) + seed as f32).sin() };
    let glow = lit(my, hexa(0xffc870, 1.0));
    if on_art {
        if changed > 0.01 {
            c.g.rrect(x - 0.3, y - 0.3, w + 0.6, h + 0.6, 0.4, lit(my, hexa(0x1d1b28, 0.86 * changed)));
        }
        c.g.glow(cx, cy, w.max(h) * 3.2, alpha(glow, 0.13 * breath * (1.0 - changed)));
    } else if changed > 0.01 {
        c.g.rrect(x, y, w, h, 0.4, lit(my, hexa(0xeeb256, 0.95 * changed)));
        c.g.rrect(x, y + h * 0.45, w, h * 0.55, 0.4, lit(my, hexa(0xffe3a0, 0.9 * changed)));
        c.g.glow(cx, cy, w.max(h) * 3.6, alpha(glow, 0.2 * breath * changed));
    }
}

/// A fountain playing: the jet falling back in drops, rings spreading in the basin and a
/// haze of spray, over the still water of the art.
#[allow(clippy::too_many_arguments)]
fn fountain(c: &mut Ctx, x: f32, y: f32, r: f32, jet: f32, top: f32, k: f32, t: f32, seed: u64, day: bool, lit: Lit) {
    let rise = y - jet;
    let water = if day { hexa(0xf2fbff, 1.0) } else { hexa(0xdcecff, 1.0) };
    let px = |v: f32| v * k;
    let py = |v: f32| top + v * k;
    // rings spreading from where the water falls
    for i in 0..3u64 {
        let q = (t / 2.2 + i as f32 / 3.0 + hash01(seed * 5 + i)).fract();
        let rx = r * (0.18 + 0.78 * q);
        c.g.oval(px(x), py(y), px(rx), px(rx * 0.36), (1.6 * k).max(1.0), lit(y, alpha(water, 0.6 * (1.0 - q).powf(1.4) * smooth(q / 0.1))));
    }
    // the haze around the jet
    c.g.soft_rect(px(x - r * 0.3), py(jet - rise * 0.05), px(r * 0.6), px(rise * 0.75), px(r * 0.3), px(r * 0.3), lit(jet, alpha(water, 0.10 + 0.03 * (t * 1.7 + seed as f32).sin())));
    // the drops: up from the jet's mouth, out and down into the basin
    const DROPS: u64 = 22;
    for i in 0..DROPS {
        let hsh = |j: u64| hash01(seed * 131 + i * 7 + j);
        let life = 1.0 + 0.5 * hsh(0);
        let p = (t / life + hsh(1)).fract();
        let side = (hsh(2) - 0.5) * 2.0;
        let reach = r * 0.62 * side;
        let dx = reach * p;
        // a toss up, then the fall to the water (farther back or nearer in the basin)
        let land = y + (hsh(3) - 0.5) * r * 0.3;
        let dy = jet + (land - jet) * p * p - rise * 0.13 * (4.0 * p * (1.0 - p)) * (0.5 + 0.5 * hsh(4));
        let a = smooth(p / 0.08) * (1.0 - p * 0.35);
        let rad = ((1.3 + 1.0 * hsh(5)) * k).max(0.9);
        let (sx, sy) = (px(x + dx), py(dy));
        c.g.circle(sx, sy, rad, lit(dy, alpha(water, 0.95 * a)));
        if p > 0.9 {
            // the splash where it lands
            let q = (p - 0.9) / 0.1;
            c.g.oval(sx, py(land), px(2.0 + 5.0 * q), px((2.0 + 5.0 * q) * 0.4), (1.0 * k).max(0.7), lit(land, alpha(water, 0.5 * (1.0 - q))));
        }
    }
    // the light caught at the top of the jet
    let spark = lit(jet, if day { hexa(0xffffff, 1.0) } else { hexa(0xfff0cc, 1.0) });
    c.g.glow(px(x), py(jet + rise * 0.08), px(r * 0.9), alpha(spark, 0.12 + 0.05 * (t * 2.3 + seed as f32).sin()));
}

/// A small boat crossing a lane, there and back, with its wake.
#[allow(clippy::too_many_arguments)]
fn sail(c: &mut Ctx, n: usize, j: usize, lane: &Lane, top: f32, k: f32, t: f32, lit: Lit) {
    let speed = 16.0 + 6.0 * hash01((n * 13 + j) as u64);
    let len = lane.x1 - lane.x0;
    let trip = len / speed;
    let rest = 6.0;
    let cycle = (trip + rest) * 2.0;
    let u = (t + hash01((n * 29 + j) as u64) * cycle).rem_euclid(cycle);
    let (leg, at) = if u < trip + rest { (0, u) } else { (1, u - trip - rest) };
    if at > trip {
        return;
    }
    let p = at / trip;
    let dir = if leg == 0 { 1.0 } else { -1.0 };
    let x = if leg == 0 { lane.x0 + len * p } else { lane.x1 - len * p };
    let y = lane.y + (t * 0.9 + j as f32).sin() * 1.2;
    let fade = smooth(p / 0.08) * smooth((1.0 - p) / 0.08);
    let (sx, sy) = (x * k, top + y * k);
    // the wake: two lines spreading behind
    let foam = lit(y, hexa(0xf4fbff, 0.5 * fade));
    for side in [-1.0f32, 1.0] {
        for s in 0..6 {
            let d = 10.0 + s as f32 * 9.0;
            let spread = 2.5 + s as f32 * 2.6;
            let a = 1.0 - s as f32 / 6.0;
            c.g.rrect_rot(sx - dir * d * k, sy + side * spread * k, 7.0 * k, 1.3 * k, 0.6 * k, side * dir * 0.22, alpha(foam, foam.a * a));
        }
    }
    // the hull, the gunwale and a lateen sail
    let hull = lit(y, alpha(hexa([0x2f5e8e, 0xb6402e, 0x2f7a5a][(n + j) % 3], 1.0), fade));
    c.g.soft_rect(sx - 18.0 * k, sy + 1.0 * k, 36.0 * k, 9.0 * k, 4.0 * k, 3.0 * k, lit(y, hexa(0x1c3048, 0.25 * fade)));
    c.g.rrect(sx - 17.0 * k, sy - 4.5 * k, 34.0 * k, 9.0 * k, 4.5 * k, hull);
    c.g.rrect(sx - 14.0 * k, sy - 3.0 * k, 28.0 * k, 6.0 * k, 3.0 * k, lit(y, hexa(0xefe7d4, fade)));
    let mast = (sx + dir * 2.0 * k, sy);
    let sail = lit(y, hexa(0xfff3dc, 0.95 * fade));
    let shade = lit(y, hexa(0xd8c6a4, 0.95 * fade));
    let billow = (t * 1.3 + j as f32).sin() * 1.5 * k;
    c.g.quad(
        [(mast.0 - dir * 12.0 * k, mast.1 - 2.0 * k), (mast.0 + dir * 10.0 * k + billow, mast.1 - 34.0 * k), (mast.0 + dir * 9.0 * k, mast.1 - 1.0 * k), (mast.0 + dir * 9.0 * k, mast.1 - 1.0 * k)],
        [shade, sail, sail, sail],
    );
}

/// The walkers on a path at time `t`: (x, y, heading, seed), keeping to either side of the
/// paving.
fn gather(p: &[(f32, f32)], len: f32, seed: u64, t: f32, out: &mut Vec<(f32, f32, f32, u64)>) {
    if p.len() < 2 || len < 1.0 {
        return;
    }
    let speed = 11.0 + 7.0 * hash01(seed * 3 + 1);
    let dir = if hash01(seed * 3 + 2) < 0.5 { 1.0 } else { -1.0 };
    let u = (hash01(seed * 3 + 3) + dir * t * speed / len).rem_euclid(1.0);
    let side = if hash01(seed * 5 + 4) < 0.5 { -1.0 } else { 1.0 };
    let off = side * (24.0 + 16.0 * hash01(seed * 5 + 5));
    let ((x, y), (dx, dy)) = along(p, u);
    out.push((x - dy * off, y + dx * off, dir, seed));
    // a couple walk side by side now and then
    if hash01(seed * 7 + 6) < 0.3 {
        let off2 = off - side * 16.0;
        out.push((x - dy * off2 + dx * 3.0, y + dx * off2 + dy * 3.0, dir, seed + 7777));
    }
}

/// Clothes of the place and the era, by region: coats and dresses, then hats.
const COATS: [[u32; 5]; N] = [
    [0x3b3a44, 0x5a4636, 0x6e5a40, 0x2f3a52, 0x7a3a30],
    [0x2c3448, 0x3b4a5e, 0x5a4636, 0x283040, 0x6a5a48],
    [0x5a4a36, 0x6e5a40, 0x3e4a32, 0x7a5a3a, 0x4a3a2c],
    [0xe8e0cc, 0xc8a24a, 0x2f5e8e, 0xa33c3c, 0x3a3a46],
    [0x24242c, 0x3a3440, 0x4a3a32, 0x2c3448, 0x5a2e36],
    [0xf0ece0, 0x2c3a5a, 0xc8b48a, 0x3a5a7a, 0x8a3a3a],
    [0x5a2e2e, 0x2e3a4a, 0x4a3a2a, 0x3a4a3a, 0x6a4a30],
    [0x2a2c36, 0x3a3440, 0x4a4036, 0x2c3448, 0x40343a],
    [0x1e1e26, 0x2c2430, 0x3a2e40, 0x24303e, 0x5a2a30],
    [0x1a1820, 0x3a2a40, 0x24303e, 0x4a2a2a, 0x2a2a30],
];
const DRESSES: [[u32; 4]; N] = [
    [0xa33c3c, 0x2f5e8e, 0xc8a24a, 0xe6d6c0],
    [0x2f5e8e, 0xe6d6c0, 0x8a3a3a, 0x4c7a5a],
    [0xc8a24a, 0xe6d6c0, 0x8a5a3a, 0xa33c3c],
    [0xe8c84a, 0xd8467a, 0x2fa08e, 0xf4ece0],
    [0x6a2a4a, 0x2a4a6a, 0xc8b48a, 0x8a2a2a],
    [0xf4ece0, 0xd8a0a0, 0x7ab0d0, 0xe8d08a],
    [0x8a2a2a, 0x2a4a3a, 0x4a3a6a, 0xd8c8b0],
    [0x6a2a3a, 0x2a3a5a, 0x5a5a6a, 0xc8b48a],
    [0x8a1a2a, 0x1a2a4a, 0x2a2a2a, 0xd8c0a0],
    [0x7a1a2a, 0x1a2a5a, 0xd8b84a, 0x2a2a2a],
];
const SKIN: [u32; 4] = [0xe8c0a0, 0xd8a47c, 0xb07a52, 0x7a4e32];

/// Hair colours: dark, brown, chestnut, grey, fair.
const HAIR: [u32; 5] = [0x231914, 0x4a3020, 0x6e4626, 0x8c867c, 0xb89458];

/// A person walking, feet at (x, y) in region units, `dir` > 0 heading down the screen
/// (towards the viewer: the face shows), `dir` < 0 up it (the back of the head shows).
///
/// The map looks down on the street at a slant, so a stride shows as feet that lift and come
/// down a little nearer or farther, and the arms swing from the shoulders against the legs:
/// the arm that comes forward passes in front of the body when the walker comes towards us,
/// behind it when they walk away. The body rides highest as one leg passes the other.
#[allow(clippy::too_many_arguments)]
fn person(c: &mut Ctx, n: usize, x: f32, y: f32, dir: f32, seed: u64, top: f32, k: f32, t: f32, fade: f32, lit: Lit) {
    let h = |i: u64| hash01(seed * 11 + i);
    let woman = h(1) < 0.45;
    let child = h(2) < 0.08;
    let s = if child { 1.15 } else { 1.5 + 0.2 * h(3) } * k;
    let step = t * (5.2 + h(4)) + h(5) * 10.0;
    let swing = step.sin();
    let toward = dir >= 0.0;
    // highest with the legs together, lowest at the full stride
    let bob = (1.0 - swing.abs()) * 0.55 * s;
    // the weight shifts a little onto the leg that carries it
    let fx = x * k + swing * 0.22 * s;
    let fy = top + y * k;
    let col = |hex: u32, a: f32| lit(y, hexa(hex, a * fade));
    let shade = |c: Color, by: f32| Color::new(c.r * (1.0 - by), c.g * (1.0 - by), c.b * (1.0 - by), c.a);
    let coat = col(COATS[n][(h(6) * 5.0) as usize % 5], 1.0);
    let dress = col(DRESSES[n][(h(7) * 4.0) as usize % 4], 1.0);
    let skin = col(SKIN[(h(8) * 4.0) as usize % 4], 1.0);
    let hair = col(HAIR[(h(10) * 5.0) as usize % 5], 1.0);
    let dark = col(0x1e1a1c, 1.0);
    let cloth = if woman { dress } else { coat };
    let sleeve = shade(cloth, 0.16);
    // shadow on the ground
    c.g.soft_rect(x * k - 7.0 * s, fy - 2.0 * s, 14.0 * s, 4.5 * s, 2.2 * s, 2.0 * s, col(0x1a1420, 0.28));
    let hip = fy - 11.6 * s - bob;
    // the line of the shoulders, and where each arm hangs from
    let (half, sh) = if woman { (3.3, hip - 10.0 * s) } else { (3.9, hip - 10.8 * s) };
    // an arm from the shoulder to the hand: `fwd` from -1 (swung back) to 1 (swung forward)
    let arm = |c: &mut Ctx, side: f32, fwd: f32| {
        let (sx, sy) = (fx + side * half * s, sh + 1.5 * s);
        // forward, the hand comes in over the body and, seen from above, a little nearer the
        // viewer when the walker comes towards us (farther when they walk away); back, it
        // trails out to the side
        let near = if toward { 1.0 } else { -1.0 };
        let hx = sx + side * (0.9 - 1.5 * fwd.max(0.0) + 0.5 * (-fwd).max(0.0)) * s;
        let hy = sy + (9.4 - 0.9 * fwd.abs() + 0.8 * near * fwd) * s;
        let (vx, vy) = (hx - sx, hy - sy);
        let len = (vx * vx + vy * vy).sqrt().max(0.01);
        let w = if child { 2.1 } else { 2.4 } * s;
        c.g.rrect_rot(sx + vx * 0.5, sy + vy * 0.5, w, len + w, w * 0.5, (-vx).atan2(vy), sleeve);
        c.g.circle(hx, hy + 0.4 * s, 1.15 * s, skin);
    };
    // the arm that swings forward is on the side of the leg that is behind
    let fwd = |side: f32| -side * swing;
    // the arm farther from the viewer goes behind the body
    let behind = |side: f32| if toward { fwd(side) < 0.0 } else { fwd(side) > 0.0 };
    for side in [-1.0f32, 1.0] {
        if behind(side) {
            arm(c, side, fwd(side));
        }
    }
    // legs: the one swinging through lifts its foot, the one planted stays on the ground
    let foot = |side: f32| {
        let lp = side * swing;
        let near = if toward { 1.0 } else { -1.0 };
        fy - lp.max(0.0) * 1.7 * s + near * lp * 0.5 * s
    };
    if woman {
        // a long skirt swaying, the shoes showing under its hem
        for side in [-1.0f32, 1.0] {
            let fy2 = foot(side);
            c.g.rrect(fx + side * 2.1 * s - 1.5 * s, fy2 - 2.4 * s, 3.0 * s, 2.4 * s, 1.1 * s, dark);
        }
        let sw = swing * 0.7 * s;
        c.g.quad([(fx - 3.4 * s, hip - 2.0 * s), (fx + 3.4 * s, hip - 2.0 * s), (fx + 6.0 * s + sw, fy - 1.5 * s), (fx - 6.0 * s + sw, fy - 1.5 * s)], [dress, dress, shade(dress, 0.12), shade(dress, 0.12)]);
        c.g.rrect(fx - 3.7 * s, sh, 7.4 * s, hip - sh + 0.5 * s, 2.6 * s, dress);
    } else {
        let trousers = col(0x2a2628, 1.0);
        for side in [-1.0f32, 1.0] {
            let fy2 = foot(side);
            let lx = fx + side * 1.9 * s;
            c.g.rrect(lx - 1.45 * s, hip, 2.9 * s, (fy2 - hip - 0.8 * s).max(1.0), 1.2 * s, trousers);
            // the shoe
            c.g.rrect(lx - 1.7 * s, fy2 - 1.6 * s, 3.4 * s, 1.8 * s, 0.9 * s, dark);
        }
        c.g.rrect(fx - 4.5 * s, sh, 9.0 * s, hip - sh + 1.6 * s, 2.8 * s, coat);
        // a coat open at the collar
        c.g.quad([(fx - 1.4 * s, sh), (fx + 1.4 * s, sh), (fx + 0.3 * s, sh + 3.2 * s), (fx - 0.3 * s, sh + 3.2 * s)], [shade(coat, 0.3); 4]);
    }
    for side in [-1.0f32, 1.0] {
        if !behind(side) {
            arm(c, side, fwd(side));
        }
    }
    // the neck and the head: the face towards us, the back of the head going away
    let r = if child { 3.6 } else { 3.3 } * s;
    let hy = sh - 3.4 * s;
    c.g.rrect(fx - 1.1 * s, hy + r * 0.5, 2.2 * s, sh - hy - r * 0.5 + 0.6 * s, 1.0 * s, shade(skin, 0.12));
    if toward {
        c.g.circle(fx, hy - 0.5 * s, r, hair);
        c.g.circle(fx, hy + 0.45 * s, r * 0.86, skin);
    } else {
        c.g.circle(fx, hy, r, hair);
    }
    if woman && h(11) < 0.6 {
        // hair gathered in a bun
        c.g.circle(fx + 0.4 * s, hy - r * 0.95, r * 0.55, hair);
    }
    if child {
        return;
    }
    match (woman, (h(9) * 4.0) as u32) {
        (false, 0) => {
            // bowler
            c.g.rrect(fx - 5.0 * s, hy - 2.6 * s, 10.0 * s, 1.8 * s, 0.9 * s, dark);
            c.g.circle(fx, hy - 3.4 * s, 3.4 * s, dark);
        }
        (false, 1) => {
            // straw boater
            let straw = col(0xe2cf96, 1.0);
            c.g.rrect(fx - 5.4 * s, hy - 3.0 * s, 10.8 * s, 1.8 * s, 0.9 * s, straw);
            c.g.rrect(fx - 3.4 * s, hy - 6.2 * s, 6.8 * s, 3.6 * s, 1.0 * s, straw);
            c.g.rrect(fx - 3.4 * s, hy - 3.8 * s, 6.8 * s, 1.0 * s, 0.4 * s, col(0x2a2a3a, 1.0));
        }
        // a flat cap
        (false, 2) => c.g.rrect(fx - 4.0 * s, hy - 5.0 * s, 8.0 * s, 3.4 * s, 1.7 * s, col(0x4a4a50, 1.0)),
        (true, 0) => {
            // a wide hat with a ribbon
            c.g.rrect(fx - 6.0 * s, hy - 3.0 * s, 12.0 * s, 2.0 * s, 1.0 * s, col(0xe8dcc0, 1.0));
            c.g.circle(fx, hy - 3.6 * s, 2.8 * s, col(0xe8dcc0, 1.0));
            c.g.rrect(fx - 3.0 * s, hy - 3.6 * s, 6.0 * s, 1.1 * s, 0.5 * s, dress);
        }
        (true, 1) => {
            // a parasol, held up in the hand on its side
            let p = col(0xf4ece0, 0.95);
            c.g.rrect(fx + 4.0 * s, hy - 6.0 * s, 0.9 * s, 12.0 * s, 0.4 * s, dark);
            c.g.circle(fx + 4.4 * s, hy - 7.0 * s, 7.5 * s, p);
            c.g.circle(fx + 4.4 * s, hy - 7.0 * s, 4.0 * s, alpha(dress, dress.a * 0.35));
        }
        // bareheaded
        _ => {}
    }
}

/// The night express passing along the main line now and then: a locomotive with its
/// headlamp and smoke, and the carriages with their lit windows.
#[allow(clippy::too_many_arguments)]
fn express(c: &mut Ctx, p: &[(f32, f32)], len: f32, top: f32, k: f32, t: f32, lit: Lit) {
    const CAR: f32 = 112.0;
    const CARS: usize = 6;
    let speed = 95.0;
    let span = len + CAR * CARS as f32;
    let trip = span / speed;
    let cycle = trip + 24.0;
    let u = (t + 9.0).rem_euclid(cycle);
    if u > trip {
        return;
    }
    // it runs down the map from the top edge, the carriages behind the locomotive
    let head = u * speed;
    let h = c.g.h;
    for car in 0..CARS {
        let s = head - car as f32 * (CAR + 8.0) - CAR * 0.5;
        if s < -CAR || s > len + CAR {
            continue;
        }
        let ((x, y), (dx, dy)) = along(p, 1.0 - s / len);
        let (dx, dy) = (-dx, -dy);
        let sy = top + y * k;
        if sy < -150.0 || sy > h + 150.0 {
            continue;
        }
        // the express only runs once its venue is open: in the dark of a closed venue (where
        // `lit` drains 82% of the colour) neither the train nor its lights are seen
        let open = smooth((lit(y, WHITE).a - 0.18) / 0.82);
        let fade = inland(y) * smooth((s + CAR) / CAR) * smooth((len + CAR - s) / CAR) * open;
        if fade < 0.01 {
            continue;
        }
        let rot = dy.atan2(dx);
        let sx = x * k;
        let col = |hex: u32, a: f32| lit(y, hexa(hex, a * fade));
        c.g.soft_rect_rot(sx + 4.0 * k, sy + 8.0 * k, (CAR + 6.0) * k, 62.0 * k, 8.0 * k, rot, 8.0 * k, col(0x000000, 0.35));
        if car == 0 {
            // the locomotive: a dark boiler, the cab behind it, the headlamp's beam ahead
            c.g.rrect_rot(sx, sy, CAR * k, 52.0 * k, 20.0 * k, rot, col(0x15161c, 1.0));
            c.g.rrect_rot(sx, sy, CAR * 0.8 * k, 20.0 * k, 10.0 * k, rot, col(0x2c2e38, 1.0));
            let (bx, by) = (sx + dx * (CAR * 0.5 + 4.0) * k, sy + dy * (CAR * 0.5 + 4.0) * k);
            let (ex, ey) = (bx + dx * 260.0 * k, by + dy * 260.0 * k);
            let (nx, ny) = (-dy * 70.0 * k, dx * 70.0 * k);
            let beam = hexa(0xfff2c8, 1.0);
            c.g.quad([(bx, by), (bx, by), (ex + nx, ey + ny), (ex - nx, ey - ny)], [alpha(beam, 0.28 * fade), alpha(beam, 0.28 * fade), alpha(beam, 0.0), alpha(beam, 0.0)]);
            c.g.glow(bx, by, 40.0 * k, alpha(beam, 0.6 * fade));
            if open > 0.5 {
                smoke(c, x + dx * 30.0, y + dy * 30.0 - 10.0, 1.3, top, k, t, false, 5, lit);
            }
        } else {
            // a carriage: navy and steel, its windows lit warm
            c.g.rrect_rot(sx, sy, CAR * k, 56.0 * k, 8.0 * k, rot, col(0x24345a, 1.0));
            c.g.rrect_rot(sx, sy, (CAR - 10.0) * k, 30.0 * k, 6.0 * k, rot, col(0x8a96a8, 1.0));
            let (nx, ny) = (-dy, dx);
            for side in [-1.0f32, 1.0] {
                for w in 0..6 {
                    let o = (w as f32 - 2.5) * 16.0;
                    let (wx, wy) = (sx + (dx * o + nx * side * 23.0) * k, sy + (dy * o + ny * side * 23.0) * k);
                    c.g.rrect_rot(wx, wy, 10.0 * k, 6.0 * k, 1.5 * k, rot, alpha(hexa(0xffd88a, 1.0), 0.95 * fade));
                    c.g.glow(wx, wy, 16.0 * k, alpha(hexa(0xffc870, 1.0), 0.16 * fade));
                }
            }
        }
    }
}
