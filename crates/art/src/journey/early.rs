//! Journey regions 0 to 4, the lower half of the climb: the Naples corner café at dawn, the
//! Genoa harbour tavern, the vineyard terrace of Serra Gaúcha, the Rio carnival hall at sunset
//! and the Buenos Aires grand hotel at dusk.
//!
//! Every region is assembled by a [`Scene`]: flat ground layers first (terrain, water, the
//! paved path and its landings, cast shadows), then upright objects (buildings, trees, props)
//! sorted by the y of their base so nearer things overlap farther ones, then the light of the
//! hour, and last the faded top and bottom bands. Repetitive textures (paving, roof tiles,
//! vine rows, whole streets of houses) come from a small deterministic random generator, so
//! the art is identical on every run.
//!
//! Rendering cost matters (the game rasterizes a region at screen width on a worker thread):
//! large areas are filled with flat colours, gradients are kept to small shapes, and there is
//! no clipping and no filter.

use std::f32::consts::TAU;
use std::fmt::Write;

use super::{
    GROUND, Life, OVERLAP, REGION_H, REGION_W, STOP_T, bezier, in_seam, note, note_flat,
    note_water, note_water_except, path, path_d, point, venue_area,
};
use crate::doc;
use crate::kit::f;
use crate::leagues::mix;

type P = (f32, f32);
/// Screen box [x0, y0, x1, y1].
type B = [f32; 4];

const W: f32 = REGION_W;
const H: f32 = REGION_H;
/// Half width of the paved path, without its edging.
const HW: f32 = 50.0;
/// Radius of the round landing around each stage stop.
const LAND: f32 = 70.0;

pub(super) fn region(n: u8) -> String {
    match n {
        0 => naples(),
        1 => genoa(),
        2 => vineyard(),
        3 => rio(),
        _ => buenos_aires(),
    }
}

// ───────────────────────── numbers, randomness, path data ─────────────────────────

/// Compact coordinate: one decimal at most.
fn n(v: f32) -> String {
    let r = (v * 10.0).round();
    if r % 10.0 == 0.0 {
        format!("{}", (r / 10.0) as i32)
    } else {
        format!("{:.1}", r / 10.0)
    }
}

/// Whole-unit coordinate, for large organic shapes.
fn ni(v: f32) -> i32 {
    v.round() as i32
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

fn overlap(a: B, b: B) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// Polyline (or polygon) path data, in whole units.
fn poly_d(p: &[P], close: bool) -> String {
    let mut d = String::with_capacity(p.len() * 10);
    for (i, q) in p.iter().enumerate() {
        let _ = write!(
            d,
            "{}{} {}",
            if i == 0 {
                "M"
            } else if i == 1 {
                "L"
            } else {
                " "
            },
            ni(q.0),
            ni(q.1)
        );
    }
    if close {
        d.push('Z');
    }
    d
}

/// Closed polygon in whole units with relative moves: compact for the many small stones and
/// planks of a paving.
fn rel_d(p: &[P]) -> String {
    let (mut x, mut y) = (ni(p[0].0), ni(p[0].1));
    let mut d = format!("M{x} {y}l");
    for (i, q) in p[1..].iter().enumerate() {
        let (qx, qy) = (ni(q.0), ni(q.1));
        let (dx, dy) = (qx - x, qy - y);
        let _ = write!(
            d,
            "{}{dx}{}{dy}",
            if i > 0 && dx >= 0 { " " } else { "" },
            if dy >= 0 { " " } else { "" }
        );
        (x, y) = (qx, qy);
    }
    d.push('z');
    d
}

/// Polygon path data with one decimal, for small precise shapes.
fn fine_d(p: &[P]) -> String {
    let mut d = String::with_capacity(p.len() * 12);
    for (i, q) in p.iter().enumerate() {
        let _ = write!(
            d,
            "{}{} {}",
            if i == 0 {
                "M"
            } else if i == 1 {
                "L"
            } else {
                " "
            },
            n(q.0),
            n(q.1)
        );
    }
    d.push('Z');
    d
}

/// Smooth curve through the points (Catmull-Rom turned into cubic Béziers), in whole units.
fn smooth_d(p: &[P], close: bool) -> String {
    let k = p.len() as isize;
    let get = |i: isize| {
        if close {
            p[i.rem_euclid(k) as usize]
        } else {
            p[i.clamp(0, k - 1) as usize]
        }
    };
    let mut d = format!("M{} {}", ni(p[0].0), ni(p[0].1));
    let segs = if close { k } else { k - 1 };
    for i in 0..segs {
        let (a, b, c, e) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let c1 = (b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0);
        let c2 = (c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0);
        let _ = write!(
            d,
            "C{} {} {} {} {} {}",
            ni(c1.0),
            ni(c1.1),
            ni(c2.0),
            ni(c2.1),
            ni(c.0),
            ni(c.1)
        );
    }
    if close {
        d.push('Z');
    }
    d
}

/// Points along the smooth curve through `p` (the one [`smooth_d`] draws), `per` to a span.
fn curve(p: &[P], per: usize) -> Vec<P> {
    let k = p.len() as isize;
    let get = |i: isize| p[i.clamp(0, k - 1) as usize];
    let mut out = vec![p[0]];
    for i in 0..k - 1 {
        let (a, b, c, e) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let c1 = (b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0);
        let c2 = (c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0);
        out.extend((1..=per).map(|j| bezier([b, c1, c2, c], j as f32 / per as f32)));
    }
    out
}

/// The polyline `p` moved `o` to the right of its direction of travel.
fn offset(p: &[P], o: f32) -> Vec<P> {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
            let l = dist(a, b).max(1e-4);
            (p[i].0 - (b.1 - a.1) / l * o, p[i].1 + (b.0 - a.0) / l * o)
        })
        .collect()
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

/// Lines across a quad `[a, b, c, d]` (a-b the near edge, d-c the far edge): `nu` lines from
/// the near edge to the far edge and `nv` lines parallel to the near edge.
fn quad_lines(q: [P; 4], nu: usize, nv: usize) -> String {
    let mut d = String::new();
    for i in 1..nu {
        let t = i as f32 / nu as f32;
        d += &poly_d(&[lerp(q[0], q[1], t), lerp(q[3], q[2], t)], false);
    }
    for j in 1..nv {
        let t = j as f32 / nv as f32;
        d += &poly_d(&[lerp(q[0], q[3], t), lerp(q[1], q[2], t)], false);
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
        let it: Vec<P> = if pass == 0 {
            p.clone()
        } else {
            p.iter().rev().copied().collect()
        };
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

/// Splits a polyline into the runs of points that satisfy `keep`.
fn runs(p: &[P], keep: impl Fn(P) -> bool) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for q in p {
        if keep(*q) {
            cur.push(*q);
        } else if cur.len() > 1 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.clear();
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// Circle as a closed polyline.
fn ring_pts(c: P, r: f32, k: usize) -> Vec<P> {
    (0..=k)
        .map(|i| i as f32 / k as f32 * TAU)
        .map(|a| (c.0 + r * a.cos(), c.1 + r * a.sin()))
        .collect()
}

// ───────────────────────── SVG elements ─────────────────────────

fn el(d: &str, fill: &str) -> String {
    format!(r#"<path d="{d}" fill="{fill}"/>"#)
}

fn el_a(d: &str, fill: &str, op: f32) -> String {
    format!(r#"<path d="{d}" fill="{fill}" fill-opacity="{}"/>"#, f(op))
}

/// Stroked line with round caps (a zero-length segment makes a dot).
fn line(d: &str, color: &str, w: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round"/>"#,
        n(w)
    )
}

fn line_a(d: &str, color: &str, w: f32, op: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-opacity="{}"/>"#,
        n(w),
        f(op)
    )
}

/// Dashed stroke (slats, railings, joints: a wide dashed line is a row of bars).
fn dash(d: &str, color: &str, w: f32, on: f32, off: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-dasharray="{} {}"/>"#,
        n(w),
        n(on),
        n(off)
    )
}

fn rect(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}"/>"#,
        n(x),
        n(y),
        n(w),
        n(h)
    )
}

fn ell(c: P, rx: f32, ry: f32, fill: &str) -> String {
    format!(
        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}"/>"#,
        n(c.0),
        n(c.1),
        n(rx),
        n(ry)
    )
}

fn ell_a(c: P, rx: f32, ry: f32, fill: &str, op: f32) -> String {
    format!(
        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}" fill-opacity="{}"/>"#,
        n(c.0),
        n(c.1),
        n(rx),
        n(ry),
        f(op)
    )
}

/// Instance of a reusable drawing, scaled about its origin.
fn use_scaled(id: &str, x: f32, y: f32, s: f32) -> String {
    format!(
        r##"<use href="#{id}" transform="translate({} {}) scale({})"/>"##,
        n(x),
        n(y),
        f(s)
    )
}

/// Instance of a reusable drawing.
fn use_at(id: &str, x: f32, y: f32) -> String {
    format!(r##"<use href="#{id}" x="{}" y="{}"/>"##, n(x), n(y))
}

fn circ(c: P, r: f32, fill: &str) -> String {
    format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#,
        n(c.0),
        n(c.1),
        n(r)
    )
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
    region: u8,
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
            p.push(lerp(
                dense[j],
                dense[j + 1],
                ((s - cum[j]) / seg).clamp(0.0, 1.0),
            ));
        }
        let t = (0..p.len())
            .map(|i| {
                let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
                let l = dist(a, b).max(1e-4);
                ((b.0 - a.0) / l, (b.1 - a.1) / l)
            })
            .collect();
        Track {
            p,
            t,
            step,
            len,
            region,
        }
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

    /// Distance from the path's centreline to a box.
    fn box_dist(&self, b: B) -> f32 {
        self.p
            .iter()
            .map(|p| {
                let dx = (b[0] - p.0).max(p.0 - b[2]).max(0.0);
                let dy = (b[1] - p.1).max(p.1 - b[3]).max(0.0);
                (dx * dx + dy * dy).sqrt()
            })
            .fold(f32::MAX, f32::min)
    }

    /// Arc length of the centreline point nearest to `q`.
    fn s_at(&self, q: P) -> f32 {
        let i = (0..self.p.len())
            .min_by(|a, b| dist(self.p[*a], q).total_cmp(&dist(self.p[*b], q)))
            .unwrap_or(0);
        i as f32 * self.step
    }

    /// Offset line `o` to the right, between arc lengths `s0` and `s1`.
    fn edge(&self, o: f32, (s0, s1): (f32, f32)) -> Vec<P> {
        let k = ((s1 - s0) / 12.0).ceil().max(1.0) as usize;
        (0..=k)
            .map(|i| self.map(s0 + (s1 - s0) * i as f32 / k as f32, o))
            .collect()
    }

    /// Outline of the band `o` to each side of the centreline between arc lengths `s0` and `s1`.
    fn band(&self, o: f32, span: (f32, f32)) -> Vec<P> {
        let mut v = self.edge(-o, span);
        v.extend(self.edge(o, span).into_iter().rev());
        v
    }

    /// The whole path, running a little beyond both edges of the region.
    fn full(&self) -> (f32, f32) {
        (-80.0, self.len + 80.0)
    }

    /// The exact centreline, extended past both edges, for wide strokes.
    fn stroke_d(&self) -> String {
        let p = path(self.region);
        format!(
            "M{} {}L{}L{} -80",
            n(p[0][0].0),
            H + 80.0,
            &path_d(self.region)[1..],
            n(p[2][3].0)
        )
    }
}

/// The edging of a paved path: kerb stones (or verge) and the bed the paving lies on.
struct Edging {
    /// Width of the kerb band on each side.
    kerb: f32,
    stone: &'static str,
    /// Joint lines between kerb stones, every `every` units.
    joint: &'static str,
    every: f32,
    /// The bed seen between paving stones.
    bed: &'static str,
    /// Light catching the inner edge of the kerb.
    lip: &'static str,
}

impl Scene {
    /// Shadowed rim, kerb band and bed of the path and its landings, plus extra paved areas
    /// (squares joining the path), drawn under the paving texture. `spans` are the stretches
    /// of the path (by arc length) paved this way.
    fn pave_base(&mut self, e: &Edging, squares: &[Vec<P>], spans: &[(f32, f32)]) {
        let full = spans.len() == 1 && spans[0].0 <= 0.0 && spans[0].1 >= self.track.len;
        let d = self.track.stroke_d();
        // the band `o` to each side, as one wide stroke or as filled outlines
        let band = |tr: &Track, o: f32, color: &str, op: f32| {
            if full {
                line_a(&d, color, o * 2.0, op)
            } else {
                let d: String = spans
                    .iter()
                    .map(|sp| poly_d(&tr.band(o, *sp), true))
                    .collect();
                el_a(&d, color, op)
            }
        };
        let stops = self.stops_in(spans);
        let out = HW + e.kerb;
        let mut g = band(&self.track, out + 7.0, self.light.shade, 0.2);
        for s in &stops {
            g += &format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="{}" fill-opacity="0.2"/>"#,
                n(s.0),
                n(s.1),
                n(LAND + e.kerb + 7.0),
                self.light.shade
            );
        }
        g += &band(&self.track, out, e.stone, 1.0);
        for s in &stops {
            g += &circ(*s, LAND + e.kerb, e.stone);
        }
        for q in squares {
            g += &format!(
                r#"<path d="{}" fill="{}" stroke="{}" stroke-width="{}" stroke-linejoin="round"/>"#,
                poly_d(q, true),
                e.bed,
                e.stone,
                n(e.kerb * 2.0)
            );
        }
        g += &band(&self.track, HW, e.bed, 1.0);
        for s in &stops {
            g += &circ(*s, LAND, e.bed);
        }
        self.ground += &g;
    }

    /// The stops whose arc length falls in one of `spans`.
    fn stops_in(&self, spans: &[(f32, f32)]) -> Vec<P> {
        let len = self.track.len;
        STOP_T
            .iter()
            .zip(self.stops)
            .filter(|(t, _)| spans.iter().any(|sp| (sp.0..=sp.1).contains(&(*t * len))))
            .map(|(_, p)| p)
            .collect()
    }

    /// Kerb joints and the light inner lip, following the outline of the path, its landings and
    /// its squares, drawn over the paving texture.
    fn pave_edges(&mut self, e: &Edging, squares: &[Vec<P>], spans: &[(f32, f32)]) {
        let stops = self.stops;
        let off_land = |p: P| stops.iter().all(|s| dist(*s, p) > LAND - 1.0);
        let off_sq = |p: P| !squares.iter().any(|q| inside(q, p));
        let mut joints = String::new();
        let mut lips = String::new();
        let mut inner = String::new();
        for side in [-1.0, 1.0] {
            for sp in spans {
                for (o, out) in [
                    (HW + e.kerb * 0.5, &mut joints),
                    (HW + 0.5, &mut lips),
                    (HW - 2.5, &mut inner),
                ] {
                    for r in runs(&self.track.edge(side * o, *sp), |p| {
                        off_land(p) && off_sq(p)
                    }) {
                        *out += &poly_d(&r, false);
                    }
                }
            }
        }
        let track = &self.track;
        let off_band = |p: P| track.dist(p) > HW + 1.0;
        for s in self.stops_in(spans) {
            for r in runs(&ring_pts(s, LAND + e.kerb * 0.5, 90), |p| {
                off_band(p) && off_sq(p)
            }) {
                joints += &poly_d(&r, false);
            }
            for r in runs(&ring_pts(s, LAND + 0.5, 90), |p| off_band(p) && off_sq(p)) {
                lips += &poly_d(&r, false);
            }
            for r in runs(&ring_pts(s, LAND - 2.5, 90), |p| off_band(p) && off_sq(p)) {
                inner += &poly_d(&r, false);
            }
        }
        for q in squares {
            let mut ring = q.clone();
            ring.push(q[0]);
            let dense: Vec<P> = ring
                .windows(2)
                .flat_map(|w| (0..12).map(move |i| lerp(w[0], w[1], i as f32 / 12.0)))
                .collect();
            for r in runs(&dense, |p| off_band(p) && off_land(p)) {
                lips += &poly_d(&r, false);
            }
        }
        self.ground += &dash(&joints, e.joint, e.kerb, 1.4, e.every);
        self.ground += &line_a(&inner, self.light.shade, 3.0, 0.35);
        self.ground += &line_a(&lips, e.lip, 1.8, 0.7);
    }
}

/// The paving of a side street.
struct Paving {
    stone: &'static str,
    kerb: &'static str,
    joint: &'static str,
    /// Distance between the joints across the street (none on beaten earth: 0).
    course: f32,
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
    /// Footprints already used on the ground.
    taken: Vec<B>,
    /// Screen areas nothing in front may cover (the venue, landmarks), with their base y.
    keep: Vec<(B, f32)>,
    rng: Rng,
    /// Reusable drawings (`<use>` targets) and shared gradients, by key.
    syms: std::collections::HashMap<String, String>,
    /// Shared gradients, created once.
    ao: String,
    glass: String,
    glow: String,
    soft_shadow: String,
    /// The shading of a canvas awning seen from above: dark under the wall, light at its edge.
    canvas: String,
    /// Whether a row of houses shades a lane at its doors (not where streets are laid out).
    lanes: bool,
    /// How lived-in the roofs are: the chance of washing and pots on a terrace roof (and a
    /// sixth of it, of a chimney smoking).
    roof_life: f32,
}

type Stop<'a> = (f32, &'a str, f32);

fn stops(st: &[Stop]) -> String {
    let mut s = String::new();
    for (o, c, a) in st {
        if *a < 1.0 {
            let _ = write!(
                s,
                r#"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"#,
                f(*o),
                f(*a)
            );
        } else {
            let _ = write!(s, r#"<stop offset="{}" stop-color="{c}"/>"#, f(*o));
        }
    }
    s
}

impl Scene {
    fn new(n: u8, light: Light, base: &str) -> Scene {
        let stops = STOP_T.map(|t| point(n, t));
        let mut sc = Scene {
            n,
            light,
            defs: String::new(),
            ground: rect(-10.0, -10.0, W + 20.0, H + 20.0, base),
            shadows: String::new(),
            soft: String::new(),
            items: Vec::new(),
            air: String::new(),
            ids: 0,
            track: Track::new(n),
            stops,
            taken: Vec::new(),
            keep: Vec::new(),
            rng: Rng::new(n as u64 * 7919 + 17),
            syms: std::collections::HashMap::new(),
            ao: String::new(),
            glass: String::new(),
            glow: String::new(),
            soft_shadow: String::new(),
            canvas: String::new(),
            lanes: true,
            roof_life: 0.0,
        };
        sc.ao = sc.linb(
            (0.0, 0.0),
            (0.0, 1.0),
            &[
                (0.0, "#fff4dc", 0.12),
                (0.3, "#fff4dc", 0.0),
                (0.82, "#1a1208", 0.0),
                (1.0, "#1a1208", 0.3),
            ],
        );
        sc.glass = sc.linb(
            (0.0, 0.0),
            (0.3, 1.0),
            &[
                (0.0, "#9db4bd", 1.0),
                (0.45, "#41525d", 1.0),
                (1.0, "#222c34", 1.0),
            ],
        );
        sc.glow = sc.radb(
            (0.5, 0.75),
            0.9,
            &[
                (0.0, "#fff0b8", 1.0),
                (0.5, "#f5b955", 1.0),
                (1.0, "#b8692a", 1.0),
            ],
        );
        sc.soft_shadow = sc.radb(
            (0.5, 0.5),
            0.5,
            &[
                (0.0, light.shade, light.shade_a * 1.3),
                (0.6, light.shade, light.shade_a * 0.8),
                (1.0, light.shade, 0.0),
            ],
        );
        sc.canvas = sc.linb(
            (0.0, 0.0),
            (0.0, 1.0),
            &[
                (0.0, "#2a1810", 0.3),
                (0.45, "#2a1810", 0.0),
                (0.7, "#fff2d8", 0.0),
                (1.0, "#fff2d8", 0.22),
            ],
        );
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

    /// Id of a reusable drawing made once by `make` (drawn around the origin).
    fn sym(&mut self, key: &str, make: impl FnOnce(&mut Scene) -> String) -> String {
        if let Some(id) = self.syms.get(key) {
            return id.clone();
        }
        let body = make(self);
        let id = self.id();
        let _ = write!(self.defs, r#"<g id="{id}">{body}</g>"#);
        self.syms.insert(key.to_string(), id.clone());
        id
    }

    /// Adds an upright object whose base sits at `y` (left out in the faded bands, see
    /// [`in_seam`]).
    fn put(&mut self, y: f32, s: String) {
        if !in_seam(y) {
            self.items.push((y, s));
        }
    }

    /// Hard shadow cast on the ground by a footprint raised to height `h` (none for an object
    /// left out of the faded bands).
    fn cast(&mut self, foot: &[P], h: f32) {
        if in_seam(foot.iter().map(|p| p.1).fold(f32::MIN, f32::max)) {
            return;
        }
        let (sx, sy) = self.light.shadow;
        let mut pts = foot.to_vec();
        pts.extend(foot.iter().map(|p| (p.0 + sx * h, p.1 + sy * h)));
        self.shadows += &poly_d(&hull(pts), true);
    }

    /// Soft round shadow on the ground (trees, lamps, small props).
    fn blot(&mut self, c: P, rx: f32, ry: f32) {
        if in_seam(c.1) {
            return;
        }
        let g = self.soft_shadow.clone();
        self.soft += &ell(c, rx, ry, &g);
    }

    /// The lane a row of houses fronts on, from `x0` to `x1` along their doors at `y`: worn
    /// paving with a kerb that catches the light, running on to the road where it passes near.
    fn lane(&mut self, x0: f32, x1: f32, y: f32) {
        if in_seam(y) || x1 - x0 < 60.0 || !self.lanes {
            return;
        }
        let (mut a, mut b) = (x0 - 12.0, x1 + 12.0);
        for p in self
            .track
            .p
            .iter()
            .filter(|p| (p.1 - (y + 16.0)).abs() < 4.0)
        {
            if p.0 > b && p.0 - b < 220.0 {
                b = p.0 - HW - 6.0;
            } else if p.0 < a && a - p.0 < 220.0 {
                a = p.0 + HW + 6.0;
            }
        }
        let shade = self.light.shade;
        let _ = write!(
            self.ground,
            r#"<rect x="{}" y="{}" width="{}" height="34" rx="14" fill="{shade}" fill-opacity=".11"/>"#,
            n(a),
            n(y - 2.0),
            n(b - a)
        );
        let _ = write!(
            self.ground,
            r#"<rect x="{}" y="{}" width="{}" height="20" rx="9" fill="{shade}" fill-opacity=".08"/>"#,
            n(a + 8.0),
            n(y + 5.0),
            n(b - a - 16.0)
        );
        self.ground += &line_a(
            &format!("M{} {}H{}", n(a + 12.0), n(y + 31.0), n(b - 12.0)),
            "#fff6e0",
            1.6,
            0.2,
        );
    }

    /// Side streets, each along its points and so wide: shaded verges, kerbs, paving with
    /// joints across it and the worn crown. All the kerbs are laid before all the paving, so
    /// streets that meet run into one another. Laid before the main road, which then runs
    /// over their mouths.
    fn streets(&mut self, list: &[(&[P], f32)], p: &Paving) {
        let ds: Vec<(String, f32)> = list
            .iter()
            .map(|(pts, w)| {
                (
                    if pts.len() > 2 {
                        smooth_d(pts, false)
                    } else {
                        poly_d(pts, false)
                    },
                    *w,
                )
            })
            .collect();
        let join = |d: &str, color: &str, w: f32, op: f32| {
            format!(
                r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{}"/>"#,
                n(w),
                f(op)
            )
        };
        for (d, w) in &ds {
            self.ground += &join(d, self.light.shade, w + 16.0, 0.12);
        }
        for (d, w) in &ds {
            self.ground += &join(d, p.kerb, w + 7.0, 1.0);
        }
        for (d, w) in &ds {
            self.ground += &join(d, p.stone, *w, 1.0);
        }
        for (d, w) in &ds {
            if p.course > 0.0 {
                self.ground += &format!(
                    r#"<path d="{d}" fill="none" stroke="{}" stroke-width="{}" stroke-dasharray="1.3 {}" stroke-opacity=".5"/>"#,
                    p.joint,
                    n(w - 3.0),
                    n(p.course)
                );
                self.ground += &line_a(d, p.joint, 1.1, 0.35);
            }
            self.ground += &join(d, "#fff6e0", w * 0.5, 0.09);
        }
    }

    /// One side street (see [`Scene::streets`]).
    fn street(&mut self, pts: &[P], w: f32, p: &Paving) {
        self.streets(&[(pts, w)], p);
    }

    /// A low wall along `pts`, `h` high: its face, the stones of its top catching the light,
    /// and its shadow on the ground. Drawn on the ground: whatever stands before it covers it.
    fn wall(&mut self, pts: &[P], h: f32, stone: &str) {
        let (shx, shy) = self.light.shadow;
        let sh: Vec<P> = pts
            .iter()
            .map(|p| (p.0 + shx * h * 1.6, p.1 + shy * h * 1.6 + 2.0))
            .collect();
        self.ground += &line_a(
            &poly_d(&sh, false),
            self.light.shade,
            6.0,
            self.light.shade_a,
        );
        let top: Vec<P> = pts.iter().map(|p| (p.0, p.1 - h)).collect();
        let mut face = pts.to_vec();
        face.extend(top.iter().rev());
        self.ground += &el(&poly_d(&face, true), &dk(stone, 0.22));
        let d = poly_d(&top, false);
        self.ground += &line(&d, stone, 5.0);
        self.ground += &dash(&d, &dk(stone, 0.3), 5.0, 1.0, 13.0);
        self.ground += &line_a(
            &poly_d(
                &top.iter().map(|p| (p.0, p.1 - 1.8)).collect::<Vec<_>>(),
                false,
            ),
            "#fff6e0",
            1.2,
            0.5,
        );
    }

    /// Painterly patch of flat colour on the ground: a few nested irregular shapes.
    fn patch(&mut self, c: P, rx: f32, ry: f32, color: &str, op: f32) {
        for k in 0..2 {
            let s = 1.0 - k as f32 * 0.35;
            let pts = blob(&mut self.rng, c, rx * s, ry * s, 8, 0.22);
            self.ground += &el_a(&smooth_d(&pts, true), color, op * 0.55);
        }
    }

    /// Can an object covering `vis` on screen and standing on `foot` go here? It must keep
    /// clear of the path and the landings, of other footprints, and must not hide a protected
    /// area behind it.
    fn fits(&self, vis: B, foot: B, margin: f32) -> bool {
        if self.track.box_dist(vis) < HW + 16.0 + margin {
            return false;
        }
        for s in self.stops {
            let dx = (vis[0] - s.0).max(s.0 - vis[2]).max(0.0);
            let dy = (vis[1] - s.1).max(s.1 - vis[3]).max(0.0);
            if (dx * dx + dy * dy).sqrt() < LAND + 16.0 + margin {
                return false;
            }
        }
        if self.taken.iter().any(|t| overlap(foot, *t)) {
            return false;
        }
        !self
            .keep
            .iter()
            .any(|(k, base)| overlap(vis, *k) && foot[3] > *base)
    }

    /// Flagstone texture over the open ground: rows of joints, staggered.
    fn flagstones(&mut self, y0: f32, y1: f32, row: f32, len: f32, joint: &str, op: f32) {
        let mut rows = String::new();
        let mut even = String::new();
        let mut odd = String::new();
        let mut y = y0;
        let mut k = 0;
        while y < y1 {
            let _ = write!(rows, "M-20 {}H1940", n(y));
            let _ = write!(
                if k % 2 == 0 { &mut even } else { &mut odd },
                "M-20 {}H1940",
                n(y + row * 0.5)
            );
            y += row;
            k += 1;
        }
        self.ground += &line_a(&rows, joint, 1.2, op);
        self.ground += &format!(
            r#"<path d="{even}" fill="none" stroke="{joint}" stroke-width="{}" stroke-dasharray="1.2 {}" stroke-opacity="{}"/>"#,
            n(row),
            n(len),
            f(op)
        );
        self.ground += &format!(
            r#"<path d="{odd}" fill="none" stroke="{joint}" stroke-width="{}" stroke-dasharray="1.2 {}" stroke-dashoffset="{}" stroke-opacity="{}"/>"#,
            n(row),
            n(len),
            n(len * 0.5),
            f(op)
        );
    }

    /// The finished document: defs, the faded mask, layers in order, the edge drift towards
    /// the region's ground colour. The first region is the foot of the map: nothing lies
    /// below it, so its bottom edge stays solid.
    fn finish(mut self) -> String {
        let g = GROUND[self.n as usize];
        let e = OVERLAP;
        let foot = self.n == 0;
        let fade_top = self.lin(
            (0.0, 0.0),
            (0.0, e),
            &[(0.0, "#000", 1.0), (1.0, "#fff", 1.0)],
        );
        let fade_bot = if foot {
            "#fff".to_string()
        } else {
            self.lin(
                (0.0, H - e),
                (0.0, H),
                &[(0.0, "#fff", 1.0), (1.0, "#000", 1.0)],
            )
        };
        let band = e * 2.0;
        let drift_top = self.lin(
            (0.0, 0.0),
            (0.0, band),
            &[(0.0, g, 0.92), (0.45, g, 0.45), (1.0, g, 0.0)],
        );
        let drift_bot = self.lin(
            (0.0, H - band),
            (0.0, H),
            &[(0.0, g, 0.0), (0.55, g, 0.45), (1.0, g, 0.92)],
        );
        let m = format!("e{}fade", self.n);
        self.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut body = String::with_capacity(400_000);
        let _ = write!(
            body,
            r##"<defs>{}<mask id="{m}" maskUnits="userSpaceOnUse" x="0" y="0" width="{W}" height="{H}"><rect width="{W}" height="{e}" fill="{fade_top}"/><rect y="{e}" width="{W}" height="{}" fill="#fff"/><rect y="{}" width="{W}" height="{e}" fill="{fade_bot}"/></mask></defs><g mask="url(#{m})">"##,
            self.defs,
            H - 2.0 * e,
            H - e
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
        body += &rect(0.0, 0.0, W, band, &drift_top);
        if !foot {
            body += &rect(0.0, H - band, W, band, &drift_bot);
        }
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
}

impl House {
    /// Horizontal skew of the depth: buildings left of the centre show their right side.
    fn depth(&self) -> P {
        let k = ((960.0 - (self.x + self.w * 0.5)) / 960.0).clamp(-1.0, 1.0) * 0.42;
        (k * self.d, -0.6 * self.d)
    }

    fn roof_h(&self) -> f32 {
        roof_h(self.roof)
    }

    /// Screen box covered by the house.
    fn vis(&self) -> B {
        let (dx, dy) = self.depth();
        [
            self.x + dx.min(0.0) - 8.0,
            self.y - self.h + dy - self.roof_h() - 24.0,
            self.x + self.w + dx.max(0.0) + 8.0,
            self.y,
        ]
    }

    /// Ground footprint.
    fn foot(&self) -> B {
        let (dx, dy) = self.depth();
        [
            self.x + dx.min(0.0),
            self.y + dy,
            self.x + self.w + dx.max(0.0),
            self.y,
        ]
    }
}

/// Window with its stucco surround, glass, shutters (open or closed), and a sill or an iron
/// balcony. Windows of the same make are drawn once and reused.
#[allow(clippy::too_many_arguments)]
fn window(
    sc: &mut Scene,
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    trim: &str,
    shutter: &str,
    balcony: bool,
) {
    let lit = sc.rng.chance(sc.light.lamps);
    let open = sc.rng.chance(0.72);
    let flowers = balcony && sc.rng.chance(0.65);
    let (w, h) = ((w / 4.0).round() * 4.0, (h / 6.0).round() * 6.0);
    let key = format!(
        "w{w}x{h}{trim}{shutter}{}{}{}{}",
        lit as u8, open as u8, balcony as u8, flowers as u8
    );
    let id = sc.sym(&key, |sc| {
        window_body(sc, w, h, trim, shutter, lit, open, balcony, flowers)
    });
    *s += &use_at(&id, x, y);
    // where the lamps are on, some windows live (those whose pane shows)
    if sc.light.lamps > 0.0 && (open || shutter.is_empty()) {
        super::note_window(y + h + 60.0, [x, y, x + w, y + h], lit, 4);
    }
}

#[allow(clippy::too_many_arguments)]
fn window_body(
    sc: &mut Scene,
    w: f32,
    h: f32,
    trim: &str,
    shutter: &str,
    lit: bool,
    open: bool,
    balcony: bool,
    flowers: bool,
) -> String {
    let mut s = String::new();
    let glass = if lit {
        sc.glow.clone()
    } else {
        sc.glass.clone()
    };
    s += &rect(-3.0, -3.0, w + 6.0, h + 5.0, trim);
    s += &rect(0.0, 0.0, w, h, &glass);
    s += &line_a(
        &format!("M{} 0V{}M0 {}H{}", n(w / 2.0), n(h), n(h * 0.42), n(w)),
        &dk(trim, 0.45),
        1.2,
        0.8,
    );
    if !shutter.is_empty() {
        let shut_dk = dk(shutter, 0.35);
        if open {
            let sw = w * 0.5;
            for sx in [-sw - 2.0, w + 2.0] {
                s += &rect(sx, 0.0, sw, h, shutter);
                s += &dash(
                    &format!("M{} 2V{}", n(sx + sw / 2.0), n(h - 2.0)),
                    &shut_dk,
                    sw - 2.0,
                    1.2,
                    2.4,
                );
            }
        } else {
            s += &rect(0.0, 0.0, w, h, shutter);
            s += &dash(
                &format!("M{} 2V{}", n(w / 2.0), n(h - 2.0)),
                &shut_dk,
                w - 3.0,
                1.2,
                2.4,
            );
            s += &line(&format!("M{} 0V{}", n(w / 2.0), n(h)), &shut_dk, 1.0);
        }
    }
    if balcony {
        let (bx0, bx1, by) = (-w * 0.35, w * 1.35, h + 2.0);
        s += &rect(bx0 - 2.0, by - 1.0, bx1 - bx0 + 4.0, 4.0, &dk(trim, 0.25));
        s += &dash(
            &format!("M{} {}H{}", n(bx0), n(by - 7.0), n(bx1)),
            "#2b2a28",
            13.0,
            1.2,
            3.2,
        );
        s += &line(
            &format!("M{} {}H{}", n(bx0), n(by - 14.0), n(bx1)),
            "#2b2a28",
            1.6,
        );
        if flowers {
            pot_plant(sc, &mut s, bx0 + 6.0, by - 1.0, 0.8, "#c8323a");
            pot_plant(sc, &mut s, bx1 - 6.0, by - 1.0, 0.8, "");
        }
    } else {
        s += &rect(-4.0, h + 1.0, w + 8.0, 3.5, &lt(trim, 0.2));
    }
    s
}

/// Small terracotta pot with a geranium (red flowers) or basil (no flower colour); each kind
/// is drawn once and reused.
fn pot_plant(sc: &mut Scene, s: &mut String, x: f32, y: f32, k: f32, flower: &'static str) {
    let id = sc.sym(&format!("pot{flower}"), |sc| {
        let mut s = el("M-4.5 -8H4.5L3.2 0H-3.2Z", "#b4592f");
        let leaf = if flower.is_empty() {
            "#5f9a3a"
        } else {
            "#3f6e2e"
        };
        s += &ell((0.0, -13.0), 8.0, 6.0, leaf);
        s += &ell((-2.0, -15.5), 4.5, 3.0, &lt(leaf, 0.3));
        if !flower.is_empty() {
            let mut d = String::new();
            for _ in 0..5 {
                let _ = write!(
                    d,
                    "M{} {}h0",
                    n(sc.rng.r(-6.0, 6.0)),
                    n(-8.0 - sc.rng.r(4.0, 11.0))
                );
            }
            s += &line(&d, flower, 3.8);
        }
        s
    });
    *s += &use_scaled(&id, x, y, k);
}

/// What a house shows to the street.
#[derive(Clone, Copy, Default)]
struct Front {
    /// A shop on the ground floor, under a striped awning of this colour (none when empty).
    awning: &'static str,
    /// A palazzo: dressed stone below, a carriage portal, balconies along the main floor.
    grand: bool,
    /// The ground floor open as an arcade, shops in its shade.
    arcade: bool,
    /// String courses, corner strips and a frieze painted on the plaster.
    painted: bool,
}

/// Draws a house and registers its cast shadow. Returns the markup.
fn house(sc: &mut Scene, b: &House) -> String {
    house_front(sc, b, Front::default())
}

/// A house with a shop or a palazzo's front (see [`Front`]).
fn house_front(sc: &mut Scene, b: &House, fr: Front) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        b.h + b.roof_h() * 0.5,
    );
    let l = sc.light;
    // side face
    let lit_side = (dx > 0.0) == (l.side > 0.0);
    let side_col = if lit_side {
        mix(b.wall, l.sun, 0.22)
    } else {
        mix(b.wall, l.shade, 0.34)
    };
    let sx = if dx > 0.0 { x1 } else { x0 };
    if dx.abs() > 2.0 {
        s += &el(
            &poly_d(
                &[(sx, yb), (sx + dx, yb + dy), (sx + dx, yt + dy), (sx, yt)],
                true,
            ),
            &side_col,
        );
    }
    // front face with a few faint patches of older plaster
    s += &rect(x0, yt, b.w, b.h, &mix(b.wall, l.sun, l.front));
    for _ in 0..(b.w * b.h / 16000.0) as usize {
        let c = (
            sc.rng.r(x0 + 12.0, x1 - 12.0),
            sc.rng.r(yt + 14.0, yb - 10.0),
        );
        let col = if sc.rng.chance(0.5) {
            lt(b.wall, 0.3)
        } else {
            dk(b.wall, 0.12)
        };
        s += &ell_a(c, sc.rng.r(5.0, 14.0), sc.rng.r(4.0, 9.0), &col, 0.4);
    }
    // base course and cornice
    s += &rect(x0, yb - 8.0, b.w, 8.0, &dk(b.wall, 0.3));
    s += &rect(x0 - 2.0, yt, b.w + 4.0, 6.0, &lt(b.trim, 0.1));
    s += &rect(x0, yt + 6.0, b.w, 2.0, &dk(b.wall, 0.25));
    // windows and a door
    let fh = (b.h - 10.0) / b.floors as f32;
    let bw = b.w / b.bays as f32;
    let ww = (bw * 0.36).min(fh * 0.42);
    let door_bay = sc.rng.i(b.bays as usize) as u32;
    let door_bay = if fr.grand { b.bays / 2 } else { door_bay };
    let wood = if b.shutter.is_empty() {
        "#6b4a32"
    } else {
        b.shutter
    };
    let shop = !fr.awning.is_empty() && b.floors > 1;
    if fr.grand {
        // the ground floor in courses of dressed stone, corner stones up to the cornice
        let stone = mix(&mix(b.wall, "#9c9486", 0.6), l.sun, l.front);
        s += &rect(x0, yb - fh, b.w, fh, &stone);
        let mut courses = String::new();
        for k in 1..4 {
            let _ = write!(
                courses,
                "M{} {}H{}",
                n(x0),
                n(yb - fh * k as f32 / 4.0),
                n(x1)
            );
        }
        s += &line_a(&courses, &dk(&stone, 0.5), 1.0, 0.45);
        s += &rect(x0 - 1.5, yb - fh - 3.0, b.w + 3.0, 4.5, b.trim);
        for x in [x0 + 4.5, x1 - 4.5] {
            s += &dash(
                &format!("M{} {}V{}", n(x), n(yb - fh - 3.0), n(yt + 8.0)),
                &lt(b.trim, 0.1),
                9.0,
                7.0,
                5.0,
            );
        }
    }
    if fr.painted && b.floors > 1 {
        // what the painter added: a course under each floor, strips up the corners, a frieze
        let band = mix(b.trim, b.wall, 0.25);
        let mut courses = String::new();
        for fl in 1..b.floors {
            let _ = write!(courses, "M{} {}H{}", n(x0), n(yb - fl as f32 * fh), n(x1));
        }
        s += &line(&courses, &band, 3.0);
        s += &line_a(
            &format!(
                "M{} {}V{}M{} {}V{}",
                n(x0 + 3.0),
                n(yt + 8.0),
                n(yb - 8.0),
                n(x1 - 3.0),
                n(yt + 8.0),
                n(yb - 8.0)
            ),
            &band,
            6.0,
            0.8,
        );
        s += &rect(x0, yt + 8.0, b.w, 7.0, &dk(b.wall, 0.2));
        s += &dash(
            &format!("M{} {}H{}", n(x0 + 4.0), n(yt + 11.5), n(x1 - 2.0)),
            &band,
            3.0,
            4.0,
            5.0,
        );
    }
    let arcade = fr.arcade && b.floors > 1;
    for fl in 0..b.floors {
        let top = yb - (fl + 1) as f32 * fh;
        if fl == 0 && arcade {
            arcade_front(sc, &mut s, b, fh);
            continue;
        }
        if fl == 0 && shop {
            shopfront(sc, &mut s, b, fh, fr.awning);
            continue;
        }
        for bay in 0..b.bays {
            let cx = x0 + (bay as f32 + 0.5) * bw;
            if fl == 0 && bay == door_bay {
                let (dw, dh) = if fr.grand {
                    ((bw * 0.66).min(fh * 0.7), fh * 0.92)
                } else {
                    (ww * 1.15, fh * 0.78)
                };
                let dy0 = yb - dh;
                s += &rect(cx - dw / 2.0 - 3.0, dy0 - 3.0, dw + 6.0, dh + 3.0, b.trim);
                s += &el(
                    &format!(
                        "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
                        n(cx - dw / 2.0),
                        n(yb),
                        n(dy0 + dw * 0.5),
                        n(dw / 2.0),
                        n(dw / 2.0),
                        n(cx + dw / 2.0),
                        n(dy0 + dw * 0.5),
                        n(yb)
                    ),
                    &dk(wood, 0.45),
                );
                if fr.grand {
                    // the two leaves of the great door, its keystone
                    s += &line_a(
                        &format!("M{} {}V{}", n(cx), n(yb), n(dy0 + 2.0)),
                        &lt(wood, 0.25),
                        1.2,
                        0.7,
                    );
                    s += &rect(cx - 3.5, dy0 - 6.0, 7.0, 8.0, &lt(b.trim, 0.2));
                }
                continue;
            }
            if fr.grand && fl == 0 {
                window(
                    sc,
                    &mut s,
                    cx - ww * 0.4,
                    top + fh * 0.3,
                    ww * 0.8,
                    fh * 0.42,
                    b.trim,
                    "",
                    false,
                );
                continue;
            }
            let wh = fh * if fl == 0 { 0.5 } else { 0.58 };
            let balcony = fl > 0 && sc.rng.chance(0.3);
            window(
                sc,
                &mut s,
                cx - ww / 2.0,
                top + fh * 0.22,
                ww,
                wh,
                b.trim,
                b.shutter,
                balcony || (fr.grand && fl == 1),
            );
        }
    }
    // washing hung across the front between two upper windows (brought in by dusk)
    if sc.light.lamps < 0.7 && b.floors > 1 && b.bays > 1 && sc.rng.chance(0.35) {
        let fl = 1 + sc.rng.i(b.floors as usize - 1) as u32;
        let y = yb - fl as f32 * fh + 2.0;
        let k = sc.rng.i(b.bays as usize - 1) as f32;
        s += &laundry(
            &mut sc.rng,
            (x0 + (k + 0.5) * bw + ww * 0.7, y),
            (x0 + (k + 1.5) * bw - ww * 0.7, y),
            6.0,
        );
    }
    // side windows (one column, skewed with the face)
    if dx.abs() > 18.0 {
        for fl in 0..b.floors {
            let top = yb - (fl + 1) as f32 * fh + fh * 0.24;
            let (a, c) = (0.35, 0.62);
            let wh = fh * 0.5;
            let q = [
                (sx + dx * a, top + dy * a),
                (sx + dx * c, top + dy * c),
                (sx + dx * c, top + dy * c + wh),
                (sx + dx * a, top + dy * a + wh),
            ];
            s += &el(&poly_d(&q, true), &dk(&side_col, 0.5));
        }
    }
    s += &rect(x0, yt, b.w, b.h, &sc.ao.clone());
    s += &roof(sc, b);
    s
}

/// Awning cloths of the shops of a street.
const CANVAS: [&str; 5] = ["#b8493a", "#3f7a5a", "#c98f2e", "#3d6890", "#b8493a"];

/// What a shop sets out at its door: three colours of goods.
const GOODS: [[&str; 3]; 5] = [
    ["#f2d23a", "#e8862a", "#c83a2a"],
    ["#ecdcb8", "#d8b88a", "#c49a6a"],
    ["#8ab040", "#c83a2a", "#f2d23a"],
    ["#9fb8cf", "#f0ebe0", "#d98c7a"],
    ["#c83a2a", "#f4efe2", "#3f7a5a"],
];

/// The ground floor of a house as a shop: openings dark inside with the goods set out at the
/// door, under a striped awning seen from above.
fn shopfront(sc: &mut Scene, s: &mut String, b: &House, fh: f32, canvas: &str) {
    let (x0, x1, yb) = (b.x, b.x + b.w, b.y);
    let bw = b.w / b.bays as f32;
    let (ow, oh) = (bw * 0.74, fh * 0.82);
    let door = sc.rng.i(b.bays as usize) as u32;
    let goods = GOODS[sc.rng.i(GOODS.len())];
    let mut frames = String::new();
    let mut dark = String::new();
    let mut wood = String::new();
    let mut dots = [String::new(), String::new(), String::new()];
    for bay in 0..b.bays {
        let cx = x0 + (bay as f32 + 0.5) * bw;
        let _ = write!(
            frames,
            "M{} {}h{}v{}h{}Z",
            n(cx - ow / 2.0 - 2.5),
            n(yb),
            n(ow + 5.0),
            n(-oh - 2.5),
            n(-ow - 5.0)
        );
        let _ = write!(
            dark,
            "M{} {}h{}v{}h{}Z",
            n(cx - ow / 2.0),
            n(yb),
            n(ow),
            n(-oh),
            n(-ow)
        );
        if bay == door {
            continue;
        }
        let _ = write!(
            wood,
            "M{} {}h{}v-13h{}Z",
            n(cx - ow / 2.0),
            n(yb - 2.0),
            n(ow),
            n(-ow)
        );
        let k = (ow / 7.0) as usize;
        for i in 0..k {
            let _ = write!(
                dots[(i + bay as usize) % 3],
                "M{} {}h0",
                n(cx - ow / 2.0 + 4.0 + i as f32 * (ow - 8.0) / (k.max(2) - 1) as f32),
                n(yb - 17.0 - (i % 2) as f32 * 1.5)
            );
        }
    }
    *s += &el(&frames, b.trim);
    *s += &el(&dark, "#3a2a22");
    *s += &el(&wood, "#94683e");
    for (d, c) in dots.iter().zip(goods) {
        *s += &line(d, c, 5.5);
    }
    // the awning: stripes running down the cloth, its shade, the valance along its edge
    let (ay0, ay1, ax0, ax1) = (yb - fh + 2.0, yb - fh * 0.48, x0 + 3.0, x1 - 3.0);
    let k = (((ax1 - ax0) / 9.0) as usize).max(4) | 1;
    let mut stripes = String::new();
    for i in (0..k).step_by(2) {
        let (t0, t1) = (i as f32 / k as f32, (i + 1) as f32 / k as f32);
        let (w0, w1) = (ax1 - ax0, ax1 - ax0 + 10.0);
        let _ = write!(
            stripes,
            "M{} {}L{} {} {} {} {} {}Z",
            n(ax0 + w0 * t0),
            n(ay0),
            n(ax0 + w0 * t1),
            n(ay0),
            n(ax0 - 5.0 + w1 * t1),
            n(ay1),
            n(ax0 - 5.0 + w1 * t0),
            n(ay1)
        );
    }
    let cloth = fine_d(&[(ax0, ay0), (ax1, ay0), (ax1 + 5.0, ay1), (ax0 - 5.0, ay1)]);
    *s += &rect(ax0 - 3.0, ay1, ax1 - ax0 + 6.0, 7.0, "#241812")
        .replace("/>", r#" fill-opacity=".3"/>"#);
    *s += &el(&cloth, "#f3e8cc");
    *s += &el(&stripes, canvas);
    *s += &el(&cloth, &sc.canvas.clone());
    *s += &rect(
        ax0 - 5.0,
        ay1 - 1.0,
        ax1 - ax0 + 10.0,
        4.5,
        &dk(canvas, 0.2),
    );
    *s += &line_a(
        &format!("M{} {}H{}", n(ax0 - 5.0), n(ay1 - 1.0), n(ax1 + 5.0)),
        "#fff6e0",
        1.0,
        0.6,
    );
}

/// The ground floor of a house as an arcade: stone piers and round arches, the shops deep in
/// their shade with the goods set out between the piers.
fn arcade_front(sc: &mut Scene, s: &mut String, b: &House, fh: f32) {
    let (x0, x1, yb) = (b.x, b.x + b.w, b.y);
    let bw = b.w / b.bays as f32;
    let pier = (bw * 0.22).clamp(6.0, 11.0);
    let ow = bw - pier;
    let ry = (ow * 0.5).min(fh * 0.42);
    let spring = yb - fh * 0.9 + ry;
    let l = sc.light;
    let stone = mix(&mix(b.wall, "#b3ab9b", 0.72), l.sun, l.front);
    *s += &rect(x0, yb - fh, b.w, fh, &stone);
    let goods = GOODS[sc.rng.i(GOODS.len())];
    let open = sc.rng.i(b.bays as usize) as u32;
    let mut dark = String::new();
    let mut glow = String::new();
    let mut wood = String::new();
    let mut rim = String::new();
    let mut dots = [String::new(), String::new(), String::new()];
    for bay in 0..b.bays {
        let ax = x0 + bay as f32 * bw + pier * 0.5;
        let arch = format!(
            "M{} {}V{}A{} {} 0 0 1 {} {}V{}",
            n(ax),
            n(yb),
            n(spring),
            n(ow * 0.5),
            n(ry),
            n(ax + ow),
            n(spring),
            n(yb)
        );
        dark += &arch;
        dark.push('Z');
        rim += &arch;
        let _ = write!(
            glow,
            "M{} {}h{}v{}h{}Z",
            n(ax + 2.0),
            n(yb),
            n(ow - 4.0),
            n(-fh * 0.36),
            n(4.0 - ow)
        );
        if bay == open {
            continue;
        }
        let _ = write!(
            wood,
            "M{} {}h{}v-9h{}Z",
            n(ax + 1.0),
            n(yb - 1.0),
            n(ow - 2.0),
            n(2.0 - ow)
        );
        let k = ((ow / 6.5) as usize).max(2);
        for i in 0..k {
            let _ = write!(
                dots[(i + bay as usize) % 3],
                "M{} {}h0",
                n(ax + 4.0 + i as f32 * (ow - 8.0) / (k - 1) as f32),
                n(yb - 12.0 - (i % 2) as f32 * 1.5)
            );
        }
    }
    *s += &el(&dark, "#2b2220");
    *s += &el_a(&glow, "#7a5a3a", 0.5);
    *s += &el(&wood, "#8a6038");
    for (d, c) in dots.iter().zip(goods) {
        *s += &line(d, c, 5.0);
    }
    *s += &line_a(&rim, &lt(&stone, 0.45), 1.6, 0.9);
    *s += &rect(x0 - 1.5, yb - fh - 2.5, b.w + 3.0, 4.5, &lt(b.trim, 0.1));
    *s += &line_a(
        &format!("M{} {}H{}", n(x0), n(yb - fh + 2.5), n(x1)),
        &dk(&stone, 0.5),
        1.0,
        0.4,
    );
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
            s += &line_a(
                &quad_lines(top, (b.w / 24.0) as usize + 1, 3),
                &line_col,
                0.8,
                0.3,
            );
            s += &line(
                &poly_d(
                    &[(x0, yt), (x0 + dx, yt + dy), (x1 + dx, yt + dy), (x1, yt)],
                    false,
                ),
                &lt(b.trim, 0.1),
                3.0,
            );
            s += &rect(x0 - 2.0, yt - 6.0, b.w + 4.0, 7.0, &lt(b.trim, 0.15));
            // a little stair hut on some terraces
            if b.w > 90.0 && sc.rng.chance(0.5) {
                let hx = x0 + dx * 0.5 + sc.rng.r(10.0, b.w - 50.0);
                let hy = yt + dy * 0.6;
                s += &rect(hx, hy - 22.0, 34.0, 22.0, &mix(b.wall, l.sun, 0.1));
                s += &el(
                    &poly_d(
                        &[
                            (hx - 3.0, hy - 22.0),
                            (hx + 37.0, hy - 22.0),
                            (hx + 33.0, hy - 30.0),
                            (hx + 1.0, hy - 30.0),
                        ],
                        true,
                    ),
                    &lt(b.trim, 0.1),
                );
                s += &rect(hx + 12.0, hy - 16.0, 10.0, 16.0, &dk(b.wall, 0.4));
            }
            if sc.roof_life > 0.0 {
                // the terrace lived on: washing strung between two poles, pots along the parapet
                if b.w > 66.0 && sc.rng.chance(sc.roof_life) {
                    let (ax, bx, y) = (x0 + dx * 0.55 + 9.0, x1 + dx * 0.55 - 9.0, yt + dy * 0.55);
                    s += &line(
                        &format!("M{} {}v-21M{} {}v-21", n(ax), n(y), n(bx), n(y)),
                        "#5d5348",
                        1.6,
                    );
                    s += &laundry(&mut sc.rng, (ax, y - 20.0), (bx, y - 20.0), 3.0);
                }
                if sc.rng.chance(sc.roof_life) {
                    let k = 2 + sc.rng.i(3);
                    for i in 0..k {
                        let px =
                            x0 + 10.0 + (b.w - 20.0) * (i as f32 + sc.rng.f() * 0.6) / k as f32;
                        pot_plant(
                            sc,
                            &mut s,
                            px,
                            yt - 6.0,
                            0.9,
                            if i % 2 == 0 { "#c8323a" } else { "" },
                        );
                    }
                }
            }
        }
        Roof::Gable(r) | Roof::Hip(r) => {
            let hip = matches!(b.roof, Roof::Hip(_));
            let o = 7.0;
            let inset = if hip {
                (b.d * 0.45).min(b.w * 0.4)
            } else {
                0.0
            };
            let (el0, er0) = ((x0 - o, yt + 3.0), (x1 + o, yt + 3.0));
            let (bl, br) = ((x0 - o + dx, yt + dy), (x1 + o + dx, yt + dy));
            let rl = (x0 + inset + dx * 0.5, yt + dy * 0.5 - r);
            let rr = (x1 - inset + dx * 0.5, yt + dy * 0.5 - r);
            s += &el(&poly_d(&[rl, rr, br, bl], true), &mix(b.tile, l.shade, 0.3));
            let lit_side = (dx > 0.0) == (l.side > 0.0);
            let (ea, eb, er) = if dx > 0.0 {
                (er0, br, rr)
            } else {
                (el0, bl, rl)
            };
            let end_col = match (hip, lit_side) {
                (true, true) => mix(b.tile, l.sun, 0.25),
                (true, false) => mix(b.tile, l.shade, 0.25),
                (false, true) => mix(b.wall, l.sun, 0.22),
                (false, false) => mix(b.wall, l.shade, 0.34),
            };
            if hip || dx.abs() > 2.0 {
                s += &el(
                    &poly_d(&[(ea.0 - o * dx.signum(), yt), eb, er], true),
                    &end_col,
                );
            }
            if hip {
                let (fa, fb, fr) = if dx > 0.0 {
                    (el0, bl, rl)
                } else {
                    (er0, br, rr)
                };
                s += &el(&poly_d(&[fa, fb, fr], true), &mix(b.tile, l.shade, 0.15));
            }
            // front slope with rows of curved tiles
            let front = [el0, er0, rr, rl];
            s += &el(&poly_d(&front, true), &mix(b.tile, l.sun, l.front * 0.8));
            s += &line_a(
                &quad_lines(front, (b.w / 9.0) as usize, 0),
                &line_col,
                1.1,
                0.4,
            );
            s += &line_a(
                &quad_lines(front, 0, (r / 9.0).max(2.0) as usize),
                &lt(b.tile, 0.3),
                1.0,
                0.35,
            );
            s += &line(&poly_d(&[el0, er0], false), &dk(b.tile, 0.4), 2.2);
            s += &line(&poly_d(&[rl, rr], false), &lt(b.tile, 0.25), 2.0);
            if b.w > 90.0 && sc.rng.chance(0.6) {
                let cx = sc.rng.r(x0 + 20.0, x1 - 30.0);
                let cy = yt + dy * 0.35 - r * 0.6;
                s += &rect(cx, cy - 18.0, 9.0, 20.0, &mix(b.wall, l.shade, 0.15));
                s += &rect(cx - 1.5, cy - 21.0, 12.0, 4.0, &dk(b.wall, 0.3));
                if sc.roof_life > 0.0 && sc.rng.chance(sc.roof_life / 6.0) {
                    note(
                        b.y,
                        Life::Smoke {
                            x: cx + 4.5,
                            y: cy - 22.0,
                            k: 0.42,
                        },
                    );
                }
            }
        }
    }
    s
}

/// Washing line between two points with clothes pegged on it.
fn laundry(rng: &mut Rng, a: P, b: P, sag: f32) -> String {
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + sag * 2.0);
    note(
        a.1.max(b.1) + 60.0,
        Life::Hang {
            b: [
                a.0.min(b.0),
                a.1.min(b.1),
                a.0.max(b.0),
                a.1.max(b.1) + sag + 17.0,
            ],
        },
    );
    let mut s = line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(a.0),
            n(a.1),
            n(mid.0),
            n(mid.1),
            n(b.0),
            n(b.1)
        ),
        "#5d5348",
        1.0,
    );
    let colors = [
        "#f4efe2", "#e9e4d6", "#9fb8cf", "#d98c7a", "#e8d48e", "#f8f4ea", "#b6c7a0",
    ];
    let k = (dist(a, b) / 16.0).max(2.0) as usize;
    for i in 1..k {
        let t = i as f32 / k as f32;
        if rng.chance(0.2) {
            continue;
        }
        let u = 1.0 - t;
        let p = (
            u * u * a.0 + 2.0 * u * t * mid.0 + t * t * b.0,
            u * u * a.1 + 2.0 * u * t * mid.1 + t * t * b.1,
        );
        let (w, h) = (rng.r(8.0, 13.0), rng.r(9.0, 17.0));
        let c = rng.pick(&colors);
        let hem = rng.r(-1.5, 1.5);
        s += &el(
            &fine_d(&[
                (p.0 - w / 2.0, p.1),
                (p.0 + w / 2.0, p.1),
                (p.0 + w / 2.0 + hem, p.1 + h),
                (p.0 - w / 2.0 + hem, p.1 + h),
            ]),
            c,
        );
    }
    s
}

/// The look of a town's ordinary houses.
#[derive(Clone, Copy)]
struct Town {
    walls: &'static [&'static str],
    shutters: &'static [&'static str],
    trim: &'static str,
    tile: &'static str,
    terrace: &'static str,
    floor_h: (f32, f32),
    floors: (u32, u32),
    width: (f32, f32),
    depth: (f32, f32),
    /// Chances of a flat terrace roof and of a hipped (rather than gabled) pitched roof.
    flat: f32,
    hip: f32,
    /// Chance of an alley after each house.
    alley: f32,
    /// Chance of a shop under an awning on the ground floor.
    shops: f32,
    /// Chance of a palazzo: wide, tall, with a carriage portal.
    grand: f32,
    /// Chance of an arcade on the ground floor (a portico of shops).
    arcade: f32,
    /// Chance of a painted front: string courses, corner strips and a frieze.
    painted: f32,
}

fn roof_h(r: Roof) -> f32 {
    match r {
        Roof::Flat => 8.0,
        Roof::Gable(h) | Roof::Hip(h) => h,
    }
}

/// A row of houses sharing walls, fronts on the line `y`, from `x0` to `x1`. A house that
/// would cover the path or a protected area is made lower and narrower, or left out.
fn terrace(sc: &mut Scene, t: &Town, x0: f32, x1: f32, y: f32) {
    let mut x = x0;
    // the stretch of houses standing door to door, which fronts on a lane
    let mut run: Option<(f32, f32)> = None;
    while x < x1 {
        let mut w = sc.rng.r(t.width.0, t.width.1);
        let mut floors = t.floors.0 + sc.rng.i((t.floors.1 - t.floors.0 + 1) as usize) as u32;
        let fh = sc.rng.r(t.floor_h.0, t.floor_h.1);
        let roof = if sc.rng.chance(t.flat) {
            Roof::Flat
        } else if sc.rng.chance(t.hip) {
            Roof::Hip(sc.rng.r(22.0, 36.0))
        } else {
            Roof::Gable(sc.rng.r(22.0, 36.0))
        };
        let wall = t.walls[sc.rng.i(t.walls.len())];
        let shutter = t.shutters[sc.rng.i(t.shutters.len())];
        let d = sc.rng.r(t.depth.0, t.depth.1);
        let yb = y + sc.rng.r(-3.0, 3.0);
        // a palazzo among the houses, a shop at the door of others
        let mut grand = t.grand > 0.0 && x + 170.0 <= x1 && sc.rng.chance(t.grand);
        if grand {
            w = sc.rng.r(176.0, 226.0).min(x1 - x);
            floors = t.floors.1;
        }
        let awning = if !grand && t.shops > 0.0 && sc.rng.chance(t.shops) {
            CANVAS[sc.rng.i(CANVAS.len())]
        } else {
            ""
        };
        let arcade = !grand && t.arcade > 0.0 && sc.rng.chance(t.arcade);
        let painted = t.painted > 0.0 && sc.rng.chance(t.painted);
        // the last house ends where the row does
        if x1 - x < 56.0 {
            break;
        }
        if x + w + 56.0 > x1 {
            w = x1 - x;
        }
        let mut placed = false;
        for _ in 0..3 {
            grand &= w > 150.0;
            let roof = if grand && roof != Roof::Flat {
                Roof::Hip(roof_h(roof))
            } else {
                roof
            };
            let hb = House {
                x,
                y: yb,
                w,
                h: floors as f32 * fh + 12.0,
                d: if grand { d.max(t.depth.1) } else { d },
                wall,
                trim: t.trim,
                roof,
                tile: if roof == Roof::Flat {
                    t.terrace
                } else {
                    t.tile
                },
                floors,
                bays: if grand {
                    (w / 40.0) as u32 | 1
                } else {
                    (w / 40.0).max(2.0) as u32
                },
                shutter,
            };
            // its plot, without the lean of the view: the next house stands wall to wall
            let plot = [hb.x + 1.0, hb.y + hb.depth().1, hb.x + hb.w - 1.0, hb.y];
            if sc.fits(hb.vis(), plot, 0.0) {
                let s = house_front(
                    sc,
                    &hb,
                    Front {
                        awning,
                        grand,
                        arcade,
                        painted,
                    },
                );
                sc.taken.push(plot);
                sc.put(hb.y - (hb.x + hb.w * 0.5 - 960.0).abs() * 0.002, s);
                placed = true;
                break;
            }
            floors = floors.saturating_sub(1).max(1);
            w = (w * 0.75).max(56.0);
        }
        if placed {
            run = Some((run.map_or(x, |r| r.0), x + w));
        } else if let Some((a, b)) = run.take() {
            sc.lane(a, b, y);
        }
        x += if placed { w } else { 24.0 };
        if placed && sc.rng.chance(t.alley) {
            x += sc.rng.r(14.0, 28.0);
        }
    }
    if let Some((a, b)) = run {
        sc.lane(a, b, y);
    }
}

// ───────────────────────── trees ─────────────────────────

/// Painterly clump of foliage: dark body, mid tone, sunlit cap.
fn clump(rng: &mut Rng, c: P, rx: f32, ry: f32, cols: [&str; 3], side: f32) -> String {
    let mut s = el(&smooth_d(&blob(rng, c, rx, ry, 10, 0.14), true), cols[0]);
    s += &el(
        &smooth_d(
            &blob(
                rng,
                (c.0 + side * rx * 0.07, c.1 - ry * 0.16),
                rx * 0.84,
                ry * 0.76,
                9,
                0.16,
            ),
            true,
        ),
        cols[1],
    );
    s += &el(
        &smooth_d(
            &blob(
                rng,
                (c.0 + side * rx * 0.3, c.1 - ry * 0.38),
                rx * 0.46,
                ry * 0.4,
                8,
                0.2,
            ),
            true,
        ),
        cols[2],
    );
    s
}

/// Italian stone pine: slender leaning trunks under a wide flat crown (`s` is about the
/// crown's half width). Four shapes are drawn once and reused.
fn stone_pine(sc: &mut Scene, x: f32, y: f32, s: f32) {
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * s * 1.2, y + shy * s * 1.2), s * 1.0, s * 0.32);
    let v = sc.rng.i(4);
    let side = sc.light.side;
    let id = sc.sym(&format!("pine{v}"), |sc| {
        let s = 100.0;
        let lean = [-22.0, 14.0, -8.0, 26.0][v];
        let th = s * 1.5;
        let top = (lean, -th);
        let bark = "#6e4c38";
        let mut out = line(
            &format!(
                "M0 0Q{} {} {} {}",
                ni(lean * 0.1),
                ni(-th * 0.6),
                ni(top.0),
                ni(top.1)
            ),
            bark,
            7.5,
        );
        out += &line(
            &format!(
                "M{} {}Q{} {} {} {}",
                ni(lean * 0.4),
                ni(-th * 0.6),
                ni(lean * 0.8 - 30.0),
                ni(-th * 0.82),
                ni(top.0 - 50.0),
                ni(top.1 + 8.0)
            ),
            bark,
            4.5,
        );
        out += &line_a(
            &format!("M{} -2V{}", ni(2.0 * side), ni(-th * 0.5)),
            "#c79a74",
            2.2,
            0.7,
        );
        let cols = ["#25391f", "#3f5c2c", "#6f8c44"];
        let c = (top.0, top.1 - 10.0);
        for (ox, oy, k) in [(-0.55, 0.05, 0.5), (0.5, 0.06, 0.52), (0.0, -0.07, 0.62)] {
            out += &clump(
                &mut sc.rng,
                (c.0 + ox * s, c.1 + oy * s),
                s * k,
                s * k * 0.42,
                cols,
                side,
            );
        }
        out
    });
    sc.put(y, use_scaled(&id, x, y, s / 100.0));
    note(
        y,
        Life::Sway {
            b: [x - s * 1.45, y - s * 2.05, x + s * 1.45, y],
            k: 1.0,
        },
    );
}

/// Tall dark cypress.
fn cypress(sc: &mut Scene, x: f32, y: f32, h: f32) {
    let w = h * 0.15;
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * h * 0.45, y + shy * h * 0.45), w * 1.3, w * 0.45);
    let side = sc.light.side;
    let body = [
        (x, y - h),
        (x + w * 0.55, y - h * 0.62),
        (x + w * 0.5, y - h * 0.12),
        (x, y),
        (x - w * 0.5, y - h * 0.12),
        (x - w * 0.55, y - h * 0.62),
    ];
    let mut out = el(&smooth_d(&body, true), "#22361f");
    let lit = [
        (x, y - h * 0.96),
        (x + w * 0.45 * side, y - h * 0.6),
        (x + w * 0.32 * side, y - h * 0.14),
        (x + w * 0.05 * side, y - h * 0.22),
        (x + w * 0.12 * side, y - h * 0.62),
    ];
    out += &el(&smooth_d(&lit, true), "#46663a");
    sc.put(y, out);
    note(
        y,
        Life::Sway {
            b: [x - w * 1.4, y - h * 1.06, x + w * 1.4, y],
            k: 0.6,
        },
    );
}

/// Small rounded tree (olive, lemon or orange) with optional fruit; a few shapes per kind
/// are drawn once and reused.
fn small_tree(
    sc: &mut Scene,
    x: f32,
    y: f32,
    s: f32,
    cols: [&'static str; 3],
    fruit: &'static str,
) {
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * s * 1.2, y + shy * s * 1.2), s * 0.9, s * 0.3);
    let v = sc.rng.i(3);
    let side = sc.light.side;
    let id = sc.sym(&format!("tree{}{fruit}{v}", cols[0]), |sc| {
        let s = 30.0;
        let mut out = line(
            &format!("M0 0l{} {}", n(s * 0.05), n(-s * 0.9)),
            "#5e4632",
            s * 0.12,
        );
        out += &clump(&mut sc.rng, (0.0, -s * 1.15), s * 0.78, s * 0.6, cols, side);
        if !fruit.is_empty() {
            let mut d = String::new();
            for _ in 0..7 {
                let _ = write!(
                    d,
                    "M{} {}h0",
                    n(sc.rng.r(-0.55, 0.55) * s),
                    n(-s * 1.15 + sc.rng.r(-0.35, 0.3) * s)
                );
            }
            out += &line(&d, fruit, s * 0.11);
        }
        out
    });
    sc.put(y, use_scaled(&id, x, y, s / 30.0));
    note(
        y,
        Life::Sway {
            b: [x - s * 1.25, y - s * 2.05, x + s * 1.25, y],
            k: if super::green(cols[1]) { 0.8 } else { -0.8 },
        },
    );
}

// ───────────────────────── region 0: Naples ─────────────────────────

/// Corner Café, Naples, 1880s, early morning: the café on its square under the guglia, the
/// street of shops, the old town packed roof to roof, the market and the public garden by
/// the bay, the fort on the hill, and Vesuvius backlit by the rising sun.
fn naples() -> String {
    let light = Light {
        shadow: (-0.38, -0.1),
        shade: "#3a3058",
        shade_a: 0.24,
        sun: "#ffd9a0",
        front: 0.14,
        side: 1.0,
        lamps: 0.0,
    };
    let mut sc = Scene::new(0, light, "#cdbb94");
    sc.roof_life = 0.42;
    sc.lanes = false;
    naples_ground(&mut sc);
    naples_slopes(&mut sc);
    naples_bay(&mut sc);
    naples_streets(&mut sc);
    let square = naples_square(&mut sc);
    basoli(&mut sc, &square);
    naples_cafe(&mut sc);
    naples_piazza(&mut sc, &square);
    naples_town(&mut sc);
    naples_hill(&mut sc);
    naples_market(&mut sc);
    naples_garden(&mut sc);
    naples_shore(&mut sc);
    naples_light(&mut sc);
    sc.finish()
}

/// Shoreline of the bay, from the bottom edge up to the right edge.
const NAPLES_SHORE: [P; 8] = [
    (1010.0, 1680.0),
    (1060.0, 1500.0),
    (1150.0, 1370.0),
    (1290.0, 1270.0),
    (1470.0, 1200.0),
    (1680.0, 1160.0),
    (1850.0, 1140.0),
    (2000.0, 1130.0),
];

fn naples_ground(sc: &mut Scene) {
    // the worn tuff of the town's streets, in a few broad tones
    let tones = ["#d6c49c", "#bfad88", "#d0bd96", "#dccba6", "#b8a682"];
    for i in 0..16 {
        let c = (sc.rng.r(-50.0, 1400.0), sc.rng.r(-50.0, H + 50.0));
        let (rx, ry) = (sc.rng.r(170.0, 320.0), sc.rng.r(80.0, 160.0));
        sc.patch(c, rx, ry, tones[i % tones.len()], 0.4);
    }
    sc.flagstones(4.0, H, 30.0, 56.0, "#8a7a5e", 0.1);
}

/// Foot of the hill of the Vomero, from the top edge down along the street and round under
/// Santa Lucia.
const NAPLES_HILL: [P; 9] = [
    (1372.0, -60.0),
    (1384.0, 200.0),
    (1412.0, 400.0),
    (1436.0, 540.0),
    (1438.0, 720.0),
    (1454.0, 850.0),
    (1550.0, 906.0),
    (1720.0, 916.0),
    (1990.0, 904.0),
];

/// The lane that zigzags from the street up to the fort.
const NAPLES_LANE: [P; 12] = [
    (1440.0, 762.0),
    (1560.0, 752.0),
    (1700.0, 730.0),
    (1812.0, 690.0),
    (1850.0, 640.0),
    (1790.0, 598.0),
    (1650.0, 586.0),
    (1552.0, 558.0),
    (1508.0, 502.0),
    (1542.0, 448.0),
    (1604.0, 412.0),
    (1652.0, 362.0),
];

/// The line of terrace wall `k` on the hill, at `x`.
fn naples_terrace(k: usize, x: f32) -> f32 {
    286.0 + k as f32 * 112.0 + 20.0 * ((x - 1380.0) / 150.0 + k as f32 * 1.7).sin()
        - (x - 1400.0) * (0.05 + 0.012 * k as f32)
}

/// The hill itself: its slope under the morning light, the dry-stone walls of its terraces,
/// the lane that zigzags up to the fort.
fn naples_slopes(sc: &mut Scene) {
    let foot = curve(&NAPLES_HILL, 8);
    let mut hill = foot.clone();
    hill.extend([(1990.0, -60.0)]);
    let g = sc.lin(
        (1380.0, 700.0),
        (1940.0, 300.0),
        &[
            (0.0, "#7c8850", 1.0),
            (0.5, "#92a05c", 1.0),
            (1.0, "#a9ad6a", 1.0),
        ],
    );
    sc.ground += &el(&poly_d(&hill, true), &g);
    for i in 0..12 {
        let c = (sc.rng.r(1470.0, 1950.0), sc.rng.r(-20.0, 880.0));
        let (rx, ry) = (sc.rng.r(90.0, 190.0), sc.rng.r(34.0, 60.0));
        let col = ["#73844a", "#a2aa64", "#67783f", "#b4b070"][i % 4];
        sc.patch(c, rx, ry, col, 0.45);
    }
    // the wall that holds the hill above the street
    let hold: Vec<P> = foot.iter().copied().filter(|p| p.1 > 170.0).collect();
    sc.wall(&hold, 13.0, "#d2bf92");
    // terraces, each a dry-stone wall with the lip of the next field above it
    let west = |y: f32| {
        foot.windows(2)
            .find(|w| w[0].1 <= y && w[1].1 >= y)
            .map_or(1440.0, |w| {
                w[0].0 + (w[1].0 - w[0].0) * (y - w[0].1) / (w[1].1 - w[0].1).max(1.0)
            })
    };
    for k in 0..6 {
        let x0 = west(naples_terrace(k, 1440.0)) + 10.0;
        let pts: Vec<P> = (0..=((1990.0 - x0) / 46.0) as usize)
            .map(|i| x0 + i as f32 * 46.0)
            .map(|x| (x, naples_terrace(k, x)))
            .collect();
        sc.ground += &line_a(
            &poly_d(
                &pts.iter().map(|p| (p.0, p.1 + 9.0)).collect::<Vec<_>>(),
                false,
            ),
            "#4a5632",
            14.0,
            0.16,
        );
        sc.wall(&pts, 8.0, "#cdbb8e");
    }
    // the lane up to the fort
    let earth = Paving {
        stone: "#ddcda2",
        kerb: "#b3a274",
        joint: "#b3a274",
        course: 0.0,
    };
    sc.street(&NAPLES_LANE, 20.0, &earth);
}

/// Bay of Naples: the fishermen's beach, the water, the quay and its promenade, fishing boats
/// and Vesuvius in the corner.
fn naples_bay(sc: &mut Scene) {
    let shore = curve(&NAPLES_SHORE, 10);
    // the beach below the market: dry sand, ridged by the keels hauled over it
    let beach = [
        (950.0, 1660.0),
        (968.0, 1500.0),
        (1022.0, 1382.0),
        (1110.0, 1292.0),
        (1222.0, 1228.0),
        (1340.0, 1202.0),
        (1420.0, 1250.0),
        (1200.0, 1520.0),
        (1100.0, 1660.0),
    ];
    sc.ground += &el(&smooth_d(&beach, true), "#e6d5a6");
    sc.ground += &line_a(&smooth_d(&beach[..6], false), "#f6ecc8", 5.0, 0.7);
    let mut ridges = String::new();
    for k in 1..4 {
        ridges += &poly_d(&offset(&shore[..31], -16.0 * k as f32 - 6.0), false);
    }
    sc.ground += &format!(
        r##"<path d="{ridges}" fill="none" stroke="#c9b684" stroke-width="1.6" stroke-dasharray="26 14" stroke-opacity=".6"/>"##
    );
    sc.ground += &line(&poly_d(&shore[..31], false), "#d2c090", 24.0);
    let mut water: Vec<P> = shore.clone();
    water.extend([(2000.0, 1700.0), (1010.0, 1700.0)]);
    let wg = sc.lin(
        (1300.0, 1150.0),
        (1500.0, 1650.0),
        &[
            (0.0, "#7fb2bc", 1.0),
            (0.4, "#5f93a8", 1.0),
            (1.0, "#46708c", 1.0),
        ],
    );
    sc.ground += &el(&poly_d(&water, true), &wg);
    // the shallows and the foam on the strand
    sc.ground += &line_a(
        &poly_d(&offset(&shore[..31], 13.0), false),
        "#a8d2cc",
        22.0,
        0.45,
    );
    sc.ground += &line_a(
        &poly_d(&offset(&shore[..31], 3.0), false),
        "#f6fbf4",
        3.0,
        0.85,
    );
    sc.ground += &format!(
        r##"<path d="{}" fill="none" stroke="#f6fbf4" stroke-width="2" stroke-dasharray="30 22" stroke-opacity=".6"/>"##,
        poly_d(&offset(&shore[..31], 20.0), false)
    );
    // the dawn reflected on the water under the volcano
    let glow = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#ffe6b0", 0.9),
            (0.4, "#f7c99a", 0.45),
            (1.0, "#f7c99a", 0.0),
        ],
    );
    sc.ground += &ell((1790.0, 1290.0), 330.0, 150.0, &glow);
    // ripples and the glitter of the sun
    let mut waves = String::new();
    let mut glints = String::new();
    for _ in 0..240 {
        let (x, y) = (sc.rng.r(1040.0, 1920.0), sc.rng.r(1150.0, 1600.0));
        if !inside(&water, (x, y)) || !inside(&water, (x, y - 18.0)) {
            continue;
        }
        let w = sc.rng.r(12.0, 30.0);
        let d = format!("M{} {}q{} -3 {} 0", ni(x), ni(y), ni(w / 2.0), ni(w));
        if (x - 1790.0).abs() < 120.0 + (y - 1200.0).max(0.0) * 0.35 && sc.rng.chance(0.8) {
            glints += &d;
        } else {
            waves += &d;
        }
    }
    sc.ground += &line_a(&waves, "#e3f2ee", 1.6, 0.5);
    sc.ground += &line_a(&glints, "#fff3cc", 2.6, 0.85);
    note_water(&water);
    vesuvius(sc);
    // the promenade along the bay, behind the quay wall with its stones and bollards
    let lava = Paving {
        stone: "#e2d6ba",
        kerb: "#b9ad92",
        joint: "#a89c82",
        course: 24.0,
    };
    sc.street(
        &offset(&shore[30..], -40.0)
            .into_iter()
            .step_by(4)
            .collect::<Vec<_>>(),
        46.0,
        &lava,
    );
    let quay = poly_d(&shore[30..], false);
    sc.ground += &line_a(&quay, "#2e3e52", 26.0, 0.25);
    sc.ground += &line(&quay, "#8c877b", 18.0);
    sc.ground += &dash(&quay, "#6c675d", 18.0, 1.5, 34.0);
    sc.ground += &line_a(&quay, "#f2e8d0", 2.5, 0.7);
    // a jetty of planks from the beach
    let jetty = "M1196 1336L1262 1392";
    sc.ground += &line_a(jetty, "#24405a", 20.0, 0.22);
    sc.ground += &line(jetty, "#8a6a46", 15.0).replace("round", "butt");
    sc.ground += &dash(jetty, "#5e4630", 15.0, 1.4, 7.0);
    sc.ground += &line_a("M1191 1342L1257 1398", "#f0dcb4", 1.4, 0.6);
    for (x, y, s, sail) in [
        (1300.0, 1450.0, 1.25, true),
        (1430.0, 1340.0, 1.0, false),
        (1560.0, 1262.0, 0.85, true),
        (1296.0, 1372.0, 0.9, false),
        (1690.0, 1215.0, 0.65, true),
        (1180.0, 1540.0, 1.05, false),
        (1400.0, 1286.0, 0.95, true),
    ] {
        gozzo(sc, x, y, s, sail);
    }
}

/// The side streets, laid before the main one: the street of shops, the way north from the
/// square, the lane through the old town, the way down to the promenade; the worn stones of
/// the market place.
fn naples_streets(sc: &mut Scene) {
    let vico = Paving {
        stone: "#c2b49a",
        kerb: "#a09480",
        joint: "#857a66",
        course: 21.0,
    };
    sc.streets(
        &[
            (&[(-40.0, 1066.0), (696.0, 1066.0)], 58.0),
            (&[(1032.0, -40.0), (1032.0, 676.0)], 42.0),
            (&[(414.0, 1066.0), (414.0, 1700.0)], 40.0),
            (&[(1404.0, 944.0), (1430.0, 1050.0), (1440.0, 1170.0)], 34.0),
            (&[(1440.0, 978.0), (1700.0, 986.0), (1990.0, 962.0)], 40.0),
        ],
        &vico,
    );
    // the church's little square in the old town
    let sagrato = [
        (40.0, 1452.0),
        (276.0, 1452.0),
        (276.0, 1640.0),
        (40.0, 1640.0),
    ];
    sc.ground += &format!(
        r##"<path d="{}" fill="#8f8676" stroke="#a09480" stroke-width="6" stroke-linejoin="round"/>"##,
        poly_d(&sagrato, true)
    );
    flag_fill(
        sc,
        &sagrato,
        &["#d6c9ae", "#cdbfa2", "#ded2b8"],
        24.0,
        (36.0, 60.0),
    );
    // the market place inside the bend of the street
    let market = [
        (652.0, 1420.0),
        (648.0, 1218.0),
        (700.0, 1172.0),
        (812.0, 1142.0),
        (962.0, 1120.0),
        (992.0, 1236.0),
        (1046.0, 1330.0),
        (1010.0, 1420.0),
    ];
    sc.ground += &format!(
        r##"<path d="{}" fill="#93876f" stroke="#a09480" stroke-width="7" stroke-linejoin="round"/>"##,
        smooth_d(&market, true)
    );
    let shape = curve(&[market.as_slice(), &market[..1]].concat(), 6);
    flag_fill(
        sc,
        &shape,
        &["#b9aa8c", "#ae9f82", "#c3b496", "#a69779"],
        17.0,
        (17.0, 28.0),
    );
}

/// Vesuvius at dawn, the sun rising behind it: Monte Somma's long ridge on the left, the
/// cone with its plume, the villages of the Vesuvian shore in the haze at its foot.
fn vesuvius(sc: &mut Scene) {
    // the sunrise glowing behind the mountain, on the water
    let glow = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#fff2c8", 1.0),
            (0.25, "#ffd9a0", 0.8),
            (0.6, "#f4b88e", 0.3),
            (1.0, "#f4b88e", 0.0),
        ],
    );
    sc.ground += &ell((1890.0, 1250.0), 420.0, 230.0, &glow);
    let somma = "M1150 1660C1250 1500 1400 1380 1560 1335C1630 1318 1680 1326 1716 1350L1740 1660Z";
    let sg = sc.lin(
        (0.0, 1330.0),
        (0.0, 1580.0),
        &[
            (0.0, "#7f8597", 1.0),
            (0.6, "#9c9c9e", 1.0),
            (1.0, "#cfc4aa", 1.0),
        ],
    );
    sc.ground += &el(somma, &sg);
    sc.ground += &line_a(
        "M1200 1590C1290 1470 1420 1375 1560 1335C1630 1318 1680 1326 1716 1350",
        "#f6d6b8",
        2.2,
        0.7,
    );
    let cone = "M1300 1660C1520 1570 1690 1420 1742 1252L1756 1232L1818 1230L1830 1244C1880 1390 2000 1480 2160 1560L2160 1660Z";
    let cg = sc.lin(
        (0.0, 1230.0),
        (0.0, 1600.0),
        &[
            (0.0, "#6d7386", 1.0),
            (0.45, "#8c8c96", 1.0),
            (1.0, "#c4bba0", 1.0),
        ],
    );
    sc.ground += &el(cone, &cg);
    // the rim and right flank catch the sun
    let fl = sc.linb(
        (0.0, 0.0),
        (1.0, 0.3),
        &[
            (0.0, "#f0b890", 0.0),
            (0.55, "#f6c49a", 0.45),
            (1.0, "#ffe2b8", 0.85),
        ],
    );
    sc.ground += &el(
        "M1818 1230L1830 1244C1880 1390 2000 1480 2160 1560V1640C1980 1600 1870 1500 1838 1360Z",
        &fl,
    );
    sc.ground += &line_a(
        "M1690 1400C1715 1350 1732 1300 1742 1252L1756 1232L1818 1230L1830 1244C1880 1390 2000 1480 2160 1560",
        "#ffe6bc",
        3.0,
        0.9,
    );
    // the crater lip and lava gullies
    sc.ground += &ell((1788.0, 1234.0), 24.0, 4.0, "#4f5266");
    let mut gul = String::new();
    for i in 0..12 {
        let x = 1730.0 + i as f32 * 10.0;
        let top = 1246.0 + (x - 1788.0).abs() * 0.8;
        let spread = (x - 1788.0) * 1.6;
        let _ = write!(
            gul,
            "M{} {}q{} 70 {} {}",
            ni(x),
            ni(top),
            ni(spread * 0.3 + sc.rng.r(-6.0, 6.0)),
            ni(spread),
            ni(sc.rng.r(160.0, 230.0))
        );
    }
    sc.ground += &line_a(&gul, "#4c5064", 2.0, 0.22);
    sc.ground += &line_a(
        "M1712 1380C1716 1420 1708 1470 1690 1520",
        "#4a4c62",
        3.0,
        0.35,
    );
    // the plume rises from the crater and drifts east, away over the sunrise
    note_flat(Life::Smoke {
        x: 1792.0,
        y: 1222.0,
        k: 2.6,
    });
    let puffs = [
        (1790.0, 1212.0, 18.0, 16.0),
        (1796.0, 1186.0, 24.0, 18.0),
        (1810.0, 1162.0, 32.0, 20.0),
        (1838.0, 1146.0, 40.0, 20.0),
        (1876.0, 1138.0, 46.0, 18.0),
        (1920.0, 1136.0, 50.0, 16.0),
    ];
    for (k, (x, y, rx, ry)) in puffs.iter().enumerate() {
        let op = 0.62 - k as f32 * 0.07;
        let pts = blob(&mut sc.rng, (*x, *y), *rx, *ry, 9, 0.16);
        sc.ground += &el_a(&smooth_d(&pts, true), "#cfc6c8", op);
        let pts = blob(
            &mut sc.rng,
            (x + rx * 0.15, y - ry * 0.25),
            rx * 0.75,
            ry * 0.6,
            8,
            0.18,
        );
        sc.ground += &el_a(&smooth_d(&pts, true), "#ffe6cc", op);
    }
    // the green lower slopes, vineyards and orchards of the Vesuvian countryside
    sc.ground += &el_a(
        "M1330 1650C1480 1590 1600 1520 1668 1452C1760 1480 1860 1462 1940 1486C2020 1512 2100 1545 2160 1562V1660Z",
        "#8e9a64",
        0.75,
    );
    let mut rows = String::new();
    for i in 0..9 {
        let y = 1490.0 + i as f32 * 14.0;
        let _ = write!(
            rows,
            "M{} {}h{}",
            ni(1700.0 - i as f32 * 30.0),
            ni(y),
            ni(180.0 + i as f32 * 25.0)
        );
    }
    sc.ground += &dash(&rows, "#5e6c40", 2.0, 5.0, 4.0);
    // villages of the Vesuvian shore in the haze
    let mut town = String::new();
    for i in 0..30 {
        let x = 1330.0 + i as f32 * 21.0 + sc.rng.r(-5.0, 5.0);
        let y = 1540.0 - (x - 1330.0) * 0.1 + sc.rng.r(-5.0, 5.0);
        let _ = write!(
            town,
            "M{} {}h{}v{}h{}Z",
            ni(x),
            ni(y),
            ni(sc.rng.r(10.0, 17.0)),
            ni(-sc.rng.r(6.0, 13.0)),
            ni(-sc.rng.r(10.0, 17.0))
        );
    }
    sc.ground += &el_a(&town, "#f6e8dc", 0.8);
    let haze = sc.lin(
        (0.0, 1450.0),
        (0.0, 1600.0),
        &[(0.0, "#e2cccc", 0.0), (1.0, "#e2cccc", 0.7)],
    );
    sc.ground += &el(
        &smooth_d(
            &[
                (1300.0, 1640.0),
                (1380.0, 1470.0),
                (1700.0, 1440.0),
                (2010.0, 1430.0),
                (2010.0, 1640.0),
            ],
            true,
        ),
        &haze,
    );
}

/// Neapolitan fishing boat (gozzo) seen from above, with an optional lateen sail.
fn gozzo(sc: &mut Scene, x: f32, y: f32, s: f32, sail: bool) {
    let mut out = String::new();
    let (l, w) = (64.0 * s, 17.0 * s);
    let ang = sc.rng.r(-0.35, 0.25);
    let (ca, sa) = (ang.cos(), ang.sin());
    let tr = |u: f32, v: f32| (x + u * ca - v * sa, y + u * sa + v * ca);
    out += &ell_a((x, y + 8.0 * s), l * 0.55, w * 0.42, "#24405a", 0.3);
    out += &line_a(
        &fine_d(&[
            tr(-l * 0.5, 0.0),
            tr(-l * 1.2, -5.0 * s),
            tr(-l * 1.2, 5.0 * s),
        ]),
        "#eef8f4",
        1.2,
        0.45,
    );
    let hull_pts = [
        tr(-l / 2.0, 0.0),
        tr(-l * 0.3, -w / 2.0),
        tr(l * 0.25, -w / 2.0),
        tr(l / 2.0, 0.0),
        tr(l * 0.25, w / 2.0),
        tr(-l * 0.3, w / 2.0),
    ];
    let colors = [
        ("#f2eee2", "#2f5e8e"),
        ("#e8dcc0", "#b6402e"),
        ("#f0ebe0", "#2f7a5a"),
        ("#f4e9c8", "#c88a2a"),
    ];
    let (body, band) = *sc.rng.pick(&colors);
    out += &el(&smooth_d(&hull_pts, true), band);
    let inner = [
        tr(-l * 0.43, 0.0),
        tr(-l * 0.27, -w * 0.38),
        tr(l * 0.22, -w * 0.38),
        tr(l * 0.43, 0.0),
        tr(l * 0.22, w * 0.3),
        tr(-l * 0.27, w * 0.3),
    ];
    out += &el(&smooth_d(&inner, true), body);
    let deck = [
        tr(-l * 0.32, 0.0),
        tr(-l * 0.2, -w * 0.24),
        tr(l * 0.15, -w * 0.24),
        tr(l * 0.3, 0.0),
        tr(l * 0.15, w * 0.18),
        tr(-l * 0.2, w * 0.18),
    ];
    out += &el(&smooth_d(&deck, true), "#9a7048");
    out += &line_a(
        &fine_d(&[
            tr(-l * 0.1, -w * 0.24),
            tr(-l * 0.1, w * 0.18),
            tr(l * 0.08, w * 0.18),
            tr(l * 0.08, -w * 0.24),
        ]),
        "#5a3e26",
        1.3 * s,
        0.8,
    );
    if sail {
        let m = tr(l * 0.05, 0.0);
        let (a, b, c) = (
            (m.0 - 30.0 * s, m.1 - 8.0 * s),
            (m.0 + 24.0 * s, m.1 - 66.0 * s),
            (m.0 + 16.0 * s, m.1 - 4.0 * s),
        );
        out += &line(
            &format!("M{} {}V{}", n(m.0), n(m.1), n(m.1 - 48.0 * s)),
            "#4a3826",
            1.6 * s,
        );
        let sg = sc.linb(
            (0.0, 1.0),
            (1.0, 0.0),
            &[(0.0, "#e0ccaa", 1.0), (1.0, "#fff4dc", 1.0)],
        );
        out += &el(
            &format!(
                "M{} {}Q{} {} {} {}L{} {}Z",
                n(a.0),
                n(a.1),
                n(m.0 + 6.0 * s),
                n(m.1 - 30.0 * s),
                n(b.0),
                n(b.1),
                n(c.0),
                n(c.1)
            ),
            &sg,
        );
        out += &line(
            &format!("M{} {}L{} {}", n(a.0), n(a.1), n(b.0), n(b.1)),
            "#6a5236",
            1.4 * s,
        );
    }
    sc.put(y, out);
    let top = if sail { 74.0 } else { 22.0 };
    note(
        y,
        Life::Float {
            b: [x - l * 0.75, y - top * s, x + l * 0.75, y + 16.0 * s],
        },
    );
}

/// A gozzo hauled up on the sand, its oars shipped across the thwarts.
fn beached(sc: &mut Scene, x: f32, y: f32, s: f32, ang: f32) {
    let (l, w) = (64.0 * s, 19.0 * s);
    let (ca, sa) = (ang.cos(), ang.sin());
    let tr = |u: f32, v: f32| (x + u * ca - v * sa, y + u * sa + v * ca);
    sc.blot((x - 9.0 * s, y + 2.0 * s), l * 0.62, w * 0.6);
    let colors = [
        ("#f2eee2", "#2f5e8e"),
        ("#e8dcc0", "#b6402e"),
        ("#f0ebe0", "#2f7a5a"),
        ("#f4e9c8", "#c88a2a"),
    ];
    let (body, band) = *sc.rng.pick(&colors);
    let hull_pts = [
        tr(-l / 2.0, 0.0),
        tr(-l * 0.3, -w / 2.0),
        tr(l * 0.25, -w / 2.0),
        tr(l / 2.0, 0.0),
        tr(l * 0.25, w / 2.0),
        tr(-l * 0.3, w / 2.0),
    ];
    let mut out = el(&smooth_d(&hull_pts, true), band);
    let inner = [
        tr(-l * 0.43, 0.0),
        tr(-l * 0.27, -w * 0.38),
        tr(l * 0.22, -w * 0.38),
        tr(l * 0.43, 0.0),
        tr(l * 0.22, w * 0.3),
        tr(-l * 0.27, w * 0.3),
    ];
    out += &el(&smooth_d(&inner, true), body);
    let deck = [
        tr(-l * 0.32, 0.0),
        tr(-l * 0.2, -w * 0.24),
        tr(l * 0.15, -w * 0.24),
        tr(l * 0.3, 0.0),
        tr(l * 0.15, w * 0.18),
        tr(-l * 0.2, w * 0.18),
    ];
    out += &el(&smooth_d(&deck, true), "#9a7048");
    let (a, b, c, d) = (
        tr(-l * 0.1, -w * 0.24),
        tr(-l * 0.1, w * 0.18),
        tr(l * 0.08, w * 0.18),
        tr(l * 0.08, -w * 0.24),
    );
    out += &line_a(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(a.0),
            n(a.1),
            n(b.0),
            n(b.1),
            n(c.0),
            n(c.1),
            n(d.0),
            n(d.1)
        ),
        "#5a3e26",
        1.4 * s,
        0.8,
    );
    let (o0, o1, o2, o3) = (
        tr(-l * 0.36, -w * 0.1),
        tr(l * 0.4, -w * 0.02),
        tr(-l * 0.34, w * 0.06),
        tr(l * 0.42, w * 0.1),
    );
    out += &line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(o0.0),
            n(o0.1),
            n(o1.0),
            n(o1.1),
            n(o2.0),
            n(o2.1),
            n(o3.0),
            n(o3.1)
        ),
        "#d8c8a0",
        1.5 * s,
    );
    sc.taken
        .push([x - l * 0.5, y - w * 0.5, x + l * 0.5, y + w * 0.5]);
    sc.put(y + w * 0.5, out);
}

/// The square before the café, opening on the street between the second stop and the last:
/// the café's terrace on the left, the palaces along its far side.
fn naples_square(sc: &mut Scene) -> Vec<P> {
    let (vx, vy, vw, vh) = venue_area(0);
    let base = vy + vh - 90.0;
    let sq = vec![
        (-30.0, base - 6.0),
        (772.0, base - 6.0),
        (772.0, 668.0),
        (1312.0, 668.0),
        (1312.0, 880.0),
        (1210.0, 948.0),
        (1065.0, 1000.0),
        (900.0, 1042.0),
        (852.0, 1042.0),
        (852.0, 886.0),
        (-30.0, 886.0),
    ];
    sc.keep
        .push(([vx, vy + 40.0, vx + vw + 80.0, base + 90.0], base));
    sq
}

/// Basalt basoli laid diagonally, piperno kerbs, round landings at the stops; the square in
/// pale slabs.
fn basoli(sc: &mut Scene, square: &[P]) {
    let edging = Edging {
        kerb: 12.0,
        stone: "#a7a092",
        joint: "#6a655b",
        every: 30.0,
        bed: "#34302e",
        lip: "#f4ead4",
    };
    let full = [sc.track.full()];
    // the square: pale travertine in courses inside a kerb of piperno
    let d = poly_d(square, true);
    sc.ground += &format!(
        r##"<path d="{d}" fill="none" stroke="{}" stroke-width="34" stroke-linejoin="round" stroke-opacity=".13"/>"##,
        sc.light.shade
    );
    sc.ground += &format!(
        r##"<path d="{d}" fill="#a69c8a" stroke="#a7a092" stroke-width="18" stroke-linejoin="round"/>"##
    );
    flag_fill(
        sc,
        square,
        &["#ebe2ce", "#e2d8c2", "#f0e8d6", "#dbd0b8", "#e6dcc8"],
        27.0,
        (42.0, 76.0),
    );
    sc.pave_base(&edging, &[], &full);
    let tones = [
        "#5d5a5e", "#535157", "#68635f", "#4d4c52", "#716b65", "#5f5c60",
    ];
    let mut paths = vec![String::new(); tones.len()];
    let mut sheen = String::new();
    let stops = sc.stops;
    let jit = |rng: &mut Rng| rng.r(-1.6, 1.6);
    // the street: the same lattice in (along, across) coordinates, so it follows the curves
    let a = 17.0;
    let qn = (HW / a).ceil() as i32 + 1;
    let pn = ((sc.track.len + 160.0) / a) as i32;
    for q in -qn..=qn {
        for p in -5..pn {
            if (p + q).rem_euclid(2) != 0 {
                continue;
            }
            let (s0, o0) = (p as f32 * a, q as f32 * a);
            let c = sc.track.map(s0, o0);
            if stops.iter().any(|st| dist(*st, c) < LAND - 8.0) {
                continue;
            }
            let g = 1.3;
            let corners = [
                (s0 - a + g, o0),
                (s0, o0 + a - g),
                (s0 + a - g, o0),
                (s0, o0 - a + g),
            ];
            let pts: Vec<P> = corners
                .iter()
                .map(|(u, v)| {
                    sc.track.map(
                        *u + jit(&mut sc.rng),
                        (*v + jit(&mut sc.rng)).clamp(-HW + 1.0, HW - 1.0),
                    )
                })
                .collect();
            let k = sc.rng.i(tones.len());
            paths[k] += &rel_d(&pts);
            if sc.rng.chance(0.4) {
                sheen += &poly_d(&[pts[3], pts[0]], false);
            }
        }
    }
    for (k, p) in paths.iter().enumerate() {
        sc.ground += &el(p, tones[k]);
    }
    sc.ground += &line_a(&sheen, "#d8d0cc", 1.3, 0.45);
    // the landings: two courses of curved slabs around a round centre stone
    for st in stops {
        ring_landing(
            sc,
            st,
            &[(34.0, 52.0, 11, 0.0), (52.0, LAND, 15, 0.5)],
            &tones,
            edging.bed,
            "#625e60",
        );
    }
    sc.pave_edges(&edging, &[], &full);
    // the worn, sun-polished crown of the street
    let d = sc.track.stroke_d();
    sc.ground += &line_a(&d, "#ffe2b8", HW * 0.9, 0.07);
}

/// Flagstones laid in courses `course` high over the polygon `area`, up to under the edge of
/// the path.
fn flag_fill(sc: &mut Scene, area: &[P], tones: &[&str], course: f32, len: (f32, f32)) {
    let mut fp = vec![String::new(); tones.len()];
    let (y0, y1) = area
        .iter()
        .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let (x0, x1) = area
        .iter()
        .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let mut y = y0;
    while y < y1 {
        let mut x = x0 - sc.rng.r(0.0, len.1 * 0.7);
        while x < x1 {
            let w = sc.rng.r(len.0, len.1);
            let c = (x + w / 2.0, y + course / 2.0);
            if inside(area, c) && sc.track.dist(c) > HW + 10.0 - len.1 * 0.5 {
                let k = sc.rng.i(tones.len());
                let j = sc.rng.r(-0.8, 0.8);
                fp[k] += &rel_d(&[
                    (x + 1.2 + j, y + 1.2),
                    (x + w - 1.2 + j, y + 1.2),
                    (x + w - 1.2, y + course - 1.2),
                    (x + 1.2, y + course - 1.2),
                ]);
            }
            x += w;
        }
        y += course;
    }
    for (k, p) in fp.iter().enumerate() {
        sc.ground += &el(p, tones[k]);
    }
}

/// A round landing: a centre stone inside courses of curved slabs, `(r0, r1, count, offset)`.
fn ring_landing(
    sc: &mut Scene,
    st: P,
    rings: &[(f32, f32, usize, f32)],
    tones: &[&str],
    bed: &str,
    centre: &str,
) {
    sc.ground += &circ(st, LAND, bed);
    sc.ground += &circ(st, rings[0].0 - 1.5, centre);
    let mut paths = vec![String::new(); tones.len()];
    for &(r0, r1, k, off) in rings {
        for i in 0..k {
            let a0 = (i as f32 + off) / k as f32 * TAU + 0.025;
            let a1 = (i as f32 + 1.0 + off) / k as f32 * TAU - 0.025;
            let arc = |r: f32| {
                (0..=4)
                    .map(move |m| a0 + (a1 - a0) * m as f32 / 4.0)
                    .map(move |t| (st.0 + r * t.cos(), st.1 + r * t.sin()))
            };
            let mut pts: Vec<P> = arc(r1 - 1.2).collect();
            pts.extend(arc(r0 + 1.2).collect::<Vec<_>>().into_iter().rev());
            paths[sc.rng.i(tones.len())] += &rel_d(&pts);
        }
    }
    for (k, p) in paths.iter().enumerate() {
        sc.ground += &el(p, tones[k]);
    }
}

/// The café, its terrace and the square before it.
fn naples_cafe(sc: &mut Scene) {
    let (vx, vy, _, vh) = venue_area(0);
    let b = House {
        x: vx + 120.0,
        y: vy + vh - 90.0,
        w: 500.0,
        h: 300.0,
        d: 240.0,
        wall: "#dba862",
        trim: "#f2e2bc",
        roof: Roof::Gable(64.0),
        tile: "#bb5d34",
        floors: 2,
        bays: 4,
        shutter: "#3f6b44",
    };
    let mut s = cafe_body(sc, &b);
    s += &roof(sc, &b);
    sc.taken.push(b.foot());
    sc.put(b.y, s);
    // the neighbour on the left, a tall old house with washing at its windows
    let nb = House {
        x: b.x - 205.0,
        y: b.y - 6.0,
        w: 200.0,
        h: 330.0,
        d: 200.0,
        wall: "#d9b88c",
        trim: "#efe2c4",
        roof: Roof::Flat,
        tile: "#cdbd9c",
        floors: 4,
        bays: 3,
        shutter: "#4c7a58",
    };
    let s = house(sc, &nb);
    sc.taken.push(nb.foot());
    sc.put(nb.y, s);
    cafe_terrace(sc, &b);
}

/// The café building itself: walls, shopfront, awning, sign and balcony.
fn cafe_body(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        b.h + 30.0,
    );
    let l = sc.light;
    // sunlit side wall facing the street
    let side_col = mix(b.wall, l.sun, 0.3);
    s += &el(
        &poly_d(
            &[(x1, yb), (x1 + dx, yb + dy), (x1 + dx, yt + dy), (x1, yt)],
            true,
        ),
        &side_col,
    );
    let fw = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, &mix(b.wall, l.shade, 0.06), 1.0),
            (1.0, &mix(b.wall, l.sun, 0.22), 1.0),
        ],
    );
    s += &rect(x0, yt, b.w, b.h, &fw);
    // old plaster patches and a bit of bare tuff
    for _ in 0..16 {
        let c = (
            sc.rng.r(x0 + 20.0, x1 - 20.0),
            sc.rng.r(yt + 20.0, yb - 20.0),
        );
        let (rx, ry) = (sc.rng.r(8.0, 24.0), sc.rng.r(6.0, 14.0));
        let pts = blob(&mut sc.rng, c, rx, ry, 8, 0.3);
        let col = if sc.rng.chance(0.6) {
            lt(b.wall, 0.3)
        } else {
            "#c48a4e".to_string()
        };
        s += &el_a(&smooth_d(&pts, true), &col, 0.4);
    }
    // piperno base, string course, cornice
    s += &rect(x0, yb - 14.0, b.w, 14.0, "#7a756b");
    s += &el(
        &poly_d(
            &[
                (x1, yb),
                (x1 + dx, yb + dy),
                (x1 + dx, yb + dy - 14.0),
                (x1, yb - 14.0),
            ],
            true,
        ),
        "#8a857a",
    );
    let mid = yb - 150.0;
    s += &rect(x0 - 3.0, mid - 4.0, b.w + 6.0, 8.0, b.trim);
    s += &rect(x0, mid + 4.0, b.w, 2.0, &dk(b.wall, 0.3));
    s += &rect(x0 - 4.0, yt, b.w + 8.0, 10.0, b.trim);
    s += &rect(x0, yt + 10.0, b.w, 3.0, &dk(b.wall, 0.3));
    s += &el(
        &poly_d(
            &[
                (x1, mid - 4.0),
                (x1 + dx, mid - 4.0 + dy),
                (x1 + dx, mid + 4.0 + dy),
                (x1, mid + 4.0),
            ],
            true,
        ),
        &lt(b.trim, 0.1),
    );
    // shopfront: four glazed arches glowing warm from the lamps inside
    let inner = sc.radb(
        (0.5, 0.8),
        0.85,
        &[
            (0.0, "#ffe6a8", 1.0),
            (0.45, "#eaa955", 1.0),
            (1.0, "#7a4320", 1.0),
        ],
    );
    let bw = b.w / 4.0;
    for i in 0..4 {
        let cx = x0 + (i as f32 + 0.5) * bw;
        let (w, top) = (78.0, yb - 122.0);
        let arch = format!(
            "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
            n(cx - w / 2.0),
            n(yb - 14.0),
            n(top + w / 2.0),
            n(w / 2.0),
            n(w / 2.0),
            n(cx + w / 2.0),
            n(top + w / 2.0),
            n(yb - 14.0)
        );
        s += &format!(
            r#"<path d="{arch}" fill="{inner}" stroke="{}" stroke-width="9"/>"#,
            b.trim
        );
        s += &format!(r##"<path d="{arch}" fill="none" stroke="#2f4a33" stroke-width="3.5"/>"##);
        s += &line(
            &format!(
                "M{} {}V{}M{} {}H{}",
                n(cx),
                n(top + 4.0),
                n(yb - 14.0),
                n(cx - w / 2.0),
                n(top + w / 2.0 + 4.0),
                n(cx + w / 2.0)
            ),
            "#2f4a33",
            2.5,
        );
        if i == 3 {
            // the door, ajar
            s += &el(
                &fine_d(&[
                    (cx - w / 2.0 + 3.0, yb - 14.0),
                    (cx - 4.0, yb - 18.0),
                    (cx - 4.0, top + w / 2.0 + 8.0),
                    (cx - w / 2.0 + 3.0, top + w / 2.0 + 6.0),
                ]),
                "#35543a",
            );
            s += &circ((cx - 9.0, yb - 58.0), 2.2, "#e8c66a");
        } else {
            // the counter, cups on it and the brass coffee urn
            s += &rect(cx - w / 2.0 + 4.0, yb - 44.0, w - 8.0, 26.0, "#5b3520");
            s += &rect(cx - w / 2.0 + 4.0, yb - 46.0, w - 8.0, 3.0, "#d9b48a");
            if i == 1 {
                s += &rect(cx - 12.0, yb - 70.0, 24.0, 24.0, "#b88a3a");
                s += &ell((cx, yb - 72.0), 12.0, 4.0, "#f0d58c");
                s += &circ((cx, yb - 82.0), 5.0, "#e2b65a");
            }
            for k in 0..3 {
                s += &ell(
                    (cx - 22.0 + k as f32 * 18.0, yb - 48.5),
                    4.0,
                    1.8,
                    "#fff4e0",
                );
            }
        }
    }
    // the striped awning over the terrace, seen from above
    let (ay0, ay1, ax0, ax1) = (mid + 12.0, mid + 62.0, x0 + 6.0, x1 - 6.0);
    let sp = 20;
    let mut red = String::new();
    let mut cream = String::new();
    for i in 0..sp {
        let (t0, t1) = (i as f32 / sp as f32, (i + 1) as f32 / sp as f32);
        let (top0, top1) = (ax0 + (ax1 - ax0) * t0, ax0 + (ax1 - ax0) * t1);
        let (bot0, bot1) = (
            ax0 - 14.0 + (ax1 - ax0 + 28.0) * t0,
            ax0 - 14.0 + (ax1 - ax0 + 28.0) * t1,
        );
        let q = poly_d(&[(top0, ay0), (top1, ay0), (bot1, ay1), (bot0, ay1)], true);
        if i % 2 == 0 {
            red += &q;
        } else {
            cream += &q;
        }
    }
    s += &el(&red, "#b94a3a");
    s += &el(&cream, "#f3e6c6");
    note(
        ay1 + 200.0,
        Life::Hang {
            b: [ax0 - 14.0, (ay0 + ay1) * 0.5, ax1 + 14.0, ay1 + 12.0],
        },
    );
    let shade = sc.linb(
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#3a1e14", 0.25),
            (0.5, "#3a1e14", 0.0),
            (1.0, "#fff2d8", 0.2),
        ],
    );
    s += &el(
        &poly_d(
            &[(ax0, ay0), (ax1, ay0), (ax1 + 14.0, ay1), (ax0 - 14.0, ay1)],
            true,
        ),
        &shade,
    );
    let mut val = format!("M{} {}", n(ax0 - 14.0), n(ay1));
    let k = 20;
    let step = (ax1 - ax0 + 28.0) / k as f32;
    for i in 0..k {
        let xa = ax0 - 14.0 + step * i as f32;
        let _ = write!(
            val,
            "Q{} {} {} {}",
            n(xa + step / 2.0),
            n(ay1 + 16.0),
            n(xa + step),
            n(ay1)
        );
    }
    val += "Z";
    s += &format!(r##"<path d="{val}" fill="#a63f32" stroke="#7a2c22" stroke-width="1"/>"##);
    s += &rect(ax0 - 14.0, ay1 - 2.0, ax1 - ax0 + 28.0, 4.0, "#efdcb4");
    for x in [ax0 - 10.0, ax1 + 10.0] {
        s += &line(
            &format!(
                "M{} {}L{} {}",
                n(x.clamp(x0, x1)),
                n(ay0 + 2.0),
                n(x),
                n(ay1)
            ),
            "#3b3a36",
            2.0,
        );
    }
    // first floor: four shuttered windows, the middle pair on a long iron balcony
    let fy = yt + 40.0;
    for i in 0..4 {
        let cx = x0 + (i as f32 + 0.5) * bw;
        window(
            sc,
            &mut s,
            cx - 21.0,
            fy,
            42.0,
            78.0,
            b.trim,
            b.shutter,
            false,
        );
    }
    let (bx0, bx1, by) = (x0 + bw * 0.5 - 50.0, x0 + bw * 2.5 + 50.0, fy + 80.0);
    s += &rect(bx0, by, bx1 - bx0, 5.0, "#cbbb98");
    s += &rect(bx0, by + 5.0, bx1 - bx0, 3.0, &dk(b.wall, 0.4));
    s += &dash(
        &format!("M{} {}H{}", n(bx0 + 3.0), n(by - 11.0), n(bx1 - 3.0)),
        "#2c2b29",
        22.0,
        1.4,
        4.0,
    );
    s += &line(
        &format!("M{} {}H{}", n(bx0), n(by - 22.0), n(bx1)),
        "#2c2b29",
        2.2,
    );
    s += &line(
        &format!("M{} {}H{}", n(bx0), n(by - 6.0), n(bx1)),
        "#2c2b29",
        1.0,
    );
    for k in 0..6 {
        let px = bx0 + 14.0 + k as f32 * (bx1 - bx0 - 28.0) / 5.0;
        pot_plant(
            sc,
            &mut s,
            px,
            by,
            1.2,
            if k % 3 == 1 { "" } else { "#d0303c" },
        );
    }
    // washing line from the café's window to the neighbour on the left
    s += &laundry(
        &mut sc.rng,
        (x0 + 8.0, fy + 14.0),
        (x0 - 120.0, fy - 6.0),
        14.0,
    );
    // side wall: a small window and the hanging sign on its iron bracket
    let q = |a: f32, v: f32| (x1 + dx * a, yt + dy * a + v);
    s += &el(
        &fine_d(&[q(0.4, 60.0), q(0.62, 60.0), q(0.62, 120.0), q(0.4, 120.0)]),
        &sc.glass.clone(),
    );
    for (a0, a1) in [(0.28, 0.4), (0.62, 0.74)] {
        s += &el(
            &fine_d(&[q(a0, 60.0), q(a1, 60.0), q(a1, 120.0), q(a0, 120.0)]),
            &mix(b.shutter, &side_col, 0.2),
        );
    }
    let (sx, sy) = (x1 + 6.0, mid - 40.0);
    s += &line(
        &format!(
            "M{} {}h66M{} {}l30 -14",
            n(sx - 6.0),
            n(sy),
            n(sx),
            n(sy + 14.0)
        ),
        "#2c2b29",
        2.5,
    );
    s += &line(
        &format!(
            "M{} {}v10M{} {}v10",
            n(sx + 22.0),
            n(sy),
            n(sx + 52.0),
            n(sy)
        ),
        "#2c2b29",
        1.4,
    );
    let sign = (sx + 37.0, sy + 34.0);
    s += &ell(sign, 30.0, 22.0, "#2f4a33");
    s += &ell(sign, 26.5, 18.5, "#efe0bc");
    s += &format!(
        r##"<ellipse cx="{}" cy="{}" rx="23" ry="15.5" fill="none" stroke="#b08a3c" stroke-width="1.2"/>"##,
        n(sign.0),
        n(sign.1)
    );
    let (cx, cy) = (sign.0, sign.1 + 3.0);
    s += &el(
        &format!(
            "M{} {}h20q-1 11-10 11q-9 0-10-11Z",
            n(cx - 10.0),
            n(cy - 4.0)
        ),
        "#6b3a22",
    );
    s += &format!(
        r##"<path d="M{} {}q7 0 6 5q-1 4-6 3" fill="none" stroke="#6b3a22" stroke-width="1.8"/>"##,
        n(cx + 9.0),
        n(cy - 2.0)
    );
    s += &ell((cx, cy + 8.0), 15.0, 2.2, "#8a5a36");
    s += &line_a(
        &format!(
            "M{} {}q-3 -4 0 -7q3 -3 0 -6M{} {}q-3 -4 0 -7q3 -3 0 -6",
            n(cx - 3.0),
            n(cy - 7.0),
            n(cx + 4.0),
            n(cy - 7.0)
        ),
        "#8a5a36",
        1.3,
        0.8,
    );
    s += &rect(x0, yt, b.w, b.h, &sc.ao.clone());
    s
}

/// Tables, chairs, cards and cups, the gas lamp and the plants on the café's terrace.
fn cafe_terrace(sc: &mut Scene, b: &House) {
    let yb = b.y;
    for (k, x) in [b.x + 70.0, b.x + 250.0, b.x + 420.0]
        .into_iter()
        .enumerate()
    {
        bistro(sc, x, yb + 54.0 + (k % 2) as f32 * 14.0, k == 1);
    }
    bistro(sc, b.x + 600.0, yb + 60.0, false);
    let mut s = String::new();
    for i in 0..9 {
        let x = b.x + 18.0 + i as f32 * 58.0;
        if (x - (b.x + 437.0)).abs() < 30.0 {
            continue;
        }
        pot_plant(
            sc,
            &mut s,
            x,
            yb + 6.0,
            1.4,
            if i % 3 == 2 { "" } else { "#cc2f3a" },
        );
    }
    sc.put(yb + 6.0, s);
    // a lemon tree in a big pot at the corner
    let (lx, ly) = (b.x - 30.0, yb + 40.0);
    let mut s = el(
        &fine_d(&[
            (lx - 18.0, ly - 26.0),
            (lx + 18.0, ly - 26.0),
            (lx + 13.0, ly),
            (lx - 13.0, ly),
        ]),
        "#b4592f",
    );
    s += &rect(lx - 19.0, ly - 29.0, 38.0, 5.0, "#c8703f");
    s += &line(
        &format!("M{} {}V{}", n(lx), n(ly - 28.0), n(ly - 60.0)),
        "#6b4a36",
        3.0,
    );
    s += &clump(
        &mut sc.rng,
        (lx, ly - 82.0),
        34.0,
        28.0,
        ["#2f5a28", "#4a7a34", "#7aa048"],
        1.0,
    );
    let mut d = String::new();
    for _ in 0..11 {
        let _ = write!(
            d,
            "M{} {}h0",
            n(lx + sc.rng.r(-26.0, 26.0)),
            n(ly - 82.0 + sc.rng.r(-20.0, 18.0))
        );
    }
    s += &line(&d, "#f2d23a", 7.0);
    sc.blot((lx - 20.0, ly - 4.0), 34.0, 10.0);
    sc.put(ly, s);
}

/// The square's furniture: bands of basalt ringing the guglia, gas lamps, benches, orange
/// trees in terracotta tubs, the pigeons.
fn naples_piazza(sc: &mut Scene, square: &[P]) {
    let c = (1066.0, 806.0);
    // rings of dark stone in the pale paving, broken where the street runs through
    let free = |sc: &Scene, p: P| {
        inside(square, p)
            && sc.track.dist(p) > HW + 16.0
            && sc.stops.iter().all(|s| dist(*s, p) > LAND + 16.0)
    };
    for (r, w, op) in [(58.0, 9.0, 0.8), (118.0, 4.0, 0.55), (178.0, 9.0, 0.8)] {
        let d: String = runs(&ring_pts(c, r, 120), |p| free(sc, p))
            .iter()
            .map(|run| poly_d(run, false))
            .collect();
        sc.ground += &line_a(&d, "#6d675f", w, op).replace("round", "butt");
    }
    let mut rays = String::new();
    for k in 0..16 {
        let a = (k as f32 + 0.5) / 16.0 * TAU;
        let (p0, p1) = (
            (c.0 + 64.0 * a.cos(), c.1 + 64.0 * a.sin()),
            (c.0 + 172.0 * a.cos(), c.1 + 172.0 * a.sin()),
        );
        if free(sc, p0) && free(sc, p1) && free(sc, lerp(p0, p1, 0.5)) {
            rays += &poly_d(&[p0, p1], false);
        }
    }
    sc.ground += &line_a(&rays, "#6d675f", 2.6, 0.45);
    // a band of the same stone along the terrace and the palaces
    sc.ground += &line_a("M-30 878H846M790 684H1296", "#6d675f", 5.0, 0.55);
    guglia(sc, c.0, c.1);
    for (x, y) in [
        (894.0, 742.0),
        (1272.0, 716.0),
        (1250.0, 872.0),
        (866.0, 936.0),
        (576.0, 872.0),
        (150.0, 872.0),
    ] {
        gas_lamp(sc, x, y, false);
    }
    for (x, y) in [
        (962.0, 884.0),
        (1170.0, 884.0),
        (962.0, 740.0),
        (1170.0, 740.0),
    ] {
        bench(sc, x, y);
    }
    for x in [60.0, 132.0, 276.0, 348.0, 420.0, 492.0, 660.0, 732.0, 804.0] {
        tub_tree(sc, x, 874.0);
    }
    for x in [824.0, 1022.0, 1042.0, 1262.0] {
        tub_tree(sc, x, 694.0);
    }
    // pigeons after the crumbs
    let mut birds = String::new();
    let mut heads = String::new();
    for _ in 0..22 {
        let p = if sc.rng.chance(0.6) {
            (c.0 + sc.rng.r(-150.0, 150.0), c.1 + sc.rng.r(-90.0, 120.0))
        } else {
            (sc.rng.r(300.0, 840.0), sc.rng.r(800.0, 866.0))
        };
        if !free(sc, p) || dist(p, c) < 50.0 {
            continue;
        }
        let dir = if sc.rng.chance(0.5) { 1.0 } else { -1.0 };
        let _ = write!(
            birds,
            "M{} {}q{} -5 {} 0q{} 3 {} 0Z",
            n(p.0 - 4.5 * dir),
            n(p.1),
            n(4.5 * dir),
            n(9.0 * dir),
            n(-4.5 * dir),
            n(-9.0 * dir)
        );
        let _ = write!(heads, "M{} {}h0", n(p.0 + 4.0 * dir), n(p.1 - 3.0));
    }
    sc.ground +=
        &el_a(&birds, "#3a3058", 0.2).replace("<path", r#"<path transform="translate(-2 1.5)""#);
    sc.ground += &el(&birds, "#7d8490");
    sc.ground += &line(&heads, "#5d6470", 3.4);
}

/// The guglia in the middle of the square: a baroque spire of marble, a bronze Madonna on top.
fn guglia(sc: &mut Scene, x: f32, y: f32) {
    let (marble, shade) = ("#f1eadb", "#cbc0aa");
    sc.blot((x - 22.0, y - 3.0), 62.0, 17.0);
    sc.cast(
        &[
            (x - 14.0, y - 4.0),
            (x + 14.0, y - 4.0),
            (x + 14.0, y - 12.0),
            (x - 14.0, y - 12.0),
        ],
        170.0,
    );
    let mut s = String::new();
    for (k, hw) in [46.0, 38.0, 30.0].into_iter().enumerate() {
        let top = y - k as f32 * 7.0;
        s += &rect(x - hw, top - 7.0, hw * 2.0, 7.0, shade);
        s += &rect(x - hw, top - 8.5, hw * 2.0, 2.6, marble);
    }
    // the pedestal with its dark panel, the cornice
    s += &rect(x - 22.0, y - 62.0, 44.0, 41.0, marble);
    s += &rect(x - 22.0, y - 62.0, 12.0, 41.0, shade);
    s += &rect(x - 12.0, y - 54.0, 26.0, 26.0, "#b3a690");
    s += &rect(x - 9.0, y - 51.0, 20.0, 20.0, "#8f846f");
    s += &rect(x - 27.0, y - 67.0, 54.0, 6.0, marble);
    s += &rect(x - 27.0, y - 61.5, 54.0, 1.6, shade);
    // the spire in three tiers, scrolls where they meet
    for (w0, w1, y0, y1) in [
        (18.0, 13.0, 67.0, 108.0),
        (13.0, 9.0, 112.0, 144.0),
        (9.0, 5.5, 148.0, 174.0),
    ] {
        s += &el(
            &fine_d(&[
                (x - w0, y - y0),
                (x + w0, y - y0),
                (x + w1, y - y1),
                (x - w1, y - y1),
            ]),
            marble,
        );
        s += &el(
            &fine_d(&[
                (x - w0, y - y0),
                (x - w0 * 0.35, y - y0),
                (x - w1 * 0.35, y - y1),
                (x - w1, y - y1),
            ]),
            shade,
        );
        s += &rect(x - w1 - 3.5, y - y1 - 4.0, w1 * 2.0 + 7.0, 4.2, marble);
        s += &rect(x - w1 - 3.5, y - y1 - 0.4, w1 * 2.0 + 7.0, 1.2, shade);
        for sx in [-1.0, 1.0] {
            s += &circ(
                (x + sx * (w0 + 2.5), y - y0 - 4.5),
                4.2,
                if sx < 0.0 { shade } else { marble },
            );
            s += &circ((x + sx * (w0 + 2.5), y - y0 - 4.5), 1.6, "#b3a690");
        }
        s += &ell((x + 1.0, y - (y0 + y1) * 0.5), w1 * 0.5, 5.0, "#d9c48a");
    }
    // the Madonna in bronze, her halo gilt
    s += &el(
        &format!(
            "M{} {}q-2 -13 4 -22q3 -3 5 0q6 9 4 22Z",
            n(x - 6.5),
            n(y - 178.0)
        ),
        "#5f6e5a",
    );
    s += &el(
        &format!(
            "M{} {}q3 -12 6.5 -22q2 10 4.5 22Z",
            n(x - 1.0),
            n(y - 178.0)
        ),
        "#7d8c70",
    );
    s += &circ((x, y - 203.0), 3.6, "#5f6e5a");
    s += &format!(
        r##"<circle cx="{}" cy="{}" r="6.6" fill="none" stroke="#e8c45a" stroke-width="1.5"/>"##,
        n(x),
        n(y - 204.0)
    );
    sc.taken.push([x - 46.0, y - 22.0, x + 46.0, y + 2.0]);
    sc.keep.push(([x - 30.0, y - 215.0, x + 30.0, y], y));
    sc.put(y, s);
}

/// A slatted bench on iron legs.
fn bench(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x - 7.0, y + 1.0), 27.0, 5.5);
    let mut s = line(
        &format!("M{} {}v-22M{} {}v-22", n(x - 17.0), n(y), n(x + 17.0), n(y)),
        "#2a2c2a",
        2.0,
    );
    for (dy, c) in [(-24.0, "#8a6440"), (-19.0, "#7a5634"), (-12.5, "#9a7248")] {
        s += &rect(
            x - 21.0,
            y + dy,
            42.0,
            if dy > -13.0 { 4.5 } else { 3.2 },
            c,
        );
    }
    s += &rect(x - 21.0, y - 8.0, 42.0, 1.6, "#5a4028");
    sc.put(y, s);
}

/// An orange tree in a terracotta tub.
fn tub_tree(sc: &mut Scene, x: f32, y: f32) {
    small_tree(
        sc,
        x,
        y - 9.0,
        23.0,
        ["#2c5226", "#467032", "#6e9a42"],
        "#ee9a2a",
    );
    let mut s = el(
        &fine_d(&[
            (x - 12.0, y - 15.0),
            (x + 12.0, y - 15.0),
            (x + 9.0, y),
            (x - 9.0, y),
        ]),
        "#b4592f",
    );
    s += &rect(x - 13.0, y - 17.5, 26.0, 4.0, "#c8703f");
    s += &el(
        &fine_d(&[
            (x - 12.0, y - 13.5),
            (x - 5.0, y - 13.5),
            (x - 4.0, y),
            (x - 9.0, y),
        ]),
        "#9a4a26",
    );
    sc.put(y, s);
}

/// The water seller's kiosk: a marble counter faced with majolica, lemons and oranges hung
/// from its canopy, the clay jars of sulphur water.
fn acquaiolo(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x - 12.0, y + 1.0), 46.0, 11.0);
    let iron = "#2f4a3c";
    let mut s = line(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(x - 30.0),
            n(y),
            n(y - 84.0),
            n(x + 30.0),
            n(y),
            n(y - 84.0)
        ),
        iron,
        3.0,
    );
    // the canopy: a striped vault with a scalloped fringe
    let mut vault = format!(
        "M{} {}Q{} {} {} {}",
        n(x - 36.0),
        n(y - 80.0),
        n(x),
        n(y - 116.0),
        n(x + 36.0),
        n(y - 80.0)
    );
    vault += "Z";
    s += &el(&vault, "#f3e8cc");
    let mut stripes = String::new();
    for i in (0..9).step_by(2) {
        let (t0, t1) = (i as f32 / 9.0, (i + 1) as f32 / 9.0);
        let top = |t: f32| y - 80.0 - 72.0 * t * (1.0 - t);
        let _ = write!(
            stripes,
            "M{} {}L{} {} {} {} {} {}Z",
            n(x - 36.0 + 72.0 * t0),
            n(y - 80.0),
            n(x - 36.0 + 72.0 * t0),
            n(top(t0)),
            n(x - 36.0 + 72.0 * t1),
            n(top(t1)),
            n(x - 36.0 + 72.0 * t1),
            n(y - 80.0)
        );
    }
    s += &el(&stripes, "#c98f2e");
    let mut fringe = format!("M{} {}", n(x - 37.0), n(y - 81.0));
    for i in 0..9 {
        let _ = write!(fringe, "q4.1 9 8.2 0");
        let _ = i;
    }
    s += &format!(r##"<path d="{fringe}Z" fill="#b8493a"/>"##);
    s += &rect(x - 37.0, y - 83.0, 74.0, 3.0, iron);
    // lemons and oranges on their strings
    let mut lemons = String::new();
    let mut oranges = String::new();
    for i in 0..9 {
        let px = x - 28.0 + i as f32 * 7.0;
        let py = y - 66.0 + ((i * 7) % 5) as f32 * 2.2;
        let _ = write!(
            if i % 3 == 1 {
                &mut oranges
            } else {
                &mut lemons
            },
            "M{} {}h0",
            n(px),
            n(py)
        );
    }
    s += &line(&lemons, "#f2d23a", 5.2);
    s += &line(&oranges, "#ee9a2a", 5.2);
    // the counter: marble top, tiles in blue and yellow, the jars
    s += &rect(x - 34.0, y - 34.0, 68.0, 34.0, "#f1eadb");
    s += &dash(
        &format!("M{} {}H{}", n(x - 32.0), n(y - 16.0), n(x + 32.0)),
        "#3d6890",
        22.0,
        8.0,
        8.0,
    );
    s += &dash(
        &format!("M{} {}H{}", n(x - 24.0), n(y - 16.0), n(x + 32.0)),
        "#e8c45a",
        12.0,
        8.0,
        8.0,
    );
    s += &rect(x - 37.0, y - 38.0, 74.0, 5.0, "#fbf6ea");
    s += &rect(x - 37.0, y - 33.5, 74.0, 1.6, "#cbc0aa");
    for (jx, c) in [
        (x - 22.0, "#b4592f"),
        (x - 8.0, "#c8703f"),
        (x + 20.0, "#b4592f"),
    ] {
        s += &ell((jx, y - 44.0), 5.5, 7.0, c);
        s += &rect(jx - 2.2, y - 54.0, 4.4, 5.0, c);
    }
    s += &rect(x + 4.0, y - 46.0, 9.0, 8.0, "#dfe8ea");
    sc.taken.push([x - 36.0, y - 14.0, x + 36.0, y]);
    sc.put(y, s);
    note(
        y,
        Life::Hang {
            b: [x - 38.0, y - 84.0, x + 38.0, y - 58.0],
        },
    );
}

/// Round marble bistro table with two bentwood chairs; the card table carries a game in
/// progress and two espresso cups.
fn bistro(sc: &mut Scene, x: f32, y: f32, cards: bool) {
    sc.blot((x - 16.0, y + 2.0), 46.0, 12.0);
    let mut s = String::new();
    for (cx, cy, flip) in [(x - 44.0, y - 12.0, -1.0), (x + 44.0, y - 10.0, 1.0)] {
        s += &line(
            &format!(
                "M{} {}l{} 22M{} {}l{} 22",
                n(cx - 9.0),
                n(cy),
                n(-2.0 * flip),
                n(cx + 9.0),
                n(cy),
                n(2.0 * flip)
            ),
            "#3a2a1e",
            2.0,
        );
        s += &ell((cx, cy), 13.0, 5.0, "#6b4a30");
        s += &format!(
            r##"<path d="M{} {}q0 -30 11 -30q11 0 11 30" fill="none" stroke="#4a3322" stroke-width="2.6"/>"##,
            n(cx - 11.0),
            n(cy - 2.0)
        );
    }
    s += &line(
        &format!(
            "M{} {}V{}M{} {}h20",
            n(x),
            n(y + 22.0),
            n(y - 16.0),
            n(x - 10.0),
            n(y + 22.0)
        ),
        "#2c2b29",
        3.0,
    );
    s += &ell((x, y - 17.0), 30.0, 11.0, "#c9c3b8");
    s += &ell((x, y - 19.0), 30.0, 11.0, "#f1ece2");
    s += &ell((x - 8.0, y - 22.0), 14.0, 3.5, "#ffffff");
    if cards {
        // a fan of cards, a small pile, two cups on saucers with a curl of steam
        for (k, ang) in [-24.0f32, -8.0, 8.0, 24.0].iter().enumerate() {
            let a = ang.to_radians();
            let (cx, cy) = (x - 6.0 + k as f32 * 3.0, y - 21.0);
            let (u, v) = (
                (a.cos() * 4.5, a.sin() * 1.6),
                (a.sin() * 7.0, -a.cos() * 3.0),
            );
            let q = [
                (cx - u.0 - v.0, cy - u.1 - v.1),
                (cx + u.0 - v.0, cy + u.1 - v.1),
                (cx + u.0 + v.0, cy + u.1 + v.1),
                (cx - u.0 + v.0, cy - u.1 + v.1),
            ];
            s += &format!(
                r##"<path d="{}" fill="#fbf6ea" stroke="#8a7a60" stroke-width="0.6"/>"##,
                fine_d(&q)
            );
            s += &circ(
                (cx, cy - 1.0),
                1.1,
                if k % 2 == 0 { "#b8322e" } else { "#c9a24a" },
            );
        }
        s += &rect(x + 10.0, y - 24.0, 9.0, 5.0, "#7a2a2a");
        s += &rect(x + 10.0, y - 25.5, 9.0, 1.5, "#fbf6ea");
        for (cx, cy) in [(x - 20.0, y - 18.0), (x + 18.0, y - 15.0)] {
            s += &ell((cx, cy), 6.0, 2.4, "#e8e2d6");
            s += &el(
                &format!(
                    "M{} {}h7q0 5 -3.5 5q-3.5 0 -3.5 -5Z",
                    n(cx - 3.5),
                    n(cy - 5.0)
                ),
                "#fbf8f0",
            );
            s += &ell((cx, cy - 5.0), 3.5, 1.2, "#3a2014");
        }
        s += &line_a(
            &format!("M{} {}q-3 -5 0 -9q3 -4 0 -8", n(x + 18.0), n(y - 22.0)),
            "#ffffff",
            1.3,
            0.6,
        );
    } else {
        s += &ell((x + 8.0, y - 20.0), 5.0, 2.0, "#e8e2d6");
        s += &el(
            &format!("M{} {}h6q0 4 -3 4q-3 0 -3 -4Z", n(x + 5.0), n(y - 24.0)),
            "#fbf8f0",
        );
        s += &format!(
            r##"<path d="M{} {}l6 -2v-10" fill="none" stroke="#9fb8bf" stroke-width="2.4"/>"##,
            n(x - 12.0),
            n(y - 21.0)
        );
    }
    sc.put(y, s);
}

/// Cast-iron gas lamp post with its glazed lantern.
fn gas_lamp(sc: &mut Scene, x: f32, y: f32, lit: bool) {
    let h = 130.0;
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * 60.0, y + shy * 60.0), 26.0, 7.0);
    let iron = "#2a2c2a";
    let mut s = el(
        &fine_d(&[
            (x - 9.0, y),
            (x + 9.0, y),
            (x + 5.0, y - 18.0),
            (x - 5.0, y - 18.0),
        ]),
        iron,
    );
    s += &line(
        &format!("M{} {}V{}", n(x), n(y - 18.0), n(y - h + 12.0)),
        iron,
        4.5,
    );
    s += &line(
        &format!(
            "M{} {}h16M{} {}v-4",
            n(x - 8.0),
            n(y - h + 18.0),
            n(x),
            n(y - h + 18.0)
        ),
        iron,
        2.0,
    );
    if lit {
        let g = sc.radb(
            (0.5, 0.5),
            0.5,
            &[(0.0, "#ffd890", 0.65), (1.0, "#ffd890", 0.0)],
        );
        s += &ell((x, y - h), 46.0, 46.0, &g);
    }
    s += &el(
        &fine_d(&[
            (x - 10.0, y - h - 12.0),
            (x + 10.0, y - h - 12.0),
            (x + 6.0, y - h + 12.0),
            (x - 6.0, y - h + 12.0),
        ]),
        if lit { "#ffe2a0" } else { "#dfe2d8" },
    );
    s += &line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(x - 10.0),
            n(y - h - 12.0),
            n(x - 6.0),
            n(y - h + 12.0),
            n(x + 10.0),
            n(y - h - 12.0),
            n(x + 6.0),
            n(y - h + 12.0)
        ),
        iron,
        1.4,
    );
    s += &el(
        &format!("M{} {}h28l-14 -12Z", n(x - 14.0), n(y - h - 12.0)),
        iron,
    );
    s += &circ((x, y - h - 26.0), 3.0, iron);
    sc.put(y, s);
}

/// Neapolitan houses packed roof to roof around the street, the domed church among them.
fn naples_town(sc: &mut Scene) {
    let town = Town {
        walls: &[
            "#e6c48a", "#dca66a", "#ecd6aa", "#d39470", "#e8ba7a", "#dcc8a4", "#cc8462", "#f0e2c2",
            "#e0b474", "#e4a88a", "#d7b98e", "#c9785a",
        ],
        shutters: &[
            "#3f6b44", "#4c7a58", "#5b6e7a", "#6b4a32", "#3f6b44", "#56805e",
        ],
        trim: "#f2e6ca",
        tile: "#bb6238",
        terrace: "#ddd3bd",
        floor_h: (36.0, 43.0),
        floors: (3, 5),
        width: (70.0, 126.0),
        depth: (80.0, 112.0),
        flat: 0.3,
        hip: 0.35,
        alley: 0.08,
        shops: 0.0,
        grand: 0.08,
        arcade: 0.0,
        painted: 0.0,
    };
    church_dome(sc, 160.0, 1448.0);
    // behind the square, both sides of the street that leaves it northwards
    for (x0, x1, y) in [
        (-40.0, 1006.0, 270.0),
        (1058.0, 1226.0, 270.0),
        (-40.0, 1006.0, 400.0),
        (1058.0, 1256.0, 400.0),
        (-40.0, 236.0, 530.0),
        (800.0, 1006.0, 530.0),
        (1058.0, 1244.0, 530.0),
    ] {
        terrace(sc, &town, x0, x1, y);
    }
    // the palaces on the square and the street of shops below it, an awning at every door
    let shops = Town {
        shops: 0.8,
        grand: 0.16,
        floors: (3, 4),
        ..town
    };
    for (x0, x1, y) in [(800.0, 1006.0, 660.0), (-40.0, 704.0, 1030.0)] {
        terrace(sc, &shops, x0, x1, y);
    }
    terrace(
        sc,
        &Town {
            grand: 1.0,
            floors: (4, 4),
            ..town
        },
        1058.0,
        1240.0,
        660.0,
    );
    // the old town below, down to the foot of the map and beyond, round the church's square
    let low = Town {
        floors: (2, 3),
        grand: 0.0,
        ..town
    };
    terrace(sc, &low, -40.0, 392.0, 1292.0);
    for (x0, x1, y) in [
        (-40.0, 56.0, 1444.0),
        (270.0, 392.0, 1444.0),
        (436.0, 536.0, 1444.0),
    ] {
        terrace(sc, &town, x0, x1, y);
    }
    let front = Town {
        shops: 0.5,
        floors: (3, 4),
        ..town
    };
    for (x0, x1, y) in [
        (270.0, 392.0, 1594.0),
        (436.0, 572.0, 1594.0),
        (270.0, 392.0, 1744.0),
        (436.0, 600.0, 1744.0),
    ] {
        terrace(sc, &front, x0, x1, y);
    }
    // Santa Lucia, between the hill and the bay
    for (x0, x1, y) in [(1440.0, 1700.0, 950.0), (1706.0, 1990.0, 926.0)] {
        terrace(sc, &low, x0, x1, y);
    }
    let lucia = Town { shops: 0.45, ..low };
    for (x0, x1, y) in [(1700.0, 1990.0, 1052.0), (1452.0, 1694.0, 1086.0)] {
        terrace(sc, &lucia, x0, x1, y);
    }
    // fishermen's houses between the market and the beach
    let cottages = Town {
        floors: (1, 2),
        width: (58.0, 92.0),
        depth: (64.0, 90.0),
        flat: 0.55,
        alley: 0.2,
        grand: 0.0,
        ..town
    };
    for (x0, x1, y) in [
        (694.0, 1000.0, 1474.0),
        (716.0, 1004.0, 1604.0),
        (740.0, 1010.0, 1740.0),
    ] {
        terrace(sc, &cottages, x0, x1, y);
    }
    // the corner by the first stop: a lamp, a bench under a tree
    gas_lamp(sc, 478.0, 1150.0, false);
    acquaiolo(sc, 436.0, 1246.0);
    small_tree(
        sc,
        450.0,
        1346.0,
        30.0,
        ["#2f5a28", "#4a7a34", "#7aa048"],
        "",
    );
    bench(sc, 428.0, 1378.0);
    // the sagrato: two cypresses by the church door, a lamp, a bench, the well
    for x in [56.0, 264.0] {
        cypress(sc, x, 1470.0, 104.0);
    }
    gas_lamp(sc, 226.0, 1560.0, false);
    bench(sc, 110.0, 1540.0);
    well(sc, 186.0, 1580.0);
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
    };
    let mut s = house(sc, &b);
    let (dx, dy) = b.depth();
    // drum and dome rising behind the façade's gable
    let (cx, cy) = (x + dx * 0.6, y - b.h + dy * 0.6 - 20.0);
    s += &rect(cx - 46.0, cy - 40.0, 92.0, 44.0, "#ecdcbc");
    s += &rect(cx + 10.0, cy - 40.0, 36.0, 44.0, "#f6e8cc");
    for i in 0..6 {
        s += &el(
            &format!(
                "M{} {}v-18a5 5 0 0 1 10 0v18Z",
                n(cx - 40.0 + i as f32 * 15.0),
                n(cy - 8.0)
            ),
            "#3d4650",
        );
    }
    let dome = format!(
        "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
        n(cx - 50.0),
        n(cy - 40.0),
        n(cx - 50.0),
        n(cy - 110.0),
        n(cx - 10.0),
        n(cy - 120.0),
        n(cx),
        n(cy - 122.0),
        n(cx + 10.0),
        n(cy - 120.0),
        n(cx + 50.0),
        n(cy - 110.0),
        n(cx + 50.0),
        n(cy - 40.0)
    );
    let dg = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#2f6a4a", 1.0),
            (0.5, "#cfa83a", 1.0),
            (0.78, "#f6dc76", 1.0),
            (1.0, "#4a845a", 1.0),
        ],
    );
    s += &el(&dome, &dg);
    let mut ribs = String::new();
    for i in 1..8 {
        let xr = cx - 50.0 + 100.0 * i as f32 / 8.0;
        let _ = write!(
            ribs,
            "M{} {}Q{} {} {} {}",
            n(xr),
            n(cy - 40.0),
            n(cx + (xr - cx) * 0.9),
            n(cy - 108.0),
            n(cx),
            n(cy - 122.0)
        );
    }
    s += &line_a(&ribs, "#2a4a36", 2.0, 0.7);
    s += &dash(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(cx - 48.0),
            n(cy - 70.0),
            n(cx),
            n(cy - 82.0),
            n(cx + 48.0),
            n(cy - 70.0)
        ),
        "#2f6a4a",
        7.0,
        7.0,
        7.0,
    );
    s += &rect(cx - 7.0, cy - 145.0, 14.0, 24.0, "#efe0c2");
    s += &el(
        &format!("M{} {}q7 -14 14 0Z", n(cx - 7.0), n(cy - 145.0)),
        "#d8b23e",
    );
    s += &line(
        &format!(
            "M{} {}v-14M{} {}h8",
            n(cx),
            n(cy - 152.0),
            n(cx - 4.0),
            n(cy - 160.0)
        ),
        "#5a4218",
        1.6,
    );
    // doorway and rose window
    s += &el(
        &format!("M{} {}v-50a16 16 0 0 1 32 0v50Z", n(x - 16.0), n(y)),
        "#5a3a28",
    );
    s += &circ((x, y - 98.0), 13.0, "#d9c39a");
    s += &circ((x, y - 98.0), 9.0, "#3d4650");
    sc.taken.push(b.foot());
    sc.keep.push(([cx - 60.0, cy - 165.0, cx + 60.0, y], y));
    sc.put(y, s);
}

/// The Vomero: the fort on its crest, villas in their gardens along the lane, olives and
/// lemons in rows on the terraces, stone pines against the sky.
fn naples_hill(sc: &mut Scene) {
    sant_elmo(sc, 1740.0, 346.0);
    let villa = Town {
        walls: &["#e8a890", "#efd8b0", "#e6c07c", "#f2e4cc"],
        shutters: &["#4c7a58", "#5b6e7a"],
        trim: "#f6ecd8",
        tile: "#b8603a",
        terrace: "#dccaa6",
        floor_h: (42.0, 48.0),
        floors: (2, 2),
        width: (126.0, 150.0),
        depth: (100.0, 130.0),
        flat: 0.0,
        hip: 1.0,
        alley: 1.0,
        shops: 0.0,
        grand: 0.0,
        arcade: 0.0,
        painted: 0.0,
    };
    // each villa behind its garden wall: a lawn, a pair of cypresses, lemon trees
    for (x, w, y) in [(1470.0, 150.0, 664.0)] {
        terrace(sc, &villa, x, x + w, y);
        let g = [
            (x - 26.0, y + 8.0),
            (x + w + 30.0, y + 8.0),
            (x + w + 30.0, y + 52.0),
            (x - 26.0, y + 52.0),
        ];
        sc.ground += &el(&poly_d(&g, true), "#9cab60");
        sc.ground += &el_a(
            &poly_d(
                &[
                    (x + w * 0.5 - 9.0, y + 4.0),
                    (x + w * 0.5 + 9.0, y + 4.0),
                    (x + w * 0.5 + 12.0, y + 56.0),
                    (x + w * 0.5 - 12.0, y + 56.0),
                ],
                true,
            ),
            "#e2d4ac",
            0.9,
        );
        sc.wall(
            &[g[0], g[3], (x + w * 0.5 - 14.0, y + 52.0)],
            7.0,
            "#e6d9b6",
        );
        sc.wall(
            &[(x + w * 0.5 + 14.0, y + 52.0), g[2], g[1]],
            7.0,
            "#e6d9b6",
        );
        for cx in [x - 12.0, x + w + 16.0] {
            cypress(sc, cx, y + 20.0, 84.0);
        }
        for (i, cx) in [x + 22.0, x + w - 14.0].into_iter().enumerate() {
            small_tree(
                sc,
                cx,
                y + 44.0,
                22.0,
                ["#2f5a28", "#4a7a34", "#7aa048"],
                if i == 0 { "#f2d23a" } else { "#ee9a2a" },
            );
        }
        sc.taken.push([x - 30.0, y, x + w + 34.0, y + 58.0]);
    }
    let lane = curve(&NAPLES_LANE, 8);
    let off_lane = |p: P, m: f32| lane.iter().all(|q| dist(*q, p) > m);
    // olives and lemons in rows along the terraces
    let kinds: [([&'static str; 3], &'static str); 2] = [
        (["#4f6040", "#748a5c", "#a4b488"], ""),
        (["#2f5a28", "#4a7a34", "#7aa048"], "#f2d23a"),
    ];
    for (k, x0, x1, kind) in [
        (1usize, 1430.0, 1560.0, 1usize),
        (2, 1450.0, 1990.0, 0),
        (3, 1640.0, 1990.0, 1),
        (4, 1450.0, 1990.0, 0),
        (5, 1470.0, 1990.0, 0),
    ] {
        let (cols, fruit) = kinds[kind];
        for row in 0..2 {
            let mut x = x0 + row as f32 * 21.0;
            while x < x1 {
                let y = naples_terrace(k, x) - 24.0 - row as f32 * 34.0;
                let s = sc.rng.r(19.0, 24.0);
                let foot = [x - 7.0, y - 5.0, x + 7.0, y];
                if off_lane((x, y), 30.0) && sc.fits([x - s, y - s * 2.0, x + s, y], foot, 0.0) {
                    small_tree(sc, x, y, s, cols, fruit);
                    sc.taken.push(foot);
                }
                x += 42.0;
            }
        }
    }
    let pines = [
        (1462.0, 318.0, 74.0),
        (1524.0, 344.0, 58.0),
        (1912.0, 470.0, 80.0),
        (1950.0, 530.0, 62.0),
        (1900.0, 740.0, 76.0),
        (1640.0, 690.0, 64.0),
        (1452.0, 560.0, 60.0),
        (1610.0, 470.0, 62.0),
        (1770.0, 820.0, 60.0),
    ];
    for (x, y, s) in pines {
        let vis = [x - s * 1.2, y - s * 1.9, x + s * 1.2, y];
        if off_lane((x, y), 24.0) && sc.fits(vis, [x - 10.0, y - 6.0, x + 10.0, y], 0.0) {
            stone_pine(sc, x, y, s);
            sc.taken.push([x - 10.0, y - 6.0, x + 10.0, y]);
        }
    }
    for (x, y) in [
        (1866.0, 668.0),
        (1886.0, 660.0),
        (1500.0, 440.0),
        (1480.0, 452.0),
    ] {
        if off_lane((x, y), 16.0)
            && sc.fits(
                [x - 10.0, y - 90.0, x + 10.0, y],
                [x - 4.0, y - 4.0, x + 4.0, y],
                0.0,
            )
        {
            cypress(sc, x, y, 88.0);
        }
    }
}

/// Castel Sant'Elmo on the crest: the star fort of yellow tuff, its scarped walls catching
/// the dawn, the flag over the keep.
fn sant_elmo(sc: &mut Scene, cx: f32, y: f32) {
    let (w, h) = (300.0, 82.0);
    let b = House {
        x: cx - w / 2.0,
        y,
        w,
        h,
        d: 150.0,
        wall: "#dcc48e",
        trim: "#efe0b4",
        roof: Roof::Flat,
        tile: "#d2c296",
        floors: 1,
        bays: 1,
        shutter: "",
    };
    let (dx, dy) = b.depth();
    let (x0, x1, yt) = (b.x, b.x + w, y - h);
    let l = sc.light;
    let (lit, mid, dark, top) = (
        mix(b.wall, l.sun, 0.3),
        mix(b.wall, l.sun, 0.1),
        mix(b.wall, l.shade, 0.36),
        "#d6c79c",
    );
    sc.cast(&[(x0, y), (x1, y), (x1 + dx, y + dy), (x0 + dx, y + dy)], h);
    sc.cast(&[(cx - 74.0, y), (cx, y + 44.0), (cx + 74.0, y)], h);
    let mut s = String::new();
    // the curtain walls: the side in shade, the front, the terreplein on top
    s += &el(
        &poly_d(
            &[(x0, y), (x0 + dx, y + dy), (x0 + dx, yt + dy), (x0, yt)],
            true,
        ),
        &dark,
    );
    s += &rect(x0, yt, w, h, &mid);
    s += &el(
        &poly_d(
            &[(x0, yt), (x1, yt), (x1 + dx, yt + dy), (x0 + dx, yt + dy)],
            true,
        ),
        top,
    );
    // the keep and the governor's house on the terreplein
    let (kx, ky) = (cx - 10.0 + dx * 0.5, yt + dy * 0.45);
    box3(
        &mut s,
        kx,
        ky,
        128.0,
        36.0,
        (dx * 0.3, dy * 0.3),
        &lt(b.wall, 0.25),
        &dark,
        "#c9b98e",
    );
    for i in 0..5 {
        s += &rect(kx + 12.0 + i as f32 * 23.0, ky - 26.0, 9.0, 14.0, "#4a4a52");
    }
    box3(
        &mut s,
        kx - 60.0,
        ky + 6.0,
        40.0,
        52.0,
        (dx * 0.2, dy * 0.2),
        &lt(b.wall, 0.2),
        &dark,
        "#c9b98e",
    );
    s += &rect(kx - 62.0, ky - 50.0, 44.0, 5.0, b.trim);
    s += &rect(kx - 46.0, ky - 34.0, 10.0, 16.0, "#4a4a52");
    s += &tricolour((kx - 40.0, ky - 50.0), 1.0, 1.35);
    // the parapet with its gun ports, the scarp flaring to the ground under a stone cordon
    s += &rect(x0 - 2.0, yt - 8.0, w + 4.0, 9.0, b.trim);
    s += &dash(
        &format!("M{} {}H{}", n(x0 + 14.0), n(yt - 5.5), n(x1)),
        &dk(b.wall, 0.45),
        6.0,
        7.0,
        31.0,
    );
    s += &el(
        &poly_d(
            &[
                (x0 - 12.0, y),
                (x1 + 12.0, y),
                (x1, y - 34.0),
                (x0, y - 34.0),
            ],
            true,
        ),
        &mix(b.wall, l.sun, 0.2),
    );
    s += &rect(x0 - 1.0, y - 37.0, w + 2.0, 4.0, b.trim);
    // slits, patches of older stone
    for (px, py) in [
        (x0 + 34.0, yt + 26.0),
        (x0 + 92.0, yt + 22.0),
        (x1 - 92.0, yt + 24.0),
        (x1 - 30.0, yt + 28.0),
    ] {
        s += &rect(px, py, 4.0, 13.0, "#5a4e3c");
    }
    for _ in 0..9 {
        let c = (sc.rng.r(x0 + 12.0, x1 - 12.0), sc.rng.r(yt + 10.0, y - 8.0));
        s += &ell_a(
            c,
            sc.rng.r(8.0, 20.0),
            sc.rng.r(4.0, 8.0),
            if sc.rng.chance(0.5) {
                "#efdcae"
            } else {
                "#bfa672"
            },
            0.35,
        );
    }
    // the bastion thrust forward: one face in the sun, one turned from it
    let tip = (cx, y + 44.0);
    s += &el(
        &poly_d(&[(cx - 74.0, yt), (cx, yt + 44.0), (cx + 74.0, yt)], true),
        top,
    );
    s += &el(
        &poly_d(
            &[(cx - 74.0, y), tip, (tip.0, tip.1 - h), (cx - 74.0, yt)],
            true,
        ),
        &mix(b.wall, l.shade, 0.16),
    );
    s += &el(
        &poly_d(
            &[tip, (cx + 74.0, y), (cx + 74.0, yt), (tip.0, tip.1 - h)],
            true,
        ),
        &lit,
    );
    s += &el(
        &poly_d(
            &[
                (cx - 84.0, y + 2.0),
                (tip.0, tip.1 + 8.0),
                (tip.0, tip.1 - 34.0),
                (cx - 74.0, y - 34.0),
            ],
            true,
        ),
        &mix(b.wall, l.shade, 0.08),
    );
    s += &el(
        &poly_d(
            &[
                (tip.0, tip.1 + 8.0),
                (cx + 84.0, y + 2.0),
                (cx + 74.0, y - 34.0),
                (tip.0, tip.1 - 34.0),
            ],
            true,
        ),
        &lt(&lit, 0.15),
    );
    s += &line(
        &poly_d(
            &[
                (cx - 74.0, y - 35.0),
                (tip.0, tip.1 - 35.0),
                (cx + 74.0, y - 35.0),
            ],
            false,
        ),
        b.trim,
        3.2,
    );
    s += &line(
        &poly_d(
            &[
                (cx - 74.0, yt - 4.0),
                (tip.0, tip.1 - h - 4.0),
                (cx + 74.0, yt - 4.0),
            ],
            false,
        ),
        b.trim,
        8.0,
    );
    s += &line_a(
        &format!("M{} {}V{}", n(tip.0), n(tip.1 + 6.0), n(tip.1 - h - 6.0)),
        "#fff6e0",
        1.6,
        0.6,
    );
    // the gate at the head of the lane
    let gx = x0 + 44.0;
    s += &rect(gx - 15.0, y - 44.0, 30.0, 44.0, b.trim);
    s += &el(
        &format!("M{} {}v-26a11 11 0 0 1 22 0v26Z", n(gx - 11.0), n(y)),
        "#4a3a2a",
    );
    sc.taken.push([x0 + dx, y + dy, x1, y + 46.0]);
    sc.keep
        .push(([x0 + dx, yt + dy - 110.0, x1 + 10.0, y + 44.0], y + 44.0));
    sc.put(y + 44.0, s);
}

/// The morning market inside the bend of the street: stalls under striped canvas, crates of
/// lemons and oranges, barrels, the catch in its baskets.
fn naples_market(sc: &mut Scene) {
    for (x, y, canvas) in [
        (770.0, 1304.0, "#b8493a"),
        (900.0, 1262.0, "#3f7a5a"),
        (1000.0, 1330.0, "#c98f2e"),
        (870.0, 1372.0, "#3d6890"),
    ] {
        stall(sc, x, y, canvas);
    }
    let fruit = ["#f2d23a", "#ee9a2a", "#f6dc4a", "#c8442e"];
    for (i, (x, y, k)) in [
        (700.0, 1262.0, 3),
        (836.0, 1204.0, 2),
        (960.0, 1180.0, 3),
        (700.0, 1356.0, 2),
        (952.0, 1418.0, 2),
    ]
    .into_iter()
    .enumerate()
    {
        if sc.fits(
            [x - 30.0, y - 60.0, x + 60.0, y],
            [x - 30.0, y - 20.0, x + 60.0, y],
            -6.0,
        ) {
            crates(sc, x, y, k, fruit[i % fruit.len()]);
        }
    }
    barrels(sc, 1040.0, 1252.0, 2);
    barrels(sc, 690.0, 1420.0, 2);
    // the catch, set out in flat baskets on the ground
    let mut s = String::new();
    for (x, y) in [
        (768.0, 1352.0),
        (802.0, 1362.0),
        (836.0, 1350.0),
        (1010.0, 1372.0),
        (1044.0, 1380.0),
    ] {
        s += &ell((x, y), 15.0, 7.0, "#8a6a3c");
        s += &ell((x, y - 1.5), 13.0, 5.5, "#b89258");
        s += &line(
            &format!(
                "M{} {}l7 -2M{} {}l7 2M{} {}l-6 -1",
                n(x - 8.0),
                n(y - 1.0),
                n(x - 2.0),
                n(y - 3.0),
                n(x + 7.0),
                n(y + 1.0)
            ),
            "#dfe8ea",
            2.6,
        );
    }
    sc.ground += &s;
}

/// The public garden between the street and the bay: lawns inside a low wall, gravel walks
/// round the fountain, flower beds, orange trees and holm oaks, palms along the promenade.
fn naples_garden(sc: &mut Scene) {
    let g = [
        (962.0, 1128.0),
        (1092.0, 1084.0),
        (1236.0, 1034.0),
        (1336.0, 988.0),
        (1410.0, 1000.0),
        (1420.0, 1130.0),
        (1330.0, 1178.0),
        (1236.0, 1222.0),
        (1140.0, 1288.0),
        (1050.0, 1318.0),
        (994.0, 1236.0),
    ];
    let shape = curve(&[g.as_slice(), &g[..1]].concat(), 6);
    sc.ground += &format!(
        r##"<path d="{}" fill="#93a55c" stroke="#e4d8b6" stroke-width="7" stroke-linejoin="round"/>"##,
        poly_d(&shape, true)
    );
    for i in 0..7 {
        let c = (sc.rng.r(1020.0, 1380.0), sc.rng.r(1040.0, 1280.0));
        if inside(&shape, (c.0 - 60.0, c.1)) && inside(&shape, (c.0 + 60.0, c.1)) {
            sc.patch(c, 60.0, 26.0, ["#a3b266", "#84984e"][i % 2], 0.5);
        }
    }
    // gravel walks: one round the fountain, four out to the gates
    let c = (1206.0, 1146.0);
    let gravel = "#e6d9b4";
    let walks = format!(
        "M{} {}L{} {}M{} {}L1010 1220M{} {}L1400 1066M{} {}L1262 1040M{} {}L1150 1270",
        n(c.0),
        n(c.1),
        n(c.0),
        n(c.1),
        n(c.0),
        n(c.1),
        n(c.0),
        n(c.1),
        n(c.0),
        n(c.1),
        n(c.0),
        n(c.1)
    );
    sc.ground += &line_a(&walks, "#5f7038", 22.0, 0.25);
    sc.ground += &line(&walks, gravel, 16.0);
    sc.ground += &ell_a(c, 92.0, 62.0, "#5f7038", 0.25);
    sc.ground += &ell(c, 88.0, 58.0, gravel);
    sc.ground += &ell(c, 64.0, 38.0, "#93a55c");
    sc.ground += &ell(c, 60.0, 34.0, gravel);
    fountain(sc, c.0, c.1 + 12.0);
    for (x, y, rx) in [
        (1092.0, 1150.0, 44.0),
        (1330.0, 1106.0, 40.0),
        (1106.0, 1236.0, 36.0),
        (1300.0, 1040.0, 30.0),
    ] {
        flower_bed(sc, (x, y), rx, rx * 0.42);
    }
    let orange: ([&'static str; 3], &'static str) = (["#2c5226", "#467032", "#6e9a42"], "#ee9a2a");
    let oak: ([&'static str; 3], &'static str) = (["#2a4424", "#3f5e30", "#6a8a48"], "");
    for (i, (x, y)) in [
        (1040.0, 1170.0),
        (1150.0, 1122.0),
        (1262.0, 1082.0),
        (1360.0, 1050.0),
        (1384.0, 1140.0),
        (1290.0, 1182.0),
        (1196.0, 1240.0),
        (1068.0, 1278.0),
        (1016.0, 1250.0),
    ]
    .into_iter()
    .enumerate()
    {
        let (cols, fruit) = if i % 3 == 2 { oak } else { orange };
        let s = if fruit.is_empty() { 34.0 } else { 25.0 };
        if sc.fits(
            [x - s, y - s * 2.0, x + s, y],
            [x - 6.0, y - 4.0, x + 6.0, y],
            -8.0,
        ) {
            small_tree(sc, x, y, s, cols, fruit);
            sc.taken.push([x - 6.0, y - 4.0, x + 6.0, y]);
        }
    }
    for (x, y) in [(1160.0, 1196.0), (1262.0, 1150.0)] {
        bench(sc, x, y);
    }
}

/// The shore: palms and gas lamps along the promenade, bollards on the quay, boats hauled up
/// on the beach, nets drying on their racks.
fn naples_shore(sc: &mut Scene) {
    let shore = curve(&NAPLES_SHORE, 10);
    let walk = offset(&shore[30..], -40.0);
    for (i, p) in walk.iter().enumerate().skip(2).step_by(5) {
        if p.0 > 1960.0 {
            break;
        }
        if (i / 5) % 2 == 0 {
            if sc.fits(
                [p.0 - 50.0, p.1 - 190.0, p.0 + 50.0, p.1 - 10.0],
                [p.0 - 8.0, p.1 - 16.0, p.0 + 8.0, p.1 - 10.0],
                -8.0,
            ) {
                palm(sc, p.0, p.1 - 12.0, 150.0);
            }
        } else {
            gas_lamp(sc, p.0, p.1 - 14.0, false);
        }
    }
    let mut s = String::new();
    for p in offset(&shore[30..], -5.0).iter().skip(3).step_by(7) {
        bollard(&mut s, p.0, p.1);
    }
    sc.ground += &s;
    for (x, y, k, ang) in [
        (1122.0, 1330.0, 1.05, -0.72),
        (1190.0, 1278.0, 1.0, -0.55),
        (1266.0, 1242.0, 0.95, -0.32),
        (1012.0, 1500.0, 1.1, -1.15),
        (1346.0, 1228.0, 0.85, -0.2),
    ] {
        beached(sc, x, y, k, ang);
    }
    net_rack(sc, 1064.0, 1408.0);
    // coils of rope and a heap of nets with their cork floats
    let mut s = String::new();
    coil(&mut s, 1160.0, 1318.0, 9.0);
    coil(&mut s, 1000.0, 1560.0, 10.0);
    s += &ell((1232.0, 1262.0), 22.0, 9.0, "#7a6a4e");
    s += &ell((1230.0, 1259.0), 17.0, 6.0, "#94825e");
    s += &line(
        "M1218 1258h0M1226 1262h0M1236 1257h0M1242 1262h0",
        "#e0a040",
        4.0,
    );
    sc.ground += &s;
}

/// A round stone fountain with a basin, a column and its jets of water.
fn fountain(sc: &mut Scene, x: f32, y: f32) {
    if !sc.fits(
        [x - 50.0, y - 80.0, x + 50.0, y + 10.0],
        [x - 50.0, y - 24.0, x + 50.0, y + 10.0],
        0.0,
    ) {
        return;
    }
    sc.blot((x - 14.0, y + 2.0), 56.0, 16.0);
    let mut s = ell((x, y - 4.0), 48.0, 16.0, "#9a9284");
    s += &ell((x, y - 10.0), 48.0, 16.0, "#cfc7b6");
    s += &ell((x, y - 10.0), 41.0, 12.5, "#5f93a4");
    s += &ell((x - 8.0, y - 13.0), 22.0, 5.0, "#a6d0d8");
    s += &rect(x - 5.0, y - 52.0, 10.0, 42.0, "#d8d0c0");
    s += &ell((x, y - 52.0), 16.0, 5.0, "#cfc7b6");
    s += &line_a(
        &format!(
            "M{} {}q-14 -10 -26 14M{} {}q14 -10 26 14M{} {}v-16",
            n(x),
            n(y - 56.0),
            n(x),
            n(y - 56.0),
            n(x),
            n(y - 56.0)
        ),
        "#e8f6f8",
        2.0,
        0.85,
    );
    sc.taken.push([x - 50.0, y - 24.0, x + 50.0, y + 10.0]);
    sc.put(y, s);
    note(
        y,
        Life::Water {
            b: [x - 44.0, y - 26.0, x + 44.0, y + 4.0],
        },
    );
    note(
        y,
        Life::Fountain {
            x,
            y: y - 10.0,
            r: 41.0,
            top: y - 72.0,
        },
    );
}

/// A stack of wooden crates heaped with lemons.
fn crates(sc: &mut Scene, x: f32, y: f32, k: usize, fruit: &str) {
    let mut s = String::new();
    sc.blot((x + 10.0, y - 2.0), 34.0 + k as f32 * 10.0, 9.0);
    for i in 0..k {
        let (cx, cy) = (
            x + i as f32 * 30.0 - (i / 2) as f32 * 45.0,
            y - (i / 2) as f32 * 22.0,
        );
        s += &rect(cx - 14.0, cy - 20.0, 28.0, 20.0, "#b08456");
        s += &dash(
            &format!("M{} {}H{}", n(cx - 14.0), n(cy - 10.0), n(cx + 14.0)),
            "#7a5634",
            20.0,
            1.2,
            6.0,
        );
        s += &el(
            &fine_d(&[
                (cx - 14.0, cy - 20.0),
                (cx + 14.0, cy - 20.0),
                (cx + 18.0, cy - 27.0),
                (cx - 10.0, cy - 27.0),
            ]),
            "#8a6440",
        );
        let mut d = String::new();
        for m in 0..7 {
            let _ = write!(
                d,
                "M{} {}h0",
                n(cx - 9.0 + (m % 4) as f32 * 7.0 + (m / 4) as f32 * 3.0),
                n(cy - 25.0 + (m / 4) as f32 * 4.0)
            );
        }
        s += &line(&d, fruit, 6.0);
    }
    sc.taken.push([x - 30.0, y - 20.0, x + 60.0, y]);
    sc.put(y, s);
}

/// Market stall with a canvas roof striped in `canvas`, baskets of fruit on its counter.
fn stall(sc: &mut Scene, x: f32, y: f32, canvas: &str) {
    let mut s = String::new();
    note(
        y,
        Life::Hang {
            b: [x - 62.0, y - 84.0, x + 62.0, y - 50.0],
        },
    );
    sc.blot((x - 20.0, y), 70.0, 14.0);
    s += &line(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(x - 48.0),
            n(y),
            n(y - 80.0),
            n(x + 48.0),
            n(y),
            n(y - 80.0)
        ),
        "#5a4028",
        3.0,
    );
    s += &rect(x - 50.0, y - 34.0, 100.0, 26.0, "#9a6c42");
    s += &rect(x - 52.0, y - 38.0, 104.0, 5.0, "#c09060");
    let fruits = ["#f2d23a", "#e8862a", "#c83a2a", "#8ab040"];
    for (i, fr) in fruits.iter().enumerate() {
        let bx = x - 36.0 + i as f32 * 24.0;
        s += &ell((bx, y - 40.0), 10.0, 4.0, "#7a5634");
        s += &ell((bx, y - 43.0), 8.0, 4.0, fr);
    }
    let mut red = String::new();
    for i in (0..6).step_by(2) {
        let _ = write!(
            red,
            "M{} {}h20l-2 -26h-16Z",
            n(x - 60.0 + i as f32 * 20.0),
            n(y - 78.0)
        );
    }
    s += &el(
        &format!("M{} {}h120l-12 -26h-96Z", n(x - 60.0), n(y - 78.0)),
        "#f1e4c4",
    );
    s += &el(&red, canvas);
    s += &el(
        &format!("M{} {}h120l-12 -26h-96Z", n(x - 60.0), n(y - 78.0)),
        &sc.canvas.clone(),
    );
    s += &rect(x - 60.0, y - 79.0, 120.0, 4.0, &dk(canvas, 0.2));
    sc.taken.push([x - 60.0, y - 30.0, x + 60.0, y]);
    sc.put(y, s);
}

/// The morning light over the town: the glow rising from the bay.
fn naples_light(sc: &mut Scene) {
    let sun = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#ffd49a", 0.28),
            (0.5, "#ffcc96", 0.12),
            (1.0, "#ffcc96", 0.0),
        ],
    );
    sc.air += &ell((1780.0, 1300.0), 900.0, 600.0, &sun);
}

// ───────────────────────── shared props ─────────────────────────

/// Upright box seen from the high oblique view: front face, side face (`dx` > 0 shows the
/// right side) and top.
#[allow(clippy::too_many_arguments)]
fn box3(
    s: &mut String,
    x: f32,
    yb: f32,
    w: f32,
    h: f32,
    (dx, dy): P,
    front: &str,
    side: &str,
    top: &str,
) {
    let (x1, yt) = (x + w, yb - h);
    let sx = if dx > 0.0 { x1 } else { x };
    *s += &el(
        &fine_d(&[(sx, yb), (sx + dx, yb + dy), (sx + dx, yt + dy), (sx, yt)]),
        side,
    );
    *s += &el(
        &fine_d(&[(x, yt), (x1, yt), (x1 + dx, yt + dy), (x + dx, yt + dy)]),
        top,
    );
    *s += &rect(x, yt, w, h, front);
}

/// A window lit from inside, shutters open (the venues keep their lamps on).
#[allow(clippy::too_many_arguments)]
fn lit_window(
    sc: &mut Scene,
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    trim: &str,
    shutter: &str,
) {
    let id = sc.sym(&format!("lw{w}x{h}{trim}{shutter}"), |sc| {
        window_body(sc, w, h, trim, shutter, true, true, false, false)
    });
    *s += &use_at(&id, x, y);
}

/// Warm halo of a lamp, for the `air` layer or an item.
fn halo(sc: &mut Scene, c: P, r: f32, op: f32) -> String {
    if r <= 60.0 {
        note(
            c.1 + 40.0,
            Life::Lamp {
                x: c.0,
                y: c.1,
                r,
                fire: false,
            },
        );
    }
    let key = format!("halo{op}");
    let g = match sc.syms.get(&key) {
        Some(g) => g.clone(),
        None => {
            let g = sc.radb(
                (0.5, 0.5),
                0.5,
                &[
                    (0.0, "#ffe2a0", op),
                    (0.45, "#ffc870", op * 0.45),
                    (1.0, "#ffc870", 0.0),
                ],
            );
            sc.syms.insert(key, g.clone());
            g
        }
    };
    ell(c, r, r * 0.8, &g)
}

/// Barrels lying in a pyramid, their ends towards the viewer.
fn barrels(sc: &mut Scene, x: f32, y: f32, rows: usize) {
    let r = 13.0;
    let id = sc.sym("barrel", |_| {
        let mut s = circ((0.0, 0.0), r, "#5a3a22");
        s += &circ((0.0, 0.0), r - 2.5, "#a8784a");
        s += &line_a("M-6 -9V9M0 -10.5V10.5M6 -9V9", "#7a5232", 0.9, 0.8);
        s += &format!(
            r##"<circle r="{}" fill="none" stroke="#3a3430" stroke-width="1.8"/>"##,
            n(r - 1.2)
        );
        s += &circ((3.0, -3.0), 1.6, "#4a3020");
        s
    });
    sc.blot((x - 12.0, y - 2.0), r * rows as f32 * 1.5, 10.0);
    let mut s = String::new();
    for row in 0..rows {
        let k = rows - row;
        for i in 0..k {
            let cx = x + (i as f32 - (k - 1) as f32 / 2.0) * r * 2.05;
            s += &use_at(&id, cx, y - r - row as f32 * r * 1.75);
        }
    }
    let w = rows as f32 * r * 1.1;
    sc.taken.push([x - w, y - 20.0, x + w, y]);
    sc.put(y, s);
}

/// A coil of rope on the ground.
fn coil(s: &mut String, x: f32, y: f32, r: f32) {
    *s += &ell((x, y), r, r * 0.42, "#8a6a3e");
    let mut d = String::new();
    for k in 0..4 {
        let rr = r * (1.0 - k as f32 * 0.22);
        let _ = write!(
            d,
            "M{} {}a{} {} 0 1 0 {} 0",
            n(x - rr),
            n(y - k as f32 * 1.6),
            n(rr),
            n(rr * 0.42),
            n(rr * 2.0)
        );
    }
    *s += &line(&d, "#d4b47a", 2.2);
    *s += &ell((x, y - 6.0), r * 0.2, r * 0.09, "#5a4028");
}

/// Iron mooring bollard.
fn bollard(s: &mut String, x: f32, y: f32) {
    *s += &el(
        &format!("M{} {}h12l-2 -12q4 -2 4 -5h-16q0 3 4 5Z", n(x - 6.0), n(y)),
        "#2b2c2e",
    );
    *s += &ell((x, y - 17.0), 8.0, 3.0, "#45484c");
}

/// An anchor (ring, shank, stock, curved arms).
fn anchor(c: P, k: f32, color: &str) -> String {
    let (x, y) = c;
    line(
        &format!(
            "M{x0} {y0}a{r} {r} 0 1 1 0.1 0M{x} {y1}V{y2}M{sa} {y3}H{sb}M{a0} {y4}Q{x} {y5} {a1} {y4}M{a0} {y4}l{f} {fy}M{a1} {y4}l{nf} {fy}",
            x0 = n(x),
            y0 = n(y - 10.0 * k),
            r = n(3.0 * k),
            x = n(x),
            y1 = n(y - 7.0 * k),
            y2 = n(y + 10.0 * k),
            sa = n(x - 6.0 * k),
            sb = n(x + 6.0 * k),
            y3 = n(y - 4.0 * k),
            a0 = n(x - 9.0 * k),
            a1 = n(x + 9.0 * k),
            y4 = n(y + 3.0 * k),
            y5 = n(y + 16.0 * k),
            f = n(2.5 * k),
            nf = n(-2.5 * k),
            fy = n(-3.0 * k)
        ),
        color,
        1.8 * k,
    )
}

/// Small Italian tricolour flying from a staff, streaming towards `dir`.
fn tricolour(p: P, dir: f32, k: f32) -> String {
    let (x, y) = p;
    let (x0, x1) = if dir > 0.0 {
        (x, x + 24.0 * k)
    } else {
        (x - 24.0 * k, x)
    };
    note(
        y + 30.0,
        Life::Flag {
            b: [x0, y - 30.0 * k, x1, y - 16.0 * k],
            dir,
        },
    );
    let mut s = line(
        &format!("M{} {}V{}", n(x), n(y), n(y - 30.0 * k)),
        "#3a2e24",
        1.4,
    );
    for (i, c) in ["#2f7a4a", "#f4f0e4", "#c8322e"].iter().enumerate() {
        let x0 = x + dir * 8.0 * k * i as f32;
        s += &el(
            &fine_d(&[
                (x0, y - 30.0 * k + i as f32 * 0.6),
                (x0 + dir * 8.0 * k, y - 29.0 * k + i as f32 * 0.9),
                (x0 + dir * 8.0 * k, y - 17.0 * k + i as f32 * 0.9),
                (x0, y - 18.0 * k + i as f32 * 0.6),
            ]),
            c,
        );
    }
    s
}

// ───────────────────────── region 1: Genoa ─────────────────────────

/// The far shore of the harbour, left to right.
const GENOA_FAR: [P; 12] = [
    (-20.0, 1070.0),
    (120.0, 1062.0),
    (250.0, 1040.0),
    (340.0, 1010.0),
    (520.0, 1004.0),
    (700.0, 996.0),
    (880.0, 982.0),
    (1080.0, 962.0),
    (1300.0, 952.0),
    (1520.0, 946.0),
    (1740.0, 940.0),
    (1940.0, 936.0),
];
/// The near quay, right to left, then along the bottom edge.
const GENOA_NEAR: [P; 12] = [
    (1940.0, 1218.0),
    (1700.0, 1214.0),
    (1500.0, 1220.0),
    (1390.0, 1226.0),
    (1300.0, 1244.0),
    (1200.0, 1292.0),
    (1060.0, 1372.0),
    (940.0, 1442.0),
    (840.0, 1512.0),
    (760.0, 1590.0),
    (730.0, 1700.0),
    (-20.0, 1700.0),
];

/// The shore of the Lanterna's headland, from the cathedral square round to the map's edge.
const GENOA_HEAD: [P; 8] = [
    (196.0, 610.0),
    (236.0, 700.0),
    (292.0, 790.0),
    (326.0, 900.0),
    (322.0, 1000.0),
    (262.0, 1052.0),
    (130.0, 1080.0),
    (-40.0, 1088.0),
];

fn genoa() -> String {
    let light = Light {
        shadow: (-0.3, -0.12),
        shade: "#2c4060",
        shade_a: 0.22,
        sun: "#fff1cc",
        front: 0.12,
        side: 1.0,
        lamps: 0.0,
    };
    let mut sc = Scene::new(1, light, "#b9b09e");
    sc.roof_life = 0.3;
    sc.lanes = false;
    let water: Vec<P> = GENOA_FAR.iter().chain(GENOA_NEAR.iter()).copied().collect();
    genoa_ground(&mut sc, &water);
    genoa_headland(&mut sc);
    super::note_water_except(&water, &[[-60.0, 980.0, 345.0, 1170.0]]);
    genoa_yards(&mut sc);
    let square = genoa_square(&mut sc);
    genoa_path(&mut sc, &water, &square);
    genoa_tavern(&mut sc);
    lanterna(&mut sc, 100.0, 930.0);
    genoa_ships(&mut sc, &water);
    genoa_town(&mut sc);
    genoa_quay(&mut sc);
    genoa_docks(&mut sc);
    sc.finish()
}

/// Stone quays and streets, the terraced hills above the town, the harbour water with its
/// quay walls.
fn genoa_ground(sc: &mut Scene, water: &[P]) {
    let tones = ["#c4bba8", "#aea591", "#bdb39e", "#cbc2ae", "#a59c88"];
    for i in 0..18 {
        let c = (sc.rng.r(-50.0, W + 50.0), sc.rng.r(-50.0, H + 50.0));
        let (rx, ry) = (sc.rng.r(120.0, 260.0), sc.rng.r(60.0, 130.0));
        sc.patch(c, rx, ry, tones[i % tones.len()], 0.5);
    }
    sc.flagstones(4.0, H, 24.0, 44.0, "#857c6a", 0.18);
    // the hills behind the town: terraces of olives climbing out of sight
    let hill = [
        (-40.0, -60.0),
        (1960.0, -60.0),
        (1960.0, 246.0),
        (1700.0, 222.0),
        (1400.0, 240.0),
        (1100.0, 214.0),
        (800.0, 236.0),
        (520.0, 208.0),
        (260.0, 232.0),
        (-40.0, 216.0),
    ];
    let hg = sc.lin(
        (0.0, 0.0),
        (0.0, 246.0),
        &[
            (0.0, "#7f9458", 1.0),
            (0.55, "#93a166", 1.0),
            (1.0, "#a9aa84", 0.0),
        ],
    );
    sc.ground += &el(&poly_d(&hill, true), &hg);
    let mut dark = String::new();
    let mut lit = String::new();
    for (k, y0) in [40.0f32, 92.0, 144.0].iter().enumerate() {
        let wave = |x: f32| {
            y0 + 10.0 * (x * 0.006 + k as f32 * 1.7).sin() + 5.0 * (x * 0.017 + k as f32).sin()
        };
        let pts: Vec<P> = (0..=40)
            .map(|i| (-20.0 + i as f32 * 49.0, wave(-20.0 + i as f32 * 49.0)))
            .collect();
        sc.ground += &line_a(
            &smooth_d(
                &pts.iter()
                    .map(|p| (p.0 - 2.0, p.1 + 4.0))
                    .collect::<Vec<P>>(),
                false,
            ),
            "#4a5a34",
            4.0,
            0.25,
        );
        sc.ground += &line_a(&smooth_d(&pts, false), "#cfc6a6", 2.6, 0.75);
        let mut x = sc.rng.r(0.0, 30.0);
        while x < W {
            if sc.rng.chance(0.8) {
                let y = wave(x) - sc.rng.r(14.0, 24.0);
                let _ = write!(dark, "M{} {}h0", ni(x), ni(y));
                let _ = write!(lit, "M{} {}h0", ni(x + 2.0), ni(y - 3.0));
            }
            x += sc.rng.r(26.0, 44.0);
        }
    }
    sc.ground += &line(&dark, "#56703f", 17.0);
    sc.ground += &line(&lit, "#7d9858", 9.0);
    // the harbour
    let wg = sc.lin(
        (0.0, 940.0),
        (0.0, 1600.0),
        &[
            (0.0, "#7ab2b4", 1.0),
            (0.3, "#5894a4", 1.0),
            (1.0, "#356a86", 1.0),
        ],
    );
    sc.ground += &el(&smooth_d(water, true), &wg);
    let mut waves = String::new();
    let mut glints = String::new();
    for _ in 0..280 {
        let (x, y) = (sc.rng.r(0.0, W), sc.rng.r(990.0, 1600.0));
        if !inside(water, (x, y)) || !inside(water, (x, y - 16.0)) || !inside(water, (x + 30.0, y))
        {
            continue;
        }
        let w = sc.rng.r(12.0, 30.0);
        let d = format!("M{} {}q{} -3 {} 0", ni(x), ni(y), ni(w / 2.0), ni(w));
        if x > 1250.0 && sc.rng.chance(0.55) {
            glints += &d;
        } else {
            waves += &d;
        }
    }
    sc.ground += &line_a(&waves, "#e6f4f0", 1.6, 0.45);
    sc.ground += &line_a(&glints, "#fffbe6", 2.4, 0.8);
    // the far quay: its coping, its wall of granite blocks, the dark wet line at the water
    let top: Vec<P> = GENOA_FAR.iter().filter(|p| p.0 > 300.0).copied().collect();
    let shifted = |dy: f32| top.iter().map(|p| (p.0, p.1 + dy)).collect::<Vec<P>>();
    sc.ground += &el_a(
        &poly_d(
            &[shifted(18.0), shifted(60.0).into_iter().rev().collect()].concat(),
            true,
        ),
        "#24465a",
        0.25,
    );
    sc.ground += &el(
        &poly_d(
            &[top.clone(), shifted(20.0).into_iter().rev().collect()].concat(),
            true,
        ),
        "#8e8676",
    );
    sc.ground += &dash(&poly_d(&shifted(10.0), false), "#6e6758", 20.0, 1.4, 26.0);
    sc.ground += &line_a(&poly_d(&shifted(19.0), false), "#2e3a3c", 3.0, 0.6);
    sc.ground += &line(&poly_d(&top, false), "#d8d0bc", 4.0);
    // steps cut into the quay, down to the water
    let (sx, sy) = (892.0, 981.0);
    sc.ground += &el(
        &fine_d(&[
            (sx, sy),
            (sx + 58.0, sy - 6.0),
            (sx + 58.0, sy + 20.0),
            (sx, sy + 26.0),
        ]),
        "#a39b8a",
    );
    let mut treads = String::new();
    for k in 1..5 {
        let _ = write!(treads, "M{} {}l58 -6", n(sx), n(sy + k as f32 * 5.2));
    }
    sc.ground += &line_a(&treads, "#5e584c", 1.3, 0.7);
    sc.ground += &line_a(
        &format!("M{} {}l58 -6", n(sx), n(sy + 25.0)),
        "#f4faf6",
        1.6,
        0.6,
    );
    // the near quay's coping
    let near = &GENOA_NEAR[..11];
    sc.ground += &line(&poly_d(near, false), "#cfc7b2", 9.0);
    sc.ground += &line_a(
        &poly_d(
            &near.iter().map(|p| (p.0, p.1 - 5.0)).collect::<Vec<P>>(),
            false,
        ),
        "#2a4658",
        2.5,
        0.4,
    );
}

/// The Lanterna's headland and the green slope behind it: grass above, bare stone at the
/// brink, the cliff dropping to the surf, skerries offshore, a parapet towards the town and
/// the path to the fort's gate.
fn genoa_headland(sc: &mut Scene) {
    let coast = curve(&GENOA_HEAD, 8);
    let mut top = vec![(-40.0, 398.0), (196.0, 398.0)];
    top.extend(coast.iter().copied());
    let gg = sc.lin(
        (0.0, 400.0),
        (0.0, 1090.0),
        &[
            (0.0, "#8a9a5e", 1.0),
            (0.5, "#97a066", 1.0),
            (1.0, "#a79f78", 1.0),
        ],
    );
    sc.ground += &el(&poly_d(&top, true), &gg);
    for (c, rx, ry, col) in [
        ((50.0, 500.0), 110.0, 46.0, "#7d9052"),
        ((120.0, 660.0), 96.0, 44.0, "#82945a"),
        ((60.0, 790.0), 84.0, 36.0, "#a8a674"),
        ((40.0, 980.0), 90.0, 40.0, "#8e9a62"),
        ((210.0, 960.0), 70.0, 34.0, "#a9a472"),
    ] {
        sc.patch(c, rx, ry, col, 0.7);
    }
    // bare rock along the brink
    let brink: Vec<P> = coast[18..].to_vec();
    let inner: Vec<P> = offset(&brink, 1.0)
        .iter()
        .zip(&brink)
        .enumerate()
        .map(|(i, (o, b))| {
            let k = 26.0 + 16.0 * ((i as f32 * 1.3).sin() * 0.5 + 0.5) + sc.rng.r(0.0, 8.0);
            (b.0 + (o.0 - b.0) * k, b.1 + (o.1 - b.1) * k)
        })
        .collect();
    let band = [brink.clone(), inner.iter().rev().copied().collect()].concat();
    sc.ground += &el(&smooth_d(&band, true), "#b7a686");
    let mut cracks = String::new();
    for (b, i) in brink.iter().zip(&inner).skip(1).step_by(2) {
        let (a, c) = (
            lerp(*b, *i, sc.rng.r(0.1, 0.3)),
            lerp(*b, *i, sc.rng.r(0.6, 0.95)),
        );
        let _ = write!(
            cracks,
            "M{} {}L{} {}",
            ni(a.0),
            ni(a.1),
            ni(c.0 + sc.rng.r(-8.0, 8.0)),
            ni(c.1 + sc.rng.r(-4.0, 4.0))
        );
    }
    sc.ground += &line_a(&cracks, "#6e5e48", 1.3, 0.4);
    // the cliff: from where the quay ends round to the edge of the map
    let edge: Vec<P> = coast[32..].to_vec();
    let foot: Vec<P> = edge
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let h = 58.0 * (i as f32 / 3.0).min(1.0);
            (
                p.0 + sc.rng.r(-3.0, 3.0),
                p.1 + h + sc.rng.r(-4.0, 4.0) * (h / 58.0),
            )
        })
        .collect();
    let face = [edge.clone(), foot.iter().rev().copied().collect()].concat();
    let cg = sc.lin(
        (0.0, 1000.0),
        (0.0, 1150.0),
        &[
            (0.0, "#b09c7e", 1.0),
            (0.4, "#8a765e", 1.0),
            (1.0, "#544a3e", 1.0),
        ],
    );
    sc.ground += &el(&poly_d(&face, true), &cg);
    let mut facets = [String::new(), String::new()];
    let mut seams = String::new();
    for i in 0..edge.len() - 1 {
        let q = [edge[i], edge[i + 1], foot[i + 1], foot[i]];
        if i % 3 != 2 {
            facets[i % 3] += &poly_d(&q, true);
        }
        if sc.rng.chance(0.7) {
            let (a, b) = (
                lerp(edge[i], foot[i], sc.rng.r(0.05, 0.3)),
                lerp(edge[i], foot[i], sc.rng.r(0.55, 0.95)),
            );
            let _ = write!(
                seams,
                "M{} {}L{} {}",
                ni(a.0),
                ni(a.1),
                ni(b.0 + sc.rng.r(-5.0, 5.0)),
                ni(b.1)
            );
        }
    }
    sc.ground += &el_a(&facets[0], "#d8c6a4", 0.28);
    sc.ground += &el_a(&facets[1], "#3a3026", 0.2);
    for f in [0.34, 0.66] {
        let strata: Vec<P> = edge
            .iter()
            .zip(&foot)
            .map(|(a, b)| lerp(*a, *b, f + sc.rng.r(-0.06, 0.06)))
            .collect();
        sc.ground += &line_a(&poly_d(&strata, false), "#3e3428", 1.6, 0.32);
    }
    sc.ground += &line_a(&seams, "#3a3026", 1.3, 0.4);
    sc.ground += &line_a(&poly_d(&edge, false), "#e4d6b8", 2.2, 0.8);
    // surf at its foot, and the skerries
    sc.ground += &line_a(&smooth_d(&foot[2..], false), "#f4faf6", 9.0, 0.22);
    sc.ground += &dash(&smooth_d(&foot[2..], false), "#fbfffc", 2.6, 15.0, 8.0);
    for (x, y, r) in [
        (286.0, 1112.0, 13.0),
        (214.0, 1150.0, 17.0),
        (150.0, 1164.0, 9.0),
        (64.0, 1172.0, 15.0),
        (318.0, 1074.0, 8.0),
        (-4.0, 1166.0, 11.0),
    ] {
        sc.ground += &ell_a((x, y + r * 0.4), r * 1.5, r * 0.5, "#f4faf6", 0.4);
        let rock = blob(&mut sc.rng, (x, y), r, r * 0.6, 7, 0.2);
        sc.ground += &el(&smooth_d(&rock, true), "#5e5446");
        sc.ground += &ell((x + r * 0.15, y - r * 0.2), r * 0.5, r * 0.24, "#9a8a70");
    }
    // broom in flower on the slope
    let mut bush = String::new();
    let mut bloom = String::new();
    for (x, y) in [
        (96.0, 1000.0),
        (36.0, 930.0),
        (226.0, 1010.0),
        (20.0, 720.0),
        (150.0, 570.0),
        (88.0, 470.0),
        (268.0, 880.0),
        (20.0, 1040.0),
    ] {
        for _ in 0..5 {
            let p = (x + sc.rng.r(-14.0, 14.0), y + sc.rng.r(-6.0, 6.0));
            let _ = write!(bush, "M{} {}h0", ni(p.0), ni(p.1));
            let _ = write!(
                bloom,
                "M{} {}h0",
                ni(p.0 + sc.rng.r(-3.0, 3.0)),
                ni(p.1 - sc.rng.r(1.0, 5.0))
            );
        }
    }
    sc.ground += &line(&bush, "#5d7a44", 12.0);
    sc.ground += &line(&bloom, "#f0d040", 4.5);
    // the path to the fort's gate, the parapet between the headland and the town
    let earth = Paving {
        stone: "#cfc29c",
        kerb: "#9a9a6c",
        joint: "#9a9a6c",
        course: 0.0,
    };
    sc.street(
        &[
            (344.0, 922.0),
            (286.0, 954.0),
            (206.0, 972.0),
            (132.0, 962.0),
            (100.0, 926.0),
        ],
        11.0,
        &earth,
    );
    let kerb = poly_d(&coast[..33], false);
    sc.ground += &line_a(
        &poly_d(
            &coast[..33]
                .iter()
                .map(|p| (p.0 - 3.0, p.1 + 1.0))
                .collect::<Vec<P>>(),
            false,
        ),
        sc.light.shade,
        6.0,
        0.18,
    );
    sc.ground += &line(&kerb, "#d9d2c0", 5.0);
    sc.ground += &dash(&kerb, "#8f887a", 5.0, 1.2, 22.0);
    // the battery on the rock: a low wall along the brink, outcrops of bare stone
    for (x, y, r) in [
        (60.0, 1000.0, 15.0),
        (176.0, 1020.0, 11.0),
        (250.0, 914.0, 12.0),
        (24.0, 880.0, 10.0),
        (150.0, 1052.0, 9.0),
    ] {
        let rock = blob(&mut sc.rng, (x, y), r, r * 0.55, 7, 0.22);
        sc.ground += &el_a(
            &smooth_d(
                &rock
                    .iter()
                    .map(|p| (p.0 - 3.0, p.1 + 3.0))
                    .collect::<Vec<P>>(),
                true,
            ),
            sc.light.shade,
            0.2,
        );
        sc.ground += &el(&smooth_d(&rock, true), "#b3a488");
        sc.ground += &ell((x + r * 0.2, y - r * 0.14), r * 0.5, r * 0.2, "#d2c4a6");
    }
    sc.wall(
        &[
            (-30.0, 1052.0),
            (60.0, 1056.0),
            (140.0, 1048.0),
            (222.0, 1020.0),
            (276.0, 972.0),
        ],
        9.0,
        "#bcb096",
    );
}

/// What is laid flat on the ground about the town: the cathedral square, the alleys' shade,
/// the granite of the working quay with its rails, the shipyard and its slip.
fn genoa_yards(sc: &mut Scene) {
    // piazza San Lorenzo, a band of slate set in its flags
    let piazza = [
        (196.0, 604.0),
        (452.0, 604.0),
        (452.0, 784.0),
        (196.0, 784.0),
    ];
    sc.ground += &line_a(&poly_d(&piazza, true), sc.light.shade, 14.0, 0.1);
    sc.ground += &el(&poly_d(&piazza, true), "#8f887a");
    flag_fill(
        sc,
        &piazza,
        &["#dcd6c8", "#cec7b8", "#e4decf", "#c6bfae", "#d6d0c0"],
        22.0,
        (30.0, 52.0),
    );
    sc.ground += &line_a("M210 642H430V770H210Z", "#54545c", 5.0, 0.5);
    for r in [60.0, 66.0] {
        sc.ground += &format!(
            r##"<ellipse cx="322" cy="708" rx="{}" ry="{}" fill="none" stroke="#54545c" stroke-width="2.4" stroke-opacity=".5"/>"##,
            n(r * 1.5),
            n(r * 0.62)
        );
    }
    // the cathedral's steps
    sc.ground += &rect(194.0, 608.0, 214.0, 24.0, "#e6e0d2");
    sc.ground += &line_a("M194 614h214M194 620h214M194 626h214", "#6e685c", 1.2, 0.55);
    sc.ground += &line_a("M194 632h214", sc.light.shade, 3.0, 0.3);
    // the alleys between the blocks lie in shade
    sc.ground += &el_a(
        "M818 300h30v476h-30ZM194 180h48v226h-48Z",
        sc.light.shade,
        0.3,
    );
    // the working quay in granite, a darker apron along its edge
    let edge: Vec<P> = GENOA_NEAR[..10].iter().map(|p| (p.0, p.1 + 5.0)).collect();
    let mut yard = edge.clone();
    yard.extend([(760.0, 1640.0), (1960.0, 1640.0)]);
    sc.ground += &el(&poly_d(&yard, true), "#958e80");
    flag_fill(
        sc,
        &yard,
        &["#b9b2a2", "#ada696", "#c2bbab", "#a59e8e", "#b3ac9c"],
        23.0,
        (30.0, 54.0),
    );
    let back = offset(&edge, -46.0);
    let apron = [edge, back.into_iter().rev().collect()].concat();
    sc.ground += &el_a(&poly_d(&apron, true), "#6e6858", 0.22);
    // rails along the quay for the trucks
    sc.ground += &dash("M1536 1275H1960", "#6a5a48", 20.0, 5.0, 13.0);
    sc.ground += &line("M1536 1269H1960M1536 1281H1960", "#4a4844", 2.6);
    sc.ground += &line_a("M1536 1268H1960M1536 1280H1960", "#e4e0d6", 0.9, 0.7);
    // the shipyard: trodden earth strewn with chips, the slip running down into the water
    let earth = blob(&mut sc.rng, (1166.0, 1420.0), 172.0, 84.0, 12, 0.1);
    let eg = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#d6c08e", 1.0),
            (0.7, "#cdb98a", 0.95),
            (1.0, "#c4b48c", 0.0),
        ],
    );
    sc.ground += &el(&smooth_d(&earth, true), &eg);
    let mut chips = String::new();
    for _ in 0..110 {
        let a = sc.rng.f() * TAU;
        let r = sc.rng.f().sqrt();
        let _ = write!(
            chips,
            "M{} {}h{}",
            ni(1166.0 + a.cos() * 150.0 * r),
            ni(1424.0 + a.sin() * 66.0 * r),
            ni(sc.rng.r(3.0, 7.0))
        );
    }
    sc.ground += &line_a(&chips, "#f4e4b8", 1.8, 0.75);
    sc.ground += &dash("M934 1420H1296", "#6a5236", 30.0, 6.0, 17.0);
    sc.ground += &line("M930 1408H1296M930 1432H1296", "#4e3a26", 4.0);
    sc.ground += &line_a("M930 1406.5H1296M930 1430.5H1296", "#c8a878", 1.0, 0.6);
    sc.ground += &el_a("M920 1398h62l-22 46h-40Z", "#3f7890", 0.62);
    sc.ground += &line_a("M962 1404q10 16 -6 38", "#f4faf6", 2.0, 0.7);
}

fn genoa_square(sc: &mut Scene) -> Vec<P> {
    let sq = vec![
        (560.0, 770.0),
        (1150.0, 776.0),
        (1700.0, 776.0),
        (1704.0, 1012.0),
        (1150.0, 1012.0),
        (1110.0, 962.0),
        (880.0, 982.0),
        (700.0, 996.0),
        (560.0, 1000.0),
    ];
    sc.keep.push(([1100.0, 300.0, 1720.0, 776.0], 776.0));
    sc.taken.push([560.0, 782.0, 1720.0, 1030.0]);
    sq
}

/// Granite setts on the quays and up through the old town, a timber boardwalk on piles across
/// the harbour; granite fans for the landings on land, a round deck for the one on the water.
fn genoa_path(sc: &mut Scene, water: &[P], square: &[P]) {
    let wet: Vec<f32> = sc
        .track
        .p
        .iter()
        .enumerate()
        .filter(|(_, p)| inside(water, **p) && !inside(square, **p))
        .map(|(i, _)| i as f32 * sc.track.step)
        .collect();
    let (sa, sb) = (wet[0], wet[wet.len() - 1]);
    let land = [(-80.0, sa + 10.0), (sb - 10.0, sc.track.len + 80.0)];
    let edging = Edging {
        kerb: 11.0,
        stone: "#cbc4b2",
        joint: "#8a8270",
        every: 34.0,
        bed: "#5a554c",
        lip: "#fbf4e2",
    };
    let squares = [square.to_vec()];
    sc.pave_base(&edging, &squares, &land);
    // the pier's face under the square
    sc.ground += &rect(1139.0, 1023.0, 576.0, 22.0, "#8e8676");
    sc.ground += &dash("M1139 1034H1715", "#6e6758", 22.0, 1.4, 30.0);
    sc.ground += &line_a("M1139 1044H1715", "#2e3a3c", 3.0, 0.6);
    sc.ground += &el(&poly_d(square, true), "#8f887a");
    flag_fill(
        sc,
        square,
        &["#c9c2b2", "#b7b0a0", "#d3ccbc", "#aea796", "#c0b9a8"],
        24.0,
        (38.0, 66.0),
    );
    let tones = [
        "#9d9a94", "#8f8c87", "#aaa69e", "#86847f", "#b3afa6", "#9a958b",
    ];
    for sp in land {
        setts(sc, sp, &tones, "#f4f0e6");
    }
    for st in sc.stops_in(&land) {
        ring_landing(
            sc,
            st,
            &[
                (14.0, 30.0, 8, 0.0),
                (30.0, 46.0, 12, 0.5),
                (46.0, 58.0, 16, 0.0),
                (58.0, LAND, 20, 0.5),
            ],
            &tones,
            edging.bed,
            "#aaa69e",
        );
    }
    sc.pave_edges(&edging, &squares, &land);
    boardwalk(sc, (sa - 26.0, sb + 26.0), water);
}

/// Granite setts in staggered rows across the path between arc lengths `span`, around the
/// landings.
fn setts(sc: &mut Scene, span: (f32, f32), tones: &[&str], sheen: &str) {
    let row = 14.0;
    let mut paths = vec![String::new(); tones.len()];
    let mut hi = String::new();
    let stops = sc.stops;
    let mut s = span.0;
    let mut k = 0;
    while s < span.1 {
        let mut o = -HW - if k % 2 == 0 { 0.0 } else { 8.0 };
        while o < HW {
            let w = sc.rng.r(15.0, 22.0);
            let (a, b) = ((o + 0.9).max(-HW + 0.5), (o + w - 0.9).min(HW - 0.5));
            o += w;
            if b - a < 4.0 {
                continue;
            }
            let c = sc.track.map(s + row * 0.5, (a + b) * 0.5);
            if stops.iter().any(|st| dist(*st, c) < LAND - 3.0) {
                continue;
            }
            let q = [
                sc.track.map(s + 0.9, a),
                sc.track.map(s + 0.9, b),
                sc.track.map(s + row - 0.9, b),
                sc.track.map(s + row - 0.9, a),
            ];
            paths[sc.rng.i(tones.len())] += &rel_d(&q);
            if sc.rng.chance(0.35) {
                hi += &poly_d(&[q[3], q[2]], false);
            }
        }
        s += row;
        k += 1;
    }
    for (k, p) in paths.iter().enumerate() {
        sc.ground += &el(p, tones[k]);
    }
    sc.ground += &line_a(&hi, sheen, 1.2, 0.5);
}

/// Timber boardwalk on piles over the water between arc lengths `span`: its shadow on the
/// water, piles, edge beams, planks, nail heads, a rope railing, and a round deck for any stop
/// on it.
fn boardwalk(sc: &mut Scene, span: (f32, f32), water: &[P]) {
    let h = 12.0;
    let (sx, sy) = sc.light.shadow;
    let stops = sc.stops_in(&[span]);
    let tr = &sc.track;
    let mut g = String::new();
    // shadow on the water
    let off = (sx * h, h + sy * h);
    let moved = |v: Vec<P>, o: P| {
        v.into_iter()
            .map(|p| (p.0 + o.0, p.1 + o.1))
            .collect::<Vec<P>>()
    };
    let disc = |r: f32, o: P| {
        stops
            .iter()
            .map(|st| poly_d(&moved(ring_pts(*st, r, 48), o), true))
            .collect::<String>()
    };
    g += &el_a(
        &(poly_d(&moved(tr.band(HW + 8.0, span), off), true) + &disc(LAND + 8.0, off)),
        "#1e3446",
        0.35,
    );
    // piles, with a ring of ripples where each meets the water
    let mut piles = String::new();
    let mut rings = String::new();
    let mut s = span.0 + 30.0;
    while s < span.1 - 30.0 {
        for side in [-1.0, 1.0] {
            let p = tr.map(s, side * (HW + 4.0));
            if stops.iter().any(|st| dist(*st, p) < LAND + 12.0) || !inside(water, (p.0, p.1 + h)) {
                continue;
            }
            let _ = write!(piles, "M{} {}v{}", ni(p.0), ni(p.1), ni(h + 5.0));
            let _ = write!(rings, "M{} {}h12", ni(p.0 - 6.0), ni(p.1 + h + 6.0));
        }
        s += 44.0;
    }
    for st in &stops {
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU;
            let p = (st.0 + (LAND + 4.0) * a.cos(), st.1 + (LAND + 4.0) * a.sin());
            let _ = write!(piles, "M{} {}v{}", ni(p.0), ni(p.1), ni(h + 5.0));
            let _ = write!(rings, "M{} {}h12", ni(p.0 - 6.0), ni(p.1 + h + 6.0));
        }
    }
    g += &line(&piles, "#3a2a1c", 7.0);
    g += &line_a(&rings, "#e8f4f0", 1.4, 0.6);
    // the deck: fascia, edge beams, the dark gaps between planks
    for (o, dy, col) in [
        (HW + 7.0, 6.0, "#4a3322"),
        (HW + 7.0, 0.0, "#7b5838"),
        (HW, 0.0, "#3e2d20"),
    ] {
        g += &el(
            &(poly_d(&moved(tr.band(o, span), (0.0, dy)), true) + &disc(LAND + o - HW, (0.0, dy))),
            col,
        );
    }
    // planks across the walk, and parallel planks across each round deck
    let tones = [
        "#a98157", "#94704c", "#b88f62", "#9c7a54", "#a7896a", "#8d6c4c",
    ];
    let mut pp = vec![String::new(); tones.len()];
    let pw = 11.0;
    let mut s = span.0;
    while s < span.1 {
        let c = tr.map(s + pw / 2.0, 0.0);
        if !stops.iter().any(|st| dist(*st, c) < LAND) {
            let j = sc.rng.r(-1.5, 1.5);
            let q = [
                tr.map(s + 0.7, -HW - 2.0 + j),
                tr.map(s + 0.7, HW + 2.0 + j),
                tr.map(s + pw - 0.7, HW + 2.0 + j),
                tr.map(s + pw - 0.7, -HW - 2.0 + j),
            ];
            pp[sc.rng.i(tones.len())] += &rel_d(&q);
        }
        s += pw;
    }
    for st in &stops {
        let (_, t) = tr.at(tr.s_at(*st));
        let r = LAND - 0.5;
        let at = |u: f32, v: f32| (st.0 + t.0 * u - t.1 * v, st.1 + t.1 * u + t.0 * v);
        let mut u = -r;
        while u < r {
            let (a, b) = (u + 0.7, (u + pw - 0.7).min(r - 0.5));
            let (ha, hb) = (
                (r * r - a * a).max(0.0).sqrt(),
                (r * r - b * b).max(0.0).sqrt(),
            );
            pp[sc.rng.i(tones.len())] += &rel_d(&[at(a, -ha), at(b, -hb), at(b, hb), at(a, ha)]);
            u += pw;
        }
    }
    for (k, p) in pp.iter().enumerate() {
        g += &el(p, tones[k]);
    }
    for st in &stops {
        g += &format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#6b4a2e" stroke-width="4"/>"##,
            n(st.0),
            n(st.1),
            n(LAND - 2.0)
        );
    }
    // nail heads over the beams below, and a rope railing on low posts
    let mut nails = String::new();
    for o in [-HW + 8.0, 0.0, HW - 8.0] {
        for r in runs(&tr.edge(o, span), |p| {
            stops.iter().all(|st| dist(*st, p) > LAND)
        }) {
            nails += &poly_d(&r, false);
        }
    }
    g += &dash(&nails, "#3a2a1c", 2.2, 1.8, pw - 1.8);
    let mut posts = String::new();
    let mut rope = String::new();
    for side in [-1.0, 1.0] {
        let mut prev: Option<P> = None;
        let mut s = span.0 + 40.0;
        while s < span.1 - 40.0 {
            let p = tr.map(s, side * (HW + 5.0));
            if stops.iter().any(|st| dist(*st, p) < LAND + 10.0) {
                prev = None;
            } else {
                let top = (p.0, p.1 - 16.0);
                let _ = write!(posts, "M{} {}V{}", ni(p.0), ni(p.1), ni(top.1));
                if let Some(q) = prev {
                    let _ = write!(
                        rope,
                        "M{} {}Q{} {} {} {}",
                        ni(q.0),
                        ni(q.1),
                        ni((q.0 + top.0) / 2.0),
                        ni((q.1 + top.1) / 2.0 + 7.0),
                        ni(top.0),
                        ni(top.1)
                    );
                }
                prev = Some(top);
            }
            s += 48.0;
        }
    }
    g += &line(&posts, "#4a3422", 4.0);
    g += &line(&rope, "#d8c49a", 1.6);
    sc.ground += &g;
}

/// The Harbor Tavern on its stone pier, with what stands before it.
fn genoa_tavern(sc: &mut Scene) {
    let b = House {
        x: 1150.0,
        y: 776.0,
        w: 540.0,
        h: 290.0,
        d: 210.0,
        wall: "#a39886",
        trim: "#e9dcc0",
        roof: Roof::Gable(96.0),
        tile: "#5b6571",
        floors: 2,
        bays: 5,
        shutter: "#3d6a4c",
    };
    let mut s = tavern_body(sc, &b);
    s += &roof(sc, &b);
    s += &tavern_roof(sc, &b);
    sc.taken.push(b.foot());
    sc.put(b.y, s);
    tavern_props(sc, &b);
}

/// Stone ground floor with glowing arches, a timber upper floor with its gallery, lanterns
/// and the hanging sign.
fn tavern_body(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    let gf = yb - 140.0;
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        b.h + 50.0,
    );
    let l = sc.light;
    let timber = "#8c5d3b";
    // the side towards the path: stone below, boards above
    let side = |y0: f32, y1: f32| {
        poly_d(
            &[(x0, y1), (x0 + dx, y1 + dy), (x0 + dx, y0 + dy), (x0, y0)],
            true,
        )
    };
    s += &el(&side(gf, yb), &mix(b.wall, l.shade, 0.3));
    s += &el(&side(yt, gf), &mix(timber, l.shade, 0.3));
    s += &line_a(
        &quad_lines(
            [(x0, gf), (x0, yt), (x0 + dx, yt + dy), (x0 + dx, gf + dy)],
            0,
            14,
        ),
        "#3a2618",
        1.0,
        0.5,
    );
    for k in [0.3, 0.7] {
        let (wx, wy) = (x0 + dx * k, gf - 70.0 + dy * k);
        s += &el(
            &poly_d(
                &[
                    (wx - 12.0, wy),
                    (wx + 12.0, wy - 7.0),
                    (wx + 12.0, wy + 38.0),
                    (wx - 12.0, wy + 45.0),
                ],
                true,
            ),
            &sc.glow.clone(),
        );
    }
    // stone ground floor laid in courses, with quoins
    s += &rect(x0, gf, b.w, 140.0, &mix(b.wall, l.sun, l.front));
    let mut courses = String::new();
    let (mut even, mut odd) = (String::new(), String::new());
    let mut y = gf + 14.0;
    let mut k = 0;
    while y < yb {
        let _ = write!(courses, "M{} {}H{}", n(x0), n(y), n(x1));
        let _ = write!(
            if k % 2 == 0 { &mut even } else { &mut odd },
            "M{} {}H{}",
            n(x0),
            n(y - 7.0),
            n(x1)
        );
        y += 14.0;
        k += 1;
    }
    s += &line_a(&courses, "#6a6052", 1.2, 0.6);
    s += &format!(
        r##"<path d="{even}" fill="none" stroke="#6a6052" stroke-width="14" stroke-dasharray="1.2 34" stroke-opacity="0.6"/>"##
    );
    s += &format!(
        r##"<path d="{odd}" fill="none" stroke="#6a6052" stroke-width="14" stroke-dasharray="1.2 34" stroke-dashoffset="17" stroke-opacity="0.6"/>"##
    );
    for (qx, w) in [(x0, 22.0), (x1 - 22.0, 22.0)] {
        let mut q = String::new();
        for i in 0..10 {
            let ww = if i % 2 == 0 { w } else { w * 0.6 };
            let qx = if qx > x0 { x1 - ww } else { qx };
            let _ = write!(
                q,
                "M{} {}h{}v13h{}Z",
                n(qx),
                n(gf + 1.0 + i as f32 * 14.0),
                n(ww),
                n(-ww)
            );
        }
        s += &el(&q, &lt(b.wall, 0.35));
    }
    // timber upper floor: boards, posts, plates
    s += &rect(x0, yt, b.w, gf - yt, &mix(timber, l.sun, l.front));
    let mut boards = String::new();
    let mut x = x0 + 9.0;
    while x < x1 {
        let _ = write!(boards, "M{} {}V{}", n(x), n(yt), n(gf));
        x += 9.0;
    }
    s += &line_a(&boards, "#4a2e1c", 1.1, 0.5);
    let bw = b.w / b.bays as f32;
    for i in 0..=b.bays {
        s += &rect(x0 + i as f32 * bw - 4.0, yt, 8.0, gf - yt, "#5a3a24");
    }
    s += &rect(x0 - 4.0, yt, b.w + 8.0, 10.0, "#5a3a24");
    for i in 0..b.bays {
        lit_window(
            sc,
            &mut s,
            x0 + (i as f32 + 0.5) * bw - 18.0,
            yt + 30.0,
            36.0,
            54.0,
            b.trim,
            b.shutter,
        );
    }
    // ground floor: four arches and the door between them, all glowing
    let glow = sc.glow.clone();
    for i in 0..b.bays {
        let cx = x0 + (i as f32 + 0.5) * bw;
        let door = i == b.bays / 2;
        let (w, h) = if door { (70.0, 112.0) } else { (64.0, 96.0) };
        let arch = |w: f32, h: f32| {
            format!(
                "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
                n(cx - w / 2.0),
                n(yb),
                n(yb - h + w / 2.0),
                n(w / 2.0),
                n(w / 2.0),
                n(cx + w / 2.0),
                n(yb - h + w / 2.0),
                n(yb)
            )
        };
        s += &el(&arch(w + 14.0, h + 7.0), &lt(b.wall, 0.4));
        s += &dash(
            &format!(
                "M{} {}A{} {} 0 0 1 {} {}",
                n(cx - w / 2.0 - 3.5),
                n(yb - h + w / 2.0),
                n(w / 2.0 + 3.5),
                n(w / 2.0 + 3.5),
                n(cx + w / 2.0 + 3.5),
                n(yb - h + w / 2.0)
            ),
            "#8a7e6c",
            7.0,
            1.2,
            9.0,
        );
        s += &el(&arch(w, h), &glow);
        if door {
            s += &el(
                &format!(
                    "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
                    n(cx - w / 2.0),
                    n(yb),
                    n(yb - h + w / 2.0),
                    n(w / 2.0),
                    n(w / 2.0),
                    n(cx),
                    n(yb - h),
                    n(yb)
                ),
                "#5a3420",
            );
            s += &rect(cx - 56.0, yb - 3.0, 112.0, 7.0, &lt(b.wall, 0.3));
        } else {
            s += &line_a(
                &format!(
                    "M{} {}V{}M{} {}V{}M{} {}H{}",
                    n(cx - w / 6.0),
                    n(yb),
                    n(yb - h + 10.0),
                    n(cx + w / 6.0),
                    n(yb),
                    n(yb - h + 10.0),
                    n(cx - w / 2.0),
                    n(yb - h * 0.45),
                    n(cx + w / 2.0)
                ),
                "#6a4020",
                2.0,
                0.8,
            );
            s += &rect(cx - w / 2.0, yb - 30.0, w, 30.0, "#6a4a30");
        }
    }
    // the gallery along the upper floor: deck on brackets, balustrade
    s += &rect(x0 - 12.0, gf - 6.0, b.w + 24.0, 12.0, "#6b4a30");
    s += &rect(
        x0 - 12.0,
        gf + 6.0,
        b.w + 24.0,
        5.0,
        &mix("#6b4a30", l.shade, 0.5),
    );
    let mut br = String::new();
    for i in 0..=b.bays {
        let bx = x0 + i as f32 * bw;
        let _ = write!(
            br,
            "M{} {}v26M{} {}l-14 -24",
            n(bx),
            n(gf + 6.0),
            n(bx),
            n(gf + 30.0)
        );
    }
    s += &line(&br, "#5a3a24", 3.0);
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 8.0), n(gf - 22.0), n(x1 + 8.0)),
        "#5a3a24",
        30.0,
        3.0,
        8.0,
    );
    s += &rect(x0 - 12.0, gf - 42.0, b.w + 24.0, 6.0, "#7a5436");
    // lanterns under the gallery, between the arches
    for i in 0..=b.bays {
        let (lx, ly) = (x0 + i as f32 * bw, gf + 46.0);
        s += &halo(sc, (lx, ly), 30.0, 0.7);
        s += &line(&format!("M{} {}v12", n(lx), n(ly - 24.0)), "#2a2622", 1.4);
        s += &el(
            &fine_d(&[
                (lx - 7.0, ly - 10.0),
                (lx + 7.0, ly - 10.0),
                (lx + 5.0, ly + 8.0),
                (lx - 5.0, ly + 8.0),
            ]),
            "#ffd98a",
        );
        s += &el(
            &format!("M{} {}h18l-9 -6Z", n(lx - 9.0), n(ly - 10.0)),
            "#2a2622",
        );
        s += &rect(lx - 6.0, ly + 8.0, 12.0, 3.0, "#2a2622");
    }
    // the hanging sign on its iron bracket at the corner: an anchor on a green board
    let (sx0, sy0) = (x0 - 4.0, gf + 18.0);
    s += &line(
        &format!(
            "M{} {}h-58M{} {}l-30 -20",
            n(sx0),
            n(sy0),
            n(sx0),
            n(sy0 + 22.0)
        ),
        "#2a2622",
        2.6,
    );
    s += &line(
        &format!(
            "M{} {}v8M{} {}v8",
            n(sx0 - 50.0),
            n(sy0),
            n(sx0 - 14.0),
            n(sy0)
        ),
        "#2a2622",
        1.4,
    );
    s += &el(
        &format!("M{} {}h44v34q-22 10 -44 0Z", n(sx0 - 54.0), n(sy0 + 8.0)),
        "#2f5a52",
    );
    s += &line(
        &format!("M{} {}h44v34q-22 10 -44 0Z", n(sx0 - 54.0), n(sy0 + 8.0)),
        "#c9a24a",
        1.6,
    );
    s += &anchor((sx0 - 32.0, sy0 + 26.0), 1.0, "#e6c25a");
    s += &rect(x0, yt, b.w, gf - yt, &sc.ao.clone());
    s
}

/// Two dormers and a smoking chimney on the slate roof of the tavern.
fn tavern_roof(sc: &mut Scene, b: &House) -> String {
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let r = b.roof_h();
    let yt = b.y - b.h;
    for k in [0.27, 0.73] {
        let ex = b.x + b.w * k;
        let (x, y) = (ex + dx * 0.32, yt + dy * 0.32 - r * 0.42);
        s += &rect(x - 22.0, y - 34.0, 44.0, 40.0, &lt(b.trim, 0.1));
        s += &rect(x - 13.0, y - 26.0, 26.0, 28.0, &sc.glow.clone());
        s += &line(
            &format!(
                "M{} {}V{}M{} {}H{}",
                n(x),
                n(y - 26.0),
                n(y + 2.0),
                n(x - 13.0),
                n(y - 14.0),
                n(x + 13.0)
            ),
            "#5a3a24",
            1.6,
        );
        s += &el(
            &fine_d(&[
                (x - 28.0, y - 32.0),
                (x, y - 56.0),
                (x + 28.0, y - 32.0),
                (x + 24.0, y - 30.0),
                (x, y - 50.0),
                (x - 24.0, y - 30.0),
            ]),
            "#3e4650",
        );
        s += &el(
            &fine_d(&[(x - 24.0, y - 30.0), (x, y - 50.0), (x + 24.0, y - 30.0)]),
            &lt(b.trim, 0.2),
        );
    }
    let (cx, cy) = (b.x + b.w * 0.5 + dx * 0.7, yt + dy * 0.7 - r * 0.85);
    note(
        b.y,
        Life::Smoke {
            x: cx + 2.0,
            y: cy - 48.0,
            k: 0.9,
        },
    );
    s += &rect(cx - 10.0, cy - 40.0, 20.0, 44.0, "#8e8474");
    s += &rect(cx - 13.0, cy - 46.0, 26.0, 7.0, "#6e6658");
    for k in 0..5 {
        let c = (cx + 10.0 + k as f32 * 16.0, cy - 58.0 - k as f32 * 18.0);
        let pts = blob(
            &mut sc.rng,
            c,
            10.0 + k as f32 * 5.0,
            7.0 + k as f32 * 3.0,
            8,
            0.18,
        );
        s += &el_a(&smooth_d(&pts, true), "#f2efe8", 0.55 - k as f32 * 0.09);
    }
    s
}

/// Barrels, crates, rope, tables, the anchor, bollards and lantern strings on the pier, and
/// the boats tied up below it.
fn tavern_props(sc: &mut Scene, b: &House) {
    let (x0, x1, yb) = (b.x, b.x + b.w, b.y);
    let cx = x0 + b.w * 0.5;
    barrels(sc, x0 + 60.0, yb + 46.0, 3);
    crates(sc, x1 - 110.0, yb + 40.0, 3, "#ee9a2a");
    for (x, y) in [(cx - 140.0, yb + 104.0), (cx + 150.0, yb + 112.0)] {
        tavern_table(sc, x, y);
    }
    let mut s = String::new();
    coil(&mut s, x0 + 190.0, yb + 64.0, 20.0);
    s += &anchor((x1 + 22.0, yb + 10.0), 3.0, "#3a3a3e");
    sc.put(yb + 64.0, s);
    // the lantern posts at the pier's edge, strung to the gallery
    let edge = 1004.0;
    let posts = [x0 + 18.0, cx, x1 - 18.0];
    let mut s = String::new();
    let mut string = String::new();
    let mut lamps = Vec::new();
    for (i, px) in posts.iter().enumerate() {
        s += &line(
            &format!("M{} {}V{}", n(*px), n(edge), n(edge - 120.0)),
            "#3a2e24",
            4.0,
        );
        let gx = x0 + b.w * [0.1, 0.5, 0.9][i];
        let (a, c) = ((gx, yb - 140.0), (*px, edge - 118.0));
        let mid = ((a.0 + c.0) / 2.0, (a.1 + c.1) / 2.0 + 40.0);
        let _ = write!(
            string,
            "M{} {}Q{} {} {} {}",
            n(a.0),
            n(a.1),
            n(mid.0),
            n(mid.1),
            n(c.0),
            n(c.1)
        );
        for k in 1..6 {
            let t = k as f32 / 6.0;
            let u = 1.0 - t;
            lamps.push((
                u * u * a.0 + 2.0 * u * t * mid.0 + t * t * c.0,
                u * u * a.1 + 2.0 * u * t * mid.1 + t * t * c.1 + 6.0,
            ));
        }
    }
    s += &line(&string, "#3a2e24", 1.2);
    for p in lamps {
        s += &halo(sc, p, 16.0, 0.6);
        s += &ell(p, 4.0, 5.5, "#ffcf6a");
    }
    for px in [x0 + 90.0, cx - 60.0, x1 - 110.0] {
        bollard(&mut s, px, edge);
    }
    sc.put(edge, s);
    // tied up in the open water beside the pier, clear of the boardwalk
    for (x, y, k) in [(1470.0, 1082.0, 0.8), (1640.0, 1070.0, 0.85)] {
        gozzo(sc, x, y, k, false);
    }
}

/// A rough table with two benches, a wine flask and cups.
fn tavern_table(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x - 18.0, y), 70.0, 14.0);
    let wood = "#7a5236";
    let mut s = String::new();
    for by in [y - 34.0, y] {
        s += &rect(x - 56.0, by - 14.0, 112.0, 6.0, &lt(wood, 0.15));
        s += &line(
            &format!(
                "M{} {}v14M{} {}v14",
                n(x - 48.0),
                n(by - 8.0),
                n(x + 48.0),
                n(by - 8.0)
            ),
            "#4a3020",
            3.0,
        );
    }
    s += &el(
        &fine_d(&[
            (x - 66.0, y - 26.0),
            (x + 66.0, y - 26.0),
            (x + 60.0, y - 44.0),
            (x - 60.0, y - 44.0),
        ]),
        &lt(wood, 0.25),
    );
    s += &rect(x - 66.0, y - 26.0, 132.0, 5.0, wood);
    s += &line(
        &format!(
            "M{} {}v18M{} {}v18",
            n(x - 58.0),
            n(y - 21.0),
            n(x + 58.0),
            n(y - 21.0)
        ),
        "#4a3020",
        4.0,
    );
    s += &el(
        &format!(
            "M{} {}q-9 0 -9 -10q0 -8 7 -10v-8h4v8q7 2 7 10q0 10 -9 10Z",
            n(x - 10.0),
            n(y - 34.0)
        ),
        "#6a2a2e",
    );
    s += &ell((x - 14.0, y - 44.0), 3.0, 4.0, "#e8d8a0");
    for cx in [x - 40.0, x + 16.0, x + 38.0] {
        s += &rect(cx - 4.0, y - 42.0, 8.0, 9.0, "#e8e0cc");
        s += &ell((cx, y - 42.0), 4.0, 1.4, "#8a2a2e");
    }
    sc.taken.push([x - 66.0, y - 50.0, x + 66.0, y]);
    sc.put(y, s);
}

/// The Lanterna, Genoa's lighthouse: two square towers one above the other, each crowned with
/// a corbelled, battlemented gallery, the lantern on top, and the fort's wall at its foot.
fn lanterna(sc: &mut Scene, x: f32, y: f32) {
    let mut s = String::new();
    let stone = "#ece3cf";
    let shade = mix(stone, sc.light.shade, 0.18);
    let lit = lt(stone, 0.35);
    sc.cast(
        &[
            (x - 34.0, y - 30.0),
            (x + 34.0, y - 30.0),
            (x + 50.0, y - 56.0),
            (x - 18.0, y - 56.0),
        ],
        420.0,
    );
    // the fort's wall with its battlements
    let wall = "#cbbfa4";
    box3(
        &mut s,
        x - 120.0,
        y,
        240.0,
        46.0,
        (26.0, -40.0),
        &mix(wall, sc.light.shade, 0.1),
        &lt(wall, 0.3),
        "#b5aa92",
    );
    s += &dash(
        &format!("M{} {}H{}", n(x - 120.0), n(y - 50.0), n(x + 120.0)),
        wall,
        9.0,
        10.0,
        8.0,
    );
    s += &el(
        &format!("M{} {}v-26a12 12 0 0 1 24 0v26Z", n(x - 12.0), n(y)),
        "#4a4038",
    );
    // two stacked towers, each with its gallery
    let mut base = y - 30.0;
    for (w, h, gw) in [(76.0, 236.0, 96.0), (58.0, 168.0, 76.0)] {
        let d = (w * 0.28, -w * 0.45);
        box3(&mut s, x - w / 2.0, base, w, h, d, &shade, &lit, stone);
        let mut slits = String::new();
        for k in 0..3 {
            let _ = write!(
                slits,
                "M{} {}v14",
                n(x),
                n(base - h * (0.25 + 0.27 * k as f32))
            );
        }
        s += &line(&slits, "#4a4440", 4.0);
        let top = base - h;
        box3(
            &mut s,
            x - gw / 2.0,
            top,
            gw,
            14.0,
            (gw * 0.28, -gw * 0.45),
            stone,
            &lit,
            "#d8cdb6",
        );
        s += &dash(
            &format!("M{} {}H{}", n(x - gw / 2.0), n(top + 3.0), n(x + gw / 2.0)),
            "#8a8070",
            6.0,
            5.0,
            5.0,
        );
        s += &dash(
            &format!("M{} {}H{}", n(x - gw / 2.0), n(top - 18.0), n(x + gw / 2.0)),
            stone,
            8.0,
            8.0,
            6.0,
        );
        base = top - 14.0;
    }
    // the shield of Genoa on the lower tower
    let (shx, shy) = (x, y - 120.0);
    s += &el(
        &format!(
            "M{} {}h20v12q0 12 -10 16q-10 -4 -10 -16Z",
            n(shx - 10.0),
            n(shy)
        ),
        "#f8f4ea",
    );
    s += &line(
        &format!(
            "M{} {}v24M{} {}h18",
            n(shx),
            n(shy + 2.0),
            n(shx - 9.0),
            n(shy + 11.0)
        ),
        "#c8322e",
        4.0,
    );
    // the lantern
    let (lx, ly) = (x + 8.0, base - 10.0);
    s += &halo(sc, (lx, ly - 18.0), 60.0, 0.45);
    s += &rect(lx - 15.0, ly - 36.0, 30.0, 36.0, "#fff0b8");
    s += &line(
        &format!(
            "M{} {}v36M{} {}v36M{} {}h30",
            n(lx - 5.0),
            n(ly - 36.0),
            n(lx + 5.0),
            n(ly - 36.0),
            n(lx - 15.0),
            n(ly - 18.0)
        ),
        "#5a5048",
        1.6,
    );
    s += &line(
        &format!("M{} {}h30v36h-30Z", n(lx - 15.0), n(ly - 36.0)),
        "#3e4048",
        2.2,
    );
    s += &el(
        &format!("M{} {}q17 -26 34 0Z", n(lx - 17.0), n(ly - 36.0)),
        "#3e4048",
    );
    s += &line(&format!("M{} {}v-16", n(lx), n(ly - 48.0)), "#3e4048", 2.0);
    s += &circ((lx, ly - 66.0), 3.0, "#c9a24a");
    sc.keep.push(([x - 70.0, ly - 80.0, x + 90.0, y], y));
    sc.taken.push([x - 125.0, y - 70.0, x + 150.0, y]);
    sc.put(y, s);
}

/// A square-rigged sailing ship moored broadside on: dark hull with a painted band of ports,
/// deck, masts with yards, sails loosed to dry or furled, rigging and flags. `dir` is +1 when
/// the bow points right.
#[allow(clippy::too_many_arguments)]
fn sailing_ship(
    sc: &mut Scene,
    x: f32,
    y: f32,
    l: f32,
    masts: usize,
    dir: f32,
    set: bool,
    hull: &str,
    band: &str,
) {
    let mut s = String::new();
    let u = |k: f32| x + k * l * dir;
    let (hh, dd) = (l * 0.085, l * 0.07);
    s += &ell_a((x, y + 12.0), l * 0.52, 14.0, "#1c3040", 0.3);
    let st = (u(-0.5), y - hh - 8.0);
    let bw = (u(0.52), y - hh - 12.0);
    let mid = (x, y - hh + 4.0);
    // deck, then the hull side over it
    s += &el(
        &format!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
            n(st.0),
            n(st.1),
            n(mid.0),
            n(mid.1),
            n(bw.0),
            n(bw.1),
            n(x),
            n(mid.1 - dd * 2.0),
            n(st.0),
            n(st.1 - dd)
        ),
        "#b08a5c",
    );
    s += &line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(bw.0),
            n(bw.1),
            n(x),
            n(mid.1 - dd * 2.0),
            n(st.0),
            n(st.1 - dd)
        ),
        hull,
        3.5,
    );
    s += &line_a(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(u(-0.45)),
            n(st.1 - dd * 0.5),
            n(x),
            n(mid.1 - dd),
            n(u(0.45)),
            n(bw.1 - dd * 0.3)
        ),
        "#8a6a44",
        1.2,
        0.7,
    );
    let hull_d = format!(
        "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Z",
        n(st.0),
        n(st.1),
        n(mid.0),
        n(mid.1),
        n(bw.0),
        n(bw.1),
        n(u(0.44)),
        n(y),
        n(x),
        n(y + 4.0),
        n(u(-0.48)),
        n(y)
    );
    s += &el(&hull_d, hull);
    let sheer = |o: f32| {
        format!(
            "M{} {}Q{} {} {} {}",
            n(u(-0.49)),
            n(st.1 + o),
            n(x),
            n(mid.1 + o),
            n(u(0.47)),
            n(bw.1 + o + 2.0)
        )
    };
    s += &line(&sheer(hh * 0.32), band, hh * 0.26);
    s += &dash(&sheer(hh * 0.32), hull, hh * 0.15, 6.0, 9.0);
    s += &line_a(&sheer(2.0), &lt(hull, 0.4), 1.4, 0.8);
    s += &line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(u(-0.47)),
            n(y - 3.0),
            n(x),
            n(y + 1.0),
            n(u(0.43)),
            n(y - 3.0)
        ),
        "#9c5a3a",
        4.0,
    );
    s += &line_a(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(u(-0.5)),
            n(y + 1.0),
            n(x),
            n(y + 5.0),
            n(u(0.46)),
            n(y + 1.0)
        ),
        "#f4faf6",
        1.6,
        0.7,
    );
    s += &rect(
        st.0 - if dir > 0.0 { 0.0 } else { 6.0 },
        st.1 + 4.0,
        6.0,
        8.0,
        "#e6c86a",
    );
    // bowsprit
    let tip = (u(0.72), y - hh - l * 0.14);
    s += &line(
        &format!("M{} {}L{} {}", n(bw.0), n(bw.1), n(tip.0), n(tip.1)),
        "#4a3624",
        4.0,
    );
    // masts: positions along the hull and heights, bow last
    let spec: &[(f32, f32, bool)] = if masts == 3 {
        &[(-0.27, 0.62, false), (0.02, 0.82, true), (0.27, 0.76, true)]
    } else {
        &[(-0.12, 0.8, true), (0.22, 0.74, true)]
    };
    let deck_y = y - hh - dd * 0.5;
    let sail = sc.linb(
        (0.0, 0.0),
        (1.0, 0.2),
        &[
            (0.0, "#d9ccb0", 1.0),
            (0.6, "#f3ead6", 1.0),
            (1.0, "#fffaf0", 1.0),
        ],
    );
    let mut rig = String::new();
    let mut spars = String::new();
    let mut tops = Vec::new();
    for &(k, hk, square) in spec {
        let mx = u(k);
        let mh = l * hk;
        let top = (mx, deck_y - mh);
        tops.push(top);
        let _ = write!(
            rig,
            "M{} {}L{} {}M{} {}L{} {}",
            n(mx),
            n(deck_y - mh * 0.62),
            n(mx - l * 0.05),
            n(deck_y + 2.0),
            n(mx),
            n(deck_y - mh * 0.62),
            n(mx + l * 0.05),
            n(deck_y + 2.0)
        );
        if square {
            let fr = [0.3, 0.52, 0.7, 0.86];
            let hw = [0.17, 0.15, 0.12, 0.085].map(|w| w * l);
            for i in 0..4 {
                let yy = deck_y - mh * fr[i];
                if set {
                    let (yb, wb) = if i == 0 {
                        (deck_y - mh * 0.1, hw[0] * 1.04)
                    } else {
                        (deck_y - mh * fr[i - 1] - 3.0, hw[i - 1] * 0.96)
                    };
                    s += &el(
                        &format!(
                            "M{} {}H{}L{} {}Q{} {} {} {}Z",
                            n(mx - hw[i]),
                            n(yy),
                            n(mx + hw[i]),
                            n(mx + wb),
                            n(yb),
                            n(mx),
                            n(yb - 10.0),
                            n(mx - wb),
                            n(yb)
                        ),
                        &sail,
                    );
                    s += &line_a(
                        &format!(
                            "M{} {}V{}M{} {}V{}",
                            n(mx - hw[i] * 0.33),
                            n(yy),
                            n(yb - 6.0),
                            n(mx + hw[i] * 0.33),
                            n(yy),
                            n(yb - 6.0)
                        ),
                        "#c8b896",
                        1.0,
                        0.6,
                    );
                } else {
                    s += &line(
                        &format!(
                            "M{} {}H{}",
                            n(mx - hw[i] * 0.95),
                            n(yy + 3.0),
                            n(mx + hw[i] * 0.95)
                        ),
                        "#ece2c8",
                        5.0,
                    );
                }
                let _ = write!(spars, "M{} {}H{}", n(mx - hw[i]), n(yy), n(mx + hw[i]));
            }
        } else {
            // the mizzen's gaff and boom, with the spanker
            let (g0, g1) = (
                (mx, deck_y - mh * 0.62),
                (mx - dir * l * 0.18, deck_y - mh * 0.8),
            );
            let (b0, b1) = (
                (mx, deck_y - mh * 0.12),
                (mx - dir * l * 0.24, deck_y - mh * 0.1),
            );
            if set {
                s += &el(&fine_d(&[g0, g1, b1, b0]), &sail);
            } else {
                s += &line(
                    &format!(
                        "M{} {}L{} {}",
                        n(b0.0),
                        n(b0.1 - 3.0),
                        n(b1.0),
                        n(b1.1 - 3.0)
                    ),
                    "#ece2c8",
                    6.0,
                );
            }
            let _ = write!(
                spars,
                "M{} {}L{} {}M{} {}L{} {}",
                n(g0.0),
                n(g0.1),
                n(g1.0),
                n(g1.1),
                n(b0.0),
                n(b0.1),
                n(b1.0),
                n(b1.1)
            );
        }
        s += &line(
            &format!("M{} {}V{}", n(mx), n(deck_y), n(deck_y - mh * 0.6)),
            "#4a3624",
            5.0,
        );
        s += &line(
            &format!("M{} {}V{}", n(mx), n(deck_y - mh * 0.6), n(top.1)),
            "#4a3624",
            2.6,
        );
    }
    // jibs from the foremast to the bowsprit
    let fore = tops[tops.len() - 1];
    let fh = deck_y - fore.1;
    if set {
        for (a, k) in [(0.62, 1.0), (0.45, 0.7)] {
            let head = (fore.0, deck_y - fh * a);
            let foot = lerp(bw, tip, k);
            s += &el(
                &fine_d(&[head, foot, lerp((fore.0, deck_y - 6.0), bw, 0.7)]),
                &sail,
            );
        }
    }
    let _ = write!(
        rig,
        "M{} {}L{} {}",
        n(fore.0),
        n(fore.1),
        n(tip.0),
        n(tip.1)
    );
    for w in tops.windows(2) {
        let _ = write!(
            rig,
            "M{} {}L{} {}",
            n(w[0].0),
            n(w[0].1),
            n(w[1].0),
            n(deck_y - (deck_y - w[1].1) * 0.55)
        );
    }
    let _ = write!(
        rig,
        "M{} {}L{} {}",
        n(tops[0].0),
        n(tops[0].1),
        n(st.0),
        n(st.1 - 4.0)
    );
    s += &line(&spars, "#3a2a1c", 2.6);
    s += &line_a(&rig, "#3a2e26", 1.1, 0.7);
    // a long pennant at the main truck, the ensign at the stern
    let main = tops[if tops.len() == 3 { 1 } else { 0 }];
    s += &el(
        &fine_d(&[
            main,
            (main.0 - dir * 46.0, main.1 + 6.0),
            (main.0, main.1 + 5.0),
        ]),
        "#c8322e",
    );
    s += &tricolour((st.0 - dir * 4.0, st.1 - 2.0), -dir, 1.0);
    sc.blot((x - l * 0.1, y + 4.0), l * 0.4, 10.0);
    sc.taken
        .push([x - l * 0.55, y - hh - dd, x + l * 0.55, y + 10.0]);
    sc.put(y, s);
    let (p0, p1) = (
        main.0.min(main.0 - dir * 46.0),
        main.0.max(main.0 - dir * 46.0),
    );
    note(
        y,
        Life::Flag {
            b: [p0, main.1 - 1.0, p1, main.1 + 8.0],
            dir: -dir,
        },
    );
    note(
        y,
        Life::Float {
            b: [x - l * 0.62, y - hh - l * 0.9, x + l * 0.78, y + 16.0],
        },
    );
}

/// An early steamship: black iron hull with a red boot-topping, white deckhouse and bridge,
/// a tall buff funnel trailing smoke, and two masts with furled sails.
fn steamship(sc: &mut Scene, x: f32, y: f32, l: f32, dir: f32) {
    let mut s = String::new();
    let u = |k: f32| x + k * l * dir;
    let (hh, dd) = (l * 0.09, l * 0.06);
    s += &ell_a((x, y + 12.0), l * 0.52, 14.0, "#1c3040", 0.3);
    let st = (u(-0.5), y - hh - 4.0);
    let bw = (u(0.5), y - hh - 8.0);
    let mid = (x, y - hh + 3.0);
    s += &el(
        &format!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
            n(st.0),
            n(st.1),
            n(mid.0),
            n(mid.1),
            n(bw.0),
            n(bw.1),
            n(x),
            n(mid.1 - dd * 2.0),
            n(st.0),
            n(st.1 - dd)
        ),
        "#b8a080",
    );
    s += &el(
        &format!(
            "M{} {}Q{} {} {} {}L{} {}L{} {}Q{} {} {} {}Z",
            n(st.0),
            n(st.1),
            n(mid.0),
            n(mid.1),
            n(bw.0),
            n(bw.1),
            n(u(0.49)),
            n(y),
            n(u(-0.44)),
            n(y),
            n(u(-0.5)),
            n(y - 2.0),
            n(st.0),
            n(st.1)
        ),
        "#26272b",
    );
    s += &line(
        &format!(
            "M{} {}L{} {}",
            n(u(-0.45)),
            n(y - 3.0),
            n(u(0.49)),
            n(y - 3.0)
        ),
        "#a8382c",
        6.0,
    );
    let sheer = |o: f32| {
        format!(
            "M{} {}Q{} {} {} {}",
            n(u(-0.49)),
            n(st.1 + o),
            n(x),
            n(mid.1 + o),
            n(u(0.49)),
            n(bw.1 + o)
        )
    };
    s += &line(&sheer(3.0), "#e8e2d4", 1.6);
    s += &dash(&sheer(hh * 0.45), "#f4e6b8", 2.8, 2.8, 11.0);
    s += &line_a(
        &format!(
            "M{} {}L{} {}",
            n(u(-0.5)),
            n(y + 1.0),
            n(u(0.5)),
            n(y + 1.0)
        ),
        "#f4faf6",
        1.6,
        0.7,
    );
    // deckhouse and bridge
    let deck_y = y - hh - dd * 0.4;
    let (a, b) = (u(-0.22).min(u(0.12)), u(-0.22).max(u(0.12)));
    let lit = lt("#eee8da", 0.3);
    box3(
        &mut s,
        a,
        deck_y,
        b - a,
        l * 0.06,
        (8.0, -10.0),
        "#e6e0d2",
        &lit,
        "#d8d2c4",
    );
    s += &dash(
        &format!("M{} {}H{}", n(a + 6.0), n(deck_y - l * 0.03), n(b - 6.0)),
        "#3a4450",
        7.0,
        5.0,
        7.0,
    );
    let (c, e) = (u(0.04).min(u(0.14)), u(0.04).max(u(0.14)));
    box3(
        &mut s,
        c,
        deck_y - l * 0.06,
        e - c,
        l * 0.035,
        (8.0, -10.0),
        "#f0ebe0",
        &lit,
        "#ddd6c8",
    );
    s += &dash(
        &format!("M{} {}H{}", n(c + 3.0), n(deck_y - l * 0.077), n(e - 3.0)),
        "#3a4450",
        5.0,
        4.0,
        4.0,
    );
    for k in [-0.18, -0.08] {
        s += &ell((u(k), deck_y - l * 0.065), l * 0.035, 4.0, "#f6f2ea");
        s += &line(
            &format!(
                "M{} {}h{}",
                n(u(k) - l * 0.03),
                n(deck_y - l * 0.062),
                n(l * 0.06)
            ),
            "#8a6a44",
            1.2,
        );
    }
    // masts with furled sails, and the stays
    let mut rig = String::new();
    for (k, hk) in [(0.3, 0.5), (-0.32, 0.44)] {
        let mx = u(k);
        let top = deck_y - l * hk;
        s += &line(
            &format!("M{} {}V{}", n(mx), n(deck_y), n(top)),
            "#4a3624",
            3.4,
        );
        let yy = top + l * hk * 0.3;
        s += &line(
            &format!("M{} {}H{}", n(mx - l * 0.08), n(yy + 3.0), n(mx + l * 0.08)),
            "#ece2c8",
            5.0,
        );
        s += &line(
            &format!("M{} {}H{}", n(mx - l * 0.09), n(yy), n(mx + l * 0.09)),
            "#3a2a1c",
            2.2,
        );
        let end = if k > 0.0 { bw } else { st };
        let _ = write!(
            rig,
            "M{} {}L{} {}M{} {}L{} {}",
            n(mx),
            n(top),
            n(end.0),
            n(end.1),
            n(mx),
            n(top + 10.0),
            n(u(-0.02)),
            n(deck_y - l * 0.3)
        );
    }
    s += &line_a(&rig, "#3a2e26", 1.1, 0.7);
    // the funnel, raked back, and its smoke drifting off on the breeze
    let fx = u(-0.04);
    let fb = deck_y - l * 0.06;
    let (fw, fh, rake) = (l * 0.055, l * 0.24, -dir * l * 0.025);
    let funnel = [
        (fx - fw / 2.0, fb),
        (fx + fw / 2.0, fb),
        (fx + fw / 2.0 + rake, fb - fh),
        (fx - fw / 2.0 + rake, fb - fh),
    ];
    let fg = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#b8863a", 1.0),
            (0.6, "#e2b45a", 1.0),
            (1.0, "#f4d48a", 1.0),
        ],
    );
    s += &el(&fine_d(&funnel), &fg);
    let band = [
        lerp(funnel[0], funnel[3], 0.84),
        lerp(funnel[1], funnel[2], 0.84),
        funnel[2],
        funnel[3],
    ];
    s += &el(&fine_d(&band), "#232326");
    s += &ell((fx + rake, fb - fh), fw / 2.0, 3.0, "#141416");
    for k in 0..((l / 44.0) as usize).min(8) {
        let kf = k as f32;
        let c = (
            fx + rake + kf * 30.0,
            fb - fh - 12.0 - kf * 16.0 - kf * kf * 1.4,
        );
        let pts = blob(&mut sc.rng, c, 14.0 + kf * 7.0, 10.0 + kf * 4.0, 9, 0.16);
        s += &el_a(&smooth_d(&pts, true), "#6e6c72", 0.6 - kf * 0.06);
        let pts = blob(
            &mut sc.rng,
            (c.0 + 4.0, c.1 - 4.0),
            10.0 + kf * 5.0,
            6.0 + kf * 3.0,
            8,
            0.2,
        );
        s += &el_a(&smooth_d(&pts, true), "#c8c4c4", 0.55 - kf * 0.055);
    }
    s += &tricolour((st.0 - dir * 4.0, st.1 - 2.0), -dir, 1.0);
    sc.taken
        .push([x - l * 0.55, y - hh - dd, x + l * 0.55, y + 10.0]);
    sc.put(y, s);
    note(
        y,
        Life::Smoke {
            x: fx + rake,
            y: fb - fh - 4.0,
            k: 1.3,
        },
    );
    note(
        y,
        Life::Float {
            b: [x - l * 0.58, y - hh - l * 0.56, x + l * 0.58, y + 16.0],
        },
    );
}

/// The ships in the harbour, and fishing boats wherever the water is open.
fn genoa_ships(sc: &mut Scene, water: &[P]) {
    sailing_ship(
        sc, 380.0, 1272.0, 330.0, 2, -1.0, true, "#2c2a2a", "#e6dcc4",
    );
    sailing_ship(
        sc, 680.0, 1432.0, 360.0, 3, 1.0, false, "#3a2c24", "#c8a050",
    );
    steamship(sc, 1720.0, 1192.0, 380.0, -1.0);
    // a boat waiting at the steps, mooring buoys in the roads
    gozzo(sc, 934.0, 1034.0, 0.8, false);
    sc.taken.push([888.0, 1008.0, 980.0, 1048.0]);
    // (the fishing boats keep out of the ships' rigging)
    sc.taken.push([190.0, 950.0, 570.0, 1290.0]);
    sc.taken.push([470.0, 1080.0, 960.0, 1450.0]);
    for (x, y) in [(120.0, 1400.0), (1150.0, 1196.0)] {
        buoy(sc, x, y);
        sc.taken.push([x - 30.0, y - 30.0, x + 30.0, y + 10.0]);
    }
    let mut placed = 0;
    for _ in 0..300 {
        if placed == 8 {
            break;
        }
        let (x, y) = (sc.rng.r(40.0, 1880.0), sc.rng.r(1070.0, 1420.0));
        let foot = [x - 46.0, y - 26.0, x + 46.0, y + 14.0];
        let wet = |dx: f32, dy: f32| inside(water, (x + dx, y + dy));
        if x < 360.0 && y < 1220.0
            || !wet(-70.0, 0.0)
            || !wet(70.0, 0.0)
            || !wet(0.0, -50.0)
            || !wet(0.0, 40.0)
            || !sc.fits([x - 46.0, y - 60.0, x + 46.0, y + 14.0], foot, 10.0)
        {
            continue;
        }
        let k = sc.rng.r(0.75, 1.05);
        let sail = sc.rng.chance(0.4);
        gozzo(sc, x, y, k, sail);
        sc.taken.push([x - 90.0, y - 50.0, x + 90.0, y + 40.0]);
        placed += 1;
    }
}

/// A red mooring buoy riding in the harbour.
fn buoy(sc: &mut Scene, x: f32, y: f32) {
    let mut s = ell_a((x, y + 3.0), 14.0, 4.0, "#1c3040", 0.3);
    s += &el(
        &format!("M{} {}q0 -15 9 -15q9 0 9 15Z", n(x - 9.0), n(y)),
        "#c8322e",
    );
    s += &rect(x - 8.5, y - 8.0, 17.0, 3.2, "#f4f0e4");
    s += &line(&format!("M{} {}v-9", n(x), n(y - 15.0)), "#2b2c2e", 1.6);
    s += &circ((x, y - 25.0), 2.4, "#2b2c2e");
    s += &line_a(
        &format!("M{} {}h22", n(x - 11.0), n(y + 1.5)),
        "#f4faf6",
        1.3,
        0.6,
    );
    sc.put(y, s);
    note(
        y,
        Life::Float {
            b: [x - 13.0, y - 30.0, x + 13.0, y + 6.0],
        },
    );
}

/// The tall painted houses of Genoa packed up the hill, block behind block, with the alleys
/// between them; the striped cathedral on its square; the Ripa with its arcade on the harbour.
fn genoa_town(sc: &mut Scene) {
    let town = Town {
        walls: &[
            "#e0a15a", "#d4744a", "#e8c27a", "#c95f48", "#efd6a6", "#e3b0a0", "#d99a62", "#f0c890",
            "#cf8a6a", "#e8b84e",
        ],
        shutters: &["#3d6a4c", "#4a7a58", "#2f5a44", "#3d6a4c"],
        trim: "#f3e8cf",
        tile: "#5f6872",
        terrace: "#a8a194",
        floor_h: (32.0, 38.0),
        floors: (4, 6),
        width: (62.0, 104.0),
        depth: (80.0, 120.0),
        flat: 0.12,
        hip: 0.3,
        alley: 0.0,
        shops: 0.0,
        grand: 0.0,
        arcade: 0.0,
        painted: 0.45,
    };
    cathedral(sc, 300.0, 610.0);
    for (x0, x1, y) in [
        (-40.0, 196.0, 280.0),
        (240.0, 490.0, 280.0),
        (630.0, 820.0, 280.0),
        (846.0, 1940.0, 280.0),
        (-40.0, 196.0, 405.0),
        (240.0, 460.0, 405.0),
        (600.0, 820.0, 405.0),
        (846.0, 1096.0, 405.0),
        (1100.0, 1726.0, 345.0),
        (1730.0, 1940.0, 405.0),
        (600.0, 820.0, 530.0),
        (846.0, 1096.0, 530.0),
        (1730.0, 1940.0, 530.0),
        (560.0, 820.0, 650.0),
        (846.0, 1096.0, 650.0),
        (1730.0, 1940.0, 656.0),
    ] {
        terrace(sc, &town, x0, x1, y);
    }
    // the Ripa: one long front on the harbour, shops in the shade of its arcade
    let ripa = Town {
        floors: (4, 5),
        floor_h: (38.0, 42.0),
        width: (84.0, 120.0),
        flat: 0.0,
        arcade: 1.0,
        painted: 0.75,
        ..town
    };
    terrace(sc, &ripa, 560.0, 820.0, 770.0);
    terrace(sc, &ripa, 846.0, 1096.0, 770.0);
    // the houses on the quay beyond the tavern
    let east = Town {
        shops: 0.6,
        floors: (3, 5),
        ..town
    };
    terrace(sc, &east, 1772.0, 1940.0, 790.0);
    terrace(sc, &east, 1772.0, 1940.0, 914.0);
    // washing hung across the alleys
    for (x0, x1, rows) in [
        (819.0, 847.0, &[405.0, 530.0, 650.0, 770.0][..]),
        (197.0, 241.0, &[405.0][..]),
    ] {
        for y in rows {
            let yy = y - sc.rng.r(70.0, 150.0);
            let s = laundry(&mut sc.rng, (x0, yy), (x1, yy + 2.0), 5.0);
            sc.put(y + 1.0, s);
        }
    }
}

/// San Lorenzo: a façade in bands of black and white stone with a rose window, and its bell
/// tower.
fn cathedral(sc: &mut Scene, x: f32, y: f32) {
    let b = House {
        x: x - 100.0,
        y,
        w: 200.0,
        h: 190.0,
        d: 220.0,
        wall: "#efe8da",
        trim: "#f6f0e2",
        roof: Roof::Gable(50.0),
        tile: "#5f6872",
        floors: 1,
        bays: 1,
        shutter: "",
    };
    let mut s = house(sc, &b);
    let mut bands = String::new();
    let mut yy = y - 14.0;
    while yy > y - b.h + 10.0 {
        let _ = write!(bands, "M{} {}h200", n(x - 100.0), n(yy));
        yy -= 16.0;
    }
    s += &line_a(&bands, "#2e2e34", 7.0, 0.85);
    for dx in [-60.0, 0.0, 60.0] {
        let w = if dx == 0.0 { 36.0 } else { 26.0 };
        s += &el(
            &format!(
                "M{} {}v{}a{} {} 0 0 1 {} 0v{}Z",
                n(x + dx - w / 2.0 - 5.0),
                n(y),
                n(-w * 1.6),
                n(w / 2.0 + 5.0),
                n(w / 2.0 + 5.0),
                n(w + 10.0),
                n(w * 1.6)
            ),
            "#f6f0e2",
        );
        s += &el(
            &format!(
                "M{} {}v{}a{} {} 0 0 1 {} 0v{}Z",
                n(x + dx - w / 2.0),
                n(y),
                n(-w * 1.6),
                n(w / 2.0),
                n(w / 2.0),
                n(w),
                n(w * 1.6)
            ),
            "#4a3a30",
        );
    }
    s += &circ((x, y - 130.0), 24.0, "#f6f0e2");
    s += &circ((x, y - 130.0), 18.0, "#3e4a5a");
    s += &line_a(
        &format!(
            "M{} {}h36M{} {}v36",
            n(x - 18.0),
            n(y - 130.0),
            n(x),
            n(y - 148.0)
        ),
        "#d8c8a0",
        2.0,
        0.8,
    );
    // the bell tower at the right corner
    let (tx, tw, th) = (x + 70.0, 46.0, 280.0);
    let mut t = String::new();
    box3(
        &mut t,
        tx,
        y - 60.0,
        tw,
        th,
        (10.0, -18.0),
        "#e8e0d0",
        "#f6f0e4",
        "#d8d0c0",
    );
    let mut tb = String::new();
    let mut yy = y - 74.0;
    while yy > y - 60.0 - th {
        let _ = write!(tb, "M{} {}h{}", n(tx), n(yy), n(tw));
        yy -= 16.0;
    }
    t += &line_a(&tb, "#2e2e34", 7.0, 0.85);
    t += &el(
        &format!(
            "M{} {}v-30a9 9 0 0 1 18 0v30Z",
            n(tx + 14.0),
            n(y - 60.0 - th + 50.0)
        ),
        "#3a3230",
    );
    t += &el(
        &fine_d(&[
            (tx - 4.0, y - 60.0 - th),
            (tx + tw / 2.0 + 5.0, y - 60.0 - th - 46.0),
            (tx + tw + 14.0, y - 60.0 - th - 4.0),
        ]),
        "#5f6872",
    );
    s += &t;
    sc.taken.push(b.foot());
    sc.keep.push(([x - 100.0, y - 400.0, x + 130.0, y], y));
    sc.put(y, s);
}

/// What stands on the quays of the old town: the fountain, lamps and benches of the cathedral
/// square, the fish market, the cargo before the Ripa, and what the headland carries.
fn genoa_quay(sc: &mut Scene) {
    fountain(sc, 322.0, 720.0);
    for (x, y) in [
        (206.0, 794.0),
        (438.0, 792.0),
        (650.0, 812.0),
        (872.0, 808.0),
        (1076.0, 808.0),
    ] {
        gas_lamp(sc, x, y, false);
    }
    bench(sc, 236.0, 764.0);
    bench(sc, 408.0, 664.0);
    tub_tree(sc, 214.0, 650.0);
    tub_tree(sc, 386.0, 650.0);
    // the fish market
    stall(sc, 360.0, 866.0, "#3f7a5a");
    stall(sc, 396.0, 960.0, "#b8493a");
    let mut s = String::new();
    for (x, y) in [
        (456.0, 880.0),
        (476.0, 894.0),
        (312.0, 976.0),
        (474.0, 972.0),
    ] {
        s += &ell((x, y), 14.0, 6.5, "#8a6a44");
        s += &ell((x, y - 2.5), 11.5, 4.8, "#b9c6ce");
        s += &line_a(
            &format!(
                "M{} {}h12M{} {}h10",
                n(x - 7.0),
                n(y - 3.5),
                n(x - 3.0),
                n(y - 1.0)
            ),
            "#f4f8fa",
            1.3,
            0.8,
        );
    }
    sc.put(976.0, s);
    // cargo landed before the Ripa
    barrels(sc, 716.0, 884.0, 3);
    crates(sc, 768.0, 900.0, 3, "#ee9a2a");
    sacks(sc, 912.0, 936.0, 3);
    cart(sc, 1020.0, 892.0);
    barrels(sc, 1066.0, 936.0, 2);
    let mut s = String::new();
    for (x, y) in [
        (780.0, 980.0),
        (880.0, 972.0),
        (1000.0, 960.0),
        (1090.0, 952.0),
    ] {
        bollard(&mut s, x, y);
    }
    coil(&mut s, 838.0, 962.0, 17.0);
    s += &format!(
        r#"<g transform="rotate(64 962 938)">{}</g>"#,
        anchor((962.0, 938.0), 2.3, "#2b2c2e")
    );
    sc.put(960.0, s);
    // the headland: pines behind the fort, the guns of the battery, agaves on the rock, and
    // the flag of Saint George over the wall
    for (x, y, k) in [
        (40.0, 520.0, 64.0),
        (150.0, 560.0, 52.0),
        (20.0, 700.0, 50.0),
        (24.0, 838.0, 42.0),
        (252.0, 896.0, 38.0),
    ] {
        stone_pine(sc, x, y, k);
        sc.taken.push([x - 8.0, y - 8.0, x + 8.0, y]);
    }
    let mut s = String::new();
    for (x, y) in [(36.0, 1040.0), (118.0, 1036.0), (204.0, 1010.0)] {
        cannon(&mut s, x, y);
    }
    for (x, y, k) in [
        (262.0, 1010.0, 1.0),
        (176.0, 1060.0, 1.1),
        (84.0, 1074.0, 0.9),
        (10.0, 1072.0, 1.1),
        (300.0, 968.0, 0.8),
        (150.0, 996.0, 0.9),
    ] {
        agave(&mut s, x, y, k);
    }
    sc.put(1041.0, s);
    sc.put(931.0, st_george((196.0, 866.0), 1.0, 1.0));
}

/// An agave: a rosette of stiff grey-green blades.
fn agave(s: &mut String, x: f32, y: f32, k: f32) {
    let mut d = String::new();
    let mut ribs = String::new();
    for i in 0..7 {
        let a = -TAU * 0.5 * (0.06 + 0.88 * i as f32 / 6.0);
        let (c, sn) = (a.cos(), a.sin());
        let len = 16.0 * k * (0.78 + 0.22 * (i % 2) as f32);
        let tip = (x + c * len, y + sn * len * 0.85);
        let (px, py) = (-sn * 2.8 * k, c * 2.8 * k * 0.6);
        let _ = write!(
            d,
            "M{} {}L{} {}L{} {}Z",
            n(x + px),
            n(y + py),
            n(tip.0),
            n(tip.1),
            n(x - px),
            n(y - py)
        );
        let _ = write!(ribs, "M{} {}L{} {}", n(x), n(y), n(tip.0), n(tip.1));
    }
    *s += &ell_a((x - 3.0, y + 1.0), 13.0 * k, 4.0 * k, "#2c4060", 0.2);
    *s += &el(&d, "#6f8e7c");
    *s += &line_a(&ribs, "#b4cdb8", 1.0, 0.7);
}

/// A gun of the battery on its truck carriage, laid out to sea.
fn cannon(s: &mut String, x: f32, y: f32) {
    *s += &ell_a((x - 2.0, y + 1.0), 15.0, 4.0, "#2c4060", 0.25);
    *s += &el(
        &format!("M{} {}h18l-3 -7h-15Z", n(x - 10.0), n(y - 1.0)),
        "#7a5636",
    );
    *s += &circ((x - 6.0, y - 1.5), 3.8, "#3e2c1e");
    *s += &circ((x + 5.0, y - 1.5), 3.8, "#3e2c1e");
    *s += &line(
        &format!("M{} {}l21 3.5", n(x - 9.0), n(y - 11.0)),
        "#2b2c2e",
        5.6,
    );
    *s += &line_a(
        &format!("M{} {}l19 3.2", n(x - 8.0), n(y - 12.6)),
        "#7a7c80",
        1.2,
        0.8,
    );
}

/// The flag of Genoa, the red cross of Saint George, on its staff.
fn st_george(p: P, dir: f32, k: f32) -> String {
    let (x, y) = p;
    let (w, h, top) = (30.0 * k, 19.0 * k, y - 50.0 * k);
    let (x0, x1) = if dir > 0.0 { (x, x + w) } else { (x - w, x) };
    note(
        y + 30.0,
        Life::Flag {
            b: [x0, top, x1, top + h],
            dir,
        },
    );
    let mut s = line(
        &format!("M{} {}V{}", n(x), n(y), n(top - 3.0)),
        "#3a2e24",
        1.8,
    );
    s += &rect(x0, top, w, h, "#f6f2e6");
    s += &line(
        &format!(
            "M{} {}h{}M{} {}v{}",
            n(x0),
            n(top + h / 2.0),
            n(w),
            n((x0 + x1) / 2.0),
            n(top),
            n(h)
        ),
        "#c8322e",
        4.2 * k,
    );
    s
}

/// The working quay with its customs shed, derrick and cargo, and the shipyard beside it: a
/// hull on the stocks, timber seasoning, pitch on the boil.
fn genoa_docks(sc: &mut Scene) {
    let store = Town {
        walls: &["#cdb999", "#bba584", "#d8c6a2", "#b39878"],
        shutters: &["#5a4a3a", "#4a5a5a"],
        trim: "#e8dcc0",
        tile: "#646c74",
        terrace: "#a8a194",
        floor_h: (48.0, 54.0),
        floors: (1, 1),
        width: (150.0, 190.0),
        depth: (70.0, 90.0),
        flat: 0.0,
        hip: 0.0,
        alley: 0.0,
        shops: 0.0,
        grand: 0.0,
        arcade: 0.0,
        painted: 0.0,
    };
    terrace(sc, &store, 1764.0, 1940.0, 1436.0);
    derrick(sc, 1628.0, 1326.0);
    barrels(sc, 1800.0, 1262.0, 3);
    barrels(sc, 1872.0, 1262.0, 2);
    sacks(sc, 1560.0, 1384.0, 4);
    crates(sc, 1690.0, 1372.0, 3, "#c83a2a");
    crates(sc, 1716.0, 1420.0, 2, "#f2d23a");
    timber(sc, 1590.0, 1432.0, 96.0);
    gas_lamp(sc, 1528.0, 1318.0, false);
    gas_lamp(sc, 1742.0, 1318.0, false);
    let mut s = String::new();
    coil(&mut s, 1712.0, 1252.0, 16.0);
    for x in [1560.0, 1660.0, 1770.0, 1880.0, 1316.0] {
        bollard(&mut s, x, if x < 1400.0 { 1250.0 } else { 1236.0 });
    }
    sc.put(1236.0, s);
    // the shipyard
    hull_on_stocks(sc, 1166.0, 1420.0, 236.0);
    timber(sc, 1226.0, 1336.0, 84.0);
    timber(sc, 1262.0, 1362.0, 64.0);
    pitch_pot(sc, 1160.0, 1326.0);
}

/// A wooden derrick on the quay, its boom swung out with a net full of sacks.
fn derrick(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x - 60.0, y - 10.0), 60.0, 14.0);
    let wood = "#6a4a30";
    let mut s = line(
        &format!(
            "M{} {}V{}M{} {}L{} {}M{} {}L{} {}",
            n(x),
            n(y),
            n(y - 170.0),
            n(x - 30.0),
            n(y),
            n(x),
            n(y - 120.0),
            n(x + 30.0),
            n(y),
            n(x),
            n(y - 120.0)
        ),
        wood,
        6.0,
    );
    let tip = (x - 110.0, y - 150.0);
    s += &line(
        &format!("M{} {}L{} {}", n(x), n(y - 30.0), n(tip.0), n(tip.1)),
        wood,
        5.0,
    );
    s += &line_a(
        &format!(
            "M{} {}L{} {}M{} {}V{}",
            n(x),
            n(y - 170.0),
            n(tip.0),
            n(tip.1),
            n(tip.0),
            n(tip.1),
            n(tip.1 + 70.0)
        ),
        "#3a2e26",
        1.4,
        0.9,
    );
    // the net and its sacks
    let (nx, ny) = (tip.0, tip.1 + 92.0);
    s += &el(
        &format!(
            "M{} {}q-26 0 -26 -14l26 -14l26 14q0 14 -26 14Z",
            n(nx),
            n(ny)
        ),
        "#d8c8a0",
    );
    for (dx, dy) in [(-10.0, -8.0), (8.0, -6.0), (0.0, -16.0)] {
        s += &ell((nx + dx, ny + dy), 10.0, 7.0, "#c8b488");
    }
    let mut net = String::new();
    for k in 0..5 {
        let _ = write!(
            net,
            "M{} {}L{} {}",
            n(nx - 24.0 + k as f32 * 12.0),
            n(ny - 2.0),
            n(nx),
            n(ny - 26.0)
        );
    }
    s += &line_a(&net, "#5a4a30", 1.0, 0.8);
    s += &ell_a((nx, ny + 60.0), 30.0, 8.0, sc.light.shade, 0.25);
    sc.taken.push([x - 40.0, y - 20.0, x + 40.0, y]);
    sc.put(y, s);
}

/// A pile of full sacks, `k` along its bottom row.
fn sacks(sc: &mut Scene, x: f32, y: f32, k: usize) {
    sc.blot((x - 8.0, y - 2.0), 16.0 + k as f32 * 13.0, 8.0);
    let id = sc.sym("sack", |_| {
        let mut s = el("M-14 0Q-18 -8 -12 -13H12Q18 -8 14 0Z", "#cdb98c");
        s += &el_a("M-14 0Q-16 -4 -15 -7H15Q16 -4 14 0Z", "#7a6644", 0.35);
        s += &line_a("M-8 -13Q-10 -7 -8 0M3 -13Q5 -7 3 0", "#8a744c", 0.9, 0.5);
        s += &line_a("M-11 -12.5H11", "#f4e8c6", 1.3, 0.8);
        s
    });
    let mut s = String::new();
    for row in 0..k {
        let m = k - row;
        for i in 0..m {
            s += &use_at(
                &id,
                x + (i as f32 - (m - 1) as f32 / 2.0) * 27.0,
                y - row as f32 * 11.0,
            );
        }
    }
    sc.taken
        .push([x - k as f32 * 15.0, y - 14.0, x + k as f32 * 15.0, y]);
    sc.put(y, s);
}

/// Sawn planks stacked to season.
fn timber(sc: &mut Scene, x: f32, y: f32, w: f32) {
    sc.blot((x - 10.0, y - 2.0), w * 0.62, 9.0);
    let wood = "#cda66c";
    let (x0, h) = (x - w / 2.0, 26.0);
    let mut s = String::new();
    box3(
        &mut s,
        x0,
        y,
        w,
        h,
        (13.0, -20.0),
        wood,
        &dk(wood, 0.25),
        &lt(wood, 0.28),
    );
    let mut d = String::new();
    for k in 1..5 {
        let _ = write!(d, "M{} {}h{}", n(x0), n(y - k as f32 * h / 5.0), n(w));
    }
    s += &line_a(&d, "#7a5a34", 1.1, 0.7);
    s += &dash(
        &format!(
            "M{} {}v{}M{} {}v{}",
            n(x0 + w * 0.22),
            n(y),
            n(-h),
            n(x0 + w * 0.74),
            n(y),
            n(-h)
        ),
        "#8a6a40",
        3.0,
        2.0,
        3.2,
    );
    s += &line_a(
        &format!(
            "M{} {}h{}M{} {}h{}",
            n(x0 + 5.0),
            n(y - h - 7.0),
            n(w),
            n(x0 + 9.0),
            n(y - h - 14.0),
            n(w)
        ),
        "#9a7a4a",
        1.0,
        0.6,
    );
    sc.taken.push([x0, y - 20.0, x0 + w + 13.0, y]);
    sc.put(y, s);
}

/// A hull on the stocks, seen from her side with the bow to the right: the keel on its
/// blocks, stem and sternpost, the frames standing, planked to the turn of the bilge, shored
/// up on both sides, a staging along her.
fn hull_on_stocks(sc: &mut Scene, x: f32, y: f32, l: f32) {
    let (x0, x1, ky, hh) = (x - l / 2.0, x + l / 2.0, y - 10.0, l * 0.31);
    sc.blot((x - 18.0, y + 3.0), l * 0.58, 14.0);
    let stern = (x0 - 9.0, ky - hh * 0.94);
    let bow = (x1 + 18.0, ky - hh);
    let ctl = (x, ky - hh * 0.58);
    let sheer = |t: f32| {
        let u = 1.0 - t;
        (
            u * u * stern.0 + 2.0 * u * t * ctl.0 + t * t * bow.0,
            u * u * stern.1 + 2.0 * u * t * ctl.1 + t * t * bow.1,
        )
    };
    let keel = |t: f32| (x0 + (x1 - x0 - 6.0) * t, ky);
    let mut s = String::new();
    // the frames of the far side, then those of the near side
    let k = (l / 14.0) as usize;
    let mut far = String::new();
    let mut ribs = String::new();
    for i in 1..k {
        let t = i as f32 / k as f32;
        let (a, b) = (keel(t), sheer(t));
        let _ = write!(
            far,
            "M{} {}L{} {}",
            n(a.0 + 6.0),
            n(a.1 - 3.0),
            n(b.0 + 6.0),
            n(b.1 - 5.0)
        );
        let _ = write!(
            ribs,
            "M{} {}Q{} {} {} {}",
            n(a.0),
            n(a.1),
            n(a.0 + (b.0 - a.0) * 0.15),
            n(a.1 + (b.1 - a.1) * 0.6),
            n(b.0),
            n(b.1)
        );
    }
    s += &line_a(&far, "#8a6a42", 2.2, 0.65);
    s += &line(&ribs, "#d2ae74", 3.4);
    // ribbands holding the frames, and the sheer
    let along = |f: f32| {
        (0..=16)
            .map(|i| lerp(keel(i as f32 / 16.0), sheer(i as f32 / 16.0), f))
            .collect::<Vec<P>>()
    };
    s += &line(&smooth_d(&along(0.74), false), "#a8834c", 2.4);
    s += &line(&smooth_d(&along(1.0), false), "#b8925a", 3.6);
    // planked up to the turn of the bilge
    let turn = along(0.48);
    let mut skin = vec![keel(0.0), keel(1.0)];
    skin.extend(turn.iter().rev());
    s += &el(&poly_d(&skin, true), "#a87848");
    for f in [0.12, 0.24, 0.36] {
        s += &line_a(&smooth_d(&along(f), false), "#6a4a2a", 1.1, 0.75);
    }
    let mut butts = String::new();
    for i in 0..14 {
        let t = (i as f32 + 0.3 + 0.4 * (i % 3) as f32) / 15.0;
        let f = [0.0, 0.12, 0.24, 0.36][i % 4];
        let (a, b) = (
            lerp(keel(t), sheer(t), f),
            lerp(keel(t), sheer(t), f + 0.12),
        );
        let _ = write!(butts, "M{} {}L{} {}", n(a.0), n(a.1), n(b.0), n(b.1));
    }
    s += &line_a(&butts, "#6a4a2a", 1.0, 0.7);
    s += &line_a(&smooth_d(&turn, false), "#e6c890", 1.6, 0.8);
    // keel, sternpost and stem; the blocks she stands on
    s += &dash(
        &format!("M{} {}H{}", n(x0 + 8.0), n(y - 3.0), n(x1 - 8.0)),
        "#4a3626",
        8.0,
        13.0,
        19.0,
    );
    s += &line(
        &format!("M{} {}H{}", n(x0 - 3.0), n(ky), n(x1 - 5.0)),
        "#6a4a2c",
        6.0,
    );
    s += &line(
        &format!("M{} {}L{} {}", n(x0), n(ky + 2.0), n(stern.0), n(stern.1)),
        "#6a4a2c",
        5.5,
    );
    s += &line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(x1 - 8.0),
            n(ky),
            n(x1 + 12.0),
            n(ky - hh * 0.2),
            n(bow.0),
            n(bow.1)
        ),
        "#6a4a2c",
        6.0,
    );
    // shores, the staging and its ladder
    let mut shores = String::new();
    for (i, t) in [0.12f32, 0.32, 0.52, 0.72, 0.9].iter().enumerate() {
        let p = lerp(keel(*t), sheer(*t), 0.42);
        let lean = if i % 2 == 0 { -15.0 } else { 15.0 };
        let _ = write!(
            shores,
            "M{} {}L{} {}",
            n(p.0 + lean),
            n(y + 8.0),
            n(p.0),
            n(p.1)
        );
    }
    s += &line(&shores, "#7a5a36", 3.6);
    let (p0, p1, py) = (x - l * 0.2, x + l * 0.22, ky - hh * 0.56);
    s += &line(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(p0),
            n(y + 6.0),
            n(ky - hh - 20.0),
            n(p1),
            n(y + 6.0),
            n(ky - hh - 20.0)
        ),
        "#6a4c2e",
        3.8,
    );
    s += &line(
        &format!("M{} {}H{}", n(p0 - 10.0), n(py), n(p1 + 10.0)),
        "#e0c48c",
        4.5,
    );
    s += &line_a(
        &format!("M{} {}H{}", n(p0 - 10.0), n(py + 2.8), n(p1 + 10.0)),
        "#6a4a2a",
        1.2,
        0.8,
    );
    let (la, lb) = ((p0 - 34.0, y + 7.0), (p0 - 16.0, py));
    s += &line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(la.0),
            n(la.1),
            n(lb.0),
            n(lb.1),
            n(la.0 + 9.0),
            n(la.1),
            n(lb.0 + 9.0),
            n(lb.1)
        ),
        "#8a6a40",
        2.0,
    );
    let mut rungs = String::new();
    for i in 1..7 {
        let p = lerp(la, lb, i as f32 / 7.0);
        let _ = write!(rungs, "M{} {}h9", n(p.0), n(p.1));
    }
    s += &line(&rungs, "#8a6a40", 1.6);
    sc.taken.push([x0 - 12.0, y - 18.0, x1 + 20.0, y + 8.0]);
    sc.put(y + 8.0, s);
}

/// A cauldron of pitch slung from three poles over its fire.
fn pitch_pot(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x - 6.0, y), 24.0, 7.0);
    let mut s = line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}M{} {}L{} {}",
            n(x - 19.0),
            n(y),
            n(x),
            n(y - 54.0),
            n(x + 19.0),
            n(y),
            n(x),
            n(y - 54.0),
            n(x + 3.0),
            n(y - 9.0),
            n(x),
            n(y - 54.0)
        ),
        "#5a4028",
        3.2,
    );
    s += &line(
        &format!("M{} {}V{}", n(x), n(y - 54.0), n(y - 28.0)),
        "#2a2826",
        1.3,
    );
    s += &el(
        &format!(
            "M{} {}q2 -12 9 -17q1 8 4 9q2 -7 0 -11q9 7 7 19Z",
            n(x - 10.0),
            n(y)
        ),
        "#f08a2a",
    );
    s += &el(
        &format!("M{} {}q2 -7 5 -10q3 5 4 10Z", n(x - 4.0), n(y)),
        "#ffd86a",
    );
    s += &el(
        &format!(
            "M{} {}h24q0 15 -12 15q-12 0 -12 -15Z",
            n(x - 12.0),
            n(y - 28.0)
        ),
        "#26241f",
    );
    s += &ell((x, y - 28.0), 12.0, 3.6, "#3e3a34");
    sc.taken.push([x - 20.0, y - 10.0, x + 20.0, y]);
    sc.put(y, s);
    note(
        y,
        Life::Lamp {
            x,
            y: y - 8.0,
            r: 20.0,
            fire: true,
        },
    );
    note(
        y,
        Life::Smoke {
            x,
            y: y - 34.0,
            k: 0.5,
        },
    );
}

/// Fishing nets hung to dry between two poles, cork floats along the head rope.
fn net_rack(sc: &mut Scene, x: f32, y: f32) {
    if !sc.fits(
        [x - 50.0, y - 60.0, x + 50.0, y],
        [x - 50.0, y - 10.0, x + 50.0, y],
        0.0,
    ) {
        return;
    }
    sc.blot((x - 16.0, y - 2.0), 56.0, 9.0);
    let mut s = line(
        &format!("M{} {}v-56M{} {}v-56", n(x - 44.0), n(y), n(x + 44.0), n(y)),
        "#5a4028",
        3.5,
    );
    let net = format!(
        "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Z",
        n(x - 44.0),
        n(y - 52.0),
        n(x),
        n(y - 40.0),
        n(x + 44.0),
        n(y - 52.0),
        n(x + 40.0),
        n(y - 14.0),
        n(x),
        n(y - 4.0),
        n(x - 40.0),
        n(y - 14.0)
    );
    s += &el_a(&net, "#6a5a44", 0.55);
    let mut mesh = String::new();
    for k in 0..9 {
        let t = k as f32 / 8.0;
        let _ = write!(
            mesh,
            "M{} {}L{} {}",
            n(x - 44.0 + 88.0 * t),
            n(y - 52.0 + 12.0 * (1.0 - (2.0 * t - 1.0).powi(2))),
            n(x - 40.0 + 80.0 * t),
            n(y - 14.0 + 10.0 * (1.0 - (2.0 * t - 1.0).powi(2)))
        );
    }
    s += &line_a(&mesh, "#3e3224", 0.9, 0.6);
    let mut corks = String::new();
    for k in 0..7 {
        let t = (k as f32 + 0.5) / 7.0;
        let _ = write!(
            corks,
            "M{} {}h0",
            n(x - 44.0 + 88.0 * t),
            n(y - 52.0 + 12.0 * (1.0 - (2.0 * t - 1.0).powi(2)))
        );
    }
    s += &line(&corks, "#e0a040", 5.0);
    sc.taken.push([x - 50.0, y - 10.0, x + 50.0, y]);
    sc.put(y, s);
}

/// Palm with a ringed trunk and a crown of arching fronds (`h` is its height); a few shapes
/// are drawn once and reused.
fn palm(sc: &mut Scene, x: f32, y: f32, h: f32) {
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * h * 0.8, y + shy * h * 0.8), h * 0.42, h * 0.1);
    let v = sc.rng.i(3);
    let id = sc.sym(&format!("palm{v}"), |sc| {
        let h = 200.0;
        let lean = [-16.0, 10.0, 22.0][v];
        let top = (lean, -h);
        let c = (lean * 0.15, -h * 0.5);
        let mut s = el(
            &format!(
                "M-6 0Q{} {} {} {}L{} {}Q{} {} 6 0Z",
                ni(c.0 - 5.0),
                ni(c.1),
                ni(top.0 - 3.5),
                ni(top.1),
                ni(top.0 + 3.5),
                ni(top.1),
                ni(c.0 + 5.0),
                ni(c.1)
            ),
            "#8a7258",
        );
        let trunk = format!("M0 0Q{} {} {} {}", ni(c.0), ni(c.1), ni(top.0), ni(top.1));
        s += &dash(&trunk, "#5e4a38", 9.0, 1.6, 5.0);
        s += &line_a(
            &format!(
                "M2 -4Q{} {} {} {}",
                ni(c.0 + 2.0),
                ni(c.1),
                ni(top.0 + 2.0),
                ni(top.1 + 6.0)
            ),
            "#c8b090",
            2.0,
            0.5,
        );
        let k = 10;
        let mut back = String::new();
        let mut front = String::new();
        let mut ribs = String::new();
        for i in 0..k {
            let a = (i as f32 + 0.3 * sc.rng.f()) / k as f32 * TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let len = sc.rng.r(80.0, 100.0);
            let tip = (top.0 + ca * len, top.1 + sa * len * 0.45 + 34.0);
            let mid = (top.0 + ca * len * 0.55, top.1 + sa * len * 0.25 - 22.0);
            let (px, py) = (-sa * 0.45, ca);
            let w = 11.0;
            let d = format!(
                "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
                ni(top.0),
                ni(top.1),
                ni(mid.0 + px * w),
                ni(mid.1 + py * w),
                ni(tip.0),
                ni(tip.1),
                ni(mid.0 - px * w),
                ni(mid.1 - py * w),
                ni(top.0),
                ni(top.1)
            );
            if sa < 0.0 {
                back += &d;
            } else {
                front += &d;
            }
            let _ = write!(
                ribs,
                "M{} {}Q{} {} {} {}",
                ni(top.0),
                ni(top.1),
                ni(mid.0),
                ni(mid.1),
                ni(tip.0),
                ni(tip.1)
            );
        }
        s += &el(&back, "#3f5e34");
        s += &el(&front, "#5a7e42");
        s += &line_a(&ribs, "#9ab86a", 1.4, 0.7);
        s += &circ(top, 6.0, "#4a5a30");
        s
    });
    sc.put(y, use_scaled(&id, x, y, h / 200.0));
    note(
        y,
        Life::Sway {
            b: [x - h * 0.62, y - h * 1.32, x + h * 0.62, y],
            k: 1.3,
        },
    );
}

/// A low flower bed in a stone border: clipped shrubs and flowers.
fn flower_bed(sc: &mut Scene, c: P, rx: f32, ry: f32) {
    let pts = blob(&mut sc.rng, c, rx, ry, 9, 0.08);
    sc.ground += &format!(
        r##"<path d="{}" fill="#6f8a48" stroke="#e4dccb" stroke-width="5"/>"##,
        smooth_d(&pts, true)
    );
    let mut shrubs = String::new();
    let mut flowers = [String::new(), String::new(), String::new()];
    for _ in 0..(rx * ry / 120.0) as usize {
        let a = sc.rng.f() * TAU;
        let r = sc.rng.f().sqrt() * 0.8;
        let p = (c.0 + a.cos() * rx * r, c.1 + a.sin() * ry * r);
        if sc.rng.chance(0.4) {
            let _ = write!(shrubs, "M{} {}h0", ni(p.0), ni(p.1));
        } else {
            let k = sc.rng.i(3);
            let _ = write!(flowers[k], "M{} {}h0", ni(p.0), ni(p.1));
        }
    }
    sc.ground += &line(&shrubs, "#4a6a34", 9.0);
    for (k, col) in ["#e8584a", "#f2d04a", "#f4f0e4"].iter().enumerate() {
        sc.ground += &line(&flowers[k], col, 4.0);
    }
}

// ───────────────────────── region 2: Serra Gaúcha ─────────────────────────

fn vineyard() -> String {
    let light = Light {
        shadow: (0.55, -0.1),
        shade: "#4a3048",
        shade_a: 0.24,
        sun: "#ffcf78",
        front: 0.18,
        side: -1.0,
        lamps: 0.0,
    };
    let mut sc = Scene::new(2, light, "#a29a56");
    sc.lanes = false;
    let yard = vine_yard(&mut sc);
    vine_ground(&mut sc);
    earth_track(&mut sc, &yard);
    farmhouse(&mut sc);
    pergola(&mut sc, 730.0, 770.0, 290.0, 150.0);
    chapel(&mut sc, 1650.0, 408.0);
    vine_farms(&mut sc);
    vine_trees(&mut sc);
    vine_light(&mut sc);
    sc.finish()
}

/// The farmyard before the house, joining the track; nothing else may stand there.
fn vine_yard(sc: &mut Scene) -> Vec<P> {
    sc.keep.push(([170.0, 170.0, 1040.0, 610.0], 610.0));
    sc.taken.push([170.0, 540.0, 1330.0, 820.0]);
    vec![
        (180.0, 612.0),
        (1010.0, 604.0),
        (1280.0, 560.0),
        (1330.0, 660.0),
        (1320.0, 780.0),
        (900.0, 800.0),
        (560.0, 770.0),
        (180.0, 740.0),
    ]
}

/// A hill of the Serra seen from above and aside: its contour lines are ellipses that climb
/// the screen as they rise, so the far slope closes up and the near one opens out.
#[derive(Clone, Copy)]
struct Hill {
    /// Centre of its foot, and the half width of the foot.
    c: P,
    r: f32,
    /// How flat the contours lie, and how far the summit climbs the screen (per unit of `r`).
    ay: f32,
    e: f32,
}

impl Hill {
    /// The point of the contour at radius `r` (0 at the summit) and angle `a` (0 to the
    /// right, a quarter turn towards the viewer).
    fn at(&self, r: f32, a: f32) -> P {
        (
            self.c.0 + r * a.cos(),
            self.c.1 - self.e * (self.r - r) + r * self.ay * a.sin(),
        )
    }

    fn summit(&self) -> P {
        (self.c.0, self.c.1 - self.e * self.r)
    }

    /// The contour at `r` from angle `a0` to `a1`, as path data: a move to its start (or a
    /// line to it) and one arc.
    fn arc(&self, r: f32, a0: f32, a1: f32, start: char) -> String {
        let (p, q) = (self.at(r, a0), self.at(r, a1));
        format!(
            "{start}{} {}A{} {} 0 {} {} {} {}",
            n(p.0),
            n(p.1),
            n(r),
            n(r * self.ay),
            ((a1 - a0).abs() > TAU * 0.5) as u8,
            (a1 > a0) as u8,
            n(q.0),
            n(q.1)
        )
    }

    /// The field between two contours and two angles.
    fn sector(&self, r0: f32, r1: f32, a0: f32, a1: f32) -> String {
        format!(
            "{}{}Z",
            self.arc(r1, a0, a1, 'M'),
            self.arc(r0, a1, a0, 'L')
        )
    }

    /// Contours every `step` between `r0` and `r1`, from `a0` to `a1`, kept `m` units short
    /// of both ends.
    fn rows(&self, r0: f32, r1: f32, a0: f32, a1: f32, step: f32, m: f32) -> String {
        let mut d = String::new();
        let mut r = r0;
        while r <= r1 {
            let k = m / r.max(40.0);
            if a1 - a0 > 2.4 * k {
                d += &self.arc(r, a0 + k, a1 - k, 'M');
            }
            r += step;
        }
        d
    }
}

/// What grows in a field.
#[derive(Clone, Copy, PartialEq)]
enum Crop {
    Vines,
    Stubble,
    Pasture,
    Plough,
    Maize,
}

/// A path drawn a little aside from where it was traced.
fn moved(d: &str, (dx, dy): P, color: &str, w: f32, op: f32, extra: &str) -> String {
    format!(
        r#"<path transform="translate({} {})" d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-opacity="{}"{extra}/>"#,
        n(dx),
        n(dy),
        n(w),
        f(op)
    )
}

/// One field on a hill: between the contours at `r0` and `r1` (fractions of the hill's
/// radius) and the angles `a0` and `a1` (degrees), its crop in rows along the contours.
fn field(sc: &mut Scene, h: &Hill, (r0, r1): (f32, f32), (a0, a1): (f32, f32), crop: Crop) {
    let (r0, r1, a0, a1) = (r0 * h.r, r1 * h.r, a0.to_radians(), a1.to_radians());
    let shape = h.sector(r0, r1, a0, a1);
    let mut g = String::new();
    match crop {
        Crop::Vines => {
            // the rows of the trellis: their shade on the earth, the leaves, the light on
            // their tops, and the bunches hanging on the sunny side
            g += &el(&shape, ["#b7a560", "#b09c5a", "#bcaa68"][sc.rng.i(3)]);
            let rows = h.rows(r0 + 13.0, r1 - 8.0, a0, a1, 17.0, 9.0);
            g += &moved(&rows, (2.5, 3.0), "#2e3a1c", 7.0, 0.32, "");
            g += &line(&rows, ["#4c6a2c", "#476428", "#527030"][sc.rng.i(3)], 7.0);
            g += &moved(&rows, (-1.2, -2.0), "#a3bc5c", 2.4, 0.85, "");
            if sc.rng.chance(0.7) {
                g += &moved(
                    &rows,
                    (0.0, 3.2),
                    "#5b2a5e",
                    4.2,
                    0.95,
                    r#" stroke-dasharray="0 23" stroke-linecap="round""#,
                );
            }
        }
        Crop::Stubble => {
            g += &el(&shape, "#dcbc66");
            g += &line_a(
                &h.rows(r0 + 6.0, r1 - 4.0, a0, a1, 9.0, 4.0),
                "#b08a38",
                1.3,
                0.75,
            );
            g += &line_a(
                &h.rows(r0 + 10.0, r1 - 4.0, a0, a1, 27.0, 4.0),
                "#f0d88c",
                3.0,
                0.5,
            );
        }
        Crop::Pasture => {
            g += &el(&shape, "#98aa54");
            g += &line_a(
                &h.rows(r0 + 20.0, r1 - 10.0, a0, a1, 46.0, 14.0),
                "#aebb68",
                14.0,
                0.4,
            );
        }
        Crop::Plough => {
            g += &el(&shape, "#a8643c");
            let rows = h.rows(r0 + 5.0, r1 - 3.0, a0, a1, 7.5, 3.0);
            g += &line_a(&rows, "#7a4226", 2.2, 0.85);
            g += &moved(&rows, (-0.8, -1.6), "#c98a5c", 1.0, 0.7, "");
        }
        Crop::Maize => {
            g += &el(&shape, "#9aa048");
            let rows = h.rows(r0 + 9.0, r1 - 6.0, a0, a1, 12.0, 6.0);
            g += &line(&rows, "#5f7c2e", 5.0);
            g += &moved(
                &rows,
                (-1.0, -2.2),
                "#d6cc62",
                2.6,
                0.9,
                r#" stroke-dasharray="0 9" stroke-linecap="round""#,
            );
        }
    }
    sc.ground += &g;
}

/// The body of a hill under its fields: the shade it casts on what lies behind it, its turf.
fn hill_base(sc: &mut Scene, h: &Hill, turf: &str) {
    let (rx, ry) = (h.r + 8.0, (h.r + 8.0) * h.ay);
    sc.ground += &format!(
        r##"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}" stroke="{}" stroke-width="34" stroke-opacity=".13"/>"##,
        n(h.c.0),
        n(h.c.1),
        n(rx),
        n(ry),
        turf,
        sc.light.shade
    );
    sc.ground += &ell((h.c.0, h.c.1), rx, ry, turf);
}

/// The low sun on a hill: its western slope warm, its eastern slope in shade, the turf of its
/// crown catching the light.
fn hill_light(sc: &mut Scene, h: &Hill) {
    let g = match sc.syms.get("hill-light") {
        Some(g) => g.clone(),
        None => {
            let shade = sc.light.shade;
            let g = sc.linb(
                (0.0, 0.2),
                (1.0, 0.5),
                &[
                    (0.0, "#ffe2a0", 0.2),
                    (0.42, "#ffe2a0", 0.0),
                    (0.6, shade, 0.0),
                    (1.0, shade, 0.26),
                ],
            );
            sc.syms.insert("hill-light".to_string(), g.clone());
            g
        }
    };
    sc.ground += &ell((h.c.0, h.c.1), h.r + 8.0, (h.r + 8.0) * h.ay, &g);
}

/// What parts two fields: a dry-stone wall (`wall`) or a hedge, along the line from the
/// contour at `r0` to that at `r1` at angle `a` (degrees).
fn field_edge(sc: &mut Scene, h: &Hill, (r0, r1): (f32, f32), a: f32, wall: bool) {
    let (p, q) = (
        h.at(r0 * h.r, a.to_radians()),
        h.at(r1 * h.r, a.to_radians()),
    );
    let d = format!("M{} {}L{} {}", n(p.0), n(p.1), n(q.0), n(q.1));
    if wall {
        sc.ground += &moved(&d, (2.5, 2.5), sc.light.shade, 5.0, 0.25, "");
        sc.ground += &line(&d, "#8a7c64", 5.0);
        sc.ground += &dash(&d, "#d9ccae", 3.2, 9.0, 2.0);
    } else {
        sc.ground += &moved(&d, (4.0, 3.0), sc.light.shade, 12.0, 0.2, "");
        sc.ground += &dash(&d, "#3a5628", 13.0, 22.0, 5.0);
        sc.ground += &moved(
            &d,
            (-2.0, -3.0),
            "#7d9a48",
            5.0,
            0.9,
            r#" stroke-dasharray="15 12""#,
        );
    }
}

/// The hills of the valley, back to front.
const VINE_HILLS: [Hill; 5] = [
    Hill {
        c: (470.0, 460.0),
        r: 700.0,
        ay: 0.56,
        e: 0.15,
    },
    Hill {
        c: (1670.0, 452.0),
        r: 470.0,
        ay: 0.6,
        e: 0.15,
    },
    Hill {
        c: (1650.0, 1012.0),
        r: 440.0,
        ay: 0.6,
        e: 0.15,
    },
    Hill {
        c: (300.0, 1214.0),
        r: 520.0,
        ay: 0.58,
        e: 0.15,
    },
    Hill {
        c: (1400.0, 1574.0),
        r: 560.0,
        ay: 0.55,
        e: 0.15,
    },
];

/// The creek of the valley, from the west to where it leaves by the south.
const VINE_CREEK: [P; 12] = [
    (-40.0, 876.0),
    (160.0, 864.0),
    (360.0, 872.0),
    (540.0, 900.0),
    (680.0, 968.0),
    (770.0, 1066.0),
    (812.0, 1150.0),
    (842.0, 1262.0),
    (832.0, 1382.0),
    (802.0, 1500.0),
    (790.0, 1600.0),
    (786.0, 1660.0),
];

/// The valley: far blue ridges, the meadows of its floor, five hills under vines, stubble,
/// maize, pasture and ploughed red earth, the creek that runs between them and the cart
/// tracks from the road up to each farm.
fn vine_ground(sc: &mut Scene) {
    sc.ground += &el(
        &smooth_d(
            &[
                (-40.0, -60.0),
                (1960.0, -60.0),
                (1960.0, 120.0),
                (1700.0, 84.0),
                (1450.0, 132.0),
                (1200.0, 92.0),
                (950.0, 140.0),
                (700.0, 96.0),
                (420.0, 130.0),
                (150.0, 90.0),
                (-40.0, 124.0),
            ],
            true,
        ),
        "#8f9c7c",
    );
    sc.ground += &el_a(
        &smooth_d(
            &[
                (-40.0, -60.0),
                (1960.0, -60.0),
                (1960.0, 50.0),
                (1600.0, 30.0),
                (1300.0, 62.0),
                (1000.0, 28.0),
                (640.0, 58.0),
                (300.0, 24.0),
                (-40.0, 52.0),
            ],
            true,
        ),
        "#a3ae9a",
        0.8,
    );
    // the meadows of the valley floor
    for (c, rx, ry, col) in [
        ((1040.0, 980.0), 330.0, 230.0, "#9cab56"),
        ((1000.0, 1130.0), 240.0, 120.0, "#a8b660"),
        ((1180.0, 780.0), 170.0, 90.0, "#a8b660"),
        ((700.0, 900.0), 240.0, 70.0, "#a3b25c"),
        ((1760.0, 1300.0), 260.0, 70.0, "#9cab56"),
        ((60.0, 880.0), 200.0, 40.0, "#a3b25c"),
    ] {
        sc.patch(c, rx, ry, col, 0.9);
    }
    let [h1, h2, h3, h4, h5] = VINE_HILLS;
    // the hill of the farm: vines on both flanks, stubble and maize behind the house
    hill_base(sc, &h1, "#93a650");
    field(sc, &h1, (0.36, 1.0), (-62.0, 30.0), Crop::Vines);
    field(sc, &h1, (0.42, 1.0), (148.0, 212.0), Crop::Vines);
    field(sc, &h1, (0.42, 1.0), (212.0, 252.0), Crop::Stubble);
    field(sc, &h1, (0.42, 1.0), (252.0, 298.0), Crop::Maize);
    for (a, wall) in [
        (-62.0, false),
        (30.0, false),
        (148.0, false),
        (212.0, true),
        (252.0, true),
    ] {
        field_edge(sc, &h1, (0.42, 1.0), a, wall);
    }
    hill_light(sc, &h1);
    // the chapel's hill: pasture where the road climbs it, vines towards the valley
    hill_base(sc, &h2, "#98aa54");
    field(sc, &h2, (0.36, 1.0), (14.0, 128.0), Crop::Vines);
    field(sc, &h2, (0.36, 1.0), (128.0, 236.0), Crop::Pasture);
    field(sc, &h2, (0.36, 1.0), (236.0, 300.0), Crop::Stubble);
    field(sc, &h2, (0.36, 1.0), (300.0, 374.0), Crop::Vines);
    for (a, wall) in [(14.0, true), (128.0, false), (236.0, true), (300.0, true)] {
        field_edge(sc, &h2, (0.36, 1.0), a, wall);
    }
    hill_light(sc, &h2);
    // the hill beyond the road
    hill_base(sc, &h3, "#98aa54");
    field(sc, &h3, (0.36, 1.0), (-22.0, 48.0), Crop::Plough);
    field(sc, &h3, (0.36, 1.0), (48.0, 150.0), Crop::Vines);
    field(sc, &h3, (0.36, 1.0), (150.0, 204.0), Crop::Maize);
    field(sc, &h3, (0.36, 1.0), (204.0, 276.0), Crop::Vines);
    for (a, wall) in [
        (-22.0, true),
        (48.0, true),
        (150.0, false),
        (204.0, true),
        (276.0, false),
    ] {
        field_edge(sc, &h3, (0.36, 1.0), a, wall);
    }
    hill_light(sc, &h3);
    // the hill above the first landing
    hill_base(sc, &h4, "#98aa54");
    field(sc, &h4, (0.34, 1.0), (-44.0, 44.0), Crop::Pasture);
    field(sc, &h4, (0.34, 1.0), (44.0, 96.0), Crop::Plough);
    field(sc, &h4, (0.34, 1.0), (96.0, 186.0), Crop::Vines);
    field(sc, &h4, (0.34, 1.0), (186.0, 250.0), Crop::Stubble);
    field(sc, &h4, (0.34, 1.0), (250.0, 316.0), Crop::Vines);
    for (a, wall) in [
        (44.0, true),
        (96.0, false),
        (186.0, true),
        (250.0, true),
        (316.0, false),
    ] {
        field_edge(sc, &h4, (0.34, 1.0), a, wall);
    }
    hill_light(sc, &h4);
    // the last hill, going out of sight to the south
    hill_base(sc, &h5, "#93a650");
    field(sc, &h5, (0.3, 1.0), (184.0, 262.0), Crop::Vines);
    field(sc, &h5, (0.3, 1.0), (300.0, 356.0), Crop::Stubble);
    for (a, wall) in [(184.0, false), (262.0, true), (300.0, true)] {
        field_edge(sc, &h5, (0.3, 1.0), a, wall);
    }
    hill_light(sc, &h5);
    // the creek: its banks, the water, the light on it, stones in its bed
    let creek = smooth_d(&VINE_CREEK, false);
    sc.ground += &line_a(&creek, "#5e7a34", 46.0, 0.55);
    sc.ground += &line(&creek, "#7c9a4a", 36.0);
    sc.ground += &line(&creek, "#3f7486", 23.0);
    sc.ground += &line(&creek, "#5f9aaa", 17.0);
    sc.ground += &line_a(&creek, "#8fc4c8", 8.0, 0.7);
    sc.ground += &moved(
        &creek,
        (-2.0, -3.0),
        "#d8f0ec",
        1.6,
        0.7,
        r#" stroke-dasharray="26 34""#,
    );
    sc.ground += &moved(
        &creek,
        (3.0, 3.0),
        "#e8f6f2",
        1.4,
        0.6,
        r#" stroke-dasharray="14 52" stroke-dashoffset="20""#,
    );
    let bed = curve(&VINE_CREEK, 6);
    let mut stones = String::new();
    for p in bed.iter().step_by(5) {
        let q = (p.0 + sc.rng.r(-7.0, 7.0), p.1 + sc.rng.r(-5.0, 5.0));
        let _ = write!(
            stones,
            "M{} {}h{}",
            ni(q.0),
            ni(q.1),
            ni(sc.rng.r(2.0, 6.0))
        );
        note(
            q.1,
            Life::Water {
                b: [q.0 - 30.0, q.1 - 9.0, q.0 + 30.0, q.1 + 9.0],
            },
        );
    }
    sc.ground += &line(&stones, "#8a8478", 6.0);
    sc.ground += &moved(&stones, (-1.0, -2.0), "#c4beb0", 2.6, 0.9, "");
    // cart tracks from the road up to the farms and the chapel
    let earth = Paving {
        stone: "#c0794c",
        kerb: "#8a9a48",
        joint: "#8a9a48",
        course: 0.0,
    };
    let tracks: [&[P]; 3] = [
        &[
            (1650.0, 990.0),
            (1560.0, 960.0),
            (1460.0, 880.0),
            (1380.0, 800.0),
            (1330.0, 760.0),
        ],
        &[
            (330.0, 1160.0),
            (430.0, 1184.0),
            (520.0, 1236.0),
            (590.0, 1286.0),
        ],
        &[
            (1320.0, 392.0),
            (1410.0, 420.0),
            (1520.0, 432.0),
            (1630.0, 428.0),
        ],
    ];
    sc.streets(&tracks.map(|t| (t, 15.0)), &earth);
    for t in tracks {
        let d = smooth_d(t, false);
        sc.ground += &moved(&d, (0.0, -4.0), "#8a4a2a", 1.6, 0.5, "");
        sc.ground += &moved(&d, (0.0, 4.0), "#8a4a2a", 1.6, 0.5, "");
    }
}

/// The red-earth track: grass verges, basalt edging, wheel ruts with a strip of grass between
/// them, pebbles; the landings are rings of basalt cobbles around beaten earth.
fn earth_track(sc: &mut Scene, yard: &[P]) {
    let full = [sc.track.full()];
    let d = sc.track.stroke_d();
    let stops = sc.stops;
    let mut g = line(&d, "#86a04a", (HW + 30.0) * 2.0);
    for s in stops {
        g += &circ(s, LAND + 30.0, "#86a04a");
    }
    g += &format!(
        r##"<path d="{}" fill="#86a04a" stroke="#86a04a" stroke-width="56" stroke-linejoin="round"/>"##,
        poly_d(yard, true)
    );
    let mut tufts = String::new();
    for side in [-1.0, 1.0] {
        tufts += &poly_d(&sc.track.edge(side * (HW + 24.0), full[0]), false);
    }
    g += &dash(&tufts, "#5e7a32", 9.0, 3.0, 8.0);
    sc.ground += &g;
    let edging = Edging {
        kerb: 10.0,
        stone: "#6a625a",
        joint: "#3a342e",
        every: 22.0,
        bed: "#a4532e",
        lip: "#e6c6a8",
    };
    let squares = [yard.to_vec()];
    sc.pave_base(&edging, &squares, &full);
    // the yard, beaten lighter by use
    sc.ground += &el_a(&poly_d(yard, true), "#c47a4a", 0.5);
    // ruts, the grass between them, pebbles and the lighter crown of the road
    let off_land = |p: P| stops.iter().all(|s| dist(*s, p) > LAND + 4.0);
    let mut ruts = String::new();
    let mut lips = String::new();
    let mut mid = String::new();
    for o in [-21.0, 21.0] {
        for r in runs(&sc.track.edge(o, full[0]), off_land) {
            ruts += &poly_d(&r, false);
        }
        for r in runs(&sc.track.edge(o - 5.0, full[0]), off_land) {
            lips += &poly_d(&r, false);
        }
    }
    for r in runs(&sc.track.edge(0.0, full[0]), off_land) {
        mid += &poly_d(&r, false);
    }
    sc.ground += &line_a(&d, "#c4704a", 26.0, 0.5);
    sc.ground += &line_a(&ruts, "#6e2e18", 8.0, 0.5);
    sc.ground += &line_a(&lips, "#e8a880", 1.6, 0.6);
    sc.ground += &dash(&mid, "#7d8a40", 9.0, 5.0, 4.0);
    let mut pebbles = [String::new(), String::new()];
    for _ in 0..500 {
        let s = sc.rng.r(-60.0, sc.track.len + 60.0);
        let o = sc.rng.r(-HW + 4.0, HW - 4.0);
        let p = sc.track.map(s, o);
        let k = sc.rng.i(2);
        let _ = write!(
            pebbles[k],
            "M{} {}h{}",
            ni(p.0),
            ni(p.1),
            ni(sc.rng.r(0.0, 3.0))
        );
    }
    sc.ground += &line(&pebbles[0], "#7a3a20", 2.6);
    sc.ground += &line(&pebbles[1], "#e2b08a", 2.0);
    let tones = ["#7a7068", "#857a70", "#6e655e", "#91867a"];
    for st in stops {
        ring_landing(
            sc,
            st,
            &[(56.0, LAND, 18, 0.0)],
            &tones,
            edging.bed,
            "#b8643c",
        );
        sc.ground += &format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#d88a5a" stroke-width="2" stroke-opacity="0.6"/>"##,
            n(st.0),
            n(st.1),
            n(LAND - 18.0)
        );
    }
    sc.pave_edges(&edging, &squares, &full);
}

/// The settlers' farmhouse: a basalt ground floor holding the cantina, a painted timber floor
/// above with its balcony and lace-cut eaves, an outside stair, a tiled roof.
fn farmhouse(sc: &mut Scene) {
    let b = House {
        x: 230.0,
        y: 606.0,
        w: 480.0,
        h: 250.0,
        d: 230.0,
        wall: "#6f655c",
        trim: "#f2e8d4",
        roof: Roof::Gable(92.0),
        tile: "#a05a3a",
        floors: 2,
        bays: 5,
        shutter: "#4f7044",
    };
    let mut s = String::new();
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    let gf = yb - 120.0;
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        b.h + 50.0,
    );
    let l = sc.light;
    let boards = "#c9a46c";
    // the right side, in shade: stone below, boards above, the outside stair along it
    let side = |y0: f32, y1: f32| {
        poly_d(
            &[(x1, y1), (x1 + dx, y1 + dy), (x1 + dx, y0 + dy), (x1, y0)],
            true,
        )
    };
    s += &el(&side(gf, yb), &mix(b.wall, l.shade, 0.35));
    s += &el(&side(yt, gf), &mix(boards, l.shade, 0.35));
    s += &line_a(
        &quad_lines(
            [(x1, gf), (x1, yt), (x1 + dx, yt + dy), (x1 + dx, gf + dy)],
            0,
            12,
        ),
        "#5a4028",
        1.0,
        0.5,
    );
    s += &el(
        &poly_d(
            &[
                (x1 + dx * 0.35, gf - 50.0 + dy * 0.35),
                (x1 + dx * 0.55, gf - 50.0 + dy * 0.55),
                (x1 + dx * 0.55, gf - 2.0 + dy * 0.55),
                (x1 + dx * 0.35, gf - 2.0 + dy * 0.35),
            ],
            true,
        ),
        &sc.glow.clone(),
    );
    let (s0, s1) = ((x1 + 4.0, yb), (x1 + dx * 0.9 + 4.0, gf + dy * 0.9));
    let mut steps = String::new();
    for k in 0..12 {
        let p = lerp(s0, s1, k as f32 / 12.0);
        let _ = write!(steps, "M{} {}h26", n(p.0), n(p.1));
    }
    s += &el(
        &poly_d(&[s0, s1, (s1.0 + 26.0, s1.1), (s0.0 + 26.0, s0.1)], true),
        "#7a6450",
    );
    s += &line_a(&steps, "#e8d4b0", 2.0, 0.8);
    s += &line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(s0.0 + 26.0),
            n(s0.1 - 30.0),
            n(s1.0 + 26.0),
            n(s1.1 - 30.0),
            n(s0.0 + 26.0),
            n(s0.1),
            n(s0.0 + 26.0),
            n(s0.1 - 30.0)
        ),
        "#5a4028",
        2.4,
    );
    // basalt ground floor: irregular blocks with pale mortar, the cantina's arched doors
    s += &rect(x0, gf, b.w, 120.0, &mix(b.wall, l.sun, l.front));
    let mut joints = String::new();
    let mut y = gf;
    while y < yb - 4.0 {
        let hh = sc.rng.r(12.0, 18.0);
        let _ = write!(joints, "M{} {}H{}", n(x0), n(y + hh), n(x1));
        let mut x = x0 + sc.rng.r(0.0, 20.0);
        while x < x1 {
            let _ = write!(joints, "M{} {}v{}", n(x), n(y), n(hh));
            x += sc.rng.r(18.0, 34.0);
        }
        y += hh;
    }
    s += &line_a(&joints, "#c8bca6", 1.3, 0.55);
    let glow = sc.glow.clone();
    for (k, cx) in [x0 + 70.0, x0 + 190.0, x0 + 300.0, x0 + 410.0]
        .iter()
        .enumerate()
    {
        let (w, h) = if k == 1 { (56.0, 92.0) } else { (50.0, 76.0) };
        let arch = |w: f32, h: f32| {
            format!(
                "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
                n(cx - w / 2.0),
                n(yb),
                n(yb - h + w / 2.0),
                n(w / 2.0),
                n(w / 2.0),
                n(cx + w / 2.0),
                n(yb - h + w / 2.0),
                n(yb)
            )
        };
        s += &el(&arch(w + 12.0, h + 6.0), "#9a8e7e");
        s += &el(
            &arch(w, h),
            if k == 1 || k == 3 { &glow } else { "#3e2c20" },
        );
        if k == 1 || k == 3 {
            s += &line_a(
                &format!("M{} {}V{}", n(*cx), n(yb), n(yb - h)),
                "#6a4020",
                2.0,
                0.8,
            );
        } else {
            s += &dash(
                &format!(
                    "M{} {}H{}",
                    n(cx - w / 2.0),
                    n(yb - h * 0.45),
                    n(cx + w / 2.0)
                ),
                "#6a4a30",
                h * 0.9,
                3.0,
                6.0,
            );
        }
    }
    // painted boards on the upper floor, windows, balcony
    s += &rect(x0, yt, b.w, gf - yt, &mix(boards, l.sun, l.front));
    let mut bd = String::new();
    let mut x = x0 + 8.0;
    while x < x1 {
        let _ = write!(bd, "M{} {}V{}", n(x), n(yt), n(gf));
        x += 8.0;
    }
    s += &line_a(&bd, "#8a6a40", 1.0, 0.5);
    let bw = b.w / b.bays as f32;
    for i in 0..b.bays {
        let cx = x0 + (i as f32 + 0.5) * bw;
        if i == 2 {
            s += &rect(cx - 24.0, gf - 92.0, 48.0, 92.0, b.trim);
            s += &rect(cx - 19.0, gf - 87.0, 38.0, 87.0, &glow);
            s += &line(
                &format!("M{} {}V{}", n(cx), n(gf - 87.0), n(gf)),
                "#6a4020",
                2.0,
            );
        } else {
            lit_window(
                sc,
                &mut s,
                cx - 17.0,
                gf - 92.0,
                36.0,
                54.0,
                b.trim,
                b.shutter,
            );
        }
    }
    s += &rect(x0 - 14.0, gf - 4.0, b.w + 28.0, 10.0, "#7a5636");
    s += &rect(
        x0 - 14.0,
        gf + 6.0,
        b.w + 28.0,
        4.0,
        &mix("#7a5636", l.shade, 0.5),
    );
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 10.0), n(gf - 20.0), n(x1 + 10.0)),
        "#f2e8d4",
        30.0,
        3.0,
        7.0,
    );
    s += &rect(x0 - 14.0, gf - 40.0, b.w + 28.0, 6.0, "#f2e8d4");
    let mut posts = String::new();
    for i in 0..=b.bays {
        let _ = write!(
            posts,
            "M{} {}V{}",
            n(x0 - 10.0 + i as f32 * (b.w + 20.0) / b.bays as f32),
            n(gf - 40.0),
            n(yt + 4.0)
        );
    }
    s += &line(&posts, "#e8dcc4", 4.0);
    s += &rect(x0, yt, b.w, gf - yt, &sc.ao.clone());
    // pots of geraniums along the balcony
    for i in 0..7 {
        pot_plant(
            sc,
            &mut s,
            x0 + 20.0 + i as f32 * 73.0,
            gf - 40.0,
            1.3,
            if i % 2 == 0 { "#d0303c" } else { "#e8e0f0" },
        );
    }
    s += &roof(sc, &b);
    // lace-cut boards along the eaves
    let mut lace = format!("M{} {}", n(x0 - 7.0), n(yt + 3.0));
    let k = (b.w / 12.0) as usize;
    for _ in 0..k {
        let _ = write!(
            lace,
            "q{} 10 {} 0",
            n(b.w / k as f32 / 2.0 + 0.5),
            n(b.w / k as f32 + 1.0)
        );
    }
    s += &line(&lace, "#f6eedc", 3.0);
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 7.0), n(yt + 9.0), n(x1 + 7.0)),
        "#f6eedc",
        3.0,
        2.0,
        10.0,
    );
    // smoke from the kitchen chimney
    let (cx, cy) = (x0 + 90.0 + dx * 0.6, yt + dy * 0.6 - 60.0);
    note(
        b.y,
        Life::Smoke {
            x: cx + 2.0,
            y: cy - 40.0,
            k: 0.9,
        },
    );
    s += &rect(cx - 11.0, cy - 30.0, 22.0, 46.0, "#7a6e64");
    s += &rect(cx - 14.0, cy - 36.0, 28.0, 7.0, "#5a524a");
    for k in 0..5 {
        let c = (cx + 12.0 + k as f32 * 18.0, cy - 50.0 - k as f32 * 20.0);
        let pts = blob(
            &mut sc.rng,
            c,
            10.0 + k as f32 * 6.0,
            7.0 + k as f32 * 3.0,
            8,
            0.18,
        );
        s += &el_a(&smooth_d(&pts, true), "#f6efe2", 0.5 - k as f32 * 0.08);
    }
    sc.taken.push(b.foot());
    sc.put(b.y, s);
    // the cantina's barrels, a press and the cart in the yard
    barrels(sc, 300.0, 680.0, 3);
    let mut s = String::new();
    for k in 0..3 {
        upright_barrel(
            sc,
            &mut s,
            420.0 + k as f32 * 34.0,
            650.0 + (k % 2) as f32 * 6.0,
        );
    }
    sc.put(656.0, s);
    wine_press(sc, 560.0, 720.0);
    well(sc, 236.0, 740.0);
    let mut s = String::new();
    for (k, x) in [660.0, 690.0, 1110.0, 1140.0, 380.0].iter().enumerate() {
        grape_basket(&mut s, *x, 736.0 + (k % 2) as f32 * 8.0);
    }
    sc.put(744.0, s);
    cart(sc, 1060.0, 700.0);
    // the harvest feast: bunting from the balcony to the pergola and on to a pole by the track
    let mut s = line("M1180 760V610", "#5a4028", 5.0);
    s += &bunting(&mut sc.rng, (x0 - 10.0, gf - 40.0), (730.0, 650.0), 40.0);
    s += &bunting(&mut sc.rng, (1020.0, 650.0), (1180.0, 612.0), 26.0);
    sc.put(760.0, s);
}

/// A string of little triangular flags sagging between two points.
fn bunting(rng: &mut Rng, a: P, b: P, sag: f32) -> String {
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + sag * 2.0);
    let mut s = line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(a.0),
            n(a.1),
            n(mid.0),
            n(mid.1),
            n(b.0),
            n(b.1)
        ),
        "#4a3a2a",
        1.2,
    );
    let colors = [
        "#c8322e", "#f2c84a", "#2f7a5a", "#f6f0e4", "#3a6aa8", "#e07a2a",
    ];
    let mut flags = vec![String::new(); colors.len()];
    let k = (dist(a, b) / 18.0) as usize;
    for i in 1..k {
        let t = i as f32 / k as f32;
        let u = 1.0 - t;
        let p = (
            u * u * a.0 + 2.0 * u * t * mid.0 + t * t * b.0,
            u * u * a.1 + 2.0 * u * t * mid.1 + t * t * b.1,
        );
        let _ = write!(
            flags[rng.i(colors.len())],
            "M{} {}h12l-6 13Z",
            n(p.0 - 6.0),
            n(p.1)
        );
    }
    for (k, f) in flags.iter().enumerate() {
        s += &el(f, colors[k]);
    }
    s
}

/// An oak barrel standing on end.
fn upright_barrel(sc: &mut Scene, s: &mut String, x: f32, y: f32) {
    let id = sc.sym("barrel_up", |_| {
        let mut s = el("M-14 0Q-19 -22 -14 -44H14Q19 -22 14 0Z", "#8a5a34");
        s += &el("M2 0Q7 -22 2 -44H14Q19 -22 14 0Z", "#a8784a");
        s += &line("M-16 -8H16M-17 -36H17", "#3a3430", 2.2);
        s += &ell((0.0, -44.0), 14.0, 5.0, "#9a6a40");
        s += &ell((0.0, -44.0), 10.0, 3.2, "#7a5232");
        s
    });
    *s += &use_at(&id, x, y);
}

/// Wicker basket heaped with dark grapes.
fn grape_basket(s: &mut String, x: f32, y: f32) {
    *s += &el(
        &format!("M{} {}h28l-4 16h-20Z", n(x - 14.0), n(y - 16.0)),
        "#b48a4a",
    );
    *s += &dash(
        &format!("M{} {}h24", n(x - 12.0), n(y - 8.0)),
        "#8a6430",
        14.0,
        1.2,
        3.0,
    );
    *s += &line(
        &format!(
            "M{} {}h0m6 -3h0m6 1h0m6 2h0m-15 -7h0m7 -1h0m6 1h0",
            n(x - 9.0),
            n(y - 18.0)
        ),
        "#4a2050",
        7.0,
    );
    *s += &line_a(
        &format!("M{} {}h0m8 -4h0", n(x - 7.0), n(y - 21.0)),
        "#9a6aa0",
        2.4,
        0.9,
    );
}

/// A wooden wine press: a slatted cage on its trough, the great screw and the bar to turn it.
fn wine_press(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 20.0, y - 4.0), 52.0, 12.0);
    let wood = "#7a5236";
    let mut s = el(
        &fine_d(&[
            (x - 46.0, y),
            (x + 46.0, y),
            (x + 52.0, y - 16.0),
            (x - 40.0, y - 16.0),
        ]),
        "#5e3e26",
    );
    s += &ell((x + 4.0, y - 18.0), 46.0, 12.0, "#6a4a2e");
    s += &ell((x + 4.0, y - 19.0), 38.0, 9.0, "#4a1e3e");
    s += &rect(x - 26.0, y - 66.0, 60.0, 46.0, "#a07a4e");
    s += &dash(
        &format!("M{} {}H{}", n(x - 26.0), n(y - 43.0), n(x + 34.0)),
        "#5a3a22",
        46.0,
        2.0,
        6.0,
    );
    s += &rect(x - 30.0, y - 70.0, 68.0, 6.0, wood);
    s += &line(
        &format!("M{} {}V{}", n(x + 4.0), n(y - 70.0), n(y - 116.0)),
        "#4a3424",
        7.0,
    );
    s += &dash(
        &format!("M{} {}V{}", n(x + 4.0), n(y - 72.0), n(y - 114.0)),
        "#a08060",
        7.0,
        2.0,
        4.0,
    );
    s += &line(&format!("M{} {}h100", n(x - 46.0), n(y - 92.0)), wood, 6.0);
    s += &line(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(x - 40.0),
            n(y),
            n(y - 120.0),
            n(x + 48.0),
            n(y),
            n(y - 120.0)
        ),
        "#5a3a22",
        6.0,
    );
    s += &rect(x - 46.0, y - 126.0, 100.0, 10.0, wood);
    grape_basket(&mut s, x - 64.0, y + 4.0);
    grape_basket(&mut s, x + 66.0, y + 6.0);
    sc.taken.push([x - 70.0, y - 20.0, x + 70.0, y + 6.0]);
    sc.put(y, s);
}

/// A settlers' cart resting on its shaft, loaded with a barrel and baskets of grapes.
fn cart(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 30.0, y - 4.0), 90.0, 16.0);
    let wood = "#8a6440";
    let mut s = line(
        &format!(
            "M{} {}L{} {}",
            n(x - 50.0),
            n(y - 40.0),
            n(x - 150.0),
            n(y - 4.0)
        ),
        "#6a4a2e",
        6.0,
    );
    box3(
        &mut s,
        x - 60.0,
        y - 34.0,
        130.0,
        22.0,
        (16.0, -30.0),
        wood,
        &dk(wood, 0.2),
        &lt(wood, 0.2),
    );
    s += &dash(
        &format!("M{} {}h130", n(x - 60.0), n(y - 45.0)),
        "#5a3e26",
        22.0,
        2.0,
        14.0,
    );
    upright_barrel(sc, &mut s, x + 10.0, y - 50.0);
    grape_basket(&mut s, x - 30.0, y - 40.0);
    grape_basket(&mut s, x + 46.0, y - 44.0);
    // a big spoked wheel at the near side
    let (wx, wy, r) = (x + 6.0, y - 30.0, 30.0);
    let mut spokes = String::new();
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let _ = write!(
            spokes,
            "M{} {}l{} {}",
            n(wx),
            n(wy),
            n(a.cos() * r),
            n(a.sin() * r)
        );
    }
    s += &line(&spokes, "#5a3e26", 3.0);
    s += &format!(
        r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#4a3220" stroke-width="6"/>"##,
        n(wx),
        n(wy),
        n(r)
    );
    s += &circ((wx, wy), 6.0, "#3a2818");
    sc.taken.push([x - 150.0, y - 20.0, x + 90.0, y + 4.0]);
    sc.put(y, s);
}

/// The pergola of vines beside the house: posts and beams under a roof of leaves, bunches of
/// grapes hanging from it, the long table laid in its shade.
fn pergola(sc: &mut Scene, x0: f32, y0: f32, w: f32, d: f32) {
    let ht = 120.0;
    let (dx, dy) = (d * 0.18, -d * 0.6);
    let post = "#6a4a30";
    sc.soft += &ell_a(
        (x0 + w * 0.55 + dx * 0.5, y0 + dy * 0.5),
        w * 0.62,
        -dy * 0.7,
        sc.light.shade,
        0.22,
    );
    // the back posts
    let mut back = String::new();
    for k in 0..4 {
        let px = x0 + dx + w * k as f32 / 3.0;
        let _ = write!(back, "M{} {}v{}", n(px), n(y0 + dy), n(-ht));
    }
    sc.put(y0 + dy, line(&back, &dk(post, 0.2), 5.0));
    long_table(sc, x0 + w * 0.5 + dx * 0.5, y0 + dy * 0.45, w * 0.8);
    // front posts, beams and the canopy of leaves with hanging bunches
    let mut s = String::new();
    let mut fr = String::new();
    for k in 0..4 {
        let px = x0 + w * k as f32 / 3.0;
        let _ = write!(fr, "M{} {}v{}", n(px), n(y0), n(-ht));
    }
    s += &line(&fr, post, 6.0);
    let c = [
        (x0 - 10.0, y0 - ht),
        (x0 + w + 10.0, y0 - ht),
        (x0 + w + 10.0 + dx, y0 - ht + dy),
        (x0 - 10.0 + dx, y0 - ht + dy),
    ];
    s += &line_a(&quad_lines(c, 8, 4), "#5a3e26", 3.0, 0.9);
    let mut leaf = [String::new(), String::new(), String::new()];
    for i in 0..110 {
        let (u, v) = (sc.rng.f(), sc.rng.f());
        if i % 6 == 0 && v > 0.3 {
            continue;
        }
        let p = (lerp(c[0], c[1], u).0 + dx * v, c[0].1 + dy * v);
        let r = sc.rng.r(10.0, 17.0);
        for (k, (ox, oy, kr)) in [(0.0, 0.0, 1.0), (-0.2, -0.2, 0.66), (-0.35, -0.3, 0.36)]
            .iter()
            .enumerate()
        {
            leaf[k] += &smooth_d(
                &blob(
                    &mut sc.rng,
                    (p.0 + ox * r, p.1 + oy * r),
                    r * kr,
                    r * kr * 0.55,
                    6,
                    0.25,
                ),
                true,
            );
        }
    }
    for (k, col) in ["#3e5a26", "#5e7e34", "#9ab85a"].iter().enumerate() {
        s += &el(&leaf[k], col);
    }
    let mut bunches = String::new();
    let mut shine = String::new();
    for k in 0..9 {
        let bx = x0 + 14.0 + k as f32 * (w - 28.0) / 8.0 + sc.rng.r(-6.0, 6.0);
        let by = y0 - ht + sc.rng.r(2.0, 8.0);
        let _ = write!(bunches, "M{} {}l-6 4 12 0-10 6 8 0-5 6", n(bx), n(by));
        let _ = write!(shine, "M{} {}h0", n(bx - 3.0), n(by + 5.0));
    }
    s += &line(&bunches, "#4a1e4e", 6.0);
    s += &line_a(&shine, "#b88ac0", 2.4, 0.9);
    // lanterns already lit for the evening
    for k in [0.2, 0.8] {
        let (lx, ly) = (x0 + w * k, y0 - ht + 30.0);
        s += &halo(sc, (lx, ly), 30.0, 0.7);
        s += &line(&format!("M{} {}v-26", n(lx), n(ly - 6.0)), "#2a2622", 1.2);
        s += &el(
            &fine_d(&[
                (lx - 6.0, ly - 8.0),
                (lx + 6.0, ly - 8.0),
                (lx + 4.0, ly + 7.0),
                (lx - 4.0, ly + 7.0),
            ]),
            "#ffd98a",
        );
    }
    sc.taken.push([x0 - 10.0, y0 + dy, x0 + w + 10.0 + dx, y0]);
    sc.put(y0, s);
}

/// The long table under the pergola: a white cloth, wine, glasses, bread and grapes, benches
/// on both sides.
fn long_table(sc: &mut Scene, x: f32, y: f32, w: f32) {
    let mut s = String::new();
    let wood = "#7a5236";
    s += &rect(x - w / 2.0 + 10.0, y - 58.0, w - 20.0, 6.0, &lt(wood, 0.1));
    s += &el(
        &fine_d(&[
            (x - w / 2.0, y - 26.0),
            (x + w / 2.0, y - 26.0),
            (x + w / 2.0 - 8.0, y - 46.0),
            (x - w / 2.0 + 8.0, y - 46.0),
        ]),
        "#f6f0e2",
    );
    s += &rect(x - w / 2.0, y - 26.0, w, 9.0, "#e6dcc8");
    s += &dash(
        &format!("M{} {}h{}", n(x - w / 2.0), n(y - 21.5), n(w)),
        "#c84a3a",
        9.0,
        4.0,
        4.0,
    );
    s += &line(
        &format!(
            "M{} {}v14M{} {}v14",
            n(x - w / 2.0 + 8.0),
            n(y - 17.0),
            n(x + w / 2.0 - 8.0),
            n(y - 17.0)
        ),
        "#4a3020",
        4.0,
    );
    s += &rect(x - w / 2.0 + 10.0, y - 6.0, w - 20.0, 6.0, wood);
    let mut bottles = String::new();
    let mut glasses = String::new();
    let k = (w / 40.0) as usize;
    for i in 0..k {
        let bx = x - w / 2.0 + 24.0 + i as f32 * (w - 48.0) / (k - 1) as f32;
        if i % 2 == 0 {
            let _ = write!(
                bottles,
                "M{} {}v-14l3 -4v-6h2v6l3 4v14Z",
                n(bx - 4.0),
                n(y - 32.0)
            );
        } else {
            s += &ell((bx, y - 36.0), 10.0, 4.0, "#c89858");
            s += &line(
                &format!("M{} {}h0m5 -2h0m4 3h0", n(bx - 5.0), n(y - 38.0)),
                "#4a1e4e",
                5.0,
            );
        }
        let _ = write!(glasses, "M{} {}h6v-8h-6Z", n(bx + 10.0), n(y - 31.0));
    }
    s += &el(&bottles, "#2e4a2a");
    s += &el(&glasses, "#8a2a3a");
    s += &ell((x - 30.0, y - 38.0), 16.0, 6.0, "#d8a45a");
    s += &line_a(
        &format!("M{} {}l6 -4m4 4l6 -4", n(x - 40.0), n(y - 36.0)),
        "#a06a30",
        1.4,
        0.8,
    );
    sc.put(y, s);
}

/// A small white chapel with a little bell tower on its knoll, cypresses beside it.
fn chapel(sc: &mut Scene, x: f32, y: f32) {
    let knoll = blob(&mut sc.rng, (x + 20.0, y - 20.0), 230.0, 110.0, 10, 0.1);
    sc.ground += &el(&smooth_d(&knoll, true), "#9aac5a");
    sc.ground += &el_a(
        &smooth_d(
            &blob(&mut sc.rng, (x - 20.0, y - 40.0), 150.0, 60.0, 9, 0.15),
            true,
        ),
        "#b4c06a",
        0.6,
    );
    let b = House {
        x: x - 70.0,
        y,
        w: 140.0,
        h: 120.0,
        d: 200.0,
        wall: "#f2ebdc",
        trim: "#f8f2e6",
        roof: Roof::Gable(40.0),
        tile: "#a05a3a",
        floors: 1,
        bays: 1,
        shutter: "",
    };
    let mut s = house(sc, &b);
    s += &el(
        &format!("M{} {}v-44a14 14 0 0 1 28 0v44Z", n(x - 14.0), n(y)),
        "#6a4a30",
    );
    s += &circ((x, y - 88.0), 10.0, "#3e4a5a");
    s += &line(
        &format!(
            "M{} {}v-26M{} {}h14",
            n(x),
            n(y - 126.0),
            n(x - 7.0),
            n(y - 144.0)
        ),
        "#5a4a3a",
        2.6,
    );
    // the bell tower: a white shaft, the open belfry, a pyramid roof
    let (tx, tw) = (x + 86.0, 36.0);
    let mut t = String::new();
    box3(
        &mut t,
        tx,
        y + 4.0,
        tw,
        170.0,
        (10.0, -16.0),
        "#ece4d4",
        "#d8d0c0",
        "#f6f0e4",
    );
    t += &el(
        &format!("M{} {}v-26a9 9 0 0 1 18 0v26Z", n(tx + 9.0), n(y - 126.0)),
        "#3a3028",
    );
    t += &circ((tx + 18.0, y - 140.0), 5.0, "#c9a24a");
    t += &el(
        &fine_d(&[
            (tx - 4.0, y - 166.0),
            (tx + tw / 2.0 + 5.0, y - 210.0),
            (tx + tw + 14.0, y - 170.0),
            (tx + tw + 4.0, y - 166.0),
        ]),
        "#8a4a32",
    );
    t += &line(
        &format!(
            "M{} {}v-18M{} {}h10",
            n(tx + tw / 2.0 + 5.0),
            n(y - 210.0),
            n(tx + tw / 2.0),
            n(y - 222.0)
        ),
        "#5a4a3a",
        2.0,
    );
    s += &t;
    sc.taken.push([x - 80.0, y - 130.0, x + 140.0, y + 6.0]);
    sc.keep.push(([x - 80.0, y - 230.0, x + 140.0, y], y));
    sc.put(y, s);
    for (cx, cy) in [
        (x - 110.0, y + 10.0),
        (x - 140.0, y - 30.0),
        (x + 170.0, y + 20.0),
        (x + 200.0, y - 20.0),
    ] {
        if sc.fits(
            [cx - 12.0, cy - 110.0, cx + 12.0, cy],
            [cx - 4.0, cy - 4.0, cx + 4.0, cy],
            0.0,
        ) {
            cypress(sc, cx, cy, 104.0);
            sc.taken.push([cx - 6.0, cy - 6.0, cx + 6.0, cy]);
        }
    }
}

/// The farms on the hills: each a stone house and a board barn about a yard of beaten earth,
/// a kitchen garden, fruit trees in rows; hay cocks and cattle in the meadows.
fn vine_farms(sc: &mut Scene) {
    // the stone bridge that carries the road over the creek: its two parapets
    let s = sc.track.s_at((792.0, 1108.0));
    for side in [-1.0, 1.0] {
        let o = side * (HW + 15.0);
        let pts: Vec<P> = (-3..=3)
            .map(|k| sc.track.map(s + k as f32 * 15.0, o))
            .collect();
        sc.wall(&pts, 9.0, "#9a9284");
    }
    let [_, _, h3, h4, _] = VINE_HILLS;
    for (h, flip) in [(h3, false), (h4, true)] {
        let (cx, cy) = h.summit();
        let cy = cy + 40.0;
        let side = if flip { -1.0 } else { 1.0 };
        // the yard and the kitchen garden
        let yard = blob(
            &mut sc.rng,
            (cx + side * 20.0, cy + 6.0),
            150.0,
            46.0,
            10,
            0.1,
        );
        sc.ground += &el(&smooth_d(&yard, true), "#c0794c");
        sc.ground += &el_a(
            &smooth_d(
                &blob(
                    &mut sc.rng,
                    (cx + side * 10.0, cy + 2.0),
                    100.0,
                    26.0,
                    9,
                    0.14,
                ),
                true,
            ),
            "#d49a6a",
            0.6,
        );
        let gx = cx - side * 150.0;
        sc.ground += &rect(gx - 44.0, cy - 30.0, 88.0, 50.0, "#7a5a36");
        sc.ground += &dash(
            &format!(
                "M{} {}h80M{} {}h80M{} {}h80",
                n(gx - 40.0),
                n(cy - 20.0),
                n(gx - 40.0),
                n(cy - 5.0),
                n(gx - 40.0),
                n(cy + 10.0)
            ),
            "#6f9a3c",
            7.0,
            5.0,
            4.0,
        );
        sc.ground += &line_a(
            &format!("M{} {}h88v50h-88Z", n(gx - 44.0), n(cy - 30.0)),
            "#d9ccae",
            2.4,
            0.9,
        );
        // the house, the barn beside it
        let hx = cx - side * 70.0 - 58.0;
        let b = House {
            x: hx,
            y: cy - 6.0,
            w: 116.0,
            h: 98.0,
            d: 120.0,
            wall: "#cdbf9f",
            trim: "#f2e8d4",
            roof: Roof::Gable(34.0),
            tile: "#a05a3a",
            floors: 2,
            bays: 3,
            shutter: "#4f7044",
        };
        let s = house(sc, &b);
        sc.taken.push(b.foot());
        sc.put(b.y, s);
        let bx = cx + side * 70.0 - 48.0;
        let barn = House {
            x: bx,
            y: cy - 16.0,
            w: 96.0,
            h: 62.0,
            d: 130.0,
            wall: "#a8794a",
            trim: "#d8c49a",
            roof: Roof::Gable(40.0),
            tile: "#8a4a32",
            floors: 1,
            bays: 1,
            shutter: "",
        };
        let mut s = house(sc, &barn);
        let mut boards = String::new();
        let mut x = bx + 8.0;
        while x < bx + 96.0 {
            let _ = write!(boards, "M{} {}v-52", n(x), n(barn.y - 6.0));
            x += 8.0;
        }
        s += &line_a(&boards, "#6a4428", 1.0, 0.5);
        s += &rect(bx + 28.0, barn.y - 46.0, 40.0, 46.0, "#4a3020");
        s += &line_a(
            &format!(
                "M{} {}v-46M{} {}l40 -46M{} {}l-40 -46",
                n(bx + 48.0),
                n(barn.y),
                n(bx + 28.0),
                n(barn.y),
                n(bx + 68.0),
                n(barn.y)
            ),
            "#8a6440",
            1.4,
            0.8,
        );
        sc.taken.push(barn.foot());
        sc.put(barn.y, s);
        well(sc, cx + side * 4.0, cy + 30.0);
        // fruit trees in rows behind the garden
        for i in 0..6 {
            let (x, y) = (
                cx + side * (176.0 + (i % 3) as f32 * 42.0),
                cy - 4.0 + (i / 3) as f32 * 40.0,
            );
            small_tree(
                sc,
                x,
                y,
                24.0,
                ["#3f5a2a", "#5e7e38", "#9ab85a"],
                if i % 2 == 0 { "#e8903a" } else { "#c8322e" },
            );
            sc.taken.push([x - 8.0, y - 6.0, x + 8.0, y]);
        }
    }
    // hay cocks in the meadow by the creek, the cattle at pasture
    for (x, y) in [
        (960.0, 1180.0),
        (1024.0, 1206.0),
        (1088.0, 1176.0),
        (1010.0, 1150.0),
        (1150.0, 1214.0),
        (660.0, 880.0),
        (724.0, 902.0),
    ] {
        hay_cock(sc, x, y);
    }
    let mut s = String::new();
    for (i, (x, y)) in [
        (1120.0, 1040.0),
        (1186.0, 1066.0),
        (1078.0, 1092.0),
        (1236.0, 1024.0),
        (1456.0, 536.0),
        (1512.0, 574.0),
        (1466.0, 626.0),
        (1548.0, 520.0),
        (770.0, 1330.0),
        (730.0, 1380.0),
    ]
    .iter()
    .enumerate()
    {
        cow(
            &mut s,
            *x,
            *y,
            i % 2 == 0,
            ["#8a5a3a", "#f0e8d8", "#5a4030"][i % 3],
        );
    }
    sc.put(960.0, s);
}

/// A cock of hay built round its pole.
fn hay_cock(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 12.0, y - 2.0), 24.0, 7.0);
    let mut s = el(
        &format!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}Q{} {} {} {}Z",
            n(x - 19.0),
            n(y),
            n(x - 20.0),
            n(y - 18.0),
            n(x - 4.0),
            n(y - 34.0),
            n(x),
            n(y - 38.0),
            n(x + 4.0),
            n(y - 34.0),
            n(x + 20.0),
            n(y - 18.0),
            n(x + 19.0),
            n(y)
        ),
        "#d9b65a",
    );
    s += &el_a(
        &format!(
            "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Z",
            n(x + 2.0),
            n(y - 36.0),
            n(x + 20.0),
            n(y - 18.0),
            n(x + 19.0),
            n(y),
            n(x + 6.0),
            n(y),
            n(x + 9.0),
            n(y - 16.0),
            n(x + 2.0),
            n(y - 36.0)
        ),
        "#8a6a2a",
        0.4,
    );
    s += &line_a(
        &format!(
            "M{} {}q-6 12 -5 26M{} {}q-2 12 -1 24M{} {}q5 10 6 22",
            n(x - 6.0),
            n(y - 28.0),
            n(x - 1.0),
            n(y - 30.0),
            n(x + 5.0),
            n(y - 26.0)
        ),
        "#f4dc8a",
        1.3,
        0.7,
    );
    s += &line(&format!("M{} {}v-9", n(x), n(y - 36.0)), "#5a4028", 2.0);
    sc.taken.push([x - 20.0, y - 10.0, x + 20.0, y]);
    sc.put(y, s);
}

/// A cow grazing, seen from the side.
fn cow(s: &mut String, x: f32, y: f32, left: bool, coat: &str) {
    let k = if left { -1.0 } else { 1.0 };
    *s += &ell_a((x + 5.0, y), 15.0, 3.6, "#4a3048", 0.25);
    *s += &line(
        &format!(
            "M{} {}v-9M{} {}v-9M{} {}v-9M{} {}v-9",
            n(x - 9.0),
            n(y),
            n(x - 5.0),
            n(y),
            n(x + 6.0),
            n(y),
            n(x + 10.0),
            n(y)
        ),
        &dk(coat, 0.3),
        2.4,
    );
    *s += &ell((x, y - 13.0), 13.0, 7.0, coat);
    *s += &ell((x + k * 14.0, y - 9.0), 5.5, 4.2, coat);
    *s += &ell_a((x - k * 3.0, y - 15.0), 6.0, 3.0, &lt(coat, 0.35), 0.8);
    *s += &ell_a((x + k * 4.0, y - 11.0), 4.0, 2.6, &dk(coat, 0.35), 0.7);
    *s += &line(
        &format!("M{} {}l{} 6", n(x - k * 12.0), n(y - 15.0), n(-k * 2.5)),
        &dk(coat, 0.3),
        1.4,
    );
}

/// Araucarias in stands on the heights and by the water, willows along the creek, cypresses
/// at the gates.
fn vine_trees(sc: &mut Scene) {
    for (x, y, h) in [
        (96.0, 330.0, 300.0),
        (190.0, 290.0, 260.0),
        (30.0, 420.0, 250.0),
        (880.0, 300.0, 290.0),
        (980.0, 340.0, 250.0),
        (1880.0, 660.0, 280.0),
        (1820.0, 720.0, 250.0),
        (1900.0, 770.0, 230.0),
        (1210.0, 1416.0, 290.0),
        (1300.0, 1436.0, 260.0),
        (1390.0, 1404.0, 300.0),
        (1470.0, 1438.0, 250.0),
        (60.0, 1430.0, 280.0),
        (150.0, 1440.0, 240.0),
        (96.0, 1000.0, 250.0),
        (1820.0, 1330.0, 260.0),
    ] {
        araucaria(sc, x, y, h);
        sc.taken.push([x - 30.0, y - 10.0, x + 30.0, y + 4.0]);
    }
    // willows and alders along the creek
    let bank = curve(&VINE_CREEK, 6);
    for (i, p) in bank.iter().enumerate().skip(3).step_by(4) {
        let side = if i % 8 < 4 { -1.0 } else { 1.0 };
        let (x, y) = (
            p.0 + side * sc.rng.r(24.0, 34.0),
            p.1 + sc.rng.r(-6.0, 10.0),
        );
        let s = sc.rng.r(22.0, 30.0);
        if sc.fits(
            [x - s, y - s * 2.0, x + s, y],
            [x - 8.0, y - 6.0, x + 8.0, y],
            0.0,
        ) {
            small_tree(sc, x, y, s, ["#4a6a34", "#6f9048", "#a8c070"], "");
            sc.taken.push([x - 8.0, y - 6.0, x + 8.0, y]);
        }
    }
    // cypresses at the gates of the farms and where the tracks leave the road
    for (x, y) in [
        (1352.0, 800.0),
        (566.0, 1238.0),
        (1338.0, 436.0),
        (1540.0, 1000.0),
        (1760.0, 1010.0),
        (190.0, 1196.0),
        (420.0, 1204.0),
    ] {
        if sc.fits(
            [x - 12.0, y - 104.0, x + 12.0, y],
            [x - 5.0, y - 5.0, x + 5.0, y],
            0.0,
        ) {
            cypress(sc, x, y, 96.0);
            sc.taken.push([x - 8.0, y - 6.0, x + 8.0, y]);
        }
    }
}

/// Araucaria (Paraná pine): a tall bare trunk crowned by upturned branches that end in dark
/// tufts, the crown flat-topped like a candelabrum. A few are drawn once and reused.
fn araucaria(sc: &mut Scene, x: f32, y: f32, h: f32) {
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * h * 0.7, y + shy * h * 0.7), h * 0.3, h * 0.06);
    let v = sc.rng.i(3);
    let side = sc.light.side;
    let id = sc.sym(&format!("arau{v}"), |sc| {
        let h = 300.0;
        let mut s = el("M-5 0L-2.5 -270H2.5L5 0Z", "#6a5446");
        s += &line_a(&format!("M{} -4V-260", n(-2.0 * side)), "#b09078", 1.8, 0.7);
        let mut arms = String::new();
        let mut tufts = [String::new(), String::new(), String::new()];
        let mut tuft = |rng: &mut Rng, c: P, r: f32| {
            tufts[0] += &smooth_d(&blob(rng, c, r, r * 0.46, 8, 0.15), true);
            tufts[1] += &smooth_d(
                &blob(
                    rng,
                    (c.0 + side * r * 0.12, c.1 - r * 0.12),
                    r * 0.78,
                    r * 0.26,
                    7,
                    0.18,
                ),
                true,
            );
            tufts[2] += &smooth_d(
                &blob(
                    rng,
                    (c.0 + side * r * 0.32, c.1 - r * 0.2),
                    r * 0.4,
                    r * 0.14,
                    6,
                    0.2,
                ),
                true,
            );
        };
        // the lower tier: shorter branches bending out
        let k = 5 + v;
        for i in 0..k {
            let t = i as f32 / (k - 1) as f32 - 0.5;
            let by = -h * 0.66 + sc.rng.r(-8.0, 8.0);
            let end = (t * 2.0 * 48.0, by - 22.0 + t.abs() * 10.0);
            let _ = write!(
                arms,
                "M0 {}Q{} {} {} {}",
                ni(by + 12.0),
                ni(end.0 * 0.5),
                ni(by),
                ni(end.0),
                ni(end.1)
            );
            tuft(&mut sc.rng, end, 24.0);
        }
        // the crown: long branches curving up to a flat top
        let k = 7 + v;
        for i in 0..k {
            let t = i as f32 / (k - 1) as f32 - 0.5;
            let base = -h * 0.8 + t.abs() * 20.0;
            let end = (
                t * 2.0 * 74.0 + sc.rng.r(-6.0, 6.0),
                -h * 0.95 + t.abs() * 22.0 + sc.rng.r(-5.0, 5.0),
            );
            let _ = write!(
                arms,
                "M0 {}Q{} {} {} {}",
                ni(base),
                ni(end.0 * 0.7),
                ni(base + 4.0),
                ni(end.0),
                ni(end.1)
            );
            tuft(&mut sc.rng, end, 34.0);
            if t.abs() < 0.3 {
                tuft(&mut sc.rng, (end.0 * 0.6, end.1 + 14.0), 30.0);
            }
        }
        tuft(&mut sc.rng, (0.0, -h * 0.99), 34.0);
        s += &line(&arms, "#5a4436", 3.2);
        for (k, col) in ["#243a22", "#3d5a2e", "#6c8a44"].iter().enumerate() {
            s += &el(&tufts[k], col);
        }
        s
    });
    sc.put(y, use_scaled(&id, x, y, h / 300.0));
    note(
        y,
        Life::Sway {
            b: [x - h * 0.42, y - h * 1.1, x + h * 0.42, y],
            k: 0.9,
        },
    );
}

/// The golden light of the late afternoon, from the left.
fn vine_light(sc: &mut Scene) {
    let sun = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#ffd890", 0.4),
            (0.5, "#ffc070", 0.16),
            (1.0, "#ffc070", 0.0),
        ],
    );
    sc.air += &ell((60.0, 380.0), 1100.0, 820.0, &sun);
}

/// A stone well with its wooden roof, winch and bucket.
fn well(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 26.0, y - 4.0), 44.0, 10.0);
    let mut s = ell((x, y - 4.0), 30.0, 10.0, "#6e655c");
    s += &rect(x - 30.0, y - 34.0, 60.0, 30.0, "#8a8076");
    s += &line_a(
        &format!(
            "M{} {}h60M{} {}h60",
            n(x - 30.0),
            n(y - 24.0),
            n(x - 30.0),
            n(y - 14.0)
        ),
        "#c8bca6",
        1.2,
        0.6,
    );
    s += &ell((x, y - 34.0), 30.0, 10.0, "#a39888");
    s += &ell((x, y - 34.0), 23.0, 7.0, "#2a2826");
    s += &line(
        &format!(
            "M{} {}V{}M{} {}V{}M{} {}H{}",
            n(x - 26.0),
            n(y - 34.0),
            n(y - 92.0),
            n(x + 26.0),
            n(y - 34.0),
            n(y - 92.0),
            n(x - 30.0),
            n(y - 72.0),
            n(x + 30.0)
        ),
        "#5a4028",
        4.0,
    );
    s += &el(
        &fine_d(&[
            (x - 40.0, y - 88.0),
            (x + 40.0, y - 88.0),
            (x + 26.0, y - 112.0),
            (x - 26.0, y - 112.0),
        ]),
        "#a05a3a",
    );
    s += &line(&format!("M{} {}v18", n(x), n(y - 72.0)), "#3a2e24", 1.2);
    s += &rect(x - 6.0, y - 54.0, 12.0, 10.0, "#7a5236");
    sc.taken.push([x - 32.0, y - 14.0, x + 32.0, y]);
    sc.put(y, s);
}

// ───────────────────────── region 3: Rio de Janeiro ─────────────────────────

fn rio() -> String {
    let light = Light {
        shadow: (0.7, -0.12),
        shade: "#4a2848",
        shade_a: 0.26,
        sun: "#ffb27a",
        front: 0.2,
        side: -1.0,
        lamps: 0.55,
    };
    let mut sc = Scene::new(3, light, "#d6c2ae");
    sc.lanes = false;
    sc.roof_life = 0.3;
    let shore = rio_bay(&sc);
    let lawn = rio_lawn(&sc);
    rio_ground(&mut sc, &shore);
    rio_parks(&mut sc, &lawn);
    let square = rio_square(&mut sc);
    calcada(&mut sc, &square);
    ballroom(&mut sc);
    rio_plaza(&mut sc);
    rio_town(&mut sc);
    rio_garden(&mut sc, &lawn);
    rio_tram(&mut sc);
    rio_shore(&mut sc, &shore);
    rio_light(&mut sc);
    sc.finish()
}

/// The lawn of the public garden: between the plaza, the street to the east, the street of
/// the tram, and the curve of the avenue.
fn rio_lawn(sc: &Scene) -> Vec<P> {
    let (x0, x1, y0, y1) = (1100.0, 1740.0, 1002.0, 1284.0);
    let mut edge = Vec::new();
    let mut s = 0.0;
    while s < sc.track.len {
        let q = sc.track.map(s, 84.0);
        if q.0 > x0 && q.0 < x1 && q.1 > y0 && q.1 < y1 {
            edge.push(q);
        }
        s += 30.0;
    }
    let mut p = vec![(x0, y0), (x1, y0), (x1, y1)];
    if let (Some(a), Some(b)) = (edge.first().copied(), edge.last().copied()) {
        p.push((a.0, y1));
        p.extend(edge);
        p.push((x0, b.1));
    }
    p
}

/// From the middle of the avenue to the water's edge.
const RIO_BEACH: f32 = 124.0;

/// The shore of the bay: along the front of the old town, then following the avenue, the
/// width of the beach away from it, all the way out of the picture.
fn rio_bay(sc: &Scene) -> Vec<P> {
    let mut shore = vec![(-20.0, 990.0), (180.0, 1000.0), (320.0, 1016.0)];
    let mut s = sc.track.s_at(sc.stops[2]) - 10.0;
    while s > -160.0 {
        let q = sc.track.map(s, -RIO_BEACH);
        // inside the bend of the avenue its offset folds over itself
        if sc.track.dist(q) > RIO_BEACH - 4.0 {
            shore.push(q);
        }
        s -= 40.0;
    }
    for _ in 0..3 {
        let old = shore.clone();
        for i in 4..shore.len() - 1 {
            shore[i] = (
                (old[i - 1].0 + 2.0 * old[i].0 + old[i + 1].0) / 4.0,
                (old[i - 1].1 + 2.0 * old[i].1 + old[i + 1].1) / 4.0,
            );
        }
    }
    shore
}

/// The town's pavements, the green mountains above, and the bay with the Sugarloaf, the Urca
/// hill and the cable car, and the beach along the avenue.
fn rio_ground(sc: &mut Scene, shore: &[P]) {
    let tones = ["#dcc8b2", "#ccb6a2", "#e2d0bc", "#c8b09c"];
    for i in 0..16 {
        let c = (sc.rng.r(-50.0, W + 50.0), sc.rng.r(-50.0, H + 50.0));
        let (rx, ry) = (sc.rng.r(120.0, 260.0), sc.rng.r(60.0, 130.0));
        sc.patch(c, rx, ry, tones[i % tones.len()], 0.5);
    }
    sc.flagstones(4.0, H, 22.0, 40.0, "#a89282", 0.17);
    // the forested mountains behind the town, Corcovado's peak on the left
    let far = [
        (-40.0, -60.0),
        (1960.0, -60.0),
        (1960.0, 170.0),
        (1740.0, 226.0),
        (1500.0, 180.0),
        (1240.0, 236.0),
        (1000.0, 184.0),
        (840.0, 150.0),
        (760.0, 200.0),
        (560.0, 150.0),
        (380.0, 226.0),
        (160.0, 250.0),
        (-40.0, 280.0),
    ];
    sc.ground += &el(&smooth_d(&far, true), "#7b9660");
    let hills = [
        (-40.0, -60.0),
        (1960.0, -60.0),
        (1960.0, 110.0),
        (1700.0, 170.0),
        (1480.0, 120.0),
        (1200.0, 180.0),
        (980.0, 120.0),
        (820.0, 90.0),
        (700.0, 20.0),
        (640.0, 0.0),
        (560.0, 84.0),
        (380.0, 160.0),
        (160.0, 196.0),
        (-40.0, 226.0),
    ];
    let hg = sc.lin(
        (0.0, 0.0),
        (0.0, 230.0),
        &[(0.0, "#46584e", 1.0), (1.0, "#5c784e", 1.0)],
    );
    sc.ground += &el(&smooth_d(&hills, true), &hg);
    sc.ground += &line_a(
        "M560 84C600 50 630 12 650 0C680 12 700 40 720 70",
        "#ffb888",
        3.0,
        0.6,
    );
    let mut canopy = String::new();
    for _ in 0..150 {
        let (x, y) = (sc.rng.r(0.0, W), sc.rng.r(120.0, 262.0));
        if inside(&far, (x, y + 14.0)) {
            let _ = write!(canopy, "M{} {}h0", ni(x), ni(y));
        }
    }
    sc.ground += &line_a(&canopy, "#96b66a", 15.0, 0.55);
    // the bay, glowing with the sunset
    let end = shore[shore.len() - 1];
    let mut water: Vec<P> = shore.to_vec();
    water.extend([(end.0, 1700.0), (-20.0, 1700.0)]);
    // the Sugarloaf and the Urca hill rise out of the bay
    note_water_except(
        &water,
        &[
            [70.0, 1030.0, 470.0, 1600.0],
            [360.0, 1250.0, 740.0, 1600.0],
        ],
    );
    let wg = sc.lin(
        (0.0, 990.0),
        (0.0, 1600.0),
        &[
            (0.0, "#f2b494", 1.0),
            (0.2, "#cf9aa2", 1.0),
            (0.55, "#8d86a8", 1.0),
            (1.0, "#56668c", 1.0),
        ],
    );
    sc.ground += &el(&smooth_d(&water, true), &wg);
    let glow = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#ffe6b4", 0.9),
            (0.5, "#ffc090", 0.4),
            (1.0, "#ffc090", 0.0),
        ],
    );
    sc.ground += &ell((560.0, 1190.0), 520.0, 110.0, &glow);
    let mut waves = [String::new(), String::new()];
    for _ in 0..260 {
        let (x, y) = (sc.rng.r(0.0, 1300.0), sc.rng.r(1010.0, 1600.0));
        if inside(&water, (x - 12.0, y))
            && inside(&water, (x + 44.0, y - 14.0))
            && inside(&water, (x + 44.0, y + 14.0))
        {
            let w = sc.rng.r(12.0, 30.0);
            let _ = write!(
                waves[(y > 1300.0) as usize],
                "M{} {}q{} -3 {} 0",
                ni(x),
                ni(y),
                ni(w / 2.0),
                ni(w)
            );
        }
    }
    sc.ground += &line_a(&waves[0], "#fff0d8", 1.6, 0.6);
    sc.ground += &line_a(&waves[1], "#d8d4ea", 1.6, 0.5);
    sugarloaf(sc);
    // the beach: dry sand from the avenue and the front down to the water, the wet strand,
    // the foam of two waves
    let s3 = sc.track.s_at(sc.stops[2]);
    let front = [
        (450.0, 950.0),
        (330.0, 944.0),
        (180.0, 924.0),
        (-40.0, 914.0),
    ];
    let mut sand: Vec<P> = shore.to_vec();
    let mut s = -170.0;
    while s < s3 {
        sand.push(sc.track.at(s).0);
        s += 24.0;
    }
    sand.extend(front);
    let bg = sc.lin(
        (0.0, 930.0),
        (0.0, 1500.0),
        &[
            (0.0, "#f6dfb4", 1.0),
            (0.4, "#ecc9a0", 1.0),
            (1.0, "#d9b49a", 1.0),
        ],
    );
    sc.ground += &el(&poly_d(&sand, true), &bg);
    let edge = curve(shore, 6);
    sc.ground += &line_a(&poly_d(&offset(&edge, -9.0), false), "#c9a07c", 16.0, 0.5);
    sc.ground += &line_a(&poly_d(&offset(&edge, 3.0), false), "#fff6e6", 5.0, 0.85);
    sc.ground += &line_a(&poly_d(&offset(&edge, 16.0), false), "#fff6e6", 2.0, 0.5);
    let mut marks = String::new();
    for p in offset(&edge, -40.0).iter().step_by(2) {
        for _ in 0..3 {
            let q = (p.0 + sc.rng.r(-16.0, 16.0), p.1 + sc.rng.r(-14.0, 14.0));
            let _ = write!(marks, "M{} {}h{}", ni(q.0), ni(q.1), ni(sc.rng.r(3.0, 8.0)));
        }
    }
    sc.ground += &line_a(&marks, "#c9a880", 1.6, 0.6);
    // the promenade before the old town: white limestone, a wave of black basalt
    let prom: Vec<P> = front.iter().rev().copied().collect();
    let d = poly_d(&prom, false);
    sc.ground += &moved(&d, (0.0, 5.0), sc.light.shade, 40.0, 0.12, "");
    sc.ground += &line(&d, "#c9bba8", 38.0);
    sc.ground += &line(&d, "#f4eee2", 32.0);
    let fine = curve(&prom, 16);
    let mut wave = Vec::new();
    let mut run = 0.0;
    for w in fine.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = dist(a, b).max(1e-3);
        let o = 7.0 * (run * TAU / 60.0).sin();
        wave.push((a.0 - (b.1 - a.1) / l * o, a.1 + (b.0 - a.0) / l * o));
        run += l;
    }
    sc.ground += &line(&poly_d(&wave, false), "#3a3438", 5.0);
    // the sea wall under the promenade and all along the avenue
    let mut wall: Vec<P> = offset(&prom, 21.0);
    wall.truncate(3);
    let mut s = s3 - 76.0;
    while s > -170.0 {
        wall.push(sc.track.map(s, -(HW + 15.0)));
        s -= 20.0;
    }
    let d = poly_d(&wall, false);
    sc.ground += &moved(&d, (-2.0, 4.0), sc.light.shade, 7.0, 0.2, "");
    sc.ground += &line(&d, "#efe3cc", 6.0);
    sc.ground += &dash(&d, "#a8977e", 6.0, 1.2, 17.0);
}

/// The Sugarloaf and the Urca hill rising out of the bay in the last light, the cable car
/// between their tops.
fn sugarloaf(sc: &mut Scene) {
    let base = 1446.0;
    let loaf = "M96 1446C104 1352 126 1212 166 1120C190 1066 226 1038 262 1044C308 1052 344 1106 370 1192C392 1266 420 1356 448 1446Z";
    let urca = "M372 1446C392 1338 452 1270 548 1262C640 1258 704 1336 728 1446Z";
    // their shadows and their reflections on the water
    sc.ground += &ell_a((330.0, base + 6.0), 280.0, 26.0, "#3e3458", 0.3);
    sc.ground += &ell_a((600.0, base + 6.0), 200.0, 18.0, "#3e3458", 0.26);
    for d in [loaf, urca] {
        sc.ground += &format!(
            r##"<path d="{d}" transform="translate(0 {}) scale(1 -.3)" fill="#4a3258" fill-opacity=".2"/>"##,
            n(base * 1.3)
        );
    }
    // the Urca hill: forest over a bare face of rock
    let ug = sc.linb(
        (0.0, 0.0),
        (1.0, 0.3),
        &[
            (0.0, "#8eaa5a", 1.0),
            (0.4, "#58784a", 1.0),
            (1.0, "#2e463c", 1.0),
        ],
    );
    sc.ground += &el(urca, &ug);
    sc.ground += &el_a(
        "M486 1380C500 1326 532 1290 572 1282C566 1316 556 1352 552 1396Z",
        "#d09a7c",
        0.9,
    );
    sc.ground += &el_a(
        "M540 1300C552 1290 562 1286 572 1282C566 1316 556 1352 552 1396Z",
        "#7a5870",
        0.5,
    );
    sc.ground += &line_a("M510 1370C520 1332 540 1304 562 1292", "#6e4c5c", 1.4, 0.5);
    let mut tufts = [String::new(), String::new()];
    for _ in 0..80 {
        let (x, y) = (sc.rng.r(384.0, 716.0), sc.rng.r(1272.0, 1440.0));
        let edge = 1262.0 + 188.0 * ((x - 550.0) / 178.0).powi(2);
        if y > edge + 12.0 && !(480.0..578.0).contains(&x) {
            let _ = write!(tufts[(x > 560.0) as usize], "M{} {}h0", ni(x), ni(y));
        }
    }
    sc.ground += &line_a(&tufts[0], "#a2c268", 13.0, 0.6);
    sc.ground += &line_a(&tufts[1], "#24382e", 13.0, 0.5);
    // the Sugarloaf: bare granite, burning where the sun still reaches it
    let sg = sc.linb(
        (0.0, 0.0),
        (1.0, 0.12),
        &[
            (0.0, "#ffc890", 1.0),
            (0.24, "#f09a6c", 1.0),
            (0.48, "#b8627a", 1.0),
            (0.7, "#6c4474", 1.0),
            (1.0, "#3e2e5a", 1.0),
        ],
    );
    sc.ground += &el(loaf, &sg);
    // the runnels the rain has worn down it
    sc.ground += &line_a(
        "M196 1090C172 1180 158 1280 152 1380M232 1052C214 1150 204 1270 202 1390M268 1050C262 1150 260 1270 262 1400",
        "#a8503c",
        2.2,
        0.3,
    );
    sc.ground += &line_a(
        "M300 1068C312 1160 322 1270 326 1400M336 1104C356 1200 372 1300 384 1400M360 1170C384 1250 404 1330 420 1410",
        "#2a1c44",
        2.2,
        0.3,
    );
    sc.ground += &line_a(
        "M214 1070C196 1170 184 1280 180 1390M132 1250C124 1310 120 1360 120 1410",
        "#ffe8c4",
        1.8,
        0.4,
    );
    sc.ground += &line_a(
        "M102 1400C110 1290 150 1114 232 1050C246 1042 258 1042 270 1046",
        "#fff0d0",
        3.4,
        0.8,
    );
    // what grows on its ledges and on its crown
    sc.ground += &el(
        "M222 1054C236 1040 282 1038 304 1060C284 1052 250 1050 222 1054Z",
        "#3e5a40",
    );
    sc.ground += &line_a("M226 1050C240 1042 262 1040 280 1044", "#9cba64", 2.6, 0.8);
    for (c, rx, ry) in [
        ((336.0, 1226.0), 26.0, 8.0),
        ((382.0, 1318.0), 22.0, 7.0),
        ((166.0, 1300.0), 24.0, 7.0),
        ((296.0, 1150.0), 18.0, 5.0),
        ((228.0, 1210.0), 16.0, 5.0),
    ] {
        sc.ground += &ell_a(c, rx, ry, "#3e5a40", 0.9);
        sc.ground += &ell_a(
            (c.0 - rx * 0.3, c.1 - ry * 0.4),
            rx * 0.5,
            ry * 0.5,
            "#8cac5c",
            0.75,
        );
    }
    // the forest about its foot, the surf on the rocks
    sc.ground += &el(
        "M62 1450C80 1378 126 1350 170 1364C214 1330 290 1344 334 1378C384 1356 440 1390 470 1450Z",
        "#3c5c46",
    );
    sc.ground += &el_a(
        "M62 1450C80 1378 126 1350 170 1364C150 1392 132 1422 126 1450Z",
        "#94b45e",
        0.75,
    );
    let mut tufts = [String::new(), String::new()];
    for _ in 0..60 {
        let (x, y) = (sc.rng.r(84.0, 452.0), sc.rng.r(1362.0, 1442.0));
        if y > 1352.0 + 90.0 * ((x - 262.0) / 196.0).powi(2) + 14.0 {
            let _ = write!(tufts[(x > 200.0) as usize], "M{} {}h0", ni(x), ni(y));
        }
    }
    sc.ground += &line_a(&tufts[0], "#aeca6c", 12.0, 0.65);
    sc.ground += &line_a(&tufts[1], "#243e32", 12.0, 0.5);
    sc.ground += &line_a(
        "M54 1452C180 1460 330 1458 474 1452M380 1454C480 1460 620 1458 736 1452",
        "#fff2e0",
        2.8,
        0.75,
    );
    // the cable from the hill to the summit, its car, the stations
    sc.ground += &line("M262 1038L552 1258", "#2a2230", 1.3);
    sc.ground += &rect(398.0, 1146.0, 14.0, 9.0, "#f4d06a");
    sc.ground += &rect(398.0, 1150.0, 14.0, 2.0, "#8a3a2a");
    sc.ground += &line("M405 1146v-4", "#2a2230", 1.0);
    sc.ground += &rect(538.0, 1248.0, 26.0, 13.0, "#f0e2c8");
    sc.ground += &el("M534 1248h34l-6 -8h-22Z", "#a8553a");
    sc.ground += &rect(548.0, 1252.0, 6.0, 5.0, "#ffd98a");
    sc.ground += &rect(250.0, 1030.0, 18.0, 10.0, "#f0e2c8");
    sc.ground += &el("M247 1030h24l-5 -6h-14Z", "#a8553a");
}

/// What is laid out flat about the town: the public garden with its walks and its pond, the
/// square under the arches, the street of the tram.
fn rio_parks(sc: &mut Scene, lawn: &[P]) {
    // the public garden: a kerb, a clipped hedge, lawn, gravel walks to the bandstand
    let kerb = poly_d(lawn, true);
    sc.ground += &moved(&kerb, (3.0, 4.0), sc.light.shade, 12.0, 0.14, "");
    let lg = sc.lin(
        (1100.0, 0.0),
        (1740.0, 0.0),
        &[(0.0, "#9ab463", 1.0), (1.0, "#7d9c56", 1.0)],
    );
    sc.ground += &format!(
        r##"<path d="{kerb}" fill="{lg}" stroke="#efe4d0" stroke-width="7" stroke-linejoin="round"/>"##
    );
    let hedge = poly_d(&inset(lawn, 12.0), true);
    sc.ground += &line(&hedge, "#3c5e36", 11.0);
    sc.ground += &moved(&hedge, (-1.5, -2.5), "#7da24e", 3.6, 0.9, "");
    for (c, rx, ry) in [
        ((1250.0, 1050.0), 90.0, 20.0),
        ((1650.0, 1080.0), 60.0, 28.0),
        ((1660.0, 1236.0), 56.0, 24.0),
        ((1440.0, 1080.0), 54.0, 26.0),
        ((1500.0, 1236.0), 40.0, 20.0),
    ] {
        sc.patch(c, rx, ry, "#aac26c", 0.5);
    }
    let mut mown = String::new();
    for i in 0..22 {
        let x = 1118.0 + i as f32 * 29.0;
        let _ = write!(mown, "M{} 1010L{} 1280", n(x), n(x - 40.0));
    }
    sc.ground += &format!(
        r##"<path d="{mown}" stroke="#c4d684" stroke-width="9" stroke-opacity=".13" fill="none"/>"##
    );
    let (cx, cy) = (1570.0, 1152.0);
    let gravel = Paving {
        stone: "#f0dfc4",
        kerb: "#bfa98c",
        joint: "#bfa98c",
        course: 0.0,
    };
    let ring: Vec<P> = (0..=28)
        .map(|i| {
            (
                cx + 112.0 * (i as f32 / 28.0 * TAU).cos(),
                cy + 50.0 * (i as f32 / 28.0 * TAU).sin(),
            )
        })
        .collect();
    let walks: [(&[P], f32); 5] = [
        (&[(cx, 990.0), (cx, 1106.0)], 22.0),
        (&ring, 17.0),
        (&[(cx + 108.0, cy), (1752.0, cy)], 18.0),
        (&[(cx + 6.0, 1198.0), (cx + 22.0, 1340.0)], 18.0),
        (
            &[(cx - 108.0, cy - 4.0), (1392.0, 1176.0), (1352.0, 1200.0)],
            18.0,
        ),
    ];
    sc.streets(&walks, &gravel);
    sc.ground += &ell((cx, cy), 104.0, 46.0, "#f0dfc4");
    sc.ground += &format!(
        r##"<ellipse cx="{cx}" cy="{cy}" rx="88" ry="38" fill="none" stroke="#c9b08c" stroke-width="2" stroke-dasharray="3 7"/>"##
    );
    rio_pond(sc, (1286.0, 1046.0), 70.0, 21.0);
    // the square under the arches, paved in stone with a rose of basalt
    let largo = [
        (-40.0, 466.0),
        (500.0, 466.0),
        (514.0, 584.0),
        (-40.0, 594.0),
    ];
    sc.ground += &el(&poly_d(&largo, true), "#a8988a");
    flag_fill(
        sc,
        &largo,
        &["#dccbb8", "#d2c0ac", "#e2d3c0", "#c9b8a4", "#d8c8b4"],
        21.0,
        (28.0, 50.0),
    );
    for (r, w) in [(64.0, 3.0), (44.0, 2.2)] {
        sc.ground += &format!(
            r##"<ellipse cx="250" cy="532" rx="{}" ry="{}" fill="none" stroke="#3a3438" stroke-width="{}" stroke-opacity=".7"/>"##,
            n(r * 1.5),
            n(r * 0.6),
            n(w)
        );
    }
    // the street of the tram: setts between two kerbs
    let setts = Paving {
        stone: "#b9a898",
        kerb: "#8f7f72",
        joint: "#8f7f72",
        course: 13.0,
    };
    sc.street(&[(1440.0, 1372.0), (1980.0, 1372.0)], 62.0, &setts);
    sc.street(&[(1756.0, 760.0), (1756.0, 1380.0)], 30.0, &setts);
}

/// The garden's pond: a stone rim, the evening sky in the water, lilies, a pair of swans.
fn rio_pond(sc: &mut Scene, c: P, rx: f32, ry: f32) {
    sc.ground += &ell((c.0 + 2.0, c.1 + 3.0), rx + 8.0, ry + 5.0, "#a8977e");
    sc.ground += &ell(c, rx + 8.0, ry + 5.0, "#f2e8d6");
    let wg = sc.linb(
        (0.0, 0.0),
        (1.0, 1.0),
        &[
            (0.0, "#f6c0a0", 1.0),
            (0.45, "#a898b4", 1.0),
            (1.0, "#5f7396", 1.0),
        ],
    );
    sc.ground += &ell(c, rx, ry, &wg);
    sc.ground += &ell_a(
        (c.0 - rx * 0.3, c.1 - ry * 0.3),
        rx * 0.42,
        ry * 0.3,
        "#fff0dc",
        0.4,
    );
    let mut pads = String::new();
    let mut blooms = String::new();
    for (i, (u, v)) in [
        (0.55, 0.3),
        (0.68, -0.1),
        (0.4, 0.55),
        (-0.62, 0.4),
        (-0.5, 0.62),
        (0.2, -0.6),
        (0.78, 0.25),
    ]
    .iter()
    .enumerate()
    {
        let p = (c.0 + u * rx, c.1 + v * ry);
        pads += &format!(
            r#"<ellipse cx="{}" cy="{}" rx="5.5" ry="2.6"/>"#,
            n(p.0),
            n(p.1)
        );
        if i % 2 == 0 {
            let _ = write!(blooms, "M{} {}h0", n(p.0 + 1.0), n(p.1 - 1.0));
        }
    }
    sc.ground += &format!(r##"<g fill="#4f7e48">{pads}</g>"##);
    sc.ground += &line(&blooms, "#f6a8c4", 3.4);
    for (x, y, dir) in [(c.0 - 12.0, c.1 - 2.0, 1.0), (c.0 + 16.0, c.1 + 6.0, -1.0)] {
        let mut s = ell_a((x, y + 3.0), 9.0, 2.6, "#3e4a6a", 0.3);
        s += &ell((x, y), 7.5, 3.8, "#fbf8f0");
        s += &line(
            &format!(
                "M{} {}q{} -5 {} -10q{} -3 {} 1",
                n(x + 5.0 * dir),
                n(y - 1.0),
                n(4.0 * dir),
                n(1.0 * dir),
                n(2.5 * dir),
                n(4.0 * dir)
            ),
            "#fbf8f0",
            2.4,
        );
        s += &line(
            &format!("M{} {}h{}", n(x + 10.0 * dir), n(y - 10.0), n(2.4 * dir)),
            "#e88a3a",
            1.6,
        );
        sc.put(y + 4.0, s);
        note(
            y + 4.0,
            Life::Float {
                b: [x - 9.0, y - 13.0, x + 12.0, y + 5.0],
            },
        );
    }
    super::note_flat(Life::Water {
        b: [
            c.0 - rx * 0.7,
            c.1 - ry * 0.7,
            c.0 + rx * 0.7,
            c.1 + ry * 0.7,
        ],
    });
}

/// The polygon `p` (clockwise on screen) drawn in by `d`.
fn inset(p: &[P], d: f32) -> Vec<P> {
    let k = p.len();
    (0..k)
        .map(|i| {
            let (a, b) = (p[(i + k - 1) % k], p[(i + 1) % k]);
            let l = dist(a, b).max(1e-4);
            (p[i].0 - (b.1 - a.1) / l * d, p[i].1 + (b.0 - a.0) / l * d)
        })
        .collect()
}

/// The ballroom's plaza, joining the path.
fn rio_square(sc: &mut Scene) -> Vec<P> {
    sc.keep.push(([1100.0, 220.0, 1760.0, 784.0], 784.0));
    sc.taken.push([560.0, 786.0, 1760.0, 975.0]);
    // nothing standing in front may hide the plaza and its fountain
    sc.keep.push(([560.0, 770.0, 1760.0, 975.0], 975.0));
    vec![
        (560.0, 776.0),
        (1130.0, 784.0),
        (1740.0, 784.0),
        (1750.0, 960.0),
        (1000.0, 968.0),
        (760.0, 966.0),
        (600.0, 960.0),
    ]
}

/// Calçada portuguesa: white limestone with black basalt waves along the path and across the
/// plaza, the landings laid as rosettes of black rings.
fn calcada(sc: &mut Scene, square: &[P]) {
    let edging = Edging {
        kerb: 11.0,
        stone: "#c8beb0",
        joint: "#8a8274",
        every: 30.0,
        bed: "#ece4d8",
        lip: "#ffffff",
    };
    let full = [sc.track.full()];
    let squares = [square.to_vec()];
    sc.pave_base(&edging, &squares, &full);
    // the stones of the road are dark; those of the plaza are worn paler, so its waves do not
    // shout over the hall
    let (black, worn) = ("#4a4246", "#8f817c");
    let stops = sc.stops;
    // waves across the plaza
    let (x0, x1) = square
        .iter()
        .fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let mut d = String::new();
    let mut y = 800.0;
    while y < 960.0 {
        let wave = |x: f32, o: f32| (x, y + o * 0.8 + 9.0 * (x * TAU / 120.0).sin());
        let xs: Vec<f32> = (0..=((x1 - x0) / 10.0) as usize)
            .map(|i| x0 + i as f32 * 10.0)
            .collect();
        let ok = |x: f32| {
            inside(square, wave(x, -6.0))
                && inside(square, wave(x, 6.0))
                && sc.track.dist(wave(x, 0.0)) > HW + 4.0
        };
        let mut run: Vec<f32> = Vec::new();
        for (i, x) in xs.iter().enumerate() {
            if ok(*x) {
                run.push(*x);
            }
            if (!ok(*x) || i == xs.len() - 1) && run.len() > 1 {
                let mut pts: Vec<P> = run.iter().map(|x| wave(*x, -6.0)).collect();
                pts.extend(run.iter().rev().map(|x| wave(*x, 6.0)));
                d += &poly_d(&pts, true);
                run.clear();
            } else if !ok(*x) {
                run.clear();
            }
        }
        y += 30.0;
    }
    sc.ground += &el_a(&d, worn, 0.85);
    // waves along the path
    let mut d = String::new();
    for k in 0..3 {
        let c0 = -32.0 + k as f32 * 32.0;
        let mut run: (Vec<P>, Vec<P>) = (Vec::new(), Vec::new());
        let mut s = -80.0;
        while s <= sc.track.len + 80.0 {
            let o = c0 + 10.0 * (s * TAU / 110.0).sin();
            let free = stops
                .iter()
                .all(|st| dist(*st, sc.track.map(s, o)) > LAND + 2.0);
            if free {
                run.0.push(sc.track.map(s, (o - 5.0).clamp(-HW, HW)));
                run.1.push(sc.track.map(s, (o + 5.0).clamp(-HW, HW)));
            }
            if (!free || s + 8.0 > sc.track.len + 80.0) && run.0.len() > 1 {
                let mut pts = std::mem::take(&mut run.0);
                pts.extend(std::mem::take(&mut run.1).into_iter().rev());
                d += &poly_d(&pts, true);
            } else if !free {
                run = (Vec::new(), Vec::new());
            }
            s += 8.0;
        }
    }
    sc.ground += &el(&d, black);
    // the landings: rosettes of a black rim, a wavy ring and a centre star
    for st in stops {
        let mut d = String::new();
        d += &poly_d(&ring_pts(st, LAND - 4.0, 60), true);
        d += &poly_d(
            &ring_pts(st, LAND - 10.0, 60)
                .into_iter()
                .rev()
                .collect::<Vec<P>>(),
            true,
        );
        let wavy = |r: f32| {
            (0..=96)
                .map(|i| i as f32 / 96.0 * TAU)
                .map(|a| {
                    let rr = r + 5.0 * (a * 8.0).sin();
                    (st.0 + rr * a.cos(), st.1 + rr * a.sin())
                })
                .collect::<Vec<P>>()
        };
        d += &poly_d(&wavy(42.0), true);
        d += &poly_d(&wavy(34.0).into_iter().rev().collect::<Vec<P>>(), true);
        let star: Vec<P> = (0..16)
            .map(|i| {
                let a = i as f32 / 16.0 * TAU;
                let r = if i % 2 == 0 { 20.0 } else { 8.0 };
                (st.0 + r * a.cos(), st.1 + r * a.sin())
            })
            .collect();
        d += &poly_d(&star, true);
        sc.ground += &el(&d, black);
    }
    // the tesserae: a faint speckle of grey stones in the white
    let mut dots = String::new();
    for _ in 0..700 {
        let s = sc.rng.r(-60.0, sc.track.len + 60.0);
        let p = sc.track.map(s, sc.rng.r(-HW + 2.0, HW - 2.0));
        let _ = write!(dots, "M{} {}h0", ni(p.0), ni(p.1));
    }
    sc.ground += &line_a(&dots, "#9a948a", 2.2, 0.5);
    sc.pave_edges(&edging, &squares, &full);
}

/// The Carnival Hall: an eclectic palace of cream stucco, arched windows ablaze, a portico of
/// columns under a pediment, the copper dome, flags, masks, lanterns and streamers.
fn ballroom(sc: &mut Scene) {
    let (x0, yb, w, h) = (1130.0, 784.0, 600.0, 300.0);
    let x1 = x0 + w;
    let b = House {
        x: x0,
        y: yb,
        w,
        h,
        d: 230.0,
        wall: "#efdcc0",
        trim: "#fbf4e6",
        roof: Roof::Hip(70.0),
        tile: "#5e8a7e",
        floors: 2,
        bays: 9,
        shutter: "",
    };
    let (dx, dy) = b.depth();
    let yt = yb - h;
    let l = sc.light;
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        h + 120.0,
    );
    let mut s = String::new();
    // the left side, catching the last sun
    s += &el(
        &poly_d(
            &[(x0, yb), (x0 + dx, yb + dy), (x0 + dx, yt + dy), (x0, yt)],
            true,
        ),
        &mix(b.wall, l.sun, 0.35),
    );
    for k in [0.3, 0.65] {
        let (wx, wy) = (x0 + dx * k, yt + 70.0 + dy * k);
        s += &el(
            &poly_d(
                &[
                    (wx - 10.0, wy + 6.0),
                    (wx + 10.0, wy - 6.0),
                    (wx + 10.0, wy + 80.0),
                    (wx - 10.0, wy + 92.0),
                ],
                true,
            ),
            &sc.glow.clone(),
        );
    }
    let fw = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, &mix(b.wall, l.sun, 0.3), 1.0),
            (1.0, &mix(b.wall, l.shade, 0.1), 1.0),
        ],
    );
    s += &rect(x0, yt, w, h, &fw);
    // rusticated ground floor, pilasters, cornices
    let gf = yb - 120.0;
    let mut rust = String::new();
    for k in 1..8 {
        let _ = write!(rust, "M{} {}H{}", n(x0), n(gf + k as f32 * 15.0), n(x1));
    }
    s += &line_a(&rust, "#b8a080", 1.4, 0.7);
    let bw = w / b.bays as f32;
    let mut pil = String::new();
    for i in 0..=b.bays {
        let _ = write!(pil, "M{} {}V{}", n(x0 + i as f32 * bw), n(yt + 40.0), n(gf));
    }
    s += &line(&pil, &lt(b.wall, 0.4), 7.0);
    s += &rect(x0 - 6.0, gf - 6.0, w + 12.0, 10.0, b.trim);
    s += &rect(x0 - 10.0, yt + 26.0, w + 20.0, 14.0, b.trim);
    s += &rect(x0 - 10.0, yt + 40.0, w + 20.0, 4.0, &dk(b.wall, 0.3));
    // arched windows, tall above and below, every one lit
    let glow = sc.glow.clone();
    let arch = |cx: f32, base: f32, w: f32, h: f32| {
        format!(
            "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
            n(cx - w / 2.0),
            n(base),
            n(base - h + w / 2.0),
            n(w / 2.0),
            n(w / 2.0),
            n(cx + w / 2.0),
            n(base - h + w / 2.0),
            n(base)
        )
    };
    let mut frames = String::new();
    let mut panes = String::new();
    let mut bal = String::new();
    for i in 0..b.bays {
        let cx = x0 + (i as f32 + 0.5) * bw;
        if (3..=5).contains(&i) {
            continue;
        }
        for (base, ww, hh) in [(gf - 14.0, 34.0, 96.0), (yb - 6.0, 32.0, 84.0)] {
            frames += &arch(cx, base + 4.0, ww + 10.0, hh + 6.0);
            s += &el(&arch(cx, base, ww, hh), &glow);
            let _ = write!(
                panes,
                "M{} {}V{}M{} {}H{}",
                n(cx),
                n(base),
                n(base - hh + 6.0),
                n(cx - ww / 2.0),
                n(base - hh * 0.4),
                n(cx + ww / 2.0)
            );
        }
        let _ = write!(bal, "M{} {}h{}", n(cx - 24.0), n(gf - 24.0), n(48.0));
    }
    s += &line_a(&panes, "#8a5a2a", 1.6, 0.8);
    s += &format!(
        r##"<path d="{frames}" fill="none" stroke="{}" stroke-width="4"/>"##,
        b.trim
    );
    s += &dash(&bal, "#2a2826", 14.0, 1.6, 3.4);
    s += &line(&bal, "#2a2826", 1.6);
    // the masks over the upper windows
    for i in [1, 7] {
        let cx = x0 + (i as f32 + 0.5) * bw;
        s += &carnival_mask(
            (cx, yt + 58.0),
            1.0,
            if i == 1 { "#c8322e" } else { "#2f6aa8" },
        );
    }
    // balustrade along the roof with urns
    s += &rect(x0 - 10.0, yt + 4.0, w + 20.0, 6.0, b.trim);
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 6.0), n(yt + 16.0), n(x1 + 6.0)),
        b.trim,
        18.0,
        4.0,
        5.0,
    );
    let mut urns = String::new();
    for i in 0..=b.bays {
        let ux = x0 + i as f32 * bw;
        let _ = write!(
            urns,
            "M{} {}h12l-3 -12q5 -4 0 -10h-6q-5 6 0 10Z",
            n(ux - 6.0),
            n(yt + 4.0)
        );
    }
    s += &el(&urns, b.trim);
    s += &roof(
        sc,
        &House {
            y: yt + 2.0 + h,
            ..b
        },
    );
    s += &rect(x0, yt + 40.0, w, gf - yt - 40.0, &sc.ao.clone());
    sc.taken.push(b.foot());
    sc.put(yb, s);
    // the central pavilion: portico, pediment, dome
    portico(sc, x0 + w / 2.0, yb + 14.0, bw * 3.0 + 30.0);
    // lantern strings from the cornice to the plaza's palms and poles
    let mut s = String::new();
    for (a, b, sag) in [
        ((x0, yt + 30.0), (900.0, 790.0), 50.0),
        ((x0 + 200.0, gf), (1180.0, 930.0), 30.0),
        ((x1 - 200.0, gf), (1600.0, 940.0), 30.0),
        ((x1, yt + 30.0), (1840.0, 880.0), 40.0),
    ] {
        s += &lantern_string(sc, a, b, sag);
    }
    for (x, y) in [(1180.0, 940.0), (1600.0, 950.0)] {
        s += &line(
            &format!("M{} {}V{}", n(x), n(y + 4.0), n(y - 10.0)),
            "#2a2826",
            4.0,
        );
        s += &carnival_mask((x, y - 14.0), 0.7, "#e8b040");
    }
    sc.put(960.0, s);
}

/// The portico at the centre of the ballroom: steps, columns, the pediment with its mask and
/// garlands, and the green copper dome with a flag.
fn portico(sc: &mut Scene, cx: f32, yb: f32, w: f32) {
    let mut s = String::new();
    let l = sc.light;
    let cream = "#f4e6cc";
    let (x0, x1) = (cx - w / 2.0, cx + w / 2.0);
    // steps up to the doors
    for k in 0..5 {
        let (sw, sy) = (w + 40.0 - k as f32 * 8.0, yb - k as f32 * 6.0);
        s += &rect(
            cx - sw / 2.0,
            sy - 6.0,
            sw,
            6.0,
            if k % 2 == 0 { "#f6efe2" } else { "#d8ccb8" },
        );
    }
    let base = yb - 30.0;
    // the doors, ablaze
    let glow = sc.glow.clone();
    s += &rect(
        x0 + 8.0,
        base - 150.0,
        w - 16.0,
        150.0,
        &mix(cream, l.shade, 0.25),
    );
    for k in [-1.0, 0.0, 1.0] {
        let dx = cx + k * w * 0.3;
        s += &el(
            &format!(
                "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
                n(dx - 22.0),
                n(base),
                n(base - 100.0),
                n(22.0),
                n(22.0),
                n(44.0),
                n(base)
            ),
            &glow,
        );
    }
    s += &halo(sc, (cx, base - 40.0), 140.0, 0.5);
    // columns
    let mut cols = String::new();
    let mut shade = String::new();
    for i in 0..4 {
        let x = x0 + 14.0 + i as f32 * (w - 28.0) / 3.0;
        let _ = write!(cols, "M{} {}V{}", n(x), n(base), n(base - 180.0));
        let _ = write!(shade, "M{} {}V{}", n(x + 4.0), n(base), n(base - 180.0));
    }
    s += &line(&cols, cream, 16.0);
    s += &line_a(&shade, &mix(cream, l.shade, 0.4), 6.0, 0.8);
    s += &dash(&cols, "#ffffff", 3.0, 3.0, 9.0);
    // entablature and pediment
    let top = base - 180.0;
    s += &rect(x0 - 10.0, top - 26.0, w + 20.0, 26.0, cream);
    s += &rect(
        x0 - 10.0,
        top - 8.0,
        w + 20.0,
        4.0,
        &mix(cream, l.shade, 0.3),
    );
    s += &el(
        &fine_d(&[
            (x0 - 16.0, top - 26.0),
            (cx, top - 96.0),
            (x1 + 16.0, top - 26.0),
        ]),
        "#fbf4e6",
    );
    s += &el(
        &fine_d(&[
            (x0 + 6.0, top - 32.0),
            (cx, top - 84.0),
            (x1 - 6.0, top - 32.0),
        ]),
        &mix(cream, l.shade, 0.15),
    );
    s += &carnival_mask((cx, top - 50.0), 1.3, "#c9a24a");
    // the dome on its drum, the lantern and the flag
    let dy = top - 110.0;
    s += &rect(cx - 70.0, dy - 50.0, 140.0, 54.0, cream);
    let mut win = String::new();
    for k in 0..5 {
        let _ = write!(
            win,
            "M{} {}v-26a6 6 0 0 1 12 0v26Z",
            n(cx - 62.0 + k as f32 * 28.0),
            n(dy - 10.0)
        );
    }
    s += &el(&win, &glow);
    let dg = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#8ac4ae", 1.0),
            (0.45, "#5e9a86", 1.0),
            (1.0, "#2e5a4e", 1.0),
        ],
    );
    s += &el(
        &format!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
            n(cx - 78.0),
            n(dy - 50.0),
            n(cx - 78.0),
            n(dy - 140.0),
            n(cx - 20.0),
            n(dy - 156.0),
            n(cx),
            n(dy - 158.0),
            n(cx + 20.0),
            n(dy - 156.0),
            n(cx + 78.0),
            n(dy - 140.0),
            n(cx + 78.0),
            n(dy - 50.0)
        ),
        &dg,
    );
    let mut ribs = String::new();
    for k in 1..6 {
        let xr = cx - 78.0 + 156.0 * k as f32 / 6.0;
        let _ = write!(
            ribs,
            "M{} {}Q{} {} {} {}",
            n(xr),
            n(dy - 50.0),
            n(cx + (xr - cx) * 0.9),
            n(dy - 140.0),
            n(cx),
            n(dy - 158.0)
        );
    }
    s += &line_a(&ribs, "#f4e6cc", 2.0, 0.6);
    s += &rect(cx - 12.0, dy - 186.0, 24.0, 30.0, &glow);
    s += &el(
        &format!("M{} {}q12 -16 24 0Z", n(cx - 12.0), n(dy - 186.0)),
        "#c9a24a",
    );
    s += &line(&format!("M{} {}v-50", n(cx), n(dy - 194.0)), "#3a3030", 2.0);
    s += &el(
        &format!("M{} {}h40v26h-40Z", n(cx), n(dy - 244.0)),
        "#2f8a4a",
    );
    s += &el(
        &format!("M{} {}l16 -9 16 9 -16 9Z", n(cx + 4.0), n(dy - 231.0)),
        "#f2d23a",
    );
    s += &circ((cx + 20.0, dy - 231.0), 5.0, "#2a4a9a");
    sc.put(yb + 2.0, s);
}

/// A carnival domino mask with a plume, as an ornament.
fn carnival_mask(c: P, k: f32, color: &str) -> String {
    let (x, y) = c;
    let mut d = format!("M{} {}", n(x), n(y - 2.0 * k));
    for (a, b, e, f) in [
        (10.0, -10.0, 22.0, -2.0),
        (-2.0, 12.0, -12.0, 12.0),
        (-6.0, -1.0, -10.0, -6.0),
        (-4.0, 5.0, -10.0, 6.0),
        (-10.0, 0.0, -12.0, -12.0),
        (12.0, -8.0, 22.0, 2.0),
    ] {
        let _ = write!(d, "q{} {} {} {}", n(a * k), n(b * k), n(e * k), n(f * k));
    }
    let mut s = el(&(d + "Z"), color);
    s += &ell((x - 10.0 * k, y + 1.0 * k), 4.0 * k, 2.4 * k, "#2a1e24");
    s += &ell((x + 10.0 * k, y + 1.0 * k), 4.0 * k, 2.4 * k, "#2a1e24");
    s += &line(
        &format!(
            "M{} {}q{} {} {} {}",
            n(x + 18.0 * k),
            n(y - 4.0 * k),
            n(6.0 * k),
            n(-14.0 * k),
            n(-2.0 * k),
            n(-26.0 * k)
        ),
        "#f2d23a",
        2.6 * k,
    );
    s += &line(
        &format!(
            "M{} {}q{} {} {} {}",
            n(x + 20.0 * k),
            n(y - 2.0 * k),
            n(12.0 * k),
            n(-8.0 * k),
            n(10.0 * k),
            n(-22.0 * k)
        ),
        "#e86a9a",
        2.2 * k,
    );
    s
}

/// A string of coloured paper lanterns, lit, sagging between two points.
fn lantern_string(sc: &mut Scene, a: P, b: P, sag: f32) -> String {
    let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + sag * 2.0);
    let mut s = line(
        &format!(
            "M{} {}Q{} {} {} {}",
            n(a.0),
            n(a.1),
            n(mid.0),
            n(mid.1),
            n(b.0),
            n(b.1)
        ),
        "#3a2a2a",
        1.2,
    );
    let colors = ["#f04a3a", "#f6c83a", "#3ab06a", "#4a8ae0", "#f07ab0"];
    let mut bodies = vec![String::new(); colors.len()];
    let mut cores = String::new();
    let k = (dist(a, b) / 34.0) as usize;
    for i in 1..k {
        let t = i as f32 / k as f32;
        let u = 1.0 - t;
        let p = (
            u * u * a.0 + 2.0 * u * t * mid.0 + t * t * b.0,
            u * u * a.1 + 2.0 * u * t * mid.1 + t * t * b.1 + 7.0,
        );
        let c = sc.rng.i(colors.len());
        note(
            p.1 + 300.0,
            Life::Lamp {
                x: p.0,
                y: p.1 - 4.0,
                r: 12.0,
                fire: false,
            },
        );
        let _ = write!(bodies[c], "M{} {}a6 8 0 1 0 0.1 0Z", n(p.0), n(p.1 - 8.0));
        let _ = write!(cores, "M{} {}h0", n(p.0 - 1.5), n(p.1 - 1.0));
    }
    for (c, d) in bodies.iter().enumerate() {
        s += &el(d, colors[c]);
    }
    s += &line_a(&cores, "#fff6d0", 4.0, 0.85);
    s
}

/// The plaza: the fountain, palms wound with streamers, confetti on the stones.
fn rio_plaza(sc: &mut Scene) {
    fountain_big(sc, 960.0, 900.0);
    for (x, y) in [(700.0, 940.0), (1840.0, 900.0), (1080.0, 960.0)] {
        if sc.fits(
            [x - 70.0, y - 270.0, x + 70.0, y],
            [x - 8.0, y - 6.0, x + 8.0, y],
            -30.0,
        ) {
            imperial_palm(sc, x, y, 260.0);
        }
    }
    let colors = [
        "#f04a3a", "#f6c83a", "#3ab06a", "#4a8ae0", "#f07ab0", "#ffffff",
    ];
    let mut conf = vec![String::new(); colors.len()];
    for _ in 0..600 {
        let (x, y) = (sc.rng.r(560.0, 1760.0), sc.rng.r(780.0, 1010.0));
        let s = sc.track.dist((x, y));
        if s < HW + 30.0 || sc.rng.chance(0.3) {
            let k = sc.rng.i(colors.len());
            let _ = write!(
                conf[k],
                "M{} {}l{} {}",
                ni(x),
                ni(y),
                ni(sc.rng.r(-3.0, 3.0)),
                ni(sc.rng.r(-2.0, 2.0))
            );
        }
    }
    for (k, d) in conf.iter().enumerate() {
        sc.ground += &line(d, colors[k], 2.6);
    }
    // streamers fallen on the stones
    let mut st = String::new();
    for _ in 0..30 {
        let (x, y) = (sc.rng.r(600.0, 1720.0), sc.rng.r(800.0, 1000.0));
        let _ = write!(st, "M{} {}q8 -8 16 0t16 0t16 0", ni(x), ni(y));
    }
    sc.ground += &line_a(&st, "#f07ab0", 1.6, 0.8);
}

/// A large fountain: a wide basin, a tiered column and plumes of water.
fn fountain_big(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 40.0, y - 4.0), 90.0, 20.0);
    let mut s = ell((x, y - 6.0), 80.0, 24.0, "#b8ac9c");
    s += &ell((x, y - 14.0), 80.0, 24.0, "#f2ece0");
    s += &ell((x, y - 14.0), 70.0, 19.0, "#6a8eae");
    s += &ell((x - 14.0, y - 18.0), 36.0, 7.0, "#c8e0ea");
    s += &rect(x - 8.0, y - 70.0, 16.0, 56.0, "#e8e0d0");
    s += &ell((x, y - 70.0), 34.0, 9.0, "#f2ece0");
    s += &ell((x, y - 72.0), 28.0, 6.0, "#7aa0bc");
    s += &rect(x - 5.0, y - 104.0, 10.0, 34.0, "#e8e0d0");
    s += &ell((x, y - 104.0), 16.0, 5.0, "#f2ece0");
    s += &line_a(
        &format!(
            "M{} {}q-22 -24 -40 26M{} {}q22 -24 40 26M{} {}v-26M{} {}q-30 -10 -52 50M{} {}q30 -10 52 50",
            n(x),
            n(y - 108.0),
            n(x),
            n(y - 108.0),
            n(x),
            n(y - 108.0),
            n(x - 26.0),
            n(y - 72.0),
            n(x + 26.0),
            n(y - 72.0)
        ),
        "#eef8fa",
        2.2,
        0.85,
    );
    sc.taken.push([x - 80.0, y - 30.0, x + 80.0, y + 10.0]);
    sc.put(y, s);
    note(
        y,
        Life::Fountain {
            x,
            y: y - 14.0,
            r: 70.0,
            top: y - 134.0,
        },
    );
}

/// Imperial palm: a tall smooth grey column of a trunk, a green crownshaft, arching fronds.
fn imperial_palm(sc: &mut Scene, x: f32, y: f32, h: f32) {
    let (shx, shy) = sc.light.shadow;
    sc.blot((x + shx * h * 0.5, y + shy * h * 0.5), h * 0.3, h * 0.06);
    let id = sc.sym("imperial", |sc| {
        let mut s = el("M-8 0Q-6 -120 -5 -210H5Q6 -120 8 0Z", "#cfc6bc");
        s += &el("M-8 0Q-6 -120 -5 -210H-1Q-2 -120 -3 0Z", "#f2ebe0");
        s += &dash("M0 -4V-206", "#a89e94", 12.0, 1.0, 9.0);
        s += &el("M-6 -206Q-8 -230 -4 -244H4Q8 -230 6 -206Z", "#7aa04a");
        let top = (0.0, -244.0);
        let mut back = String::new();
        let mut front = String::new();
        let mut ribs = String::new();
        for i in 0..12 {
            let a = (i as f32 + 0.4 * sc.rng.f()) / 12.0 * TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let len = sc.rng.r(90.0, 115.0);
            let tip = (top.0 + ca * len, top.1 + sa * len * 0.4 + 50.0);
            let mid = (top.0 + ca * len * 0.55, top.1 + sa * len * 0.2 - 24.0);
            let (px, py) = (-sa * 0.4, ca);
            let w = 10.0;
            let d = format!(
                "M0 {}Q{} {} {} {}Q{} {} 0 {}Z",
                ni(top.1),
                ni(mid.0 + px * w),
                ni(mid.1 + py * w),
                ni(tip.0),
                ni(tip.1),
                ni(mid.0 - px * w),
                ni(mid.1 - py * w),
                ni(top.1)
            );
            if sa < 0.0 {
                back += &d;
            } else {
                front += &d;
            }
            let _ = write!(
                ribs,
                "M0 {}Q{} {} {} {}",
                ni(top.1),
                ni(mid.0),
                ni(mid.1),
                ni(tip.0),
                ni(tip.1)
            );
        }
        s += &el(&back, "#355a36");
        s += &el(&front, "#4f7a40");
        s += &dash(&ribs, "#8ab060", 5.0, 1.4, 4.0);
        s
    });
    sc.taken.push([x - 8.0, y - 6.0, x + 8.0, y]);
    sc.put(y, use_scaled(&id, x, y, h / 260.0));
    note(
        y,
        Life::Sway {
            b: [x - h * 0.52, y - h * 1.16, x + h * 0.52, y],
            k: 1.3,
        },
    );
}

/// The houses of the town: sobrados in rows along their streets, shops on the plaza and the
/// front, and the old aqueduct striding across the Lapa with a tram on its back.
fn rio_town(sc: &mut Scene) {
    let town = Town {
        walls: &[
            "#e8a8a0", "#9cc4c8", "#f0d084", "#b8d4a0", "#eab478", "#c8b4d8", "#f4e4c8", "#e8c0b0",
            "#a8c8b0",
        ],
        shutters: &["#3a6a5a", "#2a5a7a", "#7a3a2a", "#3a6a5a"],
        trim: "#fbf6ea",
        tile: "#b8603a",
        terrace: "#e0d4c0",
        floor_h: (42.0, 50.0),
        floors: (2, 3),
        width: (80.0, 130.0),
        depth: (90.0, 130.0),
        flat: 0.2,
        hip: 0.5,
        alley: 0.0,
        shops: 0.0,
        grand: 0.0,
        arcade: 0.0,
        painted: 0.25,
    };
    let low = Town {
        floors: (1, 2),
        width: (64.0, 104.0),
        depth: (70.0, 100.0),
        ..town
    };
    let shops = Town { shops: 0.75, ..low };
    let front = Town { shops: 0.6, ..town };
    for (x0, x1, y) in [
        (-40.0, 250.0, 280.0),
        (284.0, 610.0, 280.0),
        (740.0, 1000.0, 280.0),
        (1030.0, 1940.0, 280.0),
        (-40.0, 250.0, 405.0),
        (284.0, 580.0, 405.0),
        (710.0, 1000.0, 405.0),
        (1030.0, 1740.0, 405.0),
        (1772.0, 1940.0, 405.0),
        (690.0, 1000.0, 530.0),
        (1030.0, 1094.0, 530.0),
        (1772.0, 1940.0, 530.0),
        (650.0, 1000.0, 655.0),
        (1030.0, 1094.0, 655.0),
        (1772.0, 1940.0, 655.0),
        (1772.0, 1940.0, 780.0),
        (1772.0, 1940.0, 905.0),
        (1772.0, 1940.0, 1030.0),
        (1772.0, 1940.0, 1150.0),
    ] {
        terrace(sc, &town, x0, x1, y);
    }
    lapa_arches(sc, -40.0, 474.0, 468.0);
    terrace(sc, &low, -40.0, 250.0, 742.0);
    terrace(sc, &low, 284.0, 452.0, 742.0);
    terrace(sc, &front, -40.0, 420.0, 876.0);
    terrace(sc, &shops, 650.0, 1000.0, 768.0);
    terrace(sc, &shops, 1030.0, 1100.0, 768.0);
    terrace(sc, &shops, 1772.0, 1940.0, 1268.0);
}

/// What stands in the gardens and squares: the bandstand among flowering trees, the kiosks,
/// benches and lamps, the palms of the Lapa.
fn rio_garden(sc: &mut Scene, lawn: &[P]) {
    let (cx, cy) = (1570.0, 1152.0);
    bandstand(sc, cx, cy + 14.0);
    for (c, rx, ry) in [
        ((cx - 116.0, cy - 66.0), 38.0, 13.0),
        ((cx + 116.0, cy - 66.0), 38.0, 13.0),
        ((cx + 112.0, cy + 78.0), 36.0, 12.0),
        ((cx - 58.0, cy + 88.0), 30.0, 11.0),
        ((1166.0, 1040.0), 36.0, 10.0),
        ((1404.0, 1046.0), 36.0, 11.0),
        ((cx - 50.0, 1036.0), 26.0, 9.0),
        ((cx + 50.0, 1036.0), 26.0, 9.0),
    ] {
        flower_bed(sc, c, rx, ry);
    }
    // flamboyants in flame, ipês in gold, mango trees between them
    let flame = ["#a83a22", "#d4522e", "#f28a4a"];
    let gold = ["#b08a22", "#e0b83a", "#f8e07a"];
    let leaf = ["#2f5a34", "#4a7a40", "#7aa050"];
    for (x, y, s, cols) in [
        (1136.0, 1058.0, 28.0, flame),
        (1212.0, 1082.0, 30.0, leaf),
        (1346.0, 1108.0, 36.0, gold),
        (1402.0, 1118.0, 38.0, leaf),
        (1450.0, 1092.0, 34.0, flame),
        (1690.0, 1094.0, 38.0, gold),
        (1706.0, 1136.0, 44.0, leaf),
        (1700.0, 1216.0, 46.0, flame),
        (1650.0, 1264.0, 42.0, leaf),
        (1516.0, 1262.0, 40.0, gold),
        (1474.0, 1226.0, 36.0, leaf),
    ] {
        if inside(lawn, (x, y)) {
            small_tree(sc, x, y, s, cols, "");
            sc.taken.push([x - 8.0, y - 6.0, x + 8.0, y]);
        }
    }
    for (x, y) in [
        (cx - 132.0, cy + 26.0),
        (cx + 132.0, cy + 26.0),
        (1226.0, 1076.0),
        (150.0, 570.0),
        (350.0, 570.0),
    ] {
        bench(sc, x, y);
    }
    for (x, y) in [
        (1112.0, 1008.0),
        (1728.0, 1008.0),
        (1728.0, 1278.0),
        (cx - 90.0, cy + 44.0),
        (cx + 90.0, cy + 44.0),
        (60.0, 588.0),
        (446.0, 582.0),
    ] {
        gas_lamp(sc, x, y, true);
    }
    quiosque(sc, 1640.0, 1334.0, "#b8493a");
    quiosque(sc, 404.0, 552.0, "#3d6890");
    for (x, y, h) in [(250.0, 544.0, 230.0), (96.0, 524.0, 210.0)] {
        imperial_palm(sc, x, y, h);
    }
    sc.ground += &ell((250.0, 544.0), 30.0, 11.0, "#7a9a54");
}

/// A kiosk on the pavement: a small booth, its counter lit, under a striped tent roof.
fn quiosque(sc: &mut Scene, x: f32, y: f32, canvas: &str) {
    sc.blot((x + 28.0, y - 3.0), 36.0, 9.0);
    let mut s = String::new();
    box3(
        &mut s,
        x - 21.0,
        y,
        42.0,
        46.0,
        (-8.0, -10.0),
        "#2f5a4a",
        "#3d6e5a",
        "#2f5a4a",
    );
    s += &rect(x - 15.0, y - 38.0, 30.0, 18.0, &sc.glow.clone());
    s += &line_a(
        &format!("M{} {}v-18", n(x), n(y - 20.0)),
        "#2f5a4a",
        1.4,
        0.9,
    );
    s += &rect(x - 19.0, y - 21.0, 38.0, 4.0, "#e8d4a8");
    let (rx, ry, tip) = (34.0, y - 46.0, (x - 4.0, y - 86.0));
    s += &el(&fine_d(&[(x - rx, ry), (x + rx, ry), tip]), "#f3e8cc");
    let mut stripes = String::new();
    for i in (0..8).step_by(2) {
        let (a, b) = (
            x - rx + i as f32 * rx / 4.0,
            x - rx + (i + 1) as f32 * rx / 4.0,
        );
        let _ = write!(
            stripes,
            "M{} {}H{}L{} {}Z",
            n(a),
            n(ry),
            n(b),
            n(tip.0),
            n(tip.1)
        );
    }
    s += &el(&stripes, canvas);
    s += &rect(x - rx, ry - 1.0, rx * 2.0, 5.0, &dk(canvas, 0.2));
    s += &circ((tip.0, tip.1 - 3.0), 3.0, "#c9a24a");
    sc.taken.push([x - 24.0, y - 12.0, x + 24.0, y]);
    sc.put(y, s);
    note(
        y,
        Life::Hang {
            b: [x - rx, ry - 2.0, x + rx, ry + 8.0],
        },
    );
    note(
        y,
        Life::Lamp {
            x,
            y: y - 29.0,
            r: 16.0,
            fire: false,
        },
    );
}

/// An open tram car: dark green with yellow trim, benches across it, a canvas roof and the
/// trolley pole, standing with its wheels at `cy`.
fn tram_car(cx: f32, cy: f32) -> String {
    let mut car = String::new();
    box3(
        &mut car,
        cx - 90.0,
        cy - 14.0,
        180.0,
        22.0,
        (10.0, -16.0),
        "#2f5a3e",
        "#24442e",
        "#3a6a4a",
    );
    car += &rect(cx - 90.0, cy - 16.0, 180.0, 4.0, "#e8c44a");
    let mut bench = String::new();
    for k in 0..8 {
        let _ = write!(
            bench,
            "M{} {}v-18",
            n(cx - 80.0 + k as f32 * 22.0),
            n(cy - 18.0)
        );
    }
    car += &line(&bench, "#6a4a30", 4.0);
    car += &dash(
        &format!("M{} {}h180", n(cx - 90.0), n(cy - 64.0)),
        "#2f5a3e",
        60.0,
        3.0,
        19.0,
    );
    car += &el(
        &fine_d(&[
            (cx - 100.0, cy - 92.0),
            (cx + 100.0, cy - 92.0),
            (cx + 112.0, cy - 108.0),
            (cx - 88.0, cy - 108.0),
        ]),
        "#e8dcc0",
    );
    car += &rect(cx - 100.0, cy - 94.0, 200.0, 6.0, "#2f5a3e");
    car += &line(
        &format!("M{} {}l40 -22", n(cx), n(cy - 108.0)),
        "#2a2826",
        1.6,
    );
    car += &circ((cx - 60.0, cy + 2.0), 9.0, "#2a2826");
    car += &circ((cx + 60.0, cy + 2.0), 9.0, "#2a2826");
    car += &ell((cx + 70.0, cy - 60.0), 5.0, 6.0, "#ffe2a0");
    car
}

/// The Arches of Lapa: the old aqueduct on two tiers of whitewashed arches, the tram to Santa
/// Teresa crossing it.
fn lapa_arches(sc: &mut Scene, x0: f32, x1: f32, y: f32) {
    let (span, pier, h1, h2, top) = (46.0, 13.0, 86.0, 46.0, 156.0);
    let k = ((x1 - x0 - pier) / span) as usize;
    let x1 = x0 + k as f32 * span + pier;
    let (dx, dy) = (10.0, -15.0);
    let l = sc.light;
    let white = mix("#f6eedf", l.sun, 0.18);
    sc.cast(
        &[(x0, y), (x1, y), (x1 + dx, y + dy), (x0 + dx, y + dy)],
        top,
    );
    let mut s = String::new();
    // the thickness of the piers, seen through the openings
    let (ow, r) = (span - pier, (span - pier) / 2.0);
    let (uy0, uy1) = (y - h1 - 15.0, y - h1 - 15.0 - h2);
    let mut wall = format!("M{} {}H{}V{}H{}Z", n(x0), n(y), n(x1), n(y - top), n(x0));
    let mut inner = String::new();
    let mut rims = String::new();
    for i in 0..k {
        let ax = x0 + pier + i as f32 * span;
        for (base, crown) in [(y, y - h1), (uy0, uy1)] {
            let arch = format!(
                "M{} {}V{}A{} {} 0 0 1 {} {}V{}",
                n(ax),
                n(base),
                n(crown + r),
                n(r),
                n(r),
                n(ax + ow),
                n(crown + r),
                n(base)
            );
            wall += &arch;
            wall.push('Z');
            rims += &arch;
            let _ = write!(
                inner,
                "M{} {}l{} {}V{}Q{} {} {} {}Z",
                n(ax),
                n(base),
                n(dx),
                n(dy),
                n(crown + r + dy * 0.5),
                n(ax + dx * 0.4),
                n(crown + r * 0.5),
                n(ax),
                n(crown + r)
            );
        }
    }
    s += &el(&inner, &mix("#c9b8a8", l.shade, 0.3));
    s += &format!(r#"<path d="{wall}" fill="{white}" fill-rule="evenodd"/>"#);
    s += &line_a(&rims, "#b9a892", 1.4, 0.7);
    // the top, the end, the courses, the stains of two hundred rains
    s += &el(
        &fine_d(&[
            (x0, y - top),
            (x1, y - top),
            (x1 + dx, y - top + dy),
            (x0 + dx, y - top + dy),
        ]),
        &lt(&white, 0.35),
    );
    s += &el(
        &fine_d(&[
            (x1, y),
            (x1 + dx, y + dy),
            (x1 + dx, y - top + dy),
            (x1, y - top),
        ]),
        &mix("#c9b8a8", l.shade, 0.25),
    );
    s += &line_a(
        &format!(
            "M{} {}H{}M{} {}H{}",
            n(x0),
            n(y - h1 - 8.0),
            n(x1),
            n(x0),
            n(y - top + 7.0),
            n(x1)
        ),
        "#cdbca6",
        2.2,
        0.9,
    );
    let mut stains = String::new();
    for i in 0..=k {
        let px = x0 + i as f32 * span + pier * 0.5;
        if sc.rng.chance(0.6) {
            let _ = write!(
                stains,
                "M{} {}v{}",
                n(px + sc.rng.r(-3.0, 3.0)),
                n(y - top + 10.0),
                n(sc.rng.r(20.0, 60.0))
            );
        }
    }
    s += &line_a(&stains, "#8a7a6a", 3.0, 0.14);
    // the rails on its back, the wire, and a tram crossing
    let ty = y - top + dy * 0.5;
    s += &line(
        &format!("M{} {}H{}", n(x0), n(ty), n(x1 + 5.0)),
        "#5a524c",
        1.6,
    );
    let mut poles = String::new();
    for i in (1..k).step_by(3) {
        let _ = write!(
            poles,
            "M{} {}v-46",
            n(x0 + i as f32 * span + pier * 0.5),
            n(ty)
        );
    }
    s += &line(&poles, "#3a3836", 2.0);
    s += &line_a(
        &format!("M{} {}H{}", n(x0), n(ty - 44.0), n(x1)),
        "#2a2826",
        1.0,
        0.8,
    );
    let cx = x0 + (x1 - x0) * 0.62;
    s += &format!(
        r#"<g transform="translate({} {}) scale(.44)">{}</g>"#,
        n(cx),
        n(ty),
        tram_car(0.0, -4.0)
    );
    sc.taken.push([x0, y + dy, x1 + dx, y]);
    sc.keep.push(([x0.max(0.0), y - top - 50.0, x1, y], y));
    sc.put(y, s);
    note(
        y,
        Life::Lamp {
            x: cx + 31.0,
            y: ty - 30.0,
            r: 10.0,
            fire: false,
        },
    );
}

/// The tram: rails along its street to the end of the line by the garden, the overhead wire
/// on its poles, an open car waiting.
fn rio_tram(sc: &mut Scene) {
    let y = 1376.0;
    sc.ground += &line("M1590 1362H1960M1590 1378H1960", "#5a524c", 2.6);
    sc.ground += &line_a("M1590 1361H1960M1590 1377H1960", "#f2ece0", 1.0, 0.7);
    sc.ground += &rect(1582.0, 1356.0, 8.0, 26.0, "#6a4a30");
    let mut s = String::new();
    let mut poles = String::new();
    for x in [1612.0, 1790.0, 1930.0] {
        let _ = write!(poles, "M{} {}V{}", n(x), n(y - 26.0), n(y - 140.0));
    }
    s += &line(&poles, "#3a3836", 3.0);
    s += &line_a(&format!("M1600 {}H1960", n(y - 130.0)), "#2a2826", 1.2, 0.8);
    let (cx, cy) = (1790.0, y + 4.0);
    s += &tram_car(cx, cy);
    sc.blot((cx + 60.0, cy), 130.0, 16.0);
    sc.taken.push([1580.0, y - 30.0, 1940.0, y + 22.0]);
    sc.put(y + 6.0, s);
    note(
        y + 6.0,
        Life::Lamp {
            x: cx + 70.0,
            y: cy - 60.0,
            r: 14.0,
            fire: false,
        },
    );
}

/// The front on the bay: lamps along the avenue, palms before the old town, canoes drawn up
/// on the sand, sails and the ferry out on the water.
fn rio_shore(sc: &mut Scene, shore: &[P]) {
    let stops = sc.stops;
    let clear = |q: P| stops.iter().all(|st| dist(*st, q) > LAND + 24.0);
    // the old town's promenade: imperial palms in a line, lamps between them
    for (i, x) in [40.0, 170.0, 300.0].iter().enumerate() {
        let y = 912.0 + i as f32 * 9.0;
        imperial_palm(sc, *x, y, 222.0 + 24.0 * (i % 2) as f32);
        gas_lamp(sc, x + 64.0, y + 6.0, true);
    }
    // the avenue: lamps on the side of the town
    let s3 = sc.track.s_at(stops[2]);
    let mut s = 50.0;
    while s < s3 - 60.0 {
        let q = sc.track.map(s, HW + 17.0);
        if clear(q) && q.1 < 1440.0 {
            gas_lamp(sc, q.0, q.1, true);
        }
        s += 128.0;
    }
    // canoes on the sand, nets drying
    let mut k = 0;
    let mut s = 150.0;
    while s < s3 - 40.0 {
        let (p, t) = sc.track.at(s);
        let q = sc.track.map(s, -(HW + 36.0) - 5.0 * (k % 2) as f32);
        if stops.iter().all(|st| dist(*st, p) > 60.0) && q.1 < 1440.0 && k % 3 != 2 {
            beached(
                sc,
                q.0,
                q.1,
                1.1 + 0.1 * (k % 2) as f32,
                t.1.atan2(t.0) + if k % 2 == 0 { 0.16 } else { -0.12 },
            );
        }
        k += 1;
        s += 132.0;
    }
    for (k, (x, y, ang)) in [
        (96.0, 962.0, -0.1),
        (212.0, 970.0, 0.1),
        (330.0, 984.0, 0.2),
    ]
    .iter()
    .enumerate()
    {
        beached(sc, *x, *y, 1.15 + 0.1 * (k % 2) as f32, *ang);
    }
    net_rack(sc, 410.0, 990.0);
    // on the bay: fishing canoes under sail, and the ferry from Niterói coming in
    let end = shore[shore.len() - 1];
    let mut water: Vec<P> = shore.to_vec();
    water.extend([(end.0, 1700.0), (-20.0, 1700.0)]);
    steamship(sc, 870.0, 1436.0, 220.0, 1.0);
    for (x, y, k, sail) in [
        (800.0, 1262.0, 0.95, true),
        (1150.0, 1350.0, 0.9, true),
        (640.0, 1206.0, 0.85, false),
        (46.0, 1120.0, 0.85, true),
        (520.0, 1150.0, 0.8, false),
        (1010.0, 1300.0, 0.8, false),
    ] {
        if inside(&water, (x - 40.0, y)) && inside(&water, (x + 40.0, y)) {
            gozzo(sc, x, y, k, sail);
        }
    }
}

/// The sunset: a warm glow from the bay on the left, the lamps coming on.
fn rio_light(sc: &mut Scene) {
    let sun = sc.radb(
        (0.5, 0.5),
        0.5,
        &[
            (0.0, "#ffb880", 0.4),
            (0.5, "#ff9a70", 0.16),
            (1.0, "#ff9a70", 0.0),
        ],
    );
    sc.air += &ell((200.0, 1100.0), 1100.0, 800.0, &sun);
    let dusk = sc.lin(
        (0.0, 0.0),
        (0.0, 700.0),
        &[(0.0, "#6a4a7a", 0.3), (1.0, "#6a4a7a", 0.0)],
    );
    sc.air += &rect(0.0, 0.0, W, 700.0, &dusk);
}

/// A bandstand: a round platform, slender iron columns, a scalloped roof, lanterns.
fn bandstand(sc: &mut Scene, x: f32, y: f32) {
    if !sc.fits(
        [x - 80.0, y - 170.0, x + 80.0, y + 10.0],
        [x - 70.0, y - 30.0, x + 70.0, y + 10.0],
        0.0,
    ) {
        return;
    }
    sc.blot((x + 50.0, y - 4.0), 90.0, 18.0);
    let mut s = ell((x, y - 4.0), 70.0, 20.0, "#b8a898");
    s += &rect(x - 70.0, y - 22.0, 140.0, 18.0, "#e8dcc8");
    s += &ell((x, y - 22.0), 70.0, 20.0, "#f4ece0");
    s += &dash(
        &format!("M{} {}h140", n(x - 70.0), n(y - 13.0)),
        "#c8b8a0",
        18.0,
        3.0,
        5.0,
    );
    let mut cols = String::new();
    for k in 0..7 {
        let a = k as f32 / 6.0 * std::f32::consts::PI;
        let cx = x - 62.0 * a.cos();
        let _ = write!(cols, "M{} {}v-96", n(cx), n(y - 24.0 + 10.0 * a.sin()));
    }
    s += &line(&cols, "#2f4a3a", 3.0);
    s += &dash(
        &format!("M{} {}h124", n(x - 62.0), n(y - 50.0)),
        "#2f4a3a",
        18.0,
        1.5,
        5.0,
    );
    s += &el(
        &format!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
            n(x - 80.0),
            n(y - 118.0),
            n(x - 30.0),
            n(y - 150.0),
            n(x),
            n(y - 178.0),
            n(x + 30.0),
            n(y - 150.0),
            n(x + 80.0),
            n(y - 118.0)
        ),
        "#3a6a52",
    );
    s += &el(
        &format!(
            "M{} {}Q{} {} {} {}L{} {}Z",
            n(x),
            n(y - 178.0),
            n(x + 30.0),
            n(y - 150.0),
            n(x + 80.0),
            n(y - 118.0),
            n(x + 20.0),
            n(y - 118.0)
        ),
        "#2e5642",
    );
    let mut scallop = format!("M{} {}", n(x - 80.0), n(y - 118.0));
    for _ in 0..10 {
        scallop += "q8 9 16 0";
    }
    s += &line(&scallop, "#f4ece0", 3.0);
    s += &line(&format!("M{} {}v-16", n(x), n(y - 178.0)), "#c9a24a", 2.4);
    for k in [-50.0, 0.0, 50.0] {
        s += &halo(sc, (x + k, y - 100.0), 22.0, 0.7);
        s += &ell((x + k, y - 100.0), 4.0, 5.5, "#ffd98a");
    }
    sc.taken.push([x - 70.0, y - 30.0, x + 70.0, y + 10.0]);
    sc.keep.push(([x - 80.0, y - 180.0, x + 80.0, y], y + 10.0));
    sc.put(y, s);
    note(
        y,
        Life::Water {
            b: [x - 76.0, y - 36.0, x + 76.0, y + 6.0],
        },
    );
}

// ───────────────────────── region 4: Buenos Aires ─────────────────────────

/// The hotel's forecourt, opening onto the avenue beside the corner block.
const BA_COURT: [P; 6] = [
    (110.0, 736.0),
    (850.0, 736.0),
    (850.0, 664.0),
    (1300.0, 664.0),
    (1300.0, 884.0),
    (110.0, 884.0),
];

fn buenos_aires() -> String {
    let light = Light {
        shadow: (0.25, -0.06),
        shade: "#1e1a3a",
        shade_a: 0.22,
        sun: "#b8b0e0",
        front: 0.12,
        side: -1.0,
        lamps: 0.85,
    };
    let mut sc = Scene::new(4, light, "#868090");
    sc.lanes = false;
    ba_ground(&mut sc);
    ba_streets(&mut sc);
    adoquines(&mut sc);
    hotel(&mut sc);
    ba_corner(&mut sc);
    congress(&mut sc, 1660.0, 620.0);
    ba_plazas(&mut sc);
    ba_avenue(&mut sc);
    ba_tramway(&mut sc);
    ba_town(&mut sc);
    ba_trees(&mut sc);
    ba_light(&mut sc);
    sc.finish()
}

/// Pavements in the blue of dusk.
fn ba_ground(sc: &mut Scene) {
    let tones = ["#948e9c", "#7c7888", "#9a94a2", "#847e8e"];
    for i in 0..16 {
        let c = (sc.rng.r(-50.0, W + 50.0), sc.rng.r(-50.0, H + 50.0));
        let (rx, ry) = (sc.rng.r(120.0, 260.0), sc.rng.r(60.0, 130.0));
        sc.patch(c, rx, ry, tones[i % tones.len()], 0.5);
    }
    sc.flagstones(4.0, H, 24.0, 44.0, "#5a5666", 0.18);
}

/// The streets of the grid that show between the blocks, in dark setts: the street of the
/// tram and the cross streets.
fn ba_streets(sc: &mut Scene) {
    let setts = Paving {
        stone: "#5e5c6a",
        kerb: "#aaa6b4",
        joint: "#464452",
        course: 13.0,
    };
    let streets: [(&[P], f32); 4] = [
        (&[(940.0, BA_TRAM), (1990.0, BA_TRAM)], 72.0),
        (&[(834.0, 250.0), (834.0, 700.0)], 46.0),
        (&[(128.0, 250.0), (128.0, 760.0)], 44.0),
        (&[(1612.0, BA_TRAM), (1612.0, 1620.0)], 46.0),
    ];
    sc.streets(&streets, &setts);
    // the rails, and the lamplight lying along them
    let (y0, y1) = (BA_TRAM - 10.0, BA_TRAM + 8.0);
    sc.ground += &line(&format!("M1056 {y0}H1970M1056 {y1}H1970"), "#2c2a34", 3.0);
    sc.ground += &line_a(
        &format!("M1056 {}H1970M1056 {}H1970", y0 - 1.0, y1 - 1.0),
        "#d8d4e8",
        1.0,
        0.75,
    );
    sc.ground += &rect(1046.0, y0 - 6.0, 9.0, 30.0, "#3a2e2a");
    sc.ground += &line_a(&format!("M1000 {BA_TRAM}H1960"), "#ffd8a0", 50.0, 0.05);
}

/// Where the tram runs, below the forecourt and the plaza of the Congress.
const BA_TRAM: f32 = 1040.0;

/// Granite adoquines laid in rows between granite kerbs, the forecourt in pale slabs, the
/// landings in rings of setts with a brass rim.
fn adoquines(sc: &mut Scene) {
    let edging = Edging {
        kerb: 12.0,
        stone: "#b4b0aa",
        joint: "#6e6a66",
        every: 36.0,
        bed: "#2e2c34",
        lip: "#e6e2f0",
    };
    let full = [sc.track.full()];
    let squares = [BA_COURT.to_vec()];
    sc.pave_base(&edging, &squares, &full);
    sc.ground += &el(&poly_d(&BA_COURT, true), "#8a8492");
    flag_fill(
        sc,
        &BA_COURT,
        &["#a29cab", "#9c96a4", "#a8a2b0", "#9e98a7"],
        30.0,
        (40.0, 64.0),
    );
    let tones = ["#5a5866", "#4e4c5a", "#64626e", "#46444f", "#6c6a74"];
    setts(sc, full[0], &tones, "#c8c4dc");
    for st in sc.stops {
        ring_landing(
            sc,
            st,
            &[
                (14.0, 30.0, 8, 0.0),
                (30.0, 46.0, 12, 0.5),
                (46.0, 58.0, 16, 0.0),
                (58.0, LAND, 20, 0.5),
            ],
            &tones,
            edging.bed,
            "#6c6a74",
        );
        sc.ground += &format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#c9a24a" stroke-width="2.4"/>"##,
            n(st.0),
            n(st.1),
            n(LAND - 6.0)
        );
    }
    sc.pave_edges(&edging, &squares, &full);
    // the lamplight pooling on the stones
    let d = sc.track.stroke_d();
    sc.ground += &line_a(&d, "#ffd8a0", HW * 1.2, 0.06);
    sc.taken.push([110.0, 664.0, 1300.0, 884.0]);
    sc.keep.push(([110.0, 130.0, 860.0, 1000.0], 1000.0));
}

/// The stone body of a Beaux-Arts building: the shaded side with its lit windows, a
/// rusticated ground floor of lit arches (but for the bays `door`, left for an entrance),
/// pilasters, tall windows with continuous iron balconies on the floors `balc`, a heavy
/// cornice and a balustrade. Registers the cast shadow and the footprint.
fn beaux_arts(sc: &mut Scene, b: &House, door: (u32, u32), balc: &[u32]) -> String {
    let (dx, dy) = b.depth();
    let (x0, x1, yb, yt) = (b.x, b.x + b.w, b.y, b.y - b.h);
    sc.cast(
        &[(x0, yb), (x1, yb), (x1 + dx, yb + dy), (x0 + dx, yb + dy)],
        b.h + 50.0,
    );
    sc.taken.push(b.foot());
    let l = sc.light;
    let glow = sc.glow.clone();
    let gf = yb - b.h * 0.24;
    let fh = (gf - 8.0 - yt - 36.0) / (b.floors - 1) as f32;
    let mut s = String::new();
    // the side in the blue shade
    let sx = if dx > 0.0 { x1 } else { x0 };
    s += &el(
        &poly_d(
            &[(sx, yb), (sx + dx, yb + dy), (sx + dx, yt + dy), (sx, yt)],
            true,
        ),
        &mix(b.wall, l.shade, 0.35),
    );
    let mut lit = String::new();
    let mut dark = String::new();
    for fl in 0..b.floors {
        let (top, wh) = if fl == 0 {
            (gf + 12.0, yb - gf - 24.0)
        } else {
            (gf - 8.0 - fl as f32 * fh + 10.0, fh - 24.0)
        };
        for k in [0.3, 0.64] {
            let (wx, wy) = (sx + dx * k, top + dy * k);
            let to = if sc.rng.chance(l.lamps) {
                &mut lit
            } else {
                &mut dark
            };
            let _ = write!(
                to,
                "M{} {}l{} {}v{}l{} {}Z",
                n(wx),
                n(wy),
                n(dx * 0.12),
                n(dy * 0.12),
                n(wh),
                n(-dx * 0.12),
                n(-dy * 0.12)
            );
        }
    }
    s += &el(&lit, &glow);
    s += &el(&dark, &dk(&mix(b.wall, l.shade, 0.35), 0.5));
    // the front, lit warmer near the entrance lamps
    let fw = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, &mix(b.wall, "#ffd8a8", 0.1), 1.0),
            (1.0, &mix(b.wall, l.shade, 0.1), 1.0),
        ],
    );
    s += &rect(x0, yt, b.w, b.h, &fw);
    // rusticated ground floor with lit arches
    let mut rust = String::new();
    let mut y = gf + 15.0;
    while y < yb - 4.0 {
        let _ = write!(rust, "M{} {}H{}", n(x0), n(y), n(x1));
        y += 15.0;
    }
    s += &line_a(&rust, &dk(b.wall, 0.25), 1.4, 0.7);
    let bw = b.w / b.bays as f32;
    let aw = (bw * 0.56).min(36.0);
    let ah = (yb - gf) * 0.7;
    let mut arches = String::new();
    let mut keys = String::new();
    for i in 0..b.bays {
        if (door.0..=door.1).contains(&i) {
            continue;
        }
        let cx = x0 + (i as f32 + 0.5) * bw;
        let _ = write!(
            arches,
            "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
            n(cx - aw / 2.0),
            n(yb - 6.0),
            n(yb - 6.0 - ah + aw / 2.0),
            n(aw / 2.0),
            n(aw / 2.0),
            n(aw),
            n(yb - 6.0)
        );
        let _ = write!(keys, "M{} {}h8l-1 9h-6Z", n(cx - 4.0), n(yb - 9.0 - ah));
    }
    s += &rect(x0, yb - 8.0, b.w, 8.0, &dk(b.wall, 0.3));
    s += &el(&arches, &glow);
    s += &el(&keys, b.trim);
    s += &rect(x0 - 6.0, gf - 8.0, b.w + 12.0, 10.0, b.trim);
    // pilasters between the bays
    let mut pil = String::new();
    for i in 0..=b.bays {
        let _ = write!(
            pil,
            "M{} {}V{}",
            n(x0 + i as f32 * bw),
            n(yt + 36.0),
            n(gf - 8.0)
        );
    }
    s += &line(&pil, &lt(b.wall, 0.4), 5.0);
    // the upper floors
    let ww = (bw * 0.46).min(28.0);
    let iron = "#24222a";
    for fl in 1..b.floors {
        let top = gf - 8.0 - fl as f32 * fh;
        for i in 0..b.bays {
            let cx = x0 + (i as f32 + 0.5) * bw;
            window(
                sc,
                &mut s,
                cx - ww / 2.0,
                top + 10.0,
                ww,
                fh - 24.0,
                b.trim,
                "",
                false,
            );
        }
        if balc.contains(&fl) {
            let y = top + fh - 10.0;
            s += &rect(x0 + 3.0, y, b.w - 6.0, 5.0, &dk(b.trim, 0.2));
            s += &dash(
                &format!("M{} {}H{}", n(x0 + 6.0), n(y - 6.0), n(x1 - 6.0)),
                iron,
                12.0,
                1.2,
                3.0,
            );
            s += &line(
                &format!("M{} {}H{}", n(x0 + 4.0), n(y - 12.0), n(x1 - 4.0)),
                iron,
                1.8,
            );
            for i in (1..b.bays).step_by(3) {
                pot_plant(sc, &mut s, x0 + i as f32 * bw, y, 0.8, "#c8323a");
            }
        }
    }
    s += &rect(x0, yt + 36.0, b.w, gf - yt - 36.0, &sc.ao.clone());
    // cornice, dentils and balustrade
    s += &rect(x0 - 12.0, yt + 18.0, b.w + 24.0, 14.0, b.trim);
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 10.0), n(yt + 34.0), n(x1 + 10.0)),
        &dk(b.trim, 0.25),
        4.0,
        3.0,
        4.0,
    );
    s += &dash(
        &format!("M{} {}H{}", n(x0 - 8.0), n(yt + 10.0), n(x1 + 8.0)),
        b.trim,
        13.0,
        3.0,
        5.0,
    );
    s += &rect(x0 - 12.0, yt, b.w + 24.0, 5.0, b.trim);
    s
}

/// A slate mansard over `b`: the steep lower slope `h` high, the zinc deck above, the side
/// slope in shade, iron cresting along the top.
fn mansard(sc: &mut Scene, b: &House, h: f32) -> String {
    let (dx, dy) = b.depth();
    let (x0, x1, yt) = (b.x, b.x + b.w, b.y - b.h);
    let l = sc.light;
    let (a, e) = ((x0 - 4.0, yt), (x1 + 4.0, yt));
    let (c, d) = ((x1 - 16.0, yt - h), (x0 + 16.0, yt - h));
    let back = |p: P| (p.0 + dx * 0.86, p.1 + dy * 0.86);
    let mut s = el(
        &poly_d(&[d, c, back(c), back(d)], true),
        &mix(b.tile, "#9aa0b4", 0.35),
    );
    let (e0, e1) = if dx > 0.0 { (e, c) } else { (a, d) };
    s += &el(
        &poly_d(&[e0, (e0.0 + dx, e0.1 + dy), back(e1), e1], true),
        &mix(b.tile, l.shade, 0.3),
    );
    let front = [a, e, c, d];
    s += &el(&poly_d(&front, true), &mix(b.tile, l.sun, l.front));
    s += &line_a(
        &quad_lines(front, (b.w / 12.0) as usize, 0),
        &dk(b.tile, 0.45),
        1.0,
        0.45,
    );
    s += &line(&poly_d(&[d, c], false), &lt(b.tile, 0.3), 2.0);
    s += &dash(
        &format!("M{} {}H{}", n(d.0), n(d.1 - 5.0), n(c.0)),
        "#1e1e24",
        10.0,
        1.2,
        4.0,
    );
    s += &line(
        &format!("M{} {}H{}", n(d.0), n(d.1 - 10.0), n(c.0)),
        "#1e1e24",
        1.4,
    );
    s
}

/// A dome on a drum of lit windows, with a lantern and a finial: base at (`x`, `y`), `k`
/// its scale, `dome` the colour of its slates or copper.
fn cupola(sc: &mut Scene, x: f32, y: f32, k: f32, dome: &'static str) -> String {
    let key = format!("dome{dome}");
    let dg = match sc.syms.get(&key) {
        Some(g) => g.clone(),
        None => {
            let g = sc.linb(
                (0.0, 0.0),
                (1.0, 0.0),
                &[
                    (0.0, &lt(dome, 0.25), 1.0),
                    (0.4, dome, 1.0),
                    (1.0, &dk(dome, 0.5), 1.0),
                ],
            );
            sc.syms.insert(key, g.clone());
            g
        }
    };
    let drum = "#e8dcc4";
    let mut s = format!(
        r#"<g transform="translate({} {}) scale({})">"#,
        n(x),
        n(y),
        f(k)
    );
    s += &rect(-40.0, -56.0, 80.0, 56.0, drum);
    s += &rect(12.0, -56.0, 28.0, 56.0, &mix(drum, sc.light.shade, 0.3));
    s += &el(
        "M-31 -10v-28a6 6 0 0 1 12 0v28ZM-6 -10v-28a6 6 0 0 1 12 0v28ZM19 -10v-28a6 6 0 0 1 12 0v28Z",
        &sc.glow.clone(),
    );
    s += &rect(-46.0, -64.0, 92.0, 9.0, "#f4ecdc");
    s += &el(
        "M-42 -64C-42 -116 -10 -128 0 -130C10 -128 42 -116 42 -64Z",
        &dg,
    );
    s += &line_a(
        "M-20 -64Q-17 -116 0 -130M20 -64Q17 -116 0 -130M0 -64V-130",
        "#c9a24a",
        1.6,
        0.7,
    );
    s += &rect(-6.0, -150.0, 12.0, 20.0, &sc.glow.clone());
    s += &el("M-9 -150q9 -11 18 0Z", "#c9a24a");
    s += &line("M0 -158v-12", "#c9a24a", 2.4);
    s += "</g>";
    s
}

/// A flag on its staff, rising from (`x`, `y`): the sky-blue and white of Argentina with
/// its golden sun, or the hotel's own burgundy and gold.
fn ba_flag(x: f32, y: f32, hotel: bool) -> String {
    let mut s = line(&format!("M{} {}v-58", n(x), n(y)), "#2a2826", 2.0);
    let fy = y - 56.0;
    note(
        y + 300.0,
        Life::Flag {
            b: [x, fy - 3.0, x + 48.0, fy + 30.0],
            dir: 1.0,
        },
    );
    let wave = |top: f32, h: f32| {
        format!(
            "M{} {}q12 -5 24 0t24 0v{}q-12 -5 -24 0t-24 0Z",
            n(x),
            n(fy + top),
            n(h)
        )
    };
    if hotel {
        s += &el(&wave(0.0, 28.0), "#7a1e2c");
        s += &el(&wave(11.0, 6.0), "#d8b048");
    } else {
        s += &el(&wave(0.0, 28.0), "#75aadb");
        s += &el(&wave(9.5, 9.0), "#f4f0e4");
        s += &circ((x + 24.0, fy + 14.0), 3.0, "#e8b830");
    }
    s
}

/// The Grand Hotel: a Beaux-Arts palace of five floors under a slate mansard with dormers
/// and oculi, a dome over the centre and a cupola at each corner flying flags, a pediment
/// with a gilded crest, banners on the facade, and the entrance.
fn hotel(sc: &mut Scene) {
    let b = House {
        x: 160.0,
        y: 736.0,
        w: 640.0,
        h: 320.0,
        d: 240.0,
        wall: "#e2d4bc",
        trim: "#f4ecdc",
        roof: Roof::Flat,
        tile: "#3e4256",
        floors: 5,
        bays: 11,
        shutter: "",
    };
    let (x0, yb, yt) = (b.x, b.y, b.y - b.h);
    let cx = x0 + b.w / 2.0;
    let bw = b.w / b.bays as f32;
    let mut s = beaux_arts(sc, &b, (4, 6), &[1, 4]);
    let mh = 72.0;
    s += &mansard(sc, &b, mh);
    // round-headed dormers on the lower slope, oculi between them
    let mut dorm = String::new();
    let mut lights = String::new();
    for i in 0..b.bays {
        if (4..=6).contains(&i) {
            continue;
        }
        let ex = x0 + (i as f32 + 0.5) * bw;
        if i % 2 == 0 {
            let _ = write!(
                dorm,
                "M{} {}v-30a16 16 0 0 1 32 0v30Z",
                n(ex - 16.0),
                n(yt - 4.0)
            );
            let _ = write!(
                lights,
                "M{} {}v-24a10 10 0 0 1 20 0v24Z",
                n(ex - 10.0),
                n(yt - 8.0)
            );
        } else {
            let _ = write!(dorm, "M{} {}a10 10 0 1 1 0.1 0Z", n(ex), n(yt - 58.0));
            let _ = write!(lights, "M{} {}a6 6 0 1 1 0.1 0Z", n(ex), n(yt - 54.0));
        }
    }
    s += &el(&dorm, b.trim);
    s += &el(&lights, &sc.glow.clone());
    // the central dome behind a segmental pediment
    s += &cupola(sc, cx + 10.0, yt - mh + 22.0, 1.0, "#4a4e66");
    let pw = bw * 3.0 + 30.0;
    s += &el(
        &format!(
            "M{} {}a{} 44 0 0 1 {} 0Z",
            n(cx - pw / 2.0),
            n(yt + 4.0),
            n(pw / 2.0),
            n(pw)
        ),
        b.trim,
    );
    s += &el(
        &format!(
            "M{} {}a{} 32 0 0 1 {} 0Z",
            n(cx - pw / 2.0 + 14.0),
            n(yt),
            n(pw / 2.0 - 14.0),
            n(pw - 28.0)
        ),
        &dk(b.wall, 0.06),
    );
    s += &ell((cx, yt - 14.0), 13.0, 15.0, "#c9a24a");
    s += &ell((cx, yt - 14.0), 8.0, 10.0, "#7a1e2c");
    s += &line_a(
        &format!(
            "M{} {}q-14 4 -22 -8M{} {}q14 4 22 -8",
            n(cx - 12.0),
            n(yt - 6.0),
            n(cx + 12.0),
            n(yt - 6.0)
        ),
        "#c9a24a",
        3.0,
        0.9,
    );
    // the corner cupolas with their flags
    for (k, x) in [x0 + 44.0, x0 + b.w - 44.0].into_iter().enumerate() {
        s += &cupola(sc, x, yt - mh + 6.0, 0.72, "#4a4e66");
        s += &ba_flag(x, yt - mh + 6.0 - 168.0 * 0.72, k == 1);
    }
    // long banners on the pilasters beside the middle bays
    let gf = yb - b.h * 0.24;
    for x in [x0 + 4.0 * bw, x0 + 7.0 * bw] {
        let (y0, y1) = (gf - 150.0, gf - 40.0);
        s += &el(
            &format!(
                "M{} {}H{}V{}l-11 -10l-11 10Z",
                n(x - 11.0),
                n(y0),
                n(x + 11.0),
                n(y1),
            ),
            "#7a1e2c",
        );
        s += &line_a(
            &format!(
                "M{} {}V{}M{} {}V{}",
                n(x - 7.0),
                n(y0 + 2.0),
                n(y1 - 6.0),
                n(x + 7.0),
                n(y0 + 2.0),
                n(y1 - 6.0)
            ),
            "#d8b048",
            1.4,
            0.9,
        );
        s += &circ((x, y0 + 30.0), 5.5, "#d8b048");
        s += &rect(x - 14.0, y0 - 3.0, 28.0, 4.0, "#c9a24a");
    }
    sc.put(b.y, s);
    hotel_entrance(sc, cx, yb);
}

/// The entrance: the steps with the red carpet, brass stanchions and red ropes, stone urns
/// of flowers, the glass-and-iron canopy with its brass lamps over the lit doors, and a motor
/// car waiting.
fn hotel_entrance(sc: &mut Scene, cx: f32, yb: f32) {
    let mut s = String::new();
    // the doors, ablaze
    s += &halo(sc, (cx, yb - 40.0), 190.0, 0.55);
    s += &rect(cx - 72.0, yb - 76.0, 144.0, 76.0, "#4a3424");
    s += &rect(cx - 64.0, yb - 70.0, 128.0, 70.0, &sc.glow.clone());
    s += &line_a(
        &format!(
            "M{} {}V{}M{} {}V{}M{} {}V{}M{} {}H{}",
            n(cx - 32.0),
            n(yb),
            n(yb - 70.0),
            n(cx),
            n(yb),
            n(yb - 70.0),
            n(cx + 32.0),
            n(yb),
            n(yb - 70.0),
            n(cx - 64.0),
            n(yb - 50.0),
            n(cx + 64.0)
        ),
        "#8a5a2a",
        2.2,
        0.9,
    );
    // steps
    for k in 0..4 {
        let (sw, y) = (180.0 + k as f32 * 16.0, yb + k as f32 * 6.0);
        s += &rect(cx - sw / 2.0, y, sw, 2.5, "#ece4d4");
        s += &rect(cx - sw / 2.0, y + 2.5, sw, 3.5, "#b8ac9c");
    }
    // the red carpet down the steps and across the forecourt
    s += &el(
        &format!("M{} {}h56l8 122h-72Z", n(cx - 28.0), n(yb)),
        "#a8202a",
    );
    s += &line_a(
        &format!(
            "M{} {}l-8 122M{} {}l8 122",
            n(cx - 28.0),
            n(yb),
            n(cx + 28.0),
            n(yb)
        ),
        "#e8b84a",
        2.0,
        0.9,
    );
    // the canopy: a glass roof on iron ribs, its fringe lit with bulbs, on two iron columns
    let (back, front) = (yb - 98.0, yb - 54.0);
    let roof = [
        (cx - 112.0, front),
        (cx + 112.0, front),
        (cx + 98.0, back),
        (cx - 98.0, back),
    ];
    s += &el(&poly_d(&roof, true), "#7c86a6");
    s += &line_a(&quad_lines(roof, 9, 0), "#24222a", 1.6, 0.85);
    s += &line_a(
        &format!("M{} {}H{}", n(cx - 104.0), n(back + 22.0), n(cx + 104.0)),
        "#24222a",
        1.2,
        0.6,
    );
    s += &line(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(cx - 106.0),
            n(front + 6.0),
            n(yb + 44.0),
            n(cx + 106.0),
            n(front + 6.0),
            n(yb + 44.0)
        ),
        "#24222a",
        4.0,
    );
    s += &rect(cx - 114.0, front - 2.0, 228.0, 9.0, "#2a2830");
    s += &rect(cx - 114.0, front - 2.0, 228.0, 2.5, "#c9a24a");
    s += &dash(
        &format!("M{} {}H{}", n(cx - 110.0), n(front + 11.0), n(cx + 110.0)),
        "#2a2830",
        8.0,
        2.0,
        5.0,
    );
    let mut bulbs = String::new();
    let mut x = cx - 104.0;
    while x < cx + 106.0 {
        let _ = write!(bulbs, "M{} {}h0", n(x), n(front + 3.0));
        x += 13.0;
    }
    s += &line(&bulbs, "#ffe8b0", 3.2);
    for x in [cx - 106.0, cx + 106.0] {
        s += &halo(sc, (x, front + 26.0), 42.0, 0.8);
        s += &el(
            &format!("M{} {}h14l-3 18h-8Z", n(x - 7.0), n(front + 14.0)),
            "#ffe2a0",
        );
        s += &rect(x - 8.0, front + 12.0, 16.0, 3.0, "#c9a24a");
    }
    // brass stanchions and red ropes along the carpet
    let mut posts = String::new();
    let mut ropes = String::new();
    for side in [-1.0, 1.0] {
        let mut prev: Option<P> = None;
        for k in 0..4 {
            let p = (
                cx + side * (46.0 + k as f32 * 3.0),
                yb + 36.0 + k as f32 * 27.0,
            );
            let _ = write!(posts, "M{} {}v-24", n(p.0), n(p.1));
            if let Some(q) = prev {
                let _ = write!(
                    ropes,
                    "M{} {}Q{} {} {} {}",
                    n(q.0),
                    n(q.1 - 20.0),
                    n((q.0 + p.0) / 2.0),
                    n((q.1 + p.1) / 2.0 - 10.0),
                    n(p.0),
                    n(p.1 - 20.0)
                );
            }
            prev = Some(p);
        }
    }
    s += &line(&posts, "#c9a24a", 3.4);
    s += &line(&ropes, "#a8202a", 2.4);
    // stone urns of geraniums either side of the steps
    for x in [cx - 150.0, cx + 150.0] {
        let y = yb + 30.0;
        s += &rect(x - 12.0, y - 24.0, 24.0, 24.0, "#d8d0c4");
        s += &el(
            &format!("M{} {}h36l-8 20h-20Z", n(x - 18.0), n(y - 44.0)),
            "#ece6dc",
        );
        s += &ell((x, y - 48.0), 22.0, 12.0, "#3e5a34");
        s += &line(
            &format!(
                "M{} {}h0M{} {}h0M{} {}h0M{} {}h0M{} {}h0",
                n(x - 12.0),
                n(y - 50.0),
                n(x - 4.0),
                n(y - 56.0),
                n(x + 6.0),
                n(y - 52.0),
                n(x + 13.0),
                n(y - 48.0),
                n(x),
                n(y - 46.0)
            ),
            "#d8323a",
            6.0,
        );
    }
    sc.put(yb + 1.0, s);
    automobile(sc, cx + 262.0, yb + 126.0, -1.0);
    automobile(sc, cx + 640.0, yb + 64.0, -1.0);
}

/// A 1920s town car: maroon coachwork under a black roof, a long bonnet behind a brass
/// radiator, sweeping black wings over spoked wheels, a spare wheel at the back, its lamps
/// lit. `dir` is the way it faces.
fn automobile(sc: &mut Scene, x: f32, y: f32, dir: f32) {
    sc.blot((x + 16.0, y - 2.0), 118.0, 14.0);
    sc.soft += &ell_a((x + 170.0 * dir, y + 4.0), 74.0, 13.0, "#ffe0a0", 0.2);
    let u = |k: f32| x + k * dir;
    let shape = |pts: &[(f32, f32)]| {
        poly_d(
            &pts.iter().map(|&(k, h)| (u(k), y + h)).collect::<Vec<P>>(),
            true,
        )
    };
    let black = "#18161c";
    let body = "#6a1e2a";
    // cabin, body and bonnet
    let mut s = el(
        &shape(&[
            (-92.0, -34.0),
            (-97.0, -58.0),
            (-86.0, -63.0),
            (-84.0, -100.0),
            (-76.0, -106.0),
            (22.0, -106.0),
            (28.0, -100.0),
            (32.0, -63.0),
            (88.0, -60.0),
            (93.0, -54.0),
            (93.0, -36.0),
            (34.0, -32.0),
        ]),
        body,
    );
    s += &el(
        &shape(&[
            (-85.0, -99.0),
            (-76.0, -108.0),
            (22.0, -108.0),
            (29.0, -99.0),
        ]),
        black,
    );
    let glass = shape(&[
        (-77.0, -96.0),
        (-56.0, -96.0),
        (-56.0, -70.0),
        (-77.0, -70.0),
    ]) + &shape(&[(-50.0, -96.0), (-8.0, -96.0), (-8.0, -70.0), (-50.0, -70.0)])
        + &shape(&[(-2.0, -96.0), (23.0, -96.0), (26.0, -70.0), (-2.0, -70.0)]);
    s += &el(&glass, "#2e3448");
    s += &line_a(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(u(-44.0)),
            n(y - 72.0),
            n(u(-28.0)),
            n(y - 94.0),
            n(u(2.0)),
            n(y - 72.0),
            n(u(16.0)),
            n(y - 94.0)
        ),
        "#9aa8c8",
        2.0,
        0.5,
    );
    s += &line_a(
        &format!(
            "M{} {}V{}M{} {}V{}",
            n(u(-52.0)),
            n(y - 64.0),
            n(y - 36.0),
            n(u(-5.0)),
            n(y - 64.0),
            n(y - 36.0)
        ),
        black,
        1.2,
        0.6,
    );
    s += &line_a(
        &format!("M{} {}H{}", n(u(-97.0)), n(y - 63.0), n(u(90.0))),
        "#c9a24a",
        1.6,
        0.9,
    );
    let mut louvres = String::new();
    for k in 0..7 {
        let _ = write!(
            louvres,
            "M{} {}v12",
            n(u(42.0 + k as f32 * 6.0)),
            n(y - 56.0)
        );
    }
    s += &line_a(&louvres, black, 1.3, 0.6);
    s += &ell((u(-101.0), y - 48.0), 5.0, 18.0, black);
    // wheels under sweeping wings, the running board between
    for k in [-60.0, 62.0] {
        let c = (u(k), y - 20.0);
        s += &circ(c, 20.0, "#141418");
        s += &circ(c, 14.0, "#cdbf9c");
        let mut sp = String::new();
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            let _ = write!(
                sp,
                "M{} {}l{} {}",
                n(c.0),
                n(c.1),
                n(a.cos() * 13.0),
                n(a.sin() * 13.0)
            );
        }
        s += &line(&sp, "#6a5440", 1.2);
        s += &circ(c, 3.5, "#c9a24a");
    }
    let wing = |a: f32, b: f32| {
        let m = (a + b) / 2.0;
        format!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
            n(u(a)),
            n(y - 27.0),
            n(u(a + 2.0)),
            n(y - 46.0),
            n(u(m - 14.0)),
            n(y - 49.0),
            n(u(m)),
            n(y - 49.0),
            n(u(m + 16.0)),
            n(y - 49.0),
            n(u(b - 2.0)),
            n(y - 42.0),
            n(u(b)),
            n(y - 27.0)
        )
    };
    s += &el(&(wing(-90.0, -30.0) + &wing(34.0, 98.0)), black);
    s += &line(
        &format!("M{} {}H{}", n(u(-34.0)), n(y - 28.0), n(u(38.0))),
        black,
        4.5,
    );
    // radiator and lamps
    s += &rect(u(88.0).min(u(96.0)), y - 66.0, 8.0, 32.0, "#c9a24a");
    s += &circ((u(-97.0), y - 40.0), 2.5, "#e04030");
    let lamp = (u(100.0), y - 52.0);
    s += &halo(sc, lamp, 56.0, 0.8);
    s += &circ(lamp, 7.5, "#2a2830");
    s += &circ(lamp, 5.5, "#fff4d0");
    sc.taken.push([x - 112.0, y - 20.0, x + 112.0, y + 4.0]);
    sc.keep
        .push(([x - 100.0, y - 108.0, x + 100.0, y - 24.0], y));
    sc.put(y, s);
}

/// The block between the hotel and the avenue, with a dome on its corner.
fn ba_corner(sc: &mut Scene) {
    let b = House {
        x: 870.0,
        y: 650.0,
        w: 130.0,
        h: 188.0,
        d: 130.0,
        wall: "#d8c8b2",
        trim: "#f2eadc",
        roof: Roof::Hip(28.0),
        tile: "#3e4256",
        floors: 4,
        bays: 3,
        shutter: "",
    };
    if !sc.fits(b.vis(), b.foot(), 0.0) {
        return;
    }
    let mut s = house(sc, &b);
    sc.taken.push(b.foot());
    s += &cupola(sc, b.x + 28.0, b.y - b.h - 2.0, 0.55, "#4a4e66");
    sc.put(b.y, s);
}

/// The Palace of the Congress: a long Beaux-Arts front with a columned portico up a flight
/// of steps, and the great green dome on its drum of columns.
fn congress(sc: &mut Scene, cx: f32, yb: f32) {
    let wall = "#d0c8bc";
    let trim = "#ece4d8";
    let b = House {
        x: cx - 230.0,
        y: yb,
        w: 460.0,
        h: 180.0,
        d: 220.0,
        wall,
        trim,
        roof: Roof::Flat,
        tile: "#767c8c",
        floors: 3,
        bays: 13,
        shutter: "",
    };
    let (dx, dy) = b.depth();
    let yt = yb - b.h;
    let mut s = beaux_arts(sc, &b, (5, 7), &[1]);
    let roof = [
        (b.x, yt),
        (b.x + b.w, yt),
        (b.x + b.w + dx, yt + dy),
        (b.x + dx, yt + dy),
    ];
    s += &el(&poly_d(&roof, true), b.tile);
    s += &line_a(&quad_lines(roof, 18, 0), &dk(b.tile, 0.3), 1.0, 0.4);
    // a small copper dome over each end of the front
    for x in [b.x + 36.0, b.x + b.w - 36.0] {
        s += &cupola(sc, x + dx * 0.1, yt + dy * 0.1 + 4.0, 0.6, "#4e8a78");
    }
    // the dome on its drum of columns, at the middle of the roof
    let (mx, base) = (cx + dx * 0.5, yt + dy * 0.5 + 10.0);
    s += &rect(mx - 100.0, base - 12.0, 200.0, 12.0, trim);
    s += &rect(mx - 92.0, base - 72.0, 184.0, 60.0, wall);
    s += &rect(mx - 86.0, base - 68.0, 172.0, 54.0, &sc.glow.clone());
    let mut cols = String::new();
    for i in 0..9 {
        let _ = write!(
            cols,
            "M{} {}v-58",
            n(mx - 84.0 + i as f32 * 21.0),
            n(base - 12.0)
        );
    }
    s += &line(&cols, trim, 8.0);
    s += &rect(mx - 100.0, base - 84.0, 200.0, 12.0, trim);
    let dg = sc.linb(
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#7ab4a0", 1.0),
            (0.45, "#4e8a78", 1.0),
            (1.0, "#24483e", 1.0),
        ],
    );
    s += &el(
        &format!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
            n(mx - 96.0),
            n(base - 84.0),
            n(mx - 96.0),
            n(base - 190.0),
            n(mx - 28.0),
            n(base - 212.0),
            n(mx),
            n(base - 214.0),
            n(mx + 28.0),
            n(base - 212.0),
            n(mx + 96.0),
            n(base - 190.0),
            n(mx + 96.0),
            n(base - 84.0)
        ),
        &dg,
    );
    let mut ribs = String::new();
    for k in 1..8 {
        let xr = mx - 96.0 + 192.0 * k as f32 / 8.0;
        let _ = write!(
            ribs,
            "M{} {}Q{} {} {} {}",
            n(xr),
            n(base - 84.0),
            n(mx + (xr - mx) * 0.95),
            n(base - 190.0),
            n(mx),
            n(base - 214.0)
        );
    }
    s += &line_a(&ribs, "#d8e8e0", 2.0, 0.5);
    s += &rect(mx - 14.0, base - 250.0, 28.0, 38.0, &sc.glow.clone());
    s += &line(
        &format!(
            "M{} {}v-38M{} {}v-38",
            n(mx - 14.0),
            n(base - 212.0),
            n(mx + 14.0),
            n(base - 212.0)
        ),
        trim,
        4.0,
    );
    s += &el(
        &format!("M{} {}q18 -24 36 0Z", n(mx - 18.0), n(base - 250.0)),
        "#4e8a78",
    );
    s += &line(
        &format!("M{} {}v-22", n(mx), n(base - 262.0)),
        "#c9a24a",
        3.0,
    );
    s += &halo(sc, (mx, base - 240.0), 56.0, 0.5);
    // the portico: steps, columns, a pediment with a gilded crest
    let (pw, ph) = (190.0, 150.0);
    s += &rect(
        cx - pw / 2.0,
        yb - ph,
        pw,
        ph,
        &mix(wall, sc.light.shade, 0.35),
    );
    s += &rect(
        cx - pw / 2.0 + 16.0,
        yb - ph + 34.0,
        pw - 32.0,
        ph - 34.0,
        &sc.glow.clone(),
    );
    for k in 0..4 {
        let w = pw + 30.0 + k as f32 * 18.0;
        s += &rect(cx - w / 2.0, yb + k as f32 * 6.0, w, 2.5, "#e4dcd0");
        s += &rect(cx - w / 2.0, yb + 2.5 + k as f32 * 6.0, w, 3.5, "#aca498");
    }
    let mut cols = String::new();
    for i in 0..6 {
        let _ = write!(
            cols,
            "M{} {}V{}",
            n(cx - 80.0 + i as f32 * 32.0),
            n(yb),
            n(yb - ph + 22.0)
        );
    }
    s += &line(&cols, trim, 13.0);
    s += &line_a(&cols, &mix(wall, sc.light.shade, 0.2), 4.0, 0.6);
    s += &rect(cx - pw / 2.0 - 6.0, yb - ph, pw + 12.0, 22.0, trim);
    s += &el(
        &poly_d(
            &[
                (cx - pw / 2.0 - 10.0, yb - ph),
                (cx, yb - ph - 48.0),
                (cx + pw / 2.0 + 10.0, yb - ph),
            ],
            true,
        ),
        trim,
    );
    s += &el(
        &poly_d(
            &[
                (cx - pw / 2.0 + 14.0, yb - ph - 6.0),
                (cx, yb - ph - 38.0),
                (cx + pw / 2.0 - 14.0, yb - ph - 6.0),
            ],
            true,
        ),
        &dk(trim, 0.08),
    );
    s += &ell((cx, yb - ph - 18.0), 10.0, 9.0, "#c9a24a");
    s += &el(
        &format!("M{} {}h16l-3 -10h-10Z", n(cx - 8.0), n(yb - ph - 48.0)),
        "#c9a24a",
    );
    s += &halo(sc, (cx, yb - 60.0), 150.0, 0.5);
    sc.keep
        .push(([cx - 240.0, base - 280.0, cx + 240.0, yb], yb));
    sc.put(yb, s);
}

fn ba_plazas(sc: &mut Scene) {
    // the hotel garden below the forecourt
    let lawn = [
        (130.0, 904.0),
        (720.0, 904.0),
        (668.0, 1046.0),
        (130.0, 1060.0),
    ];
    sc.ground += &format!(
        r##"<path d="{}" fill="#4a6448" stroke="#c4bece" stroke-width="8"/>"##,
        poly_d(&lawn, true)
    );
    sc.ground += &line("M136 980H696M410 908V1054", "#aaa4b0", 18.0);
    sc.ground += &ell((410.0, 982.0), 122.0, 46.0, "#aaa4b0");
    for c in [
        (250.0, 940.0),
        (580.0, 940.0),
        (250.0, 1024.0),
        (565.0, 1018.0),
    ] {
        flower_bed(sc, c, 64.0, 20.0);
    }
    fountain_big(sc, 410.0, 996.0);
    palm(sc, 146.0, 1052.0, 170.0);
    jacaranda(sc, 650.0, 1032.0, 44.0);
    sc.taken.push([110.0, 884.0, 720.0, 1064.0]);
    // the Congress plaza: lawns quartered by walks, a fountain, flowers
    let (x0, x1, y0, y1, mx, my) = (1450.0, 1940.0, 644.0, 904.0, 1660.0, 778.0);
    sc.ground += &format!(
        r##"<path d="{}" fill="#4a6448" stroke="#c4bece" stroke-width="8"/>"##,
        poly_d(&[(x0, y0), (x1, y0), (x1, y1), (x0 + 16.0, y1)], true)
    );
    sc.ground += &line(
        &format!("M{} {my}H{x1}M{mx} {y0}V{y1}", n(x0 + 6.0)),
        "#aaa4b0",
        20.0,
    );
    sc.ground += &ell((mx, my), 120.0, 46.0, "#aaa4b0");
    for c in [
        (1555.0, 708.0),
        (1800.0, 708.0),
        (1555.0, 846.0),
        (1800.0, 846.0),
    ] {
        flower_bed(sc, c, 70.0, 22.0);
    }
    fountain_big(sc, mx, my + 14.0);
    for (x, y) in [
        (1470.0, 690.0),
        (1470.0, 860.0),
        (1900.0, 860.0),
        (1900.0, 690.0),
    ] {
        jacaranda(sc, x, y, 40.0);
    }
    kiosk(sc, 1510.0, 900.0);
    for (x, y) in [(770.0, 1010.0), (1250.0, 990.0), (520.0, 1150.0)] {
        poster_column(sc, x, y);
    }
    sc.taken.push([x0, y0, x1, y1]);
    sc.keep.push(([x0, 600.0, x1, 860.0], y1));
    may_plaza(sc, (985.0, 1290.0));
}

/// The Plaza de Mayo: a square of lawns behind a kerb, crossed by gravel walks to the white
/// pyramid at its heart, flowers in every quarter, candelabra at the gates and jacarandas
/// all round it.
fn may_plaza(sc: &mut Scene, c: P) {
    let gravel = "#aaa4b0";
    let (x0, x1, y0, y1) = (c.0 - 215.0, c.0 + 215.0, c.1 - 162.0, c.1 + 162.0);
    let edge = [
        (x0 + 84.0, y0),
        (x1, y0),
        (x1, y1),
        (x0, y1),
        (x0, y0 + 84.0),
    ];
    sc.ground += &moved(
        &poly_d(&edge, true),
        (3.0, 4.0),
        sc.light.shade,
        10.0,
        0.2,
        "",
    );
    sc.ground += &format!(
        r##"<path d="{}" fill="{gravel}" stroke="#c4bece" stroke-width="8" stroke-linejoin="round"/>"##,
        poly_d(&edge, true)
    );
    sc.ground += &el(&poly_d(&inset(&edge, 20.0), true), "#4a6448");
    sc.ground += &el_a(&poly_d(&inset(&edge, 20.0), true), "#5c7a52", 0.0);
    for (q, rx, ry) in [
        ((c.0 - 110.0, c.1 - 80.0), 70.0, 34.0),
        ((c.0 + 110.0, c.1 + 86.0), 76.0, 36.0),
    ] {
        sc.patch(q, rx, ry, "#587654", 0.6);
    }
    sc.ground += &line(
        &format!(
            "M{} {}H{}M{} {}V{}",
            n(x0 + 6.0),
            n(c.1),
            n(x1 - 6.0),
            n(c.0),
            n(y0 + 6.0),
            n(y1 - 6.0)
        ),
        gravel,
        24.0,
    );
    sc.ground += &line(
        &format!(
            "M{} {}L{} {}M{} {}L{} {}",
            n(x0 + 60.0),
            n(y0 + 60.0),
            n(x1 - 16.0),
            n(y1 - 16.0),
            n(x1 - 16.0),
            n(y0 + 16.0),
            n(x0 + 16.0),
            n(y1 - 16.0)
        ),
        gravel,
        15.0,
    );
    sc.ground += &ell(c, 104.0, 58.0, gravel);
    sc.ground += &format!(
        r##"<ellipse cx="{}" cy="{}" rx="92" ry="50" fill="none" stroke="#8a8494" stroke-width="2" stroke-dasharray="3 8"/>"##,
        n(c.0),
        n(c.1)
    );
    flower_bed(sc, c, 60.0, 31.0);
    for (dx, dy) in [
        (-116.0, -106.0),
        (116.0, -106.0),
        (-116.0, 110.0),
        (116.0, 110.0),
    ] {
        flower_bed(sc, (c.0 + dx * 0.36, c.1 + dy), 34.0, 11.0);
    }
    obelisk(sc, c.0, c.1 + 4.0);
    for (x, y) in [
        (x0 + 6.0, c.1 + 2.0),
        (x1 - 6.0, c.1 + 2.0),
        (c.0 - 40.0, y0 + 12.0),
        (c.0 + 40.0, y0 + 12.0),
    ] {
        if sc.fits(
            [x - 26.0, y - 132.0, x + 26.0, y],
            [x - 8.0, y - 6.0, x + 8.0, y],
            -12.0,
        ) {
            candelabra(sc, x, y);
        }
    }
    let k = 42.0;
    for (x, y) in [
        (c.0 - 108.0, y0 + 36.0),
        (c.0 + 104.0, y0 + 36.0),
        (c.0 + 184.0, y0 + 40.0),
        (x0 + 52.0, y0 + 96.0),
        (x1 - 30.0, c.1 - 46.0),
        (x0 + 30.0, c.1 - 40.0),
        (x1 - 30.0, c.1 + 96.0),
        (x0 + 30.0, c.1 + 100.0),
        (c.0 - 120.0, y1 - 18.0),
        (c.0 + 120.0, y1 - 18.0),
    ] {
        if y < 1440.0 {
            jacaranda(sc, x, y, k);
            sc.taken.push([x - 12.0, y - 8.0, x + 12.0, y]);
        }
    }
    sc.taken.push([x0, y0, x1, y1]);
}

/// The May pyramid: a white obelisk on a stepped pedestal, crowned with a gilded orb.
fn obelisk(sc: &mut Scene, x: f32, y: f32) {
    let stone = "#f2ece4";
    let shade = mix(stone, sc.light.shade, 0.35);
    sc.cast(
        &[
            (x - 30.0, y),
            (x + 30.0, y),
            (x + 30.0, y - 24.0),
            (x - 30.0, y - 24.0),
        ],
        140.0,
    );
    let mut s = String::new();
    for (k, w) in [64.0, 52.0, 40.0].into_iter().enumerate() {
        let yb = y - k as f32 * 7.0;
        s += &rect(x - w / 2.0, yb - 7.0, w, 2.5, "#e8e2d8");
        s += &rect(x - w / 2.0, yb - 4.5, w, 4.5, "#bcb4aa");
    }
    s += &rect(x - 15.0, y - 54.0, 30.0, 33.0, stone);
    s += &rect(x + 4.0, y - 54.0, 11.0, 33.0, &shade);
    s += &circ((x - 5.0, y - 38.0), 5.5, "#c9a24a");
    s += &rect(x - 18.0, y - 58.0, 36.0, 5.0, "#faf6ee");
    s += &el(
        &poly_d(
            &[
                (x - 11.0, y - 58.0),
                (x - 7.0, y - 146.0),
                (x + 7.0, y - 146.0),
                (x + 11.0, y - 58.0),
            ],
            true,
        ),
        stone,
    );
    s += &el(
        &poly_d(
            &[
                (x + 2.0, y - 58.0),
                (x + 1.0, y - 146.0),
                (x + 7.0, y - 146.0),
                (x + 11.0, y - 58.0),
            ],
            true,
        ),
        &shade,
    );
    s += &el(
        &poly_d(
            &[(x - 7.0, y - 146.0), (x, y - 158.0), (x + 7.0, y - 146.0)],
            true,
        ),
        "#e4dcd0",
    );
    s += &circ((x, y - 163.0), 5.0, "#d8b048");
    sc.put(y, s);
}

/// A jacaranda in its lilac bloom, with fallen blossom on the ground beneath.
fn jacaranda(sc: &mut Scene, x: f32, y: f32, s: f32) {
    sc.ground += &ell_a((x + 6.0, y + 4.0), s * 1.1, s * 0.36, "#9a84c8", 0.22);
    small_tree(sc, x, y, s, ["#3e3264", "#6c58a0", "#a890d4"], "");
}

/// Brass rails along both kerbs of the avenue near the hotel, broken at the landings and
/// where the forecourt opens.
fn brass_rails(sc: &mut Scene) {
    let mut rails = String::new();
    let mut posts = String::new();
    let start = sc.track.s_at(sc.stops[2]);
    for side in [-1.0, 1.0] {
        let mut run: Vec<P> = Vec::new();
        let mut s = start;
        while s < sc.track.len + 12.0 {
            let p = sc.track.map(s, side * (HW + 9.0));
            let open = (p.1 > 640.0 && p.1 < 900.0 && p.0 < 1330.0)
                || p.1 < 120.0
                || sc.stops.iter().any(|st| dist(*st, p) < LAND + 16.0);
            if !open {
                run.push(p);
            }
            if (open || s + 12.0 >= sc.track.len + 12.0) && run.len() > 1 {
                let top: Vec<P> = run.iter().map(|p| (p.0, p.1 - 15.0)).collect();
                rails += &poly_d(&top, false);
                for p in run.iter().step_by(2) {
                    let _ = write!(posts, "M{} {}v-15", n(p.0), n(p.1));
                }
            }
            if open {
                run.clear();
            }
            s += 12.0;
        }
    }
    sc.ground += &line(&posts, "#a88838", 2.2);
    sc.ground += &line(&rails, "#d8b458", 2.4);
}

fn ba_avenue(sc: &mut Scene) {
    brass_rails(sc);
    let len = sc.track.len;
    let mut s = 40.0;
    while s < len {
        for side in [-1.0, 1.0] {
            let p = sc.track.map(s, side * (HW + 40.0));
            let foot = [p.0 - 10.0, p.1 - 6.0, p.0 + 10.0, p.1];
            if p.1 > 60.0
                && p.1 < H - 40.0
                && sc.fits([p.0 - 26.0, p.1 - 132.0, p.0 + 26.0, p.1], foot, -12.0)
            {
                candelabra(sc, p.0, p.1);
                sc.taken.push(foot);
            }
        }
        s += 120.0;
    }
    for x in [150.0, 300.0] {
        candelabra(sc, x, 892.0);
    }
    // the strip between the forecourt and the avenue stays clear for the cars and the lamps
    sc.taken.push([700.0, 884.0, 1300.0, 1000.0]);
    // jacarandas between the lamps, wherever they do not stand before the road
    let mut s = 100.0;
    while s < len {
        for side in [-1.0, 1.0] {
            let p = sc.track.map(s, side * (HW + 50.0));
            let k = 40.0;
            let foot = [p.0 - 10.0, p.1 - 6.0, p.0 + 10.0, p.1];
            if p.1 > 250.0
                && p.1 < 1440.0
                && sc.fits([p.0 - k, p.1 - k * 1.9, p.0 + k, p.1], foot, -8.0)
            {
                jacaranda(sc, p.0, p.1, k);
                sc.taken.push(foot);
            }
        }
        s += 120.0;
    }
    // lamps along the pavement of the tram's street
    for x in [1010.0, 1200.0, 1380.0, 1590.0, 1800.0] {
        candelabra(sc, x, BA_TRAM - 36.0);
    }
}

/// A tram of the Anglo-Argentine: dark green below the waist, cream above, every window lit,
/// a clerestory roof, the headlamp and the trolley pole up to the wire.
fn ba_tram(sc: &mut Scene, cx: f32, cy: f32, wire: f32) {
    let (l, h) = (252.0, 74.0);
    let (x0, yb) = (cx - l / 2.0, cy - 16.0);
    let yt = yb - h;
    sc.blot((cx + 18.0, cy + 2.0), l * 0.56, 14.0);
    sc.soft += &ell_a((cx, cy + 12.0), l * 0.62, 22.0, "#ffd890", 0.16);
    let mut s = String::new();
    for wx in [x0 + 38.0, x0 + 70.0, x0 + l - 70.0, x0 + l - 38.0] {
        s += &circ((wx, cy - 9.0), 9.5, "#121218");
        s += &circ((wx, cy - 9.0), 3.4, "#4a4a58");
    }
    s += &rect(x0 + 24.0, cy - 22.0, 62.0, 9.0, "#1c1c26");
    s += &rect(x0 + l - 86.0, cy - 22.0, 62.0, 9.0, "#1c1c26");
    box3(
        &mut s,
        x0,
        yb,
        l,
        h,
        (11.0, -15.0),
        "#27503f",
        "#1a382c",
        "#2c2c38",
    );
    // the window band, every pane lit
    s += &rect(x0, yt + 8.0, l, 34.0, "#e8dfc6");
    let (k, gap) = (10, 5.0);
    let pw = (l - 36.0 - gap * (k as f32 - 1.0)) / k as f32;
    let glow = sc.glow.clone();
    for i in 0..k {
        s += &rect(
            x0 + 18.0 + i as f32 * (pw + gap),
            yt + 12.0,
            pw,
            25.0,
            &glow,
        );
    }
    s += &rect(x0, yt + 42.0, l, 3.4, "#d8b048");
    s += &rect(x0, yb - 6.0, l, 2.4, "#d8b048");
    s += &rect(x0 + 3.0, yt + 11.0, 11.0, h - 17.0, "#1a382c");
    s += &rect(x0 + l - 14.0, yt + 11.0, 11.0, h - 17.0, "#1a382c");
    s += &rect(cx - 19.0, yt + 50.0, 38.0, 13.0, "#e8dfc6");
    s += &line(
        &format!("M{} {}h22", n(cx - 11.0), n(yt + 56.5)),
        "#27503f",
        2.8,
    );
    // the roof and its clerestory
    s += &rect(x0 - 6.0, yt - 5.0, l + 12.0, 7.0, "#22222c");
    s += &el(
        &fine_d(&[
            (x0 + 20.0, yt - 5.0),
            (x0 + l - 20.0, yt - 5.0),
            (x0 + l - 10.0, yt - 19.0),
            (x0 + 30.0, yt - 19.0),
        ]),
        "#34343f",
    );
    s += &dash(
        &format!("M{} {}H{}", n(x0 + 34.0), n(yt - 11.0), n(x0 + l - 24.0)),
        "#ffd98a",
        5.0,
        11.0,
        7.0,
    );
    // the pole to the wire, the lamp
    s += &line(
        &format!(
            "M{} {}L{} {}",
            n(cx + 18.0),
            n(yt - 19.0),
            n(cx + 84.0),
            n(wire)
        ),
        "#16161c",
        2.0,
    );
    s += &circ((cx + 84.0, wire), 2.8, "#16161c");
    s += &halo(sc, (x0 - 2.0, yb - 20.0), 40.0, 0.7);
    s += &circ((x0 - 1.0, yb - 20.0), 5.6, "#fff6d8");
    sc.taken
        .push([x0 - 8.0, cy - 26.0, x0 + l + 14.0, cy + 4.0]);
    sc.keep.push(([x0 - 8.0, yt - 20.0, x0 + l + 14.0, cy], cy));
    sc.put(cy, s);
}

/// The tramway: the wire on its poles, a lit car of the Anglo-Argentine coming up the street,
/// a motor car behind it, the kiosk at the end of the line.
fn ba_tramway(sc: &mut Scene) {
    let kerb = BA_TRAM - 34.0;
    let wire = BA_TRAM - 152.0;
    let mut s = String::new();
    let mut poles = String::new();
    for x in [1096.0, 1300.0, 1470.0, 1700.0, 1900.0] {
        let _ = write!(
            poles,
            "M{} {}V{}M{} {}h22",
            n(x),
            n(kerb),
            n(wire - 10.0),
            n(x - 4.0),
            n(wire - 4.0)
        );
    }
    s += &line(&poles, "#1e1e24", 3.0);
    s += &line_a(&format!("M1050 {}H1960", n(wire)), "#16161c", 1.2, 0.85);
    sc.put(kerb, s);
    ba_tram(sc, 1500.0, BA_TRAM + 10.0, wire);
    automobile(sc, 1800.0, BA_TRAM + 30.0, -1.0);
    kiosk(sc, 1150.0, kerb - 2.0);
}

/// A cast-iron candelabrum with three lit globes.
fn candelabra(sc: &mut Scene, x: f32, y: f32) {
    let id = sc.sym("candelabra", |_| {
        let iron = "#1e1e24";
        let mut s = el("M-8 0h16l-4 -16h-8Z", iron);
        s += &line("M0 -16V-104M-22 -96q0 -12 22 -12q22 0 22 12", iron, 3.6);
        for gx in [-22.0, 0.0, 22.0] {
            let gy = if gx == 0.0 { -124.0 } else { -104.0 };
            s += &circ((gx, gy), 8.0, "#fff2cc");
            s += &circ((gx - 2.0, gy - 2.0), 3.0, "#ffffff");
        }
        s
    });
    let mut s = halo(sc, (x, y - 112.0), 54.0, 0.6);
    s += &use_at(&id, x, y);
    sc.blot((x + 10.0, y), 22.0, 6.0);
    sc.soft += &ell_a((x, y + 4.0), 46.0, 16.0, "#ffd890", 0.12);
    sc.put(y, s);
}

/// A newspaper kiosk: a green booth with a lit window and a little dome.
fn kiosk(sc: &mut Scene, x: f32, y: f32) {
    sc.blot((x + 20.0, y - 2.0), 46.0, 10.0);
    let mut s = String::new();
    box3(
        &mut s,
        x - 32.0,
        y,
        64.0,
        70.0,
        (8.0, -10.0),
        "#2f5a46",
        "#244636",
        "#3a6a52",
    );
    s += &rect(x - 26.0, y - 62.0, 52.0, 30.0, &sc.glow.clone());
    s += &dash(
        &format!("M{} {}h52", n(x - 26.0), n(y - 20.0)),
        "#e8e0d0",
        14.0,
        6.0,
        3.0,
    );
    s += &el(
        &format!("M{} {}q38 -50 76 0Z", n(x - 38.0), n(y - 70.0)),
        "#2a4a3a",
    );
    s += &rect(x - 40.0, y - 74.0, 80.0, 6.0, "#c9a24a");
    s += &line(&format!("M{} {}v-14", n(x), n(y - 95.0)), "#c9a24a", 2.0);
    sc.taken.push([x - 34.0, y - 20.0, x + 34.0, y]);
    sc.put(y, s);
}

/// An advertising column: a green drum pasted with bright bills under a little dome.
fn poster_column(sc: &mut Scene, x: f32, y: f32) {
    if !sc.fits(
        [x - 22.0, y - 110.0, x + 22.0, y],
        [x - 16.0, y - 8.0, x + 16.0, y],
        0.0,
    ) {
        return;
    }
    sc.blot((x + 12.0, y - 2.0), 30.0, 8.0);
    let mut s = rect(x - 18.0, y - 8.0, 36.0, 8.0, "#24402f");
    s += &rect(x - 15.0, y - 84.0, 30.0, 76.0, "#2f5a46");
    let bills = [
        ("#e8d8a8", -14.0, -78.0, 13.0, 30.0),
        ("#c8502e", 0.0, -80.0, 13.0, 24.0),
        ("#f2ecd8", -13.0, -44.0, 12.0, 28.0),
        ("#3e6a9a", 0.0, -52.0, 13.0, 18.0),
        ("#e8b840", 1.0, -30.0, 12.0, 18.0),
    ];
    for (c, dx, dy, w, h) in bills {
        s += &rect(x + dx, y + dy, w, h, c);
    }
    s += &rect(
        x + 5.0,
        y - 84.0,
        10.0,
        76.0,
        &mix("#2f5a46", sc.light.shade, 0.4),
    );
    s += &rect(x - 19.0, y - 90.0, 38.0, 6.0, "#24402f");
    s += &el(
        &format!("M{} {}q19 -26 38 0Z", n(x - 19.0), n(y - 90.0)),
        "#2f5a46",
    );
    s += &circ((x, y - 106.0), 3.5, "#c9a24a");
    sc.taken.push([x - 16.0, y - 8.0, x + 16.0, y]);
    sc.put(y, s);
}

fn ba_town(sc: &mut Scene) {
    let town = Town {
        walls: &[
            "#e2d6c2", "#d4c4ae", "#e8dccc", "#c8b8a4", "#d8ccc0", "#e0c8b0",
        ],
        shutters: &["", "#3e4a5a", ""],
        trim: "#f2eadc",
        tile: "#3e4256",
        terrace: "#8a8494",
        floor_h: (40.0, 46.0),
        floors: (4, 5),
        width: (110.0, 190.0),
        depth: (110.0, 160.0),
        flat: 0.0,
        hip: 0.9,
        alley: 0.0,
        shops: 0.0,
        grand: 0.2,
        arcade: 0.0,
        painted: 0.0,
    };
    let cafes = Town {
        shops: 0.8,
        grand: 0.0,
        ..town
    };
    let low = Town {
        floors: (3, 4),
        ..town
    };
    for (x0, x1, y) in [
        (-40.0, 100.0, 280.0),
        (170.0, 806.0, 280.0),
        (864.0, 1196.0, 280.0),
        (1432.0, 1940.0, 280.0),
        (-40.0, 100.0, 405.0),
        (864.0, 1196.0, 405.0),
        (1432.0, 1940.0, 405.0),
        (-40.0, 100.0, 530.0),
        (864.0, 1196.0, 530.0),
        (-40.0, 100.0, 655.0),
        (-40.0, 100.0, 790.0),
        (-40.0, 100.0, 920.0),
        (1240.0, 1586.0, 1310.0),
        (1640.0, 1940.0, 1310.0),
        (1240.0, 1586.0, 1436.0),
        (1640.0, 1940.0, 1436.0),
        (-40.0, 500.0, 1390.0),
    ] {
        terrace(sc, &town, x0, x1, y);
    }
    terrace(sc, &cafes, 1006.0, 1196.0, 652.0);
    terrace(sc, &low, -40.0, 470.0, 1256.0);
}

/// Plane trees along the pavement of the tram's street.
fn ba_trees(sc: &mut Scene) {
    let plane = ["#1f2e2a", "#30463a", "#526c56"];
    for x in [1096.0, 1300.0, 1486.0, 1694.0, 1900.0] {
        let (x, y) = (x - 52.0, BA_TRAM - 40.0);
        small_tree(sc, x, y, 40.0, plane, "");
        sc.taken.push([x - 10.0, y - 6.0, x + 10.0, y]);
    }
}

/// Dusk: the deep blue of evening above, the glow of the hotel and the avenue below.
fn ba_light(sc: &mut Scene) {
    let dusk = sc.lin(
        (0.0, 0.0),
        (0.0, 900.0),
        &[(0.0, "#1e1a40", 0.45), (1.0, "#1e1a40", 0.0)],
    );
    sc.air += &rect(0.0, 0.0, W, 900.0, &dusk);
    let glow = sc.radb(
        (0.5, 0.5),
        0.5,
        &[(0.0, "#ffb070", 0.2), (1.0, "#ffb070", 0.0)],
    );
    sc.air += &ell((480.0, 760.0), 700.0, 360.0, &glow);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{check, render};

    #[test]
    fn every_lower_region_is_valid_opaque_in_the_middle_and_faded_at_the_edges() {
        for n in 0..5u8 {
            let name = format!("journey region {n}");
            let svg = region(n);
            check(&name, &svg, 480_000);
            assert_eq!(svg, region(n), "{name} is not deterministic");
            let (w, h) = (192, 160);
            let pm = render(&svg, w, h);
            let alpha = |x: u32, y: u32| pm.pixel(x, y).map_or(0, |p| p.alpha());
            assert!(
                (0..w).all(|x| alpha(x, h / 2) == 255),
                "{name}: the middle row is not opaque"
            );
            assert!(alpha(0, 0) < 16, "{name}: the top corner is not faded");
            if n == 0 {
                assert!(
                    (0..w).all(|x| alpha(x, h - 1) == 255),
                    "{name}: the foot of the map is not solid"
                );
            } else {
                assert!(
                    alpha(0, h - 1) < 16,
                    "{name}: the bottom corner is not faded"
                );
            }
        }
    }
}
