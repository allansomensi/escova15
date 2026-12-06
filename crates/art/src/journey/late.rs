//! Journey regions 5 to 9, the upper half of the climb, where the journey turns luxurious:
//! 5 Riviera Club (Sanremo, 1931, blue hour), 6 Mountain Lodge (Gramado, 1946, snowy
//! evening), 7 Night Express (São Paulo–Rio, 1950, night), 8 Opera House (Milan, 1958, night)
//! and 9 Hall of Masters (the Royal Palace of Caserta, royal night, the summit).
//!
//! Every region is built the same way on a [`Canvas`]: the ground and its large features,
//! the path along [`Track`] in the material of its place, the round landings at the stops,
//! then every upright object (buildings, trees, lamps) sorted from the back to the front in a
//! [`Layer`], and finally the faded top and bottom edges.

use super::{path, path_d, venue_area, GROUND, OVERLAP, REGION_H, REGION_W, STOP_T};
use crate::doc;
use crate::kit::{f, poly};
use crate::leagues::{cubic, mix};

/// `format!` whose arguments are all numbers, written compactly with [`f`].
macro_rules! nf {
    ($fmt:literal $(, $v:expr)* $(,)?) => { format!($fmt $(, f($v))*) };
}

pub(super) fn region(n: u8) -> String {
    match n {
        5 => riviera(),
        6 => lodge(),
        7 => express(),
        8 => opera(),
        _ => palace(),
    }
}

// ───────────────────────── shared kit ─────────────────────────

/// Deterministic pseudo-random numbers (xorshift), so every render is identical.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Rng(seed.wrapping_mul(2_654_435_761) | 1)
    }

    /// Uniform in 0..1.
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }

    /// One element of `v`.
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[((self.next() * v.len() as f32) as usize).min(v.len() - 1)]
    }
}

/// A gradient stop: offset, color, opacity.
type Stop<'a> = (f32, &'a str, f32);

fn stops(st: &[Stop]) -> String {
    st.iter()
        .map(|(o, c, a)| {
            if *a < 1.0 {
                format!(r#"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"#, f(*o), f(*a))
            } else {
                format!(r#"<stop offset="{}" stop-color="{c}"/>"#, f(*o))
            }
        })
        .collect()
}

/// One region's document under construction: definitions, body and the id namespace
/// (`j<n>…`, so the ten regions can share one document, as in the stacked map preview).
struct Canvas {
    n: u8,
    defs: String,
    body: String,
    made: std::collections::HashSet<String>,
}

impl Canvas {
    fn new(n: u8) -> Self {
        Canvas { n, defs: String::new(), body: String::new(), made: Default::default() }
    }

    fn id(&self, name: &str) -> String {
        format!("j{}{name}", self.n)
    }

    /// Adds the definition `make(id)` named `name` once; returns `url(#id)`. Calling it again
    /// with the same name reuses the first definition.
    fn def(&mut self, name: &str, make: impl FnOnce(&str) -> String) -> String {
        let id = self.id(name);
        if self.made.insert(id.clone()) {
            self.defs += &make(&id);
        }
        format!("url(#{id})")
    }

    /// Linear gradient in user space (made once per name); returns its `url(#…)`.
    fn lin(&mut self, name: &str, a: (f32, f32), b: (f32, f32), st: &[Stop]) -> String {
        self.def(name, |id| {
            format!(
                r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
                f(a.0),
                f(a.1),
                f(b.0),
                f(b.1),
                stops(st)
            )
        })
    }

    /// Linear gradient across each shape's bounding box, 0..1 (made once per name).
    fn linb(&mut self, name: &str, a: (f32, f32), b: (f32, f32), st: &[Stop]) -> String {
        self.def(name, |id| {
            format!(
                r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
                f(a.0),
                f(a.1),
                f(b.0),
                f(b.1),
                stops(st)
            )
        })
    }

    /// Radial gradient in user space (made once per name).
    fn rad(&mut self, name: &str, c: (f32, f32), r: f32, st: &[Stop]) -> String {
        self.def(name, |id| format!(r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">{}</radialGradient>"#, f(c.0), f(c.1), f(r), stops(st)))
    }

    /// Radial gradient filling each shape's bounding box, focus at (fx, fy) in 0..1 (made
    /// once per name).
    fn radb(&mut self, name: &str, fx: f32, fy: f32, st: &[Stop]) -> String {
        self.def(name, |id| format!(r#"<radialGradient id="{id}" cx="{}" cy="{}" fx="{}" fy="{}" r=".5">{}</radialGradient>"#, f(fx), f(fy), f(fx), f(fy), stops(st)))
    }

    /// A soft round glow of `color` filling any circle or ellipse (shared per color).
    fn glow(&mut self, color: &str) -> String {
        let name = format!("g{}", color.trim_start_matches('#'));
        self.radb(&name, 0.5, 0.5, &[(0.0, color, 0.85), (0.22, color, 0.42), (0.55, color, 0.12), (1.0, color, 0.0)])
    }

    fn add(&mut self, s: &str) {
        self.body.push_str(s);
    }

    /// Defines the drawing `make` returns once, as a group named `name` in local coordinates
    /// (base at the origin), and returns its id for [`use_at`].
    fn stamp(&mut self, name: &str, make: impl FnOnce(&mut Canvas) -> String) -> String {
        let id = self.id(name);
        if self.made.insert(id.clone()) {
            let inner = make(self);
            self.defs += &format!(r#"<g id="{id}">{inner}</g>"#);
        }
        id
    }

    /// A tile of `k` short brush dabs in `cols` (`size` units square, `len` long, `w` wide),
    /// for painterly texture over large areas; returns the pattern's url.
    #[allow(clippy::too_many_arguments)]
    fn dabs(&mut self, name: &str, size: f32, k: usize, cols: &[&str], len: f32, w: f32, seed: u32) -> String {
        self.def(name, |id| {
            let mut rng = Rng::new(seed);
            let mut t = String::new();
            for (i, col) in cols.iter().enumerate() {
                let mut d = String::new();
                for _ in 0..k / cols.len() + usize::from(i < k % cols.len()) {
                    let (x, y) = (rng.range(len, size - len), rng.range(len, size - len));
                    let a = rng.range(-0.5, 0.5);
                    let l = len * rng.range(0.5, 1.0);
                    d += &nf!("M{} {}l{} {}", x, y, l * a.cos(), l * a.sin() * 0.6);
                }
                t += &line(&d, col, w);
            }
            format!(r#"<pattern id="{id}" patternUnits="userSpaceOnUse" width="{s}" height="{s}">{t}</pattern>"#, s = f(size))
        })
    }

    /// The finished document: the body under the vertical fade mask, its colors drifting
    /// toward the region's ground color near both faded edges.
    fn finish(self) -> String {
        let (w, h, n) = (REGION_W, REGION_H, self.n);
        let g = GROUND[n as usize];
        let k = OVERLAP / h;
        let drift = stops(&[(0.0, g, 0.7), (k * 0.8, g, 0.3), (k * 1.8, g, 0.0), (1.0 - k * 1.8, g, 0.0), (1.0 - k * 0.8, g, 0.3), (1.0, g, 0.7)]);
        let body = format!(
            r##"<defs>{d}<linearGradient id="j{n}fg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{h}"><stop offset="0" stop-color="#000"/><stop offset="{a}" stop-color="#fff"/><stop offset="{b}" stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient><mask id="j{n}fade" maskUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="url(#j{n}fg)"/></mask><linearGradient id="j{n}dr" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="{h}">{drift}</linearGradient></defs><g mask="url(#j{n}fade)">{b0}<rect width="{w}" height="{h}" fill="url(#j{n}dr)"/></g>"##,
            d = self.defs,
            a = f(k),
            b = f(1.0 - k),
            b0 = self.body
        );
        doc(w as u32, h as u32, &body)
    }
}

/// The path of a region, sampled exactly as [`super::point`] samples it, with helpers to walk
/// along it and to keep objects off it.
struct Track {
    pts: Vec<(f32, f32)>,
    cum: Vec<f32>,
    stops: [(f32, f32); 4],
}

impl Track {
    fn new(n: u8) -> Self {
        let segs = path(n);
        let mut pts = vec![segs[0][0]];
        for s in segs {
            for i in 1..=96 {
                pts.push(cubic(s, i as f32 / 96.0));
            }
        }
        let mut cum = vec![0.0];
        for w in pts.windows(2) {
            let l = cum[cum.len() - 1] + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            cum.push(l);
        }
        let mut t = Track { pts, cum, stops: [(0.0, 0.0); 4] };
        t.stops = STOP_T.map(|s| t.at(s).0);
        t
    }

    fn len(&self) -> f32 {
        self.cum[self.cum.len() - 1]
    }

    /// Point and unit direction of travel (toward the top) at arc-length fraction `t`.
    fn at(&self, t: f32) -> ((f32, f32), (f32, f32)) {
        let want = t.clamp(0.0, 1.0) * self.len();
        let i = self.cum.partition_point(|&c| c < want).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let l = (self.cum[i] - self.cum[i - 1]).max(1e-4);
        let k = ((want - self.cum[i - 1]) / l).clamp(0.0, 1.0);
        ((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k), ((b.0 - a.0) / l, (b.1 - a.1) / l))
    }

    /// Point `off` units to the right of travel (negative: left) at `t`.
    fn side_pt(&self, t: f32, off: f32) -> (f32, f32) {
        let ((x, y), (dx, dy)) = self.at(t);
        (x - dy * off, y + dx * off)
    }

    /// Points of the line `off` units to the right of travel, from `t0` to `t1`.
    fn side_pts(&self, t0: f32, t1: f32, off: f32) -> Vec<(f32, f32)> {
        let steps = ((t1 - t0).abs() * 220.0).ceil().max(2.0) as usize;
        (0..=steps).map(|i| self.side_pt(t0 + (t1 - t0) * i as f32 / steps as f32, off)).collect()
    }

    /// Distance from (x, y) to the centreline.
    fn dist(&self, x: f32, y: f32) -> f32 {
        self.pts.iter().map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()).fold(f32::MAX, f32::min)
    }

    /// Distance from (x, y) to the nearest stop.
    fn stop_dist(&self, x: f32, y: f32) -> f32 {
        self.stops.iter().map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt()).fold(f32::MAX, f32::min)
    }

    /// Whether the box x0..x1 × y0..y1 keeps `margin` units clear of the path's edges and of
    /// the landings.
    fn clear(&self, x0: f32, y0: f32, x1: f32, y1: f32, margin: f32) -> bool {
        let d = |p: &(f32, f32)| {
            let dx = (x0 - p.0).max(p.0 - x1).max(0.0);
            let dy = (y0 - p.1).max(p.1 - y1).max(0.0);
            (dx * dx + dy * dy).sqrt()
        };
        self.pts.iter().all(|p| d(p) > 55.0 + margin) && self.stops.iter().all(|p| d(p) > 78.0 + margin)
    }

    /// Arc-length fractions spaced `step` units apart from `t0` to `t1`, skipping those within
    /// `gap` units of a stop.
    fn every(&self, t0: f32, t1: f32, step: f32, gap: f32) -> Vec<f32> {
        let n = ((t1 - t0) * self.len() / step).floor() as usize;
        (0..=n)
            .map(|i| t0 + i as f32 * step / self.len())
            .filter(|&t| {
                let (p, _) = self.at(t);
                self.stop_dist(p.0, p.1) > gap
            })
            .collect()
    }
}

/// Upright objects, drawn from the back (top of the region) to the front.
#[derive(Default)]
struct Layer(Vec<(f32, String)>);

impl Layer {
    fn put(&mut self, y: f32, s: String) {
        self.0.push((y, s));
    }

    fn draw(mut self) -> String {
        self.0.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.0.into_iter().map(|(_, s)| s).collect()
    }
}

/// Perspective scale of an object standing at height `y` (farther is smaller).
fn depth(y: f32) -> f32 {
    0.8 + 0.2 * (y / REGION_H).clamp(0.0, 1.0)
}

fn rect(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    format!(r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}"/>"#, f(x), f(y), f(w), f(h))
}

fn circle(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    format!(r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#, f(cx), f(cy), f(r))
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, fill: &str) -> String {
    format!(r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}"/>"#, f(cx), f(cy), f(rx), f(ry))
}

fn shape(d: &str, fill: &str) -> String {
    format!(r#"<path d="{d}" fill="{fill}"/>"#)
}

/// Stroked open line with round ends.
fn line(d: &str, color: &str, w: f32) -> String {
    format!(r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#, f(w))
}

/// Stroked open line with flat ends (dashes across a path, bands).
fn band(d: &str, color: &str, w: f32) -> String {
    format!(r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}"/>"#, f(w))
}

/// Adds attributes (opacity, stroke, …) to a single element made by the helpers above.
fn with(el: String, attrs: &str) -> String {
    match el.strip_suffix("/>") {
        Some(s) => format!("{s} {attrs}/>"),
        None => el,
    }
}

/// Open polyline path data.
fn polyline(pts: &[(f32, f32)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&f(*x));
        d.push(' ');
        d.push_str(&f(*y));
    }
    d
}

/// Smooth closed blob through points around (cx, cy): `k` lobes of radius `r` varied by
/// `jit`, squashed vertically by `sy` (foliage, clouds, rocks).
fn blob(rng: &mut Rng, cx: f32, cy: f32, r: f32, sy: f32, k: usize, jit: f32) -> String {
    let pts: Vec<(f32, f32)> = (0..k)
        .map(|i| {
            let a = (i as f32 / k as f32 * 360.0).to_radians();
            let rr = r * (1.0 + rng.range(-jit, jit));
            (cx + rr * a.cos(), cy + rr * a.sin() * sy)
        })
        .collect();
    let mut d = String::new();
    for i in 0..k {
        let p = pts[i];
        let q = pts[(i + 1) % k];
        let m = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
        if i == 0 {
            let l = pts[k - 1];
            d += &format!("M{} {}", f((l.0 + p.0) / 2.0), f((l.1 + p.1) / 2.0));
        }
        d += &format!("Q{} {} {} {}", f(p.0), f(p.1), f(m.0), f(m.1));
    }
    d + "Z"
}

/// Places stamp `id` at (x, y), scaled by `s` and mirrored when `flip`.
fn use_at(id: &str, x: f32, y: f32, s: f32, flip: bool) -> String {
    let sx = if flip { -s } else { s };
    format!(r##"<use href="#{id}" transform="translate({} {}) scale({} {})"/>"##, f(x), f(y), f(sx), f(s))
}

/// Rotated, translated group.
fn place(x: f32, y: f32, deg: f32, s: f32, inner: &str) -> String {
    format!(r#"<g transform="translate({} {}) rotate({}) scale({})">{inner}</g>"#, f(x), f(y), f(deg), f(s))
}

/// Direction of travel as an angle in degrees.
fn angle(d: (f32, f32)) -> f32 {
    d.1.atan2(d.0).to_degrees()
}

/// Flat shadow ellipse on the ground.
fn ground_shadow(cx: f32, cy: f32, rx: f32, ry: f32, op: f32) -> String {
    with(ellipse(cx, cy, rx, ry, "#000"), &format!(r#"opacity="{}""#, f(op)))
}

/// A pane of warm light: a lit window with a brighter heart.
fn lit_window(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, frame: &str) -> String {
    let warm = c.linb("win", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#e9a74e", 1.0), (0.55, "#ffd98a", 1.0), (1.0, "#fff0c4", 1.0)]);
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{warm}" stroke="{frame}" stroke-width="1.2"/>"#,
        f(x),
        f(y),
        f(w),
        f(h)
    )
}

// ───────────────────────── shared scenery ─────────────────────────

/// Street lamp: a slim post, a lantern globe of `light` and its halo.
fn lamp_post(c: &mut Canvas, x: f32, y: f32, h: f32, metal: &str, light: &str) -> String {
    let g = c.glow(light);
    let top = y - h;
    let mut s = ground_shadow(x + 3.0, y + 1.0, 7.0, 2.5, 0.35);
    s += &shape(&nf!("M{} {}L{} {}L{} {}L{} {}Z", x - 1.4, top + 6.0, x + 1.4, top + 6.0, x + 2.4, y - 4.0, x - 2.4, y - 4.0), metal);
    s += &rect(x - 4.5, y - 6.0, 9.0, 6.0, metal);
    s += &line(&nf!("M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}", x, top + 14.0, x - 7.0, top + 12.0, x - 7.0, top + 6.0, x, top + 14.0, x + 7.0, top + 12.0, x + 7.0, top + 6.0), metal, 1.4);
    s += &circle(x, top, h * 0.9, &g);
    s += &circle(x, top, 5.5, "#fff3cf");
    s += &with(circle(x, top, 5.5, "none"), &format!(r#"stroke="{metal}" stroke-width="1.1""#));
    s += &shape(&nf!("M{} {}h{}l-2 -3h{}Z", x - 4.0, top - 5.0, 8.0, -4.0), metal);
    s
}

/// Glowing pool of light on the ground.
fn light_pool(c: &mut Canvas, x: f32, y: f32, r: f32, light: &str, op: f32) -> String {
    let g = c.glow(light);
    with(ellipse(x, y, r, r * 0.55, &g), &format!(r#"opacity="{}""#, f(op)))
}

/// A tree or any stamp standing at (x, y) with its soft shadow cast to the right.
fn tree(id: &str, x: f32, y: f32, s: f32, flip: bool, shadow: f32) -> String {
    ground_shadow(x + shadow * 0.45 * s, y + 2.0 * s, shadow * s, shadow * 0.26 * s, 0.32) + &use_at(id, x, y, s, flip)
}

/// Point and unit tangent on the quadratic Bézier a–b–c at `t`.
fn quad(a: (f32, f32), b: (f32, f32), c: (f32, f32), t: f32) -> ((f32, f32), (f32, f32)) {
    let u = 1.0 - t;
    let p = (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1);
    let d = (2.0 * u * (b.0 - a.0) + 2.0 * t * (c.0 - b.0), 2.0 * u * (b.1 - a.1) + 2.0 * t * (c.1 - b.1));
    let l = (d.0 * d.0 + d.1 * d.1).sqrt().max(1e-4);
    (p, (d.0 / l, d.1 / l))
}

/// Feathery leaf along the midrib a–b–c (palm frond, fern): `teeth` leaflets a side,
/// `w` wide at most.
fn frond(a: (f32, f32), b: (f32, f32), c: (f32, f32), w: f32, teeth: usize) -> String {
    let mut left = vec![a];
    let mut right = vec![a];
    let k = teeth * 2;
    for i in 1..k {
        let t = i as f32 / k as f32;
        let (p, d) = quad(a, b, c, t);
        let n = (-d.1, d.0);
        let width = w * (t * std::f32::consts::PI).sin().powf(0.6);
        let (r, fwd) = if i % 2 == 1 { (width, w * 0.45) } else { (width * 0.3, 0.0) };
        left.push((p.0 + n.0 * r + d.0 * fwd, p.1 + n.1 * r + d.1 * fwd));
        right.push((p.0 - n.0 * r + d.0 * fwd, p.1 - n.1 * r + d.1 * fwd));
    }
    left.push(c);
    right.reverse();
    left.extend(right);
    poly(&left)
}

/// Canary date palm, 200 tall: a scaly trunk and a crown of arching feathery fronds seen
/// from above, the fronds facing away darker than those hanging toward us.
fn palm_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("palm{v}"), |c| {
        let mut rng = Rng::new(300 + v as u32);
        let bark = c.linb("bark", (0.0, 0.0), (1.0, 0.0), &[(0.0, "#4a4642", 1.0), (0.4, "#80786c", 1.0), (1.0, "#302d2c", 1.0)]);
        let (h, lean) = (200.0, [14.0, -12.0, 5.0][v % 3]);
        let (tx, ty) = (lean, -h);
        let (wb, wt) = (10.0, 7.5);
        let (qx, qy) = (lean * 0.1, -h * 0.5);
        let mut s = shape(&nf!("M{} 0Q{} {} {} {}L{} {}Q{} {} {} 0Z", -wb, qx - wb, qy, tx - wt, ty, tx + wt, ty, qx + wb, qy, wb), &bark);
        let mut scars = String::new();
        for i in 1..28 {
            let t = i as f32 / 28.0;
            let ((px, py), _) = quad((0.0, 0.0), (qx, qy), (tx, ty), t);
            let w = wb + (wt - wb) * t;
            scars += &nf!("M{} {}q{} {} {} 0", px - w, py, w, 2.6, w * 2.0);
        }
        s += &with(line(&scars, "#26221f", 1.1), r#"opacity=".7""#);
        let mut fronds: Vec<(f32, String)> = Vec::new();
        let k = 15;
        let off = rng.range(0.0, 24.0);
        for i in 0..k {
            let a = (off + i as f32 * 360.0 / k as f32 + rng.range(-7.0, 7.0)).to_radians();
            let len = rng.range(78.0, 96.0);
            let (dx, dy) = (a.cos(), a.sin() * 0.5);
            let tip = (tx + dx * len, ty + dy * len + len * 0.34);
            let mid = (tx + dx * len * 0.55, ty + dy * len * 0.55 - len * 0.22);
            let light = (-0.6 * dx - 0.8 * a.sin()).clamp(-1.0, 1.0);
            let col = if dy < -0.15 {
                "#1c3832"
            } else if light > 0.3 {
                "#43705c"
            } else if light > -0.3 {
                "#305848"
            } else {
                "#24463b"
            };
            let mut fr = shape(&frond((tx, ty), mid, tip, 12.0, 7), col);
            fr += &line(&nf!("M{} {}Q{} {} {} {}", tx, ty, mid.0, mid.1, tip.0, tip.1), &mix(col, "#a8c8b0", 0.35), 1.1);
            fronds.push((dy, fr));
        }
        fronds.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, fr) in fronds {
            s += &fr;
        }
        s += &circle(tx, ty, 8.0, "#4a3f30");
        s += &circle(tx - 2.0, ty - 2.0, 3.0, "#8a7448");
        s
    })
}

/// Cypress, 120 tall: a dark flame of foliage, lit on its left.
fn cypress_stamp(c: &mut Canvas) -> String {
    c.stamp("cyp", |c| {
        let fill = c.linb("cypg", (0.0, 0.0), (1.0, 0.0), &[(0.0, "#3f6050", 1.0), (0.45, "#24413a", 1.0), (1.0, "#11221d", 1.0)]);
        let mut s = shape("M0 -120C14 -80 14 -14 4 0C-12 -10 -13 -74 0 -120Z", &fill);
        s += &with(line("M-3 -104Q-9 -60 -6 -18M3 -86Q2 -50 4 -24M-6 -70Q-8 -50 -4 -40", "#5e8572", 1.4), r#"opacity=".75""#);
        s += &with(line("M6 -90Q9 -50 6 -14", "#0b1612", 2.0), r#"opacity=".5""#);
        s
    })
}

/// Umbrella pine, about 150 wide and 110 tall: a curved trunk under a flat canopy.
fn pine_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("pine{v}"), |_| {
        let mut rng = Rng::new(400 + v as u32);
        let lean = [16.0, -14.0][v % 2];
        let (cx, cy) = (lean, -84.0);
        let mut s = line(&nf!("M0 0Q{} -50 {} {}", lean * 0.1, cx, cy + 8.0), "#3b3029", 6.0);
        s += &line(&nf!("M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}", cx, cy + 10.0, cx - 20.0, cy, cx - 36.0, cy - 2.0, cx, cy + 10.0, cx + 18.0, cy - 2.0, cx + 32.0, cy - 6.0), "#3b3029", 3.0);
        s += &shape(&blob(&mut rng, cx, cy - 12.0, 66.0, 0.36, 12, 0.1), "#18302a");
        for (dx, dy, r, col) in [(-24.0, -16.0, 32.0, "#244238"), (20.0, -14.0, 36.0, "#21403a"), (-2.0, -24.0, 28.0, "#2f5646"), (-30.0, -22.0, 18.0, "#3f6a56"), (12.0, -26.0, 16.0, "#36604e")] {
            s += &shape(&blob(&mut rng, cx + dx, cy + dy, r, 0.45, 9, 0.15), col);
        }
        let mut dots = String::new();
        for _ in 0..30 {
            dots += &nf!("M{} {}h.1", cx + rng.range(-50.0, 40.0), cy - 22.0 + rng.range(-10.0, 8.0));
        }
        s += &with(line(&dots, "#5c8a70", 2.6), r#"opacity=".6""#);
        s
    })
}

/// Olive tree, about 50 tall: a silvery crown on a twisted trunk.
fn olive_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("olv{v}"), |_| {
        let mut rng = Rng::new(500 + v as u32);
        let mut s = line("M0 0q-5 -9 1 -20M0 -8q6 -5 6 -14", "#3a342d", 3.0);
        s += &shape(&blob(&mut rng, 0.0, -30.0, 20.0, 0.7, 9, 0.22), "#34504c");
        s += &shape(&blob(&mut rng, -4.0, -34.0, 13.0, 0.7, 8, 0.25), "#4f6e68");
        let mut dots = String::new();
        for _ in 0..16 {
            dots += &nf!("M{} {}h.1", rng.range(-16.0, 14.0), -30.0 + rng.range(-12.0, 8.0));
        }
        s += &with(line(&dots, "#93aaa2", 2.2), r#"opacity=".7""#);
        s
    })
}

/// Round flowering shrub, about 30 wide.
fn shrub_stamp(c: &mut Canvas, name: &str, leaf: &str, flower: &str) -> String {
    let (leaf, flower) = (leaf.to_string(), flower.to_string());
    c.stamp(name, move |_| {
        let mut rng = Rng::new(name.len() as u32 * 77);
        let mut s = shape(&blob(&mut rng, 0.0, -12.0, 16.0, 0.7, 8, 0.2), &mix(&leaf, "#000000", 0.25));
        s += &shape(&blob(&mut rng, -3.0, -15.0, 11.0, 0.7, 7, 0.2), &leaf);
        let mut dots = String::new();
        for _ in 0..18 {
            dots += &nf!("M{} {}h.1", rng.range(-13.0, 13.0), -12.0 + rng.range(-9.0, 6.0));
        }
        s += &line(&dots, &flower, 3.0);
        s
    })
}

/// Colors of a painted house.
struct Tone {
    wall: &'static str,
    roof: &'static str,
    shutter: &'static str,
}

/// A house in the oblique view: front wall with framed, shuttered or lit windows, the side
/// wall facing the centre of the map, and a tiled hip roof of `d` depth.
#[allow(clippy::too_many_arguments)]
fn house(c: &mut Canvas, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32, d: f32, t: &Tone, lit: f32) -> String {
    let (x0, x1, top) = (x - w / 2.0, x + w / 2.0, y - h);
    let sk = (960.0 - x) * d / 1600.0;
    let mut s = ground_shadow(x + 10.0, y + 3.0, w * 0.65, 8.0, 0.32);
    if sk.abs() > 1.0 {
        let xs = if sk < 0.0 { x0 } else { x1 };
        s += &shape(&poly(&[(xs, y), (xs, top), (xs + sk, top - d), (xs + sk, y - d)]), &mix(t.wall, "#141c2c", 0.5));
    }
    let shade = c.linb("hsh", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#d0e0f8", 0.14), (0.55, "#000000", 0.0), (1.0, "#000000", 0.3)]);
    s += &rect(x0, top, w, h, t.wall);
    s += &rect(x0, top, w, h, &shade);
    s += &rect(x0, top, w, 3.0, &mix(t.wall, "#ffffff", 0.3));
    s += &rect(x0, y - 5.0, w, 5.0, &mix(t.wall, "#000000", 0.3));
    let floors = ((h - 8.0) / 22.0).floor().max(1.0) as usize;
    let cols = ((w - 6.0) / 16.0).floor().max(1.0) as usize;
    let (fh, cw) = ((h - 8.0) / floors as f32, w / cols as f32);
    let warm = c.glow("#ffc46a");
    let frame = mix(t.wall, "#f4ecd8", 0.45);
    for fl in 0..floors {
        for col in 0..cols {
            let wx = x0 + cw * (col as f32 + 0.5);
            let wy = top + 5.0 + fh * fl as f32 + fh * 0.2;
            let wh = fh * 0.55;
            s += &rect(wx - 5.0, wy - 1.5, 10.0, wh + 3.0, &frame);
            if rng.next() < lit {
                s += &lit_window(c, wx - 3.5, wy, 7.0, wh, &mix(t.wall, "#000000", 0.4));
                s += &circle(wx, wy + wh * 0.5, 12.0, &warm);
            } else {
                s += &rect(wx - 3.5, wy, 7.0, wh, t.shutter);
                s += &with(line(&nf!("M{} {}v{}", wx, wy, wh), &mix(t.shutter, "#000000", 0.4), 0.8), "");
            }
        }
    }
    // hip roof: back slope, hips, front slope, tile courses
    let ov = 3.0;
    let ry = top - d * 0.72;
    let (rx0, rx1) = (x0 + d * 0.45 + sk * 0.5, x1 - d * 0.45 + sk * 0.5);
    let (ex0, ex1) = (x0 - ov, x1 + ov);
    s += &shape(&poly(&[(rx0, ry), (rx1, ry), (ex1 + sk, top - d), (ex0 + sk, top - d)]), &mix(t.roof, "#1a1c2a", 0.45));
    s += &shape(&poly(&[(ex0, top + 1.0), (rx0, ry), (ex0 + sk, top - d)]), &mix(t.roof, "#1a1c2a", 0.25));
    s += &shape(&poly(&[(ex1, top + 1.0), (rx1, ry), (ex1 + sk, top - d)]), &mix(t.roof, "#1a1c2a", 0.35));
    s += &shape(&poly(&[(ex0, top + 1.0), (ex1, top + 1.0), (rx1, ry), (rx0, ry)]), &mix(t.roof, "#c8d4e8", 0.1));
    let mut tiles = String::new();
    for i in 1..4 {
        let k = i as f32 / 4.0;
        let yy = top + 1.0 + (ry - top - 1.0) * k;
        tiles += &nf!("M{} {}L{} {}", ex0 + (rx0 - ex0) * k, yy, ex1 + (rx1 - ex1) * k, yy);
    }
    s += &with(line(&tiles, &mix(t.roof, "#000000", 0.35), 1.0), r#"opacity=".6""#);
    s += &line(&nf!("M{} {}L{} {}", rx0, ry, rx1, ry), &mix(t.roof, "#ffffff", 0.25), 1.2);
    s += &line(&nf!("M{} {}L{} {}", ex0, top + 1.0, ex1, top + 1.0), &mix(t.roof, "#000000", 0.4), 1.6);
    s
}

/// A spray of bougainvillea blossom spilling over a wall or a pergola.
fn bougainvillea(rng: &mut Rng, x: f32, y: f32, r: f32) -> String {
    let mut s = with(shape(&blob(rng, x, y, r, 0.55, 8, 0.35), "#2a3e34"), r#"opacity=".8""#);
    for (col, k, sz) in [("#7c1d4c", 0.9, 4.2), ("#b22e72", 0.8, 3.4), ("#e0619e", 0.45, 2.4)] {
        let mut dots = String::new();
        for _ in 0..(r * k) as usize {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let rr = r * rng.next().sqrt();
            dots += &nf!("M{} {}h.1", x + rr * a.cos(), y + rr * a.sin() * 0.55);
        }
        s += &line(&dots, col, sz);
    }
    s
}

// ───────────────────────── 5 · Riviera Club, Sanremo 1931 ─────────────────────────

/// Ligurian façades at blue hour: ochre, rose, saffron and cream, with green shutters.
const RIVIERA_TONES: [Tone; 5] = [
    Tone { wall: "#b08a66", roof: "#8a5a44", shutter: "#3d5a4a" },
    Tone { wall: "#b47a70", roof: "#7e4e40", shutter: "#3a5648" },
    Tone { wall: "#c0a070", roof: "#8e5c46", shutter: "#40604e" },
    Tone { wall: "#c4b49a", roof: "#86563f", shutter: "#3d5a4a" },
    Tone { wall: "#a47a86", roof: "#7a4a3e", shutter: "#3a5648" },
];

fn riviera() -> String {
    let n = 5;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(51);
    let land = c.lin("land", (0.0, 0.0), (0.0, REGION_H), &[(0.0, "#3c5a56", 1.0), (0.5, "#35524c", 1.0), (1.0, "#2e4a4c", 1.0)]);
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, &land));
    for _ in 0..70 {
        let (x, y) = (rng.range(-40.0, 1100.0), rng.range(-40.0, REGION_H));
        let col = rng.pick(&["#4c6c58", "#253f3c", "#557457", "#3a5a5c"]);
        let r = rng.range(50.0, 140.0);
        let d = blob(&mut rng, x, y, r, 0.6, 7, 0.25);
        c.add(&with(shape(&d, col), r#"opacity=".3""#));
    }
    let tex = c.dabs("grass", 220.0, 260, &["#5d7d62", "#21383a", "#46685a", "#6f8c6c"], 9.0, 2.6, 5);
    c.add(&with(rect(0.0, 0.0, REGION_W, REGION_H, &tex), r#"opacity=".45""#));
    riviera_sea(&mut c, &tr, &mut rng);
    let mut l = Layer::default();
    riviera_town(&mut c, &tr, &mut l, &mut rng);
    riviera_gardens(&mut c, &tr, &mut l, &mut rng);
    riviera_heights(&mut c, &mut l, &mut rng);
    promenade(&mut c, &tr);
    club(&mut c, &mut l, &mut rng);
    promenade_props(&mut c, &tr, &mut l);
    c.add(&l.draw());
    // the warm breath of the lit club and town over the blue hour
    let warm = c.glow("#ffb860");
    c.add(&with(ellipse(1430.0, 600.0, 640.0, 380.0, &warm), r#"opacity=".22""#));
    c.add(&with(ellipse(230.0, 200.0, 360.0, 260.0, &warm), r#"opacity=".14""#));
    c.finish()
}

/// The bay: from the promenade's sea side up to the beach under the club, closed by a rocky
/// headland, with moonlight beginning to shimmer, boats and the club's yacht.
fn riviera_sea(c: &mut Canvas, tr: &Track, rng: &mut Rng) {
    let mut pts = tr.side_pts(0.0, 0.63, 40.0);
    pts.extend([(700.0, 846.0), (900.0, 866.0), (1100.0, 878.0), (1920.0, 880.0), (1920.0, 1600.0)]);
    let sea = c.lin("sea", (0.0, 860.0), (0.0, 1600.0), &[(0.0, "#4d7898", 1.0), (0.3, "#2d5675", 1.0), (1.0, "#193452", 1.0)]);
    c.add(&shape(&poly(&pts), &sea));
    // a soft column of moonlight
    let moon = c.radb("moon", 0.5, 0.1, &[(0.0, "#e4eef8", 0.6), (0.35, "#a8c4de", 0.24), (1.0, "#a8c4de", 0.0)]);
    c.add(&ellipse(1630.0, 1200.0, 200.0, 440.0, &moon));
    // ripples, brighter and denser in the moonlight
    let mut ripples = String::new();
    let mut glints = String::new();
    for _ in 0..900 {
        let y = rng.range(890.0, 1600.0);
        let x = rng.range(700.0, 1920.0);
        let k = (y - 880.0) / 720.0;
        if tr.dist(x, y) < 72.0 || !in_poly(&pts, x, y) {
            continue;
        }
        let w = rng.range(8.0, 28.0) * (0.5 + k);
        let d = nf!("M{} {}q{} {} {} 0", x, y, w / 2.0, -1.5 - 2.0 * k, w);
        if (x - 1630.0).abs() < (40.0 + 150.0 * k) * rng.range(0.3, 1.0) {
            glints += &d;
        } else {
            ripples += &d;
        }
    }
    c.add(&with(line(&ripples, "#8fb3d1", 1.3), r#"opacity=".3""#));
    c.add(&with(line(&glints, "#f4f8fc", 1.8), r#"opacity=".85""#));
    // reflections of the club's lights, trembling down the water
    let mut refl = String::new();
    for i in 0..26 {
        let x = 1130.0 + i as f32 * 26.0 + rng.range(-6.0, 6.0);
        let mut y = 900.0;
        while y < 1060.0 {
            let w = rng.range(4.0, 12.0);
            refl += &nf!("M{} {}h{}", x - w / 2.0, y, w);
            y += rng.range(6.0, 13.0);
        }
    }
    c.add(&with(line(&refl, "#ffcf80", 1.6), r#"opacity=".45""#));
    // foam along the beach and the sea wall
    c.add(&with(line("M1060 880Q1300 874 1500 881T1920 879", "#d6e6f0", 3.0), r#"opacity=".5""#));
    c.add(&with(line(&polyline(&tr.side_pts(0.0, 0.63, 68.0)), "#d6e6f0", 2.4), r#"opacity=".35""#));
    headland(c, rng);
    for (x, y, deg, col) in [(1180.0, 960.0, -12.0, "#3a6c8c"), (1330.0, 990.0, 8.0, "#9a3a2a"), (1470.0, 1420.0, -20.0, "#2f5f7a"), (1220.0, 1560.0, 15.0, "#a24a30"), (1800.0, 1480.0, 30.0, "#e0e2dc")] {
        let g = c.glow("#ffc870");
        let b = gozzo(g, x, y, deg, col);
        c.add(&b);
    }
    pier(c, 1520.0, 880.0, 1090.0);
    let y = yacht(c, 1680.0, 1130.0, 1.15);
    c.add(&y);
}

/// Even-odd point-in-polygon test.
fn in_poly(pts: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A small Ligurian fishing boat (gozzo) seen from above, with a lantern.
fn gozzo(glow: String, x: f32, y: f32, deg: f32, hull: &str) -> String {
    let body = format!(
        r##"<ellipse cx="2" cy="7" rx="26" ry="5" fill="#0d1c2c" opacity=".45"/><path d="M-26 0Q-14 -9 0 -9Q14 -9 26 0Q14 9 0 9Q-14 9 -26 0Z" fill="{hull}" stroke="{}" stroke-width="1.2"/><path d="M-20 0Q-10 -6 0 -6Q10 -6 20 0Q10 6 0 6Q-10 6 -20 0Z" fill="#6a4a32"/><path d="M-8 -6V6M6 -6V6" stroke="#4a3222" stroke-width="2"/><circle cx="14" cy="-1" r="16" fill="{glow}"/><circle cx="14" cy="-1" r="2.6" fill="#fff0c0"/>"##,
        mix(hull, "#000000", 0.45)
    );
    place(x, y, deg, 1.0, &body)
}

/// A wooden pier on piles from the beach out into the bay, with lamps.
fn pier(c: &mut Canvas, x: f32, y0: f32, y1: f32) {
    let mut s = with(rect(x - 12.0, y0 + 8.0, 30.0, y1 - y0, "#0d1c2c"), r#"opacity=".35""#);
    s += &rect(x - 14.0, y0, 28.0, y1 - y0, "#5a4a3c");
    let mut planks = String::new();
    let mut yy = y0 + 4.0;
    while yy < y1 {
        planks += &nf!("M{} {}h{}", x - 14.0, yy, 28.0);
        yy += 6.0;
    }
    s += &with(line(&planks, "#3e3229", 1.2), r#"opacity=".8""#);
    s += &line(&nf!("M{} {}V{}M{} {}V{}", x - 14.0, y0, y1, x + 14.0, y0, y1), "#2c241d", 2.0);
    let mut piles = String::new();
    let mut yy = y0 + 20.0;
    while yy < y1 + 4.0 {
        piles += &nf!("M{} {}v9M{} {}v9", x - 13.0, yy, x + 13.0, yy);
        yy += 26.0;
    }
    s += &line(&piles, "#2a2019", 3.0);
    s += &rect(x - 34.0, y1 - 4.0, 68.0, 16.0, "#5a4a3c");
    s += &with(line(&nf!("M{} {}h{}", x - 34.0, y1 + 12.0, 68.0), "#2a2019", 3.0), "");
    c.add(&s);
    for yy in [y0 + 70.0, y0 + 140.0, y1] {
        let lp = lamp_post(c, x + 15.0, yy, 40.0, "#2a3238", "#ffd38a");
        c.add(&lp);
        let mut r = String::new();
        let mut y = yy + 10.0;
        while y < yy + 70.0 {
            r += &nf!("M{} {}h{}", x + 26.0, y, 8.0 + (y - yy) * 0.1);
            y += 7.0;
        }
        c.add(&with(line(&r, "#ffd38a", 1.4), r#"opacity=".5""#));
    }
}

/// The club's motor yacht, moored: white hull, varnished deckhouse, lit portholes, dressed
/// overall with lights, and its reflection on the water.
fn yacht(c: &mut Canvas, x: f32, y: f32, s: f32) -> String {
    let hull = c.linb("yh", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#f2f5f8", 1.0), (0.6, "#c9d4df", 1.0), (1.0, "#8e9fb2", 1.0)]);
    let deck = c.linb("yd", (0.0, 0.0), (1.0, 0.0), &[(0.0, "#b07a4a", 1.0), (1.0, "#7a4e2c", 1.0)]);
    let win = c.linb("win", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#e9a74e", 1.0), (0.55, "#ffd98a", 1.0), (1.0, "#fff0c4", 1.0)]);
    let warm = c.glow("#ffd080");
    let mut b = String::new();
    // reflection: hull and lights trembling below
    b += r##"<path d="M-150 22Q-60 30 170 22L150 64Q0 74 -130 64Z" fill="#cfe0ee" opacity=".1"/>"##;
    b += r##"<path d="M-120 30h240M-100 42h200M-80 54h150" stroke="#ffe0a0" stroke-width="1.6" opacity=".35" stroke-dasharray="6 10"/>"##;
    // deck seen from above, hull side, boot top
    b += r##"<path d="M-150 -8Q-140 -26 -100 -28L110 -30Q150 -30 178 -14Q150 -6 110 -4L-100 -2Q-140 -2 -150 -8Z" fill="#d9c8a8" stroke="#8a7a62" stroke-width="1"/>"##;
    b += &format!(r##"<path d="M-152 -8L178 -14Q168 6 140 18L-120 22Q-148 14 -152 -8Z" fill="{hull}" stroke="#6f8196" stroke-width="1.2"/>"##);
    b += r##"<path d="M-142 12L150 10Q144 15 138 18L-120 22Q-136 18 -142 12Z" fill="#1c2c4c"/><path d="M-150 -6L176 -12" stroke="#c9a24a" stroke-width="1.6"/>"##;
    // deckhouse, wheelhouse and funnel
    b += &format!(r##"<path d="M-90 -28h140v-6q0 -14 -14 -14h-112q-14 0 -14 14Z" fill="{deck}" stroke="#4a2e1a" stroke-width="1"/><path d="M-92 -48h130l-4 -6h-122Z" fill="#e8ecef"/>"##);
    b += &format!(r##"<path d="M-20 -54h50v-14q0 -6 -6 -6h-38q-6 0 -6 6Z" fill="{deck}" stroke="#4a2e1a" stroke-width="1"/><path d="M-24 -74h58l-3 -4h-52Z" fill="#e8ecef"/><path d="M-6 -78h14l2 -20h-14Z" fill="#e6d2a4" stroke="#7a6440" stroke-width=".8"/><path d="M-4 -98h14l.6 -5h-14Z" fill="#1a1a1a"/>"##);
    for i in 0..8 {
        b += &rect(-82.0 + i as f32 * 16.0, -44.0, 10.0, 9.0, &win);
    }
    for i in 0..3 {
        b += &rect(-14.0 + i as f32 * 14.0, -68.0, 9.0, 8.0, &win);
    }
    for i in 0..11 {
        let px = -128.0 + i as f32 * 24.0;
        b += &circle(px, 2.0, 2.4, "#ffe2a0");
        b += &circle(px, 2.0, 8.0, &warm);
    }
    // masts, stays and the strings of lights dressing the ship
    b += r##"<path d="M-60 -48V-140M90 -30V-120" stroke="#8a7a62" stroke-width="2.2"/><path d="M-152 -10L-60 -140L90 -120L178 -16" fill="none" stroke="#9aa6b2" stroke-width=".7"/>"##;
    let mut bulbs = String::new();
    for (a, bb) in [((-152.0f32, -10.0f32), (-60.0f32, -140.0f32)), ((-60.0, -140.0), (90.0, -120.0)), ((90.0, -120.0), (178.0, -16.0))] {
        for i in 1..12 {
            let k = i as f32 / 12.0;
            bulbs += &nf!("M{} {}h.1", a.0 + (bb.0 - a.0) * k, a.1 + (bb.1 - a.1) * k);
        }
    }
    b += &with(line(&bulbs, "#ffcf70", 7.0), r#"opacity=".22""#);
    b += &line(&bulbs, "#ffeab8", 2.4);
    b += &circle(-60.0, -142.0, 2.6, "#fff");
    place(x, y, 0.0, s, &b)
}

/// Rocky headland at the right edge: cliffs with a villa, pines and bougainvillea.
fn headland(c: &mut Canvas, rng: &mut Rng) {
    let rock = c.lin("rock", (0.0, 1160.0), (0.0, 1360.0), &[(0.0, "#7a7470", 1.0), (0.5, "#5f5c5c", 1.0), (1.0, "#3e4048", 1.0)]);
    let side = c.lin("rocks", (1760.0, 0.0), (1830.0, 0.0), &[(0.0, "#4a4c54", 1.0), (1.0, "#6a6662", 1.0)]);
    let top = "M1806 880C1790 960 1784 1050 1800 1140C1812 1200 1850 1240 1920 1262V880Z";
    let face = "M1800 1140C1812 1200 1850 1240 1920 1262V1350C1860 1344 1806 1316 1782 1260C1770 1226 1776 1180 1800 1140Z";
    let west = "M1806 880C1790 960 1784 1050 1800 1140C1776 1180 1770 1226 1782 1260C1758 1200 1756 1080 1772 960C1778 920 1790 896 1806 880Z";
    c.add(&shape(face, &rock));
    c.add(&shape(west, &side));
    let mut strata = String::new();
    for i in 0..7 {
        let y = 1190.0 + i as f32 * 20.0;
        strata += &nf!("M{} {}Q{} {} 1920 {}", 1784.0 + i as f32 * 2.0, y + 40.0, 1850.0, y + 50.0 + i as f32 * 2.0, y + 72.0 + i as f32 * 3.0);
    }
    c.add(&with(line(&strata, "#2e3038", 1.6), r#"opacity=".5""#));
    let mut cracks = String::new();
    for _ in 0..22 {
        let x = rng.range(1776.0, 1910.0);
        let y = if x < 1800.0 { rng.range(950.0, 1250.0) } else { rng.range(1200.0, 1320.0) };
        cracks += &nf!("M{} {}l{} {}", x, y, rng.range(-5.0, 5.0), rng.range(10.0, 24.0));
    }
    c.add(&with(line(&cracks, "#26282e", 1.4), r#"opacity=".7""#));
    c.add(&with(line("M1782 1262C1806 1316 1860 1344 1920 1350M1772 960C1756 1080 1758 1200 1782 1262", "#d6e6f0", 3.0), r#"opacity=".4""#));
    c.add(&shape(top, "#34503f"));
    let tex = c.dabs("grass", 220.0, 260, &["#5d7d62", "#21383a", "#46685a", "#6f8c6c"], 9.0, 2.6, 5);
    c.add(&with(shape(top, &tex), r#"opacity=".5""#));
    c.add(&with(shape(top, "none"), r##"stroke="#24382e" stroke-width="2""##));
}

/// Town on the hill (left), villas in their gardens, terraces of olives and greenhouses of
/// the City of Flowers.
fn riviera_town(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    // terraces of the hillside (fasce): dry-stone walls following the slope
    let mut walls = String::new();
    for i in 0..26 {
        let y = 40.0 + i as f32 * 58.0;
        let x1 = if y < 980.0 { 500.0 } else { 300.0 };
        walls += &nf!("M{} {}C{} {} {} {} {} {}", -20.0, y, x1 * 0.3, y - 20.0, x1 * 0.62, y + 18.0, x1, y - 6.0);
    }
    c.add(&with(line(&walls, "#203430", 5.0), r#"opacity=".55""#));
    c.add(&with(line(&walls, "#7a8c7c", 1.4), r#"opacity=".4" transform="translate(0 -3)""#));
    // a stone lane winding down from the old town to the promenade
    let lane = "M470 300C300 420 480 560 330 660S190 860 330 960S640 1080 700 1240S880 1480 900 1600";
    c.add(&line(lane, "#26302c", 30.0));
    c.add(&line(lane, "#8a8270", 24.0));
    c.add(&with(band(lane, "#5e584c", 24.0), r#"stroke-dasharray="1.4 7" opacity=".7""#));
    // greenhouses of carnations on the terraces: glass catching the last light of the sky
    for (x, y) in [(60.0, 590.0), (150.0, 700.0), (60.0, 1180.0), (230.0, 1120.0), (420.0, 1450.0), (90.0, 1400.0)] {
        if tr.clear(x - 50.0, y - 30.0, x + 50.0, y, 10.0) {
            l.put(y, greenhouse(c, x, y));
        }
    }
    // the old town crowning the hill: stacked houses, a sanctuary with a dome
    for row in 0..7 {
        for col in 0..8 {
            let x = 20.0 + col as f32 * 56.0 + (row % 2) as f32 * 28.0 + rng.range(-8.0, 8.0);
            let y = 40.0 + row as f32 * 46.0 + rng.range(-5.0, 5.0);
            if x > 500.0 - row as f32 * 14.0 || (x > 250.0 && x < 380.0 && y > 120.0 && y < 230.0) {
                continue;
            }
            let s = depth(y);
            let t = &RIVIERA_TONES[(rng.next() * 5.0) as usize % 5];
            let (w, h) = (rng.range(44.0, 56.0) * s, rng.range(52.0, 84.0) * s);
            let hs = house(c, rng, x, y, w, h, 24.0 * s, t, 0.45);
            l.put(y, hs);
        }
    }
    l.put(225.0, church(c, 310.0, 225.0));
    // villas on the slope below the town, each in its garden
    let villas = [(120.0, 520.0), (340.0, 590.0), (170.0, 790.0), (420.0, 800.0), (110.0, 1010.0), (360.0, 1040.0), (560.0, 1180.0), (170.0, 1290.0), (430.0, 1330.0), (700.0, 1380.0), (290.0, 1540.0), (610.0, 1560.0), (820.0, 1300.0)];
    let cyp = cypress_stamp(c);
    let palms = [palm_stamp(c, 0), palm_stamp(c, 1), palm_stamp(c, 2)];
    for (i, (x, y)) in villas.into_iter().enumerate() {
        let s = depth(y);
        let (w, h) = (rng.range(86.0, 112.0) * s, rng.range(62.0, 84.0) * s);
        if !tr.clear(x - w / 2.0 - 20.0, y - h - 40.0, x + w / 2.0 + 20.0, y + 30.0, 5.0) {
            continue;
        }
        // garden: gravel, a low wall, flowers
        c.add(&with(shape(&nf!("M{} {}h{}l{} {}h{}Z", x - w * 0.7, y + 32.0, w * 1.4, -12.0, -48.0, -w * 1.4 + 24.0), "#6e7060"), r#"opacity=".5""#));
        c.add(&line(&nf!("M{} {}h{}", x - w * 0.7, y + 32.0, w * 1.4), "#8c8676", 4.0));
        let t = &RIVIERA_TONES[i % 5];
        let mut v = house(c, rng, x, y, w, h, 40.0 * s, t, 0.6);
        if i % 3 == 0 {
            v += &house(c, rng, x + w * 0.28, y - h + 6.0, w * 0.26, 30.0 * s, 16.0 * s, t, 0.7);
        }
        v += &bougainvillea(rng, x - w * 0.42, y - h * 0.3, 18.0 * s);
        v += &bougainvillea(rng, x + w * 0.5, y - 6.0, 12.0 * s);
        l.put(y, v);
        if i % 2 == 0 {
            l.put(y + 6.0, tree(&cyp, x - w * 0.5 - 18.0, y + 6.0, 0.95 * s, false, 20.0));
            l.put(y + 8.0, tree(&cyp, x + w * 0.5 + 16.0, y + 8.0, 0.82 * s, true, 20.0));
        } else {
            l.put(y + 14.0, tree(&palms[i % 3], x + w * 0.5 + 26.0, y + 14.0, 0.75 * s, i % 4 == 1, 60.0));
        }
    }
    // olive groves on the terraces, umbrella pines on the slope
    let olives = [olive_stamp(c, 0), olive_stamp(c, 1)];
    for i in 0..110 {
        let (x, y) = (rng.range(10.0, 540.0), rng.range(380.0, 1590.0));
        let ok = tr.clear(x - 22.0, y - 46.0, x + 22.0, y, 15.0) && !near_any(&villas, x, y, 80.0) && (x - 200.0).abs() + (y - 600.0).abs() > 0.0;
        if ok && !on_lane(x, y) {
            l.put(y, tree(&olives[i % 2], x, y, depth(y), i % 3 == 0, 18.0));
        }
    }
    let pines = [pine_stamp(c, 0), pine_stamp(c, 1)];
    for (i, (x, y)) in [(480.0, 380.0), (30.0, 660.0), (520.0, 980.0), (30.0, 1160.0), (860.0, 1560.0), (250.0, 900.0)].into_iter().enumerate() {
        if tr.clear(x - 70.0, y - 110.0, x + 70.0, y, 5.0) {
            l.put(y, tree(&pines[i % 2], x, y, depth(y), false, 60.0));
        }
    }
}

/// Whether (x, y) lies on the hillside lane (roughly).
fn on_lane(x: f32, y: f32) -> bool {
    let pts = [(470.0, 300.0), (380.0, 480.0), (330.0, 660.0), (250.0, 800.0), (330.0, 960.0), (560.0, 1080.0), (700.0, 1240.0), (840.0, 1420.0), (900.0, 1600.0)];
    pts.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((a.0 + dx * t - x).powi(2) + (a.1 + dy * t - y).powi(2)).sqrt() < 34.0
    })
}

/// Whether (x, y) is within `r` of one of `pts`.
fn near_any(pts: &[(f32, f32)], x: f32, y: f32, r: f32) -> bool {
    pts.iter().any(|p| (p.0 - x).abs() < r && (p.1 - y).abs() < r)
}

/// A flower greenhouse on a terrace: glass panes catching the sky.
fn greenhouse(c: &mut Canvas, x: f32, y: f32) -> String {
    let glass = c.linb("gls", (0.0, 0.0), (1.0, 1.0), &[(0.0, "#a8c4da", 1.0), (0.5, "#6f90aa", 1.0), (1.0, "#4a6a84", 1.0)]);
    let mut s = ground_shadow(x + 6.0, y + 2.0, 54.0, 6.0, 0.3);
    s += &rect(x - 48.0, y - 14.0, 96.0, 14.0, "#5f7c8e");
    s += &shape(&nf!("M{} {}L{} {}L{} {}L{} {}Z", x - 48.0, y - 14.0, x - 40.0, y - 34.0, x + 40.0, y - 34.0, x + 48.0, y - 14.0), &glass);
    let mut m = String::new();
    for i in 0..9 {
        let k = i as f32 / 8.0;
        m += &nf!("M{} {}L{} {}", x - 48.0 + 96.0 * k, y - 14.0, x - 40.0 + 80.0 * k, y - 34.0);
    }
    s += &with(line(&m, "#2f4658", 1.0), r#"opacity=".7""#);
    s += &line(&nf!("M{} {}h{}", x - 40.0, y - 34.0, 80.0), "#d8e6f0", 1.4);
    s += &with(rect(x - 46.0, y - 12.0, 92.0, 10.0, "#d0607a"), r#"opacity=".35""#);
    s
}

/// The sanctuary above the old town: a church with a dome and a bell tower.
fn church(c: &mut Canvas, x: f32, y: f32) -> String {
    let wall = "#c9b48e";
    let dome = c.linb("dome5", (0.0, 0.0), (1.0, 0.0), &[(0.0, "#8aa0b0", 1.0), (0.4, "#b8c8d4", 1.0), (1.0, "#4f6272", 1.0)]);
    let mut s = ground_shadow(x + 10.0, y + 2.0, 74.0, 10.0, 0.35);
    s += &rect(x - 50.0, y - 70.0, 100.0, 70.0, wall);
    s += &rect(x - 50.0, y - 70.0, 100.0, 70.0, &c.linb("hsh", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#d0e0f8", 0.14), (0.55, "#000000", 0.0), (1.0, "#000000", 0.3)]));
    s += &shape(&nf!("M{} {}L{} {}L{} {}Z", x - 56.0, y - 70.0, x, y - 100.0, x + 56.0, y - 70.0), "#d8c8a6");
    s += &with(line(&nf!("M{} {}L{} {}L{} {}", x - 56.0, y - 70.0, x, y - 100.0, x + 56.0, y - 70.0), "#8a7a5c", 1.4), "");
    s += &shape(&nf!("M{} {}v{}a{} {} 0 0 1 {} 0v{}Z", x - 12.0, y, -34.0, 12.0, 12.0, 24.0, 34.0), "#3a2a20");
    s += &circle(x, y - 84.0, 7.0, &c.linb("win", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#e9a74e", 1.0), (0.55, "#ffd98a", 1.0), (1.0, "#fff0c4", 1.0)]));
    s += &rect(x - 30.0, y - 128.0, 60.0, 30.0, "#d0bea0");
    s += &shape(&nf!("M{} {}a{} {} 0 0 1 {} 0Z", x - 32.0, y - 128.0, 32.0, 34.0, 64.0), &dome);
    s += &with(line(&nf!("M{} {}q{} {} {} {}M{} {}q{} {} {} {}", x - 16.0, y - 130.0, 2.0, -20.0, 14.0, -30.0, x + 16.0, y - 130.0, -2.0, -20.0, -14.0, -30.0), "#5a6e7e", 1.2), "");
    s += &rect(x - 4.0, y - 172.0, 8.0, 12.0, "#d8c8a6");
    s += &line(&nf!("M{} {}v{}M{} {}h{}", x, y - 172.0, -14.0, x - 5.0, y - 182.0, 10.0), "#c9a24a", 1.6);
    for i in 0..4 {
        s += &lit_window(c, x - 24.0 + i as f32 * 14.0, y - 122.0, 6.0, 14.0, "#7a6a50");
    }
    let bx = x + 64.0;
    s += &rect(bx - 14.0, y - 140.0, 28.0, 140.0, "#bda882");
    s += &rect(bx + 6.0, y - 140.0, 8.0, 140.0, "#9a8664");
    s += &rect(bx - 9.0, y - 128.0, 18.0, 22.0, "#2a2620");
    s += &shape(&nf!("M{} {}a{} {} 0 0 1 {} 0Z", bx - 9.0, y - 128.0, 9.0, 8.0, 18.0), "#2a2620");
    s += &circle(bx, y - 113.0, 5.0, "#c9a24a");
    s += &shape(&nf!("M{} {}L{} {}L{} {}Z", bx - 17.0, y - 140.0, bx, y - 178.0, bx + 17.0, y - 140.0), "#7e5a46");
    s
}

/// The gardens of the promenade inside its bend and of the club: lawns, flower beds,
/// palms, a bandstand, a fountain and the drive with parked motor cars.
fn riviera_gardens(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let lawn = c.radb("lawn5", 0.5, 0.45, &[(0.0, "#557a5c", 1.0), (1.0, "#365a4a", 1.0)]);
    let gravel = "#8c8676";
    // inside the bend: a round lawn with a ring walk and beds
    c.add(&ellipse(1150.0, 1270.0, 190.0, 140.0, &lawn));
    c.add(&with(ellipse(1150.0, 1270.0, 122.0, 80.0, "none"), &format!(r#"stroke="{gravel}" stroke-width="12""#)));
    for (x, y, col) in [(1040.0, 1210.0, "#c04a6a"), (1258.0, 1210.0, "#d8a040"), (1040.0, 1330.0, "#d8a040"), (1258.0, 1330.0, "#c04a6a")] {
        c.add(&ellipse(x, y, 30.0, 17.0, "#2a4636"));
        let mut dots = String::new();
        for _ in 0..30 {
            dots += &nf!("M{} {}h.1", x + rng.range(-24.0, 24.0), y + rng.range(-12.0, 12.0));
        }
        c.add(&line(&dots, col, 3.2));
    }
    l.put(1290.0, bandstand(c, 1150.0, 1290.0));
    // the club's garden between the path and the club: lawn, hedges, a fountain, the drive
    c.add(&shape("M660 330C740 250 900 210 1000 230C1070 250 1100 330 1096 420C1094 600 1110 760 1080 850C960 870 760 860 690 830C640 780 616 690 640 600C650 500 620 400 660 330Z", &lawn));
    let hedge = "M700 470C800 440 900 440 1010 470M700 780C820 800 940 800 1060 790";
    c.add(&line(hedge, "#1d3a2e", 16.0));
    c.add(&with(line(hedge, "#3f6a50", 10.0), r#"transform="translate(-2 -4)""#));
    let drive = "M640 690C760 700 900 700 1110 696";
    c.add(&line(drive, "#5e5a4e", 40.0));
    c.add(&line(drive, gravel, 34.0));
    c.add(&with(band(drive, "#6e6a5c", 34.0), r#"stroke-dasharray="1.4 9" opacity=".6""#));
    c.add(&ellipse(1030.0, 640.0, 70.0, 32.0, gravel));
    let fo = fountain(c, 860.0, 590.0, 46.0);
    c.add(&fo);
    l.put(676.0, motor_car(1000.0, 676.0, "#6e1a26", false));
    l.put(712.0, motor_car(1080.0, 712.0, "#1c2c4c", true));
    l.put(650.0, motor_car(930.0, 650.0, "#e6dcc4", false));
    // palms: the promenade's avenue and the club's garden
    let palms = [palm_stamp(c, 0), palm_stamp(c, 1), palm_stamp(c, 2)];
    let mut spots = Vec::new();
    for t in tr.every(0.02, 0.98, 140.0, 120.0) {
        spots.push(tr.side_pt(t, -120.0));
    }
    spots.extend([(990.0, 520.0), (760.0, 830.0), (1010.0, 830.0), (950.0, 370.0), (1040.0, 250.0), (990.0, 1230.0), (1300.0, 1260.0), (870.0, 230.0), (1230.0, 1370.0)]);
    for (i, (x, y)) in spots.into_iter().enumerate() {
        let s = rng.range(0.85, 1.12) * depth(y);
        let h = 200.0 * s;
        if tr.clear(x - h * 0.45, y - h * 1.2, x + h * 0.45, y + 4.0, 0.0) && !(x > 1060.0 && y < 820.0) {
            l.put(y, tree(&palms[i % 3], x, y, s, i % 2 == 0, 60.0));
        }
    }
    let shr = shrub_stamp(c, "shr5", "#2f5444", "#d65a8a");
    let shr2 = shrub_stamp(c, "shs5", "#2f5444", "#e8c060");
    for i in 0..40 {
        let (x, y) = (rng.range(660.0, 1080.0), rng.range(260.0, 840.0));
        if tr.clear(x - 16.0, y - 26.0, x + 16.0, y, 8.0) && !(620.0..720.0).contains(&y) && (x - 860.0).abs() + (y - 590.0).abs() > 90.0 {
            l.put(y, tree(if i % 2 == 0 { &shr } else { &shr2 }, x, y, depth(y), i % 3 == 0, 14.0));
        }
    }
    for (x, y) in [(700.0, 760.0), (1060.0, 560.0), (800.0, 520.0), (1290.0, 1100.0)] {
        if tr.clear(x - 22.0, y - 28.0, x + 22.0, y, 5.0) {
            l.put(y, agave(rng, x, y));
        }
    }
}

/// The hill behind the club and the headland: villas among cypresses, pines and palms.
fn riviera_heights(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let cyp = cypress_stamp(c);
    let pines = [pine_stamp(c, 0), pine_stamp(c, 1)];
    let palms = [palm_stamp(c, 0), palm_stamp(c, 1), palm_stamp(c, 2)];
    let olives = [olive_stamp(c, 0), olive_stamp(c, 1)];
    // garden walks of the hill
    c.add(&line("M1100 250C1250 230 1400 250 1560 236S1800 160 1920 170", "#5e5a4e", 22.0));
    c.add(&line("M1100 250C1250 230 1400 250 1560 236S1800 160 1920 170", "#8c8676", 17.0));
    for (i, (x, y, w, h)) in [(1180.0, 200.0, 110.0, 70.0), (1400.0, 150.0, 96.0, 62.0), (1880.0, 480.0, 90.0, 70.0), (1250.0, 90.0, 80.0, 56.0), (1880.0, 1010.0, 84.0, 64.0)].into_iter().enumerate() {
        let s = depth(y);
        let t = &RIVIERA_TONES[(i + 2) % 5];
        let mut v = house(c, rng, x, y, w * s, h * s, 38.0 * s, t, 0.65);
        v += &bougainvillea(rng, x - w * 0.4 * s, y - h * 0.3 * s, 16.0 * s);
        l.put(y, v);
    }
    for i in 0..9 {
        let x = 1606.0 + i as f32 * 32.0;
        l.put(192.0, tree(&cyp, x, 192.0, 0.8, i % 2 == 0, 16.0));
    }
    for (i, (x, y)) in [(1090.0, 330.0), (1330.0, 260.0), (1560.0, 120.0), (1900.0, 360.0), (1080.0, 120.0), (1700.0, 90.0)].into_iter().enumerate() {
        l.put(y, tree(&pines[i % 2], x, y, depth(y), i % 3 == 0, 60.0));
    }
    for (i, (x, y)) in [(1840.0, 600.0), (1880.0, 760.0), (1830.0, 900.0), (1900.0, 1180.0), (1820.0, 1080.0)].into_iter().enumerate() {
        l.put(y, tree(&palms[i % 3], x, y, 0.9 * depth(y), i % 2 == 1, 60.0));
    }
    for (x, y) in [(1110.0, 420.0), (1290.0, 300.0), (1500.0, 280.0), (1780.0, 380.0), (1840.0, 960.0), (1520.0, 60.0), (1150.0, 50.0)] {
        l.put(y, tree(&cyp, x, y, depth(y), false, 18.0));
    }
    for i in 0..30 {
        let (x, y) = (rng.range(1080.0, 1900.0), rng.range(20.0, 160.0));
        if !(1580.0..1890.0).contains(&x) || y < 150.0 {
            l.put(y, tree(&olives[i % 2], x, y, depth(y), i % 2 == 0, 18.0));
        }
    }
}

/// A 1930s touring car seen from above and in front: long bonnet, running boards, chrome.
fn motor_car(x: f32, y: f32, body: &str, flip: bool) -> String {
    let dark = mix(body, "#000000", 0.45);
    let hi = mix(body, "#ffffff", 0.35);
    let inner = format!(
        r##"<ellipse cx="0" cy="2" rx="40" ry="8" fill="#000" opacity=".35"/><circle cx="-24" cy="-4" r="7" fill="#1a1a1a"/><circle cx="22" cy="-4" r="7" fill="#1a1a1a"/><circle cx="-24" cy="-4" r="3" fill="#b9bdc5"/><circle cx="22" cy="-4" r="3" fill="#b9bdc5"/><path d="M-38 -8Q-38 -18 -26 -18H4L10 -30H26Q30 -30 32 -24L38 -16Q40 -8 36 -6H-36Z" fill="{body}" stroke="{dark}" stroke-width="1"/><path d="M-34 -16Q-30 -24 -18 -24H2L-2 -18H-26Q-34 -18 -34 -16Z" fill="{hi}" opacity=".5"/><path d="M12 -28H25L30 -18H8Z" fill="#9ab0c4" opacity=".8"/><path d="M-38 -7H38" stroke="#d9dde2" stroke-width="1.6"/><circle cx="-37" cy="-12" r="2.4" fill="#fff2c0"/><path d="M-36 -18L-20 -18" stroke="{dark}" stroke-width=".8"/>"##
    );
    place(x, y, 0.0, if flip { -1.0 } else { 1.0 }, &inner).replace("scale(-1)", "scale(-1 1)")
}

/// Agave: a rosette of stiff blue-grey leaves.
fn agave(rng: &mut Rng, x: f32, y: f32) -> String {
    let mut s = ground_shadow(x + 4.0, y + 1.0, 22.0, 6.0, 0.3);
    for i in 0..11 {
        let a = (-180.0 + i as f32 * 18.0 + rng.range(-5.0, 5.0)).to_radians();
        let len = rng.range(18.0, 28.0);
        let (tx, ty) = (x + a.cos() * len, y + a.sin() * len * 0.9);
        let col = if i % 2 == 0 { "#5f8a8a" } else { "#4a7474" };
        s += &shape(&nf!("M{} {}Q{} {} {} {}Q{} {} {} {}Z", x - 3.0, y, (x + tx) / 2.0 - 3.0, (y + ty) / 2.0, tx, ty, (x + tx) / 2.0 + 3.0, (y + ty) / 2.0, x + 3.0, y), col);
    }
    s
}

/// Octagonal bandstand with a lit interior and a zinc dome.
fn bandstand(c: &mut Canvas, x: f32, y: f32) -> String {
    let warm = c.glow("#ffc870");
    let roof = c.linb("bsr", (0.0, 0.0), (1.0, 0.0), &[(0.0, "#6f8a96", 1.0), (0.4, "#9fb4c0", 1.0), (1.0, "#3f5260", 1.0)]);
    let mut s = ground_shadow(x + 8.0, y + 4.0, 58.0, 14.0, 0.35);
    s += &ellipse(x, y, 52.0, 18.0, "#b9b2a0");
    s += &with(ellipse(x, y + 4.0, 52.0, 18.0, "none"), r##"stroke="#7a7466" stroke-width="5""##);
    s += &circle(x, y - 30.0, 90.0, &warm);
    s += &ellipse(x, y - 4.0, 40.0, 12.0, "#ffe0a0");
    // music stands and chairs waiting for the band
    for i in 0..5 {
        let px = x - 24.0 + i as f32 * 12.0;
        s += &line(&nf!("M{} {}v-10M{} {}h7", px, y - 2.0, px - 3.5, y - 12.0), "#3a3a3a", 1.2);
    }
    let mut cols = String::new();
    for i in 0..7 {
        let cx = x - 44.0 + i as f32 * 14.7;
        cols += &nf!("M{} {}V{}", cx, y + 4.0 - ((cx - x).abs() / 44.0).powi(2) * 8.0, y - 52.0);
    }
    s += &line(&cols, "#2c3a40", 2.4);
    s += &line(&nf!("M{} {}h{}", x - 46.0, y - 10.0, 92.0), "#c9a24a", 1.4);
    s += &shape(&nf!("M{} {}Q{} {} {} {}Q{} {} {} {}Z", x - 56.0, y - 52.0, x - 40.0, y - 96.0, x, y - 100.0, x + 40.0, y - 96.0, x + 56.0, y - 52.0), &roof);
    s += &ellipse(x, y - 52.0, 56.0, 9.0, "#2c3a40");
    s += &line(&nf!("M{} {}v{}", x, y - 100.0, -14.0), "#c9a24a", 2.0);
    s += &circle(x, y - 116.0, 3.0, "#c9a24a");
    s
}

/// Round basin with a jet of water.
fn fountain(c: &mut Canvas, x: f32, y: f32, r: f32) -> String {
    let water = c.radb("fw5", 0.4, 0.3, &[(0.0, "#9cc0d8", 1.0), (1.0, "#2f5672", 1.0)]);
    let mut s = ground_shadow(x + 6.0, y + 6.0, r + 10.0, (r + 10.0) * 0.5, 0.3);
    s += &ellipse(x, y + 4.0, r + 6.0, (r + 6.0) * 0.5, "#6c7078");
    s += &ellipse(x, y, r + 6.0, (r + 6.0) * 0.5, "#c8ccd0");
    s += &ellipse(x, y, r, r * 0.5, &water);
    s += &with(ellipse(x, y, r * 0.6, r * 0.3, "none"), r##"stroke="#dce8f0" stroke-width="1.2" opacity=".5""##);
    s += &rect(x - 4.0, y - 24.0, 8.0, 24.0, "#c8ccd0");
    s += &with(line(&nf!("M{} {}q{} {} {} {}M{} {}q{} {} {} {}M{} {}v{}", x, y - 30.0, -14.0, -8.0, -20.0, 18.0, x, y - 30.0, 14.0, -8.0, 20.0, 18.0, x, y - 26.0, -18.0), "#e8f2fa", 1.6), r#"opacity=".8""#);
    s
}

/// The Riviera Club: a white Art Deco seaside club with a rounded pavilion, a stepped tower,
/// porthole windows, a terrace of striped umbrellas and card tables under strings of lights,
/// a curved staircase down to the beach, and its tennis court behind.
fn club(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let base = 702.0;
    let white = c.lin("cw", (0.0, 300.0), (0.0, base), &[(0.0, "#c2cee0", 1.0), (0.55, "#e2e8ef", 1.0), (1.0, "#f8eacc", 1.0)]);
    let shade = c.lin("cs", (0.0, 300.0), (0.0, base), &[(0.0, "#76869e", 1.0), (1.0, "#a49eaa", 1.0)]);
    let roof = "#d4dce6";
    let warm = c.glow("#ffc870");
    let win = c.linb("win", (0.0, 0.0), (0.0, 1.0), &[(0.0, "#e9a74e", 1.0), (0.55, "#ffd98a", 1.0), (1.0, "#fff0c4", 1.0)]);
    let line_c = "#7d8ba0";
    // tennis court of red clay behind the club, with its fence and lamps
    let mut t = ground_shadow(1720.0, 330.0, 150.0, 30.0, 0.25);
    t += &shape("M1610 210L1850 210L1866 330L1594 330Z", "#9a5a42");
    t += &with(shape("M1610 210L1850 210L1866 330L1594 330Z", "none"), r##"stroke="#5a3a2c" stroke-width="3""##);
    t += &with(line("M1630 222L1830 222L1842 318L1618 318ZM1730 222V318M1626 270H1836M1666 222L1660 318M1794 222L1802 318", "#e6d6c2", 1.8), r#"opacity=".8""#);
    t += &line("M1620 271H1840", "#2a2a2a", 2.0);
    l.put(330.0, t);
    // beach under the terrace: bathing cabins, deck chairs, furled umbrellas
    let sand = c.lin("sand", (0.0, 820.0), (0.0, 884.0), &[(0.0, "#8a8472", 1.0), (1.0, "#a69e86", 1.0)]);
    c.add(&shape("M1060 820H1920V882Q1500 876 1100 880L1060 872Z", &sand));
    let tex = c.dabs("sandt", 120.0, 90, &["#bfb59a", "#6f6a5c"], 4.0, 1.6, 9);
    c.add(&with(shape("M1060 820H1920V882Q1500 876 1100 880L1060 872Z", &tex), r#"opacity=".5""#));
    for i in 0..8 {
        let x = 1100.0 + i as f32 * 34.0;
        l.put(866.0, cabin(x, 866.0, if i % 2 == 0 { "#2f6f8a" } else { "#b8503a" }));
    }
    for i in 0..6 {
        let x = 1400.0 + i as f32 * 40.0;
        if (x - 1520.0).abs() < 30.0 {
            continue;
        }
        let mut s = line(&nf!("M{} 866V826", x), "#3a3530", 1.6);
        s += &shape(&nf!("M{} 828l-4 22h8Z", x), if i % 2 == 0 { "#1f6a6e" } else { "#c0563c" });
        s += &shape(&nf!("M{} 862l14 -2l3 8l-14 2Z", x + 6.0), "#e8e0cc");
        l.put(866.0, s);
    }
    // halo of the lit club against the blue hour
    let mut b = with(ellipse(1440.0, 560.0, 520.0, 300.0, &warm), r#"opacity=".4""#);
    b += &with(shape("M1680 702L1830 742L1830 720L1680 690Z", "#0e1c28"), r#"opacity=".25""#);
    // right wing with portholes and a roof garden
    b += &shape("M1680 702V600H1790V702Z", &white);
    b += &shape("M1680 600L1676 586H1786L1790 600Z", roof);
    for i in 0..3 {
        let px = 1702.0 + i as f32 * 34.0;
        b += &circle(px, 628.0, 9.0, &win);
        b += &with(circle(px, 628.0, 9.0, "none"), &format!(r#"stroke="{line_c}" stroke-width="2.4""#));
    }
    b += &rect(1690.0, 656.0, 92.0, 34.0, &win);
    b += &line("M1690 656h92M1713 656v34M1736 656v34M1759 656v34", line_c, 1.4);
    b += &umbrella(1720.0, 596.0, 18.0, "#c0563c", "#f2ece0");
    b += &umbrella(1764.0, 598.0, 18.0, "#1f6a6e", "#eef0ea");
    // main block: roof terrace, front, cornice and the cantilevered balcony
    b += &shape("M1178 448L1658 448L1680 520L1200 520Z", roof);
    b += &with(shape("M1178 448L1658 448L1680 520L1200 520Z", "none"), &format!(r#"stroke="{line_c}" stroke-width="1.5""#));
    b += &line("M1182 452H1656", "#f4f7fa", 3.0);
    b += &shape("M1200 520L1178 448V470L1200 540Z", &shade);
    b += &rect(1200.0, 520.0, 480.0, base - 520.0, &white);
    b += &line("M1200 522H1680", "#f8fafc", 3.0);
    b += &line("M1200 528H1680", "#9fb0c4", 1.4);
    // speed lines and ribbon windows of the first floor
    for (x0, x1) in [(1214.0, 1386.0), (1494.0, 1666.0)] {
        b += &rect(x0, 546.0, x1 - x0, 36.0, &win);
        let mut m = String::new();
        let mut x = x0 + 21.5;
        while x < x1 - 2.0 {
            m += &nf!("M{} 546v36", x);
            x += 21.5;
        }
        b += &line(&m, "#8a7a5a", 1.6);
        b += &line(&nf!("M{} 564h{}", x0, x1 - x0), "#8a7a5a", 1.0);
        b += &circle((x0 + x1) / 2.0, 564.0, 110.0, &warm);
    }
    b += &shape("M1196 596H1684A6 6 0 0 1 1684 608H1196A6 6 0 0 1 1196 596Z", "#f6f8fa");
    b += &with(rect(1200.0, 608.0, 480.0, 8.0, "#5a6a80"), r#"opacity=".35""#);
    b += &line("M1196 608H1684", "#8e9cb2", 1.6);
    let mut rail = String::new();
    let mut x = 1200.0;
    while x < 1680.0 {
        rail += &nf!("M{} 596v-10", x);
        x += 8.0;
    }
    b += &with(line(&rail, "#e6ebf0", 1.4), r#"opacity=".9""#);
    b += &line("M1196 586H1684", "#f4f7fa", 2.2);
    // ground-floor arcade of tall arched windows
    let mut x = 1212.0;
    while x < 1672.0 {
        if !(1386.0..1494.0).contains(&x) {
            b += &shape(&nf!("M{} 694V640a{} {} 0 0 1 {} 0V694Z", x, 13.0, 13.0, 26.0), &win);
            b += &line(&nf!("M{} 694V628M{} 662h26", x + 13.0, x), "#8a7a5a", 1.2);
            b += &circle(x + 13.0, 668.0, 28.0, &warm);
        }
        x += 36.0;
    }
    // rounded pavilion on the left: a white drum with wrapping windows and portholes
    let drum = c.lin("drum", (1120.0, 0.0), (1260.0, 0.0), &[(0.0, "#94a2b8", 1.0), (0.3, "#eef2f6", 1.0), (0.75, "#d0d8e2", 1.0), (1.0, "#8a98ae", 1.0)]);
    b += &shape("M1120 464V690A70 24 0 0 0 1260 690V464Z", &drum);
    b += &ellipse(1190.0, 464.0, 70.0, 24.0, roof);
    b += &with(ellipse(1190.0, 464.0, 70.0, 24.0, "none"), &format!(r#"stroke="{line_c}" stroke-width="1.5""#));
    b += &with(ellipse(1190.0, 462.0, 62.0, 20.0, "none"), r##"stroke="#f6f8fa" stroke-width="3""##);
    b += &shape("M1122 556A70 24 0 0 0 1258 556V592A70 24 0 0 1 1122 592Z", &win);
    b += &shape("M1122 636A70 24 0 0 0 1258 636V680A70 24 0 0 1 1122 680Z", &win);
    b += &shape("M1118 600A72 25 0 0 0 1262 600V610A72 25 0 0 1 1118 610Z", "#f6f8fa");
    let mut m = String::new();
    for i in 0..9 {
        let a = (i as f32 + 0.5) / 9.0 * std::f32::consts::PI;
        let px = 1190.0 - 70.0 * a.cos();
        let py = 24.0 * a.sin();
        m += &nf!("M{} {}v{}M{} {}v{}", px, 556.0 + py, 36.0, px, 636.0 + py, 44.0);
    }
    b += &line(&m, "#8a7a5a", 1.4);
    for i in 0..5 {
        let a = (i as f32 + 0.5) / 5.0 * std::f32::consts::PI;
        let px = 1190.0 - 66.0 * a.cos();
        let py = 504.0 + 24.0 * a.sin();
        b += &ellipse(px, py, 8.0 * a.sin().max(0.35), 8.0, &win);
        b += &with(ellipse(px, py, 8.0 * a.sin().max(0.35), 8.0, "none"), &format!(r#"stroke="{line_c}" stroke-width="2.2""#));
    }
    b += &with(shape("M1120 464V690A70 24 0 0 0 1260 690V464", "none"), &format!(r#"stroke="{line_c}" stroke-width="1.5""#));
    // the stepped tower: a glazed strip, portholes, fins, a gilded sunburst and the flag
    b += &shape("M1394 330L1386 306H1478L1486 330Z", roof);
    b += &rect(1394.0, 330.0, 92.0, 190.0, &white);
    b += &shape("M1394 330V520L1386 496V306Z", &shade);
    b += &shape("M1406 306L1400 290H1466L1474 306Z", roof);
    b += &rect(1414.0, 262.0, 52.0, 44.0, &white);
    b += &shape("M1414 262L1410 252H1462L1466 262Z", roof);
    b += &rect(1428.0, 346.0, 24.0, 250.0, &win);
    let mut m = String::new();
    for i in 0..11 {
        m += &nf!("M1428 {}h24", 368.0 + i as f32 * 22.0);
    }
    b += &line(&m, "#8a7a5a", 1.4);
    b += &line("M1404 336V514M1476 336V514", "#f4f7fa", 3.0);
    b += &line("M1407 336V514M1479 336V514", "#9aa8bc", 1.2);
    for y in [372.0, 420.0, 468.0] {
        for x in [1414.0, 1466.0] {
            b += &circle(x, y, 7.0, &win);
            b += &with(circle(x, y, 7.0, "none"), &format!(r#"stroke="{line_c}" stroke-width="2.2""#));
        }
    }
    let mut rays = String::new();
    for i in 0..9 {
        let a = (180.0 + i as f32 * 22.5).to_radians();
        rays += &nf!("M{} {}L{} {}", 1440.0 + 9.0 * a.cos(), 300.0 + 9.0 * a.sin(), 1440.0 + 23.0 * a.cos(), 300.0 + 23.0 * a.sin());
    }
    b += &line(&rays, "#c9a24a", 2.2);
    b += &circle(1440.0, 300.0, 7.0, "#c9a24a");
    b += &line("M1440 252V170", "#9aa6b2", 2.4);
    b += &shape("M1441 172Q1460 170 1480 180Q1460 186 1441 190Z", "#1f6a6e");
    b += &shape("M1441 180Q1460 178 1480 180Q1460 186 1441 190Z", "#c9a24a");
    // entrance: glowing doors under a rounded canopy, lanterns
    b += &rect(1412.0, 616.0, 56.0, 86.0, &win);
    b += &line("M1426 616V702M1440 616V702M1454 616V702", "#8a7a5a", 1.4);
    b += &circle(1440.0, 660.0, 80.0, &warm);
    b += &shape("M1378 600H1502A10 6 0 0 1 1502 612H1378A10 6 0 0 1 1378 600Z", "#f2f5f8");
    b += &line("M1378 612H1502", "#8e9cb2", 2.0);
    for x in [1400.0, 1480.0] {
        b += &circle(x, 640.0, 5.0, "#fff0c0");
        b += &circle(x, 640.0, 20.0, &warm);
    }
    // flagpoles and the pergola of bougainvillea on the roof
    for x in [1230.0, 1640.0] {
        b += &line(&nf!("M{} 470V400", x), "#9aa6b2", 1.8);
        b += &shape(&nf!("M{} 402q14 2 26 6q-12 4 -26 7Z", x), "#b03a3a");
    }
    b += &line("M1520 470h120M1520 490h120M1530 466v28M1560 466v28M1590 466v28M1620 466v28", "#8a6a4a", 2.4);
    b += &bougainvillea(rng, 1560.0, 474.0, 24.0);
    b += &bougainvillea(rng, 1614.0, 482.0, 18.0);
    b += &bougainvillea(rng, 1256.0, 690.0, 20.0);
    b += &bougainvillea(rng, 1676.0, 694.0, 16.0);
    for x in [1260.0, 1320.0] {
        b += &umbrella(x, 500.0, 18.0, "#1f6a6e", "#eef0ea");
    }
    l.put(base - 2.0, b);
    // the terrace: chequered terrazzo, warm light from the windows
    let terr = c.lin("terr", (0.0, base), (0.0, 800.0), &[(0.0, "#c4c0b4", 1.0), (1.0, "#a4a49a", 1.0)]);
    let mut t = shape("M1090 702H1790V800H1090Z", &terr);
    let mut chk = String::new();
    for i in 0..17 {
        for j in 0..4 {
            if (i + j) % 2 == 0 {
                chk += &nf!("M{} {}h40v24h-40Z", 1090.0 + i as f32 * 40.0, 704.0 + j as f32 * 24.0);
            }
        }
    }
    t += &with(shape(&chk, "#8a9696"), r#"opacity=".35""#);
    t += &with(ellipse(1440.0, 744.0, 380.0, 60.0, &warm), r#"opacity=".75""#);
    l.put(703.0, t);
    // front balustrade on its retaining wall, and the staircase curving down to the beach
    let wall = c.lin("cwall", (0.0, 800.0), (0.0, 830.0), &[(0.0, "#c8ced6", 1.0), (1.0, "#7e8a98", 1.0)]);
    let mut fr = shape("M1090 800H1700V830H1090Z", &wall);
    fr += &line("M1090 830H1700", "#4a5664", 2.0);
    let mut bal = String::new();
    let mut x = 1094.0;
    while x < 1698.0 {
        bal += &nf!("M{} 800v-12", x);
        x += 7.0;
    }
    fr += &line(&bal, "#dfe5ec", 3.0);
    fr += &line("M1090 787H1700", "#f2f5f8", 4.5);
    // the stair: a sweep of steps curving down from the terrace to the sand
    let stair = "M1690 804C1730 806 1764 822 1778 870";
    fr += &with(line(stair, "#0e1c28", 46.0), r#"opacity=".3" transform="translate(6 4)""#);
    fr += &band(stair, "#8e9aaa", 42.0);
    fr += &band(stair, "#dfe4ea", 38.0);
    fr += &with(band(stair, "#8e9aaa", 38.0), r#"stroke-dasharray="2.2 4.2""#);
    fr += &with(line("M1690 784C1740 786 1786 806 1802 862", "#f2f5f8", 4.0), "");
    fr += &line("M1690 790C1740 792 1786 812 1802 868", "#7e8a98", 2.0);
    fr += &line("M1802 868v-20", "#e6ebf0", 6.0);
    fr += &circle(1802.0, 846.0, 5.0, "#fff0c0");
    fr += &circle(1802.0, 846.0, 26.0, &warm);
    l.put(832.0, fr);
    // umbrellas over card tables
    let warm_t = c.glow("#ffd890");
    for (i, (x, y)) in [(1150.0, 760.0), (1262.0, 744.0), (1342.0, 778.0), (1560.0, 778.0), (1630.0, 746.0), (1730.0, 768.0)].into_iter().enumerate() {
        let mut u = card_table(x, y + 8.0, &warm_t);
        let (a, bcol) = if i % 2 == 0 { ("#1f6a6e", "#eef0ea") } else { ("#c0563c", "#f2ece0") };
        u += &umbrella(x, y - 2.0, 34.0, a, bcol);
        l.put(y + 10.0, u);
    }
    for (x, y) in [(1205.0, 726.0), (1500.0, 730.0), (1440.0, 786.0)] {
        l.put(y, card_table(x, y, &warm_t));
    }
    // strings of lights from the façade to the posts at the front
    let posts = [1100.0, 1250.0, 1400.0, 1480.0, 1630.0, 1698.0];
    let mut wires = String::new();
    let mut bulbs = String::new();
    let mut bead = |p0: (f32, f32), mid: (f32, f32), p1: (f32, f32), k: usize| {
        wires += &nf!("M{} {}Q{} {} {} {}", p0.0, p0.1, mid.0, mid.1, p1.0, p1.1);
        for i in 1..k {
            let ((x, y), _) = quad(p0, mid, p1, i as f32 / k as f32);
            bulbs += &nf!("M{} {}h.1", x, y);
        }
    };
    for (i, px) in posts.iter().enumerate() {
        let p0 = (1210.0 + i as f32 * 92.0, 616.0);
        let p1 = (*px, 760.0);
        bead(p0, ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0 + 26.0), p1, 10);
    }
    for w in posts.windows(2) {
        bead((w[0], 760.0), ((w[0] + w[1]) / 2.0, 780.0), (w[1], 760.0), 8);
    }
    let mut sl = with(line(&wires, "#2a2a30", 1.0), r#"opacity=".8""#);
    for px in posts {
        sl += &line(&nf!("M{} 800V758", px), "#3a3a40", 2.4);
    }
    sl += &with(line(&bulbs, "#ffcf70", 10.0), r#"opacity=".22""#);
    sl += &line(&bulbs, "#fff0c0", 3.4);
    l.put(814.0, sl);
}

/// A striped bathing cabin on the beach.
fn cabin(x: f32, y: f32, col: &str) -> String {
    let mut s = ground_shadow(x + 6.0, y + 1.0, 16.0, 4.0, 0.3);
    s += &rect(x - 12.0, y - 30.0, 24.0, 30.0, "#e8e4da");
    s += &line(&nf!("M{} {}v30M{} {}v30M{} {}v30", x - 8.0, y - 30.0, x, y - 30.0, x + 8.0, y - 30.0), col, 3.6);
    s += &rect(x - 4.0, y - 18.0, 8.0, 18.0, &mix(col, "#000000", 0.4));
    s += &shape(&nf!("M{} {}L{} {}L{} {}Z", x - 14.0, y - 30.0, x, y - 42.0, x + 14.0, y - 30.0), &mix(col, "#000000", 0.2));
    s
}

/// Beach umbrella seen from above: a striped cone on a pole.
fn umbrella(x: f32, y: f32, r: f32, a: &str, b: &str) -> String {
    let (ax, ay) = (x, y - r * 1.7);
    let rim_y = ay + r * 0.3;
    let mut s = line(&nf!("M{} {}V{}", x, y, ay), "#3a3530", 2.0);
    let k = 12;
    for i in 0..k {
        let t0 = i as f32 / k as f32 * std::f32::consts::TAU;
        let t1 = (i + 1) as f32 / k as f32 * std::f32::consts::TAU;
        let p0 = (ax + r * t0.cos(), rim_y + r * 0.5 * t0.sin());
        let p1 = (ax + r * t1.cos(), rim_y + r * 0.5 * t1.sin());
        let col = if i % 2 == 0 { a } else { b };
        let shade = if (t0 + t1) / 2.0 > std::f32::consts::PI { 0.0 } else { 0.2 };
        s += &shape(&nf!("M{} {}L{} {}Q{} {} {} {}Z", ax, ay, p0.0, p0.1, (p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0 + 3.0, p1.0, p1.1), &mix(col, "#10182a", shade));
    }
    s += &circle(ax, ay, 2.0, "#c9a24a");
    s
}

/// Small round card table with a cloth, chairs and a fan of cards under a lamp.
fn card_table(x: f32, y: f32, glow: &str) -> String {
    let mut s = ground_shadow(x + 3.0, y + 3.0, 22.0, 6.0, 0.3);
    s += &ellipse(x, y, 40.0, 18.0, glow);
    for (dx, dy) in [(-19.0, -2.0), (19.0, -2.0), (0.0, 8.0)] {
        s += &rect(x + dx - 4.0, y + dy - 10.0, 8.0, 10.0, "#6a4a32");
        s += &rect(x + dx - 4.0, y + dy - 14.0, 8.0, 4.0, "#8a6a4a");
    }
    s += &ellipse(x, y - 8.0, 15.0, 6.0, "#f4ecd8");
    s += &shape(&nf!("M{} {}v5a15 6 0 0 0 30 0v-5a15 6 0 0 1 -30 0Z", x - 15.0, y - 8.0), "#d8ccb0");
    for (dx, deg) in [(-4.0, -20.0), (0.0, 0.0), (4.0, 20.0)] {
        s += &place(x + dx, y - 9.0, deg, 1.0, r##"<rect x="-1.6" y="-2.4" width="3.2" height="4.4" fill="#fff" stroke="#8a2a2a" stroke-width=".5"/>"##);
    }
    s
}

/// The promenade: a marble kerb, pale terrazzo framed by green-marble bands and brass, with
/// Art Deco fans inlaid along it, and round landings with a gilded sunburst.
fn promenade(c: &mut Canvas, tr: &Track) {
    let d = path_d(5);
    let mut rng = Rng::new(55);
    let pid = c.id("tz");
    let mut tile = rect(0.0, 0.0, 60.0, 60.0, "#a9afb2");
    for _ in 0..30 {
        let col = rng.pick(&["#8e989e", "#c6cbcd", "#7a868e", "#b7aa98", "#9caaa6"]);
        tile += &circle(rng.range(0.0, 60.0), rng.range(0.0, 60.0), rng.range(0.6, 1.8), col);
    }
    c.defs += &format!(r#"<pattern id="{pid}" patternUnits="userSpaceOnUse" width="60" height="60">{tile}</pattern>"#);
    let tz = format!("url(#{pid})");
    c.add(&with(line(&d, "#0e1c28", 144.0), r#"opacity=".4""#));
    c.add(&line(&d, "#5a6874", 124.0));
    c.add(&line(&d, "#b4bcc2", 118.0));
    c.add(&line(&d, "#cfd5d9", 112.0));
    c.add(&line(&d, &tz, 100.0));
    // green-marble border bands edged with brass
    for off in [-41.0, 41.0] {
        let side = polyline(&tr.side_pts(0.0, 1.0, off));
        c.add(&line(&side, "#24423e", 7.0));
        c.add(&line(&side, "#b8923e", 0.9));
    }
    for off in [-45.0, -37.0, 37.0, 45.0] {
        c.add(&with(line(&polyline(&tr.side_pts(0.0, 1.0, off)), "#c9a24a", 1.1), r#"opacity=".8""#));
    }
    // slab joints across
    c.add(&with(band(&d, "#5c6a75", 74.0), r#"stroke-dasharray="1.2 46" opacity=".45""#));
    // blue-hour sheen: cooler far away
    let sheen = c.lin("psh", (0.0, 0.0), (0.0, REGION_H), &[(0.0, "#4a6a90", 0.32), (0.5, "#3a5a80", 0.2), (1.0, "#1c3450", 0.32)]);
    c.add(&line(&d, &sheen, 118.0));
    // inlays: an Art Deco fan of black marble and brass, opening up the path
    let inlay = c.id("in");
    let mut fan = String::from(r##"<path d="M-6 -16A16 16 0 0 1 -6 16Z" fill="#1d3634" stroke="#c9a24a" stroke-width="1.4"/>"##);
    let mut rays = String::new();
    for i in 0..7 {
        let a = (-60.0 + i as f32 * 20.0).to_radians();
        rays += &nf!("M{} {}L{} {}", -2.0 + 3.0 * a.cos(), 3.0 * a.sin(), -2.0 + 24.0 * a.cos(), 24.0 * a.sin());
    }
    fan += &line(&rays, "#c9a24a", 1.3);
    fan += r##"<path d="M-2 -24A24 24 0 0 1 -2 24" fill="none" stroke="#c9a24a" stroke-width="1.4"/><path d="M-22 0L-14 -5L-6 0L-14 5Z" fill="#c9a24a"/><circle cx="-26" cy="0" r="2" fill="#c9a24a"/>"##;
    c.defs += &format!(r##"<g id="{inlay}">{fan}</g>"##);
    for t in tr.every(0.02, 0.99, 110.0, 105.0) {
        let (p, dir) = tr.at(t);
        c.add(&format!(r##"<use href="#{inlay}" transform="translate({} {}) rotate({})"/>"##, f(p.0), f(p.1), f(angle(dir))));
    }
    // landings: round marble platforms with a fine gilded sunburst
    let ray = c.id("ray");
    let mut rays = String::new();
    let mut thin = String::new();
    for i in 0..32 {
        let a = (i as f32 * 11.25).to_radians();
        let r1 = if i % 2 == 0 { 70.0 } else { 62.0 };
        if i % 2 == 0 {
            let b0 = a - 0.05;
            let b1 = a + 0.05;
            rays += &poly(&[(46.0 * b0.cos(), 46.0 * b0.sin()), (r1 * a.cos(), r1 * a.sin()), (46.0 * b1.cos(), 46.0 * b1.sin())]);
        } else {
            thin += &nf!("M{} {}L{} {}", 48.0 * a.cos(), 48.0 * a.sin(), r1 * a.cos(), r1 * a.sin());
        }
    }
    c.defs += &format!(
        r##"<g id="{ray}"><circle r="77" fill="none" stroke="#24423e" stroke-width="7"/><circle r="73" fill="none" stroke="#c9a24a" stroke-width="1.2"/><circle r="81" fill="none" stroke="#c9a24a" stroke-width="1.2"/><path d="{rays}" fill="#c9a24a"/><path d="{thin}" stroke="#24423e" stroke-width="1.6"/><circle r="46" fill="none" stroke="#c9a24a" stroke-width="1.6"/></g>"##
    );
    let shade = c.radb("lsh", 0.4, 0.3, &[(0.0, "#ffffff", 0.0), (0.7, "#28445c", 0.1), (1.0, "#1c3450", 0.32)]);
    for (x, y) in tr.stops {
        c.add(&with(circle(x, y + 5.0, 92.0, "#0e1c28"), r#"opacity=".4""#));
        c.add(&with(circle(x, y, 88.0, "#b4bcc2"), r##"stroke="#5a6874" stroke-width="3""##));
        c.add(&circle(x, y, 84.0, &tz));
        c.add(&format!(r##"<use href="#{ray}" x="{}" y="{}"/>"##, f(x), f(y)));
        c.add(&circle(x, y, 88.0, &shade));
    }
}

/// Balustrade on the sea side and lamps along the promenade, their light on the paving.
fn promenade_props(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    // balustrade, pushed around the landings
    let mut pts = tr.side_pts(0.0, 0.62, 62.0);
    for p in pts.iter_mut() {
        for s in tr.stops {
            let (dx, dy) = (p.0 - s.0, p.1 - s.1);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 94.0 {
                *p = (s.0 + dx / d * 94.0, s.1 + dy / d * 94.0);
            }
        }
    }
    let base = polyline(&pts);
    let top: Vec<(f32, f32)> = pts.iter().map(|p| (p.0, p.1 - 15.0)).collect();
    let mut bal = String::new();
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let seg = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        let mut s = 7.0 - acc;
        while s < seg {
            let k = s / seg;
            let (x, y) = (w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k);
            bal += &nf!("M{} {}v-13", x, y - 1.0);
            s += 7.0;
        }
        acc = (acc + seg) % 7.0;
    }
    c.add(&line(&base, "#4f5e6a", 6.0));
    c.add(&line(&bal, "#aeb8c2", 3.2));
    c.add(&line(&polyline(&top), "#d6dde3", 4.2));
    c.add(&with(line(&polyline(&top), "#6f808e", 1.2), r#"transform="translate(0 2.4)""#));
    // lamps on both sides, their pools of light on the paving
    for (i, t) in tr.every(0.03, 0.97, 140.0, 115.0).into_iter().enumerate() {
        let off = if i % 2 == 0 { 64.0 } else { -64.0 };
        let (x, y) = tr.side_pt(t, off);
        if !tr.clear(x - 6.0, y - 70.0, x + 6.0, y - 18.0, -6.0) {
            continue;
        }
        let pool = light_pool(c, x, y + 4.0, 90.0, "#ffd28a", 0.6);
        c.add(&pool);
        let lp = lamp_post(c, x, y, 64.0, "#262c32", "#ffcf7a");
        l.put(y, lp);
    }
}

// ───────────────────────── 6 · Mountain Lodge, Gramado 1946 ─────────────────────────

fn lodge() -> String {
    stub(6)
}

// ───────────────────────── 7 · Night Express, 1950 ─────────────────────────

fn express() -> String {
    stub(7)
}

// ───────────────────────── 8 · Opera House, Milan 1958 ─────────────────────────

fn opera() -> String {
    stub(8)
}

// ───────────────────────── 9 · Hall of Masters, Caserta ─────────────────────────

fn palace() -> String {
    stub(9)
}

fn stub(n: u8) -> String {
    let mut c = Canvas::new(n);
    let (x, y, w, h) = venue_area(n);
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, GROUND[n as usize]));
    c.add(&line(&path_d(n), "#8a7458", 100.0));
    c.add(&rect(x, y, w, h, "#555"));
    c.finish()
}
