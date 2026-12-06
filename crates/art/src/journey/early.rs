//! Journey regions 0 to 4, the lower half of the climb: the Naples corner café at dawn, the
//! Genoa harbour tavern, the vineyard terrace of Serra Gaúcha, the Rio carnival hall at sunset
//! and the Buenos Aires grand hotel at dusk.
//!
//! Every region is assembled by a [`Scene`]: flat ground layers first (terrain, water, the
//! paved path and its landings, cast shadows), then upright objects (buildings, trees, props)
//! sorted by the y of their base so nearer things overlap farther ones, then the light of the
//! hour, and last the faded top and bottom bands. Repetitive textures (paving, roof tiles,
//! vine rows, scattered houses) come from a small deterministic random generator, so the art
//! is identical on every run.

use std::f32::consts::TAU;
use std::fmt::Write;

use super::{bezier, path, point, venue_area, GROUND, OVERLAP, REGION_H, REGION_W, STOP_T};
use crate::doc;
use crate::kit::f;
use crate::leagues::mix;

type P = (f32, f32);

const W: f32 = REGION_W;
const H: f32 = REGION_H;
/// Half width of the paved path, without its edging.
const HW: f32 = 50.0;
/// Radius of the round landing around each stage stop.
const LAND: f32 = 70.0;

pub(super) fn region(n: u8) -> String {
    match n {
        0 => naples(),
        _ => placeholder(n),
    }
}

fn placeholder(n: u8) -> String {
    let body = format!(
        r##"<rect width="{W}" height="{H}" fill="{g}"/><path d="{d}" fill="none" stroke="#8a7458" stroke-width="90"/>"##,
        g = GROUND[n as usize],
        d = super::path_d(n)
    );
    doc(W as u32, H as u32, &body)
}

// ───────────────────────── numbers, randomness, path data ─────────────────────────

/// Compact coordinate: one decimal at most.
fn n(v: f32) -> String {
    let r = (v * 10.0).round();
    if r % 10.0 == 0.0 { format!("{}", (r / 10.0) as i32) } else { format!("{:.1}", r / 10.0) }
}

/// Small deterministic xorshift generator for procedural textures.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform in [0, 1).
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16_777_216.0
    }
    /// Uniform in [a, b).
    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn i(&mut self, k: usize) -> usize {
        (self.next() % k as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.i(v.len())]
    }
    fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn dist(a: P, b: P) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Polyline (or polygon) path data.
fn poly_d(p: &[P], close: bool) -> String {
    let mut d = String::with_capacity(p.len() * 11);
    for (i, q) in p.iter().enumerate() {
        d.push_str(if i == 0 { "M" } else if i == 1 { "L" } else { " " });
        d += &n(q.0);
        d.push(' ');
        d += &n(q.1);
    }
    if close {
        d.push('Z');
    }
    d
}

/// Smooth curve through the points (Catmull-Rom turned into cubic Béziers).
fn smooth_d(p: &[P], close: bool) -> String {
    let k = p.len() as isize;
    let get = |i: isize| if close { p[i.rem_euclid(k) as usize] } else { p[i.clamp(0, k - 1) as usize] };
    let mut d = format!("M{} {}", n(p[0].0), n(p[0].1));
    let segs = if close { k } else { k - 1 };
    for i in 0..segs {
        let (a, b, c, e) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let c1 = (b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0);
        let c2 = (c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0);
        let _ = write!(d, "C{} {} {} {} {} {}", n(c1.0), n(c1.1), n(c2.0), n(c2.1), n(c.0), n(c.1));
    }
    if close {
        d.push('Z');
    }
    d
}

/// Points around an ellipse with random radial wobble (clockwise on screen).
fn blob(rng: &mut Rng, c: P, rx: f32, ry: f32, k: usize, jit: f32) -> Vec<P> {
    (0..k)
        .map(|i| {
            let a = i as f32 / k as f32 * TAU;
            let r = 1.0 + rng.r(-jit, jit);
            (c.0 + rx * r * a.cos(), c.1 + ry * r * a.sin())
        })
        .collect()
}

/// Ellipse as a polygon (clockwise on screen), for unioned shadow paths.
fn ellipse_pts(c: P, rx: f32, ry: f32, k: usize) -> Vec<P> {
    (0..k).map(|i| i as f32 / k as f32 * TAU).map(|a| (c.0 + rx * a.cos(), c.1 + ry * a.sin())).collect()
}

/// Lines across a quad `[a, b, c, d]` (a-b the near edge, d-c the far edge): `nu` lines from
/// the near edge to the far edge and `nv` lines parallel to the near edge.
fn quad_lines(q: [P; 4], nu: usize, nv: usize) -> String {
    let mut d = String::new();
    for i in 1..nu {
        let t = i as f32 / nu as f32;
        let (p0, p1) = (lerp(q[0], q[1], t), lerp(q[3], q[2], t));
        d += &poly_d(&[p0, p1], false);
    }
    for j in 1..nv {
        let t = j as f32 / nv as f32;
        let (p0, p1) = (lerp(q[0], q[3], t), lerp(q[1], q[2], t));
        d += &poly_d(&[p0, p1], false);
    }
    d
}

/// Signed area (positive when clockwise on screen).
fn area(p: &[P]) -> f32 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (u, v) = (p[i], p[(i + 1) % p.len()]);
        a += u.0 * v.1 - v.0 * u.1;
    }
    a * 0.5
}

/// Convex hull, clockwise on screen.
fn hull(mut p: Vec<P>) -> Vec<P> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let cross = |o: P, a: P, b: P| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut h: Vec<P> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let it: Vec<P> = if pass == 0 { p.clone() } else { p.iter().rev().copied().collect() };
        for q in it {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    if area(&h) < 0.0 {
        h.reverse();
    }
    h
}

// ───────────────────────── SVG elements ─────────────────────────

fn el(d: &str, fill: &str) -> String {
    format!(r#"<path d="{d}" fill="{fill}"/>"#)
}

fn el_a(d: &str, fill: &str, op: f32) -> String {
    format!(r#"<path d="{d}" fill="{fill}" fill-opacity="{}"/>"#, f(op))
}

fn line(d: &str, color: &str, w: f32) -> String {
    format!(r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round"/>"#, n(w))
}

fn line_a(d: &str, color: &str, w: f32, op: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-opacity="{}"/>"#,
        n(w),
        f(op)
    )
}

/// Dashed stroke (used for slats, railings and joints: a wide dashed line is a row of bars).
fn dash(d: &str, color: &str, w: f32, on: f32, off: f32) -> String {
    format!(r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-dasharray="{} {}"/>"#, n(w), n(on), n(off))
}

fn rect(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    format!(r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}"/>"#, n(x), n(y), n(w), n(h))
}

fn ell(c: P, rx: f32, ry: f32, fill: &str) -> String {
    format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}"/>"#, n(c.0), n(c.1), n(rx), n(ry))
}

fn ell_a(c: P, rx: f32, ry: f32, fill: &str, op: f32) -> String {
    format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}" fill-opacity="{}"/>"#, n(c.0), n(c.1), n(rx), n(ry), f(op))
}

fn circ(c: P, r: f32, fill: &str) -> String {
    format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#, n(c.0), n(c.1), n(r))
}

/// Darker shade of a colour (towards a deep warm brown, never pure black).
fn dk(c: &str, t: f32) -> String {
    mix(c, "#1a1208", t)
}

/// Lighter tint of a colour (towards warm ivory).
fn lt(c: &str, t: f32) -> String {
    mix(c, "#fff6e4", t)
}

// ───────────────────────── the path ─────────────────────────

/// The path's centreline resampled at even arc length, with tangents.
struct Track {
    p: Vec<P>,
    t: Vec<P>,
    step: f32,
    len: f32,
}

impl Track {
    fn new(region: u8) -> Track {
        let mut dense = vec![path(region)[0][0]];
        for s in path(region) {
            dense.extend((1..=240).map(|i| bezier(s, i as f32 / 240.0)));
        }
        let mut cum = vec![0.0];
        for w in dense.windows(2) {
            cum.push(cum[cum.len() - 1] + dist(w[0], w[1]));
        }
        let len = cum[cum.len() - 1];
        let k = (len / 4.0).ceil() as usize;
        let step = len / k as f32;
        let mut p = Vec::with_capacity(k + 1);
        let mut j = 0;
        for i in 0..=k {
            let s = i as f32 * step;
            while j + 2 < cum.len() && cum[j + 1] < s {
                j += 1;
            }
            let seg = (cum[j + 1] - cum[j]).max(1e-4);
            p.push(lerp(dense[j], dense[j + 1], ((s - cum[j]) / seg).clamp(0.0, 1.0)));
        }
        let t = (0..p.len())
            .map(|i| {
                let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
                let l = dist(a, b).max(1e-4);
                ((b.0 - a.0) / l, (b.1 - a.1) / l)
            })
            .collect();
        Track { p, t, step, len }
    }

    /// Point and unit tangent at arc length `s` (straight on beyond both ends).
    fn at(&self, s: f32) -> (P, P) {
        let last = self.p.len() - 1;
        if s <= 0.0 {
            let t = self.t[0];
            return ((self.p[0].0 + t.0 * s, self.p[0].1 + t.1 * s), t);
        }
        if s >= self.len {
            let t = self.t[last];
            let e = s - self.len;
            return ((self.p[last].0 + t.0 * e, self.p[last].1 + t.1 * e), t);
        }
        let i = ((s / self.step) as usize).min(last - 1);
        let k = (s - i as f32 * self.step) / self.step;
        let t = lerp(self.t[i], self.t[i + 1], k);
        let l = (t.0 * t.0 + t.1 * t.1).sqrt().max(1e-4);
        (lerp(self.p[i], self.p[i + 1], k), (t.0 / l, t.1 / l))
    }

    /// Point at arc length `s`, offset `o` to the right of the direction of travel.
    fn map(&self, s: f32, o: f32) -> P {
        let (p, t) = self.at(s);
        (p.0 - t.1 * o, p.1 + t.0 * o)
    }

    fn dist(&self, q: P) -> f32 {
        self.p.iter().map(|p| dist(*p, q)).fold(f32::MAX, f32::min)
    }

    /// Distance from the path to a box [x0, y0, x1, y1].
    fn box_dist(&self, b: [f32; 4]) -> f32 {
        self.p
            .iter()
            .map(|p| {
                let dx = (b[0] - p.0).max(p.0 - b[2]).max(0.0);
                let dy = (b[1] - p.1).max(p.1 - b[3]).max(0.0);
                (dx * dx + dy * dy).sqrt()
            })
            .fold(f32::MAX, f32::min)
    }

    /// Offset line `o` to the right, running a little beyond both ends of the region.
    fn edge(&self, o: f32) -> Vec<P> {
        let k = ((self.len + 160.0) / 8.0) as usize;
        (0..=k).map(|i| self.map(-80.0 + i as f32 * 8.0, o)).collect()
    }

    /// Closed band between offsets `o0` and `o1`.
    fn band(&self, o0: f32, o1: f32) -> String {
        let mut p = self.edge(o0);
        p.extend(self.edge(o1).into_iter().rev());
        poly_d(&p, true)
    }

    /// The centreline as path data (for wide strokes).
    fn center_d(&self) -> String {
        poly_d(&self.edge(0.0), false)
    }
}

// ───────────────────────── scene ─────────────────────────

/// The light of a region's hour.
#[derive(Clone, Copy)]
struct Light {
    /// Ground offset of a cast shadow per unit of height.
    shadow: P,
    /// Shadow colour and opacity.
    shade: &'static str,
    shade_a: f32,
    /// Tint of sunlit faces and how strongly front faces take it.
    sun: &'static str,
    front: f32,
    /// +1 when the sun lights faces turned right, -1 when it lights faces turned left.
    side: f32,
    /// Share of windows lit from inside.
    lamps: f32,
}

/// One region under construction.
struct Scene {
    n: u8,
    light: Light,
    defs: String,
    ground: String,
    /// Hard cast shadows: polygons unioned into one path.
    shadows: String,
    /// Soft shadows (gradient ellipses), drawn just above the hard ones.
    soft: String,
    items: Vec<(f32, String)>,
    air: String,
    ids: usize,
    track: Track,
    stops: [P; 4],
    taken: Vec<[f32; 4]>,
    rng: Rng,
    /// Shared gradients, created once.
    ao: String,
    glass: String,
    glow: String,
    soft_shadow: String,
}

type Stop<'a> = (f32, &'a str, f32);

fn stops(st: &[Stop]) -> String {
    let mut s = String::new();
    for (o, c, a) in st {
        if *a < 1.0 {
            let _ = write!(s, r#"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"#, f(*o), f(*a));
        } else {
            let _ = write!(s, r#"<stop offset="{}" stop-color="{c}"/>"#, f(*o));
        }
    }
    s
}

impl Scene {
    fn new(n: u8, light: Light) -> Scene {
        let stops = STOP_T.map(|t| point(n, t));
        let mut sc = Scene {
            n,
            light,
            defs: String::new(),
            ground: String::new(),
            shadows: String::new(),
            soft: String::new(),
            items: Vec::new(),
            air: String::new(),
            ids: 0,
            track: Track::new(n),
            stops,
            taken: Vec::new(),
            rng: Rng::new(n as u64 * 7919 + 17),
            ao: String::new(),
            glass: String::new(),
            glow: String::new(),
            soft_shadow: String::new(),
        };
        sc.ao = sc.linb((0.0, 0.0), (0.0, 1.0), &[(0.0, "#fff4dc", 0.10), (0.35, "#fff4dc", 0.0), (0.8, "#1a1208", 0.0), (1.0, "#1a1208", 0.32)]);
        sc.glass = sc.linb((0.0, 0.0), (0.3, 1.0), &[(0.0, "#8aa2ae", 1.0), (0.45, "#3d4e5a", 1.0), (1.0, "#1f2a33", 1.0)]);
        sc.glow = sc.radb((0.5, 0.75), 0.9, &[(0.0, "#fff0b8", 1.0), (0.5, "#f5b955", 1.0), (1.0, "#b8692a", 1.0)]);
        sc.soft_shadow = sc.radb((0.5, 0.5), 0.5, &[(0.0, light.shade, light.shade_a * 1.25), (0.6, light.shade, light.shade_a * 0.8), (1.0, light.shade, 0.0)]);
        sc
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("e{}_{}", self.n, self.ids)
    }

    /// Linear gradient in region coordinates.
    fn lin(&mut self, a: P, b: P, st: &[Stop]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
            n(a.0),
            n(a.1),
            n(b.0),
            n(b.1),
            stops(st)
        );
        format!("url(#{id})")
    }

    /// Linear gradient across the filled shape's bounding box.
    fn linb(&mut self, a: P, b: P, st: &[Stop]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
            f(a.0),
            f(a.1),
            f(b.0),
            f(b.1),
            stops(st)
        );
        format!("url(#{id})")
    }

    /// Radial gradient in region coordinates, stretched to `rx` × `ry`.
    fn rad(&mut self, c: P, rx: f32, ry: f32, st: &[Stop]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="matrix({} 0 0 {} {} {})">{}</radialGradient>"#,
            n(rx),
            n(ry),
            n(c.0),
            n(c.1),
            stops(st)
        );
        format!("url(#{id})")
    }

    /// Radial gradient across the filled shape's bounding box.
    fn radb(&mut self, c: P, r: f32, st: &[Stop]) -> String {
        let id = self.id();
        let _ = write!(
            self.defs,
            r#"<radialGradient id="{id}" cx="{}" cy="{}" r="{}">{}</radialGradient>"#,
            f(c.0),
            f(c.1),
            f(r),
            stops(st)
        );
        format!("url(#{id})")
    }

    /// Adds an upright object whose base sits at `y`.
    fn put(&mut self, y: f32, s: String) {
        self.items.push((y, s));
    }

    /// Hard shadow cast on the ground by a footprint raised to height `h`.
    fn cast(&mut self, foot: &[P], h: f32) {
        let (sx, sy) = self.light.shadow;
        let mut pts = foot.to_vec();
        pts.extend(foot.iter().map(|p| (p.0 + sx * h, p.1 + sy * h)));
        self.shadows += &poly_d(&hull(pts), true);
    }

    /// Soft round shadow on the ground (trees, lamps, people-free props).
    fn blot(&mut self, c: P, rx: f32, ry: f32) {
        let g = self.soft_shadow.clone();
        self.soft += &ell(c, rx, ry, &g);
    }

    /// Painterly patch of colour on the ground, fading out at its rim.
    fn patch(&mut self, c: P, rx: f32, ry: f32, color: &str, op: f32) {
        let g = self.radb((0.5, 0.5), 0.5, &[(0.0, color, op), (0.55, color, op * 0.6), (1.0, color, 0.0)]);
        self.ground += &ell(c, rx, ry, &g);
    }

    /// Is the box [x0, y0, x1, y1] free of the path (with `margin`), the landings and
    /// everything already placed?
    fn free(&self, b: [f32; 4], margin: f32) -> bool {
        if self.track.box_dist(b) < HW + 14.0 + margin {
            return false;
        }
        for s in self.stops {
            let dx = (b[0] - s.0).max(s.0 - b[2]).max(0.0);
            let dy = (b[1] - s.1).max(s.1 - b[3]).max(0.0);
            if (dx * dx + dy * dy).sqrt() < LAND + 14.0 + margin {
                return false;
            }
        }
        !self.taken.iter().any(|t| b[0] < t[2] && b[2] > t[0] && b[1] < t[3] && b[3] > t[1])
    }

    fn take(&mut self, b: [f32; 4]) {
        self.taken.push(b);
    }

    /// The finished document: defs, the faded mask, layers in order, the edge drift towards
    /// the region's ground colour.
    fn finish(mut self) -> String {
        let g = GROUND[self.n as usize];
        let e = OVERLAP / H;
        let fade = self.lin((0.0, 0.0), (0.0, H), &[(0.0, "#000", 1.0), (e, "#fff", 1.0), (1.0 - e, "#fff", 1.0), (1.0, "#000", 1.0)]);
        let drift = self.lin(
            (0.0, 0.0),
            (0.0, H),
            &[(0.0, g, 0.9), (e * 0.7, g, 0.45), (e * 1.9, g, 0.0), (1.0 - e * 1.9, g, 0.0), (1.0 - e * 0.7, g, 0.45), (1.0, g, 0.9)],
        );
        let m = format!("e{}fade", self.n);
        self.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut body = String::with_capacity(300_000);
        let _ = write!(
            body,
            r#"<defs>{}<mask id="{m}" maskUnits="userSpaceOnUse" x="0" y="0" width="{W}" height="{H}"><rect width="{W}" height="{H}" fill="{fade}"/></mask></defs><g mask="url(#{m})">"#,
            self.defs
        );
        body += &self.ground;
        if !self.shadows.is_empty() {
            body += &el_a(&self.shadows, self.light.shade, self.light.shade_a);
        }
        body += &self.soft;
        for (_, s) in &self.items {
            body += s;
        }
        body += &self.air;
        body += &rect(0.0, 0.0, W, H, &drift);
        body += "</g>";
        doc(W as u32, H as u32, &body)
    }
}

// ───────────────────────── buildings ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Roof {
    /// Flat terrace with a parapet.
    Flat,
    /// Pitched roof, ridge parallel to the front, with this ridge height.
    Gable(f32),
    /// Hipped roof with this ridge height.
    Hip(f32),
}

/// A house seen from the high oblique view: front face upright, depth going up the screen.
#[derive(Clone, Copy)]
struct House {
    /// Front-left corner of the footprint.
    x: f32,
    y: f32,
    w: f32,
    /// Height of the walls.
    h: f32,
    /// Depth of the footprint (drawn foreshortened).
    d: f32,
    wall: &'static str,
    trim: &'static str,
    roof: Roof,
    tile: &'static str,
    floors: u32,
    bays: u32,
    shutter: &'static str,
    /// Draw the finer details (slats, sills, balconies).
    fine: bool,
}

impl House {
    /// Horizontal skew of the depth: buildings left of the centre show their right side.
    fn depth(&self) -> P {
        let k = ((960.0 - (self.x + self.w * 0.5)) / 960.0).clamp(-1.0, 1.0) * 0.42;
        (k * self.d, -0.5 * self.d)
    }

    fn roof_h(&self) -> f32 {
        match self.roof {
            Roof::Flat => 8.0,
            Roof::Gable(r) | Roof::Hip(r) => r,
        }
    }

    /// Screen box covered by the house.
    fn bounds(&self) -> [f32; 4] {
        let (dx, dy) = self.depth();
        [self.x + dx.min(0.0) - 6.0, self.y - self.h + dy - self.roof_h() - 4.0, self.x + self.w + dx.max(0.0) + 6.0, self.y]
    }
}

/// Window with its stucco surround, glass, optional shutters, sill and balcony.
#[allow(clippy::too_many_arguments)]
fn window(sc: &mut Scene, s: &mut String, x: f32, y: f32, w: f32, h: f32, trim: &str, shutter: &str, fine: bool, balcony: bool) {
    let lit = sc.rng.chance(sc.light.lamps);
    let glass = if lit { sc.glow.clone() } else { sc.glass.clone() };
    *s += &rect(x - 3.0, y - 3.0, w + 6.0, h + 5.0, trim);
    *s += &rect(x, y, w, h, &glass);
    if fine {
        *s += &line_a(&format!("M{} {}V{}M{} {}H{}", n(x + w / 2.0), n(y), n(y + h), n(x), n(y + h * 0.42), n(x + w)), &dk(trim, 0.45), 1.2, 0.8);
    }
    let open = sc.rng.chance(0.7);
    if !shutter.is_empty() {
        let sw = w * 0.5;
        let shut_dk = dk(shutter, 0.35);
        if open {
            for sx in [x - sw - 2.0, x + w + 2.0] {
                *s += &rect(sx, y, sw, h, shutter);
                if fine {
                    *s += &dash(&format!("M{} {}V{}", n(sx + sw / 2.0), n(y + 2.0), n(y + h - 2.0)), &shut_dk, sw - 2.0, 1.2, 2.2);
                }
            }
        } else {
            *s += &rect(x, y, w, h, shutter);
            if fine {
                *s += &dash(&format!("M{} {}V{}", n(x + w / 2.0), n(y + 2.0), n(y + h - 2.0)), &shut_dk, w - 3.0, 1.2, 2.2);
                *s += &line(&format!("M{} {}V{}", n(x + w / 2.0), n(y), n(y + h)), &shut_dk, 1.0);
            }
        }
    }
    if balcony {
        let (bx0, bx1, by) = (x - w * 0.35, x + w * 1.35, y + h + 2.0);
        *s += &rect(bx0 - 2.0, by - 1.0, bx1 - bx0 + 4.0, 4.0, &dk(trim, 0.25));
        *s += &dash(&format!("M{} {}H{}", n(bx0), n(by - 8.0), n(bx1)), "#2b2a28", 15.0, 1.2, 3.2);
        *s += &line(&format!("M{} {}H{}", n(bx0), n(by - 15.5), n(bx1)), "#2b2a28", 1.6);
        if sc.rng.chance(0.65) {
            for k in 0..2 {
                let px = bx0 + 4.0 + k as f32 * (bx1 - bx0 - 12.0);
                let flower = if sc.rng.chance(0.6) { "#c8323a" } else { "" };
                pot_plant(sc, s, px + 4.0, by - 1.0, 0.8, flower);
            }
        }
    } else if fine {
        *s += &rect(x - 4.0, y + h + 1.0, w + 8.0, 3.5, &lt(trim, 0.2));
    }
}

/// Small terracotta pot with a geranium (red flowers) or basil (no flower colour).
fn pot_plant(sc: &mut Scene, s: &mut String, x: f32, y: f32, k: f32, flower: &str) {
    let (pw, ph) = (9.0 * k, 8.0 * k);
    *s += &el(&poly_d(&[(x - pw / 2.0, y - ph), (x + pw / 2.0, y - ph), (x + pw * 0.36, y), (x - pw * 0.36, y)], true), "#b4592f");
    let leaf = if flower.is_empty() { "#5f9a3a" } else { "#3f6e2e" };
    let pts = blob(&mut sc.rng, (x, y - ph - 6.0 * k), 8.0 * k, 6.5 * k, 7, 0.25);
    *s += &el(&smooth_d(&pts, true), leaf);
    *s += &ell((x - 2.0 * k, y - ph - 8.5 * k), 4.0 * k, 2.6 * k, &lt(leaf, 0.3));
    if !flower.is_empty() {
        for _ in 0..4 {
            let c = (x + sc.rng.r(-6.0, 6.0) * k, y - ph - sc.rng.r(4.0, 11.0) * k);
            *s += &circ(c, 1.9 * k, flower);
        }
    }
}

/// Draws a house and registers its cast shadow. Returns the markup.
fn house(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    sc.cast(&[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)], b.h + b.roof_h() * 0.5);
    let l = sc.light;
    // side face
    let lit_side = (dx > 0.0) == (l.side > 0.0);
    let side_col = if lit_side { mix(b.wall, l.sun, 0.18) } else { mix(b.wall, l.shade, 0.32) };
    let sx = if dx > 0.0 { x1 } else { x0 };
    if dx.abs() > 2.0 {
        s += &el(&poly_d(&[(sx, yb), (sx + dx, yb + dy), (sx + dx, yt + dy), (sx, yt)], true), &side_col);
    }
    // front face
    let front = mix(b.wall, l.sun, l.front);
    s += &rect(x0, yt, b.w, b.h, &front);
    // weathering: a few faint patches of older plaster
    for _ in 0..(b.w * b.h / 9000.0) as usize {
        let c = (sc.rng.r(x0 + 12.0, x1 - 12.0), sc.rng.r(yt + 14.0, yb - 10.0));
        let col = if sc.rng.chance(0.5) { lt(b.wall, 0.25) } else { dk(b.wall, 0.12) };
        let (rx, ry) = (sc.rng.r(6.0, 16.0), sc.rng.r(4.0, 10.0));
        let pts = blob(&mut sc.rng, c, rx, ry, 7, 0.3);
        s += &el_a(&smooth_d(&pts, true), &col, 0.35);
    }
    // base course and cornice
    s += &rect(x0, yb - 8.0, b.w, 8.0, &dk(b.wall, 0.3));
    s += &rect(x0 - 2.0, yt, b.w + 4.0, 6.0, &lt(b.trim, 0.1));
    s += &rect(x0, yt + 6.0, b.w, 2.0, &dk(b.wall, 0.25));
    // windows and doors
    let fh = (b.h - 10.0) / b.floors as f32;
    let bw = b.w / b.bays as f32;
    let ww = (bw * 0.36).min(fh * 0.42);
    let door_bay = sc.rng.i(b.bays as usize) as u32;
    let wood = if b.shutter.is_empty() { "#6b4a32" } else { b.shutter };
    for fl in 0..b.floors {
        let top = yb - (fl + 1) as f32 * fh;
        for bay in 0..b.bays {
            let cx = x0 + (bay as f32 + 0.5) * bw;
            if fl == 0 && bay == door_bay {
                let (dw, dh) = (ww * 1.15, fh * 0.78);
                let dy0 = yb - dh;
                s += &rect(cx - dw / 2.0 - 3.0, dy0 - 3.0, dw + 6.0, dh + 3.0, b.trim);
                s += &el(&format!("M{} {}V{}A{} {} 0 0 1 {} {}V{}Z", n(cx - dw / 2.0), n(yb), n(dy0 + dw * 0.5), n(dw / 2.0), n(dw / 2.0), n(cx + dw / 2.0), n(dy0 + dw * 0.5), n(yb)), &dk(wood, 0.45));
                continue;
            }
            let wh = fh * if fl == 0 { 0.5 } else { 0.58 };
            let wy = top + fh * 0.22;
            let balcony = b.fine && fl > 0 && sc.rng.chance(0.3);
            window(sc, &mut s, cx - ww / 2.0, wy, ww, wh, b.trim, b.shutter, b.fine, balcony);
        }
    }
    // side windows (one column, skewed with the face)
    if dx.abs() > 18.0 {
        for fl in 0..b.floors {
            let top = yb - (fl + 1) as f32 * fh + fh * 0.24;
            let (a, c) = (0.35, 0.65);
            let wh = fh * 0.5;
            let q = [(sx + dx * a, top + dy * a), (sx + dx * c, top + dy * c), (sx + dx * c, top + dy * c + wh), (sx + dx * a, top + dy * a + wh)];
            s += &el(&poly_d(&q, true), &dk(&side_col, 0.5));
            let sh = [(sx + dx * (a - 0.12), top + dy * (a - 0.12)), (sx + dx * a, top + dy * a), (sx + dx * a, top + dy * a + wh), (sx + dx * (a - 0.12), top + dy * (a - 0.12) + wh)];
            s += &el(&poly_d(&sh, true), &mix(wood, &side_col, 0.3));
        }
    }
    // ambient occlusion and morning warmth across the front
    s += &rect(x0, yt, b.w, b.h, &sc.ao.clone());
    s += &roof(sc, b);
    s
}

/// The roof of a house.
fn roof(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yt) = (b.x, b.x + b.w, b.y - b.h);
    let l = sc.light;
    let line_col = dk(b.tile, 0.45);
    match b.roof {
        Roof::Flat => {
            let top = [(x0, yt), (x1, yt), (x1 + dx, yt + dy), (x0 + dx, yt + dy)];
            s += &el(&poly_d(&top, true), b.tile);
            s += &line_a(&quad_lines(top, (b.w / 26.0) as usize + 1, 3), &line_col, 0.8, 0.35);
            // parapet on the back and visible side
            s += &line(&poly_d(&[(x0, yt), (x0 + dx, yt + dy), (x1 + dx, yt + dy), (x1, yt)], false), &lt(b.trim, 0.1), 3.0);
            s += &rect(x0 - 2.0, yt - 6.0, b.w + 4.0, 7.0, &lt(b.trim, 0.15));
        }
        Roof::Gable(r) | Roof::Hip(r) => {
            let hip = matches!(b.roof, Roof::Hip(_));
            let o = 7.0;
            let inset = if hip { (b.d * 0.45).min(b.w * 0.4) } else { 0.0 };
            let (el0, er0) = ((x0 - o, yt + 3.0), (x1 + o, yt + 3.0));
            let (bl, br) = ((x0 - o + dx, yt + dy), (x1 + o + dx, yt + dy));
            let rl = (x0 + inset + dx * 0.5, yt + dy * 0.5 - r);
            let rr = (x1 - inset + dx * 0.5, yt + dy * 0.5 - r);
            let back = mix(b.tile, l.shade, 0.3);
            s += &el(&poly_d(&[rl, rr, br, bl], true), &back);
            // the visible end: gable triangle or hip slope
            let (ea, eb, er) = if dx > 0.0 { (er0, br, rr) } else { (el0, bl, rl) };
            let lit_side = (dx > 0.0) == (l.side > 0.0);
            let end_col = if hip {
                if lit_side { mix(b.tile, l.sun, 0.25) } else { mix(b.tile, l.shade, 0.25) }
            } else if lit_side {
                mix(b.wall, l.sun, 0.18)
            } else {
                mix(b.wall, l.shade, 0.32)
            };
            if hip || dx.abs() > 2.0 {
                let tri = [(ea.0 - if dx > 0.0 { o } else { -o }, yt), eb, er];
                s += &el(&poly_d(&tri, true), &end_col);
            }
            // the far end of a hipped roof shows too
            if hip {
                let (fa, fb, fr) = if dx > 0.0 { (el0, bl, rl) } else { (er0, br, rr) };
                s += &el(&poly_d(&[fa, fb, fr], true), &mix(b.tile, l.shade, 0.15));
            }
            // front slope with tile rows
            let front = [el0, er0, rr, rl];
            let face = mix(b.tile, l.sun, l.front * 0.8);
            s += &el(&poly_d(&front, true), &face);
            let rows = (b.w / 7.0) as usize;
            s += &line_a(&quad_lines(front, rows, 0), &line_col, 1.1, 0.4);
            s += &line_a(&quad_lines(front, 0, (r / 9.0).max(2.0) as usize), &lt(b.tile, 0.3), 1.0, 0.35);
            // eave shadow and ridge
            s += &line(&poly_d(&[el0, er0], false), &dk(b.tile, 0.4), 2.2);
            s += &line(&poly_d(&[rl, rr], false), &lt(b.tile, 0.25), 2.0);
            // a chimney
            if b.w > 90.0 && sc.rng.chance(0.6) {
                let cx = sc.rng.r(x0 + 20.0, x1 - 30.0);
                let cy = yt + dy * 0.35 - r * 0.6;
                s += &rect(cx, cy - 18.0, 9.0, 20.0, &mix(b.wall, l.shade, 0.15));
                s += &rect(cx - 1.5, cy - 21.0, 12.0, 4.0, &dk(b.wall, 0.3));
            }
        }
    }
    s
}

/// Washing line between two points with clothes pegged on it.
fn laundry(rng: &mut Rng, a: P, b: P, sag: f32) -> String {
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + sag * 2.0);
    let mut s = line(&format!("M{} {}Q{} {} {} {}", n(a.0), n(a.1), n(mid.0), n(mid.1), n(b.0), n(b.1)), "#5d5348", 1.0);
    let colors = ["#f4efe2", "#e9e4d6", "#9fb8cf", "#d98c7a", "#e8d48e", "#f8f4ea", "#b6c7a0"];
    let k = (dist(a, b) / 22.0) as usize;
    for i in 1..k {
        let t = i as f32 / k as f32;
        if rng.chance(0.25) {
            continue;
        }
        let u = 1.0 - t;
        let p = (u * u * a.0 + 2.0 * u * t * mid.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * mid.1 + t * t * b.1);
        let (w, h) = (rng.r(9.0, 16.0), rng.r(10.0, 20.0));
        let c = rng.pick(&colors);
        let hem = rng.r(-1.5, 1.5);
        s += &el(&poly_d(&[(p.0 - w / 2.0, p.1), (p.0 + w / 2.0, p.1), (p.0 + w / 2.0 + hem, p.1 + h), (p.0 - w / 2.0 + hem, p.1 + h)], true), c);
        s += &rect(p.0 - w / 2.0, p.1 + h - 3.0, w, 3.0, &dk(c, 0.15));
    }
    s
}

// ───────────────────────── trees ─────────────────────────

/// Italian stone pine: slender leaning trunks under a wide flat crown.
fn stone_pine(sc: &mut Scene, x: f32, y: f32, s: f32) {
    let lean = sc.rng.r(-0.35, 0.35) * s;
    let th = s * 1.55;
    let top = (x + lean, y - th);
    sc.blot((x + sc.light.shadow.0 * th, y + sc.light.shadow.1 * th * 0.5), s * 1.0, s * 0.3);
    let mut out = String::new();
    let bark = "#6b4a36";
    out += &line(&format!("M{} {}Q{} {} {} {}", n(x), n(y), n(x + lean * 0.2), n(y - th * 0.6), n(top.0), n(top.1)), bark, s * 0.09);
    out += &line(&format!("M{} {}Q{} {} {} {}", n(x + lean * 0.5), n(y - th * 0.55), n(x + lean * 0.9 - s * 0.3), n(y - th * 0.8), n(top.0 - s * 0.45), n(top.1 + s * 0.05)), bark, s * 0.05);
    out += &line(&format!("M{} {}V{}", n(x - s * 0.02), n(y - 2.0), n(y - th * 0.4)), &lt(bark, 0.25), s * 0.025);
    // crown: dark underside, mid body, sunlit top
    let c = (top.0, top.1 - s * 0.12);
    let pts = blob(&mut sc.rng, c, s * 1.05, s * 0.36, 14, 0.12);
    out += &el(&smooth_d(&pts, true), "#2d4426");
    let pts = blob(&mut sc.rng, (c.0, c.1 - s * 0.07), s * 0.98, s * 0.3, 14, 0.12);
    out += &el(&smooth_d(&pts, true), "#4a6a34");
    let sun = (c.0 + sc.light.side * s * 0.15, c.1 - s * 0.14);
    let pts = blob(&mut sc.rng, sun, s * 0.7, s * 0.17, 12, 0.18);
    out += &el(&smooth_d(&pts, true), "#7d9a4c");
    for _ in 0..6 {
        let p = (c.0 + sc.rng.r(-0.8, 0.8) * s, c.1 - s * 0.05 + sc.rng.r(-0.12, 0.08) * s);
        out += &ell_a(p, s * 0.14, s * 0.05, "#a6b866", 0.55);
    }
    sc.put(y, out);
}

/// Tall dark cypress.
fn cypress(sc: &mut Scene, x: f32, y: f32, h: f32) {
    let w = h * 0.16;
    sc.blot((x + sc.light.shadow.0 * h * 0.5, y + sc.light.shadow.1 * h * 0.3), w * 1.4, w * 0.45);
    let mut out = String::new();
    let body = [(x, y - h), (x + w * 0.55, y - h * 0.62), (x + w * 0.5, y - h * 0.12), (x, y), (x - w * 0.5, y - h * 0.12), (x - w * 0.55, y - h * 0.62)];
    out += &el(&smooth_d(&body, true), "#233a24");
    let lit = [(x, y - h * 0.97), (x + w * 0.42 * sc.light.side, y - h * 0.6), (x + w * 0.3 * sc.light.side, y - h * 0.14), (x + w * 0.05 * sc.light.side, y - h * 0.2), (x + w * 0.12 * sc.light.side, y - h * 0.62)];
    out += &el(&smooth_d(&lit, true), "#4b6b3c");
    sc.put(y, out);
}

// ───────────────────────── region 0: Naples ─────────────────────────

/// Corner Café, Naples, 1880s, early morning: basalt basoli climbing past terracotta roofs,
/// the bay with its fishing boats and Vesuvius backlit by the rising sun.
fn naples() -> String {
    let light = Light { shadow: (-0.55, -0.22), shade: "#2a2440", shade_a: 0.3, sun: "#ffd9a0", front: 0.12, side: 1.0, lamps: 0.0 };
    let mut sc = Scene::new(0, light);
    naples_ground(&mut sc);
    naples_bay(&mut sc);
    basoli(&mut sc);
    naples_cafe(&mut sc);
    naples_town(&mut sc);
    naples_light(&mut sc);
    sc.finish()
}

/// Shoreline of the bay, from the bottom edge up to the right edge.
const NAPLES_SHORE: [P; 8] = [(1010.0, 1680.0), (1060.0, 1500.0), (1150.0, 1370.0), (1290.0, 1270.0), (1470.0, 1200.0), (1680.0, 1160.0), (1850.0, 1140.0), (2000.0, 1130.0)];

fn naples_ground(sc: &mut Scene) {
    // town paving (pale tuff and lava dust), the hill of Posillipo in olive green
    let g = sc.lin((0.0, 0.0), (0.0, H), &[(0.0, "#8f8a66", 1.0), (0.5, "#a89a80", 1.0), (1.0, "#958a70", 1.0)]);
    sc.ground += &rect(0.0, 0.0, W, H, &g);
    let hill = [(1330.0, -40.0), (1360.0, 200.0), (1420.0, 420.0), (1500.0, 640.0), (1600.0, 800.0), (1760.0, 880.0), (1960.0, 880.0), (1960.0, -40.0)];
    let hg = sc.lin((1400.0, 0.0), (1900.0, 900.0), &[(0.0, "#7c8a4e", 1.0), (0.6, "#6f7d45", 1.0), (1.0, "#86865a", 1.0)]);
    sc.ground += &el(&smooth_d(&hill, true), &hg);
    // terraces on the hill
    let mut terr = String::new();
    for i in 0..9 {
        let y0 = 60.0 + i as f32 * 92.0;
        let x0 = 1380.0 + i as f32 * 22.0 + if i > 5 { (i - 5) as f32 * 30.0 } else { 0.0 };
        terr += &format!("M{} {}Q{} {} 1960 {}", n(x0), n(y0), n(1650.0), n(y0 + 40.0), n(y0 - 10.0));
    }
    sc.ground += &line_a(&terr, "#4f5a32", 3.0, 0.45);
    // painterly variation
    let tones = ["#b8a98a", "#8d8466", "#a69277", "#c2b08c", "#7f7a5c"];
    for i in 0..34 {
        let c = (sc.rng.r(0.0, W), sc.rng.r(0.0, H));
        let col = tones[i % tones.len()];
        let (rx, ry) = (sc.rng.r(80.0, 220.0), sc.rng.r(50.0, 140.0));
        sc.patch(c, rx, ry, col, 0.35);
    }
    for _ in 0..10 {
        let c = (sc.rng.r(1450.0, 1900.0), sc.rng.r(60.0, 820.0));
        let (rx, ry) = (sc.rng.r(60.0, 150.0), sc.rng.r(40.0, 90.0));
        sc.patch(c, rx, ry, "#9aa060", 0.4);
    }
}

/// Bay of Naples: water, quay, fishing boats and Vesuvius at the corner.
fn naples_bay(sc: &mut Scene) {
    // water body below the shore
    let mut water: Vec<P> = NAPLES_SHORE.to_vec();
    water.extend([(2000.0, 1700.0), (1010.0, 1700.0)]);
    let wg = sc.lin((1100.0, 1150.0), (1700.0, 1600.0), &[(0.0, "#6f9fae", 1.0), (0.45, "#5b8a9c", 1.0), (1.0, "#4d7486", 1.0)]);
    sc.ground += &el(&smooth_d(&water, true), &wg);
    // morning glitter: the sun rises behind the volcano
    let glow = sc.rad((1830.0, 1230.0), 520.0, 260.0, &[(0.0, "#ffe2a8", 0.85), (0.35, "#f6c890", 0.45), (1.0, "#f6c890", 0.0)]);
    sc.ground += &rect(1000.0, 1000.0, 920.0, 600.0, &glow);
    let mut waves = String::new();
    let mut glints = String::new();
    for _ in 0..170 {
        let x = sc.rng.r(1050.0, 1920.0);
        let y = sc.rng.r(1150.0, 1600.0);
        if !inside(&water, (x, y)) || !inside(&water, (x, y - 22.0)) {
            continue;
        }
        let w = sc.rng.r(14.0, 34.0);
        let d = format!("M{} {}q{} {} {} 0", n(x), n(y), n(w / 2.0), n(-3.0), n(w));
        if (x - 1800.0).abs() < 220.0 + (y - 1150.0) * 0.2 && sc.rng.chance(0.7) {
            glints += &d;
        } else {
            waves += &d;
        }
    }
    sc.ground += &line_a(&waves, "#dcefee", 1.6, 0.45);
    sc.ground += &line_a(&glints, "#fff2c8", 2.4, 0.8);
    // Vesuvius: Monte Somma on the left, the Gran Cono to the right, backlit and hazy
    let somma = [(1330.0, 1640.0), (1420.0, 1470.0), (1520.0, 1390.0), (1600.0, 1360.0), (1650.0, 1372.0), (1700.0, 1330.0), (1760.0, 1268.0), (1800.0, 1262.0), (1850.0, 1300.0), (1930.0, 1380.0), (1990.0, 1450.0), (2000.0, 1640.0)];
    let vg = sc.lin((0.0, 1250.0), (0.0, 1600.0), &[(0.0, "#7d6f8e", 1.0), (0.4, "#8c7f97", 1.0), (1.0, "#a597a4", 1.0)]);
    sc.ground += &el(&smooth_d(&somma, true), &vg);
    // sunlit rim on the crest and the right flank
    let rim = [(1600.0, 1360.0), (1650.0, 1372.0), (1700.0, 1330.0), (1760.0, 1268.0), (1800.0, 1262.0), (1850.0, 1300.0), (1930.0, 1380.0)];
    sc.ground += &line_a(&smooth_d(&rim, false), "#ffd7a0", 3.0, 0.85);
    let flank = sc.lin((1780.0, 1280.0), (1940.0, 1500.0), &[(0.0, "#e9b48a", 0.55), (1.0, "#e9b48a", 0.0)]);
    sc.ground += &el(&smooth_d(&[(1800.0, 1262.0), (1850.0, 1300.0), (1930.0, 1380.0), (1990.0, 1450.0), (1990.0, 1600.0), (1840.0, 1500.0), (1810.0, 1350.0)], true), &flank);
    // ravines down the cone
    let mut rav = String::new();
    for i in 0..9 {
        let x = 1660.0 + i as f32 * 26.0;
        let top = 1300.0 + (x - 1780.0).abs() * 0.7;
        rav += &format!("M{} {}q{} {} {} {}", n(x), n(top), n(sc.rng.r(-12.0, 12.0)), n(60.0), n((x - 1780.0) * 0.35), n(170.0));
    }
    sc.ground += &line_a(&rav, "#5e5474", 2.0, 0.45);
    // the plume of the 1880s, drifting west in the morning breeze
    let plume = [(1770.0, 1262.0), (1745.0, 1215.0), (1690.0, 1180.0), (1600.0, 1168.0), (1520.0, 1180.0), (1560.0, 1150.0), (1650.0, 1140.0), (1730.0, 1160.0), (1785.0, 1210.0), (1795.0, 1258.0)];
    let pg = sc.linb((1.0, 1.0), (0.0, 0.0), &[(0.0, "#f2e2d6", 0.85), (1.0, "#e8c8c0", 0.15)]);
    sc.ground += &el(&smooth_d(&plume, true), &pg);
    // haze along the foot of the mountain and the distant shore towns
    let haze = sc.lin((0.0, 1380.0), (0.0, 1560.0), &[(0.0, "#c8bfc8", 0.0), (1.0, "#c8bfc8", 0.75)]);
    sc.ground += &rect(1300.0, 1380.0, 700.0, 220.0, &haze);
    let mut town = String::new();
    for i in 0..22 {
        let x = 1420.0 + i as f32 * 24.0 + sc.rng.r(-6.0, 6.0);
        let y = 1488.0 - (i as f32 * 0.8).sin() * 6.0;
        town += &format!("M{} {}h{}v{}h{}Z", n(x), n(y), n(sc.rng.r(10.0, 18.0)), n(-sc.rng.r(5.0, 12.0)), n(-sc.rng.r(10.0, 18.0)));
    }
    sc.ground += &el_a(&town, "#efe2d2", 0.7);
    // quay wall along the shore
    let quay = smooth_d(&NAPLES_SHORE, false);
    sc.ground += &line(&quay, "#6d6a62", 16.0);
    sc.ground += &dash(&quay, "#8f8a7e", 12.0, 30.0, 2.0);
    sc.ground += &line_a(&quay, "#e8e2cf", 2.0, 0.7);
    // fishing boats on the bay and drawn up at the quay
    for (x, y, s, sail) in [(1250.0, 1430.0, 1.0, true), (1420.0, 1330.0, 0.85, false), (1560.0, 1250.0, 0.7, true), (1360.0, 1520.0, 1.1, false), (1700.0, 1210.0, 0.55, true), (1160.0, 1505.0, 0.9, false)] {
        gozzo(sc, x, y, s, sail);
    }
}

/// Point in polygon (even-odd).
fn inside(poly: &[P], q: P) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

/// Neapolitan fishing boat (gozzo) seen from above, with an optional lateen sail.
fn gozzo(sc: &mut Scene, x: f32, y: f32, s: f32, sail: bool) {
    let mut out = String::new();
    let (l, w) = (70.0 * s, 17.0 * s);
    let ang = sc.rng.r(-0.35, 0.25);
    let (ca, sa) = (ang.cos(), ang.sin());
    let tr = |u: f32, v: f32| (x + u * ca - v * sa, y + u * sa + v * ca);
    // reflection and wake
    out += &ell_a((x, y + 9.0 * s), l * 0.55, w * 0.45, "#2c4a5a", 0.35);
    out += &line_a(&poly_d(&[tr(-l * 0.5, 0.0), tr(-l * 1.1, -4.0 * s)], false), "#e8f4f0", 1.4, 0.5);
    let hull_pts = [tr(-l / 2.0, 0.0), tr(-l * 0.3, -w / 2.0), tr(l * 0.25, -w / 2.0), tr(l / 2.0, 0.0), tr(l * 0.25, w / 2.0), tr(-l * 0.3, w / 2.0)];
    let colors = [("#f2eee2", "#2f5e8e"), ("#e8dcc0", "#b6402e"), ("#f0ebe0", "#2f7a5a")];
    let (body, band) = *sc.rng.pick(&colors);
    out += &el(&smooth_d(&hull_pts, true), band);
    let inner = [tr(-l * 0.42, 0.0), tr(-l * 0.27, -w * 0.36), tr(l * 0.22, -w * 0.36), tr(l * 0.42, 0.0), tr(l * 0.22, w * 0.3), tr(-l * 0.27, w * 0.3)];
    out += &el(&smooth_d(&inner, true), body);
    let deck = [tr(-l * 0.32, 0.0), tr(-l * 0.2, -w * 0.22), tr(l * 0.15, -w * 0.22), tr(l * 0.3, 0.0), tr(l * 0.15, w * 0.18), tr(-l * 0.2, w * 0.18)];
    out += &el(&smooth_d(&deck, true), "#8a6440");
    out += &line_a(&poly_d(&[tr(-l * 0.1, -w * 0.22), tr(-l * 0.1, w * 0.18)], false), "#5a3e26", 1.5 * s, 0.9);
    out += &line_a(&poly_d(&[tr(l * 0.08, -w * 0.22), tr(l * 0.08, w * 0.18)], false), "#5a3e26", 1.5 * s, 0.9);
    if sail {
        let m = tr(l * 0.05, 0.0);
        let sail_pts = [(m.0 - 30.0 * s, m.1 - 8.0 * s), (m.0 + 24.0 * s, m.1 - 62.0 * s), (m.0 + 16.0 * s, m.1 - 4.0 * s)];
        out += &line(&poly_d(&[m, (m.0, m.1 - 46.0 * s)], false), "#4a3826", 1.6 * s);
        let sg = sc.linb((0.0, 1.0), (1.0, 0.0), &[(0.0, "#e3d2b2", 1.0), (1.0, "#fff4dc", 1.0)]);
        out += &el(&format!("M{} {}Q{} {} {} {}L{} {}Z", n(sail_pts[0].0), n(sail_pts[0].1), n(m.0 + 6.0 * s), n(m.1 - 28.0 * s), n(sail_pts[1].0), n(sail_pts[1].1), n(sail_pts[2].0), n(sail_pts[2].1)), &sg);
        out += &line(&poly_d(&[sail_pts[0], sail_pts[1]], false), "#6a5236", 1.4 * s);
    }
    sc.put(y, out);
}

/// Basalt basoli laid diagonally, piperno kerbs, round landings at the stops.
fn basoli(sc: &mut Scene) {
    let kerb = 13.0;
    let d = sc.track.center_d();
    // shadow beside the kerb, kerb stones, the joint bed
    sc.ground += &line_a(&d, "#2a2430", (HW + kerb) * 2.0 + 10.0, 0.18);
    sc.ground += &line(&d, "#a29d92", (HW + kerb) * 2.0);
    let stops = sc.stops;
    for s in stops {
        sc.ground += &circ(s, LAND + kerb, "#a29d92");
    }
    for side in [-1.0, 1.0] {
        let e = poly_d(&sc.track.edge(side * (HW + kerb * 0.5)), false);
        sc.ground += &dash(&e, "#5c584f", kerb, 1.4, 30.0);
        let lip = poly_d(&sc.track.edge(side * (HW + kerb - 1.5)), false);
        sc.ground += &line_a(&lip, "#ece4d2", 2.0, 0.6);
    }
    for s in stops {
        sc.ground += &format!(r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#5c584f" stroke-width="{kerb}" stroke-dasharray="1.4 30"/>"##, n(s.0), n(s.1), n(LAND + kerb * 0.5));
    }
    sc.ground += &line(&d, "#2b2826", HW * 2.0);
    // slabs: a diagonal lattice in (along, across) coordinates, so they follow the curves
    let tones = ["#56545a", "#4b4a50", "#625e5c", "#45444a", "#6c6762", "#59565a"];
    let mut paths = vec![String::new(); tones.len()];
    let mut sheen = String::new();
    let a = 15.0;
    let qn = (HW / a).ceil() as i32 + 1;
    let pn = ((sc.track.len + 160.0) / a) as i32;
    for q in -qn..=qn {
        for p in -6..pn {
            if (p + q).rem_euclid(2) != 0 {
                continue;
            }
            let (s0, o0) = (p as f32 * a, q as f32 * a);
            let c = sc.track.map(s0, o0);
            if stops.iter().any(|st| dist(*st, c) < LAND - 6.0) {
                continue;
            }
            let g = 1.3;
            let j = |rng: &mut Rng| rng.r(-1.6, 1.6);
            let corners = [(s0 - a + g, o0), (s0, o0 + a - g), (s0 + a - g, o0), (s0, o0 - a + g)];
            let pts: Vec<P> = corners.iter().map(|(u, v)| sc.track.map(*u + j(&mut sc.rng), (*v + j(&mut sc.rng)).clamp(-HW - 4.0, HW + 4.0))).collect();
            let k = sc.rng.i(tones.len());
            paths[k] += &poly_d(&pts, true);
            if sc.rng.chance(0.45) {
                sheen += &poly_d(&[pts[3], pts[0]], false);
            }
        }
    }
    let clip = sc.id();
    let _ = write!(sc.defs, r#"<clipPath id="{clip}"><path d="{}"/></clipPath>"#, sc.track.band(-HW, HW));
    let mut g = format!(r#"<g clip-path="url(#{clip})">"#);
    for (k, p) in paths.iter().enumerate() {
        g += &el(p, tones[k]);
    }
    g += &line_a(&sheen, "#c9c4cc", 1.3, 0.45);
    g += "</g>";
    sc.ground += &g;
    // the landings: a ring of piperno, then two courses of curved slabs around the medallion
    for st in stops {
        sc.ground += &circ(st, LAND, "#2b2826");
        for (r0, r1, k, off) in [(0.0, 36.0, 1, 0.0), (36.0, 53.0, 10, 0.0), (53.0, LAND, 14, 0.5)] {
            for i in 0..k {
                let a0 = (i as f32 + off) / k as f32 * TAU + 0.02;
                let a1 = (i as f32 + 1.0 + off) / k as f32 * TAU - 0.02;
                let col = tones[sc.rng.i(tones.len())];
                if k == 1 {
                    sc.ground += &circ(st, r1 - 1.5, col);
                    continue;
                }
                let mut pts = Vec::new();
                for m in 0..=4 {
                    let t = a0 + (a1 - a0) * m as f32 / 4.0;
                    pts.push((st.0 + (r1 - 1.2) * t.cos(), st.1 + (r1 - 1.2) * t.sin()));
                }
                for m in (0..=4).rev() {
                    let t = a0 + (a1 - a0) * m as f32 / 4.0;
                    pts.push((st.0 + (r0 + 1.2) * t.cos(), st.1 + (r0 + 1.2) * t.sin()));
                }
                sc.ground += &el(&poly_d(&pts, true), col);
            }
        }
        sc.ground += &format!(r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#c9c2b2" stroke-width="2" stroke-opacity="0.5"/>"##, n(st.0), n(st.1), n(LAND - 1.0));
    }
    // worn, sun-polished crown of the street
    let sheen_g = sc.lin((0.0, 1600.0), (0.0, 0.0), &[(0.0, "#ffd7a8", 0.12), (1.0, "#fff1d8", 0.06)]);
    sc.ground += &format!(r#"<path d="{d}" fill="none" stroke="{sheen_g}" stroke-width="{}"/>"#, n(HW));
}

/// The café, its terrace and the little square that joins it to the street.
fn naples_cafe(sc: &mut Scene) {
    let (vx, vy, vw, vh) = venue_area(0);
    // the square in front of the café
    let sq = [(vx + 40.0, vy + vh - 110.0), (vx + vw + 40.0, vy + vh - 150.0), (1320.0, 700.0), (1330.0, 820.0), (1100.0, 880.0), (vx + 60.0, vy + vh + 40.0)];
    sc.ground += &el(&smooth_d(&sq, true), "#8e8676");
    let mut flags = String::new();
    for i in 0..60 {
        let x = vx + 60.0 + (i % 15) as f32 * 64.0 + sc.rng.r(-6.0, 6.0);
        let y = vy + vh - 70.0 + (i / 15) as f32 * 36.0;
        if inside(&sq, (x, y)) {
            flags += &poly_d(&[(x, y), (x + 58.0, y - 2.0), (x + 60.0, y + 30.0), (x + 2.0, y + 32.0)], true);
        }
    }
    sc.ground += &el_a(&flags, "#a59c88", 0.8);
    let b = House {
        x: vx + 120.0,
        y: vy + vh - 90.0,
        w: 500.0,
        h: 300.0,
        d: 240.0,
        wall: "#d6a55e",
        trim: "#efdcb4",
        roof: Roof::Gable(64.0),
        tile: "#b65a33",
        floors: 2,
        bays: 4,
        shutter: "#3f6b44",
        fine: true,
    };
    let mut s = cafe_body(sc, &b);
    s += &roof(sc, &b);
    sc.take(b.bounds());
    sc.put(b.y, s);
    cafe_terrace(sc, &b);
}

/// The café building itself (walls, shopfront, awning, sign, balcony).
fn cafe_body(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    sc.cast(&[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)], b.h + 30.0);
    let l = sc.light;
    // sunlit side wall facing the street
    let side_col = mix(b.wall, l.sun, 0.25);
    let side = [(x1, yb), (x1 + dx, yb + dy), (x1 + dx, yt + dy), (x1, yt)];
    s += &el(&poly_d(&side, true), &side_col);
    let fw = sc.linb((0.0, 0.0), (1.0, 0.0), &[(0.0, &mix(b.wall, l.shade, 0.08), 1.0), (1.0, &mix(b.wall, l.sun, 0.2), 1.0)]);
    s += &rect(x0, yt, b.w, b.h, &fw);
    // old plaster patches and a bit of bare tuff
    for _ in 0..14 {
        let c = (sc.rng.r(x0 + 20.0, x1 - 20.0), sc.rng.r(yt + 20.0, yb - 20.0));
        let (rx, ry) = (sc.rng.r(8.0, 24.0), sc.rng.r(6.0, 14.0));
        let pts = blob(&mut sc.rng, c, rx, ry, 8, 0.3);
        let col = if sc.rng.chance(0.6) { lt(b.wall, 0.3) } else { "#c48a4e".to_string() };
        s += &el_a(&smooth_d(&pts, true), &col, 0.4);
    }
    // piperno base, string course, cornice
    s += &rect(x0, yb - 14.0, b.w, 14.0, "#7a756b");
    s += &el(&poly_d(&[(x1, yb), (x1 + dx, yb + dy), (x1 + dx, yb + dy - 14.0), (x1, yb - 14.0)], true), "#8a857a");
    let mid = yb - 150.0;
    s += &rect(x0 - 3.0, mid - 4.0, b.w + 6.0, 8.0, b.trim);
    s += &rect(x0, mid + 4.0, b.w, 2.0, &dk(b.wall, 0.3));
    s += &rect(x0 - 4.0, yt, b.w + 8.0, 10.0, b.trim);
    s += &rect(x0, yt + 10.0, b.w, 3.0, &dk(b.wall, 0.3));
    s += &el(&poly_d(&[(x1, mid - 4.0), (x1 + dx, mid - 4.0 + dy), (x1 + dx, mid + 4.0 + dy), (x1, mid + 4.0)], true), &lt(b.trim, 0.1));
    // shopfront: four glazed arches glowing warm from the lamps inside
    let inner = sc.radb((0.5, 0.8), 0.85, &[(0.0, "#ffe3a0", 1.0), (0.45, "#e9a752", 1.0), (1.0, "#7a4320", 1.0)]);
    let bw = b.w / 4.0;
    for i in 0..4 {
        let cx = x0 + (i as f32 + 0.5) * bw;
        let (w, top) = (78.0, yb - 122.0);
        let arch = format!("M{} {}V{}A{} {} 0 0 1 {} {}V{}Z", n(cx - w / 2.0), n(yb - 14.0), n(top + w / 2.0), n(w / 2.0), n(w / 2.0), n(cx + w / 2.0), n(top + w / 2.0), n(yb - 14.0));
        s += &format!(r#"<path d="{arch}" fill="{inner}" stroke="{}" stroke-width="9"/>"#, b.trim);
        s += &format!(r##"<path d="{arch}" fill="none" stroke="#2f4a33" stroke-width="3.5"/>"##);
        // mullions, a transom and the inside: a counter and the shine of a coffee machine
        s += &line(&format!("M{} {}V{}M{} {}H{}", n(cx), n(top + 4.0), n(yb - 14.0), n(cx - w / 2.0), n(top + w / 2.0 + 4.0), n(cx + w / 2.0)), "#2f4a33", 2.5);
        if i == 3 {
            // the door, ajar
            s += &el(&poly_d(&[(cx - w / 2.0 + 3.0, yb - 14.0), (cx - 4.0, yb - 18.0), (cx - 4.0, top + w / 2.0 + 8.0), (cx - w / 2.0 + 3.0, top + w / 2.0 + 6.0)], true), "#35543a");
            s += &circ((cx - 9.0, yb - 58.0), 2.2, "#e8c66a");
        } else {
            s += &rect(cx - w / 2.0 + 4.0, yb - 44.0, w - 8.0, 26.0, "#5b3520");
            s += &rect(cx - w / 2.0 + 4.0, yb - 46.0, w - 8.0, 3.0, "#d9b48a");
            if i == 1 {
                s += &rect(cx - 12.0, yb - 70.0, 24.0, 24.0, "#b88a3a");
                s += &ell((cx, yb - 72.0), 12.0, 4.0, "#f0d58c");
                s += &circ((cx, yb - 82.0), 5.0, "#e2b65a");
            }
            for k in 0..3 {
                s += &ell((cx - 22.0 + k as f32 * 18.0, yb - 48.5), 4.0, 1.8, "#fff4e0");
            }
        }
    }
    // the striped awning over the terrace, seen from above
    let (ay0, ay1, ax0, ax1) = (mid + 12.0, mid + 62.0, x0 + 6.0, x1 - 6.0);
    let sp = 20;
    let mut red = String::new();
    let mut cream = String::new();
    for i in 0..sp {
        let t0 = i as f32 / sp as f32;
        let t1 = (i + 1) as f32 / sp as f32;
        let top0 = ax0 + (ax1 - ax0) * t0;
        let top1 = ax0 + (ax1 - ax0) * t1;
        let bot0 = ax0 - 14.0 + (ax1 - ax0 + 28.0) * t0;
        let bot1 = ax0 - 14.0 + (ax1 - ax0 + 28.0) * t1;
        let q = poly_d(&[(top0, ay0), (top1, ay0), (bot1, ay1), (bot0, ay1)], true);
        if i % 2 == 0 { red += &q } else { cream += &q }
    }
    s += &el(&red, "#b94a3a");
    s += &el(&cream, "#f1e4c4");
    let shade = sc.linb((0.0, 0.0), (0.0, 1.0), &[(0.0, "#3a1e14", 0.25), (0.5, "#3a1e14", 0.0), (1.0, "#fff2d8", 0.18)]);
    s += &el(&poly_d(&[(ax0, ay0), (ax1, ay0), (ax1 + 14.0, ay1), (ax0 - 14.0, ay1)], true), &shade);
    // scalloped valance
    let mut val = format!("M{} {}", n(ax0 - 14.0), n(ay1));
    let k = 20;
    let step = (ax1 - ax0 + 28.0) / k as f32;
    for i in 0..k {
        let xa = ax0 - 14.0 + step * i as f32;
        let _ = write!(val, "Q{} {} {} {}", n(xa + step / 2.0), n(ay1 + 16.0), n(xa + step), n(ay1));
    }
    val += "Z";
    s += &format!(r##"<path d="{val}" fill="#a63f32" stroke="#7a2c22" stroke-width="1"/>"##);
    s += &rect(ax0 - 14.0, ay1 - 2.0, ax1 - ax0 + 28.0, 4.0, "#efdcb4");
    // brackets of the awning
    for x in [ax0 - 10.0, ax1 + 10.0] {
        s += &line(&poly_d(&[(x.clamp(x0, x1), ay0 + 2.0), (x, ay1)], false), "#3b3a36", 2.0);
    }
    // first floor: four shuttered windows, the middle pair on a long iron balcony
    let fy = yt + 40.0;
    for i in 0..4 {
        let cx = x0 + (i as f32 + 0.5) * bw;
        let (w, h) = (42.0, 78.0);
        window(sc, &mut s, cx - w / 2.0, fy, w, h, b.trim, b.shutter, true, false);
    }
    let (bx0, bx1, by) = (x0 + bw * 0.5 - 50.0, x0 + bw * 2.5 + 50.0, fy + 80.0);
    s += &rect(bx0, by, bx1 - bx0, 5.0, "#cbbb98");
    s += &rect(bx0, by + 5.0, bx1 - bx0, 3.0, &dk(b.wall, 0.4));
    s += &dash(&format!("M{} {}H{}", n(bx0 + 3.0), n(by - 11.0), n(bx1 - 3.0)), "#2c2b29", 22.0, 1.4, 4.0);
    s += &line(&format!("M{} {}H{}", n(bx0), n(by - 22.0), n(bx1)), "#2c2b29", 2.2);
    s += &line(&format!("M{} {}H{}", n(bx0), n(by - 6.0), n(bx1)), "#2c2b29", 1.0);
    for k in 0..6 {
        let px = bx0 + 14.0 + k as f32 * (bx1 - bx0 - 28.0) / 5.0;
        let fl = if k % 3 == 1 { "" } else { "#d0303c" };
        pot_plant(sc, &mut s, px, by, 1.2, fl);
    }
    // washing line from the balcony to the neighbour on the left
    let mut r = Rng::new(42);
    s += &laundry(&mut r, (x0 + 8.0, fy + 18.0), (x0 - 150.0, fy - 10.0), 18.0);
    // side wall: a small window and the hanging sign on its iron bracket
    let q = |a: f32, v: f32| (x1 + dx * a, yt + dy * a + v);
    s += &el(&poly_d(&[q(0.4, 60.0), q(0.62, 60.0), q(0.62, 120.0), q(0.4, 120.0)], true), &sc.glass.clone());
    s += &el(&poly_d(&[q(0.28, 60.0), q(0.4, 60.0), q(0.4, 120.0), q(0.28, 120.0)], true), &mix(b.shutter, &side_col, 0.2));
    s += &el(&poly_d(&[q(0.62, 60.0), q(0.74, 60.0), q(0.74, 120.0), q(0.62, 120.0)], true), &mix(b.shutter, &side_col, 0.2));
    let (sx, sy) = (x1 + 6.0, mid - 40.0);
    s += &line(&format!("M{} {}h66M{} {}l30 -14", n(sx - 6.0), n(sy), n(sx), n(sy + 14.0)), "#2c2b29", 2.5);
    s += &line(&format!("M{} {}v10M{} {}v10", n(sx + 22.0), n(sy), n(sx + 52.0), n(sy)), "#2c2b29", 1.4);
    let sign = (sx + 37.0, sy + 34.0);
    s += &ell(sign, 30.0, 22.0, "#2f4a33");
    s += &ell(sign, 26.5, 18.5, "#efe0bc");
    s += &format!(r##"<ellipse cx="{}" cy="{}" rx="23" ry="15.5" fill="none" stroke="#b08a3c" stroke-width="1.2"/>"##, n(sign.0), n(sign.1));
    // the painted cup with its steam
    let (cx, cy) = (sign.0, sign.1 + 3.0);
    s += &el(&format!("M{} {}h20q-1 11-10 11q-9 0-10-11Z", n(cx - 10.0), n(cy - 4.0)), "#6b3a22");
    s += &format!(r##"<path d="M{} {}q7 0 6 5q-1 4-6 3" fill="none" stroke="#6b3a22" stroke-width="1.8"/>"##, n(cx + 9.0), n(cy - 2.0));
    s += &ell((cx, cy + 8.0), 15.0, 2.2, "#8a5a36");
    s += &line_a(&format!("M{} {}q-3 -4 0 -7q3 -3 0 -6M{} {}q-3 -4 0 -7q3 -3 0 -6", n(cx - 3.0), n(cy - 7.0), n(cx + 4.0), n(cy - 7.0)), "#8a5a36", 1.3, 0.8);
    s
}

/// Tables, chairs, cards and cups, the gas lamp and the plants on the café's terrace.
fn cafe_terrace(sc: &mut Scene, b: &House) {
    let yb = b.y;
    for (k, x) in [b.x + 70.0, b.x + 250.0, b.x + 420.0].into_iter().enumerate() {
        let y = yb + 52.0 + (k % 2) as f32 * 14.0;
        bistro(sc, x, y, k == 1);
    }
    // gas lamp at the corner of the square
    gas_lamp(sc, b.x + b.w + 78.0, yb + 58.0, false);
    // pots of geraniums and basil along the wall
    let mut s = String::new();
    for i in 0..9 {
        let x = b.x + 18.0 + i as f32 * 58.0;
        if (x - (b.x + 437.0)).abs() < 30.0 {
            continue;
        }
        let fl = if i % 3 == 2 { "" } else { "#cc2f3a" };
        pot_plant(sc, &mut s, x, yb + 6.0, 1.4, fl);
    }
    sc.put(yb + 6.0, s);
    // a lemon tree in a big pot at the corner
    let (lx, ly) = (b.x - 30.0, yb + 40.0);
    let mut s = String::new();
    s += &el(&poly_d(&[(lx - 18.0, ly - 26.0), (lx + 18.0, ly - 26.0), (lx + 13.0, ly), (lx - 13.0, ly)], true), "#b4592f");
    s += &rect(lx - 19.0, ly - 29.0, 38.0, 5.0, "#c8703f");
    s += &line(&format!("M{} {}V{}", n(lx), n(ly - 28.0), n(ly - 60.0)), "#6b4a36", 3.0);
    let pts = blob(&mut sc.rng, (lx, ly - 80.0), 34.0, 28.0, 10, 0.18);
    s += &el(&smooth_d(&pts, true), "#3e6a30");
    let pts = blob(&mut sc.rng, (lx + 6.0, ly - 88.0), 24.0, 17.0, 9, 0.2);
    s += &el(&smooth_d(&pts, true), "#5f8c3e");
    for _ in 0..10 {
        let p = (lx + sc.rng.r(-26.0, 26.0), ly - 80.0 + sc.rng.r(-20.0, 20.0));
        s += &ell(p, 4.0, 3.2, "#f2d23a");
    }
    sc.blot((lx - 20.0, ly - 4.0), 34.0, 10.0);
    sc.put(ly, s);
}

/// Round marble bistro table with two bentwood chairs; the card table carries a game in
/// progress and two espresso cups.
fn bistro(sc: &mut Scene, x: f32, y: f32, cards: bool) {
    sc.blot((x - 16.0, y + 2.0), 46.0, 12.0);
    let mut s = String::new();
    let chair = |s: &mut String, cx: f32, cy: f32, flip: f32| {
        // legs, seat, round back
        *s += &line(&format!("M{} {}l{} 22M{} {}l{} 22", n(cx - 9.0), n(cy), n(-2.0 * flip), n(cx + 9.0), n(cy), n(2.0 * flip)), "#3a2a1e", 2.0);
        *s += &ell((cx, cy), 13.0, 5.0, "#6b4a30");
        *s += &format!(r##"<path d="M{} {}q0 -30 {} -30q{} 0 {} 30" fill="none" stroke="#4a3322" stroke-width="2.6"/>"##, n(cx - 11.0), n(cy - 2.0), n(11.0), n(11.0), n(11.0));
    };
    chair(&mut s, x - 44.0, y - 12.0, -1.0);
    chair(&mut s, x + 44.0, y - 10.0, 1.0);
    // pedestal and top
    s += &line(&format!("M{} {}V{}M{} {}h20", n(x), n(y + 22.0), n(y - 16.0), n(x - 10.0), n(y + 22.0)), "#2c2b29", 3.0);
    s += &ell((x, y - 17.0), 30.0, 11.0, "#c9c3b8");
    s += &ell((x, y - 19.0), 30.0, 11.0, "#f1ece2");
    s += &ell((x - 8.0, y - 22.0), 14.0, 3.5, "#ffffff");
    if cards {
        // a fan of cards in the middle, a small pile, two cups on saucers
        for (k, ang) in [-24.0f32, -8.0, 8.0, 24.0].iter().enumerate() {
            let a = ang.to_radians();
            let (cx, cy) = (x - 6.0 + k as f32 * 3.0, y - 21.0);
            let (u, v) = ((a.cos() * 4.5, a.sin() * 1.6), (a.sin() * 7.0, -a.cos() * 3.0));
            let q = [(cx - u.0 - v.0, cy - u.1 - v.1), (cx + u.0 - v.0, cy + u.1 - v.1), (cx + u.0 + v.0, cy + u.1 + v.1), (cx - u.0 + v.0, cy - u.1 + v.1)];
            s += &format!(r##"<path d="{}" fill="#fbf6ea" stroke="#8a7a60" stroke-width="0.6"/>"##, poly_d(&q, true));
            s += &circ((cx, cy - 1.0), 1.1, if k % 2 == 0 { "#b8322e" } else { "#c9a24a" });
        }
        s += &rect(x + 10.0, y - 24.0, 9.0, 5.0, "#7a2a2a");
        s += &rect(x + 10.0, y - 25.5, 9.0, 1.5, "#fbf6ea");
        for (cx, cy) in [(x - 20.0, y - 18.0), (x + 18.0, y - 15.0)] {
            s += &ell((cx, cy), 6.0, 2.4, "#e8e2d6");
            s += &el(&format!("M{} {}h7q0 5 -3.5 5q-3.5 0 -3.5 -5Z", n(cx - 3.5), n(cy - 5.0)), "#fbf8f0");
            s += &ell((cx, cy - 5.0), 3.5, 1.2, "#3a2014");
        }
        s += &line_a(&format!("M{} {}q-3 -5 0 -9q3 -4 0 -8", n(x + 18.0), n(y - 22.0)), "#ffffff", 1.3, 0.6);
    } else {
        s += &ell((x + 8.0, y - 20.0), 5.0, 2.0, "#e8e2d6");
        s += &el(&format!("M{} {}h6q0 4 -3 4q-3 0 -3 -4Z", n(x + 5.0), n(y - 24.0)), "#fbf8f0");
        s += &format!(r##"<path d="M{} {}l6 -2v-10" fill="none" stroke="#9fb8bf" stroke-width="2.4"/>"##, n(x - 12.0), n(y - 21.0));
    }
    sc.put(y, s);
}

/// Cast-iron gas lamp post with its glazed lantern.
fn gas_lamp(sc: &mut Scene, x: f32, y: f32, lit: bool) {
    let h = 120.0;
    sc.blot((x + sc.light.shadow.0 * 50.0, y + sc.light.shadow.1 * 20.0), 30.0, 7.0);
    let mut s = String::new();
    let iron = "#2a2c2a";
    s += &el(&poly_d(&[(x - 9.0, y), (x + 9.0, y), (x + 5.0, y - 18.0), (x - 5.0, y - 18.0)], true), iron);
    s += &line(&format!("M{} {}V{}", n(x), n(y - 18.0), n(y - h + 12.0)), iron, 4.5);
    s += &line(&format!("M{} {}h16M{} {}v-4", n(x - 8.0), n(y - h + 18.0), n(x), n(y - h + 18.0)), iron, 2.0);
    let glass = if lit { "#ffe2a0" } else { "#d8dcd2" };
    if lit {
        let g = sc.radb((0.5, 0.5), 0.5, &[(0.0, "#ffd890", 0.65), (1.0, "#ffd890", 0.0)]);
        s += &ell((x, y - h), 46.0, 46.0, &g);
    }
    s += &el(&poly_d(&[(x - 10.0, y - h - 12.0), (x + 10.0, y - h - 12.0), (x + 6.0, y - h + 12.0), (x - 6.0, y - h + 12.0)], true), glass);
    s += &line(&poly_d(&[(x - 10.0, y - h - 12.0), (x - 6.0, y - h + 12.0)], false), iron, 1.4);
    s += &line(&poly_d(&[(x + 10.0, y - h - 12.0), (x + 6.0, y - h + 12.0)], false), iron, 1.4);
    s += &el(&format!("M{} {}h28l-14 -12Z", n(x - 14.0), n(y - h - 12.0)), iron);
    s += &circ((x, y - h - 26.0), 3.0, iron);
    sc.put(y, s);
}

/// Neapolitan houses filling the town around the street, the domed church, the hill pines.
fn naples_town(sc: &mut Scene) {
    let walls = ["#e3c28a", "#d9a46a", "#e8d3a8", "#cf8f6a", "#e6b778", "#d7c3a0", "#c97f5e", "#efe0c0", "#dcb070"];
    let shut = ["#3f6b44", "#4c7a58", "#5b6e7a", "#6b4a32", "#3f6b44"];
    // the church with its majolica dome
    church_dome(sc, 300.0, 1070.0);
    // rows of houses
    let rows: [(f32, f32, f32); 8] = [(-20.0, 520.0, 980.0), (-20.0, 560.0, 1110.0), (-20.0, 480.0, 1250.0), (-20.0, 470.0, 1390.0), (-20.0, 380.0, 1530.0), (690.0, 1090.0, 1600.0), (1450.0, 1980.0, 1040.0), (850.0, 1250.0, 260.0)];
    for (x0, x1, y) in rows {
        let mut x = x0;
        while x < x1 {
            let w = sc.rng.r(80.0, 150.0);
            let floors = 2 + sc.rng.i(3) as u32;
            let h = floors as f32 * sc.rng.r(42.0, 50.0) + 12.0;
            let yb = y + sc.rng.r(-8.0, 8.0);
            let roof = match sc.rng.i(3) {
                0 => Roof::Flat,
                1 => Roof::Gable(sc.rng.r(22.0, 34.0)),
                _ => Roof::Hip(sc.rng.r(22.0, 34.0)),
            };
            let tile = if roof == Roof::Flat { "#cdbb98" } else { "#b8603a" };
            let hb = House {
                x,
                y: yb,
                w,
                h,
                d: sc.rng.r(90.0, 130.0),
                wall: walls[sc.rng.i(walls.len())],
                trim: "#efe2c4",
                roof,
                tile,
                floors,
                bays: (w / 42.0).max(2.0) as u32,
                shutter: shut[sc.rng.i(shut.len())],
                fine: true,
            };
            if sc.free(hb.bounds(), 6.0) {
                let s = house(sc, &hb);
                sc.take(hb.bounds());
                sc.put(hb.y, s);
            }
            x += w + sc.rng.r(14.0, 34.0);
        }
    }
    // stone pines and cypresses on the hill, a few in the town
    for (x, y, s) in [(1500.0, 300.0, 70.0), (1640.0, 420.0, 84.0), (1800.0, 260.0, 76.0), (1560.0, 640.0, 64.0), (1760.0, 600.0, 90.0), (1880.0, 760.0, 60.0), (1450.0, 820.0, 58.0), (130.0, 860.0, 62.0), (980.0, 1300.0, 56.0)] {
        if sc.free([x - s, y - s * 1.9, x + s, y], 0.0) {
            stone_pine(sc, x, y, s);
            sc.take([x - s * 0.3, y - s * 1.9, x + s * 0.3, y]);
        }
    }
    for (x, y) in [(1690.0, 230.0), (1720.0, 236.0), (1600.0, 520.0), (1900.0, 500.0)] {
        cypress(sc, x, y, 90.0);
    }
}

/// Small baroque church with a dome of yellow and green majolica tiles.
fn church_dome(sc: &mut Scene, x: f32, y: f32) {
    let b = House {
        x: x - 90.0,
        y,
        w: 180.0,
        h: 150.0,
        d: 160.0,
        wall: "#efe0c2",
        trim: "#f6ecd6",
        roof: Roof::Gable(36.0),
        tile: "#b8603a",
        floors: 1,
        bays: 1,
        shutter: "",
        fine: true,
    };
    if !sc.free(b.bounds(), 0.0) {
        return;
    }
    let mut s = house(sc, &b);
    let (dx, dy) = b.depth();
    // drum and dome behind the façade's gable
    let (cx, cy) = (x + dx * 0.6, y - b.h + dy * 0.6 - 20.0);
    s += &rect(cx - 46.0, cy - 40.0, 92.0, 44.0, "#e8d6b4");
    for i in 0..6 {
        s += &el(&format!("M{} {}v-18a5 5 0 0 1 10 0v18Z", n(cx - 40.0 + i as f32 * 15.0), n(cy - 8.0)), "#3d4650");
    }
    let dome = format!("M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z", n(cx - 50.0), n(cy - 40.0), n(cx - 50.0), n(cy - 110.0), n(cx - 10.0), n(cy - 120.0), n(cx), n(cy - 122.0), n(cx + 10.0), n(cy - 120.0), n(cx + 50.0), n(cy - 110.0), n(cx + 50.0), n(cy - 40.0));
    let dg = sc.linb((0.0, 0.0), (1.0, 0.0), &[(0.0, "#2f6a4a", 1.0), (0.55, "#d8b23e", 1.0), (0.8, "#f2d66a", 1.0), (1.0, "#3f7a52", 1.0)]);
    s += &el(&dome, &dg);
    // majolica bands
    let mut ribs = String::new();
    for i in 1..8 {
        let t = i as f32 / 8.0;
        let xr = cx - 50.0 + 100.0 * t;
        let _ = write!(ribs, "M{} {}Q{} {} {} {}", n(xr), n(cy - 40.0), n(cx + (xr - cx) * 0.9), n(cy - 108.0), n(cx), n(cy - 122.0));
    }
    s += &line_a(&ribs, "#2a4a36", 2.0, 0.7);
    s += &dash(&format!("M{} {}Q{} {} {} {}", n(cx - 48.0), n(cy - 70.0), n(cx), n(cy - 82.0), n(cx + 48.0), n(cy - 70.0)), "#2f6a4a", 7.0, 7.0, 7.0);
    s += &rect(cx - 7.0, cy - 145.0, 14.0, 24.0, "#efe0c2");
    s += &el(&format!("M{} {}q7 -14 14 0Z", n(cx - 7.0), n(cy - 145.0)), "#d8b23e");
    s += &line(&format!("M{} {}v-14M{} {}h8", n(cx), n(cy - 152.0), n(cx - 4.0), n(cy - 160.0)), "#5a4218", 1.6);
    // the doorway and rose window of the façade
    s += &el(&format!("M{} {}v-50a16 16 0 0 1 32 0v50Z", n(x - 16.0), n(y)), "#5a3a28");
    s += &circ((x, y - 98.0), 13.0, "#d9c39a");
    s += &circ((x, y - 98.0), 9.0, "#3d4650");
    sc.take(b.bounds());
    sc.put(y, s);
}

/// Morning light over the whole region: the warm glow rising from the bay, a little haze.
fn naples_light(sc: &mut Scene) {
    let sun = sc.rad((1900.0, 1250.0), 1300.0, 1000.0, &[(0.0, "#ffcf8a", 0.32), (0.5, "#ffc890", 0.12), (1.0, "#ffc890", 0.0)]);
    sc.air += &rect(0.0, 0.0, W, H, &sun);
    let cool = sc.rad((0.0, 300.0), 900.0, 900.0, &[(0.0, "#5a6a9a", 0.12), (1.0, "#5a6a9a", 0.0)]);
    sc.air += &rect(0.0, 0.0, W, H, &cool);
}
