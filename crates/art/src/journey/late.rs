//! Journey regions 5 to 9, the upper half of the climb, where the journey turns luxurious:
//! 5 Riviera Club (Sanremo, 1931, blue hour), 6 Mountain Lodge (Gramado, 1946, snowy
//! evening), 7 Night Express (São Paulo–Rio, 1950, night), 8 Opera House (Milan, 1958, night)
//! and 9 Hall of Masters (the Royal Palace of Caserta, royal night, the summit).
//!
//! Every region is built the same way on a [`Canvas`]: the ground and its large features,
//! the path along [`Track`] in the material of its place, the round landings at the stops,
//! then every upright object (buildings, trees, lamps) sorted from the back to the front in a
//! [`Layer`], and finally the faded top and bottom edges.

use super::{
    GROUND, Life, OVERLAP, REGION_H, REGION_W, STOP_T, in_seam, note, note_flat, note_water_by,
    note_water_except, path, path_d,
};
use crate::doc;
use crate::kit::{f, poly, star};
use crate::leagues::{GOLD, crown_detail, crown_paths, crown_velvet, cubic, mix};

/// `format!` whose arguments are all coordinates, written compactly with [`g`].
macro_rules! nf {
    ($fmt:literal $(, $v:expr)* $(,)?) => { format!($fmt $(, g($v))*) };
}

/// Formats a coordinate with at most one decimal: a tenth of a unit is finer than a pixel even
/// at the largest size the map is drawn.
fn g(v: f32) -> String {
    let s = format!("{v:.1}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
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
                format!(
                    r#"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"#,
                    f(*o),
                    f(*a)
                )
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
        Canvas {
            n,
            defs: String::new(),
            body: String::new(),
            made: Default::default(),
        }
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

    /// Radial gradient filling each shape's bounding box, focus at (fx, fy) in 0..1 (made
    /// once per name).
    fn radb(&mut self, name: &str, fx: f32, fy: f32, st: &[Stop]) -> String {
        self.def(name, |id| format!(r#"<radialGradient id="{id}" cx="{}" cy="{}" fx="{}" fy="{}" r=".5">{}</radialGradient>"#, f(fx), f(fy), f(fx), f(fy), stops(st)))
    }

    /// A soft round glow of `color` filling any circle or ellipse (shared per color).
    fn glow(&mut self, color: &str) -> String {
        let name = format!("g{}", color.trim_start_matches('#'));
        self.radb(
            &name,
            0.5,
            0.5,
            &[
                (0.0, color, 0.85),
                (0.22, color, 0.42),
                (0.55, color, 0.12),
                (1.0, color, 0.0),
            ],
        )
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
    fn dabs(
        &mut self,
        name: &str,
        size: f32,
        k: usize,
        cols: &[&str],
        len: f32,
        w: f32,
        seed: u32,
    ) -> String {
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
        let drift = stops(&[
            (0.0, g, 0.7),
            (k * 0.8, g, 0.3),
            (k * 1.8, g, 0.0),
            (1.0 - k * 1.8, g, 0.0),
            (1.0 - k * 0.8, g, 0.3),
            (1.0, g, 0.7),
        ]);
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
            let l =
                cum[cum.len() - 1] + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            cum.push(l);
        }
        let mut t = Track {
            pts,
            cum,
            stops: [(0.0, 0.0); 4],
        };
        t.stops = STOP_T.map(|s| t.at(s).0);
        t
    }

    fn len(&self) -> f32 {
        self.cum[self.cum.len() - 1]
    }

    /// Point and unit direction of travel (toward the top) at arc-length fraction `t`.
    fn at(&self, t: f32) -> ((f32, f32), (f32, f32)) {
        let want = t.clamp(0.0, 1.0) * self.len();
        let i = self
            .cum
            .partition_point(|&c| c < want)
            .clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let l = (self.cum[i] - self.cum[i - 1]).max(1e-4);
        let k = ((want - self.cum[i - 1]) / l).clamp(0.0, 1.0);
        (
            (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k),
            ((b.0 - a.0) / l, (b.1 - a.1) / l),
        )
    }

    /// Point `off` units to the right of travel (negative: left) at `t`.
    fn side_pt(&self, t: f32, off: f32) -> (f32, f32) {
        let ((x, y), (dx, dy)) = self.at(t);
        (x - dy * off, y + dx * off)
    }

    /// Points of the line `off` units to the right of travel, from `t0` to `t1`.
    fn side_pts(&self, t0: f32, t1: f32, off: f32) -> Vec<(f32, f32)> {
        let steps = ((t1 - t0).abs() * 160.0).ceil().max(2.0) as usize;
        (0..=steps)
            .map(|i| self.side_pt(t0 + (t1 - t0) * i as f32 / steps as f32, off))
            .collect()
    }

    /// Distance from (x, y) to the centreline.
    fn dist(&self, x: f32, y: f32) -> f32 {
        self.pts
            .iter()
            .map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt())
            .fold(f32::MAX, f32::min)
    }

    /// Distance from (x, y) to the nearest stop.
    fn stop_dist(&self, x: f32, y: f32) -> f32 {
        self.stops
            .iter()
            .map(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt())
            .fold(f32::MAX, f32::min)
    }

    /// Whether the box x0..x1 × y0..y1 keeps `margin` units clear of the path's edges and of
    /// the landings.
    fn clear(&self, x0: f32, y0: f32, x1: f32, y1: f32, margin: f32) -> bool {
        let d = |p: &(f32, f32)| {
            let dx = (x0 - p.0).max(p.0 - x1).max(0.0);
            let dy = (y0 - p.1).max(p.1 - y1).max(0.0);
            (dx * dx + dy * dy).sqrt()
        };
        self.pts.iter().all(|p| d(p) > 55.0 + margin)
            && self.stops.iter().all(|p| d(p) > 78.0 + margin)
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
    /// Adds an object standing at `y` (left out in the faded bands, see [`in_seam`]).
    fn put(&mut self, y: f32, s: String) {
        if !in_seam(y) {
            self.0.push((y, s));
        }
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
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}"/>"#,
        g(x),
        g(y),
        g(w),
        g(h)
    )
}

fn circle(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="{fill}"/>"#,
        g(cx),
        g(cy),
        g(r)
    )
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, fill: &str) -> String {
    format!(
        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill}"/>"#,
        g(cx),
        g(cy),
        g(rx),
        g(ry)
    )
}

fn shape(d: &str, fill: &str) -> String {
    format!(r#"<path d="{d}" fill="{fill}"/>"#)
}

/// Stroked open line with round ends.
fn line(d: &str, color: &str, w: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
        f(w)
    )
}

/// Stroked open line with flat ends (dashes across a path, bands).
fn band(d: &str, color: &str, w: f32) -> String {
    format!(
        r#"<path d="{d}" fill="none" stroke="{color}" stroke-width="{}"/>"#,
        f(w)
    )
}

/// Adds attributes (opacity, stroke, …) to a single element made by the helpers above. A plain
/// `opacity` is given as fill or stroke opacity (whichever the element paints), which renders
/// without an offscreen layer.
fn with(el: String, attrs: &str) -> String {
    let attrs = format!(" {attrs}");
    let attrs = match attrs.find(" opacity=\"") {
        Some(i) => {
            let rest = &attrs[i + 10..];
            let v = &rest[..rest.find('"').unwrap_or(0)];
            let stroked = el.contains(" stroke=") || attrs.contains(" stroke=");
            let filled = !el.contains(r#"fill="none""#);
            let mut op = String::new();
            if filled {
                op += &format!(r#" fill-opacity="{v}""#);
            }
            if stroked {
                op += &format!(r#" stroke-opacity="{v}""#);
            }
            format!("{}{op}{}", &attrs[..i], &rest[v.len() + 1..])
        }
        None => attrs,
    };
    match el.strip_suffix("/>") {
        Some(s) => format!("{s}{attrs}/>"),
        None => el,
    }
}

/// Open polyline path data.
fn polyline(pts: &[(f32, f32)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&g(*x));
        d.push(' ');
        d.push_str(&g(*y));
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
            d += &format!("M{} {}", g((l.0 + p.0) / 2.0), g((l.1 + p.1) / 2.0));
        }
        d += &format!("Q{} {} {} {}", g(p.0), g(p.1), g(m.0), g(m.1));
    }
    d + "Z"
}

/// Places stamp `id` at (x, y), scaled by `s` and mirrored when `flip`.
fn use_at(id: &str, x: f32, y: f32, s: f32, flip: bool) -> String {
    let sx = if flip { -s } else { s };
    format!(
        r##"<use href="#{id}" transform="translate({} {}) scale({} {})"/>"##,
        f(x),
        f(y),
        f(sx),
        f(s)
    )
}

/// Rotated, translated group.
fn place(x: f32, y: f32, deg: f32, s: f32, inner: &str) -> String {
    format!(
        r#"<g transform="translate({} {}) rotate({}) scale({})">{inner}</g>"#,
        f(x),
        f(y),
        f(deg),
        f(s)
    )
}

/// Direction of travel as an angle in degrees.
fn angle(d: (f32, f32)) -> f32 {
    d.1.atan2(d.0).to_degrees()
}

/// Flat shadow ellipse on the ground.
fn ground_shadow(cx: f32, cy: f32, rx: f32, ry: f32, op: f32) -> String {
    with(
        ellipse(cx, cy, rx, ry, "#000"),
        &format!(r#"opacity="{}""#, f(op)),
    )
}

/// A pane of warm light: a lit window with a brighter heart.
fn lit_window(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, frame: &str) -> String {
    let warm = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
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
    note(
        y,
        Life::Lamp {
            x,
            y: top,
            r: h * 0.55,
            fire: false,
        },
    );
    let mut s = ground_shadow(x + 3.0, y + 1.0, 7.0, 2.5, 0.35);
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            x - 1.4,
            top + 6.0,
            x + 1.4,
            top + 6.0,
            x + 2.4,
            y - 4.0,
            x - 2.4,
            y - 4.0
        ),
        metal,
    );
    s += &rect(x - 4.5, y - 6.0, 9.0, 6.0, metal);
    s += &line(
        &nf!(
            "M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}",
            x,
            top + 14.0,
            x - 7.0,
            top + 12.0,
            x - 7.0,
            top + 6.0,
            x,
            top + 14.0,
            x + 7.0,
            top + 12.0,
            x + 7.0,
            top + 6.0
        ),
        metal,
        1.4,
    );
    s += &circle(x, top, h * 0.9, &g);
    s += &circle(x, top, 5.5, "#fff3cf");
    s += &with(
        circle(x, top, 5.5, "none"),
        &format!(r#"stroke="{metal}" stroke-width="1.1""#),
    );
    s += &shape(
        &nf!("M{} {}h{}l-2 -3h{}Z", x - 4.0, top - 5.0, 8.0, -4.0),
        metal,
    );
    s
}

/// Glowing pool of light on the ground.
fn light_pool(c: &mut Canvas, x: f32, y: f32, r: f32, light: &str, op: f32) -> String {
    let g = c.glow(light);
    with(
        ellipse(x, y, r, r * 0.55, &g),
        &format!(r#"opacity="{}""#, f(op)),
    )
}

/// A tree or any stamp standing at (x, y) with its soft shadow cast to the right
/// (none when `shadow` is zero, as inside a dense wood).
fn tree(id: &str, x: f32, y: f32, s: f32, flip: bool, shadow: f32) -> String {
    if let Some((hw, h, k)) = sway_size(id) {
        note(
            y,
            Life::Sway {
                b: [x - hw * s, y - h * s, x + hw * s, y],
                k,
            },
        );
    }
    let mut out = String::new();
    if shadow > 0.0 {
        out += &ground_shadow(
            x + shadow * 0.45 * s,
            y + 2.0 * s,
            shadow * s,
            shadow * 0.26 * s,
            0.32,
        );
    }
    out + &use_at(id, x, y, s, flip)
}

/// How a stamp sways in the wind: the half width and the height of its box at scale 1, and
/// how strongly it moves (see [`Life::Sway`]); none for what does not move.
fn sway_size(id: &str) -> Option<(f32, f32, f32)> {
    let name = id
        .trim_start_matches('j')
        .trim_start_matches(|c: char| c.is_ascii_digit());
    let k = |p: &str| name.starts_with(p);
    Some(if k("palm") {
        (115.0, 238.0, 1.3)
    } else if k("rpl") {
        (78.0, 205.0, 1.3)
    } else if k("cyp") {
        (18.0, 124.0, 0.6)
    } else if k("pine") {
        (96.0, 128.0, 1.0)
    } else if k("olv") {
        (26.0, 52.0, 0.8)
    } else if k("fir") {
        (40.0, 120.0, 0.6)
    } else if k("arc") {
        (100.0, 168.0, 0.8)
    } else if k("bare") {
        (46.0, 82.0, 0.7)
    } else if k("cnp") {
        (44.0, 74.0, 0.9)
    } else if k("tpy") || k("cone") {
        (24.0, 66.0, 0.5)
    } else if k("sh") {
        (20.0, 30.0, 0.6)
    } else {
        return None;
    })
}

/// Point and unit tangent on the quadratic Bézier a–b–c at `t`.
fn quad(a: (f32, f32), b: (f32, f32), c: (f32, f32), t: f32) -> ((f32, f32), (f32, f32)) {
    let u = 1.0 - t;
    let p = (
        u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0,
        u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1,
    );
    let d = (
        2.0 * u * (b.0 - a.0) + 2.0 * t * (c.0 - b.0),
        2.0 * u * (b.1 - a.1) + 2.0 * t * (c.1 - b.1),
    );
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
        let (r, fwd) = if i % 2 == 1 {
            (width, w * 0.45)
        } else {
            (width * 0.3, 0.0)
        };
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
        let bark = c.linb(
            "bark",
            (0.0, 0.0),
            (1.0, 0.0),
            &[
                (0.0, "#4a4642", 1.0),
                (0.4, "#80786c", 1.0),
                (1.0, "#302d2c", 1.0),
            ],
        );
        let (h, lean) = (200.0, [14.0, -12.0, 5.0][v % 3]);
        let (tx, ty) = (lean, -h);
        let (wb, wt) = (10.0, 7.5);
        let (qx, qy) = (lean * 0.1, -h * 0.5);
        let mut s = shape(
            &nf!(
                "M{} 0Q{} {} {} {}L{} {}Q{} {} {} 0Z",
                -wb,
                qx - wb,
                qy,
                tx - wt,
                ty,
                tx + wt,
                ty,
                qx + wb,
                qy,
                wb
            ),
            &bark,
        );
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
            fr += &line(
                &nf!("M{} {}Q{} {} {} {}", tx, ty, mid.0, mid.1, tip.0, tip.1),
                &mix(col, "#a8c8b0", 0.35),
                1.1,
            );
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
        let fill = c.linb(
            "cypg",
            (0.0, 0.0),
            (1.0, 0.0),
            &[
                (0.0, "#3f6050", 1.0),
                (0.45, "#24413a", 1.0),
                (1.0, "#11221d", 1.0),
            ],
        );
        let mut s = shape("M0 -120C14 -80 14 -14 4 0C-12 -10 -13 -74 0 -120Z", &fill);
        s += &with(
            line(
                "M-3 -104Q-9 -60 -6 -18M3 -86Q2 -50 4 -24M-6 -70Q-8 -50 -4 -40",
                "#5e8572",
                1.4,
            ),
            r#"opacity=".75""#,
        );
        s += &with(
            line("M6 -90Q9 -50 6 -14", "#0b1612", 2.0),
            r#"opacity=".5""#,
        );
        s
    })
}

/// Umbrella pine, about 150 wide and 110 tall: a curved trunk under a flat canopy.
fn pine_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("pine{v}"), |_| {
        let mut rng = Rng::new(400 + v as u32);
        let lean = [16.0, -14.0][v % 2];
        let (cx, cy) = (lean, -84.0);
        let mut s = line(
            &nf!("M0 0Q{} -50 {} {}", lean * 0.1, cx, cy + 8.0),
            "#3b3029",
            6.0,
        );
        s += &line(
            &nf!(
                "M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}",
                cx,
                cy + 10.0,
                cx - 20.0,
                cy,
                cx - 36.0,
                cy - 2.0,
                cx,
                cy + 10.0,
                cx + 18.0,
                cy - 2.0,
                cx + 32.0,
                cy - 6.0
            ),
            "#3b3029",
            3.0,
        );
        s += &shape(
            &blob(&mut rng, cx, cy - 12.0, 66.0, 0.36, 12, 0.1),
            "#18302a",
        );
        for (dx, dy, r, col) in [
            (-24.0, -16.0, 32.0, "#244238"),
            (20.0, -14.0, 36.0, "#21403a"),
            (-2.0, -24.0, 28.0, "#2f5646"),
            (-30.0, -22.0, 18.0, "#3f6a56"),
            (12.0, -26.0, 16.0, "#36604e"),
        ] {
            s += &shape(&blob(&mut rng, cx + dx, cy + dy, r, 0.45, 9, 0.15), col);
        }
        let mut dots = String::new();
        for _ in 0..30 {
            dots += &nf!(
                "M{} {}h.1",
                cx + rng.range(-50.0, 40.0),
                cy - 22.0 + rng.range(-10.0, 8.0)
            );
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
            dots += &nf!(
                "M{} {}h.1",
                rng.range(-16.0, 14.0),
                -30.0 + rng.range(-12.0, 8.0)
            );
        }
        s += &with(line(&dots, "#93aaa2", 2.2), r#"opacity=".7""#);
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
fn house(
    c: &mut Canvas,
    rng: &mut Rng,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    d: f32,
    t: &Tone,
    lit: f32,
) -> String {
    let (x0, x1, top) = (x - w / 2.0, x + w / 2.0, y - h);
    let sk = (960.0 - x) * d / 1600.0;
    let mut s = ground_shadow(x + 10.0, y + 3.0, w * 0.65, 8.0, 0.32);
    if sk.abs() > 1.0 {
        let xs = if sk < 0.0 { x0 } else { x1 };
        s += &shape(
            &poly(&[(xs, y), (xs, top), (xs + sk, top - d), (xs + sk, y - d)]),
            &mix(t.wall, "#141c2c", 0.5),
        );
    }
    let shade = c.linb(
        "hsh",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#d0e0f8", 0.14),
            (0.55, "#000000", 0.0),
            (1.0, "#000000", 0.3),
        ],
    );
    s += &rect(x0, top, w, h, t.wall);
    s += &rect(x0, top, w, h, &shade);
    s += &rect(x0, top, w, 3.0, &mix(t.wall, "#ffffff", 0.3));
    s += &rect(x0, y - 5.0, w, 5.0, &mix(t.wall, "#000000", 0.3));
    let floors = ((h - 8.0) / 22.0).floor().max(1.0) as usize;
    let cols = ((w - 6.0) / 16.0).floor().max(1.0) as usize;
    let (fh, cw) = ((h - 8.0) / floors as f32, w / cols as f32);
    // windows, gathered into a few paths: frames, shutters, panes lit warm and brighter below
    let (mut frames, mut shut, mut slats, mut panes, mut lower) = (
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    let mut n_lit = 0;
    for fl in 0..floors {
        for col in 0..cols {
            let wx = x0 + cw * (col as f32 + 0.5);
            let wy = top + 5.0 + fh * fl as f32 + fh * 0.2;
            let wh = fh * 0.55;
            frames += &nf!("M{} {}h10v{}h-10Z", wx - 5.0, wy - 1.5, wh + 3.0);
            if rng.next() < lit {
                panes += &nf!("M{} {}h7v{}h-7Z", wx - 3.5, wy, wh);
                lower += &nf!("M{} {}h7v{}h-7Z", wx - 3.5, wy + wh * 0.45, wh * 0.55);
                n_lit += 1;
                super::note_window(y, [wx - 3.5, wy, wx + 3.5, wy + wh], true, 5);
            } else {
                super::note_window(y, [wx - 3.5, wy, wx + 3.5, wy + wh], false, 9);
                shut += &nf!("M{} {}h7v{}h-7Z", wx - 3.5, wy, wh);
                slats += &nf!("M{} {}v{}", wx, wy, wh);
            }
        }
    }
    s += &shape(&frames, &mix(t.wall, "#f4ecd8", 0.45));
    if !shut.is_empty() {
        s += &shape(&shut, t.shutter);
        s += &line(&slats, &mix(t.shutter, "#000000", 0.4), 0.8);
    }
    if n_lit > 0 {
        s += &shape(&panes, "#eeb256");
        s += &shape(&lower, "#ffe3a0");
        let warm = c.glow("#ffc46a");
        let k = n_lit as f32 / (floors * cols) as f32;
        s += &with(
            ellipse(x, top + h * 0.55, w * 0.7 + 10.0, h * 0.7 + 8.0, &warm),
            &format!(r#"opacity="{}""#, f(0.35 + 0.5 * k)),
        );
    }
    // hip roof: back slope, hips, front slope, tile courses
    let ov = 3.0;
    let ry = top - d * 0.72;
    let (rx0, rx1) = (x0 + d * 0.45 + sk * 0.5, x1 - d * 0.45 + sk * 0.5);
    let (ex0, ex1) = (x0 - ov, x1 + ov);
    s += &shape(
        &poly(&[
            (rx0, ry),
            (rx1, ry),
            (ex1 + sk, top - d),
            (ex0 + sk, top - d),
        ]),
        &mix(t.roof, "#1a1c2a", 0.45),
    );
    s += &shape(
        &poly(&[(ex0, top + 1.0), (rx0, ry), (ex0 + sk, top - d)]),
        &mix(t.roof, "#1a1c2a", 0.25),
    );
    s += &shape(
        &poly(&[(ex1, top + 1.0), (rx1, ry), (ex1 + sk, top - d)]),
        &mix(t.roof, "#1a1c2a", 0.35),
    );
    s += &shape(
        &poly(&[(ex0, top + 1.0), (ex1, top + 1.0), (rx1, ry), (rx0, ry)]),
        &mix(t.roof, "#c8d4e8", 0.1),
    );
    let mut tiles = String::new();
    for i in 1..4 {
        let k = i as f32 / 4.0;
        let yy = top + 1.0 + (ry - top - 1.0) * k;
        tiles += &nf!(
            "M{} {}L{} {}",
            ex0 + (rx0 - ex0) * k,
            yy,
            ex1 + (rx1 - ex1) * k,
            yy
        );
    }
    s += &with(
        line(&tiles, &mix(t.roof, "#000000", 0.35), 1.0),
        r#"opacity=".6""#,
    );
    s += &line(
        &nf!("M{} {}L{} {}", rx0, ry, rx1, ry),
        &mix(t.roof, "#ffffff", 0.25),
        1.2,
    );
    s += &line(
        &nf!("M{} {}L{} {}", ex0, top + 1.0, ex1, top + 1.0),
        &mix(t.roof, "#000000", 0.4),
        1.6,
    );
    s
}

/// A spray of bougainvillea blossom spilling over a wall or a pergola.
fn bougainvillea(rng: &mut Rng, x: f32, y: f32, r: f32) -> String {
    let mut s = with(
        shape(&blob(rng, x, y, r, 0.55, 8, 0.35), "#2a3e34"),
        r#"opacity=".8""#,
    );
    for (col, k, sz) in [
        ("#7c1d4c", 0.6, 4.6),
        ("#b22e72", 0.5, 3.8),
        ("#e0619e", 0.3, 2.6),
    ] {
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
    Tone {
        wall: "#b08a66",
        roof: "#8a5a44",
        shutter: "#3d5a4a",
    },
    Tone {
        wall: "#b47a70",
        roof: "#7e4e40",
        shutter: "#3a5648",
    },
    Tone {
        wall: "#c0a070",
        roof: "#8e5c46",
        shutter: "#40604e",
    },
    Tone {
        wall: "#c4b49a",
        roof: "#86563f",
        shutter: "#3d5a4a",
    },
    Tone {
        wall: "#a47a86",
        roof: "#7a4a3e",
        shutter: "#3a5648",
    },
];

fn riviera() -> String {
    let n = 5;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(51);
    let land = c.lin(
        "land",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#3c5a56", 1.0),
            (0.5, "#35524c", 1.0),
            (1.0, "#2e4a4c", 1.0),
        ],
    );
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, &land));
    for _ in 0..70 {
        let (x, y) = (rng.range(-40.0, 1100.0), rng.range(-40.0, REGION_H));
        let col = rng.pick(&["#4c6c58", "#253f3c", "#557457", "#3a5a5c"]);
        let r = rng.range(50.0, 140.0);
        let d = blob(&mut rng, x, y, r, 0.6, 7, 0.25);
        c.add(&with(shape(&d, col), r#"opacity=".3""#));
    }
    let tex = c.dabs(
        "grass",
        220.0,
        260,
        &["#5d7d62", "#21383a", "#46685a", "#6f8c6c"],
        9.0,
        2.6,
        5,
    );
    c.add(&with(
        rect(0.0, 0.0, REGION_W, REGION_H, &tex),
        r#"opacity=".45""#,
    ));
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
    c.add(&with(
        ellipse(1430.0, 600.0, 640.0, 380.0, &warm),
        r#"opacity=".22""#,
    ));
    c.add(&with(
        ellipse(230.0, 200.0, 360.0, 260.0, &warm),
        r#"opacity=".14""#,
    ));
    c.finish()
}

/// The bay: from the promenade's sea side up to the beach under the club, closed by a rocky
/// headland, with moonlight beginning to shimmer, boats and the club's yacht.
fn riviera_sea(c: &mut Canvas, tr: &Track, rng: &mut Rng) {
    let mut pts = tr.side_pts(0.0, 0.63, 40.0);
    pts.extend([
        (700.0, 846.0),
        (900.0, 866.0),
        (1100.0, 878.0),
        (1920.0, 880.0),
        (1920.0, 1600.0),
    ]);
    let sea = c.lin(
        "sea",
        (0.0, 860.0),
        (0.0, 1600.0),
        &[
            (0.0, "#4d7898", 1.0),
            (0.3, "#2d5675", 1.0),
            (1.0, "#193452", 1.0),
        ],
    );
    c.add(&shape(&poly(&pts), &sea));
    // the pier stands in the water
    note_water_except(&pts, &[[1490.0, 860.0, 1550.0, 1110.0]]);
    // a soft column of moonlight
    let moon = c.radb(
        "moon",
        0.5,
        0.1,
        &[
            (0.0, "#e4eef8", 0.6),
            (0.35, "#a8c4de", 0.24),
            (1.0, "#a8c4de", 0.0),
        ],
    );
    c.add(&ellipse(1630.0, 1200.0, 200.0, 440.0, &moon));
    // ripples, brighter and denser in the moonlight
    let mut ripples = String::new();
    let mut glints = String::new();
    for _ in 0..650 {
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
    for i in 0..20 {
        let x = 1130.0 + i as f32 * 34.0 + rng.range(-6.0, 6.0);
        let mut y = 900.0;
        while y < 1060.0 {
            let w = rng.range(4.0, 12.0);
            refl += &nf!("M{} {}h{}", x - w / 2.0, y, w);
            y += rng.range(6.0, 13.0);
        }
    }
    c.add(&with(line(&refl, "#ffcf80", 1.6), r#"opacity=".45""#));
    // foam along the beach and the sea wall
    c.add(&with(
        line("M1060 880Q1300 874 1500 881T1920 879", "#d6e6f0", 3.0),
        r#"opacity=".5""#,
    ));
    c.add(&with(
        line(&polyline(&tr.side_pts(0.0, 0.63, 68.0)), "#d6e6f0", 2.4),
        r#"opacity=".35""#,
    ));
    headland(c, rng);
    for (x, y, deg, col) in [
        (1180.0, 960.0, -12.0, "#3a6c8c"),
        (1330.0, 990.0, 8.0, "#9a3a2a"),
        (1470.0, 1420.0, -20.0, "#2f5f7a"),
        (1220.0, 1560.0, 15.0, "#a24a30"),
        (1800.0, 1480.0, 30.0, "#e0e2dc"),
    ] {
        let g = c.glow("#ffc870");
        let b = gozzo(g, x, y, deg, col);
        c.add(&b);
        note(
            y,
            Life::Float {
                b: [x - 32.0, y - 16.0, x + 32.0, y + 16.0],
            },
        );
    }
    pier(c, 1520.0, 880.0, 1090.0);
    let y = yacht(c, 1680.0, 1130.0, 1.15);
    c.add(&y);
    note_flat(Life::Float {
        b: [
            1680.0 - 160.0 * 1.15,
            1130.0 - 150.0 * 1.15,
            1680.0 + 185.0 * 1.15,
            1130.0 + 26.0 * 1.15,
        ],
    });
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
    let mut s = with(
        rect(x - 12.0, y0 + 8.0, 30.0, y1 - y0, "#0d1c2c"),
        r#"opacity=".35""#,
    );
    s += &rect(x - 14.0, y0, 28.0, y1 - y0, "#5a4a3c");
    let mut planks = String::new();
    let mut yy = y0 + 4.0;
    while yy < y1 {
        planks += &nf!("M{} {}h{}", x - 14.0, yy, 28.0);
        yy += 6.0;
    }
    s += &with(line(&planks, "#3e3229", 1.2), r#"opacity=".8""#);
    s += &line(
        &nf!("M{} {}V{}M{} {}V{}", x - 14.0, y0, y1, x + 14.0, y0, y1),
        "#2c241d",
        2.0,
    );
    let mut piles = String::new();
    let mut yy = y0 + 20.0;
    while yy < y1 + 4.0 {
        piles += &nf!("M{} {}v9M{} {}v9", x - 13.0, yy, x + 13.0, yy);
        yy += 26.0;
    }
    s += &line(&piles, "#2a2019", 3.0);
    s += &rect(x - 34.0, y1 - 4.0, 68.0, 16.0, "#5a4a3c");
    s += &with(
        line(&nf!("M{} {}h{}", x - 34.0, y1 + 12.0, 68.0), "#2a2019", 3.0),
        "",
    );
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
    let hull = c.linb(
        "yh",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#f2f5f8", 1.0),
            (0.6, "#c9d4df", 1.0),
            (1.0, "#8e9fb2", 1.0),
        ],
    );
    let deck = c.linb(
        "yd",
        (0.0, 0.0),
        (1.0, 0.0),
        &[(0.0, "#b07a4a", 1.0), (1.0, "#7a4e2c", 1.0)],
    );
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let warm = c.glow("#ffd080");
    let mut b = String::new();
    // reflection: hull and lights trembling below
    b += r##"<path d="M-150 22Q-60 30 170 22L150 64Q0 74 -130 64Z" fill="#cfe0ee" opacity=".1"/>"##;
    b += r##"<path d="M-120 30h240M-100 42h200M-80 54h150" stroke="#ffe0a0" stroke-width="1.6" opacity=".35" stroke-dasharray="6 10"/>"##;
    // deck seen from above, hull side, boot top
    b += r##"<path d="M-150 -8Q-140 -26 -100 -28L110 -30Q150 -30 178 -14Q150 -6 110 -4L-100 -2Q-140 -2 -150 -8Z" fill="#d9c8a8" stroke="#8a7a62" stroke-width="1"/>"##;
    b += &format!(
        r##"<path d="M-152 -8L178 -14Q168 6 140 18L-120 22Q-148 14 -152 -8Z" fill="{hull}" stroke="#6f8196" stroke-width="1.2"/>"##
    );
    b += r##"<path d="M-142 12L150 10Q144 15 138 18L-120 22Q-136 18 -142 12Z" fill="#1c2c4c"/><path d="M-150 -6L176 -12" stroke="#c9a24a" stroke-width="1.6"/>"##;
    // deckhouse, wheelhouse and funnel
    b += &format!(
        r##"<path d="M-90 -28h140v-6q0 -14 -14 -14h-112q-14 0 -14 14Z" fill="{deck}" stroke="#4a2e1a" stroke-width="1"/><path d="M-92 -48h130l-4 -6h-122Z" fill="#e8ecef"/>"##
    );
    b += &format!(
        r##"<path d="M-20 -54h50v-14q0 -6 -6 -6h-38q-6 0 -6 6Z" fill="{deck}" stroke="#4a2e1a" stroke-width="1"/><path d="M-24 -74h58l-3 -4h-52Z" fill="#e8ecef"/><path d="M-6 -78h14l2 -20h-14Z" fill="#e6d2a4" stroke="#7a6440" stroke-width=".8"/><path d="M-4 -98h14l.6 -5h-14Z" fill="#1a1a1a"/>"##
    );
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
    for (a, bb) in [
        ((-152.0f32, -10.0f32), (-60.0f32, -140.0f32)),
        ((-60.0, -140.0), (90.0, -120.0)),
        ((90.0, -120.0), (178.0, -16.0)),
    ] {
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
    let rock = c.lin(
        "rock",
        (0.0, 1160.0),
        (0.0, 1360.0),
        &[
            (0.0, "#7a7470", 1.0),
            (0.5, "#5f5c5c", 1.0),
            (1.0, "#3e4048", 1.0),
        ],
    );
    let side = c.lin(
        "rocks",
        (1760.0, 0.0),
        (1830.0, 0.0),
        &[(0.0, "#4a4c54", 1.0), (1.0, "#6a6662", 1.0)],
    );
    let top = "M1806 880C1790 960 1784 1050 1800 1140C1812 1200 1850 1240 1920 1262V880Z";
    let face = "M1800 1140C1812 1200 1850 1240 1920 1262V1350C1860 1344 1806 1316 1782 1260C1770 1226 1776 1180 1800 1140Z";
    let west = "M1806 880C1790 960 1784 1050 1800 1140C1776 1180 1770 1226 1782 1260C1758 1200 1756 1080 1772 960C1778 920 1790 896 1806 880Z";
    c.add(&shape(face, &rock));
    c.add(&shape(west, &side));
    let mut strata = String::new();
    for i in 0..7 {
        let y = 1190.0 + i as f32 * 20.0;
        strata += &nf!(
            "M{} {}Q{} {} 1920 {}",
            1784.0 + i as f32 * 2.0,
            y + 40.0,
            1850.0,
            y + 50.0 + i as f32 * 2.0,
            y + 72.0 + i as f32 * 3.0
        );
    }
    c.add(&with(line(&strata, "#2e3038", 1.6), r#"opacity=".5""#));
    let mut cracks = String::new();
    for _ in 0..22 {
        let x = rng.range(1776.0, 1910.0);
        let y = if x < 1800.0 {
            rng.range(950.0, 1250.0)
        } else {
            rng.range(1200.0, 1320.0)
        };
        cracks += &nf!(
            "M{} {}l{} {}",
            x,
            y,
            rng.range(-5.0, 5.0),
            rng.range(10.0, 24.0)
        );
    }
    c.add(&with(line(&cracks, "#26282e", 1.4), r#"opacity=".7""#));
    c.add(&with(
        line(
            "M1782 1262C1806 1316 1860 1344 1920 1350M1772 960C1756 1080 1758 1200 1782 1262",
            "#d6e6f0",
            3.0,
        ),
        r#"opacity=".4""#,
    ));
    c.add(&shape(top, "#34503f"));
    let tex = c.dabs(
        "grass",
        220.0,
        260,
        &["#5d7d62", "#21383a", "#46685a", "#6f8c6c"],
        9.0,
        2.6,
        5,
    );
    c.add(&with(shape(top, &tex), r#"opacity=".5""#));
    c.add(&with(
        shape(top, "none"),
        r##"stroke="#24382e" stroke-width="2""##,
    ));
}

/// The lane down the hillside, from the gate of the old town to the shore.
const RIVIERA_LANE: [(f32, f32); 9] = [
    (300.0, 520.0),
    (330.0, 620.0),
    (350.0, 720.0),
    (250.0, 830.0),
    (300.0, 960.0),
    (520.0, 1050.0),
    (700.0, 1240.0),
    (840.0, 1420.0),
    (900.0, 1600.0),
];

/// The villas of the hillside: where each stands and how it is built.
const RIVIERA_VILLAS: [(f32, f32, usize); 9] = [
    (130.0, 668.0, 0),
    (424.0, 806.0, 1),
    (112.0, 936.0, 2),
    (410.0, 1182.0, 3),
    (150.0, 1226.0, 1),
    (604.0, 1428.0, 0),
    (318.0, 1424.0, 2),
    (880.0, 1268.0, 3),
    (1084.0, 1436.0, 1),
];

/// How the walls of the terraces sag and swell along the hillside at `x`.
fn fascia(x: f32) -> f32 {
    18.0 * (x / 150.0 + 0.6).sin() + 8.0 * (x / 61.0 + 2.0).sin() - 0.03 * x
}

/// The hillside west of the promenade.
fn riviera_land(tr: &Track) -> Vec<(f32, f32)> {
    let mut p = tr.side_pts(0.0, 1.0, -86.0);
    p.extend([(-80.0, -40.0), (-80.0, 1660.0), (p[0].0, 1660.0)]);
    p
}

/// The old town on the hill, the terraces of the City of Flowers below it (carnations, roses,
/// mimosa, olives, greenhouses), the lane down through them and the villas in their gardens.
fn riviera_town(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let land = riviera_land(tr);
    let free = |x: f32, y: f32, r: f32| {
        in_poly(&land, x, y)
            && !on_lane(x, y)
            && ((x - 1150.0) / 226.0).powi(2) + ((y - 1270.0) / 170.0).powi(2) > 1.0
            && !RIVIERA_VILLAS
                .iter()
                .any(|v| (x - v.0).abs() < 92.0 + r && y > v.1 - 112.0 - r && y < v.1 + 46.0 + r)
            && !(x < 470.0 && y < 540.0)
    };
    // the terraces (fasce): dry-stone walls following the slope
    let ys: Vec<f32> = (0..18).map(|i| 566.0 + i as f32 * 62.0).collect();
    let run = |y0: f32, x0: f32, x1: f32, r: f32| {
        let mut d = String::new();
        let mut open = false;
        let mut x = x0;
        while x <= x1 {
            let y = y0 + fascia(x);
            if free(x, y, r) {
                d.push(if open { 'L' } else { 'M' });
                d += &nf!("{} {}", x, y);
                open = true;
            } else {
                open = false;
            }
            x += 13.0;
        }
        d
    };
    let mut walls = String::new();
    for y in &ys {
        walls += &run(*y, -20.0, 1340.0, -20.0);
    }
    c.add(&with(line(&walls, "#1c2e2c", 6.0), r#"opacity=".6""#));
    c.add(&with(
        line(&walls, "#8a9a88", 1.6),
        r#"opacity=".5" transform="translate(0 -3)""#,
    ));
    c.add(&with(
        band(&walls, "#1c2e2c", 4.0),
        r#"stroke-dasharray="1 11" opacity=".5" transform="translate(0 -1)""#,
    ));
    // what grows on each terrace, plot by plot
    let olives = [olive_stamp(c, 0), olive_stamp(c, 1)];
    let blooms = [
        "#c95c86", "#b83e50", "#d8b24c", "#d9d6c6", "#8e6eb4", "#d8844c",
    ];
    let mut leaves = String::new();
    let mut rows = vec![String::new(); blooms.len()];
    let mut k = 0;
    for y in ys.iter().skip(1) {
        let mut x0 = -20.0 + rng.range(0.0, 60.0);
        while x0 < 1330.0 {
            let w = rng.range(150.0, 250.0);
            let kind = rng.next();
            let xm = x0 + w / 2.0;
            if kind < 0.5 {
                let col = (rng.next() * blooms.len() as f32) as usize % blooms.len();
                for off in [16.0, 30.0, 44.0] {
                    let d = run(*y - off, x0 + 8.0, x0 + w - 8.0, 6.0);
                    leaves += &d;
                    rows[col] += &d;
                }
            } else if kind < 0.72 {
                let mut x = x0 + 24.0;
                while x < x0 + w - 16.0 {
                    let ty = *y - 14.0 + fascia(x);
                    if free(x, ty, 16.0) && tr.clear(x - 22.0, ty - 46.0, x + 22.0, ty, 12.0) {
                        l.put(ty, tree(&olives[k % 2], x, ty, depth(ty), k % 3 == 0, 18.0));
                    }
                    k += 1;
                    x += rng.range(40.0, 54.0);
                }
            } else if kind < 0.86 {
                let gy = *y - 9.0 + fascia(xm);
                if free(xm - 50.0, gy, 10.0)
                    && free(xm + 50.0, gy, 10.0)
                    && free(xm, gy - 30.0, 10.0)
                    && tr.clear(xm - 52.0, gy - 36.0, xm + 52.0, gy, 14.0)
                {
                    l.put(gy, greenhouse(c, xm, gy));
                }
            }
            x0 += w + 10.0;
        }
    }
    c.add(&with(line(&leaves, "#23423a", 10.0), r#"opacity=".9""#));
    for (i, d) in rows.iter().enumerate() {
        c.add(&with(
            line(d, &mix(blooms[i], "#23423a", 0.45), 6.0),
            r#"opacity=".8""#,
        ));
        c.add(&with(
            line(d, blooms[i], 3.4),
            r#"stroke-dasharray=".1 5.2" transform="translate(0 -1)""#,
        ));
    }
    // a stone lane winding down from the gate of the old town to the shore
    let lane =
        "M300 506C250 600 420 640 350 720S180 860 300 960S620 1070 700 1240S880 1480 900 1600";
    c.add(&line(lane, "#26302c", 30.0));
    c.add(&line(lane, "#8a8270", 24.0));
    c.add(&with(
        band(lane, "#5e584c", 24.0),
        r#"stroke-dasharray="1.4 7" opacity=".7""#,
    ));
    pigna(c, tr, l, rng);
    let cyp = cypress_stamp(c);
    let palms = [palm_stamp(c, 0), palm_stamp(c, 1), palm_stamp(c, 2)];
    for (i, (x, y, kind)) in RIVIERA_VILLAS.into_iter().enumerate() {
        let s = depth(y);
        let (w, h) = (rng.range(92.0, 114.0) * s, rng.range(64.0, 84.0) * s);
        if !tr.clear(
            x - w / 2.0 - 20.0,
            y - h - 40.0,
            x + w / 2.0 + 20.0,
            y + 30.0,
            5.0,
        ) {
            continue;
        }
        let t = &RIVIERA_TONES[i % 5];
        l.put(y, villa(c, rng, x, y, (w, h), kind, t));
        if i % 2 == 0 {
            l.put(
                y + 6.0,
                tree(&cyp, x - w * 0.5 - 22.0, y + 6.0, 0.95 * s, false, 20.0),
            );
            l.put(
                y + 8.0,
                tree(&cyp, x + w * 0.5 + 20.0, y + 8.0, 0.82 * s, true, 20.0),
            );
        } else if tr.clear(
            x + w * 0.5 - 30.0,
            y - 200.0,
            x + w * 0.5 + 90.0,
            y + 14.0,
            0.0,
        ) {
            l.put(
                y + 14.0,
                tree(
                    &palms[i % 3],
                    x + w * 0.5 + 30.0,
                    y + 14.0,
                    0.75 * s,
                    i % 4 == 1,
                    60.0,
                ),
            );
        }
    }
    // umbrella pines where the slope is too steep to dig
    let pines = [pine_stamp(c, 0), pine_stamp(c, 1)];
    for (i, (x, y)) in [
        (34.0, 600.0),
        (470.0, 640.0),
        (30.0, 1090.0),
        (262.0, 880.0),
        (700.0, 1120.0),
        (980.0, 1140.0),
        (40.0, 1380.0),
        (820.0, 1436.0),
    ]
    .into_iter()
    .enumerate()
    {
        if tr.clear(x - 70.0, y - 110.0, x + 70.0, y, 5.0) {
            l.put(y, tree(&pines[i % 2], x, y, depth(y), false, 60.0));
        }
    }
}

/// A villa on its own terrace behind a balustrade: the house, and by `kind` a belvedere
/// tower, a lower wing, a loggia of lit arches or a lantern on the roof; bougainvillea on
/// its walls.
fn villa(
    c: &mut Canvas,
    rng: &mut Rng,
    x: f32,
    y: f32,
    (w, h): (f32, f32),
    kind: usize,
    t: &Tone,
) -> String {
    let s = depth(y);
    // the terrace: gravel behind a retaining wall with a balustrade
    let (x0, x1) = (x - w * 0.82, x + w * 0.82);
    let mut v = with(
        shape(
            &nf!(
                "M{} {}H{}L{} {}H{}Z",
                x0,
                y + 26.0,
                x1,
                x1 - 14.0,
                y - 22.0,
                x0 + 14.0
            ),
            "#74766a",
        ),
        r#"opacity=".55""#,
    );
    v += &rect(x0, y + 26.0, x1 - x0, 12.0, "#6c6a5e");
    v += &rect(x0, y + 24.0, x1 - x0, 3.0, "#a8a290");
    v += &with(
        band(&nf!("M{} {}H{}", x0, y + 20.0, x1), "#a8a290", 8.0),
        r#"stroke-dasharray="1.6 5" opacity=".8""#,
    );
    v += &rect(x0, y + 15.0, x1 - x0, 2.0, "#bcb6a2");
    match kind {
        0 => {
            v += &house(
                c,
                rng,
                x - w * 0.5 - 12.0 * s,
                y - 2.0,
                30.0 * s,
                h * 1.5,
                18.0 * s,
                t,
                0.7,
            )
        }
        1 => {
            v += &house(
                c,
                rng,
                x + w * 0.5 + 30.0 * s,
                y - 2.0,
                62.0 * s,
                h * 0.68,
                30.0 * s,
                t,
                0.6,
            )
        }
        _ => {}
    }
    v += &house(c, rng, x, y, w, h, 40.0 * s, t, 0.6);
    if kind == 2 {
        // a loggia of three lit arches on the ground floor
        let aw = w * 0.2;
        let win = c.linb(
            "win",
            (0.0, 0.0),
            (0.0, 1.0),
            &[
                (0.0, "#e9a74e", 1.0),
                (0.55, "#ffd98a", 1.0),
                (1.0, "#fff0c4", 1.0),
            ],
        );
        let mut arches = String::new();
        for i in 0..3 {
            let ax = x - aw * 1.7 + i as f32 * aw * 1.2;
            arches += &nf!(
                "M{} {}v{}a{} {} 0 0 1 {} 0v{}Z",
                ax,
                y - 5.0,
                -h * 0.2,
                aw / 2.0,
                aw / 2.0,
                aw,
                h * 0.2
            );
        }
        v += &with(
            shape(&arches, &win),
            &format!(
                r#"stroke="{}" stroke-width="2.4""#,
                mix(t.wall, "#f4ecd8", 0.5)
            ),
        );
    }
    if kind == 3 {
        v += &house(
            c,
            rng,
            x + w * 0.2,
            y - h + 4.0,
            w * 0.3,
            30.0 * s,
            16.0 * s,
            t,
            0.8,
        );
    }
    v += &bougainvillea(rng, x - w * 0.42, y - h * 0.3, 18.0 * s);
    v += &bougainvillea(rng, x + w * 0.5, y - 6.0, 12.0 * s);
    v
}

/// La Pigna, the old town: houses stacked wall to wall up the hill like the scales of a pine
/// cone, the sanctuary at the top, the old wall and its gate at the foot.
fn pigna(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let cx = 236.0;
    for (row, y) in [300.0, 342.0, 386.0, 432.0, 480.0].into_iter().enumerate() {
        let half = 100.0 + row as f32 * 48.0;
        let mut x = (cx - half).max(-14.0);
        while x < cx + half {
            let s = depth(y);
            let (w, h) = (rng.range(44.0, 62.0) * s, rng.range(58.0, 98.0) * s);
            let xc = x + w / 2.0;
            let church = row == 0 && xc > cx - 70.0 && xc < cx + 98.0;
            if !church && tr.clear(x - 4.0, y - h - 30.0, x + w + 4.0, y, 8.0) {
                let t = &RIVIERA_TONES[(rng.next() * 5.0) as usize % 5];
                l.put(y, house(c, rng, xc, y, w, h, 22.0 * s, t, 0.45));
            }
            x += w - 1.0;
            if rng.next() < 0.14 {
                x += 10.0;
            }
        }
    }
    l.put(298.0, church(c, cx, 298.0));
    // the wall at the foot of the town, the gate where the lane leaves it
    let mut s = with(rect(-20.0, 498.0, 486.0, 10.0, "#000"), r#"opacity=".3""#);
    s += &rect(-20.0, 484.0, 484.0, 18.0, "#8e8672");
    s += &rect(-20.0, 484.0, 484.0, 3.0, "#b8b09a");
    s += &with(
        band("M-20 493H464", "#5e584c", 12.0),
        r#"stroke-dasharray="1.2 17" opacity=".6""#,
    );
    for x in [40.0, 150.0, 400.0] {
        s += &shape(&nf!("M{} 502l4 -22h12l4 22Z", x), "#7c7462");
    }
    s += &rect(278.0, 466.0, 46.0, 38.0, "#9a917c");
    s += &rect(274.0, 462.0, 54.0, 5.0, "#b8b09a");
    s += &shape("M289 504v-18a12 12 0 0 1 24 0v18Z", "#1c1814");
    let warm = c.glow("#ffc46a");
    s += &ellipse(301.0, 496.0, 22.0, 16.0, &warm);
    l.put(503.0, s);
    let lp = lamp_post(c, 340.0, 512.0, 44.0, "#2a3238", "#ffd38a");
    l.put(512.0, lp);
}

/// Whether (x, y) lies on the hillside lane (roughly).
fn on_lane(x: f32, y: f32) -> bool {
    RIVIERA_LANE.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((a.0 + dx * t - x).powi(2) + (a.1 + dy * t - y).powi(2)).sqrt() < 34.0
    })
}

/// Whether (x, y) is within `r` of one of `pts`.
fn near_any(pts: &[(f32, f32)], x: f32, y: f32, r: f32) -> bool {
    pts.iter()
        .any(|p| (p.0 - x).abs() < r && (p.1 - y).abs() < r)
}

/// A flower greenhouse on a terrace: glass panes catching the sky.
fn greenhouse(c: &mut Canvas, x: f32, y: f32) -> String {
    let glass = c.linb(
        "gls",
        (0.0, 0.0),
        (1.0, 1.0),
        &[
            (0.0, "#a8c4da", 1.0),
            (0.5, "#6f90aa", 1.0),
            (1.0, "#4a6a84", 1.0),
        ],
    );
    let mut s = ground_shadow(x + 6.0, y + 2.0, 54.0, 6.0, 0.3);
    s += &rect(x - 48.0, y - 14.0, 96.0, 14.0, "#5f7c8e");
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            x - 48.0,
            y - 14.0,
            x - 40.0,
            y - 34.0,
            x + 40.0,
            y - 34.0,
            x + 48.0,
            y - 14.0
        ),
        &glass,
    );
    let mut m = String::new();
    for i in 0..9 {
        let k = i as f32 / 8.0;
        m += &nf!(
            "M{} {}L{} {}",
            x - 48.0 + 96.0 * k,
            y - 14.0,
            x - 40.0 + 80.0 * k,
            y - 34.0
        );
    }
    s += &with(line(&m, "#2f4658", 1.0), r#"opacity=".7""#);
    s += &line(&nf!("M{} {}h{}", x - 40.0, y - 34.0, 80.0), "#d8e6f0", 1.4);
    s += &with(
        rect(x - 46.0, y - 12.0, 92.0, 10.0, "#d0607a"),
        r#"opacity=".35""#,
    );
    s
}

/// The sanctuary above the old town: a church with a dome and a bell tower.
fn church(c: &mut Canvas, x: f32, y: f32) -> String {
    let wall = "#c9b48e";
    let dome = c.linb(
        "dome5",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#8aa0b0", 1.0),
            (0.4, "#b8c8d4", 1.0),
            (1.0, "#4f6272", 1.0),
        ],
    );
    let mut s = ground_shadow(x + 10.0, y + 2.0, 74.0, 10.0, 0.35);
    s += &rect(x - 50.0, y - 70.0, 100.0, 70.0, wall);
    s += &rect(
        x - 50.0,
        y - 70.0,
        100.0,
        70.0,
        &c.linb(
            "hsh",
            (0.0, 0.0),
            (0.0, 1.0),
            &[
                (0.0, "#d0e0f8", 0.14),
                (0.55, "#000000", 0.0),
                (1.0, "#000000", 0.3),
            ],
        ),
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 56.0,
            y - 70.0,
            x,
            y - 100.0,
            x + 56.0,
            y - 70.0
        ),
        "#d8c8a6",
    );
    s += &with(
        line(
            &nf!(
                "M{} {}L{} {}L{} {}",
                x - 56.0,
                y - 70.0,
                x,
                y - 100.0,
                x + 56.0,
                y - 70.0
            ),
            "#8a7a5c",
            1.4,
        ),
        "",
    );
    s += &shape(
        &nf!(
            "M{} {}v{}a{} {} 0 0 1 {} 0v{}Z",
            x - 12.0,
            y,
            -34.0,
            12.0,
            12.0,
            24.0,
            34.0
        ),
        "#3a2a20",
    );
    s += &circle(
        x,
        y - 84.0,
        7.0,
        &c.linb(
            "win",
            (0.0, 0.0),
            (0.0, 1.0),
            &[
                (0.0, "#e9a74e", 1.0),
                (0.55, "#ffd98a", 1.0),
                (1.0, "#fff0c4", 1.0),
            ],
        ),
    );
    s += &rect(x - 30.0, y - 128.0, 60.0, 30.0, "#d0bea0");
    s += &shape(
        &nf!(
            "M{} {}a{} {} 0 0 1 {} 0Z",
            x - 32.0,
            y - 128.0,
            32.0,
            34.0,
            64.0
        ),
        &dome,
    );
    s += &with(
        line(
            &nf!(
                "M{} {}q{} {} {} {}M{} {}q{} {} {} {}",
                x - 16.0,
                y - 130.0,
                2.0,
                -20.0,
                14.0,
                -30.0,
                x + 16.0,
                y - 130.0,
                -2.0,
                -20.0,
                -14.0,
                -30.0
            ),
            "#5a6e7e",
            1.2,
        ),
        "",
    );
    s += &rect(x - 4.0, y - 172.0, 8.0, 12.0, "#d8c8a6");
    s += &line(
        &nf!(
            "M{} {}v{}M{} {}h{}",
            x,
            y - 172.0,
            -14.0,
            x - 5.0,
            y - 182.0,
            10.0
        ),
        "#c9a24a",
        1.6,
    );
    for i in 0..4 {
        s += &lit_window(
            c,
            x - 24.0 + i as f32 * 14.0,
            y - 122.0,
            6.0,
            14.0,
            "#7a6a50",
        );
    }
    let bx = x + 64.0;
    s += &rect(bx - 14.0, y - 140.0, 28.0, 140.0, "#bda882");
    s += &rect(bx + 6.0, y - 140.0, 8.0, 140.0, "#9a8664");
    s += &rect(bx - 9.0, y - 128.0, 18.0, 22.0, "#2a2620");
    s += &shape(
        &nf!(
            "M{} {}a{} {} 0 0 1 {} 0Z",
            bx - 9.0,
            y - 128.0,
            9.0,
            8.0,
            18.0
        ),
        "#2a2620",
    );
    s += &circle(bx, y - 113.0, 5.0, "#c9a24a");
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            bx - 17.0,
            y - 140.0,
            bx,
            y - 178.0,
            bx + 17.0,
            y - 140.0
        ),
        "#7e5a46",
    );
    s
}

/// The gardens of the promenade inside its bend and of the club: lawns, flower beds,
/// palms, a bandstand, a fountain and the drive with parked motor cars.
fn riviera_gardens(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let lawn = c.radb(
        "lawn5",
        0.5,
        0.45,
        &[(0.0, "#557a5c", 1.0), (1.0, "#365a4a", 1.0)],
    );
    let gravel = "#8c8676";
    let mut bed = |c: &mut Canvas, x: f32, y: f32, rx: f32, ry: f32, col: &str| {
        c.add(&ellipse(x, y + 2.0, rx + 3.0, ry + 2.0, "#1c3028"));
        c.add(&ellipse(x, y, rx, ry, "#2a4636"));
        let mut dots = String::new();
        for _ in 0..(rx * ry / 14.0) as usize {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let r = rng.next().sqrt() * 0.86;
            dots += &nf!("M{} {}h.1", x + rx * r * a.cos(), y + ry * r * a.sin());
        }
        c.add(&line(&dots, col, 3.2));
    };
    // inside the bend: a round lawn with a ring walk and beds
    c.add(&ellipse(1150.0, 1270.0, 190.0, 140.0, &lawn));
    c.add(&with(
        ellipse(1150.0, 1270.0, 122.0, 80.0, "none"),
        &format!(r#"stroke="{gravel}" stroke-width="12""#),
    ));
    for (x, y, col) in [
        (1040.0, 1210.0, "#c04a6a"),
        (1258.0, 1210.0, "#d8a040"),
        (1040.0, 1330.0, "#d8a040"),
        (1258.0, 1330.0, "#c04a6a"),
    ] {
        bed(c, x, y, 30.0, 17.0, col);
    }
    l.put(1290.0, bandstand(c, 1150.0, 1290.0));
    // the club's garden between the path and the club: lawn, hedges, a fountain, the drive
    c.add(&shape("M660 330C740 250 900 210 1000 230C1070 250 1100 330 1096 420C1094 600 1110 760 1080 850C960 870 760 860 690 830C640 780 616 690 640 600C650 500 620 400 660 330Z", &lawn));
    let hedge = "M700 470C800 440 900 440 1010 470M700 780C820 800 940 800 1060 790";
    c.add(&line(hedge, "#1d3a2e", 16.0));
    c.add(&with(
        line(hedge, "#3f6a50", 10.0),
        r#"transform="translate(-2 -4)""#,
    ));
    // borders of flowers before the hedges
    c.add(&with(
        line(hedge, "#23423a", 9.0),
        r#"transform="translate(0 15)""#,
    ));
    c.add(&with(
        line("M700 470C800 440 900 440 1010 470", "#d65a8a", 4.4),
        r#"stroke-dasharray=".1 7" transform="translate(0 15)""#,
    ));
    c.add(&with(
        line("M700 780C820 800 940 800 1060 790", "#e8c060", 4.4),
        r#"stroke-dasharray=".1 7" transform="translate(0 15)""#,
    ));
    let drive = "M640 690C760 700 900 700 1110 696";
    c.add(&line(drive, "#5e5a4e", 40.0));
    c.add(&line(drive, gravel, 34.0));
    c.add(&with(
        band(drive, "#6e6a5c", 34.0),
        r#"stroke-dasharray="1.4 9" opacity=".6""#,
    ));
    c.add(&ellipse(1030.0, 640.0, 70.0, 32.0, gravel));
    // the fountain in a round of gravel, beds like petals about it
    let (fx, fy) = (860.0, 590.0);
    c.add(&with(
        ellipse(fx, fy + 4.0, 92.0, 47.0, "none"),
        &format!(r#"stroke="{gravel}" stroke-width="11""#),
    ));
    for i in 0..8 {
        let a = (i as f32 + 0.5) / 8.0 * std::f32::consts::TAU;
        bed(
            c,
            fx + 132.0 * a.cos(),
            fy + 4.0 + 66.0 * a.sin(),
            22.0,
            11.0,
            if i % 2 == 0 { "#d65a8a" } else { "#e8c060" },
        );
    }
    for (x, y, col) in [
        (760.0, 360.0, "#d9d6c6"),
        (900.0, 316.0, "#c04a6a"),
        (1020.0, 380.0, "#e8c060"),
        (716.0, 590.0, "#8e6eb4"),
    ] {
        bed(c, x, y, 34.0, 15.0, col);
    }
    let fo = fountain(c, fx, fy, 46.0);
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
    spots.extend([
        (1004.0, 540.0),
        (760.0, 830.0),
        (1010.0, 830.0),
        (950.0, 290.0),
        (1300.0, 1260.0),
        (1230.0, 1370.0),
    ]);
    for (i, (x, y)) in spots.into_iter().enumerate() {
        let s = rng.range(0.85, 1.12) * depth(y);
        let h = 200.0 * s;
        if tr.clear(x - h * 0.45, y - h * 1.2, x + h * 0.45, y + 4.0, 0.0)
            && !(x > 1060.0 && y < 820.0)
            && !RIVIERA_VILLAS
                .iter()
                .any(|v| (x - v.0).abs() < 110.0 && y > v.1 - 20.0 && y < v.1 + 230.0)
        {
            l.put(y, tree(&palms[i % 3], x, y, s, i % 2 == 0, 60.0));
        }
    }
    for (x, y) in [
        (700.0, 760.0),
        (1060.0, 560.0),
        (690.0, 440.0),
        (1290.0, 1100.0),
    ] {
        if tr.clear(x - 22.0, y - 28.0, x + 22.0, y, 5.0) {
            l.put(y, agave(rng, x, y));
        }
    }
}

/// The hill behind the club and the headland: the Russian church among cypresses, villas,
/// pines and palms.
fn riviera_heights(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let cyp = cypress_stamp(c);
    let pines = [pine_stamp(c, 0), pine_stamp(c, 1)];
    let palms = [palm_stamp(c, 0), palm_stamp(c, 1), palm_stamp(c, 2)];
    // garden walks of the hill
    c.add(&line(
        "M1100 250C1250 230 1400 250 1560 236S1800 160 1920 170",
        "#5e5a4e",
        22.0,
    ));
    c.add(&line(
        "M1100 250C1250 230 1400 250 1560 236S1800 160 1920 170",
        "#8c8676",
        17.0,
    ));
    l.put(
        428.0,
        place(1272.0, 428.0, 0.0, 1.36, &russian_church(c, 0.0, 0.0)),
    );
    for (i, (x, y, w, h, kind)) in [
        (1126.0, 300.0, 92.0, 62.0, 0),
        (1548.0, 356.0, 90.0, 64.0, 3),
        (1880.0, 480.0, 90.0, 70.0, 2),
        (1880.0, 1010.0, 84.0, 64.0, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let s = depth(y);
        let t = &RIVIERA_TONES[(i + 2) % 5];
        l.put(y, villa(c, rng, x, y, (w * s, h * s), kind, t));
    }
    for (i, (x, y)) in [(1900.0, 360.0), (1690.0, 404.0)].into_iter().enumerate() {
        l.put(y, tree(&pines[i % 2], x, y, depth(y), i % 3 == 0, 60.0));
    }
    for (i, (x, y)) in [
        (1840.0, 600.0),
        (1880.0, 760.0),
        (1830.0, 900.0),
        (1900.0, 1180.0),
        (1820.0, 1080.0),
    ]
    .into_iter()
    .enumerate()
    {
        l.put(
            y,
            tree(&palms[i % 3], x, y, 0.9 * depth(y), i % 2 == 1, 60.0),
        );
    }
    for (x, y) in [
        (1140.0, 436.0),
        (1378.0, 436.0),
        (1400.0, 420.0),
        (1500.0, 318.0),
        (1790.0, 392.0),
        (1612.0, 372.0),
        (1840.0, 960.0),
        (1580.0, 262.0),
        (1876.0, 268.0),
    ] {
        l.put(y, tree(&cyp, x, y, depth(y), false, 18.0));
    }
}

/// The Russian church of Sanremo: brick and cream, kokoshnik gables, five onion domes with
/// gilded crosses, and a bell tower under a tent roof.
fn russian_church(c: &mut Canvas, x: f32, y: f32) -> String {
    let (cream, brick, gold) = ("#c9bca2", "#98604e", "#d8b45a");
    let dome = c.linb(
        "oni",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#3f7078", 1.0),
            (0.35, "#8fc4c2", 1.0),
            (0.6, "#4f8a8c", 1.0),
            (1.0, "#274a56", 1.0),
        ],
    );
    let shade = c.linb(
        "hsh",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#d0e0f8", 0.14),
            (0.55, "#000000", 0.0),
            (1.0, "#000000", 0.3),
        ],
    );
    let onion = |cx: f32, by: f32, k: f32| {
        let mut s = shape(
            &nf!(
                "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
                cx - 12.0 * k,
                by,
                cx - 30.0 * k,
                by - 26.0 * k,
                cx - 7.0 * k,
                by - 36.0 * k,
                cx,
                by - 54.0 * k,
                cx + 7.0 * k,
                by - 36.0 * k,
                cx + 30.0 * k,
                by - 26.0 * k,
                cx + 12.0 * k,
                by
            ),
            &dome,
        );
        s += &with(
            line(
                &nf!(
                    "M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}",
                    cx - 4.0 * k,
                    by,
                    cx - 11.0 * k,
                    by - 26.0 * k,
                    cx,
                    by - 52.0 * k,
                    cx + 4.0 * k,
                    by,
                    cx + 11.0 * k,
                    by - 26.0 * k,
                    cx,
                    by - 52.0 * k
                ),
                "#c9e4e0",
                0.9,
            ),
            r#"opacity=".5""#,
        );
        s += &line(
            &nf!(
                "M{} {}v{}M{} {}h{}M{} {}h{}",
                cx,
                by - 54.0 * k,
                -15.0 * k,
                cx - 5.0 * k,
                by - 63.0 * k,
                10.0 * k,
                cx - 3.0 * k,
                by - 58.0 * k,
                6.0 * k
            ),
            gold,
            1.5,
        );
        s
    };
    let mut s = ground_shadow(x + 12.0, y + 3.0, 92.0, 12.0, 0.35);
    // the bell tower, its tent roof
    let bx = x - 66.0;
    s += &rect(bx - 14.0, y - 124.0, 28.0, 124.0, cream);
    s += &rect(bx + 6.0, y - 124.0, 8.0, 124.0, &mix(cream, "#141c2c", 0.4));
    s += &with(
        band(&nf!("M{} {}v{}", bx - 4.0, y - 8.0, -84.0), brick, 20.0),
        r#"stroke-dasharray="2 19" opacity=".7""#,
    );
    s += &shape(
        &nf!("M{} {}v-18a8 8 0 0 1 16 0v18Z", bx - 8.0, y - 96.0),
        "#241c18",
    );
    s += &circle(bx, y - 104.0, 4.6, gold);
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            bx - 18.0,
            y - 124.0,
            bx,
            y - 176.0,
            bx + 18.0,
            y - 124.0
        ),
        "#3f6e66",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            bx + 4.0,
            y - 124.0,
            bx,
            y - 176.0,
            bx + 18.0,
            y - 124.0
        ),
        "#274a48",
    );
    s += &onion(bx, y - 172.0, 0.4);
    // the body: brick courses, tall lit windows, the porch
    s += &rect(x - 46.0, y - 92.0, 96.0, 92.0, cream);
    s += &rect(x - 46.0, y - 92.0, 96.0, 92.0, &shade);
    s += &with(
        line(
            &nf!(
                "M{} {}h96M{} {}h96M{} {}h96",
                x - 46.0,
                y - 26.0,
                x - 46.0,
                y - 58.0,
                x - 46.0,
                y - 86.0
            ),
            brick,
            3.0,
        ),
        r#"opacity=".75""#,
    );
    for i in 0..3 {
        let wx = x - 30.0 + i as f32 * 32.0;
        if i != 1 {
            s += &shape(
                &nf!("M{} {}v-20a6 6 0 0 1 12 0v20Z", wx - 6.0, y - 40.0),
                brick,
            );
            s += &shape(
                &nf!("M{} {}v-18a4 4 0 0 1 8 0v18Z", wx - 4.0, y - 42.0),
                "#ffd98a",
            );
        }
    }
    let mut gables = String::new();
    for i in 0..3 {
        gables += &nf!(
            "M{} {}a16 16 0 0 1 32 0Z",
            x - 46.0 + i as f32 * 32.0,
            y - 92.0
        );
    }
    s += &with(
        shape(&gables, "#ded2ba"),
        &format!(r#"stroke="{brick}" stroke-width="2""#),
    );
    s += &rect(x - 15.0, y - 46.0, 34.0, 46.0, &mix(cream, "#ffffff", 0.2));
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 21.0,
            y - 46.0,
            x + 2.0,
            y - 70.0,
            x + 25.0,
            y - 46.0
        ),
        "#3f6e66",
    );
    s += &shape(&nf!("M{} {}v-22a9 9 0 0 1 18 0v22Z", x - 7.0, y), "#3a2a20");
    s += &shape(
        &nf!("M{} {}v-20a6.4 6.4 0 0 1 12.8 0v20Z", x - 4.4, y),
        "#ffcf7a",
    );
    let warm = c.glow("#ffc46a");
    s += &ellipse(x + 2.0, y - 10.0, 36.0, 26.0, &warm);
    // the five domes on their drums
    for (dx, by, k) in [(-30.0, -106.0, 0.5), (34.0, -106.0, 0.5)] {
        s += &rect(
            x + dx - 7.0,
            y + by,
            14.0,
            16.0,
            &mix(cream, "#ffffff", 0.1),
        );
        s += &onion(x + dx, y + by, k);
    }
    s += &rect(x - 11.0, y - 136.0, 26.0, 30.0, &mix(cream, "#ffffff", 0.1));
    s += &rect(x + 7.0, y - 136.0, 8.0, 30.0, &mix(cream, "#141c2c", 0.35));
    for i in 0..3 {
        s += &rect(x - 7.0 + i as f32 * 7.0, y - 130.0, 3.6, 16.0, "#ffd98a");
    }
    s += &with(line(&nf!("M{} {}h26", x - 11.0, y - 134.0), brick, 2.6), "");
    s += &onion(x + 2.0, y - 136.0, 0.86);
    for (dx, by, k) in [(-14.0, -100.0, 0.42), (20.0, -100.0, 0.42)] {
        s += &rect(
            x + dx - 5.0,
            y + by,
            10.0,
            10.0,
            &mix(cream, "#ffffff", 0.1),
        );
        s += &onion(x + dx, y + by, k);
    }
    s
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
        s += &shape(
            &nf!(
                "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
                x - 3.0,
                y,
                (x + tx) / 2.0 - 3.0,
                (y + ty) / 2.0,
                tx,
                ty,
                (x + tx) / 2.0 + 3.0,
                (y + ty) / 2.0,
                x + 3.0,
                y
            ),
            col,
        );
    }
    s
}

/// Octagonal bandstand with a lit interior and a zinc dome.
fn bandstand(c: &mut Canvas, x: f32, y: f32) -> String {
    let warm = c.glow("#ffc870");
    let roof = c.linb(
        "bsr",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#6f8a96", 1.0),
            (0.4, "#9fb4c0", 1.0),
            (1.0, "#3f5260", 1.0),
        ],
    );
    let mut s = ground_shadow(x + 8.0, y + 4.0, 58.0, 14.0, 0.35);
    s += &ellipse(x, y, 52.0, 18.0, "#b9b2a0");
    s += &with(
        ellipse(x, y + 4.0, 52.0, 18.0, "none"),
        r##"stroke="#7a7466" stroke-width="5""##,
    );
    s += &circle(x, y - 30.0, 90.0, &warm);
    s += &ellipse(x, y - 4.0, 40.0, 12.0, "#ffe0a0");
    // music stands and chairs waiting for the band
    for i in 0..5 {
        let px = x - 24.0 + i as f32 * 12.0;
        s += &line(
            &nf!("M{} {}v-10M{} {}h7", px, y - 2.0, px - 3.5, y - 12.0),
            "#3a3a3a",
            1.2,
        );
    }
    let mut cols = String::new();
    for i in 0..7 {
        let cx = x - 44.0 + i as f32 * 14.7;
        cols += &nf!(
            "M{} {}V{}",
            cx,
            y + 4.0 - ((cx - x).abs() / 44.0).powi(2) * 8.0,
            y - 52.0
        );
    }
    s += &line(&cols, "#2c3a40", 2.4);
    s += &line(&nf!("M{} {}h{}", x - 46.0, y - 10.0, 92.0), "#c9a24a", 1.4);
    s += &shape(
        &nf!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}Z",
            x - 56.0,
            y - 52.0,
            x - 40.0,
            y - 96.0,
            x,
            y - 100.0,
            x + 40.0,
            y - 96.0,
            x + 56.0,
            y - 52.0
        ),
        &roof,
    );
    s += &ellipse(x, y - 52.0, 56.0, 9.0, "#2c3a40");
    s += &line(&nf!("M{} {}v{}", x, y - 100.0, -14.0), "#c9a24a", 2.0);
    s += &circle(x, y - 116.0, 3.0, "#c9a24a");
    s
}

/// Round basin with a jet of water.
fn fountain(c: &mut Canvas, x: f32, y: f32, r: f32) -> String {
    note(
        y + r * 0.5,
        Life::Water {
            b: [x - r, y - r * 0.5, x + r, y + r * 0.5],
        },
    );
    note(
        y + r * 0.5,
        Life::Fountain {
            x,
            y,
            r: r * 0.9,
            top: y - 44.0,
        },
    );
    let water = c.radb(
        "fw5",
        0.4,
        0.3,
        &[(0.0, "#9cc0d8", 1.0), (1.0, "#2f5672", 1.0)],
    );
    let mut s = ground_shadow(x + 6.0, y + 6.0, r + 10.0, (r + 10.0) * 0.5, 0.3);
    s += &ellipse(x, y + 4.0, r + 6.0, (r + 6.0) * 0.5, "#6c7078");
    s += &ellipse(x, y, r + 6.0, (r + 6.0) * 0.5, "#c8ccd0");
    s += &ellipse(x, y, r, r * 0.5, &water);
    s += &with(
        ellipse(x, y, r * 0.6, r * 0.3, "none"),
        r##"stroke="#dce8f0" stroke-width="1.2" opacity=".5""##,
    );
    s += &rect(x - 4.0, y - 24.0, 8.0, 24.0, "#c8ccd0");
    s += &with(
        line(
            &nf!(
                "M{} {}q{} {} {} {}M{} {}q{} {} {} {}M{} {}v{}",
                x,
                y - 30.0,
                -14.0,
                -8.0,
                -20.0,
                18.0,
                x,
                y - 30.0,
                14.0,
                -8.0,
                20.0,
                18.0,
                x,
                y - 26.0,
                -18.0
            ),
            "#e8f2fa",
            1.6,
        ),
        r#"opacity=".8""#,
    );
    s
}

/// The Riviera Club: a white Art Deco seaside club with a rounded pavilion, a stepped tower,
/// porthole windows, a terrace of striped umbrellas and card tables under strings of lights,
/// a curved staircase down to the beach, and its tennis court behind.
fn club(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let base = 702.0;
    let white = c.lin(
        "cw",
        (0.0, 300.0),
        (0.0, base),
        &[
            (0.0, "#c2cee0", 1.0),
            (0.55, "#e2e8ef", 1.0),
            (1.0, "#f8eacc", 1.0),
        ],
    );
    let shade = c.lin(
        "cs",
        (0.0, 300.0),
        (0.0, base),
        &[(0.0, "#76869e", 1.0), (1.0, "#a49eaa", 1.0)],
    );
    let roof = "#d4dce6";
    let warm = c.glow("#ffc870");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let line_c = "#7d8ba0";
    // tennis court of red clay behind the club, with its fence and lamps
    let mut t = ground_shadow(1720.0, 330.0, 150.0, 30.0, 0.25);
    t += &shape("M1610 210L1850 210L1866 330L1594 330Z", "#9a5a42");
    t += &with(
        shape("M1610 210L1850 210L1866 330L1594 330Z", "none"),
        r##"stroke="#5a3a2c" stroke-width="3""##,
    );
    t += &with(
        line(
            "M1630 222L1830 222L1842 318L1618 318ZM1730 222V318M1626 270H1836M1666 222L1660 318M1794 222L1802 318",
            "#e6d6c2",
            1.8,
        ),
        r#"opacity=".8""#,
    );
    t += &line("M1620 271H1840", "#2a2a2a", 2.0);
    l.put(330.0, t);
    // beach under the terrace: bathing cabins, deck chairs, furled umbrellas
    let sand = c.lin(
        "sand",
        (0.0, 820.0),
        (0.0, 884.0),
        &[(0.0, "#8a8472", 1.0), (1.0, "#a69e86", 1.0)],
    );
    c.add(&shape(
        "M1060 820H1920V882Q1500 876 1100 880L1060 872Z",
        &sand,
    ));
    let tex = c.dabs("sandt", 120.0, 90, &["#bfb59a", "#6f6a5c"], 4.0, 1.6, 9);
    c.add(&with(
        shape("M1060 820H1920V882Q1500 876 1100 880L1060 872Z", &tex),
        r#"opacity=".5""#,
    ));
    for i in 0..8 {
        let x = 1100.0 + i as f32 * 34.0;
        l.put(
            866.0,
            cabin(x, 866.0, if i % 2 == 0 { "#2f6f8a" } else { "#b8503a" }),
        );
    }
    for i in 0..6 {
        let x = 1400.0 + i as f32 * 40.0;
        if (x - 1520.0).abs() < 30.0 {
            continue;
        }
        let mut s = line(&nf!("M{} 866V826", x), "#3a3530", 1.6);
        s += &shape(
            &nf!("M{} 828l-4 22h8Z", x),
            if i % 2 == 0 { "#1f6a6e" } else { "#c0563c" },
        );
        s += &shape(&nf!("M{} 862l14 -2l3 8l-14 2Z", x + 6.0), "#e8e0cc");
        l.put(866.0, s);
    }
    // halo of the lit club against the blue hour
    let mut b = with(
        ellipse(1440.0, 560.0, 520.0, 300.0, &warm),
        r#"opacity=".4""#,
    );
    b += &with(
        shape("M1680 702L1830 742L1830 720L1680 690Z", "#0e1c28"),
        r#"opacity=".25""#,
    );
    // right wing with portholes and a roof garden
    b += &shape("M1680 702V600H1790V702Z", &white);
    b += &shape("M1680 600L1676 586H1786L1790 600Z", roof);
    for i in 0..3 {
        let px = 1702.0 + i as f32 * 34.0;
        b += &circle(px, 628.0, 9.0, &win);
        b += &with(
            circle(px, 628.0, 9.0, "none"),
            &format!(r#"stroke="{line_c}" stroke-width="2.4""#),
        );
    }
    b += &rect(1690.0, 656.0, 92.0, 34.0, &win);
    b += &line(
        "M1690 656h92M1713 656v34M1736 656v34M1759 656v34",
        line_c,
        1.4,
    );
    b += &umbrella(1720.0, 596.0, 18.0, "#c0563c", "#f2ece0");
    b += &umbrella(1764.0, 598.0, 18.0, "#1f6a6e", "#eef0ea");
    // main block: roof terrace, front, cornice and the cantilevered balcony
    b += &shape("M1178 448L1658 448L1680 520L1200 520Z", roof);
    b += &with(
        shape("M1178 448L1658 448L1680 520L1200 520Z", "none"),
        &format!(r#"stroke="{line_c}" stroke-width="1.5""#),
    );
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
    b += &shape(
        "M1196 596H1684A6 6 0 0 1 1684 608H1196A6 6 0 0 1 1196 596Z",
        "#f6f8fa",
    );
    b += &with(
        rect(1200.0, 608.0, 480.0, 8.0, "#5a6a80"),
        r#"opacity=".35""#,
    );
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
            b += &shape(
                &nf!("M{} 694V640a{} {} 0 0 1 {} 0V694Z", x, 13.0, 13.0, 26.0),
                &win,
            );
            b += &line(&nf!("M{} 694V628M{} 662h26", x + 13.0, x), "#8a7a5a", 1.2);
            b += &circle(x + 13.0, 668.0, 28.0, &warm);
        }
        x += 36.0;
    }
    // rounded pavilion on the left: a white drum with wrapping windows and portholes
    let drum = c.lin(
        "drum",
        (1120.0, 0.0),
        (1260.0, 0.0),
        &[
            (0.0, "#94a2b8", 1.0),
            (0.3, "#eef2f6", 1.0),
            (0.75, "#d0d8e2", 1.0),
            (1.0, "#8a98ae", 1.0),
        ],
    );
    b += &shape("M1120 464V690A70 24 0 0 0 1260 690V464Z", &drum);
    b += &ellipse(1190.0, 464.0, 70.0, 24.0, roof);
    b += &with(
        ellipse(1190.0, 464.0, 70.0, 24.0, "none"),
        &format!(r#"stroke="{line_c}" stroke-width="1.5""#),
    );
    b += &with(
        ellipse(1190.0, 462.0, 62.0, 20.0, "none"),
        r##"stroke="#f6f8fa" stroke-width="3""##,
    );
    b += &shape(
        "M1122 556A70 24 0 0 0 1258 556V592A70 24 0 0 1 1122 592Z",
        &win,
    );
    b += &shape(
        "M1122 636A70 24 0 0 0 1258 636V680A70 24 0 0 1 1122 680Z",
        &win,
    );
    b += &shape(
        "M1118 600A72 25 0 0 0 1262 600V610A72 25 0 0 1 1118 610Z",
        "#f6f8fa",
    );
    let mut m = String::new();
    for i in 0..9 {
        let a = (i as f32 + 0.5) / 9.0 * std::f32::consts::PI;
        let px = 1190.0 - 70.0 * a.cos();
        let py = 24.0 * a.sin();
        m += &nf!(
            "M{} {}v{}M{} {}v{}",
            px,
            556.0 + py,
            36.0,
            px,
            636.0 + py,
            44.0
        );
    }
    b += &line(&m, "#8a7a5a", 1.4);
    for i in 0..5 {
        let a = (i as f32 + 0.5) / 5.0 * std::f32::consts::PI;
        let px = 1190.0 - 66.0 * a.cos();
        let py = 504.0 + 24.0 * a.sin();
        b += &ellipse(px, py, 8.0 * a.sin().max(0.35), 8.0, &win);
        b += &with(
            ellipse(px, py, 8.0 * a.sin().max(0.35), 8.0, "none"),
            &format!(r#"stroke="{line_c}" stroke-width="2.2""#),
        );
    }
    b += &with(
        shape("M1120 464V690A70 24 0 0 0 1260 690V464", "none"),
        &format!(r#"stroke="{line_c}" stroke-width="1.5""#),
    );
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
            b += &with(
                circle(x, y, 7.0, "none"),
                &format!(r#"stroke="{line_c}" stroke-width="2.2""#),
            );
        }
    }
    let mut rays = String::new();
    for i in 0..9 {
        let a = (180.0 + i as f32 * 22.5).to_radians();
        rays += &nf!(
            "M{} {}L{} {}",
            1440.0 + 9.0 * a.cos(),
            300.0 + 9.0 * a.sin(),
            1440.0 + 23.0 * a.cos(),
            300.0 + 23.0 * a.sin()
        );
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
    b += &shape(
        "M1378 600H1502A10 6 0 0 1 1502 612H1378A10 6 0 0 1 1378 600Z",
        "#f2f5f8",
    );
    b += &line("M1378 612H1502", "#8e9cb2", 2.0);
    for x in [1400.0, 1480.0] {
        b += &circle(x, 640.0, 5.0, "#fff0c0");
        b += &circle(x, 640.0, 20.0, &warm);
    }
    // flagpoles and the pergola of bougainvillea on the roof
    for x in [1230.0, 1640.0] {
        b += &line(&nf!("M{} 470V400", x), "#9aa6b2", 1.8);
        b += &shape(&nf!("M{} 402q14 2 26 6q-12 4 -26 7Z", x), "#b03a3a");
        note_flat(Life::Flag {
            b: [x, 400.0, x + 27.0, 416.0],
            dir: 1.0,
        });
    }
    b += &line(
        "M1520 470h120M1520 490h120M1530 466v28M1560 466v28M1590 466v28M1620 466v28",
        "#8a6a4a",
        2.4,
    );
    b += &bougainvillea(rng, 1560.0, 474.0, 24.0);
    b += &bougainvillea(rng, 1614.0, 482.0, 18.0);
    b += &bougainvillea(rng, 1256.0, 690.0, 20.0);
    b += &bougainvillea(rng, 1676.0, 694.0, 16.0);
    for x in [1260.0, 1320.0] {
        b += &umbrella(x, 500.0, 18.0, "#1f6a6e", "#eef0ea");
    }
    l.put(base - 2.0, b);
    // the terrace: chequered terrazzo, warm light from the windows
    let terr = c.lin(
        "terr",
        (0.0, base),
        (0.0, 800.0),
        &[(0.0, "#c4c0b4", 1.0), (1.0, "#a4a49a", 1.0)],
    );
    let mut t = shape("M1090 702H1790V800H1090Z", &terr);
    let mut chk = String::new();
    for i in 0..17 {
        for j in 0..4 {
            if (i + j) % 2 == 0 {
                chk += &nf!(
                    "M{} {}h40v24h-40Z",
                    1090.0 + i as f32 * 40.0,
                    704.0 + j as f32 * 24.0
                );
            }
        }
    }
    t += &with(shape(&chk, "#8a9696"), r#"opacity=".35""#);
    t += &with(
        ellipse(1440.0, 744.0, 380.0, 60.0, &warm),
        r#"opacity=".75""#,
    );
    l.put(703.0, t);
    // front balustrade on its retaining wall, and the staircase curving down to the beach
    let wall = c.lin(
        "cwall",
        (0.0, 800.0),
        (0.0, 830.0),
        &[(0.0, "#c8ced6", 1.0), (1.0, "#7e8a98", 1.0)],
    );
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
    fr += &with(
        line(stair, "#0e1c28", 46.0),
        r#"opacity=".3" transform="translate(6 4)""#,
    );
    fr += &band(stair, "#8e9aaa", 42.0);
    fr += &band(stair, "#dfe4ea", 38.0);
    fr += &with(
        band(stair, "#8e9aaa", 38.0),
        r#"stroke-dasharray="2.2 4.2""#,
    );
    fr += &with(
        line("M1690 784C1740 786 1786 806 1802 862", "#f2f5f8", 4.0),
        "",
    );
    fr += &line("M1690 790C1740 792 1786 812 1802 868", "#7e8a98", 2.0);
    fr += &line("M1802 868v-20", "#e6ebf0", 6.0);
    fr += &circle(1802.0, 846.0, 5.0, "#fff0c0");
    fr += &circle(1802.0, 846.0, 26.0, &warm);
    l.put(832.0, fr);
    // umbrellas over card tables
    let warm_t = c.glow("#ffd890");
    for (i, (x, y)) in [
        (1150.0, 760.0),
        (1262.0, 744.0),
        (1342.0, 778.0),
        (1560.0, 778.0),
        (1630.0, 746.0),
        (1730.0, 768.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut u = card_table(x, y + 8.0, &warm_t);
        let (a, bcol) = if i % 2 == 0 {
            ("#1f6a6e", "#eef0ea")
        } else {
            ("#c0563c", "#f2ece0")
        };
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
        bead(
            p0,
            ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0 + 26.0),
            p1,
            10,
        );
    }
    for w in posts.windows(2) {
        bead(
            (w[0], 760.0),
            ((w[0] + w[1]) / 2.0, 780.0),
            (w[1], 760.0),
            8,
        );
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
    s += &line(
        &nf!(
            "M{} {}v30M{} {}v30M{} {}v30",
            x - 8.0,
            y - 30.0,
            x,
            y - 30.0,
            x + 8.0,
            y - 30.0
        ),
        col,
        3.6,
    );
    s += &rect(x - 4.0, y - 18.0, 8.0, 18.0, &mix(col, "#000000", 0.4));
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 14.0,
            y - 30.0,
            x,
            y - 42.0,
            x + 14.0,
            y - 30.0
        ),
        &mix(col, "#000000", 0.2),
    );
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
        let shade = if (t0 + t1) / 2.0 > std::f32::consts::PI {
            0.0
        } else {
            0.2
        };
        s += &shape(
            &nf!(
                "M{} {}L{} {}Q{} {} {} {}Z",
                ax,
                ay,
                p0.0,
                p0.1,
                (p0.0 + p1.0) / 2.0,
                (p0.1 + p1.1) / 2.0 + 3.0,
                p1.0,
                p1.1
            ),
            &mix(col, "#10182a", shade),
        );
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
    s += &shape(
        &nf!(
            "M{} {}v5a15 6 0 0 0 30 0v-5a15 6 0 0 1 -30 0Z",
            x - 15.0,
            y - 8.0
        ),
        "#d8ccb0",
    );
    for (dx, deg) in [(-4.0, -20.0), (0.0, 0.0), (4.0, 20.0)] {
        s += &place(
            x + dx,
            y - 9.0,
            deg,
            1.0,
            r##"<rect x="-1.6" y="-2.4" width="3.2" height="4.4" fill="#fff" stroke="#8a2a2a" stroke-width=".5"/>"##,
        );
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
        tile += &circle(
            rng.range(0.0, 60.0),
            rng.range(0.0, 60.0),
            rng.range(0.6, 1.8),
            col,
        );
    }
    c.defs += &format!(
        r#"<pattern id="{pid}" patternUnits="userSpaceOnUse" width="60" height="60">{tile}</pattern>"#
    );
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
        c.add(&with(
            line(&polyline(&tr.side_pts(0.0, 1.0, off)), "#c9a24a", 1.1),
            r#"opacity=".8""#,
        ));
    }
    // slab joints across
    c.add(&with(
        band(&d, "#5c6a75", 74.0),
        r#"stroke-dasharray="1.2 46" opacity=".45""#,
    ));
    // blue-hour sheen: cooler far away
    let sheen = c.lin(
        "psh",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#4a6a90", 0.32),
            (0.5, "#3a5a80", 0.2),
            (1.0, "#1c3450", 0.32),
        ],
    );
    c.add(&line(&d, &sheen, 118.0));
    // inlays: an Art Deco fan of black marble and brass, opening up the path
    let inlay = c.id("in");
    let mut fan = String::from(
        r##"<path d="M-6 -16A16 16 0 0 1 -6 16Z" fill="#1d3634" stroke="#c9a24a" stroke-width="1.4"/>"##,
    );
    let mut rays = String::new();
    for i in 0..7 {
        let a = (-60.0 + i as f32 * 20.0).to_radians();
        rays += &nf!(
            "M{} {}L{} {}",
            -2.0 + 3.0 * a.cos(),
            3.0 * a.sin(),
            -2.0 + 24.0 * a.cos(),
            24.0 * a.sin()
        );
    }
    fan += &line(&rays, "#c9a24a", 1.3);
    fan += r##"<path d="M-2 -24A24 24 0 0 1 -2 24" fill="none" stroke="#c9a24a" stroke-width="1.4"/><path d="M-22 0L-14 -5L-6 0L-14 5Z" fill="#c9a24a"/><circle cx="-26" cy="0" r="2" fill="#c9a24a"/>"##;
    c.defs += &format!(r##"<g id="{inlay}">{fan}</g>"##);
    for t in tr.every(0.02, 0.99, 110.0, 105.0) {
        let (p, dir) = tr.at(t);
        c.add(&format!(
            r##"<use href="#{inlay}" transform="translate({} {}) rotate({})"/>"##,
            f(p.0),
            f(p.1),
            f(angle(dir))
        ));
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
            rays += &poly(&[
                (46.0 * b0.cos(), 46.0 * b0.sin()),
                (r1 * a.cos(), r1 * a.sin()),
                (46.0 * b1.cos(), 46.0 * b1.sin()),
            ]);
        } else {
            thin += &nf!(
                "M{} {}L{} {}",
                48.0 * a.cos(),
                48.0 * a.sin(),
                r1 * a.cos(),
                r1 * a.sin()
            );
        }
    }
    c.defs += &format!(
        r##"<g id="{ray}"><circle r="77" fill="none" stroke="#24423e" stroke-width="7"/><circle r="73" fill="none" stroke="#c9a24a" stroke-width="1.2"/><circle r="81" fill="none" stroke="#c9a24a" stroke-width="1.2"/><path d="{rays}" fill="#c9a24a"/><path d="{thin}" stroke="#24423e" stroke-width="1.6"/><circle r="46" fill="none" stroke="#c9a24a" stroke-width="1.6"/></g>"##
    );
    let shade = c.radb(
        "lsh",
        0.4,
        0.3,
        &[
            (0.0, "#ffffff", 0.0),
            (0.7, "#28445c", 0.1),
            (1.0, "#1c3450", 0.32),
        ],
    );
    for (x, y) in tr.stops {
        c.add(&with(
            circle(x, y + 5.0, 92.0, "#0e1c28"),
            r#"opacity=".4""#,
        ));
        c.add(&with(
            circle(x, y, 88.0, "#b4bcc2"),
            r##"stroke="#5a6874" stroke-width="3""##,
        ));
        c.add(&circle(x, y, 84.0, &tz));
        c.add(&format!(
            r##"<use href="#{ray}" x="{}" y="{}"/>"##,
            f(x),
            f(y)
        ));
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
            let (x, y) = (
                w[0].0 + (w[1].0 - w[0].0) * k,
                w[0].1 + (w[1].1 - w[0].1) * k,
            );
            bal += &nf!("M{} {}v-13", x, y - 1.0);
            s += 7.0;
        }
        acc = (acc + seg) % 7.0;
    }
    c.add(&line(&base, "#4f5e6a", 6.0));
    c.add(&line(&bal, "#aeb8c2", 3.2));
    c.add(&line(&polyline(&top), "#d6dde3", 4.2));
    c.add(&with(
        line(&polyline(&top), "#6f808e", 1.2),
        r#"transform="translate(0 2.4)""#,
    ));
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
    let n = 6;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(61);
    let ground = c.lin(
        "snowg",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#5e6a86", 1.0),
            (0.5, "#66728e", 1.0),
            (1.0, "#56627e", 1.0),
        ],
    );
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, &ground));
    // drifts: soft rises of lit snow and hollows of shade, without edges
    for _ in 0..36 {
        let (x, y) = (rng.range(-60.0, 1980.0), rng.range(-40.0, REGION_H));
        let r = rng.range(90.0, 220.0);
        let col = rng.pick(&["#8792ae", "#4f5a76", "#95a0bc"]);
        let g = c.glow(col);
        c.add(&with(ellipse(x, y, r, r * 0.5, &g), r#"opacity=".5""#));
    }
    let tex = c.dabs(
        "snowt",
        200.0,
        220,
        &["#c4cce0", "#4a5470", "#9ea8c2"],
        8.0,
        1.8,
        6,
    );
    c.add(&with(
        rect(0.0, 0.0, REGION_W, REGION_H, &tex),
        r#"opacity=".4""#,
    ));
    serra(&mut c, &mut rng);
    snow_swells(&mut c);
    let mut l = Layer::default();
    frozen_pond(&mut c, &tr, &mut l, &mut rng);
    gramado_village(&mut c, &tr, &mut l, &mut rng);
    snow_steps(&mut c, &tr);
    steps_props(&mut c, &tr, &mut l);
    chalet(&mut c, &mut l, &mut rng);
    stone_church(&mut c, &mut l);
    natal_luz(&mut c, &mut l);
    gramado_forest(&mut c, &tr, &mut l, &mut rng);
    c.add(&l.draw());
    // the warm breath of the chalet and of the square, then the falling snow
    let warm = c.glow("#ffb060");
    c.add(&with(
        ellipse(500.0, 560.0, 560.0, 360.0, &warm),
        r#"opacity=".2""#,
    ));
    c.add(&with(
        ellipse(1680.0, 840.0, 360.0, 200.0, &warm),
        r#"opacity=".16""#,
    ));
    snowfall(&mut c, &mut rng, 900);
    c.finish()
}

/// Falling snow over the whole region: flakes of three sizes.
fn snowfall(c: &mut Canvas, rng: &mut Rng, k: usize) {
    for (w, op) in [(1.8, 0.55), (2.8, 0.7), (4.2, 0.5)] {
        let mut d = String::new();
        for _ in 0..k / 3 {
            d += &nf!(
                "M{} {}h.1",
                rng.range(0.0, REGION_W),
                rng.range(0.0, REGION_H)
            );
        }
        c.add(&with(
            line(&d, "#eef2fa", w),
            &format!(r#"opacity="{}""#, f(op)),
        ));
    }
}

/// The lie of the land under the snow: long swells whose crests catch the light, the far
/// side of each lost in shade.
fn snow_swells(c: &mut Canvas) {
    let lit = c.linb(
        "swl",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#b8c2da", 0.6),
            (0.5, "#8e9ab8", 0.22),
            (1.0, "#8e9ab8", 0.0),
        ],
    );
    let mut crests = String::new();
    for (x, y, w, h) in [
        (480.0, 806.0, 640.0, 70.0),
        (1650.0, 730.0, 340.0, 46.0),
        (230.0, 1110.0, 340.0, 44.0),
        (1010.0, 1170.0, 290.0, 44.0),
        (1560.0, 1090.0, 380.0, 36.0),
        (300.0, 1320.0, 380.0, 44.0),
        (1090.0, 1480.0, 440.0, 46.0),
        (1760.0, 1530.0, 300.0, 40.0),
        (1010.0, 560.0, 250.0, 44.0),
        (250.0, 1500.0, 330.0, 40.0),
        (840.0, 1330.0, 260.0, 36.0),
    ] {
        let top = nf!(
            "M{} {}Q{} {} {} {}Q{} {} {} {}",
            x - w,
            y,
            x - w * 0.5,
            y - h,
            x,
            y - h,
            x + w * 0.5,
            y - h,
            x + w,
            y
        );
        c.add(&with(
            line(&top, "#3e4864", 16.0),
            r#"opacity=".22" transform="translate(0 -9)""#,
        ));
        c.add(&shape(
            &format!(
                "{top}{}",
                nf!("L{} {}L{} {}Z", x + w, y + h * 1.4, x - w, y + h * 1.4)
            ),
            &lit,
        ));
        crests += &top;
    }
    c.add(&with(line(&crests, "#e8edf6", 2.0), r#"opacity=".5""#));
}

/// The Serra behind the lodge: a far range white with snow, and nearer hills dark with firs,
/// opening where the steps climb through the pass.
fn serra(c: &mut Canvas, rng: &mut Rng) {
    let smooth = |pts: &[(f32, f32)], base: f32| {
        let mut d = nf!("M{} {}L{} {}", pts[0].0, base, pts[0].0, pts[0].1);
        for w in pts.windows(2) {
            let m = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
            d += &nf!("Q{} {} {} {}", w[0].0, w[0].1, m.0, m.1);
        }
        let last = pts[pts.len() - 1];
        d + &nf!("L{} {}L{} {}Z", last.0, last.1, last.0, base)
    };
    // the far range: rounded summits, their right flanks in shade
    let far = [
        (-40.0, 240.0),
        (110.0, 176.0),
        (250.0, 232.0),
        (420.0, 150.0),
        (600.0, 226.0),
        (770.0, 170.0),
        (930.0, 236.0),
        (1100.0, 180.0),
        (1260.0, 246.0),
        (1410.0, 176.0),
        (1560.0, 128.0),
        (1700.0, 204.0),
        (1830.0, 120.0),
        (1970.0, 190.0),
    ];
    let fg = c.lin(
        "sr0",
        (0.0, 110.0),
        (0.0, 400.0),
        &[
            (0.0, "#b6c0d8", 1.0),
            (0.5, "#7e8aa8", 1.0),
            (1.0, "#66728e", 0.0),
        ],
    );
    c.add(&shape(&smooth(&far, 400.0), &fg));
    let mut shade = String::new();
    let mut ribs = String::new();
    for w in far.windows(3) {
        let (a, p, b) = (w[0], w[1], w[2]);
        if p.1 < a.1 && p.1 < b.1 {
            shade += &nf!(
                "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Z",
                p.0 - 4.0,
                p.1 + 14.0,
                p.0 + 40.0,
                p.1 + 30.0,
                b.0,
                b.1 + 30.0,
                b.0 - 50.0,
                b.1 + 130.0,
                p.0 + 10.0,
                p.1 + 90.0,
                p.0 - 4.0,
                p.1 + 14.0
            );
            let dx = rng.range(-70.0, -40.0);
            ribs += &nf!(
                "M{} {}q{} {} {} {}",
                p.0 + dx * 0.3,
                p.1 + 34.0,
                dx * 0.2,
                30.0,
                dx,
                70.0 + rng.range(-10.0, 20.0)
            );
        }
    }
    c.add(&with(shape(&shade, "#4a5674"), r#"opacity=".45""#));
    c.add(&with(line(&ribs, "#4a5674", 1.6), r#"opacity=".22""#));
    // the nearer hills on either side of the pass, their crests bristling with firs
    let hills: [&[(f32, f32)]; 2] = [
        &[
            (-40.0, 330.0),
            (130.0, 296.0),
            (320.0, 338.0),
            (520.0, 290.0),
            (720.0, 334.0),
            (900.0, 296.0),
            (1070.0, 344.0),
            (1190.0, 372.0),
            (1232.0, 430.0),
        ],
        &[
            (1420.0, 420.0),
            (1470.0, 350.0),
            (1590.0, 300.0),
            (1750.0, 336.0),
            (1880.0, 286.0),
            (1970.0, 306.0),
        ],
    ];
    let hg = c.lin(
        "sr1",
        (0.0, 280.0),
        (0.0, 460.0),
        &[
            (0.0, "#44506a", 1.0),
            (0.6, "#56627e", 0.7),
            (1.0, "#5e6a86", 0.0),
        ],
    );
    for pts in hills {
        c.add(&shape(&smooth(pts, 460.0), &hg));
        let mut firs = String::new();
        let mut snow = String::new();
        for w in pts.windows(2) {
            let n = ((w[1].0 - w[0].0) / 13.0).max(1.0) as usize;
            for i in 0..n {
                let t = (i as f32 + rng.range(0.0, 0.8)) / n as f32;
                let (x, y) = (
                    w[0].0 + (w[1].0 - w[0].0) * t,
                    w[0].1 + (w[1].1 - w[0].1) * t + rng.range(2.0, 22.0),
                );
                let h = rng.range(15.0, 26.0);
                firs += &nf!(
                    "M{} {}l{} {}l{} {}Z",
                    x - h * 0.3,
                    y,
                    h * 0.3,
                    -h,
                    h * 0.3,
                    h
                );
                snow += &nf!(
                    "M{} {}l{} {}",
                    x - h * 0.16,
                    y - h * 0.5,
                    h * 0.16,
                    -h * 0.5
                );
            }
        }
        c.add(&shape(&firs, "#27323f"));
        c.add(&with(line(&snow, "#c9d1e2", 1.5), r#"opacity=".7""#));
    }
}

/// The frozen lake below the lodge, ringed by a snow-capped fence, a boathouse and lamps,
/// the ice scored by skates.
fn frozen_pond(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let ice = c.lin(
        "ice",
        (0.0, 1140.0),
        (0.0, 1480.0),
        &[
            (0.0, "#8ea0bc", 1.0),
            (0.5, "#5e7290", 1.0),
            (1.0, "#43546e", 1.0),
        ],
    );
    let shore = "M1130 1240C1150 1160 1300 1130 1460 1140C1640 1150 1780 1200 1790 1290C1800 1380 1700 1460 1540 1470C1380 1480 1220 1460 1160 1400C1120 1360 1116 1300 1130 1240Z";
    c.add(&with(
        shape(shore, "#3a445a"),
        r#"transform="translate(0 6)""#,
    ));
    c.add(&shape(shore, &ice));
    // the swept rink, the loops and eights the skaters cut, cracks, the sheen of the lamps
    c.add(&with(
        ellipse(1450.0, 1300.0, 250.0, 108.0, "#a8b8d0"),
        r#"opacity=".22""#,
    ));
    c.add(&with(
        ellipse(1450.0, 1300.0, 250.0, 108.0, "none"),
        r##"stroke="#dfe6f2" stroke-width="5" opacity=".4""##,
    ));
    let mut loops = String::new();
    for (x, y, r) in [
        (1330.0, 1280.0, 46.0),
        (1420.0, 1284.0, 44.0),
        (1540.0, 1320.0, 54.0),
        (1620.0, 1290.0, 36.0),
        (1380.0, 1350.0, 40.0),
        (1480.0, 1250.0, 30.0),
    ] {
        loops += &nf!(
            "M{} {}a{} {} 0 1 0 {} 0a{} {} 0 1 0 {} 0",
            x - r,
            y,
            r,
            r * 0.42,
            r * 2.0,
            r,
            r * 0.42,
            -r * 2.0
        );
    }
    c.add(&with(line(&loops, "#e4ecf6", 1.3), r#"opacity=".5""#));
    let mut marks = String::new();
    for _ in 0..14 {
        let (x, y) = (rng.range(1220.0, 1700.0), rng.range(1200.0, 1420.0));
        marks += &nf!(
            "M{} {}q{} {} {} {}",
            x,
            y,
            rng.range(20.0, 60.0),
            rng.range(-20.0, 20.0),
            rng.range(60.0, 140.0),
            rng.range(-14.0, 14.0)
        );
    }
    c.add(&with(line(&marks, "#d4dcea", 1.2), r#"opacity=".4""#));
    let sheen = c.radb(
        "icesh",
        0.5,
        0.5,
        &[(0.0, "#e4ecf6", 0.5), (1.0, "#e4ecf6", 0.0)],
    );
    c.add(&ellipse(1440.0, 1250.0, 220.0, 70.0, &sheen));
    c.add(&with(line(shore, "#dfe4ee", 6.0), r#"opacity=".7""#));
    // snow shovelled into banks along the near shore
    let mut banks = String::new();
    for i in 0..26 {
        let a = (198.0 - i as f32 * 8.4).to_radians();
        let (x, y) = (1458.0 + 352.0 * a.cos(), 1304.0 + 186.0 * a.sin());
        if y > 1330.0 {
            let r = rng.range(12.0, 22.0);
            banks += &blob(rng, x, y, r, 0.5, 7, 0.25);
        }
    }
    c.add(&with(
        shape(&banks, "#7e8aa6"),
        r#"transform="translate(2 4)""#,
    ));
    c.add(&shape(&banks, "#dfe5f0"));
    // the boathouse on the shore, closed for the winter, its window lit, and its jetty
    c.add(&with(
        band("M1664 1306H1800", "#1e2636", 20.0),
        r#"opacity=".45" transform="translate(3 7)""#,
    ));
    c.add(&band("M1664 1306H1800", "#6a5240", 20.0));
    c.add(&with(
        band("M1664 1306H1800", "#3e2e24", 20.0),
        r#"stroke-dasharray="1.4 8""#,
    ));
    c.add(&line("M1668 1297H1798", "#eef2f8", 3.4));
    c.add(&line(
        "M1666 1316v9M1712 1316v9M1758 1316v9",
        "#2e241c",
        3.6,
    ));
    let mut b = ground_shadow(1790.0, 1230.0, 60.0, 10.0, 0.3);
    b += &gable_house(c, rng, 1760.0, 1226.0, 70.0, 40.0, 40.0, "#7a5a44", 1.0);
    l.put(1226.0, b);
    // fence around the lake, snow on every rail
    let mut posts = Vec::new();
    for i in 0..28 {
        let a = (200.0 - i as f32 * 8.0).to_radians();
        posts.push((1462.0 + 372.0 * a.cos(), 1308.0 + 210.0 * a.sin()));
    }
    let posts: Vec<(f32, f32)> = posts
        .into_iter()
        .filter(|p| tr.dist(p.0, p.1) > 90.0 && p.1 > 1290.0)
        .collect();
    l.put(1500.0, fence(&posts));
    // lamps by the lake, a sled left on the bank, a snowman keeping watch
    for (x, y) in [
        (1180.0, 1436.0),
        (1800.0, 1400.0),
        (1250.0, 1150.0),
        (1660.0, 1150.0),
    ] {
        let pool = light_pool(c, x, y, 90.0, "#ffc070", 0.5);
        c.add(&pool);
        let lp = lantern_post(c, x, y, 70.0);
        l.put(y, lp);
    }
    l.put(1196.0, snowman(1190.0, 1196.0, 1.0));
    l.put(1170.0, sled(1560.0, 1170.0));
}

/// A wooden sled left in the snow, its rope trailing.
fn sled(x: f32, y: f32) -> String {
    let mut s = ground_shadow(x + 4.0, y + 1.0, 24.0, 4.0, 0.3);
    s += &line(
        &nf!(
            "M{} {}h34q6 0 8 -7M{} {}h34q6 0 8 -7",
            x - 20.0,
            y,
            x - 16.0,
            y - 5.0
        ),
        "#3a2a1e",
        1.8,
    );
    s += &shape(&nf!("M{} {}h32l4 -5h-32Z", x - 18.0, y - 6.0), "#8a5a34");
    s += &line(&nf!("M{} {}h30", x - 15.0, y - 9.0), "#b8322e", 1.6);
    s += &with(
        line(&nf!("M{} {}q10 6 22 2", x + 22.0, y - 10.0), "#d8c8a0", 1.0),
        r#"opacity=".8""#,
    );
    s
}

/// A snowman: three balls of snow, coal eyes, a carrot, a red scarf and an old hat.
fn snowman(x: f32, y: f32, s: f32) -> String {
    let b = format!(
        r##"<ellipse cx="6" cy="1" rx="20" ry="5" fill="#000" opacity=".3"/><circle cx="0" cy="-13" r="14" fill="#dfe5f0"/><circle cx="-3" cy="-16" r="10" fill="#f2f5fa"/><circle cx="0" cy="-33" r="10" fill="#dfe5f0"/><circle cx="-2" cy="-35" r="7" fill="#f2f5fa"/><circle cx="0" cy="-48" r="7.5" fill="#e8edf5"/><path d="M-9 -41q9 5 18 0l-1 4q-8 4 -16 0Z" fill="#b8322e"/><path d="M6 -38l3 12l5 -1l-4 -12Z" fill="#9a2622"/><path d="M-2.6 -49.5h.1M3 -49.5h.1M-1 -30h.1M-1 -22h.1" stroke="#1a1a20" stroke-width="2.2" stroke-linecap="round"/><path d="M0 -47l9 2l-9 1Z" fill="#e8843a"/><path d="M-8 -54h16l-2 -3h-12ZM-5 -57h10v-9h-10Z" fill="#2a2630"/><path d="M-12 -34l-12 -8M12 -34l12 -9" stroke="#3a2c22" stroke-width="1.6" stroke-linecap="round"/>"##
    );
    place(x, y, 0.0, s, &b)
}

/// A wooden rail fence through `pts`, a cap of snow on each rail and post.
fn fence(pts: &[(f32, f32)]) -> String {
    let mut posts = String::new();
    for p in pts {
        posts += &nf!("M{} {}v{}", p.0, p.1, -22.0);
    }
    let rail = |dy: f32| polyline(&pts.iter().map(|p| (p.0, p.1 - dy)).collect::<Vec<_>>());
    let mut s = line(&rail(8.0), "#3a2c22", 3.0);
    s += &line(&rail(17.0), "#3a2c22", 3.0);
    s += &line(&posts, "#2e221a", 4.0);
    s += &with(line(&rail(19.0), "#e8ecf4", 2.4), "");
    s += &with(line(&rail(10.0), "#e8ecf4", 2.0), r#"opacity=".8""#);
    let mut caps = String::new();
    for p in pts {
        caps += &nf!("M{} {}h.1", p.0, p.1 - 23.0);
    }
    s += &line(&caps, "#f0f3f8", 5.4);
    s
}

/// A lantern on a wooden post, glowing warm over the snow.
fn lantern_post(c: &mut Canvas, x: f32, y: f32, h: f32) -> String {
    let g = c.glow("#ffb860");
    let top = y - h;
    note(
        y,
        Life::Lamp {
            x: x + 6.0,
            y: top + 18.0,
            r: h * 0.5,
            fire: false,
        },
    );
    let mut s = ground_shadow(x + 4.0, y + 1.0, 9.0, 3.0, 0.35);
    s += &rect(x - 2.5, top + 10.0, 5.0, h - 10.0, "#3a2a1e");
    s += &line(&nf!("M{} {}h{}", x - 2.5, top + 12.0, 9.0), "#3a2a1e", 2.0);
    s += &circle(x + 6.0, top + 10.0, h * 0.9, &g);
    s += &rect(x + 1.0, top + 12.0, 10.0, 12.0, "#ffd890");
    s += &with(
        rect(x + 1.0, top + 12.0, 10.0, 12.0, "none"),
        r##"stroke="#2a2018" stroke-width="1.6""##,
    );
    s += &shape(&nf!("M{} {}h14l-7 -7Z", x - 1.0, top + 12.0), "#2a2018");
    s += &line(&nf!("M{} {}h14", x - 1.0, top + 10.0), "#eef2f8", 2.2);
    s += &line(&nf!("M{} {}h6", x - 3.0, top + 9.0), "#eef2f8", 3.0);
    s
}

/// A front-gabled house of the German settlers: stone footing, half-timbered gable, steep
/// snow-covered roof, lit windows with shutters.
#[allow(clippy::too_many_arguments)]
fn gable_house(
    c: &mut Canvas,
    rng: &mut Rng,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    d: f32,
    timber: &str,
    lit: f32,
) -> String {
    let (x0, x1, top) = (x - w / 2.0, x + w / 2.0, y - h);
    let apex = top - w * 0.62;
    let sk = (960.0 - x) * d / 1600.0;
    let ov = w * 0.08;
    let plaster = "#c9c2b6";
    let mut s = ground_shadow(x + w * 0.2, y + 3.0, w * 0.7, 9.0, 0.35);
    // side wall toward the centre, in shade
    if sk.abs() > 1.0 {
        let xs = if sk < 0.0 { x0 } else { x1 };
        s += &shape(
            &poly(&[(xs, y), (xs, top), (xs + sk, top - d), (xs + sk, y - d)]),
            "#6a6670",
        );
    }
    let wall = c.linb(
        "gw",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#a8a6ac", 1.0), (1.0, "#8a8690", 1.0)],
    );
    s += &rect(x0, top, w, h, &wall);
    s += &rect(x0, y - h * 0.3, w, h * 0.3, "#6e6c72");
    let mut stones = String::new();
    let mut yy = y - h * 0.3 + 5.0;
    while yy < y {
        stones += &nf!("M{} {}h{}", x0, yy, w);
        yy += 6.0;
    }
    s += &with(line(&stones, "#4e4c54", 0.8), r#"opacity=".7""#);
    // timber frame of the upper storey and the gable
    s += &shape(
        &nf!("M{} {}L{} {}L{} {}Z", x0, top, x, apex + ov, x1, top),
        plaster,
    );
    let mut tim = nf!(
        "M{} {}H{}M{} {}H{}M{} {}V{}M{} {}V{}",
        x0,
        top,
        x1,
        x0,
        y - h * 0.3,
        x1,
        x0,
        top,
        y - h * 0.3,
        x1,
        top,
        y - h * 0.3
    );
    tim += &nf!(
        "M{} {}L{} {}M{} {}L{} {}M{} {}V{}",
        x0 + w * 0.2,
        top,
        x0 + w * 0.36,
        apex + (top - apex) * 0.45,
        x1 - w * 0.2,
        top,
        x1 - w * 0.36,
        apex + (top - apex) * 0.45,
        x,
        top,
        apex + ov + 4.0
    );
    tim += &nf!(
        "M{} {}H{}",
        x0 + w * 0.22,
        top - (top - apex) * 0.42,
        x1 - w * 0.22
    );
    for k in 0..4 {
        let xx = x0 + w * (0.125 + k as f32 * 0.25);
        tim += &nf!("M{} {}V{}", xx, top, y - h * 0.3);
        if k % 2 == 0 {
            tim += &nf!(
                "M{} {}L{} {}",
                xx - w * 0.12,
                top,
                xx + w * 0.12,
                y - h * 0.3
            );
        }
    }
    s += &line(&tim, timber, 2.4);
    // windows: two in the storey, one in the gable
    let warm = c.glow("#ffc060");
    for (wx, wy, ww, wh) in [
        (x0 + w * 0.25, top + h * 0.12, w * 0.16, h * 0.3),
        (x1 - w * 0.25, top + h * 0.12, w * 0.16, h * 0.3),
        (x, top - (top - apex) * 0.3, w * 0.14, w * 0.12),
    ] {
        if rng.next() < lit {
            s += &lit_window(c, wx - ww / 2.0, wy, ww, wh, timber);
            s += &circle(wx, wy + wh / 2.0, ww * 2.4, &warm);
            super::note_window(y, [wx - ww / 2.0, wy, wx + ww / 2.0, wy + wh], true, 3);
        } else {
            s += &rect(wx - ww / 2.0, wy, ww, wh, "#2a2e3e");
            super::note_window(y, [wx - ww / 2.0, wy, wx + ww / 2.0, wy + wh], false, 4);
        }
        s += &rect(wx - ww / 2.0 - ww * 0.4, wy, ww * 0.36, wh, "#5a2a24");
        s += &rect(wx + ww / 2.0 + ww * 0.04, wy, ww * 0.36, wh, "#5a2a24");
        s += &line(
            &nf!("M{} {}h{}", wx - ww * 0.6, wy + wh + 1.0, ww * 1.2),
            "#eef2f8",
            2.0,
        );
    }
    s += &rect(x - w * 0.09, y - h * 0.28, w * 0.18, h * 0.28, "#3a2a20");
    // the steep roof receding, deep in snow
    let lslope = poly(&[
        (x0 - ov, top + 2.0),
        (x, apex),
        (x + sk, apex - d),
        (x0 - ov + sk, top + 2.0 - d),
    ]);
    let rslope = poly(&[
        (x1 + ov, top + 2.0),
        (x, apex),
        (x + sk, apex - d),
        (x1 + ov + sk, top + 2.0 - d),
    ]);
    let (lit_c, shade_c) = ("#c4ccdf", "#8892ae");
    if sk > 0.0 {
        s += &shape(&lslope, lit_c);
        s += &shape(&rslope, shade_c);
    } else {
        s += &shape(&rslope, shade_c);
        s += &shape(&lslope, lit_c);
    }
    // bargeboards under a rim of snow, icicles
    let rake = nf!(
        "M{} {}L{} {}L{} {}",
        x0 - ov,
        top + 2.0,
        x,
        apex,
        x1 + ov,
        top + 2.0
    );
    s += &line(&rake, "#3a2a20", 3.4);
    s += &with(
        line(&rake, "#eef2f8", 2.4),
        r#"transform="translate(0 -2.6)""#,
    );
    let mut ice = String::new();
    let mut xx = x0 - ov + 3.0;
    while xx < x1 + ov - 2.0 {
        let k = 1.0 - ((xx - x).abs() / (w / 2.0 + ov)).min(1.0);
        ice += &nf!(
            "M{} {}v{}",
            xx,
            top + 2.0 + (apex - top - 2.0) * k + 2.0,
            rng.range(3.0, 7.0)
        );
        xx += 5.0;
    }
    s += &with(line(&ice, "#dfe8f4", 1.2), r#"opacity=".8""#);
    s
}

/// Snowy fir, 120 tall: four tiers of dark boughs, each carrying a crest of snow.
fn fir_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("fir{v}"), |_| {
        let mut rng = Rng::new(600 + v as u32);
        let mut s = rect(-3.0, -14.0, 6.0, 14.0, "#2e221a");
        let tiers = 5;
        for i in 0..tiers {
            let k = i as f32 / tiers as f32;
            let yb = -10.0 - k * 92.0;
            let w = 34.0 * (1.0 - k * 0.78);
            let ht = 34.0;
            let j = rng.range(-2.0, 2.0);
            s += &shape(
                &nf!(
                    "M{} {}Q{} {} {} {}Q{} {} {} {}Q{} {} {} {}Z",
                    -w,
                    yb,
                    -w * 0.4 + j,
                    yb - ht * 0.35,
                    0.0,
                    yb - ht,
                    w * 0.4 + j,
                    yb - ht * 0.35,
                    w,
                    yb,
                    0.0,
                    yb + 5.0,
                    -w,
                    yb
                ),
                "#1c2a2c",
            );
            s += &shape(
                &nf!(
                    "M{} {}Q{} {} {} {}L{} {}Q{} {} {} {}Z",
                    -w * 0.95,
                    yb - 1.0,
                    -w * 0.4,
                    yb - ht * 0.3,
                    0.0,
                    yb - ht + 2.0,
                    w * 0.3,
                    yb - ht * 0.55,
                    -w * 0.1,
                    yb - ht * 0.2,
                    -w * 0.95,
                    yb - 1.0
                ),
                "#2c3e3c",
            );
            // snow lying on the bough, heavier on the lit side
            s += &shape(
                &nf!(
                    "M{} {}Q{} {} {} {}Q{} {} {} {}Q{} {} {} {}Z",
                    -w * 0.9,
                    yb - 2.0,
                    -w * 0.5,
                    yb - ht * 0.32,
                    -w * 0.05,
                    yb - ht * 0.62,
                    w * 0.2,
                    yb - ht * 0.45,
                    w * 0.55,
                    yb - 4.0,
                    0.0,
                    yb - 4.0,
                    -w * 0.9,
                    yb - 2.0
                ),
                "#d4dbe9",
            );
            s += &shape(
                &nf!(
                    "M{} {}Q{} {} {} {}L{} {}Z",
                    w * 0.2,
                    yb - 4.0,
                    w * 0.6,
                    yb - 8.0,
                    w * 0.92,
                    yb - 1.0,
                    w * 0.2,
                    yb - 2.0
                ),
                "#9ea8c2",
            );
        }
        s += &shape("M0 -112l-4 8h8Z", "#e4e9f2");
        s
    })
}

/// Araucaria of the Serra, 170 tall: a straight bare trunk carrying, high up, whorls of
/// upturned branches that end in flat dark tufts, together a flat-topped candelabrum, a
/// crust of snow on every tuft.
fn araucaria_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("arc{v}"), |_| {
        let mut rng = Rng::new(700 + v as u32);
        let bark = "#3e3028";
        let mut s = shape("M-3.6 0L-2.2 -138H2.2L3.6 0Z", bark);
        let mut arms = String::new();
        let mut tufts: Vec<(f32, f32, f32)> = Vec::new();
        for (tier, (y, span, k)) in [
            (-112.0f32, 52.0f32, 4usize),
            (-124.0, 70.0, 6),
            (-136.0, 84.0, 7),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..k {
                let a = (i as f32 + 0.5) / k as f32 * 2.0 - 1.0;
                let dx = a * span + rng.range(-3.0, 3.0);
                let ty = -150.0 - tier as f32 * 2.0 - (1.0 - a.abs()) * 6.0 + rng.range(-2.0, 2.0);
                arms += &nf!("M0 {}Q{} {} {} {}", y, dx * 0.75, y + 2.0, dx, ty + 4.0);
                tufts.push((dx, ty, 15.0 - tier as f32 * 1.5));
            }
        }
        s += &line(&arms, bark, 2.0);
        tufts.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (x, y, r) in &tufts {
            s += &ellipse(*x, *y + 1.0, *r, *r * 0.42, "#16241f");
            s += &ellipse(*x - 1.0, *y - 1.0, *r * 0.8, *r * 0.28, "#2a3c36");
            s += &ellipse(*x - 1.5, *y - 3.0, *r * 0.72, *r * 0.2, "#d6dcea");
        }
        s
    })
}

/// A bare deciduous tree in winter (hydrangea hedges and maples of Gramado), its twigs
/// edged with snow.
fn bare_stamp(c: &mut Canvas) -> String {
    c.stamp("bare", |_| {
        let mut rng = Rng::new(808);
        let mut d = String::from("M0 0L1 -40");
        let mut tips = String::new();
        for i in 0..7 {
            let a = (-150.0 + i as f32 * 20.0 + rng.range(-6.0, 6.0)).to_radians();
            let l = rng.range(24.0, 40.0);
            let (bx, by) = (1.0, -36.0 + rng.range(-8.0, 6.0));
            let (tx, ty) = (bx + a.cos() * l, by + a.sin() * l);
            d += &nf!(
                "M{} {}Q{} {} {} {}",
                bx,
                by,
                bx + a.cos() * l * 0.3,
                by + a.sin() * l * 0.7,
                tx,
                ty
            );
            tips += &nf!(
                "M{} {}l{} {}M{} {}l{} {}",
                tx,
                ty,
                -6.0,
                -8.0,
                tx,
                ty,
                7.0,
                -6.0
            );
        }
        let mut s = line(&d, "#3a3030", 2.2);
        s += &line(&tips, "#3a3030", 1.1);
        s += &with(
            line(&d, "#e4e9f2", 0.9),
            r#"opacity=".8" transform="translate(-.6 -1)""#,
        );
        s
    })
}

/// The village of the German and Italian settlers: a hamlet in rows along its lanes below the
/// lodge, and the street under the church.
fn gramado_village(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    // lanes trodden in the snow
    let lanes = "M-10 1062C140 1052 300 1066 470 1092M-10 1262C150 1252 300 1262 430 1280M-10 1452C200 1440 380 1450 560 1470M1250 904C1330 1004 1500 1066 1930 1054M1640 690V800";
    c.add(&line(lanes, "#4c5670", 26.0));
    c.add(&line(lanes, "#7a86a2", 18.0));
    c.add(&with(
        line(lanes, "#aab4cc", 3.0),
        r#"stroke-dasharray="3 9" opacity=".6""#,
    ));
    // the tracks of a sleigh across the fields
    let sleigh = "M470 1092C620 1180 760 1250 900 1250S1060 1130 1110 1100";
    c.add(&with(
        line(sleigh, "#49536e", 2.0),
        r#"opacity=".5" transform="translate(0 -5)""#,
    ));
    c.add(&with(
        line(sleigh, "#49536e", 2.0),
        r#"opacity=".5" transform="translate(0 5)""#,
    ));
    let timbers = ["#3a2a20", "#4a2e22", "#2e2a2a"];
    let spots = [
        (78.0, 1018.0, 1.0),
        (206.0, 1012.0, 0.86),
        (338.0, 1022.0, 1.08),
        (112.0, 1218.0, 1.1),
        (246.0, 1212.0, 0.9),
        (366.0, 1224.0, 0.96),
        (88.0, 1412.0, 0.92),
        (232.0, 1404.0, 1.12),
        (388.0, 1414.0, 0.9),
        (1474.0, 1020.0, 0.94),
        (1596.0, 1014.0, 1.1),
        (1722.0, 1022.0, 0.9),
        (1846.0, 1016.0, 1.04),
        (1886.0, 1150.0, 0.9),
        (760.0, 1436.0, 1.0),
    ];
    for (i, (x, y, k)) in spots.into_iter().enumerate() {
        let s = depth(y) * k;
        let (w, h) = (rng.range(76.0, 92.0) * s, rng.range(44.0, 56.0) * s);
        if !tr.clear(
            x - w / 2.0 - 10.0,
            y - h - w * 0.7 - 30.0,
            x + w / 2.0 + 10.0,
            y + 10.0,
            8.0,
        ) {
            continue;
        }
        let hs = gable_house(c, rng, x, y, w, h, 46.0 * s, timbers[i % 3], 0.7);
        l.put(y, hs);
        let pool = light_pool(c, x, y + 16.0, w * 0.9, "#ffb860", 0.4);
        c.add(&pool);
        // smoke from the chimney
        l.put(
            y - 1.0,
            smoke(x + w * 0.22, y - h - w * 0.45, 70.0 * s, i as f32),
        );
        note(
            y,
            Life::Smoke {
                x: x + w * 0.22,
                y: y - h - w * 0.45,
                k: 0.8 * s,
            },
        );
        // firewood stacked by the door of every other house
        if i % 2 == 0 {
            l.put(y + 1.0, woodpile(x + w * 0.5 + 16.0, y + 1.0));
        }
    }
    // fences along the lanes and fields
    for row in [
        [
            (20.0, 1094.0),
            (90.0, 1090.0),
            (160.0, 1096.0),
            (230.0, 1092.0),
            (300.0, 1098.0),
        ],
        [
            (40.0, 1296.0),
            (110.0, 1292.0),
            (180.0, 1298.0),
            (250.0, 1294.0),
            (320.0, 1300.0),
        ],
        [
            (1420.0, 1090.0),
            (1490.0, 1094.0),
            (1560.0, 1098.0),
            (1630.0, 1096.0),
            (1700.0, 1092.0),
        ],
    ] {
        l.put(row[0].1, fence(&row));
    }
    l.put(1070.0, snowman(420.0, 1070.0, 0.9));
    l.put(1250.0, sled(470.0, 1230.0));
    l.put(1060.0, snowman(1790.0, 1060.0, 0.85));
}

/// Firewood stacked under a cap of snow.
fn woodpile(x: f32, y: f32) -> String {
    let mut s = ground_shadow(x + 4.0, y + 1.0, 18.0, 4.0, 0.3);
    s += &rect(x - 14.0, y - 16.0, 28.0, 16.0, "#4a3424");
    let mut ends = String::new();
    for r in 0..3 {
        for k in 0..5 {
            ends += &nf!(
                "M{} {}h.1",
                x - 11.0 + k as f32 * 5.5 + (r % 2) as f32 * 2.0,
                y - 3.0 - r as f32 * 5.0
            );
        }
    }
    s += &line(&ends, "#b08a5a", 4.2);
    s += &line(&ends, "#7a5a38", 1.4);
    s += &line(&nf!("M{} {}h28", x - 14.0, y - 17.0), "#eef2f8", 4.0);
    s
}

/// A plume of chimney smoke drifting up and to the right.
fn smoke(x: f32, y: f32, h: f32, seed: f32) -> String {
    let sway = if (seed as u32).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    let mut s = String::new();
    for (k, op) in [(1.0, 0.18), (0.7, 0.24), (0.45, 0.3)] {
        let hh = h * (0.6 + 0.4 * k) * 1.4;
        s += &with(
            shape(
                &nf!(
                    "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
                    x - 3.0,
                    y,
                    x - 10.0 * k * sway,
                    y - hh * 0.4,
                    x + 30.0 * k,
                    y - hh * 0.7,
                    x + 24.0 * k + 10.0,
                    y - hh,
                    x + 34.0 * k,
                    y - hh * 0.6,
                    x + 10.0 * sway,
                    y - hh * 0.4,
                    x + 3.0,
                    y
                ),
                "#c4cad8",
            ),
            &format!(r#"opacity="{}""#, f(op)),
        );
    }
    s
}

/// A pattern tile of irregular flagstones laid in courses: stones in `cols` over a joint
/// color `joint`, `size` units square. Returns the pattern's url.
fn flagstones(
    c: &mut Canvas,
    name: &str,
    size: f32,
    rows: usize,
    joint: &str,
    cols: &[&str],
    seed: u32,
) -> String {
    let (joint, cols): (String, Vec<String>) = (
        joint.to_string(),
        cols.iter().map(|s| s.to_string()).collect(),
    );
    c.def(name, |id| {
        let mut rng = Rng::new(seed);
        let rh = size / rows as f32;
        let mut t = rect(0.0, 0.0, size, size, &joint);
        for r in 0..rows {
            let y0 = r as f32 * rh;
            let mut x = -rng.range(0.0, rh);
            while x < size {
                let w = rng.range(rh * 0.9, rh * 1.8);
                let g = 1.6;
                let j = |rng: &mut Rng| rng.range(-1.2, 1.2);
                let pts = [(x + g + j(&mut rng), y0 + g + j(&mut rng)), (x + w - g + j(&mut rng), y0 + g + j(&mut rng)), (x + w - g + j(&mut rng), y0 + rh - g + j(&mut rng)), (x + g + j(&mut rng), y0 + rh - g + j(&mut rng))];
                let col = &cols[(rng.next() * cols.len() as f32) as usize % cols.len()];
                // repeat across the tile edge so the pattern tiles seamlessly
                for dx in [-size, 0.0, size] {
                    if x + w + dx > 0.0 && x + dx < size {
                        t += &shape(&poly(&pts.map(|p| (p.0 + dx, p.1))), col);
                    }
                }
                x += w;
            }
        }
        format!(r#"<pattern id="{id}" patternUnits="userSpaceOnUse" width="{s}" height="{s}">{t}</pattern>"#, s = f(size))
    })
}

/// Snowy stone steps and flagstones: a stone kerb under drifts, flags with snow in their
/// joints, steps with snowy nosings, and round landings swept clear around a granite rose.
fn snow_steps(c: &mut Canvas, tr: &Track) {
    let d = path_d(6);
    let mut rng = Rng::new(66);
    // flagstones of grey basalt with snow in the joints
    let flags = flagstones(
        c,
        "flag",
        120.0,
        5,
        "#a8b2c8",
        &["#55596a", "#5f6372", "#4c5060", "#686a76", "#5a5c66"],
        66,
    );
    c.add(&with(line(&d, "#232a3a", 146.0), r#"opacity=".45""#));
    c.add(&line(&d, "#363b48", 122.0));
    c.add(&line(&d, "#4e525e", 114.0));
    c.add(&line(&d, &flags, 102.0));
    let sheen = c.lin(
        "ssh",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[(0.0, "#8a96b8", 0.2), (1.0, "#2a3048", 0.25)],
    );
    c.add(&line(&d, &sheen, 102.0));
    // steps: dark risers and snowy nosings, on the steep stretches
    for (t0, t1) in [(0.0, 0.14), (0.18, 0.3), (0.62, 0.74), (0.82, 1.0)] {
        let seg = polyline(&tr.side_pts(t0, t1, 0.0));
        c.add(&with(
            band(&seg, "#22262e", 100.0),
            r#"stroke-dasharray="6 24" opacity=".4""#,
        ));
        c.add(&with(
            band(&seg, "#dfe5f0", 100.0),
            r#"stroke-dasharray="1.6 28.4" stroke-dashoffset="-6" opacity=".5""#,
        ));
    }
    // drifts heaped along both edges, in soft irregular mounds
    let mut drifts = String::new();
    for _ in 0..260 {
        let t = rng.next();
        let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let (x, y) = tr.side_pt(t, side * rng.range(50.0, 58.0));
        if tr.stop_dist(x, y) > 70.0 {
            let r = rng.range(5.0, 12.0);
            drifts += &blob(&mut rng, x, y, r, 0.6, 6, 0.25);
        }
    }
    let drift = c.id("drift");
    c.defs += &format!(r#"<path id="{drift}" d="{drifts}"/>"#);
    c.add(&format!(r##"<use href="#{drift}" fill="#8e98b4"/><use href="#{drift}" fill="#dde3ee" transform="translate(-1 -2.5)"/>"##));
    let mut patches = String::new();
    for _ in 0..90 {
        let t = rng.next();
        let (x, y) = tr.side_pt(t, rng.range(-44.0, 44.0));
        if tr.stop_dist(x, y) > 90.0 {
            let r = rng.range(6.0, 14.0);
            patches += &blob(&mut rng, x, y, r, 0.6, 6, 0.3);
        }
    }
    c.add(&with(shape(&patches, "#ccd4e4"), r#"opacity=".7""#));
    // landings: swept flagstones round a granite compass rose, a ring of snow around
    let rose = c.id("rose");
    let mut pts = String::new();
    for i in 0..8 {
        let a = (i as f32 * 45.0).to_radians();
        let r = if i % 2 == 0 { 66.0 } else { 52.0 };
        let (b0, b1) = (a - 0.22, a + 0.22);
        pts += &poly(&[
            (40.0 * b0.cos(), 40.0 * b0.sin()),
            (r * a.cos(), r * a.sin()),
            (40.0 * b1.cos(), 40.0 * b1.sin()),
        ]);
    }
    c.defs += &format!(
        r##"<g id="{rose}"><circle r="74" fill="none" stroke="#3e4250" stroke-width="5"/><circle r="40" fill="none" stroke="#3e4250" stroke-width="4"/><path d="{pts}" fill="#8a8e98" stroke="#3e4250" stroke-width="1.4"/></g>"##
    );
    for (x, y) in tr.stops {
        c.add(&with(
            circle(x, y + 5.0, 92.0, "#232a3a"),
            r#"opacity=".4""#,
        ));
        c.add(&circle(x, y, 88.0, "#cfd6e4"));
        c.add(&circle(x, y, 82.0, "#363b48"));
        c.add(&circle(x, y, 78.0, &flags));
        c.add(&format!(
            r##"<use href="#{rose}" x="{}" y="{}"/>"##,
            f(x),
            f(y)
        ));
        let lit = c.radb(
            "lsh6",
            0.45,
            0.4,
            &[
                (0.0, "#ffd8a0", 0.18),
                (0.7, "#3a4460", 0.05),
                (1.0, "#262c40", 0.4),
            ],
        );
        c.add(&circle(x, y, 88.0, &lit));
    }
}

/// The wooden handrail beside the steps and the lanterns that light them.
fn steps_props(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    let mut pts = tr.side_pts(0.0, 1.0, 66.0);
    for p in pts.iter_mut() {
        for s in tr.stops {
            let (dx, dy) = (p.0 - s.0, p.1 - s.1);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 98.0 {
                *p = (s.0 + dx / d * 98.0, s.1 + dy / d * 98.0);
            }
        }
    }
    let posts: Vec<(f32, f32)> = pts.iter().step_by(6).copied().collect();
    c.add(&fence(&posts));
    for (i, t) in tr.every(0.04, 0.97, 150.0, 120.0).into_iter().enumerate() {
        let off = if i % 2 == 0 { -70.0 } else { 74.0 };
        let (x, y) = tr.side_pt(t, off);
        if !tr.clear(x - 4.0, y - 74.0, x + 12.0, y - 16.0, -8.0) {
            continue;
        }
        let pool = light_pool(c, x, y + 2.0, 100.0, "#ffbe70", 0.6);
        c.add(&pool);
        let lp = lantern_post(c, x, y, 70.0);
        l.put(y, lp);
    }
}

/// Firs and araucarias in woods about the lodge and over the hills, bare trees in the village.
fn gramado_forest(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let firs = [fir_stamp(c, 0), fir_stamp(c, 1), fir_stamp(c, 2)];
    let arcs = [araucaria_stamp(c, 0), araucaria_stamp(c, 1)];
    let bare = bare_stamp(c);
    // kept clear: the lodge and its yard, the lake, the church and its square, the hamlets
    let busy: [(f32, f32, f32, f32); 7] = [
        (120.0, 150.0, 900.0, 900.0),
        (1110.0, 1120.0, 1830.0, 1490.0),
        (1420.0, 160.0, 1930.0, 1070.0),
        (0.0, 890.0, 440.0, 1070.0),
        (0.0, 1100.0, 440.0, 1270.0),
        (0.0, 1300.0, 470.0, 1460.0),
        (700.0, 1330.0, 830.0, 1450.0),
    ];
    let free = |x: f32, y: f32| {
        !busy
            .iter()
            .any(|b| x > b.0 && x < b.2 && y > b.1 && y < b.3)
    };
    let groves = [
        (50.0, 560.0, 90.0, 12),
        (30.0, 800.0, 100.0, 10),
        (980.0, 360.0, 150.0, 16),
        (1000.0, 660.0, 120.0, 12),
        (1150.0, 500.0, 90.0, 6),
        (990.0, 1300.0, 130.0, 12),
        (1890.0, 1320.0, 100.0, 9),
        (700.0, 1210.0, 100.0, 7),
        (1460.0, 1560.0, 200.0, 12),
        (560.0, 940.0, 90.0, 6),
        (1500.0, 420.0, 70.0, 5),
        (900.0, 1500.0, 130.0, 8),
    ];
    for (gi, (gx, gy, gr, k)) in groves.into_iter().enumerate() {
        for i in 0..k * 2 {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let r = gr * rng.next().sqrt();
            let (x, y) = (gx + r * a.cos(), gy + r * a.sin() * 0.7);
            let s = depth(y) * rng.range(0.8, 1.15);
            let ara = (i + gi) % 4 == 0;
            let (hw, hh) = if ara {
                (80.0 * s, 175.0 * s)
            } else {
                (36.0 * s, 120.0 * s)
            };
            if !free(x, y) || !tr.clear(x - hw, y - hh, x + hw, y + 4.0, 4.0) {
                continue;
            }
            let id = if ara { &arcs[i % 2] } else { &firs[i % 3] };
            l.put(
                y,
                tree(id, x, y, s, i % 2 == 0, if ara { 50.0 } else { 34.0 }),
            );
        }
    }
    for (x, y) in [
        (150.0, 1090.0),
        (290.0, 1290.0),
        (430.0, 1340.0),
        (40.0, 1330.0),
        (1380.0, 1080.0),
        (1930.0, 1090.0),
        (620.0, 1120.0),
    ] {
        if tr.clear(x - 40.0, y - 70.0, x + 40.0, y, 4.0) {
            l.put(y, tree(&bare, x, y, depth(y), x > 300.0, 24.0));
        }
    }
}

/// The stone church with its tall spire (the Matriz of Gramado), its rose window lit.
fn stone_church(c: &mut Canvas, l: &mut Layer) {
    let (x, y) = (1640.0, 700.0);
    let stone = c.lin(
        "chst",
        (0.0, 300.0),
        (0.0, y),
        &[(0.0, "#7a7a84", 1.0), (1.0, "#585862", 1.0)],
    );
    let side = "#4a4a54";
    let warm = c.glow("#ffc070");
    let mut s = ground_shadow(x + 40.0, y + 6.0, 160.0, 20.0, 0.35);
    // nave seen from the front, receding toward the centre of the map
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            x - 90.0,
            y,
            x - 90.0,
            y - 150.0,
            x - 150.0,
            y - 260.0,
            x - 150.0,
            y - 110.0
        ),
        side,
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            x - 90.0,
            y - 150.0,
            x,
            y - 250.0,
            x - 60.0,
            y - 360.0,
            x - 150.0,
            y - 260.0
        ),
        "#b4bccf",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 90.0,
            y - 150.0,
            x,
            y - 250.0,
            x + 90.0,
            y - 150.0
        ),
        &stone,
    );
    s += &rect(x - 90.0, y - 150.0, 180.0, 150.0, &stone);
    let mut courses = String::new();
    for i in 1..14 {
        courses += &nf!("M{} {}h{}", x - 90.0, y - i as f32 * 11.0, 180.0);
    }
    s += &with(line(&courses, "#3e3e48", 0.8), r#"opacity=".5""#);
    // rose window and lancets glowing
    s += &circle(x, y - 175.0, 30.0, &warm);
    s += &circle(x, y - 175.0, 16.0, "#ffcf80");
    s += &with(
        circle(x, y - 175.0, 16.0, "none"),
        r##"stroke="#3e3e48" stroke-width="3""##,
    );
    let mut tr = String::new();
    for i in 0..8 {
        let a = (i as f32 * 45.0).to_radians();
        tr += &nf!(
            "M{} {}L{} {}",
            x,
            y - 175.0,
            x + 16.0 * a.cos(),
            y - 175.0 + 16.0 * a.sin()
        );
    }
    s += &line(&tr, "#3e3e48", 1.6);
    for dx in [-60.0, 60.0] {
        s += &shape(
            &nf!(
                "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
                x + dx - 9.0,
                y - 30.0,
                y - 100.0,
                9.0,
                12.0,
                18.0,
                y - 30.0
            ),
            "#ffd08a",
        );
        s += &circle(x + dx, y - 70.0, 30.0, &warm);
    }
    s += &shape(
        &nf!(
            "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
            x - 18.0,
            y,
            y - 70.0,
            18.0,
            20.0,
            36.0,
            y
        ),
        "#2a2220",
    );
    s += &shape(
        &nf!(
            "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
            x - 12.0,
            y,
            y - 62.0,
            12.0,
            14.0,
            24.0,
            y
        ),
        "#ffcc80",
    );
    s += &circle(x, y - 40.0, 60.0, &warm);
    // snow on the roof edges and the ledges
    s += &with(
        line(
            &nf!(
                "M{} {}L{} {}L{} {}",
                x - 94.0,
                y - 148.0,
                x,
                y - 252.0,
                x + 94.0,
                y - 148.0
            ),
            "#eef2f8",
            4.0,
        ),
        "",
    );
    s += &line(
        &nf!(
            "M{} {}h{}M{} {}h{}",
            x - 90.0,
            y - 110.0,
            180.0,
            x - 90.0,
            y - 1.0,
            180.0
        ),
        "#dfe5f0",
        3.0,
    );
    // tower and spire, rising from the front
    let (tx, tw) = (x, 50.0);
    s += &rect(tx - tw / 2.0, y - 330.0, tw, 80.0, &stone);
    s += &shape(
        &nf!(
            "M{} {}V{}a{} {} 0 0 1 {} 0V{}Z",
            tx - 8.0,
            y - 262.0,
            y - 300.0,
            8.0,
            10.0,
            16.0,
            y - 262.0
        ),
        "#ffd08a",
    );
    s += &circle(tx, y - 285.0, 26.0, &warm);
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            tx - tw / 2.0 - 4.0,
            y - 330.0,
            tx,
            y - 520.0,
            tx + tw / 2.0 + 4.0,
            y - 330.0
        ),
        "#5a5a66",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            tx,
            y - 520.0,
            tx + tw / 2.0 + 4.0,
            y - 330.0,
            tx + 6.0,
            y - 330.0
        ),
        "#3e3e4a",
    );
    s += &with(
        line(
            &nf!(
                "M{} {}L{} {}",
                tx - tw / 2.0 - 4.0,
                y - 331.0,
                tx,
                y - 520.0
            ),
            "#e4e9f2",
            2.4,
        ),
        r#"opacity=".85""#,
    );
    s += &line(
        &nf!(
            "M{} {}v{}M{} {}h{}",
            tx,
            y - 520.0,
            -24.0,
            tx - 7.0,
            y - 534.0,
            14.0
        ),
        "#c9a24a",
        2.2,
    );
    l.put(y, s);
}

/// A stall of the Christmas market: a wooden booth, its counter lit, under a striped canopy
/// laden with snow.
fn market_stall(c: &mut Canvas, x: f32, y: f32, col: &str) -> String {
    let warm = c.glow("#ffc070");
    let mut s = ground_shadow(x + 6.0, y + 2.0, 40.0, 7.0, 0.3);
    s += &ellipse(x, y - 22.0, 52.0, 36.0, &warm);
    s += &rect(x - 30.0, y - 42.0, 60.0, 42.0, "#4a3424");
    s += &rect(x - 25.0, y - 37.0, 50.0, 20.0, "#ffd08a");
    s += &rect(x - 25.0, y - 37.0, 50.0, 6.0, "#e9a74e");
    s += &rect(x - 31.0, y - 18.0, 62.0, 4.0, "#7a5a3c");
    s += &with(
        line(&nf!("M{} {}h44", x - 22.0, y - 21.0), "#b8322e", 4.0),
        r#"stroke-dasharray=".1 7""#,
    );
    s += &with(
        line(&nf!("M{} {}h40", x - 18.5, y - 21.0), "#f2e6c8", 4.0),
        r#"stroke-dasharray=".1 7""#,
    );
    s += &shape(
        &poly(&[
            (x - 38.0, y - 42.0),
            (x + 38.0, y - 42.0),
            (x + 30.0, y - 64.0),
            (x - 30.0, y - 64.0),
        ]),
        col,
    );
    let mut stripes = String::new();
    for i in 0..4 {
        let (b, t) = (x - 38.0 + i as f32 * 19.0, x - 30.0 + i as f32 * 15.0);
        stripes += &poly(&[
            (b, y - 42.0),
            (b + 9.5, y - 42.0),
            (t + 7.5, y - 64.0),
            (t, y - 64.0),
        ]);
    }
    s += &shape(&stripes, "#ece6d8");
    s += &line(&nf!("M{} {}h60", x - 30.0, y - 65.0), "#eef2f8", 5.0);
    s += &with(
        line(&nf!("M{} {}h76", x - 38.0, y - 41.0), "#eef2f8", 2.4),
        r#"stroke-dasharray="7 4""#,
    );
    s
}

/// The square under the church at Christmas: swept cobbles, the great fir hung with lights
/// under its star, strings of lamps to the posts about it, and the stalls of the market.
fn natal_luz(c: &mut Canvas, l: &mut Layer) {
    let (sx, sy) = (1650.0, 812.0);
    c.add(&with(
        ellipse(sx, sy + 5.0, 232.0, 66.0, "#232a3a"),
        r#"opacity=".4""#,
    ));
    c.add(&ellipse(sx, sy, 228.0, 62.0, "#cfd6e4"));
    let flags = flagstones(
        c,
        "flag",
        120.0,
        5,
        "#a8b2c8",
        &["#55596a", "#5f6372", "#4c5060", "#686a76", "#5a5c66"],
        66,
    );
    c.add(&ellipse(sx, sy, 220.0, 56.0, &flags));
    let lit = c.radb(
        "sq6",
        0.62,
        0.5,
        &[
            (0.0, "#ffd8a0", 0.34),
            (0.6, "#3a4460", 0.05),
            (1.0, "#262c40", 0.4),
        ],
    );
    c.add(&ellipse(sx, sy, 220.0, 56.0, &lit));
    // the tree
    let (tx, ty, k) = (1800.0, 846.0, 1.9);
    let fir = fir_stamp(c, 1);
    let warm = c.glow("#ffd080");
    let mut t = ground_shadow(tx + 20.0, ty + 4.0, 70.0, 14.0, 0.35);
    t += &ellipse(tx, ty - 110.0, 120.0, 150.0, &warm);
    t += &use_at(&fir, tx, ty, k, false);
    let cols = ["#ffd86a", "#ff6a5a", "#7ad0ff", "#ffe9b0", "#9af0a0"];
    let mut bulbs = vec![String::new(); cols.len()];
    let mut n = 0;
    for i in 0..5 {
        let q = i as f32 / 5.0;
        let (yb, w) = ((-10.0 - q * 92.0) * k, 34.0 * (1.0 - q * 0.78) * k);
        for j in 0..(7 - i) {
            let u = (j as f32 + 0.5) / (7 - i) as f32 * 2.0 - 1.0;
            bulbs[n % cols.len()] += &nf!(
                "M{} {}h.1",
                tx + u * w * 0.86,
                ty + yb - 5.0 * k - (1.0 - u * u) * 9.0 * k
            );
            n += 1;
        }
    }
    for (i, d) in bulbs.iter().enumerate() {
        t += &with(line(d, cols[i], 9.0), r#"opacity=".3""#);
        t += &line(d, cols[i], 3.6);
    }
    let top = (tx, ty - 116.0 * k);
    t += &circle(top.0, top.1, 26.0, &warm);
    t += &shape(&star(top.0, top.1, 11.0, 4.6, 5, -90.0), "#ffe9a0");
    l.put(ty, t);
    note(
        ty,
        Life::Lamp {
            x: top.0,
            y: top.1,
            r: 26.0,
            fire: false,
        },
    );
    note(
        ty,
        Life::Sway {
            b: [tx - 60.0, ty - 220.0, tx + 60.0, ty],
            k: 0.3,
        },
    );
    // strings of lamps from the top of the tree to the posts about the square
    for (px, py) in [(1690.0, 866.0), (1908.0, 850.0), (1716.0, 782.0)] {
        let post = lantern_post(c, px, py, 70.0);
        l.put(py, post);
        let (a, b) = (top, (px + 6.0, py - 62.0));
        let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + 46.0);
        let mut s = with(
            line(
                &nf!("M{} {}Q{} {} {} {}", a.0, a.1, m.0, m.1, b.0, b.1),
                "#2a2630",
                0.9,
            ),
            r#"opacity=".8""#,
        );
        let mut dots = String::new();
        for i in 1..9 {
            let (p, _) = quad(a, m, b, i as f32 / 9.0);
            dots += &nf!("M{} {}h.1", p.0, p.1 + 2.0);
        }
        s += &with(line(&dots, "#ffcf70", 8.0), r#"opacity=".25""#);
        s += &line(&dots, "#ffeab8", 2.8);
        l.put(ty + 1.0, s);
    }
    // the market
    for (x, y, col) in [
        (1478.0, 826.0, "#a83a34"),
        (1552.0, 850.0, "#2f6a52"),
        (1500.0, 790.0, "#2f5a86"),
    ] {
        l.put(y, market_stall(c, x, y, col));
    }
    let pool = light_pool(c, 1520.0, 850.0, 120.0, "#ffc070", 0.5);
    c.add(&pool);
}

/// The Mountain Lodge: a great half-timbered chalet with a steep snow-laden roof, a carved
/// balcony, glowing windows, smoking chimneys, firewood stacked under the eaves and a lit
/// porch facing the steps.
fn chalet(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let base = 770.0;
    let warm = c.glow("#ffb860");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let plaster = c.lin(
        "pl6",
        (0.0, 300.0),
        (0.0, base),
        &[(0.0, "#b8b4b8", 1.0), (1.0, "#d6ccbc", 1.0)],
    );
    let stone = c.lin(
        "st6",
        (0.0, 680.0),
        (0.0, base),
        &[(0.0, "#76747c", 1.0), (1.0, "#5a5862", 1.0)],
    );
    let timber = "#3a2618";
    let snow_lit = c.lin(
        "rf6",
        (0.0, 170.0),
        (0.0, 560.0),
        &[(0.0, "#d6dcea", 1.0), (1.0, "#b4bdd2", 1.0)],
    );
    let snow_sh = c.lin(
        "rs6",
        (0.0, 170.0),
        (0.0, 560.0),
        &[(0.0, "#9aa4c0", 1.0), (1.0, "#7a84a2", 1.0)],
    );
    let mut b = String::new();
    // light spilled on the snow in front
    b += &with(
        ellipse(500.0, base + 20.0, 420.0, 70.0, &warm),
        r#"opacity=".7""#,
    );
    b += &ground_shadow(560.0, base + 6.0, 380.0, 26.0, 0.35);
    // the long roof behind the gables, receding toward the centre of the map
    b += &shape("M160 520L200 300L780 300L860 520Z", &snow_sh);
    b += &shape("M160 520L200 300L500 300L520 520Z", &snow_lit);
    let mut ridges = String::new();
    for i in 0..6 {
        ridges += &nf!(
            "M{} {}L{} {}",
            200.0 + i as f32 * 4.0,
            300.0 + i as f32 * 36.0,
            780.0 + i as f32 * 13.0,
            300.0 + i as f32 * 36.0
        );
    }
    b += &with(line(&ridges, "#8a94b0", 1.2), r#"opacity=".5""#);
    // chimneys and their smoke
    for (cx, cy) in [(300.0, 330.0), (690.0, 320.0)] {
        b += &rect(cx - 14.0, cy - 50.0, 28.0, 56.0, "#6a6670");
        b += &rect(cx - 14.0, cy - 50.0, 9.0, 56.0, "#86828c");
        b += &rect(cx - 18.0, cy - 56.0, 36.0, 8.0, "#4e4c56");
        b += &line(
            &nf!("M{} {}h{}", cx - 18.0, cy - 57.0, 36.0),
            "#eef2f8",
            3.0,
        );
        b += &smoke(cx, cy - 58.0, 150.0, cx);
        note_flat(Life::Smoke {
            x: cx,
            y: cy - 58.0,
            k: 1.2,
        });
    }
    // ground floor of stone, upper storeys half-timbered
    b += &rect(170.0, 680.0, 680.0, base - 680.0, &stone);
    let mut courses = String::new();
    for i in 0..9 {
        let y = 684.0 + i as f32 * 10.0;
        courses += &nf!("M170 {}H850", y);
        for k in 0..20 {
            let x = 170.0 + k as f32 * 34.0 + if i % 2 == 0 { 0.0 } else { 17.0 };
            courses += &nf!("M{} {}v10", x, y);
        }
    }
    b += &with(line(&courses, "#44424a", 0.9), r#"opacity=".6""#);
    b += &rect(170.0, 520.0, 680.0, 160.0, &plaster);
    let mut tim = String::from("M170 520H850M170 600H850M170 680H850");
    for k in 0..18 {
        let x = 170.0 + k as f32 * 40.0;
        tim += &nf!("M{} 520V680", x);
        if k % 3 == 1 {
            tim += &nf!("M{} 600L{} 680M{} 520L{} 600", x, x + 40.0, x + 40.0, x);
        }
    }
    tim += "M850 520V680";
    b += &line(&tim, timber, 4.0);
    // windows of both storeys
    for row in [(536.0, 50.0), (616.0, 50.0), (696.0, 52.0)] {
        for k in 0..17 {
            if k % 3 == 1 || (row.0 > 690.0 && (k == 8 || k == 9)) {
                continue;
            }
            let x = 184.0 + k as f32 * 40.0;
            b += &rect(x, row.0, 14.0, row.1 - 22.0, &win);
            b += &line(
                &nf!(
                    "M{} {}v{}M{} {}h14",
                    x + 7.0,
                    row.0,
                    row.1 - 22.0,
                    x,
                    row.0 + (row.1 - 22.0) / 2.0
                ),
                timber,
                1.4,
            );
            b += &circle(x + 7.0, row.0 + 14.0, 30.0, &warm);
            b += &line(
                &nf!("M{} {}h{}", x - 2.0, row.0 + row.1 - 21.0, 18.0),
                "#eef2f8",
                2.4,
            );
        }
    }
    // the carved balcony running across the first floor, snow on its rail
    b += &rect(160.0, 592.0, 700.0, 8.0, "#4a3020");
    let mut bal = String::new();
    let mut x = 166.0;
    while x < 856.0 {
        bal += &nf!("M{} 592v-22", x);
        x += 8.0;
    }
    b += &line(&bal, "#6a4428", 4.0);
    b += &with(line(&bal, "#2a180e", 1.0), r#"transform="translate(2 0)""#);
    b += &rect(160.0, 566.0, 700.0, 6.0, "#5a3a22");
    b += &line("M160 564H860", "#eef2f8", 3.4);
    b += &line("M160 601H860", "#2a180e", 2.0);
    // three gables to the front, steep, deep in snow, with carved bargeboards
    for (gx, gw, gy) in [
        (330.0, 220.0, 520.0),
        (690.0, 200.0, 520.0),
        (510.0, 280.0, 520.0),
    ] {
        let apex = gy - gw * 0.95;
        let ov = 18.0;
        b += &shape(
            &nf!(
                "M{} {}L{} {}L{} {}Z",
                gx - gw / 2.0,
                gy,
                gx,
                apex + 10.0,
                gx + gw / 2.0,
                gy
            ),
            &plaster,
        );
        let mut gt = nf!(
            "M{} {}L{} {}L{} {}M{} {}V{}",
            gx - gw / 2.0,
            gy,
            gx,
            apex + 10.0,
            gx + gw / 2.0,
            gy,
            gx,
            gy,
            apex + 12.0
        );
        gt += &nf!(
            "M{} {}H{}M{} {}H{}",
            gx - gw * 0.33,
            gy - (gy - apex) * 0.33,
            gx + gw * 0.33,
            gx - gw * 0.16,
            gy - (gy - apex) * 0.66,
            gx + gw * 0.16
        );
        gt += &nf!(
            "M{} {}L{} {}M{} {}L{} {}",
            gx - gw * 0.33,
            gy,
            gx - gw * 0.16,
            gy - (gy - apex) * 0.33,
            gx + gw * 0.33,
            gy,
            gx + gw * 0.16,
            gy - (gy - apex) * 0.33
        );
        b += &line(&gt, timber, 4.0);
        // gable windows: a pair and an oculus
        for dx in [-gw * 0.12, gw * 0.12] {
            b += &rect(gx + dx - 9.0, gy - (gy - apex) * 0.3, 18.0, 26.0, &win);
            b += &line(
                &nf!("M{} {}v26", gx + dx, gy - (gy - apex) * 0.3),
                timber,
                1.4,
            );
        }
        b += &circle(gx, gy - (gy - apex) * 0.56, 9.0, &win);
        b += &circle(gx, gy - (gy - apex) * 0.45, 60.0, &warm);
        // roof planes of the gable, then the rakes: carved boards under a thick rim of snow
        let lp = nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            gx - gw / 2.0 - ov,
            gy + 4.0,
            gx,
            apex,
            gx - 10.0,
            apex - 110.0,
            gx - gw / 2.0 - ov - 10.0,
            gy - 106.0
        );
        let rp = nf!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            gx + gw / 2.0 + ov,
            gy + 4.0,
            gx,
            apex,
            gx - 10.0,
            apex - 110.0,
            gx + gw / 2.0 + ov - 10.0,
            gy - 106.0
        );
        b += &shape(&rp, &snow_sh);
        b += &shape(&lp, &snow_lit);
        let rake = nf!(
            "M{} {}L{} {}L{} {}",
            gx - gw / 2.0 - ov,
            gy + 4.0,
            gx,
            apex,
            gx + gw / 2.0 + ov,
            gy + 4.0
        );
        b += &line(&rake, "#5a3a22", 9.0);
        b += &with(line(&rake, "#2a180e", 1.4), r#"transform="translate(0 5)""#);
        let mut notches = String::new();
        for i in 1..14 {
            let k = i as f32 / 14.0;
            for sgn in [-1.0, 1.0] {
                let (px, py) = (
                    gx + sgn * (gw / 2.0 + ov) * (1.0 - k),
                    apex + (gy + 4.0 - apex) * (1.0 - k),
                );
                notches += &nf!("M{} {}v6", px, py + 3.0);
            }
        }
        b += &line(&notches, "#2a180e", 2.0);
        b += &with(
            line(&rake, "#f2f5fa", 7.0),
            r#"transform="translate(0 -6)""#,
        );
        let mut ice = String::new();
        for i in 0..18 {
            let k = (i as f32 + 0.5) / 18.0;
            for sgn in [-1.0, 1.0] {
                let (px, py) = (
                    gx + sgn * (gw / 2.0 + ov) * (1.0 - k),
                    apex + (gy + 4.0 - apex) * (1.0 - k),
                );
                ice += &nf!("M{} {}v{}", px, py + 6.0, rng.range(4.0, 12.0));
            }
        }
        b += &with(line(&ice, "#e8f0fa", 1.6), r#"opacity=".85""#);
        b += &shape(&nf!("M{} {}l-6 -16l6 -8l6 8Z", gx, apex - 2.0), "#5a3a22");
    }
    // the eaves of the long roof over the storeys, icicles hanging
    b += &shape("M150 522H870L860 506H160Z", "#eef2f8");
    let mut ice = String::new();
    let mut x = 156.0;
    while x < 866.0 {
        ice += &nf!("M{} 522v{}", x, rng.range(4.0, 14.0));
        x += 6.0;
    }
    b += &with(line(&ice, "#e8f0fa", 1.6), r#"opacity=".85""#);
    // the porch facing the steps: a lit door under a little roof, lanterns, a sled
    b += &rect(822.0, 672.0, 60.0, 98.0, "#4a3020");
    b += &rect(832.0, 684.0, 40.0, 86.0, &win);
    b += &line("M852 684V770", timber, 2.0);
    b += &circle(852.0, 720.0, 80.0, &warm);
    b += &shape("M808 676L852 640L896 676Z", "#5a3a22");
    b += &shape(
        "M806 672L852 634L898 672L898 664L852 626L806 664Z",
        "#eef2f8",
    );
    for x in [814.0, 890.0] {
        b += &rect(x - 4.0, 700.0, 8.0, 12.0, "#ffd890");
        b += &circle(x, 706.0, 26.0, &warm);
    }
    b += &line("M890 770l18 -26M906 770l18 -26M888 768h38", "#6a4428", 3.0);
    // firewood stacked under the eaves on the left
    let mut logs = String::new();
    for row in 0..5 {
        for k in 0..6 {
            logs += &nf!(
                "M{} {}h.1",
                118.0 + k as f32 * 9.0 + (row % 2) as f32 * 4.5,
                760.0 - row as f32 * 8.5
            );
        }
    }
    b += &rect(112.0, 718.0, 60.0, 52.0, "#3a2618");
    b += &line(&logs, "#8a6a48", 8.0);
    b += &line(&logs, "#c8a478", 3.4);
    b += &shape("M104 720L176 720L176 712L104 708Z", "#eef2f8");
    l.put(base, b);
}

// ───────────────────────── 7 · Night Express, 1950 ─────────────────────────

/// Where the stone viaduct carries the line over the valley (arc-length fractions).
const VIADUCT: (f32, f32) = (0.12, 0.665);

/// Height of the viaduct's piers at `t` (zero where it meets the hillsides).
fn pier_height(t: f32) -> f32 {
    let (a, b) = VIADUCT;
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    170.0 * (k * std::f32::consts::PI).sin().max(0.0).powf(0.6)
}

fn express() -> String {
    let n = 7;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(71);
    let mut l = Layer::default();
    valley(&mut c, &tr, &mut l, &mut rng);
    viaduct(&mut c, &tr);
    let siding = siding_pts();
    railway(&mut c, "sd", &siding, 0.0);
    railway(&mut c, "ml", &tr.side_pts(0.0, 1.0, 0.0), 1.0);
    station_platforms(&mut c, &tr, &mut l);
    telegraph(&tr, &mut l);
    rail_yard(&mut c, &mut l);
    station(&mut c, &mut l, &mut rng);
    train(&mut c, &mut l);
    c.add(&l.draw());
    c.finish()
}

/// The station line: from the platform westward, curving north into the main line.
fn siding_pts() -> Vec<(f32, f32)> {
    let mut v: Vec<(f32, f32)> = (0..=40)
        .map(|i| {
            cubic(
                [
                    (1940.0, 756.0),
                    (1200.0, 756.0),
                    (800.0, 756.0),
                    (700.0, 756.0),
                ],
                i as f32 / 40.0,
            )
        })
        .collect();
    v.extend((1..=30).map(|i| {
        cubic(
            [
                (700.0, 756.0),
                (630.0, 756.0),
                (598.0, 700.0),
                (613.0, 633.0),
            ],
            i as f32 / 30.0,
        )
    }));
    v
}

/// Points `off` units to the right of a polyline (by its local direction).
fn offset(pts: &[(f32, f32)], off: f32) -> Vec<(f32, f32)> {
    (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(pts.len() - 1)]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(1e-4);
            (pts[i].0 - dy / l * off, pts[i].1 + dx / l * off)
        })
        .collect()
}

/// A railway along `pts`: ballast, sleepers of dark wood and two moonlit steel rails.
/// `bed` scales the ballast shoulders (0 on the station's paved line).
fn railway(c: &mut Canvas, name: &str, pts: &[(f32, f32)], bed: f32) {
    let d = polyline(pts);
    let ballast = c.dabs(
        "blst",
        80.0,
        160,
        &["#5c5a5e", "#3a3a42", "#7a767a", "#2c2c34"],
        2.6,
        2.2,
        77,
    );
    if bed > 0.0 {
        c.add(&with(line(&d, "#05080f", 150.0), r#"opacity=".45""#));
        c.add(&line(&d, "#2c2c34", 124.0));
    }
    c.add(&line(&d, "#4a4850", 108.0));
    c.add(&line(&d, &ballast, 108.0));
    c.add(&with(
        band(&d, "#2a1c14", 94.0),
        r#"stroke-dasharray="10 12""#,
    ));
    c.add(&with(
        band(&d, "#5a4232", 94.0),
        r#"stroke-dasharray="2.4 19.6""#,
    ));
    let moon = c.lin(
        &format!("{name}rm"),
        (0.0, 0.0),
        (0.0, REGION_H),
        &[(0.0, "#8fa4c8", 0.12), (1.0, "#0e1424", 0.3)],
    );
    c.add(&line(&d, &moon, 108.0));
    for off in [-26.0, 26.0] {
        let r = polyline(&offset(pts, off));
        c.add(&line(&r, "#1a1e26", 5.0));
        c.add(&line(&r, "#8a96a8", 3.0));
        c.add(&with(
            line(&r, "#e8eef8", 1.2),
            r#"transform="translate(-.6 -.8)""#,
        ));
    }
}

/// Night over the Serra do Mar: the deep valley with its river under the moon, forests,
/// coffee rows on the hills, mountains, and the lights of a town.
fn valley(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let land = c.lin(
        "land7",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#1e2a3a", 1.0),
            (0.5, "#1c283a", 1.0),
            (1.0, "#182234", 1.0),
        ],
    );
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, &land));
    let tex = c.dabs(
        "land7t",
        220.0,
        220,
        &["#2e4050", "#101824", "#26384a"],
        9.0,
        2.6,
        7,
    );
    c.add(&with(
        rect(0.0, 0.0, REGION_W, REGION_H, &tex),
        r#"opacity=".6""#,
    ));
    // the valley floor, deep below the viaduct
    let floor = "M0 1060C300 1040 520 1000 640 980C800 1050 1000 1100 1200 1140C1350 1180 1500 1220 1920 1180V1600H0Z";
    let vf = c.lin(
        "vf",
        (0.0, 980.0),
        (0.0, 1600.0),
        &[
            (0.0, "#0e1622", 1.0),
            (0.4, "#142030", 1.0),
            (1.0, "#182638", 1.0),
        ],
    );
    c.add(&shape(floor, &vf));
    // the river: from the right, under the viaduct, out at the bottom; the moon in it
    let river = "M1920 1236C1700 1250 1500 1300 1340 1290C1150 1280 980 1220 820 1200C660 1180 560 1230 600 1330C640 1430 760 1480 740 1600L860 1600C880 1470 760 1410 730 1330C700 1270 760 1240 830 1246C990 1262 1160 1330 1350 1336C1520 1342 1720 1290 1920 1290Z";
    let water = c.lin(
        "rv",
        (0.0, 1180.0),
        (0.0, 1600.0),
        &[(0.0, "#2a4060", 1.0), (1.0, "#1c2c48", 1.0)],
    );
    c.add(&shape(river, &water));
    note_water_by(in_river);
    c.add(&with(line(river, "#8aa4c8", 1.6), r#"opacity=".35""#));
    let mut glints = String::new();
    for _ in 0..160 {
        let x = rng.range(600.0, 1920.0);
        let y = rng.range(1190.0, 1600.0);
        if in_river(x, y) {
            let w = rng.range(6.0, 22.0);
            glints += &nf!("M{} {}h{}", x, y, w);
        }
    }
    c.add(&with(line(&glints, "#c8daf0", 1.4), r#"opacity=".6""#));
    let moon = c.radb(
        "moon7",
        0.5,
        0.5,
        &[
            (0.0, "#e8f0fa", 0.7),
            (0.3, "#b8cce4", 0.3),
            (1.0, "#b8cce4", 0.0),
        ],
    );
    c.add(&ellipse(1600.0, 1290.0, 150.0, 34.0, &moon));
    c.add(&ellipse(760.0, 1330.0, 50.0, 70.0, &moon));
    // the granite domes of the Serra in the upper left, lit by the moon from the east,
    // their feet wrapped in forest; mist lies between them
    let haze = c.glow("#9ab0d0");
    for (i, (cx, base, w, h)) in [
        (170.0, 470.0, 330.0, 330.0),
        (450.0, 400.0, 230.0, 250.0),
        (-20.0, 610.0, 260.0, 250.0),
        (300.0, 640.0, 250.0, 210.0),
        (560.0, 600.0, 120.0, 120.0),
    ]
    .into_iter()
    .enumerate()
    {
        let rock = c.lin(
            &format!("dm7{i}"),
            (cx - w / 2.0, 0.0),
            (cx + w / 2.0, 0.0),
            &[
                (0.0, "#141c2c", 1.0),
                (0.45, "#2a3650", 1.0),
                (0.8, "#5a6c8c", 1.0),
                (1.0, "#7a8cac", 1.0),
            ],
        );
        let (l0, r0) = (cx - w / 2.0, cx + w / 2.0);
        let lean = w * [0.06, -0.08, 0.1, -0.04, 0.0][i];
        let d = nf!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
            l0,
            base,
            l0 + w * 0.06,
            base - h * 0.8,
            cx - w * 0.26 + lean,
            base - h,
            cx + w * 0.02 + lean,
            base - h,
            cx + w * 0.3 + lean,
            base - h,
            r0 - w * 0.04,
            base - h * 0.55,
            r0,
            base
        );
        let mut s = with(
            ellipse(cx, base - h * 0.2, w * 0.75, 40.0, &haze),
            r#"opacity=".2""#,
        );
        s += &shape(&d, &rock);
        // exfoliation sheets: broad soft bands following the curve of the rock
        let mut sheets = String::new();
        for k in 1..5 {
            let u = k as f32 / 5.0;
            let x = l0 + w * u;
            sheets += &nf!(
                "M{} {}Q{} {} {} {}",
                x,
                base - h * 0.95 * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt(),
                x + (x - cx) * 0.25,
                base - h * 0.4,
                x + (x - cx) * 0.4,
                base - h * 0.15
            );
        }
        s += &with(line(&sheets, "#0e1422", 5.0), r#"opacity=".22""#);
        s += &with(
            line(&sheets, "#9aacc8", 1.4),
            r#"opacity=".22" transform="translate(4 0)""#,
        );
        let crest = nf!(
            "M{} {}C{} {} {} {} {} {}",
            cx + w * 0.02 + lean,
            base - h,
            cx + w * 0.3 + lean,
            base - h,
            r0 - w * 0.04,
            base - h * 0.55,
            r0,
            base - 4.0
        );
        s += &with(line(&crest, "#c8d6ec", 2.4), r#"opacity=".6""#);
        // forest climbing the lower slopes, with a ragged moonlit upper edge
        let mut skirt = nf!("M{} {}", l0 - 10.0, base + 4.0);
        let n = 12;
        for k in 0..=n {
            let u = k as f32 / n as f32;
            let x = l0 - 10.0 + (w + 20.0) * u;
            let top = base - h * rng.range(0.16, 0.34) * (1.0 - (2.0 * u - 1.0).powi(4)).max(0.1);
            skirt += &nf!("L{} {}a{} {} 0 0 1 {} 0", x - 8.0, top, 9.0, 7.0, 18.0);
        }
        skirt += &nf!("L{} {}Z", r0 + 10.0, base + 4.0);
        s += &shape(&skirt, "#0a1416");
        s += &with(
            line(&skirt, "#3a5660", 1.6),
            r#"opacity=".55" transform="translate(-1 -1)""#,
        );
        l.put(base, s);
    }
    // coffee rows following the contours of the low hills: rows of round dark bushes
    for (i, (x0, y0, x1, n)) in [(1380.0, 1300.0, 1920.0, 10), (0.0, 1380.0, 540.0, 8)]
        .into_iter()
        .enumerate()
    {
        let hill = nf!(
            "M{} {}C{} {} {} {} {} {}V{}H{}Z",
            x0,
            y0 + 50.0,
            x0 + (x1 - x0) * 0.3,
            y0 - 10.0,
            x0 + (x1 - x0) * 0.6,
            y0 + 70.0,
            x1,
            y0 + 20.0,
            REGION_H,
            x0
        );
        let hg = c.lin(
            &format!("cf7{i}"),
            (0.0, y0),
            (0.0, REGION_H),
            &[(0.0, "#24344a", 1.0), (1.0, "#1a283a", 1.0)],
        );
        c.add(&shape(&hill, &hg));
        let mut rows = String::new();
        for k in 0..n {
            let y = y0 + 70.0 + k as f32 * 26.0;
            rows += &nf!(
                "M{} {}C{} {} {} {} {} {}",
                x0 + 10.0,
                y,
                x0 + (x1 - x0) * 0.3,
                y - 50.0,
                x0 + (x1 - x0) * 0.6,
                y + 30.0,
                x1,
                y - 20.0
            );
        }
        c.add(&with(
            line(&rows, "#080e14", 12.0),
            r#"stroke-dasharray="0 13" opacity=".9""#,
        ));
        c.add(&with(
            line(&rows, "#1e3436", 10.0),
            r#"stroke-dasharray="0 13" transform="translate(0 -2)""#,
        ));
        c.add(&with(
            line(&rows, "#5a7a84", 4.0),
            r#"stroke-dasharray="0 13" opacity=".7" transform="translate(2 -5)""#,
        ));
    }
    // the town on the hill (left) and the city beyond the station (top right)
    let warm = c.glow("#ffc068");
    let tones = [
        Tone {
            wall: "#6a6a78",
            roof: "#5a3a34",
            shutter: "#2a3440",
        },
        Tone {
            wall: "#7a7064",
            roof: "#4e3430",
            shutter: "#2a3440",
        },
        Tone {
            wall: "#5e6676",
            roof: "#563a30",
            shutter: "#2a3440",
        },
    ];
    for (i, (x, y)) in [
        (60.0, 780.0),
        (150.0, 820.0),
        (250.0, 790.0),
        (360.0, 840.0),
        (90.0, 900.0),
        (200.0, 930.0),
        (320.0, 950.0),
        (430.0, 920.0),
        (40.0, 1000.0),
        (140.0, 1020.0),
        (260.0, 1040.0),
    ]
    .into_iter()
    .enumerate()
    {
        let s = 0.8;
        let h = house(
            c,
            rng,
            x,
            y,
            52.0 * s,
            40.0 * s,
            24.0 * s,
            &tones[i % 3],
            0.8,
        );
        l.put(y, h);
    }
    c.add(&with(
        ellipse(240.0, 900.0, 300.0, 160.0, &warm),
        r#"opacity=".22""#,
    ));
    l.put(870.0, chapel(c, 470.0, 870.0));
    distant_city(c, rng);
    // the forest of the Mata Atlântica: dense masses of crowns over a dark understorey,
    // royal palms rising out of them
    let crowns = [canopy_stamp(c, 0), canopy_stamp(c, 1), canopy_stamp(c, 2)];
    let palms = [royal_palm_stamp(c, 0), royal_palm_stamp(c, 1)];
    let busy = |x: f32, y: f32| {
        (x > 820.0 && y > 160.0 && y < 850.0)
            || (x < 520.0 && y > 740.0 && y < 1080.0)
            || (x > 1360.0 && y > 1290.0 && y < 1560.0)
            || (x < 540.0 && y > 1360.0)
            || in_river(x, y + 10.0)
    };
    let groves = [
        (150.0, 700.0, 170.0),
        (640.0, 110.0, 150.0),
        (900.0, 60.0, 90.0),
        (300.0, 1200.0, 210.0),
        (1010.0, 1320.0, 160.0),
        (1650.0, 990.0, 230.0),
        (1860.0, 1170.0, 90.0),
        (1180.0, 930.0, 140.0),
        (1290.0, 1500.0, 100.0),
        (960.0, 900.0, 90.0),
        (500.0, 700.0, 70.0),
        (40.0, 1140.0, 90.0),
        (330.0, 450.0, 70.0),
        (90.0, 540.0, 60.0),
    ];
    for (gi, (gx, gy, gr)) in groves.into_iter().enumerate() {
        let under = blob(rng, gx, gy - 26.0, gr * 0.95, 0.62, 14, 0.12);
        c.add(&shape(&under, "#0a1214"));
        let k = (gr * gr / 900.0) as usize + 6;
        let mut placed: Vec<(f32, f32)> = Vec::new();
        for i in 0..k * 3 {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let r = gr * rng.next().sqrt();
            let (x, y) = (gx + r * a.cos(), gy + r * a.sin() * 0.62);
            if placed.len() >= k || near_any(&placed, x, y, 22.0) {
                continue;
            }
            let s = depth(y) * rng.range(0.9, 1.25);
            let palm = (i + gi) % 9 == 0 && !(x > 800.0 && y < 1000.0);
            let (hw, hh) = if palm {
                (50.0 * s, 170.0 * s)
            } else {
                (36.0 * s, 60.0 * s)
            };
            if busy(x, y)
                || !tr.clear(x - hw, y - hh, x + hw, y + 4.0, 4.0)
                || under_viaduct(tr, x, y)
            {
                continue;
            }
            placed.push((x, y));
            let id = if palm { &palms[i % 2] } else { &crowns[i % 3] };
            l.put(
                y,
                tree(id, x, y, s, i % 2 == 0, if palm { 30.0 } else { 0.0 }),
            );
        }
    }
    for (i, (x, y)) in [(1500.0, 1200.0), (640.0, 1500.0), (1560.0, 1240.0)]
        .into_iter()
        .enumerate()
    {
        if tr.clear(x - 50.0, y - 170.0, x + 50.0, y, 6.0) && !under_viaduct(tr, x, y) {
            l.put(y, tree(&palms[i % 2], x, y, depth(y), i % 2 == 0, 30.0));
        }
    }
}

/// A city on the far hills beyond the station: roofs, a domed church and lit windows,
/// fading into the haze of its own lights.
fn distant_city(c: &mut Canvas, rng: &mut Rng) {
    let warm = c.glow("#ffc068");
    let ridge = |x: f32| 150.0 + ((x - 1080.0) * 0.006).sin() * 30.0 + (x - 1500.0).abs() * 0.04;
    let hill = c.lin(
        "hl7",
        (0.0, 60.0),
        (0.0, 260.0),
        &[(0.0, "#2a3650", 1.0), (1.0, "#1a2436", 1.0)],
    );
    let mut d = String::from("M1040 260");
    for i in 0..=22 {
        let x = 1040.0 + i as f32 * 40.0;
        d += &nf!("L{} {}", x, ridge(x));
    }
    d += "V260Z";
    c.add(&shape(&d, &hill));
    c.add(&with(
        ellipse(1500.0, 150.0, 520.0, 130.0, &warm),
        r#"opacity=".35""#,
    ));
    let mut roofs = String::new();
    let mut walls = String::new();
    let mut lights = String::new();
    for _ in 0..170 {
        let x = rng.range(1050.0, 1910.0);
        let y = ridge(x) + rng.range(4.0, 120.0);
        let (w, h) = (rng.range(10.0, 20.0), rng.range(7.0, 13.0));
        walls += &nf!("M{} {}h{}v{}h{}Z", x, y, w, -h, -w);
        roofs += &nf!(
            "M{} {}l{} -6l{} 6Z",
            x - 1.0,
            y - h,
            w / 2.0 + 1.0,
            w / 2.0 + 1.0
        );
        if rng.next() < 0.7 {
            lights += &nf!("M{} {}h2.4", x + rng.range(2.0, w - 4.0), y - h * 0.5);
        }
    }
    c.add(&shape(&walls, "#3a4258"));
    c.add(&shape(&roofs, "#4a3234"));
    c.add(&with(line(&lights, "#ffd890", 2.4), r#"opacity=".95""#));
    c.add(&with(line(&lights, "#ffb860", 8.0), r#"opacity=".15""#));
    // a domed church and a campanile above the roofs
    let (x, y) = (1260.0, ridge(1260.0) + 30.0);
    c.add(&rect(x - 26.0, y - 40.0, 52.0, 40.0, "#4a5068"));
    c.add(&shape(
        &nf!("M{} {}a22 26 0 0 1 44 0Z", x - 22.0, y - 40.0),
        "#5a6680",
    ));
    c.add(&line(&nf!("M{} {}v-12", x, y - 66.0), "#c9a24a", 1.6));
    c.add(&rect(x + 40.0, y - 76.0, 14.0, 76.0, "#4a5068"));
    c.add(&rect(x + 43.0, y - 68.0, 8.0, 8.0, "#ffd890"));
}

/// Whether (x, y) lies on the river (roughly).
fn in_river(x: f32, y: f32) -> bool {
    let centre = |x: f32| -> f32 {
        if x > 1340.0 {
            1263.0 + (1920.0 - x) * 0.04
        } else if x > 820.0 {
            1223.0 + (x - 820.0) * 0.17 - ((x - 820.0) / 520.0 * std::f32::consts::PI).sin() * 30.0
        } else {
            1230.0
        }
    };
    if x > 760.0 {
        (y - centre(x)).abs() < 26.0
    } else {
        (x - 680.0 - (y - 1330.0).abs() * 0.2).abs() < 40.0 && y > 1200.0
    }
}

/// Whether (x, y) is hidden under the deck or the piers of the viaduct.
fn under_viaduct(tr: &Track, x: f32, y: f32) -> bool {
    (0..=60).any(|i| {
        let t = VIADUCT.0 + (VIADUCT.1 - VIADUCT.0) * i as f32 / 60.0;
        let (p, _) = tr.at(t);
        let h = pier_height(t);
        (x - p.0).abs() < 70.0 && y > p.1 - 40.0 && y < p.1 + h + 70.0
    })
}

/// A crown of the Atlantic forest, about 70 wide: a cluster of lobes, dark beneath and
/// silvered by the moon on top.
fn canopy_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("cnp{v}"), |_| {
        let mut rng = Rng::new(900 + v as u32);
        let tint = ["#16282a", "#1a2a24", "#14242e"][v];
        let mut s = shape(&blob(&mut rng, 0.0, -30.0, 36.0, 0.72, 10, 0.16), "#081012");
        for (dx, dy, r) in [
            (-16.0, -34.0, 18.0),
            (14.0, -36.0, 18.0),
            (0.0, -46.0, 20.0),
            (-6.0, -28.0, 16.0),
        ] {
            s += &shape(&blob(&mut rng, dx, dy, r, 0.8, 8, 0.2), tint);
            s += &shape(
                &blob(&mut rng, dx + 3.0, dy - r * 0.35, r * 0.6, 0.6, 7, 0.25),
                &mix(tint, "#7a9aa8", 0.28),
            );
        }
        let mut dots = String::new();
        for _ in 0..10 {
            dots += &nf!(
                "M{} {}h.1",
                rng.range(-14.0, 26.0),
                -50.0 + rng.range(-6.0, 14.0)
            );
        }
        s += &with(line(&dots, "#8aa8b8", 2.6), r#"opacity=".5""#);
        s
    })
}

/// Imperial palm, 180 tall: a smooth pale column, a green crownshaft and arching fronds.
fn royal_palm_stamp(c: &mut Canvas, v: usize) -> String {
    c.stamp(&format!("rpl{v}"), |c| {
        let mut rng = Rng::new(950 + v as u32);
        let trunk = c.linb(
            "rpt",
            (0.0, 0.0),
            (1.0, 0.0),
            &[
                (0.0, "#5a6270", 1.0),
                (0.4, "#8a92a0", 1.0),
                (1.0, "#363c48", 1.0),
            ],
        );
        let lean = [6.0, -5.0][v % 2];
        let mut s = shape(
            &nf!(
                "M-6 0Q-7 -80 {} -150H{}Q-1 -80 6 0Z",
                lean - 4.0,
                lean + 4.0
            ),
            &trunk,
        );
        s += &shape(&nf!("M{} -150h8l-1 -22h-6Z", lean - 4.0), "#2a4a3a");
        let (tx, ty) = (lean, -172.0);
        let mut fronds: Vec<(f32, String)> = Vec::new();
        for i in 0..11 {
            let a = (i as f32 * 360.0 / 11.0 + rng.range(-8.0, 8.0)).to_radians();
            let len = rng.range(56.0, 70.0);
            let (dx, dy) = (a.cos(), a.sin() * 0.45);
            let tip = (tx + dx * len, ty + dy * len + len * 0.5);
            let mid = (tx + dx * len * 0.55, ty + dy * len * 0.55 - len * 0.3);
            let col = if dy < -0.1 {
                "#0e1c1e"
            } else if dx < 0.0 {
                "#2a4448"
            } else {
                "#1a2e30"
            };
            let mut fr = shape(&frond((tx, ty), mid, tip, 8.0, 6), col);
            fr += &line(
                &nf!("M{} {}Q{} {} {} {}", tx, ty, mid.0, mid.1, tip.0, tip.1),
                "#4a6a70",
                0.9,
            );
            fronds.push((dy, fr));
        }
        fronds.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, fr) in fronds {
            s += &fr;
        }
        s
    })
}

/// A whitewashed chapel with a lit door and bell tower.
fn chapel(c: &mut Canvas, x: f32, y: f32) -> String {
    let warm = c.glow("#ffc068");
    let mut s = ground_shadow(x + 10.0, y + 2.0, 50.0, 8.0, 0.4);
    s += &rect(x - 34.0, y - 50.0, 68.0, 50.0, "#8a8c98");
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 38.0,
            y - 50.0,
            x,
            y - 74.0,
            x + 38.0,
            y - 50.0
        ),
        "#9a9ca8",
    );
    s += &rect(x - 10.0, y - 96.0, 20.0, 46.0, "#9a9ca8");
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 13.0,
            y - 96.0,
            x,
            y - 116.0,
            x + 13.0,
            y - 96.0
        ),
        "#4e3430",
    );
    s += &rect(x - 5.0, y - 88.0, 10.0, 12.0, "#ffd890");
    s += &shape(&nf!("M{} {}v-20a8 8 0 0 1 16 0v20Z", x - 8.0, y), "#ffcf80");
    s += &circle(x, y - 20.0, 50.0, &warm);
    s
}

/// The stone viaduct: a wall of arches hanging below the deck down to the valley floor,
/// round bastions under the platforms, a cornice and parapets.
fn viaduct(c: &mut Canvas, tr: &Track) {
    let (a, b) = VIADUCT;
    let stone = c.lin(
        "vst",
        (0.0, 900.0),
        (0.0, 1500.0),
        &[
            (0.0, "#6a7286", 1.0),
            (0.5, "#4a5266", 1.0),
            (1.0, "#2a3042", 1.0),
        ],
    );
    let steps = 220;
    let ts: Vec<f32> = (0..=steps)
        .map(|i| a + (b - a) * i as f32 / steps as f32)
        .collect();
    // each side's wall shows where that side faces us (its outward normal points down)
    for side in [1.0f32, -1.0] {
        let mut runs: Vec<Vec<(f32, (f32, f32))>> = vec![Vec::new()];
        for &t in &ts {
            let (_, (dx, dy)) = tr.at(t);
            let ny = dx * side;
            if ny > 0.15 {
                runs.last_mut()
                    .unwrap()
                    .push((t, tr.side_pt(t, 60.0 * side)));
            } else if !runs.last().unwrap().is_empty() {
                runs.push(Vec::new());
            }
            let _ = dy;
        }
        for run in runs.into_iter().filter(|r| r.len() > 2) {
            let top: Vec<(f32, f32)> = run.iter().map(|(_, p)| *p).collect();
            let mut wall = top.clone();
            wall.extend(run.iter().rev().map(|(t, p)| (p.0, p.1 + pier_height(*t))));
            c.add(&shape(&poly(&wall), &stone));
            // stone courses
            let mut courses = String::new();
            for k in 1..12 {
                let pts: Vec<(f32, f32)> = run
                    .iter()
                    .map(|(t, p)| (p.0, p.1 + (k as f32 * 14.0).min(pier_height(*t))))
                    .collect();
                courses += &polyline(&pts);
            }
            c.add(&with(line(&courses, "#1c2232", 0.9), r#"opacity=".45""#));
            // arches between the piers, every 64 units along the wall
            let mut arches = String::new();
            let mut acc = 0.0;
            let mut last: Option<(f32, (f32, f32))> = None;
            for w in run.windows(2) {
                acc += ((w[1].1.0 - w[0].1.0).powi(2) + (w[1].1.1 - w[0].1.1).powi(2)).sqrt();
                if acc >= 64.0 {
                    acc = 0.0;
                    let cur = w[1];
                    if let Some(prev) = last {
                        let (p, q) = (prev.1, cur.1);
                        let span = q.0 - p.0;
                        let h = pier_height(prev.0).min(pier_height(cur.0));
                        if span.abs() > 26.0 && h > 50.0 {
                            let pier = span * 0.14;
                            let (x0, x1) = (p.0 + pier, q.0 - pier);
                            let spr = 22.0;
                            let (y0, y1) = (
                                p.1 + spr + (x1 - x0).abs() * 0.5,
                                q.1 + spr + (x1 - x0).abs() * 0.5,
                            );
                            let (bot0, bot1) = (p.1 + h + 4.0, q.1 + h + 4.0);
                            arches += &nf!(
                                "M{} {}L{} {}Q{} {} {} {}L{} {}Z",
                                x0,
                                bot0,
                                x0,
                                y0,
                                (x0 + x1) / 2.0,
                                (y0 + y1) / 2.0 - (x1 - x0).abs() * 1.05,
                                x1,
                                y1,
                                x1,
                                bot1
                            );
                        }
                    }
                    last = Some(cur);
                }
            }
            let through = c.lin(
                "arch",
                (0.0, 900.0),
                (0.0, 1450.0),
                &[(0.0, "#05080e", 1.0), (1.0, "#101a28", 1.0)],
            );
            c.add(&shape(&arches, &through));
            c.add(&with(line(&arches, "#7a849a", 1.4), r#"opacity=".6""#));
            // cornice under the parapet, moonlit
            c.add(&line(
                &polyline(&top.iter().map(|p| (p.0, p.1 + 8.0)).collect::<Vec<_>>()),
                "#2a3042",
                6.0,
            ));
            c.add(&line(
                &polyline(&top.iter().map(|p| (p.0, p.1 + 4.0)).collect::<Vec<_>>()),
                "#8e98ae",
                2.4,
            ));
        }
    }
    // round bastions carrying the platforms on the viaduct
    for (i, &(x, y)) in tr.stops.iter().enumerate() {
        let t = STOP_T[i];
        if t < a || t > b {
            continue;
        }
        let h = pier_height(t) + 10.0;
        let drum = c.lin(
            "bast",
            (x - 86.0, 0.0),
            (x + 86.0, 0.0),
            &[
                (0.0, "#2a3042", 1.0),
                (0.35, "#6e7890", 1.0),
                (1.0, "#22283a", 1.0),
            ],
        );
        c.add(&shape(
            &nf!(
                "M{} {}V{}A{} {} 0 0 0 {} {}V{}Z",
                x - 86.0,
                y,
                y + h,
                86.0,
                30.0,
                x + 86.0,
                y + h,
                y
            ),
            &drum,
        ));
        let mut courses = String::new();
        for k in 1..(h / 14.0) as usize {
            courses += &nf!(
                "M{} {}A{} {} 0 0 0 {} {}",
                x - 86.0,
                y + k as f32 * 14.0,
                86.0,
                30.0,
                x + 86.0,
                y + k as f32 * 14.0
            );
        }
        c.add(&with(line(&courses, "#1c2232", 0.9), r#"opacity=".45""#));
        c.add(&with(
            shape(
                &nf!(
                    "M{} {}V{}A{} {} 0 0 0 {} {}V{}",
                    x - 30.0,
                    y + 60.0,
                    y + h - 10.0,
                    30.0,
                    10.0,
                    x + 30.0,
                    y + h - 10.0,
                    y + 60.0
                ),
                "#0a0e18",
            ),
            r#"opacity=".7""#,
        ));
    }
    // parapets along both sides of the deck
    for side in [-1.0, 1.0] {
        let mut pts = tr.side_pts(a, b, 60.0 * side);
        for p in pts.iter_mut() {
            for s in tr.stops {
                let (dx, dy) = (p.0 - s.0, p.1 - s.1);
                let d = (dx * dx + dy * dy).sqrt();
                if d < 88.0 {
                    *p = (s.0 + dx / d * 88.0, s.1 + dy / d * 88.0);
                }
            }
        }
        c.add(&line(&polyline(&pts), "#1c2232", 11.0));
        c.add(&line(&polyline(&pts), "#7a849a", 7.0));
        c.add(&with(
            line(&polyline(&pts), "#b8c4d8", 2.0),
            r#"transform="translate(0 -2.5)""#,
        ));
    }
}

/// The small station platforms at the stops: a round paved platform with its lamps and a
/// bench, the line crossing it.
fn station_platforms(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    let paving = flagstones(
        c,
        "pav7",
        60.0,
        4,
        "#2a2e38",
        &["#6a6872", "#5e5c66", "#726e76"],
        72,
    );
    let warm = c.glow("#ffc870");
    for (i, &(x, y)) in tr.stops.iter().enumerate() {
        c.add(&with(
            circle(x, y + 5.0, 92.0, "#05080f"),
            r#"opacity=".45""#,
        ));
        c.add(&circle(x, y, 88.0, "#7a849a"));
        c.add(&circle(x, y, 82.0, &paving));
        c.add(&with(
            circle(x, y, 76.0, "none"),
            r##"stroke="#c9c2a8" stroke-width="3" stroke-dasharray="10 6""##,
        ));
        let (_, dir) = tr.at(STOP_T[i]);
        let seg: Vec<(f32, f32)> = (0..=10)
            .map(|k| {
                (
                    x + dir.0 * (k as f32 * 16.0 - 80.0),
                    y + dir.1 * (k as f32 * 16.0 - 80.0),
                )
            })
            .collect();
        for off in [-26.0, 26.0] {
            let r = polyline(&offset(&seg, off));
            c.add(&line(&r, "#2a2e38", 6.0));
            c.add(&line(&r, "#8a96a8", 3.0));
            c.add(&with(
                line(&r, "#e8eef8", 1.2),
                r#"transform="translate(-.6 -.8)""#,
            ));
        }
        c.add(&with(circle(x, y, 88.0, &warm), r#"opacity=".35""#));
        for side in [-1.0, 1.0] {
            let (lx, ly) = (x + 96.0 * side, y + 8.0);
            let lp = lamp_post(c, lx, ly, 60.0, "#20242c", "#ffd07a");
            l.put(ly, lp);
        }
    }
}

/// Telegraph poles along the line, their wires sagging between them.
fn telegraph(tr: &Track, l: &mut Layer) {
    let mut tops: Vec<(f32, f32)> = Vec::new();
    for t in tr.every(0.0, 1.0, 130.0, 100.0) {
        let (x, y) = tr.side_pt(t, -74.0);
        if !tr.clear(x - 8.0, y - 76.0, x + 8.0, y - 10.0, -16.0) {
            tops.push((f32::NAN, f32::NAN));
            continue;
        }
        let mut s = ground_shadow(x + 4.0, y + 1.0, 6.0, 2.0, 0.4);
        s += &line(&nf!("M{} {}V{}", x, y, y - 74.0), "#2a221c", 3.0);
        s += &line(
            &nf!(
                "M{} {}h{}M{} {}h{}",
                x - 12.0,
                y - 68.0,
                24.0,
                x - 9.0,
                y - 60.0,
                18.0
            ),
            "#2a221c",
            2.4,
        );
        s += &line(
            &nf!(
                "M{} {}h.1M{} {}h.1M{} {}h.1M{} {}h.1",
                x - 11.0,
                y - 70.5,
                x + 11.0,
                y - 70.5,
                x - 8.0,
                y - 62.5,
                x + 8.0,
                y - 62.5
            ),
            "#b8c8d8",
            3.0,
        );
        l.put(y, s);
        tops.push((x, y - 70.0));
    }
    let mut wires = String::new();
    for w in tops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.0.is_nan() || b.0.is_nan() {
            continue;
        }
        for (dx, dy) in [(-11.0, 0.0), (11.0, 0.0), (-8.0, 8.0)] {
            wires += &nf!(
                "M{} {}Q{} {} {} {}",
                a.0 + dx,
                a.1 + dy,
                (a.0 + b.0) / 2.0 + dx,
                (a.1 + b.1) / 2.0 + dy + 12.0,
                b.0 + dx,
                b.1 + dy
            );
        }
    }
    l.put(
        1700.0,
        with(line(&wires, "#7a8698", 0.8), r#"opacity=".7""#),
    );
}

/// The grand station: an iron-and-glass canopy glowing over the platform, cast-iron
/// columns with a fretted valance, the brick-and-stone head house with its clock tower,
/// luggage waiting on the front platform.
fn station(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let warm = c.glow("#ffc068");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let brick = c.lin(
        "brk",
        (0.0, 200.0),
        (0.0, 560.0),
        &[(0.0, "#6a4038", 1.0), (1.0, "#4a2c28", 1.0)],
    );
    let stone = "#a49e94";
    let mut b = String::new();
    // head house behind the canopy: brick with stone dressings, arched lit windows
    b += &with(
        ellipse(1440.0, 420.0, 520.0, 260.0, &warm),
        r#"opacity=".35""#,
    );
    b += &shape("M1160 560V330L1190 300H1700L1730 330V560Z", &brick);
    b += &shape("M1160 330L1190 300H1700L1730 330Z", "#3a2422");
    b += &shape("M1150 334L1190 288H1700L1740 334L1730 330H1160Z", "#4e3a36");
    let mut x: f32 = 1184.0;
    while x < 1700.0 {
        if (x - 1445.0).abs() > 50.0 {
            b += &shape(&nf!("M{} 420V376a12 12 0 0 1 24 0V420Z", x), &win);
            b += &line(&nf!("M{} 420V364M{} 396h24", x + 12.0, x), "#4a3020", 1.2);
            b += &rect(x - 3.0, 420.0, 30.0, 5.0, stone);
            b += &circle(x + 12.0, 400.0, 30.0, &warm);
        }
        x += 44.0;
    }
    b += &line("M1160 440H1730M1160 346H1730", stone, 5.0);
    let mut x: f32 = 1178.0;
    while x < 1710.0 {
        if (x - 1445.0).abs() > 50.0 {
            b += &shape(&nf!("M{} 540V488a14 14 0 0 1 28 0V540Z", x), &win);
            b += &line(&nf!("M{} 540V488a14 14 0 0 1 28 0V540", x), stone, 3.0);
        }
        x += 44.0;
    }
    // the clock tower
    b += &shape("M1405 560V230H1485V560Z", &brick);
    b += &rect(1405.0, 230.0, 12.0, 330.0, stone);
    b += &rect(1473.0, 230.0, 12.0, 330.0, stone);
    b += &shape("M1398 232L1445 150L1492 232Z", "#3a2c30");
    b += &shape("M1445 150L1492 232H1460Z", "#2a2026");
    b += &line("M1445 150V128M1438 136H1452", "#c9a24a", 2.2);
    b += &circle(1445.0, 280.0, 26.0, "#5a4038");
    b += &circle(1445.0, 280.0, 22.0, "#fff2cc");
    b += &circle(1445.0, 280.0, 60.0, &warm);
    let mut ticks = String::new();
    for i in 0..12 {
        let a = (i as f32 * 30.0).to_radians();
        ticks += &nf!(
            "M{} {}L{} {}",
            1445.0 + 17.0 * a.cos(),
            280.0 + 17.0 * a.sin(),
            1445.0 + 20.0 * a.cos(),
            280.0 + 20.0 * a.sin()
        );
    }
    b += &line(&ticks, "#3a2a20", 1.4);
    b += &line("M1445 280L1445 266M1445 280L1455 284", "#1a1410", 2.0);
    b += &shape("M1420 380V340a25 25 0 0 1 50 0V380Z", &win);
    b += &shape("M1418 560V480a27 27 0 0 1 54 0V560Z", &win);
    // the canopy: a glazed roof between iron trusses, glowing with the lamps beneath
    let glass = c.lin(
        "gl7",
        (0.0, 540.0),
        (0.0, 640.0),
        &[
            (0.0, "#5a6a84", 1.0),
            (0.5, "#b89a6a", 1.0),
            (1.0, "#f0c880", 1.0),
        ],
    );
    b += &shape("M1060 640L1090 540H1840L1870 640Z", &glass);
    let mut ribs = String::new();
    for i in 0..=24 {
        let k = i as f32 / 24.0;
        ribs += &nf!("M{} 640L{} 540", 1060.0 + 810.0 * k, 1090.0 + 750.0 * k);
    }
    ribs += "M1066 618H1864M1074 594H1856M1082 568H1848";
    b += &with(line(&ribs, "#2a2a34", 1.4), r#"opacity=".8""#);
    b += &with(line("M1090 540H1840", "#d8c49a", 3.0), "");
    b += &with(
        ellipse(1460.0, 610.0, 420.0, 40.0, &warm),
        r#"opacity=".7""#,
    );
    // cast-iron columns with brackets, the fretted valance along the front
    let mut cols = String::new();
    let mut x = 1080.0;
    while x < 1860.0 {
        cols += &nf!(
            "M{} 700V646M{} 652q10 -2 14 -12M{} 652q-10 -2 -14 -12",
            x,
            x,
            x
        );
        x += 60.0;
    }
    b += &line(&cols, "#20242e", 4.0);
    b += &rect(1060.0, 636.0, 810.0, 12.0, "#2a2e3a");
    let mut fret = String::from("M1060 648");
    let mut x = 1060.0;
    while x < 1870.0 {
        fret += &nf!("L{} 648Q{} 662 {} 648", x, x + 7.0, x + 14.0);
        x += 14.0;
    }
    fret += "V636H1060Z";
    b += &shape(&fret, "#c9c0a8");
    b += &line("M1060 636H1870", "#efe6cc", 2.0);
    for x in [1150.0, 1300.0, 1600.0, 1750.0] {
        b += &line(&nf!("M{} 648v10", x), "#20242e", 1.2);
        b += &circle(x, 662.0, 4.0, "#fff0c0");
        b += &circle(x, 662.0, 34.0, &warm);
    }
    l.put(700.0, b);
    // front platform: paving, lamps, luggage trolleys stacked with trunks and cases
    let pav = flagstones(
        c,
        "pav7",
        60.0,
        4,
        "#2a2e38",
        &["#6a6872", "#5e5c66", "#726e76"],
        72,
    );
    c.add(&shape("M840 770H1900V820Q1400 830 860 820Z", &pav));
    c.add(&line("M840 771H1900", "#c9c2a8", 4.0));
    c.add(&with(
        ellipse(1400.0, 790.0, 520.0, 50.0, &warm),
        r#"opacity=".5""#,
    ));
    for (i, x) in [1010.0, 1330.0, 1560.0, 1800.0].into_iter().enumerate() {
        l.put(812.0, luggage(x, 812.0, i, rng));
    }
    for x in [940.0, 1200.0, 1450.0, 1700.0] {
        let lp = lamp_post(c, x, 816.0, 64.0, "#20242c", "#ffd07a");
        l.put(816.0, lp);
    }
}

/// Between the main line and the station: a water tower for the locomotives, a lit signal
/// box and semaphore signals at the junction.
fn rail_yard(c: &mut Canvas, l: &mut Layer) {
    let warm = c.glow("#ffc068");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let tank = c.linb(
        "wtk",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#2a2e3a", 1.0),
            (0.5, "#4a5468", 1.0),
            (0.85, "#7a88a0", 1.0),
            (1.0, "#3a4252", 1.0),
        ],
    );
    // water tower on iron legs, its spout swung over the siding
    let (x, y) = (930.0, 680.0);
    let mut s = ground_shadow(x + 30.0, y + 2.0, 60.0, 10.0, 0.4);
    s += &line(
        &nf!(
            "M{} {}L{} {}M{} {}L{} {}M{} {}L{} {}M{} {}L{} {}",
            x - 34.0,
            y,
            x - 26.0,
            y - 110.0,
            x + 34.0,
            y,
            x + 26.0,
            y - 110.0,
            x - 32.0,
            y - 20.0,
            x + 28.0,
            y - 90.0,
            x + 32.0,
            y - 20.0,
            x - 28.0,
            y - 90.0
        ),
        "#1a1e28",
        3.4,
    );
    s += &line(
        &nf!("M{} {}H{}", x - 30.0, y - 56.0, x + 30.0),
        "#1a1e28",
        2.4,
    );
    s += &shape(
        &nf!(
            "M{} {}V{}A40 10 0 0 1 {} {}V{}A40 10 0 0 1 {} {}Z",
            x - 40.0,
            y - 110.0,
            y - 170.0,
            x + 40.0,
            y - 170.0,
            y - 110.0,
            x - 40.0,
            y - 110.0
        ),
        &tank,
    );
    s += &with(
        line(
            &nf!(
                "M{} {}A40 10 0 0 0 {} {}M{} {}A40 10 0 0 0 {} {}",
                x - 40.0,
                y - 130.0,
                x + 40.0,
                y - 130.0,
                x - 40.0,
                y - 150.0,
                x + 40.0,
                y - 150.0
            ),
            "#1a1e28",
            1.6,
        ),
        r#"opacity=".7""#,
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}A44 11 0 0 1 {} {}Z",
            x - 44.0,
            y - 170.0,
            x,
            y - 198.0,
            x + 44.0,
            y - 170.0,
            x - 44.0,
            y - 170.0
        ),
        "#3a2c30",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x,
            y - 198.0,
            x + 44.0,
            y - 170.0,
            x + 16.0,
            y - 172.0
        ),
        "#5a4a50",
    );
    s += &line(
        &nf!("M{} {}q30 -4 52 30", x + 36.0, y - 120.0),
        "#1a1e28",
        6.0,
    );
    s += &line(
        &nf!("M{} {}q30 -4 52 30", x + 36.0, y - 121.0),
        "#5a6478",
        2.0,
    );
    l.put(y, s);
    // the signal box: a lit glazed cabin over a brick base, the lever frame within
    let (x, y) = (990.0, 470.0);
    let mut s = ground_shadow(x + 20.0, y + 2.0, 70.0, 12.0, 0.4);
    s += &rect(x - 50.0, y - 40.0, 100.0, 40.0, "#5a3430");
    s += &shape(
        &nf!("M{} {}l14 -10V{}l-14 10Z", x + 50.0, y, y - 50.0),
        "#3a2422",
    );
    s += &rect(x - 54.0, y - 86.0, 108.0, 46.0, "#3a4458");
    s += &shape(
        &nf!("M{} {}l14 -10V{}l-14 10Z", x + 54.0, y - 40.0, y - 96.0),
        "#262e3e",
    );
    for k in 0..6 {
        let wx = x - 48.0 + k as f32 * 16.5;
        s += &rect(wx, y - 80.0, 13.0, 30.0, &win);
    }
    s += &line(&nf!("M{} {}h96", x - 48.0, y - 62.0), "#3a2a20", 1.4);
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x - 62.0,
            y - 84.0,
            x - 40.0,
            y - 112.0,
            x + 52.0,
            x + 70.0,
            y - 94.0
        ),
        "#2a2228",
    );
    s += &line(
        &nf!(
            "M{} {}L{} {}H{}",
            x - 62.0,
            y - 84.0,
            x - 40.0,
            y - 112.0,
            x + 52.0
        ),
        "#6a5a60",
        1.6,
    );
    s += &line(&nf!("M{} {}h70", x - 34.0, y - 20.0), "#ffd890", 2.0);
    s += &with(ellipse(x, y - 64.0, 110.0, 60.0, &warm), r#"opacity=".7""#);
    l.put(y, s);
    // semaphore signals at the junction: lattice posts, arms and coloured lamps
    for (x, y, lamp) in [(840.0, 690.0, "#ff6a4a"), (870.0, 380.0, "#7aff9a")] {
        let mut s = ground_shadow(x + 6.0, y + 1.0, 10.0, 3.0, 0.4);
        s += &line(&nf!("M{} {}V{}", x, y, y - 120.0), "#1a1e28", 3.4);
        s += &line(
            &nf!("M{} {}V{}", x - 0.8, y - 2.0, y - 118.0),
            "#5a6478",
            1.0,
        );
        s += &shape(&nf!("M{} {}h-34l-2 -8h36Z", x - 2.0, y - 104.0), "#b8323a");
        s += &rect(x - 30.0, y - 110.0, 6.0, 4.0, "#f0ece0");
        s += &circle(x + 5.0, y - 104.0, 3.6, lamp);
        s += &with(
            circle(x + 5.0, y - 104.0, 16.0, &c.glow(lamp)),
            r#"opacity=".9""#,
        );
        l.put(y, s);
    }
}

/// A luggage trolley stacked with trunks, hatboxes and leather cases.
fn luggage(x: f32, y: f32, v: usize, rng: &mut Rng) -> String {
    let mut s = ground_shadow(x + 6.0, y + 1.0, 30.0, 5.0, 0.4);
    s += &rect(x - 26.0, y - 10.0, 52.0, 5.0, "#3a2a20");
    s += &line(&nf!("M{} {}l-10 -14", x - 26.0, y - 8.0), "#2a1c14", 2.0);
    s += &circle(x - 18.0, y - 3.0, 3.5, "#1a1410");
    s += &circle(x + 18.0, y - 3.0, 3.5, "#1a1410");
    let cols = ["#6e1a26", "#3a5a4a", "#8a6a3a", "#2c3c5c", "#7a4a2a"];
    let mut yy = y - 10.0;
    for k in 0..3 {
        let w = rng.range(26.0, 44.0) - k as f32 * 6.0;
        let h = rng.range(10.0, 15.0);
        let col = cols[(v + k) % cols.len()];
        s += &rect(x - w / 2.0, yy - h, w, h, col);
        s += &line(
            &nf!(
                "M{} {}v{}M{} {}v{}",
                x - w * 0.3,
                yy - h,
                h,
                x + w * 0.3,
                yy - h,
                h
            ),
            "#c9a24a",
            1.0,
        );
        s += &line(
            &nf!("M{} {}h{}", x - w / 2.0, yy - h, w),
            &mix(col, "#ffffff", 0.3),
            1.2,
        );
        yy -= h;
    }
    s += &ellipse(x + 4.0, yy - 4.0, 8.0, 5.0, "#d8c8a8");
    s
}

/// The night express at the platform: a streamlined steam locomotive in navy and cream with
/// gold lining, plumes of steam, and fluted stainless-steel cars, the dining car lit with
/// table lamps over laid tables.
fn train(c: &mut Canvas, l: &mut Layer) {
    // drawn at a local scale of 1 on a rail at y 744, then enlarged onto the siding at y 756
    let rail = 744.0;
    let steel = c.lin(
        "stl",
        (0.0, 680.0),
        (0.0, 740.0),
        &[
            (0.0, "#e8eef6", 1.0),
            (0.3, "#aab4c4", 1.0),
            (0.7, "#7a8496", 1.0),
            (1.0, "#4a5262", 1.0),
        ],
    );
    let navy = c.lin(
        "nvy",
        (0.0, 660.0),
        (0.0, 740.0),
        &[
            (0.0, "#3a4e7a", 1.0),
            (0.5, "#1c2c4c", 1.0),
            (1.0, "#0e1628", 1.0),
        ],
    );
    let warm = c.glow("#ffc870");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let mut b = String::new();
    b += &with(
        rect(880.0, rail - 2.0, 740.0, 10.0, "#000"),
        r#"opacity=".4""#,
    );
    // cars: the dining car, then the sleeper ending in the observation lounge
    for (k, x0) in [1150.0, 1370.0].into_iter().enumerate() {
        let x1 = x0 + 206.0;
        b += &shape(
            &nf!(
                "M{} {}V{}Q{} {} {} {}H{}Q{} {} {} {}V{}Z",
                x0,
                rail - 10.0,
                rail - 52.0,
                x0,
                rail - 62.0,
                x0 + 12.0,
                rail - 64.0,
                x1 - 12.0,
                x1,
                rail - 62.0,
                x1,
                rail - 52.0,
                rail - 10.0
            ),
            &steel,
        );
        let mut flutes = String::new();
        for i in 0..7 {
            flutes += &nf!(
                "M{} {}H{}",
                x0 + 2.0,
                rail - 30.0 + i as f32 * 3.0,
                x1 - 2.0
            );
        }
        b += &with(line(&flutes, "#5a6474", 0.8), r#"opacity=".7""#);
        b += &rect(x0, rail - 36.0, 206.0, 3.0, "#1c2c4c");
        b += &line(
            &nf!("M{} {}H{}", x0 + 10.0, rail - 63.0, x1 - 10.0),
            "#f4f8fc",
            1.6,
        );
        // windows: the dining car shows its lamps and laid tables
        let mut x = x0 + 16.0;
        while x < x1 - 24.0 {
            b += &rect(x, rail - 56.0, 18.0, 16.0, &win);
            if k == 0 {
                b += &rect(x + 3.0, rail - 44.0, 12.0, 3.0, "#fffaf0");
                b += &line(&nf!("M{} {}v-6", x + 9.0, rail - 44.0), "#8a6a3a", 1.0);
                b += &shape(&nf!("M{} {}h8l-2 -4h-4Z", x + 5.0, rail - 50.0), "#e8603a");
                b += &line(
                    &nf!(
                        "M{} {}v2M{} {}v2",
                        x + 5.0,
                        rail - 46.0,
                        x + 13.0,
                        rail - 46.0
                    ),
                    "#e0e6ee",
                    1.4,
                );
            } else {
                b += &rect(x, rail - 56.0, 18.0, 5.0, "#8a3a3a");
            }
            b += &circle(x + 9.0, rail - 48.0, 18.0, &warm);
            x += 26.0;
        }
        b += &rect(x1 - 18.0, rail - 58.0, 10.0, 40.0, "#4a5262");
        // bogies
        for bx in [x0 + 34.0, x1 - 34.0] {
            b += &rect(bx - 22.0, rail - 12.0, 44.0, 8.0, "#141820");
            b += &circle(bx - 12.0, rail - 4.0, 6.0, "#20242e");
            b += &circle(bx + 12.0, rail - 4.0, 6.0, "#20242e");
        }
    }
    // observation car's rounded tail with a lit lounge
    b += &shape(
        &nf!(
            "M1576 {}V{}Q1610 {} 1618 {}V{}Z",
            rail - 10.0,
            rail - 64.0,
            rail - 62.0,
            rail - 30.0,
            rail - 10.0
        ),
        &steel,
    );
    b += &shape(
        &nf!(
            "M1578 {}Q1606 {} 1612 {}H1578Z",
            rail - 56.0,
            rail - 54.0,
            rail - 36.0
        ),
        &win,
    );
    // tender
    b += &shape(
        &nf!(
            "M1066 {}V{}H1146V{}Z",
            rail - 10.0,
            rail - 58.0,
            rail - 10.0
        ),
        &navy,
    );
    b += &line(
        &nf!("M1066 {}H1146M1066 {}H1146", rail - 40.0, rail - 36.0),
        "#c9a24a",
        1.4,
    );
    for bx in [1086.0, 1126.0] {
        b += &circle(bx, rail - 6.0, 8.0, "#141820");
    }
    // the streamlined locomotive: bullet nose, skirts, cab, gold lining, glowing headlamp
    let loco = nf!(
        "M880 {}Q870 {} 880 {}Q894 {} 940 {}H1060V{}Z",
        rail - 10.0,
        rail - 40.0,
        rail - 62.0,
        rail - 76.0,
        rail - 78.0,
        rail - 10.0
    );
    b += &shape(&loco, &navy);
    b += &with(
        shape(&loco, "none"),
        r##"stroke="#0a0e18" stroke-width="1.4""##,
    );
    b += &shape(
        &nf!(
            "M884 {}Q900 {} 940 {}H1060V{}H940Q910 {} 884 {}Z",
            rail - 64.0,
            rail - 74.0,
            rail - 76.0,
            rail - 70.0,
            rail - 70.0,
            rail - 60.0
        ),
        "#5a70a0",
    );
    b += &shape(
        &nf!(
            "M878 {}Q876 {} 890 {}H1060V{}Z",
            rail - 22.0,
            rail - 34.0,
            rail - 34.0,
            rail - 22.0
        ),
        "#e6dcc4",
    );
    b += &line(
        &nf!("M884 {}H1060M880 {}H1060", rail - 36.0, rail - 20.0),
        "#c9a24a",
        1.6,
    );
    b += &rect(1010.0, rail - 98.0, 50.0, 30.0, &navy);
    b += &shape(
        &nf!("M1006 {}H1064L1060 {}H1010Z", rail - 98.0, rail - 104.0),
        "#2a3a5a",
    );
    b += &rect(1020.0, rail - 92.0, 14.0, 14.0, &win);
    b += &rect(1040.0, rail - 92.0, 14.0, 14.0, &win);
    b += &circle(1030.0, rail - 84.0, 30.0, &warm);
    b += &shape(&nf!("M944 {}h14v-12h-14Z", rail - 78.0), "#1c2c4c");
    for bx in [920.0, 960.0, 1000.0, 1040.0] {
        b += &circle(bx, rail - 9.0, 11.0, "#141820");
        b += &circle(bx, rail - 9.0, 7.0, "#b9bdc5");
        b += &circle(bx, rail - 9.0, 2.6, "#141820");
    }
    b += &line(&nf!("M916 {}H1044", rail - 9.0), "#d8dde4", 2.4);
    b += &circle(878.0, rail - 46.0, 6.0, "#fff6d8");
    b += &with(
        shape(
            &nf!(
                "M876 {}L760 {}L760 {}Z",
                rail - 46.0,
                rail - 80.0,
                rail - 4.0
            ),
            &c.linb(
                "beam",
                (1.0, 0.0),
                (0.0, 0.0),
                &[(0.0, "#fff0c0", 0.5), (1.0, "#fff0c0", 0.0)],
            ),
        ),
        "",
    );
    b += &circle(878.0, rail - 46.0, 40.0, &warm);
    // steam: billows from the funnel drifting back over the train, and from the cylinders
    let mut steam = String::new();
    let mut rngs = Rng::new(77);
    for i in 0..12 {
        let k = i as f32 / 11.0;
        let (x, y) = (
            951.0 + k * 440.0,
            rail - 96.0 - k * 60.0 + (k * 7.0).sin() * 10.0,
        );
        let r = 16.0 + k * 34.0;
        steam += &blob(&mut rngs, x, y, r, 0.7, 8, 0.2);
    }
    let st = c.linb(
        "steam",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#e8eef8", 0.85), (1.0, "#8a96b0", 0.5)],
    );
    b += &with(shape(&steam, &st), r#"opacity=".75""#);
    let mut low = String::new();
    for i in 0..5 {
        low += &blob(
            &mut rngs,
            900.0 - i as f32 * 26.0,
            rail - 6.0 - i as f32 * 4.0,
            12.0 + i as f32 * 4.0,
            0.6,
            7,
            0.25,
        );
    }
    b += &with(shape(&low, "#dfe6f0"), r#"opacity=".45""#);
    l.put(
        764.0,
        format!(r#"<g transform="translate(-344.5 -248.4) scale(1.35)">{b}</g>"#),
    );
}

// ───────────────────────── 8 · Opera House, Milan 1958 ─────────────────────────

/// Milanese palazzi by night: ochre, rose, grey, Milan yellow and brown stucco.
const MILAN_TONES: [Tone; 5] = [
    Tone {
        wall: "#8a7050",
        roof: "#5a3228",
        shutter: "#2e3230",
    },
    Tone {
        wall: "#86605a",
        roof: "#4e2c28",
        shutter: "#2e2e34",
    },
    Tone {
        wall: "#6e6c74",
        roof: "#4a302c",
        shutter: "#2a2e34",
    },
    Tone {
        wall: "#957a48",
        roof: "#5e3428",
        shutter: "#30342e",
    },
    Tone {
        wall: "#7a6458",
        roof: "#4a2a26",
        shutter: "#2e2e30",
    },
];

fn opera() -> String {
    let n = 8;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(81);
    let mut l = Layer::default();
    milan_ground(&mut c);
    galleria(&mut c, &mut l, &mut rng);
    duomo(&mut c, &mut l);
    milan_blocks(&mut c, &tr, &mut l, &mut rng);
    piazzas(&mut c, &tr, &mut l);
    grand_stair(&mut c, &tr);
    stair_props(&mut c, &tr, &mut l);
    opera_house(&mut c, &mut l);
    c.add(&l.draw());
    c.finish()
}

/// The city floor: dark porphyry setts in the streets, and the pale stone slabs of the
/// three piazzas (before the opera, before the Duomo, and the fountain square).
fn milan_ground(c: &mut Canvas) {
    let base = c.lin(
        "gr8",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[(0.0, "#22202a", 1.0), (1.0, "#2a2630", 1.0)],
    );
    c.add(&rect(0.0, 0.0, REGION_W, REGION_H, &base));
    let setts = flagstones(
        c,
        "sts8",
        48.0,
        6,
        "#16141c",
        &["#3a3440", "#423a44", "#34303a", "#4a4048"],
        81,
    );
    c.add(&with(
        rect(0.0, 0.0, REGION_W, REGION_H, &setts),
        r#"opacity=".3""#,
    ));
    let slabs = flagstones(
        c,
        "slb8",
        72.0,
        5,
        "#4e484c",
        &["#6a6460", "#66605c", "#6e6862", "#625c58"],
        82,
    );
    for d in [
        "M100 770H880V1000L700 1090H100Z",
        "M1380 600H1920V880H1400Z",
        "M990 1080L1230 1050V1500H940Z",
    ] {
        c.add(&shape(d, &slabs));
        c.add(&with(
            shape(d, "none"),
            r##"stroke="#8a8078" stroke-width="5""##,
        ));
    }
    // the warm light of the city on its stones
    let warm = c.glow("#ffb860");
    for (x, y, rx, ry, op) in [
        (490.0, 860.0, 520.0, 240.0, 0.45),
        (1660.0, 720.0, 360.0, 200.0, 0.4),
        (1100.0, 1290.0, 240.0, 220.0, 0.35),
        (1560.0, 1520.0, 420.0, 120.0, 0.4),
    ] {
        c.add(&with(
            ellipse(x, y, rx, ry, &warm),
            &format!(r#"opacity="{}""#, f(op)),
        ));
    }
}

/// Palazzi filling every block left free by the piazzas and the monuments.
fn milan_blocks(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let blocks = [
        // above and beside the opera
        (70.0, 150.0, 150.0, 96.0),
        (230.0, 130.0, 150.0, 96.0),
        (760.0, 150.0, 170.0, 100.0),
        (930.0, 140.0, 120.0, 96.0),
        (55.0, 410.0, 100.0, 110.0),
        (55.0, 640.0, 100.0, 110.0),
        (930.0, 420.0, 110.0, 100.0),
        (1020.0, 620.0, 150.0, 104.0),
        (1100.0, 800.0, 140.0, 100.0),
        // between the path and the Duomo
        (1220.0, 140.0, 150.0, 100.0),
        (1330.0, 330.0, 120.0, 100.0),
        (1370.0, 520.0, 80.0, 90.0),
        // between the Duomo's piazza and the Galleria
        (1500.0, 1010.0, 170.0, 110.0),
        (1690.0, 1010.0, 170.0, 110.0),
        (1870.0, 1010.0, 150.0, 110.0),
        // the old city to the south-west
        (60.0, 1180.0, 150.0, 104.0),
        (230.0, 1180.0, 150.0, 104.0),
        (400.0, 1180.0, 130.0, 104.0),
        (70.0, 1390.0, 160.0, 110.0),
        (250.0, 1390.0, 160.0, 110.0),
        (420.0, 1390.0, 120.0, 110.0),
        (90.0, 1600.0, 170.0, 110.0),
        (280.0, 1600.0, 170.0, 110.0),
        (470.0, 1600.0, 170.0, 110.0),
        (640.0, 1600.0, 130.0, 100.0),
        // inside the bend of the stair, and along the bottom
        (800.0, 1330.0, 170.0, 104.0),
        (1100.0, 1610.0, 160.0, 100.0),
        (1300.0, 1610.0, 160.0, 100.0),
    ];
    for (i, (x, y, w, h)) in blocks.into_iter().enumerate() {
        if !tr.clear(x - w / 2.0, y - h - 40.0, x + w / 2.0, y, 4.0) {
            continue;
        }
        let p = palazzo(c, rng, x, y, w, h, &MILAN_TONES[i % MILAN_TONES.len()]);
        l.put(y, p);
    }
    // a tram on the street between the blocks of the old city
    let rails = "M0 1226H520M0 1238H520";
    c.add(&line(rails, "#141218", 3.0));
    c.add(&line(rails, "#8a8690", 1.2));
    l.put(1240.0, tram(c, 250.0, 1240.0));
    l.put(1235.0, line("M0 1150H520", "#141218", 1.0));
}

/// A Milanese palazzo: a house of several storeys crowned by a strong pale cornice.
fn palazzo(c: &mut Canvas, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32, t: &Tone) -> String {
    let mut s = house(c, rng, x, y, w, h, 34.0, t, 0.6);
    let (x0, top) = (x - w / 2.0, y - h);
    s += &rect(
        x0 - 2.0,
        top - 1.0,
        w + 4.0,
        5.0,
        &mix(t.wall, "#fff0d8", 0.35),
    );
    s += &rect(
        x0 - 2.0,
        top + 4.0,
        w + 4.0,
        2.0,
        &mix(t.wall, "#000000", 0.45),
    );
    s += &rect(x0, y - 26.0, w, 2.4, &mix(t.wall, "#fff0d8", 0.2));
    s
}

/// A Milan tram of the period: orange body with a cream band, lit windows and its trolley
/// pole raised to the wire.
fn tram(c: &mut Canvas, x: f32, y: f32) -> String {
    let warm = c.glow("#ffd890");
    let body = c.linb(
        "trm",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#f0a448", 1.0), (1.0, "#a8561c", 1.0)],
    );
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let mut s = ground_shadow(x + 6.0, y + 2.0, 72.0, 7.0, 0.45);
    s += &shape(
        &nf!(
            "M{} {}V{}Q{} {} {} {}H{}Q{} {} {} {}V{}Z",
            x - 64.0,
            y - 6.0,
            y - 40.0,
            x - 64.0,
            y - 48.0,
            x - 56.0,
            y - 48.0,
            x + 56.0,
            x + 64.0,
            y - 48.0,
            x + 64.0,
            y - 40.0,
            y - 6.0
        ),
        &body,
    );
    s += &rect(x - 60.0, y - 53.0, 120.0, 5.0, "#4a2e1c");
    s += &rect(x - 64.0, y - 22.0, 128.0, 4.0, "#f0e0c0");
    for i in 0..8 {
        s += &rect(x - 58.0 + i as f32 * 14.6, y - 43.0, 11.0, 15.0, &win);
    }
    s += &rect(x - 64.0, y - 8.0, 128.0, 4.0, "#2a1c14");
    s += &line(
        &nf!("M{} {}h20M{} {}h20", x - 50.0, y - 3.0, x + 30.0, y - 3.0),
        "#141218",
        5.0,
    );
    s += &line(
        &nf!("M{} {}L{} {}", x + 24.0, y - 53.0, x - 30.0, y - 88.0),
        "#1a1418",
        1.8,
    );
    s += &circle(x - 62.0, y - 16.0, 2.4, "#fff2c0");
    s += &with(ellipse(x, y - 30.0, 90.0, 40.0, &warm), r#"opacity=".7""#);
    s
}

/// A gilded candelabrum: a slender gold column on a dark plinth bearing three glowing globes.
fn candelabra(c: &mut Canvas, x: f32, y: f32, h: f32) -> String {
    note(
        y,
        Life::Lamp {
            x,
            y: y - h - 2.0,
            r: h * 0.55,
            fire: false,
        },
    );
    let gold = c.linb(
        "cgd",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#8a6420", 1.0),
            (0.45, "#f8dc8a", 1.0),
            (1.0, "#7a5418", 1.0),
        ],
    );
    let g = c.glow("#ffd890");
    let top = y - h;
    let mut s = ground_shadow(x + 4.0, y + 1.0, 11.0, 3.4, 0.4);
    s += &rect(x - 6.0, y - 11.0, 12.0, 11.0, "#2a2428");
    s += &rect(x - 7.0, y - 13.0, 14.0, 3.0, &gold);
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x - 2.8,
            y - 13.0,
            x - 1.6,
            top + 8.0,
            x + 1.6,
            x + 2.8,
            y - 13.0
        ),
        &gold,
    );
    s += &line(
        &nf!(
            "M{} {}q-12 0 -12 -10M{} {}q12 0 12 -10",
            x,
            top + 10.0,
            x,
            top + 10.0
        ),
        "#d8b050",
        1.8,
    );
    s += &circle(x, top + 14.0, h * 0.95, &g);
    for (gx, gy) in [(x - 12.0, top), (x + 12.0, top), (x, top - 8.0)] {
        s += &circle(gx, gy - 4.0, 4.6, "#fff3cf");
        s += &with(
            circle(gx, gy - 4.0, 4.6, "none"),
            r##"stroke="#b08a30" stroke-width="1""##,
        );
    }
    s
}

/// The path: a grand way of Carrara marble in flights of steps where it climbs, level where
/// it runs across, with a red carpet edged in gold up its middle; the round landings are
/// inlaid with a star of red, black and white marble.
fn grand_stair(c: &mut Canvas, tr: &Track) {
    let d = path_d(8);
    let marble = flagstones(
        c,
        "mbl8",
        120.0,
        3,
        "#a49a90",
        &["#e8e0d4", "#ded6ca", "#f0e8dc", "#d8d0c4"],
        83,
    );
    c.add(&with(line(&d, "#0a0810", 156.0), r#"opacity=".5""#));
    c.add(&line(&d, "#6a6058", 126.0));
    c.add(&line(&d, "#e0d4c0", 120.0));
    c.add(&line(&d, &marble, 110.0));
    // the red carpet with its gold borders
    c.add(&line(&d, "#c9a040", 48.0));
    c.add(&line(&d, "#7a0e1e", 42.0));
    c.add(&line(&d, "#a8182c", 34.0));
    for off in [-17.0, 17.0] {
        c.add(&line(
            &polyline(&tr.side_pts(0.0, 1.0, off)),
            "#e8c060",
            1.2,
        ));
    }
    // flights of steps where it climbs: dark risers and bright nosings across the way
    for (t0, t1) in [(0.0, 0.12), (0.2, 0.29), (0.62, 0.74), (0.82, 1.0)] {
        let seg = polyline(&tr.side_pts(t0, t1, 0.0));
        c.add(&with(
            band(&seg, "#4a3a34", 110.0),
            r#"stroke-dasharray="3.5 14.5" opacity=".55""#,
        ));
        c.add(&with(
            band(&seg, "#fff8ec", 110.0),
            r#"stroke-dasharray="1.4 16.6" stroke-dashoffset="-3.5" opacity=".7""#,
        ));
    }
    // night over the marble, warmer where the lamps stand
    let sheen = c.lin(
        "nsh",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#2a2a50", 0.4),
            (0.5, "#3a2a40", 0.22),
            (1.0, "#2a2440", 0.35),
        ],
    );
    c.add(&line(&d, &sheen, 122.0));
    // landings: a star of coloured marbles in a gold ring
    let star = c.id("st8");
    let mut pts = Vec::new();
    for i in 0..16 {
        let a = (i as f32 * 22.5 - 90.0).to_radians();
        let r = if i % 2 == 0 { 62.0 } else { 26.0 };
        pts.push((r * a.cos(), r * a.sin()));
    }
    let mut halves = String::new();
    for i in (0..16).step_by(2) {
        let (p, q) = (pts[i], pts[(i + 1) % 16]);
        halves += &poly(&[(0.0, 0.0), p, q]);
    }
    c.defs += &format!(
        r##"<g id="{star}"><circle r="80" fill="#2a2428"/><circle r="76" fill="none" stroke="#c9a040" stroke-width="2"/><circle r="70" fill="#e8e0d4"/><path d="{}" fill="#8a2a2a"/><path d="{halves}" fill="#2a2428"/><path d="{}" fill="none" stroke="#c9a040" stroke-width="1.4"/><circle r="20" fill="#e8e0d4" stroke="#c9a040" stroke-width="1.4"/><circle r="66" fill="none" stroke="#8a2a2a" stroke-width="3"/></g>"##,
        poly(&pts),
        poly(&pts)
    );
    let shade = c.radb(
        "lsh8",
        0.4,
        0.3,
        &[
            (0.0, "#fff4e0", 0.1),
            (0.7, "#2a2440", 0.12),
            (1.0, "#1a1630", 0.35),
        ],
    );
    for (x, y) in tr.stops {
        c.add(&with(
            circle(x, y + 6.0, 96.0, "#0a0810"),
            r#"opacity=".45""#,
        ));
        c.add(&with(
            circle(x, y, 90.0, "#e0d4c0"),
            r##"stroke="#6a6058" stroke-width="4""##,
        ));
        c.add(&circle(x, y, 86.0, &marble));
        c.add(&format!(
            r##"<use href="#{star}" x="{}" y="{}"/>"##,
            f(x),
            f(y)
        ));
        c.add(&circle(x, y, 90.0, &shade));
    }
}

/// Stone balustrades along both sides of the way, opening around the landings, and gilded
/// candelabra with their pools of light.
fn stair_props(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    for off in [-66.0, 66.0] {
        let mut pts = tr.side_pts(0.0, 1.0, off);
        for p in pts.iter_mut() {
            for s in tr.stops {
                let (dx, dy) = (p.0 - s.0, p.1 - s.1);
                let d = (dx * dx + dy * dy).sqrt();
                if d < 98.0 {
                    *p = (s.0 + dx / d * 98.0, s.1 + dy / d * 98.0);
                }
            }
        }
        let top: Vec<(f32, f32)> = pts.iter().map(|p| (p.0, p.1 - 14.0)).collect();
        let mut bal = String::new();
        let mut acc = 0.0;
        for w in pts.windows(2) {
            let seg = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            let mut s = 7.0 - acc;
            while s < seg {
                let k = s / seg;
                bal += &nf!(
                    "M{} {}v-12",
                    w[0].0 + (w[1].0 - w[0].0) * k,
                    w[0].1 + (w[1].1 - w[0].1) * k - 1.0
                );
                s += 7.0;
            }
            acc = (acc + seg) % 7.0;
        }
        c.add(&line(&polyline(&pts), "#3a3238", 7.0));
        c.add(&line(&bal, "#c8baa4", 3.4));
        c.add(&line(&polyline(&top), "#efe4d0", 4.6));
        c.add(&with(
            line(&polyline(&top), "#6a5e58", 1.2),
            r#"transform="translate(0 2.6)""#,
        ));
    }
    for (i, t) in tr.every(0.03, 0.98, 150.0, 120.0).into_iter().enumerate() {
        let off = if i % 2 == 0 { 70.0 } else { -70.0 };
        let (x, y) = tr.side_pt(t, off);
        let pool = light_pool(c, x, y + 4.0, 100.0, "#ffd28a", 0.55);
        c.add(&pool);
        let lp = candelabra(c, x, y, 70.0);
        l.put(y, lp);
    }
    // a gilded candelabrum on each side of every landing
    for (x, y) in tr.stops {
        for side in [-1.0, 1.0] {
            let lp = candelabra(c, x + 104.0 * side, y + 6.0, 74.0);
            l.put(y + 6.0, lp);
        }
    }
}

/// Piazza della Scala with the red carpet from the landing to the opera, brass stanchions and
/// velvet ropes, motor cars waiting; the Duomo's piazza with a tram; the fountain square.
fn piazzas(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    // the carpet from the second landing up to the opera's steps
    let pts: Vec<(f32, f32)> = (0..=40)
        .map(|i| {
            cubic(
                [
                    (790.0, 1000.0),
                    (700.0, 920.0),
                    (490.0, 930.0),
                    (490.0, 790.0),
                ],
                i as f32 / 40.0,
            )
        })
        .collect();
    let d = polyline(&pts);
    c.add(&with(line(&d, "#0a0810", 62.0), r#"opacity=".35""#));
    c.add(&line(&d, "#c9a040", 50.0));
    c.add(&line(&d, "#7a0e1e", 44.0));
    c.add(&line(&d, "#a8182c", 36.0));
    for off in [-18.0, 18.0] {
        c.add(&line(&polyline(&offset(&pts, off)), "#e8c060", 1.2));
    }
    for side in [-34.0, 34.0] {
        let rope = offset(&pts, side);
        let mut posts = String::new();
        let mut swags = String::new();
        for k in (2..38).step_by(4) {
            let (a, b) = (rope[k], rope[k + 4]);
            posts += &nf!("M{} {}v-16", a.0, a.1);
            swags += &nf!(
                "M{} {}Q{} {} {} {}",
                a.0,
                a.1 - 13.0,
                (a.0 + b.0) / 2.0,
                (a.1 + b.1) / 2.0 - 4.0,
                b.0,
                b.1 - 13.0
            );
        }
        c.add(&line(&swags, "#8a1424", 2.6));
        c.add(&line(&posts, "#c9a040", 2.6));
    }
    // motor cars waiting on the piazza and before the Galleria
    for (x, y, col, flip) in [
        (170.0, 900.0, "#1c1c24", false),
        (300.0, 960.0, "#5a1a22", false),
        (170.0, 1040.0, "#2a3a34", true),
        (640.0, 880.0, "#1a2238", true),
        (1420.0, 1550.0, "#2a2a30", false),
        (1780.0, 1556.0, "#6a1a20", true),
        (1080.0, 1450.0, "#3a3a44", false),
    ] {
        l.put(y, motor_car(x, y, col, flip));
    }
    for (x, y) in [
        (140.0, 800.0),
        (840.0, 800.0),
        (120.0, 1080.0),
        (1420.0, 620.0),
        (1900.0, 620.0),
        (1420.0, 860.0),
        (1300.0, 1520.0),
        (1820.0, 1510.0),
        (1000.0, 1120.0),
        (1210.0, 1120.0),
        (1210.0, 1480.0),
    ] {
        if tr.clear(x - 8.0, y - 60.0, x + 8.0, y, -10.0) {
            let lp = candelabra(c, x, y, 64.0);
            l.put(y, lp);
        }
    }
    // the fountain square
    let fnt = grand_fountain(c, 1100.0, 1290.0);
    l.put(1290.0, fnt);
    let tree8 = topiary_stamp(c);
    for (x, y) in [
        (1004.0, 1190.0),
        (1196.0, 1190.0),
        (1000.0, 1410.0),
        (1200.0, 1410.0),
    ] {
        l.put(y, tree(&tree8, x, y, 1.0, false, 20.0));
    }
    // a tram crossing the Duomo's piazza
    let rails = "M1400 790H1920M1400 802H1920";
    c.add(&line(rails, "#141218", 3.0));
    c.add(&line(rails, "#8a8690", 1.2));
    l.put(804.0, tram(c, 1720.0, 804.0));
}

/// The fountain of the square: a wide basin, a fluted pedestal bearing an upper bowl that
/// overflows in veils, and a jet glittering in the lamplight.
fn grand_fountain(c: &mut Canvas, x: f32, y: f32) -> String {
    note(
        y + 46.0,
        Life::Water {
            b: [x - 92.0, y - 40.0, x + 92.0, y + 44.0],
        },
    );
    note(
        y + 46.0,
        Life::Fountain {
            x,
            y: y + 2.0,
            r: 86.0,
            top: y - 96.0,
        },
    );
    let water = c.radb(
        "fw8",
        0.4,
        0.3,
        &[
            (0.0, "#a8c8e0", 1.0),
            (0.6, "#3a6a8a", 1.0),
            (1.0, "#1a3048", 1.0),
        ],
    );
    let warm = c.glow("#ffd890");
    let mut s = ground_shadow(x + 8.0, y + 8.0, 112.0, 50.0, 0.35);
    s += &ellipse(x, y + 6.0, 104.0, 50.0, "#7a7068");
    s += &ellipse(x, y, 104.0, 50.0, "#e8dcc8");
    s += &ellipse(x, y + 2.0, 94.0, 44.0, &water);
    let mut rip = String::new();
    for k in 1..4 {
        let r = k as f32 * 22.0;
        rip += &nf!(
            "M{} {}a{} {} 0 1 0 {} 0",
            x - r,
            y + 4.0,
            r,
            r * 0.46,
            r * 2.0
        );
    }
    s += &with(line(&rip, "#d8ecf8", 1.0), r#"opacity=".4""#);
    s += &with(
        ellipse(x + 30.0, y + 10.0, 40.0, 10.0, &warm),
        r#"opacity=".6""#,
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x - 14.0,
            y + 4.0,
            x - 8.0,
            y - 44.0,
            x + 8.0,
            x + 14.0,
            y + 4.0
        ),
        "#d8ccb8",
    );
    s += &line(
        &nf!(
            "M{} {}V{}M{} {}V{}",
            x - 3.0,
            y,
            y - 42.0,
            x + 4.0,
            y,
            y - 42.0
        ),
        "#a89880",
        1.0,
    );
    s += &ellipse(x, y - 46.0, 40.0, 13.0, "#e8dcc8");
    s += &ellipse(x, y - 47.0, 34.0, 10.0, &water);
    s += &with(
        shape(
            &nf!(
                "M{} {}Q{} {} {} {}H{}Q{} {} {} {}Z",
                x - 40.0,
                y - 44.0,
                x - 46.0,
                y - 20.0,
                x - 52.0,
                y - 2.0,
                x + 52.0,
                x + 46.0,
                y - 20.0,
                x + 40.0,
                y - 44.0
            ),
            "#c8e0f0",
        ),
        r#"opacity=".28""#,
    );
    s += &with(
        line(
            &nf!(
                "M{} {}V{}M{} {}q-12 -22 -26 6M{} {}q12 -22 26 6",
                x,
                y - 50.0,
                y - 96.0,
                x,
                y - 92.0,
                x,
                y - 92.0
            ),
            "#eef6fc",
            2.0,
        ),
        r#"opacity=".85""#,
    );
    s += &circle(x, y - 98.0, 3.0, "#ffffff");
    s += &with(circle(x, y - 60.0, 80.0, &warm), r#"opacity=".35""#);
    s
}

/// A clipped tree in a wooden planter box, as on a Milanese square.
fn topiary_stamp(c: &mut Canvas) -> String {
    c.stamp("tpy8", |_| {
        let mut rng = Rng::new(88);
        let mut s = rect(-9.0, -14.0, 18.0, 14.0, "#4a3426");
        s += &rect(-10.0, -16.0, 20.0, 3.0, "#6a4a32");
        s += &line("M0 -16V-30", "#2a1c14", 3.0);
        s += &shape(&blob(&mut rng, 0.0, -44.0, 20.0, 0.95, 10, 0.08), "#1a2a22");
        s += &shape(&blob(&mut rng, -4.0, -48.0, 14.0, 0.9, 9, 0.1), "#2a4234");
        s += &with(
            shape(&blob(&mut rng, 6.0, -40.0, 10.0, 0.8, 8, 0.1), "#c8a050"),
            r#"opacity=".25""#,
        );
        s
    })
}

/// The Galleria: four blocks of palazzi joined by glass vaults in a cross, the glass dome
/// glowing at the crossing, and the triumphal arch of its entrance.
fn galleria(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let (x0, x1, front, back, h) = (1236.0, 1960.0, 1480.0, 1050.0, 110.0);
    let top = front - h;
    let wall = c.lin(
        "gwl",
        (0.0, top),
        (0.0, front),
        &[(0.0, "#6a5e5c", 1.0), (1.0, "#a88e70", 1.0)],
    );
    let roof = c.lin(
        "grf",
        (0.0, back),
        (0.0, top),
        &[(0.0, "#2e2a34", 1.0), (1.0, "#4a3e40", 1.0)],
    );
    let glass = c.linb(
        "ggl",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#7a5a40", 1.0),
            (0.4, "#fff0c0", 1.0),
            (0.6, "#f0c070", 1.0),
            (1.0, "#8a5a38", 1.0),
        ],
    );
    let glassv = c.linb(
        "ggv",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#7a5a40", 1.0),
            (0.45, "#fff0c0", 1.0),
            (0.6, "#f0c070", 1.0),
            (1.0, "#7a5a40", 1.0),
        ],
    );
    let warm = c.glow("#ffc870");
    let win = c.linb(
        "win",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#e9a74e", 1.0),
            (0.55, "#ffd98a", 1.0),
            (1.0, "#fff0c4", 1.0),
        ],
    );
    let mut s = String::new();
    // the west side of the blocks and their roofs
    s += &shape(
        &poly(&[
            (x0, front),
            (x0, top),
            (x0 - 40.0, back - 10.0),
            (x0 - 40.0, back + h - 10.0),
        ]),
        "#4a4044",
    );
    let mut ww = String::new();
    for k in 0..12 {
        let u = (k as f32 + 0.5) / 12.0;
        let (bx, by) = (x0 - 40.0 * u, front + (back + h - 10.0 - front) * u);
        for storey in 0..3 {
            ww += &nf!("M{} {}v-12", bx, by - 24.0 - storey as f32 * 28.0);
        }
    }
    s += &with(line(&ww, "#ffd890", 3.0), r#"opacity=".7""#);
    s += &rect(x0, back, x1 - x0, top - back, &roof);
    let (vy0, vy1) = (1172.0, 1238.0);
    let (vx0, vx1) = (1526.0, 1594.0);
    // the four blocks: hipped roofs of tiles, the front slopes catching the city's glow,
    // dormers lit here and there, chimneys
    for (bx0, by0, bx1, by1) in [
        (x0, back, vx0 - 6.0, vy0 - 6.0),
        (vx1 + 6.0, back, x1, vy0 - 6.0),
        (x0, vy1 + 6.0, vx0 - 6.0, top),
        (vx1 + 6.0, vy1 + 6.0, x1, top),
    ] {
        let inset = ((by1 - by0) * 0.42).min(40.0);
        let ry = (by0 + by1) / 2.0;
        s += &shape(
            &poly(&[(bx0, by0), (bx1, by0), (bx1 - inset, ry), (bx0 + inset, ry)]),
            "#2e262c",
        );
        s += &shape(
            &poly(&[(bx0, by1), (bx1, by1), (bx1 - inset, ry), (bx0 + inset, ry)]),
            "#5a4642",
        );
        s += &shape(
            &poly(&[(bx0, by0), (bx0 + inset, ry), (bx0, by1)]),
            "#3e3236",
        );
        s += &shape(
            &poly(&[(bx1, by0), (bx1 - inset, ry), (bx1, by1)]),
            "#46383a",
        );
        let mut tiles = String::new();
        let mut y = ry + 8.0;
        while y < by1 {
            let k = (y - ry) / (by1 - ry);
            tiles += &nf!(
                "M{} {}H{}",
                bx0 + inset * (1.0 - k),
                y,
                bx1 - inset * (1.0 - k)
            );
            y += 9.0;
        }
        s += &with(line(&tiles, "#2a2024", 1.0), r#"opacity=".6""#);
        s += &line(
            &nf!("M{} {}H{}", bx0 + inset, ry, bx1 - inset),
            "#8a7068",
            1.6,
        );
        let mut x = bx0 + inset + 20.0;
        while x < bx1 - inset - 20.0 {
            let y = ry + (by1 - ry) * 0.55;
            s += &shape(&nf!("M{} {}h12v-8l-6 -5l-6 5Z", x, y), "#6a5650");
            if rng.next() < 0.5 {
                s += &rect(x + 3.0, y - 7.0, 6.0, 6.0, "#ffd890");
            }
            s += &rect(x + 26.0, ry - 14.0, 7.0, 12.0, "#5a4a48");
            x += 70.0;
        }
        s += &with(
            rect(bx0, by0 - 3.0, bx1 - bx0, 4.0, "#e8c890"),
            r#"opacity=".5""#,
        );
    }
    // the glass vaults: the long arm across, the short arm up to the arch
    s += &rect(x0, vy0 - 6.0, x1 - x0, vy1 - vy0 + 12.0, "#1e1a20");
    s += &rect(x0, vy0, x1 - x0, vy1 - vy0, &glass);
    s += &rect(vx0 - 6.0, back, vx1 - vx0 + 12.0, top - back, "#1e1a20");
    s += &rect(vx0, back, vx1 - vx0, top - back, &glassv);
    let mut ribs = String::new();
    let mut x = x0 + 8.0;
    while x < x1 {
        if !(vx0 - 4.0..vx1 + 4.0).contains(&x) {
            ribs += &nf!("M{} {}V{}", x, vy0, vy1);
        }
        x += 13.0;
    }
    let mut y = back + 8.0;
    while y < top {
        if !(vy0 - 4.0..vy1 + 4.0).contains(&y) {
            ribs += &nf!("M{} {}H{}", vx0, y, vx1);
        }
        y += 13.0;
    }
    ribs += &nf!(
        "M{} {}H{}M{} {}V{}",
        x0,
        (vy0 + vy1) / 2.0,
        x1,
        (vx0 + vx1) / 2.0,
        back,
        top
    );
    s += &with(line(&ribs, "#3a2a20", 1.3), r#"opacity=".75""#);
    s += &with(
        ellipse(1560.0, 1205.0, 380.0, 60.0, &warm),
        r#"opacity=".7""#,
    );
    // the dome at the crossing
    let dome = c.radb(
        "gdm",
        0.45,
        0.35,
        &[
            (0.0, "#fff6d8", 1.0),
            (0.6, "#f0c070", 1.0),
            (1.0, "#8a5a38", 1.0),
        ],
    );
    let (dx, dy) = (1560.0, 1205.0);
    s += &ellipse(dx, dy + 4.0, 84.0, 34.0, "#1e1a20");
    s += &shape(
        &nf!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}A76 28 0 0 1 {} {}Z",
            dx - 76.0,
            dy,
            dx - 76.0,
            dy - 60.0,
            dx - 40.0,
            dy - 86.0,
            dx,
            dy - 86.0,
            dx + 40.0,
            dy - 86.0,
            dx + 76.0,
            dy - 60.0,
            dx + 76.0,
            dy,
            dx - 76.0,
            dy
        ),
        &dome,
    );
    let mut mer = String::new();
    for k in 1..8 {
        let u = k as f32 / 8.0;
        let bx = dx - 76.0 + 152.0 * u;
        let by = dy + 28.0 * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt();
        mer += &nf!(
            "M{} {}Q{} {} {} {}",
            dx,
            dy - 86.0,
            dx + (bx - dx) * 1.05,
            dy - 50.0,
            bx,
            by
        );
    }
    mer += &nf!(
        "M{} {}A72 24 0 0 0 {} {}M{} {}A56 16 0 0 0 {} {}",
        dx - 72.0,
        dy - 22.0,
        dx + 72.0,
        dy - 22.0,
        dx - 56.0,
        dy - 52.0,
        dx + 56.0,
        dy - 52.0
    );
    s += &with(line(&mer, "#5a3a24", 1.4), r#"opacity=".8""#);
    s += &rect(dx - 10.0, dy - 102.0, 20.0, 16.0, "#d8c8a0");
    s += &shape(
        &nf!("M{} {}a12 8 0 0 1 24 0Z", dx - 12.0, dy - 102.0),
        "#5a5048",
    );
    s += &line(&nf!("M{} {}v-10", dx, dy - 110.0), "#e8c060", 1.6);
    s += &with(
        ellipse(dx, dy - 40.0, 160.0, 110.0, &warm),
        r#"opacity=".8""#,
    );
    // the street front: three storeys of windows over a row of lit shop windows
    s += &rect(x0, top, x1 - x0, h, &wall);
    s += &rect(x0, top - 2.0, x1 - x0, 6.0, "#d8c8a8");
    s += &rect(x0, front - 34.0, x1 - x0, 3.0, "#d8c8a8");
    let mut x = x0 + 14.0;
    while x < x1 - 10.0 {
        if (x - 1560.0).abs() > 84.0 {
            for (k, wy) in [top + 14.0, top + 44.0].into_iter().enumerate() {
                if rng.next() < 0.65 {
                    s += &lit_window(c, x, wy, 9.0, 18.0 - k as f32 * 2.0, "#4a3a34");
                    super::note_window(
                        front,
                        [x, wy, x + 9.0, wy + 18.0 - k as f32 * 2.0],
                        true,
                        3,
                    );
                } else {
                    s += &rect(x, wy, 9.0, 18.0, "#2a2a30");
                    super::note_window(front, [x, wy, x + 9.0, wy + 18.0], false, 4);
                }
            }
            s += &rect(x - 2.0, front - 28.0, 16.0, 26.0, &win);
        }
        x += 26.0;
    }
    s += &with(
        ellipse(1580.0, front - 14.0, 360.0, 30.0, &warm),
        r#"opacity=".6""#,
    );
    // the triumphal arch of the entrance
    let (ax0, ax1, atop) = (1488.0, 1632.0, top - 50.0);
    s += &rect(ax0, atop, ax1 - ax0, front - atop, &wall);
    s += &rect(ax0 - 4.0, atop - 4.0, ax1 - ax0 + 8.0, 10.0, "#e0d0b0");
    s += &rect(ax0 + 10.0, atop - 16.0, ax1 - ax0 - 20.0, 12.0, "#8a7a6a");
    s += &shape(
        &nf!(
            "M{} {}V{}A36 36 0 0 1 {} {}V{}Z",
            1524.0,
            front,
            front - 72.0,
            1596.0,
            front - 72.0,
            front
        ),
        "#fff0c4",
    );
    s += &with(
        shape(
            &nf!(
                "M{} {}V{}A36 36 0 0 1 {} {}V{}",
                1524.0,
                front,
                front - 72.0,
                1596.0,
                front - 72.0,
                front
            ),
            "none",
        ),
        r##"stroke="#e0d0b0" stroke-width="4""##,
    );
    s += &line(
        &nf!(
            "M{} {}V{}M{} {}V{}M{} {}V{}M{} {}V{}",
            1500.0,
            front,
            atop + 8.0,
            1512.0,
            front,
            atop + 8.0,
            1608.0,
            front,
            atop + 8.0,
            1620.0,
            front,
            atop + 8.0
        ),
        "#d8c8a8",
        4.0,
    );
    s += &circle(1560.0, atop + 22.0, 9.0, "#e8c060");
    s += &with(
        ellipse(1560.0, front - 30.0, 110.0, 70.0, &warm),
        r#"opacity=".9""#,
    );
    l.put(front, s);
}

/// The Duomo across its piazza: a façade of floodlit marble bristling with spires, the
/// pinnacles of the roof receding in rows, and the great spire crowned with a golden star.
fn duomo(c: &mut Canvas, l: &mut Layer) {
    let marble = c.lin(
        "dmb",
        (0.0, 300.0),
        (0.0, 600.0),
        &[
            (0.0, "#a8a6b8", 1.0),
            (0.5, "#dcd2cc", 1.0),
            (1.0, "#f8eadc", 1.0),
        ],
    );
    let roofc = c.lin(
        "drf",
        (0.0, 120.0),
        (0.0, 420.0),
        &[(0.0, "#4a4c64", 1.0), (1.0, "#8a8698", 1.0)],
    );
    let warm = c.glow("#ffd8a0");
    let gold = c.glow("#ffe08a");
    let (x0, x1, base) = (1440.0, 1880.0, 600.0);
    let cx = (x0 + x1) / 2.0;
    let spire = |x: f32, y: f32, h: f32| -> String {
        nf!("M{} {}L{} {}L{} {}Z", x - 3.4, y, x, y - h, x + 3.4, y)
    };
    let mut s = with(ellipse(cx, 380.0, 330.0, 280.0, &warm), r#"opacity=".35""#);
    // the roof receding behind the façade: the nave between its aisles, the transept across,
    // and rows of pinnacles on the buttresses joined by flying arches
    let nave = |y: f32, k: f32| -> f32 { (420.0 - y) / 290.0 * k };
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x0 + 10.0,
            420.0,
            x0 + 40.0,
            130.0,
            x1 - 40.0,
            x1 - 10.0,
            420.0
        ),
        &roofc,
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            cx - 80.0,
            420.0,
            cx - 66.0,
            130.0,
            cx + 66.0,
            cx + 80.0,
            420.0
        ),
        "#7a788e",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            cx - 80.0,
            420.0,
            cx - 66.0,
            130.0,
            cx,
            cx,
            420.0
        ),
        "#626078",
    );
    let lines = [x0 + 14.0, cx - 84.0, cx + 84.0, x1 - 14.0];
    let row = |y0: f32, y1: f32| -> (String, String) {
        let (mut pins, mut arches) = (String::new(), String::new());
        let mut y = y1;
        while y > y0 {
            let xs: Vec<f32> = lines
                .iter()
                .map(|&x| x + (cx - x).signum() * nave(y, 26.0))
                .collect();
            for &x in &xs {
                pins += &spire(x, y, 30.0 - nave(y, 10.0));
            }
            arches += &nf!(
                "M{} {}Q{} {} {} {}M{} {}Q{} {} {} {}",
                xs[0],
                y - 12.0,
                (xs[0] + xs[1]) / 2.0,
                y - 26.0,
                xs[1],
                y - 20.0,
                xs[3],
                y - 12.0,
                (xs[2] + xs[3]) / 2.0,
                y - 26.0,
                xs[2],
                y - 20.0
            );
            y -= 21.0;
        }
        (pins, arches)
    };
    for (y0, y1) in [(140.0, 230.0), (300.0, 412.0)] {
        let (pins, arches) = row(y0, y1);
        s += &with(line(&arches, "#9a98b0", 1.6), r#"opacity=".8""#);
        s += &shape(&pins, "#e8e2ea");
        s += &with(
            shape(&pins, "none"),
            r##"stroke="#5a5a72" stroke-width=".8""##,
        );
        if y0 < 200.0 {
            s += &shape(
                &nf!(
                    "M{} {}L{} {}H{}L{} {}Z",
                    x0 - 34.0,
                    304.0,
                    x0 - 16.0,
                    224.0,
                    x1 + 16.0,
                    x1 + 34.0,
                    304.0
                ),
                "#545470",
            );
            s += &shape(
                &nf!(
                    "M{} {}L{} {}H{}L{} {}Z",
                    x0 - 34.0,
                    304.0,
                    x0 - 24.0,
                    262.0,
                    x1 + 24.0,
                    x1 + 34.0,
                    304.0
                ),
                "#6e6c84",
            );
            let mut tp = String::new();
            for i in 0..14 {
                let x = x0 - 26.0 + i as f32 * 38.0;
                tp += &spire(x, 228.0, 24.0);
                tp += &spire(x - 6.0, 304.0, 30.0);
            }
            s += &shape(&tp, "#e8e2ea");
            s += &with(
                shape(&tp, "none"),
                r##"stroke="#5a5a72" stroke-width=".8""##,
            );
        }
    }
    // the tiburio and the great spire with its golden star
    s += &rect(cx - 30.0, 196.0, 60.0, 56.0, "#c8c2cc");
    s += &rect(cx - 30.0, 196.0, 18.0, 56.0, "#9a98aa");
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            cx - 34.0,
            198.0,
            cx,
            170.0,
            cx + 34.0,
            198.0
        ),
        "#b8b4c4",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            cx - 10.0,
            176.0,
            cx,
            40.0,
            cx + 10.0,
            176.0
        ),
        "#e0dae0",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            cx - 10.0,
            176.0,
            cx,
            40.0,
            cx - 2.0,
            176.0
        ),
        "#9a98aa",
    );
    let mut lace = String::new();
    for k in 0..6 {
        let y = 160.0 - k as f32 * 20.0;
        let w = 9.0 * (y - 40.0) / 136.0;
        lace += &nf!("M{} {}h{}", cx - w, y, w * 2.0);
    }
    s += &line(&lace, "#6a6a80", 1.0);
    for dx in [-24.0, 24.0, -14.0, 14.0] {
        s += &shape(&spire(cx + dx, 198.0, 46.0), "#d8d2dc");
    }
    s += &circle(cx, 34.0, 50.0, &gold);
    s += &shape(&star(cx, 34.0, 11.0, 4.0, 8, -90.0), "#ffe08a");
    // the façade: a stepped gable between six buttresses that rise into spires
    let outline = [
        (x0, base),
        (x0, 410.0),
        (1528.0, 396.0),
        (1528.0, 372.0),
        (1616.0, 342.0),
        (cx, 318.0),
        (1704.0, 342.0),
        (1792.0, 372.0),
        (1792.0, 396.0),
        (x1, 410.0),
        (x1, base),
    ];
    s += &shape(&poly(&outline), &marble);
    let mut trac = String::new();
    let mut x = x0 + 11.0;
    while x < x1 {
        trac += &nf!("M{} {}V{}", x, base - 4.0, 420.0);
        x += 11.0;
    }
    s += &with(line(&trac, "#8a8698", 0.8), r#"opacity=".35""#);
    s += &line(
        &nf!("M{} {}H{}M{} {}H{}", x0, 530.0, x1, x0, 440.0, x1),
        "#b8b0b8",
        2.4,
    );
    let bays = [1484.0, 1572.0, cx, 1748.0, 1836.0];
    let glass = c.linb(
        "dgl",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#3a3a6a", 1.0),
            (0.5, "#a85a4a", 1.0),
            (1.0, "#f0b860", 1.0),
        ],
    );
    let door = c.linb(
        "ddr",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#ffd98a", 1.0), (1.0, "#fff4d0", 1.0)],
    );
    for (i, &bx) in bays.iter().enumerate() {
        let big = i == 2;
        let (dw, dh) = if big { (24.0, 78.0) } else { (16.0, 56.0) };
        s += &rect(
            bx - dw - 6.0,
            base - dh - 14.0,
            dw * 2.0 + 12.0,
            dh + 14.0,
            "#cfc4bc",
        );
        s += &shape(
            &nf!(
                "M{} {}V{}A{} {} 0 0 1 {} {}V{}Z",
                bx - dw,
                base,
                base - dh + dw,
                dw,
                dw,
                bx + dw,
                base - dh + dw,
                base
            ),
            &door,
        );
        s += &shape(
            &nf!(
                "M{} {}h{}l{} -10h{}Z",
                bx - dw - 8.0,
                base - dh - 14.0,
                dw * 2.0 + 16.0,
                -(dw + 8.0),
                -(dw + 8.0)
            ),
            "#e8dccc",
        );
        let (ww, wtop) = if big {
            (20.0, 360.0)
        } else {
            (11.0, 430.0 - (i as f32 - 2.0).abs() * 6.0)
        };
        s += &shape(
            &nf!(
                "M{} {}V{}L{} {}L{} {}V{}Z",
                bx - ww,
                510.0,
                wtop + ww,
                bx,
                wtop,
                bx + ww,
                wtop + ww,
                510.0
            ),
            &glass,
        );
        s += &line(
            &nf!("M{} {}V{}", bx, 510.0, wtop + ww * 0.6),
            "#5a4a5a",
            1.2,
        );
    }
    let tops = [404.0, 384.0, 336.0, 336.0, 384.0, 404.0];
    for (i, bx) in [x0, 1528.0, 1616.0, 1704.0, 1792.0, x1]
        .into_iter()
        .enumerate()
    {
        s += &rect(bx - 8.0, tops[i], 16.0, base - tops[i], "#e8e0dc");
        s += &rect(bx - 8.0, tops[i], 5.0, base - tops[i], "#b0aab8");
        s += &shape(&spire(bx, tops[i], 70.0), "#ece4e4");
        s += &circle(bx, tops[i] - 72.0, 2.6, "#ffe08a");
    }
    for k in 0..12 {
        let (px, py) = outline[2 + k % 7];
        s += &shape(&spire(px, py, 24.0), "#e4dcdc");
    }
    // steps across the front and the floodlight on the stone
    s += &rect(x0 - 16.0, base, x1 - x0 + 32.0, 8.0, "#c8bcb0");
    s += &rect(x0 - 24.0, base + 8.0, x1 - x0 + 48.0, 8.0, "#a8a098");
    s += &with(
        ellipse(cx, base - 40.0, 260.0, 110.0, &warm),
        r#"opacity=".6""#,
    );
    l.put(base + 16.0, s);
}

/// The opera house: a neoclassical theatre of cream stone in floodlight, with a portico of
/// eight columns under a pediment carved with a lyre in laurels, red banners, glowing doors,
/// chandeliers behind tall windows, and steps sweeping down to the piazza.
fn opera_house(c: &mut Canvas, l: &mut Layer) {
    let stone = c.lin(
        "ost",
        (0.0, 300.0),
        (0.0, 760.0),
        &[
            (0.0, "#8a88a0", 1.0),
            (0.35, "#c8b89a", 1.0),
            (1.0, "#f4e2bc", 1.0),
        ],
    );
    let fly = c.lin(
        "ofl",
        (0.0, 160.0),
        (0.0, 340.0),
        &[(0.0, "#4a4a64", 1.0), (1.0, "#8a8090", 1.0)],
    );
    let column = c.linb(
        "ocl",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#a08e74", 1.0),
            (0.35, "#fff6e0", 1.0),
            (0.7, "#e2d0ae", 1.0),
            (1.0, "#8a7a64", 1.0),
        ],
    );
    let gold = c.linb(
        "ogd",
        (0.0, 0.0),
        (1.0, 1.0),
        &[
            (0.0, "#fff0b0", 1.0),
            (0.5, "#d8a840", 1.0),
            (1.0, "#8a6020", 1.0),
        ],
    );
    let red = c.linb(
        "orb",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#6a0a18", 1.0),
            (0.4, "#c8203a", 1.0),
            (1.0, "#7a0e1e", 1.0),
        ],
    );
    let door = c.linb(
        "odr",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#ffcf70", 1.0), (1.0, "#fff4d4", 1.0)],
    );
    let copper = c.linb(
        "ocp",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#2a4a48", 1.0),
            (0.6, "#5a8a80", 1.0),
            (1.0, "#2a4442", 1.0),
        ],
    );
    let warm = c.glow("#ffd890");
    let hot = c.glow("#ffb860");
    let mut s = with(
        ellipse(490.0, 520.0, 460.0, 340.0, &hot),
        r#"opacity=".45""#,
    );
    // the fly tower over the stage, and the copper dome of the auditorium
    s += &rect(340.0, 196.0, 300.0, 150.0, &fly);
    s += &shape("M330 198L350 168H630L650 198Z", "#3a3a50");
    let mut fw = String::new();
    for k in 0..7 {
        fw += &nf!("M{} 236h10v14h-10Z", 366.0 + k as f32 * 40.0);
    }
    s += &with(shape(&fw, "#ffd890"), r#"opacity=".7""#);
    s += &shape("M150 432L182 336H798L830 432Z", "#4a4a5c");
    s += &line("M182 336H798M166 384H814", "#6a6a80", 1.6);
    s += &shape(
        "M360 372C360 300 420 268 490 268C560 268 620 300 620 372Z",
        &copper,
    );
    let mut ribs = String::new();
    for k in 1..8 {
        let x = 360.0 + 260.0 * k as f32 / 8.0;
        ribs += &nf!("M490 268Q{} {} {} 372", 490.0 + (x - 490.0) * 1.1, 300.0, x);
    }
    s += &with(line(&ribs, "#1e3634", 1.4), r#"opacity=".8""#);
    s += &rect(478.0, 246.0, 24.0, 24.0, "#c8b89a");
    s += &shape("M474 248L490 232L506 248Z", "#2a4a48");
    s += &line("M490 232V218", "#e8c060", 2.0);
    // the main front: wings with tall arched windows, chandeliers behind the upper ones
    s += &rect(150.0, 430.0, 680.0, 270.0, &stone);
    let mut rust = String::new();
    for k in 0..8 {
        rust += &nf!("M150 {}H830", 610.0 + k as f32 * 12.0);
    }
    s += &with(line(&rust, "#a08a70", 1.0), r#"opacity=".6""#);
    s += &rect(146.0, 590.0, 688.0, 8.0, "#fff0d4");
    s += &rect(142.0, 424.0, 696.0, 14.0, "#fff4dc");
    s += &rect(142.0, 438.0, 696.0, 4.0, "#8a7a68");
    let mut bal = String::new();
    let mut x = 152.0;
    while x < 830.0 {
        bal += &nf!("M{} 422v-14", x);
        x += 7.0;
    }
    s += &line(&bal, "#e8dcc0", 3.0);
    s += &rect(146.0, 402.0, 688.0, 6.0, "#fff4dc");
    for x in [160.0, 260.0, 720.0, 820.0] {
        s += &shape(
            &nf!(
                "M{} 402c-8 0 -9 -10 -4 -14c-3 -4 0 -8 4 -8c4 0 7 4 4 8c5 4 4 14 -4 14Z",
                x
            ),
            &gold,
        );
    }
    for wx in [196.0, 254.0, 726.0, 784.0] {
        // piano nobile: a tall arched window, a chandelier inside, a pediment above
        s += &shape(
            &nf!("M{} 572V486a16 16 0 0 1 32 0V572Z", wx - 16.0),
            "#3a2418",
        );
        s += &shape(&nf!("M{} 572V488a13 13 0 0 1 26 0V572Z", wx - 13.0), &door);
        s += &chandelier(wx, 506.0, 9.0);
        s += &line(&nf!("M{} 572V476M{} 530h26", wx, wx - 13.0), "#8a6a40", 1.0);
        s += &shape(
            &nf!("M{} 466L{} 452L{} 466Z", wx - 20.0, wx, wx + 20.0),
            "#fff0d4",
        );
        s += &rect(wx - 20.0, 572.0, 40.0, 5.0, "#fff0d4");
        // ground floor: an arched door glowing onto the piazza
        s += &shape(&nf!("M{} 700V646a14 14 0 0 1 28 0V700Z", wx - 14.0), &door);
        s += &with(ellipse(wx, 690.0, 40.0, 26.0, &warm), r#"opacity=".9""#);
    }
    for bx in [225.0, 755.0] {
        s += &shape(&nf!("M{} 446h28v130l-14 -10l-14 10Z", bx - 14.0), &red);
        s += &with(
            shape(&nf!("M{} 446h28v130l-14 -10l-14 10Z", bx - 14.0), "none"),
            r##"stroke="#e8c060" stroke-width="1.6""##,
        );
        s += &lyre(bx, 490.0, 0.6, "#e8c060");
    }
    // the right side, turning toward the centre of the map
    s += &shape("M830 700V430L858 410V672Z", "#6a6070");
    s += &shape("M830 430L858 410V400L834 418Z", "#3a3a4a");
    // inside the portico: three glowing doors with chandeliers above
    let cols: Vec<f32> = (0..8).map(|i| 290.0 + i as f32 * 400.0 / 7.0).collect();
    s += &rect(262.0, 520.0, 456.0, 220.0, "#a89478");
    s += &with(
        ellipse(490.0, 640.0, 260.0, 120.0, &warm),
        r#"opacity=".8""#,
    );
    for i in [1usize, 3, 5] {
        let dx = (cols[i] + cols[i + 1]) / 2.0;
        s += &shape(
            &nf!("M{} 736V628a19 19 0 0 1 38 0V736Z", dx - 19.0),
            "#5a3a20",
        );
        s += &shape(&nf!("M{} 736V630a16 16 0 0 1 32 0V736Z", dx - 16.0), &door);
        s += &line(&nf!("M{} 736V626", dx), "#c99a50", 1.4);
        s += &shape(&nf!("M{} 592V556a12 12 0 0 1 24 0V592Z", dx - 12.0), &door);
        s += &chandelier(dx, 566.0, 7.0);
        s += &with(ellipse(dx, 700.0, 46.0, 40.0, &warm), "");
    }
    // red banners between the other columns
    for i in [0usize, 2, 4, 6] {
        let bx = (cols[i] + cols[i + 1]) / 2.0;
        let d = nf!("M{} 524h30v120l-15 -12l-15 12Z", bx - 15.0);
        s += &shape(&d, &red);
        note_flat(Life::Hang {
            b: [bx - 15.0, 524.0, bx + 15.0, 644.0],
        });
        s += &with(
            shape(&d, "none"),
            r##"stroke="#e8c060" stroke-width="1.6""##,
        );
        s += &lyre(bx, 566.0, 0.7, "#e8c060");
    }
    // the colonnade
    for &x in &cols {
        s += &rect(x - 11.0, 528.0, 22.0, 202.0, &column);
        s += &with(
            line(
                &nf!("M{} 530V728M{} 530V728M{} 530V728", x - 5.0, x, x + 5.0),
                "#9a8870",
                0.8,
            ),
            r#"opacity=".6""#,
        );
        s += &shape(&nf!("M{} 528h28l-3 -8h-22Z", x - 14.0), &gold);
        s += &rect(x - 16.0, 516.0, 32.0, 5.0, "#fff0d0");
        s += &rect(x - 14.0, 728.0, 28.0, 8.0, "#e8dcc0");
    }
    // entablature with gilded rosettes, pediment with the lyre in laurels
    s += &rect(256.0, 494.0, 468.0, 24.0, "#f4e6c8");
    s += &rect(256.0, 506.0, 468.0, 2.0, "#a89478");
    let mut ros = String::new();
    for k in 0..15 {
        ros += &nf!("M{} 500a3 3 0 1 0 .1 0Z", 268.0 + k as f32 * 31.0);
    }
    s += &shape(&ros, "#e8c060");
    s += &shape("M248 494L490 404L490 372L262 458Z", "#d8c8a8");
    s += &shape("M732 494L490 404L490 372L718 458Z", "#b8a888");
    s += &shape("M248 494L490 404L732 494Z", "#fff4dc");
    s += &shape("M268 488L490 416L712 488Z", "#c8b494");
    s += &with(ellipse(490.0, 460.0, 150.0, 40.0, &warm), r#"opacity=".7""#);
    s += &lyre(490.0, 456.0, 1.5, "#e8c060");
    s += &laurel(490.0, 476.0, &gold);
    for (x, y) in [(248.0, 488.0), (732.0, 488.0), (490.0, 398.0)] {
        s += &shape(
            &nf!(
                "M{} {}c-10 0 -12 -14 -5 -18c-4 -6 0 -12 5 -12c5 0 9 6 5 12c7 4 5 18 -5 18Z",
                x,
                y
            ),
            &gold,
        );
    }
    // the sweeping steps, widening down to the piazza, with the carpet up the middle
    for k in 0..6 {
        let y = 740.0 + k as f32 * 10.0;
        let (x0, x1) = (256.0 - k as f32 * 18.0, 724.0 + k as f32 * 18.0);
        s += &shape(
            &nf!(
                "M{} {}H{}Q{} {} {} {}H{}Q{} {} {} {}Z",
                x0,
                y,
                x1,
                x1 + 14.0,
                y + 5.0,
                x1,
                y + 10.0,
                x0,
                x0 - 14.0,
                y + 5.0,
                x0,
                y
            ),
            "#a89a84",
        );
        s += &shape(
            &nf!(
                "M{} {}H{}Q{} {} {} {}H{}Q{} {} {} {}Z",
                x0,
                y,
                x1,
                x1 + 10.0,
                y + 3.0,
                x1,
                y + 6.0,
                x0,
                x0 - 10.0,
                y + 3.0,
                x0,
                y
            ),
            "#f0e4cc",
        );
    }
    s += &rect(470.0, 736.0, 40.0, 64.0, "#a8182c");
    s += &rect(466.0, 736.0, 4.0, 64.0, "#c9a040");
    s += &rect(510.0, 736.0, 4.0, 64.0, "#c9a040");
    let mut nos = String::new();
    for k in 0..6 {
        nos += &nf!("M470 {}h40", 746.0 + k as f32 * 10.0);
    }
    s += &with(line(&nos, "#5a0a14", 1.6), r#"opacity=".7""#);
    s += &with(ellipse(490.0, 770.0, 300.0, 50.0, &warm), r#"opacity=".7""#);
    l.put(800.0, s);
}

/// A gilded chandelier of radius `r`: tiers of candle lights and hanging drops.
fn chandelier(x: f32, y: f32, r: f32) -> String {
    note_flat(Life::Lamp {
        x,
        y,
        r: r * 3.0,
        fire: false,
    });
    let mut s = line(&nf!("M{} {}v{}", x, y - r * 1.4, r * 0.8), "#8a6a30", 0.8);
    s += &shape(
        &nf!("M{} {}Q{} {} {} {}Z", x - r, y, x, y + r * 0.9, x + r, y),
        "#e8b040",
    );
    let mut lights = String::new();
    for k in 0..5 {
        let lx = x - r + k as f32 * r / 2.0;
        lights += &nf!("M{} {}h.1", lx, y - 1.0);
    }
    s += &line(&lights, "#fff8e0", r * 0.4);
    s += &circle(x, y + r * 0.6, r * 0.22, "#fff8e0");
    s
}

/// A gilded lyre, the emblem of music, `s` times 20 units tall.
fn lyre(x: f32, y: f32, s: f32, col: &str) -> String {
    let d = nf!(
        "M{} {}C{} {} {} {} {} {}M{} {}C{} {} {} {} {} {}M{} {}H{}M{} {}H{}",
        x - 3.0 * s,
        y + 9.0 * s,
        x - 10.0 * s,
        y + 4.0 * s,
        x - 9.0 * s,
        y - 8.0 * s,
        x - 5.0 * s,
        y - 11.0 * s,
        x + 3.0 * s,
        y + 9.0 * s,
        x + 10.0 * s,
        y + 4.0 * s,
        x + 9.0 * s,
        y - 8.0 * s,
        x + 5.0 * s,
        y - 11.0 * s,
        x - 7.0 * s,
        y - 6.0 * s,
        x + 7.0 * s,
        x - 4.0 * s,
        y + 9.0 * s,
        x + 4.0 * s
    );
    let mut out = line(&d, col, 1.6 * s.max(0.8));
    out += &with(
        line(
            &nf!(
                "M{} {}V{}M{} {}V{}M{} {}V{}",
                x - 2.0 * s,
                y - 6.0 * s,
                y + 9.0 * s,
                x,
                y - 6.0 * s,
                y + 9.0 * s,
                x + 2.0 * s,
                y - 6.0 * s,
                y + 9.0 * s
            ),
            col,
            0.6 * s.max(0.8),
        ),
        r#"opacity=".8""#,
    );
    out
}

/// Two laurel branches curving up from under a centre point.
fn laurel(x: f32, y: f32, fill: &str) -> String {
    let mut leaves = String::new();
    for side in [-1.0f32, 1.0] {
        for k in 0..7 {
            let a = (10.0 + k as f32 * 13.0).to_radians();
            let (lx, ly) = (
                x + side * 52.0 * a.sin(),
                y - 4.0 - 22.0 * (1.0 - a.cos()) * 1.6,
            );
            let rot = side * (90.0 - k as f32 * 13.0) - 90.0 * side + side * 40.0;
            leaves += &format!(
                r#"<ellipse cx="{}" cy="{}" rx="6" ry="2.2" transform="rotate({} {} {})"/>"#,
                f(lx),
                f(ly),
                f(rot),
                f(lx),
                f(ly)
            );
        }
    }
    format!(r#"<g fill="{fill}">{leaves}</g>"#)
}

// ───────────────────────── 9 · Hall of Masters, Caserta ─────────────────────────

fn palace() -> String {
    let n = 9;
    let mut c = Canvas::new(n);
    let tr = Track::new(n);
    let mut rng = Rng::new(91);
    let mut l = Layer::default();
    royal_sky(&mut c, &mut rng);
    royal_land(&mut c, &tr, &mut l, &mut rng);
    grand_cascade(&mut c, &mut l, &mut rng);
    royal_gardens(&mut c, &tr, &mut l, &mut rng);
    forecourt(&mut c, &mut l);
    water_rill(&mut c, &tr);
    royal_way(&mut c, &tr);
    way_props(&mut c, &tr, &mut l);
    caserta(&mut c, &mut l);
    c.add(&l.draw());
    c.finish()
}

/// The skyline of the land: low beyond the gardens, rising to the wooded hill of the Grand
/// Cascade at the top centre, where the way ends.
fn skyline(x: f32) -> f32 {
    420.0 - 390.0 * (-((x - 820.0) / 430.0).powi(2)).exp() + 10.0 * (x / 130.0).sin()
}

/// The royal night sky: deep blue-black, a field of stars with a few bright ones, a crescent
/// moon, and soft clouds lit gold from below by the palace.
fn royal_sky(c: &mut Canvas, rng: &mut Rng) {
    let sky = c.lin(
        "sky9",
        (0.0, 0.0),
        (0.0, 470.0),
        &[
            (0.0, "#03050c", 1.0),
            (0.45, "#080e26", 1.0),
            (0.8, "#141c44", 1.0),
            (1.0, "#2a2a50", 1.0),
        ],
    );
    c.add(&rect(0.0, 0.0, REGION_W, 480.0, &sky));
    let halo = c.glow("#ffb450");
    c.add(&with(
        ellipse(1430.0, 330.0, 620.0, 300.0, &halo),
        r#"opacity=".45""#,
    ));
    let (mut small, mut mid) = (String::new(), String::new());
    for _ in 0..420 {
        let (x, y) = (rng.range(0.0, REGION_W), rng.range(0.0, 460.0));
        if y > skyline(x) - 16.0 {
            continue;
        }
        let d = nf!("M{} {}h.1", x, y);
        if rng.next() < 0.8 {
            small += &d;
        } else {
            mid += &d;
        }
    }
    c.add(&with(line(&small, "#dfe6ff", 1.6), r#"opacity=".75""#));
    c.add(&line(&mid, "#fff4d8", 2.8));
    let spark = c.glow("#fff0c8");
    for (x, y, r) in [
        (140.0, 250.0, 9.0),
        (520.0, 180.0, 7.0),
        (1180.0, 120.0, 8.0),
        (1720.0, 200.0, 10.0),
        (1880.0, 330.0, 6.0),
        (300.0, 360.0, 6.0),
        (1560.0, 60.0, 7.0),
        (760.0, 300.0, 5.0),
    ] {
        if y < skyline(x) - 20.0 {
            c.add(&circle(x, y, r * 4.0, &spark));
            c.add(&shape(&star(x, y, r, r * 0.18, 4, -90.0), "#fffaf0"));
        }
    }
    // the crescent moon
    let (mx, my) = (330.0, 250.0);
    c.add(&with(circle(mx, my, 150.0, &spark), r#"opacity=".5""#));
    c.add(&shape(
        &nf!(
            "M{} {}A34 34 0 1 0 {} {}A28 34 0 1 1 {} {}Z",
            mx + 6.0,
            my - 34.0,
            mx + 6.0,
            my + 34.0,
            mx + 6.0,
            my - 34.0
        ),
        "#fff2d0",
    ));
    // clouds, dark above and gilded beneath
    let cl = c.linb(
        "cld",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#121a3a", 0.0),
            (0.35, "#1c2248", 0.8),
            (0.75, "#4a3a50", 0.9),
            (1.0, "#f0b868", 0.95),
        ],
    );
    for (x, y, w) in [
        (1560.0, 150.0, 460.0),
        (1820.0, 330.0, 260.0),
        (420.0, 380.0, 340.0),
        (170.0, 190.0, 260.0),
    ] {
        let mut d = String::new();
        let k = (w / 60.0) as usize + 2;
        for i in 0..k {
            let u = (i as f32 + 0.5) / k as f32;
            let r = w * 0.2 * (1.0 - (2.0 * u - 1.0).powi(2) * 0.75) * rng.range(0.8, 1.1);
            d += &blob(rng, x - w / 2.0 + w * u, y - r * 0.45, r, 0.7, 10, 0.12);
        }
        c.add(&with(shape(&d, &cl), r#"opacity=".75""#));
    }
}

/// The land under the sky: the dark lawns of the park, and the wooded hill of the cascade
/// with a moonlit crest.
fn royal_land(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let land = c.lin(
        "lnd9",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#10201e", 1.0),
            (0.4, "#18302a", 1.0),
            (1.0, "#1c3428", 1.0),
        ],
    );
    let mut d = String::from("M0 1600");
    let mut x = 0.0;
    while x <= REGION_W {
        let r = rng.range(7.0, 12.0);
        d += &nf!(
            "L{} {}a{} {} 0 0 1 {} 0",
            x,
            skyline(x),
            r,
            r * 0.8,
            r * 2.0
        );
        x += r * 2.0;
    }
    d += "L1920 1600Z";
    c.add(&shape(&d, &land));
    c.add(&with(line(&d, "#8aa0c8", 1.6), r#"opacity=".35""#));
    let tex = c.dabs(
        "lnd9t",
        200.0,
        200,
        &["#1e3428", "#0a140e", "#24402e"],
        8.0,
        2.4,
        9,
    );
    c.add(&with(shape(&d, &tex), r#"opacity=".55""#));
    // woods of holm oak on the hill, around the cascade
    let crowns = [canopy_stamp(c, 0), canopy_stamp(c, 1), canopy_stamp(c, 2)];
    for _ in 0..520 {
        let x = rng.range(300.0, 1320.0);
        let top = skyline(x) + 24.0;
        let y = rng.range(top, top + 300.0);
        if y > 560.0
            || (x > 1070.0 && y > 330.0)
            || !tr.clear(x - 34.0, y - 60.0, x + 34.0, y, 20.0)
            || near_cascade(x, y)
        {
            continue;
        }
        let s = depth(y) * rng.range(0.7, 1.0);
        l.put(
            y,
            tree(
                &crowns[(x as usize) % 3],
                x,
                y,
                s,
                (x as usize).is_multiple_of(2),
                0.0,
            ),
        );
    }
}

/// Where the Grand Cascade falls: its centre line, crest and foot.
const CASCADE: (f32, f32, f32) = (470.0, 236.0, 430.0);

/// Whether (x, y) lies on the Grand Cascade or its basin.
fn near_cascade(x: f32, y: f32) -> bool {
    let (cx, top, foot) = CASCADE;
    ((x - cx).abs() < 90.0 && y > top - 30.0 && y < foot)
        || ((x - cx) / 160.0).powi(2) + ((y - foot - 24.0) / 80.0).powi(2) < 1.0
}

/// The Grand Cascade: water falling from the crest of the hill in curtains over rocky ledges,
/// widening as it comes down through the woods into a great basin with jets at its foot.
fn grand_cascade(c: &mut Canvas, l: &mut Layer, rng: &mut Rng) {
    let (cx, top, foot) = CASCADE;
    note_flat(Life::Fall {
        b: [cx - 90.0, top - 10.0, cx + 90.0, foot + 20.0],
    });
    let curtain = c.linb(
        "csw",
        (0.0, 0.0),
        (0.0, 1.0),
        &[
            (0.0, "#f4f8ff", 1.0),
            (0.5, "#a8c4e8", 1.0),
            (1.0, "#5a7aa8", 1.0),
        ],
    );
    let mist = c.glow("#dfeaff");
    let steps = 5;
    let mut s = String::new();
    for i in 0..steps {
        let k = i as f32 / steps as f32;
        let (y0, y1) = (
            top + (foot - top) * k,
            top + (foot - top) * (k + 1.0 / steps as f32),
        );
        let w = 34.0 + 46.0 * k + rng.range(-6.0, 6.0);
        let cx = cx + rng.range(-7.0, 7.0);
        // the ledge and the rocks on either side
        let mut rocks = String::new();
        for side in [-1.0, 1.0] {
            for j in 0..3 {
                let r = rng.range(14.0, 22.0);
                rocks += &blob(
                    rng,
                    cx + side * (w + 8.0 + j as f32 * 14.0),
                    y0 + 10.0 + j as f32 * 9.0,
                    r,
                    0.8,
                    7,
                    0.3,
                );
            }
        }
        s += &shape(&rocks, "#262a34");
        s += &with(
            shape(&rocks, "none"),
            r##"stroke="#5a6a88" stroke-width="1.2" opacity=".3""##,
        );
        s += &shape(
            &nf!(
                "M{} {}Q{} {} {} {}V{}Q{} {} {} {}Z",
                cx - w - 6.0,
                y0 + 2.0,
                cx,
                y0 - 8.0,
                cx + w + 6.0,
                y0 + 2.0,
                y0 + 10.0,
                cx,
                y0,
                cx - w - 6.0,
                y0 + 10.0
            ),
            "#3a3e4a",
        );
        // the falling curtain with its streaks, and the foam where it lands
        s += &shape(
            &nf!(
                "M{} {}Q{} {} {} {}L{} {}H{}Z",
                cx - w,
                y0 + 4.0,
                cx,
                y0 - 4.0,
                cx + w,
                y0 + 4.0,
                cx + w + 4.0,
                y1,
                cx - w - 4.0
            ),
            &curtain,
        );
        let mut streaks = String::new();
        let mut x = cx - w + 5.0;
        while x < cx + w {
            streaks += &nf!("M{} {}V{}", x, y0 + 6.0, y1 - rng.range(2.0, 14.0));
            x += rng.range(5.0, 9.0);
        }
        s += &with(line(&streaks, "#ffffff", 1.2), r#"opacity=".6""#);
        let mut foam = String::new();
        let mut x = cx - w - 4.0;
        while x < cx + w + 4.0 {
            let r = rng.range(6.0, 10.0);
            foam += &blob(rng, x, y1, r, 0.6, 6, 0.3);
            x += 9.0;
        }
        s += &shape(&foam, "#f4f8ff");
    }
    s += &with(
        ellipse(cx, foot - 10.0, 130.0, 60.0, &mist),
        r#"opacity=".6""#,
    );
    l.put(foot - 2.0, s);
    // the basin at the foot, its jets and their spray
    let by = foot + 24.0;
    let pool = c.radb(
        "csp",
        0.45,
        0.35,
        &[
            (0.0, "#a8c8e8", 1.0),
            (0.6, "#3a6a98", 1.0),
            (1.0, "#1a2e50", 1.0),
        ],
    );
    c.add(&ellipse(cx, by + 6.0, 150.0, 64.0, "#5a5450"));
    c.add(&ellipse(cx, by, 150.0, 64.0, "#e8e0d0"));
    c.add(&ellipse(cx, by + 2.0, 138.0, 56.0, &pool));
    note_flat(Life::Water {
        b: [cx - 120.0, by - 40.0, cx + 120.0, by + 44.0],
    });
    let warm = c.glow("#ffd890");
    c.add(&with(
        ellipse(cx + 50.0, by + 16.0, 70.0, 16.0, &warm),
        r#"opacity=".5""#,
    ));
    let mut jets = String::new();
    for k in 0..6 {
        let a = (30.0 + k as f32 * 24.0).to_radians();
        let (jx, jy) = (cx + 110.0 * a.cos(), by + 40.0 * a.sin());
        jets += &nf!(
            "M{} {}Q{} {} {} {}",
            jx,
            jy,
            jx + (cx - jx) * 0.3,
            jy - 44.0,
            jx + (cx - jx) * 0.6,
            jy - 8.0
        );
    }
    l.put(
        by + 60.0,
        with(line(&jets, "#f4faff", 1.6), r#"opacity=".8""#),
    );
}

/// Baroque gardens all around: parterres of clipped box on coloured gravel, a long canal with
/// jets, fountains, bosquets of clipped trees in allées, yew cones and gilded obelisks.
fn royal_gardens(c: &mut Canvas, tr: &Track, l: &mut Layer, rng: &mut Rng) {
    let gravel = "#7a7466";
    let pt = parterre_stamp(c);
    // the walks of the west garden, then its parterres
    c.add(&line(
        "M240 480V1600M20 730H470M20 990H470M20 1250H470M20 1510H470",
        gravel,
        20.0,
    ));
    c.add(&with(
        line(
            "M240 480V1600M20 730H470M20 990H470M20 1250H470M20 1510H470",
            "#a49c88",
            12.0,
        ),
        r#"opacity=".5""#,
    ));
    for y in [600.0, 860.0, 1120.0, 1380.0] {
        c.add(&format!(r##"<use href="#{pt}" x="240" y="{y}"/>"##));
    }
    // the long canal inside the bend, with a row of jets and the torches in it
    let canal = c.lin(
        "cnl",
        (0.0, 1250.0),
        (0.0, 1330.0),
        &[
            (0.0, "#1a2e50", 1.0),
            (0.5, "#3a5a88", 1.0),
            (1.0, "#1a2a48", 1.0),
        ],
    );
    c.add(&rect(600.0, 1236.0, 560.0, 100.0, "#2a2a2a"));
    c.add(&rect(606.0, 1242.0, 548.0, 88.0, "#e0d8c8"));
    c.add(&rect(616.0, 1252.0, 528.0, 68.0, &canal));
    note_flat(Life::Water {
        b: [616.0, 1252.0, 1144.0, 1320.0],
    });
    let mut glint = String::new();
    for _ in 0..30 {
        glint += &nf!(
            "M{} {}h{}",
            rng.range(620.0, 1120.0),
            rng.range(1258.0, 1316.0),
            rng.range(4.0, 9.0)
        );
    }
    c.add(&with(line(&glint, "#ffd890", 1.4), r#"opacity=".5""#));
    let (mut jets, mut spray) = (String::new(), String::new());
    let mut x = 640.0;
    while x < 1130.0 {
        jets += &nf!("M{} 1290v-22", x);
        spray += &ellipse(x, 1268.0, 6.0, 3.4, "#f4faff");
        x += 44.0;
    }
    l.put(
        1290.0,
        with(line(&jets, "#eef6ff", 1.4), r#"opacity=".7""#)
            + &format!(r#"<g fill-opacity=".5">{spray}</g>"#),
    );
    let fnt = grand_fountain(c, 760.0, 1460.0);
    l.put(1460.0, fnt);
    // bosquets east of the way: hedged groves of dense trees around a fountain
    let crowns = [canopy_stamp(c, 0), canopy_stamp(c, 1), canopy_stamp(c, 2)];
    for (bx0, by0, bx1, by1) in [
        (1470.0, 1030.0, 1610.0, 1170.0),
        (1750.0, 1030.0, 1930.0, 1170.0),
        (1470.0, 1420.0, 1610.0, 1560.0),
        (1750.0, 1420.0, 1930.0, 1560.0),
    ] {
        c.add(&rect(bx0, by0, bx1 - bx0, by1 - by0, "#0a140e"));
        let mut y = by0 + 30.0;
        let mut row = 0;
        while y < by1 {
            let mut x = bx0 + 16.0 + (row % 2) as f32 * 16.0;
            while x < bx1 - 10.0 {
                l.put(
                    y,
                    tree(
                        &crowns[(row + (x as usize)) % 3],
                        x,
                        y,
                        0.95,
                        row % 2 == 0,
                        0.0,
                    ),
                );
                x += 32.0;
            }
            y += 26.0;
            row += 1;
        }
        l.put(by1 + 4.0, hedge(bx0, by1 + 4.0, bx1, 20.0));
    }
    c.add(&with(
        ellipse(1680.0, 1300.0, 130.0, 80.0, gravel),
        r#"opacity=".9""#,
    ));
    let f2 = grand_fountain(c, 1680.0, 1300.0);
    l.put(1300.0, f2);
    // yew cones and gilded obelisks marking the walks
    let cone = cone_stamp(c);
    let mut spots: Vec<(f32, f32, bool)> = Vec::new();
    for y in [730.0, 990.0, 1250.0, 1510.0] {
        spots.extend([
            (30.0, y, true),
            (450.0, y, true),
            (120.0, y, false),
            (360.0, y, false),
        ]);
    }
    spots.extend([
        (620.0, 1220.0, true),
        (1150.0, 1220.0, true),
        (620.0, 1360.0, false),
        (1150.0, 1360.0, false),
        (1440.0, 1040.0, true),
        (1900.0, 1040.0, true),
        (1900.0, 1560.0, true),
        (900.0, 1200.0, false),
        (860.0, 1360.0, false),
        (1000.0, 1360.0, false),
    ]);
    for (x, y, ob) in spots {
        if !tr.clear(x - 16.0, y - 120.0, x + 16.0, y, 30.0) {
            continue;
        }
        if ob {
            let o = obelisk(c, x, y, 120.0);
            l.put(y, o);
        } else {
            l.put(y, tree(&cone, x, y, 1.0, false, 16.0));
        }
    }
    // a round lawn with an obelisk between the way and the palace
    c.add(&ellipse(890.0, 800.0, 124.0, 54.0, "#4e4c42"));
    c.add(&ellipse(890.0, 800.0, 110.0, 46.0, "#24402e"));
    c.add(&with(
        ellipse(890.0, 800.0, 110.0, 46.0, "none"),
        r##"stroke="#10200f" stroke-width="6""##,
    ));
    let o = obelisk(c, 890.0, 806.0, 110.0);
    l.put(806.0, o);
    // the fountain below the hill, framed by cypresses
    let f3 = grand_fountain(c, 900.0, 640.0);
    l.put(640.0, f3);
    let cy = cypress_stamp(c);
    for (x, y) in [
        (1010.0, 560.0),
        (1030.0, 700.0),
        (790.0, 560.0),
        (1040.0, 840.0),
        (1000.0, 1000.0),
        (40.0, 470.0),
        (440.0, 470.0),
    ] {
        if tr.clear(x - 16.0, y - 110.0, x + 16.0, y, 20.0) && !near_cascade(x, y) {
            l.put(y, tree(&cy, x, y, 1.2, false, 20.0));
        }
    }
}

/// A clipped hedge standing along y from x0 to x1, `h` tall, its top lit by the moon.
fn hedge(x0: f32, y: f32, x1: f32, h: f32) -> String {
    let mut s = rect(x0, y - h, x1 - x0, h, "#10201a");
    s += &rect(x0, y - h - 8.0, x1 - x0, 8.0, "#2e4a3a");
    s += &with(
        line(&nf!("M{} {}H{}", x0, y - h - 7.0, x1), "#6a8a90", 1.2),
        r#"opacity=".6""#,
    );
    s
}

/// A parterre de broderie, 240 by 150: scrolls of clipped box on red and pale gravels, framed
/// by a low hedge, with a gilded finial at the centre.
fn parterre_stamp(c: &mut Canvas) -> String {
    c.stamp("ptr", |_| {
        let mut s = rect(-120.0, -75.0, 240.0, 150.0, "#5a584c");
        s += &rect(-108.0, -63.0, 216.0, 126.0, "#8a8674");
        for (x, y) in [(-62.0, -30.0), (62.0, -30.0), (-62.0, 30.0), (62.0, 30.0)] {
            s += &ellipse(x, y, 26.0, 12.0, "#7a4a3c");
        }
        s += &with(rect(-108.0, -63.0, 216.0, 126.0, "none"), r##"stroke="#10200f" stroke-width="7""##);
        s += &with(rect(-108.0, -63.0, 216.0, 126.0, "none"), r##"stroke="#3a5a3a" stroke-width="1.6" transform="translate(-1 -2)""##);
        let scroll = "M-8 -6C-30 -6 -40 -40 -70 -40C-96 -40 -96 -10 -76 -10C-62 -10 -62 -28 -74 -28M-20 -50C-40 -56 -60 -52 -84 -54M-14 -20C-24 -30 -26 -44 -14 -50C-4 -54 2 -44 -6 -40";
        let mut d = String::new();
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            d += &format!(r#"<path d="{scroll}" transform="scale({sx} {sy})"/>"#);
        }
        s += &format!(r##"<g fill="none" stroke="#14261a" stroke-width="7" stroke-linecap="round">{d}</g><g fill="none" stroke="#3e6a44" stroke-width="2" stroke-linecap="round" transform="translate(-1 -1.6)">{d}</g>"##);
        s += &circle(0.0, 0.0, 18.0, "#e8e0d0");
        s += &circle(0.0, 0.0, 14.0, "#3a5a80");
        s += &with(circle(0.0, 0.0, 14.0, "none"), r##"stroke="#a8c8e8" stroke-width="1" stroke-dasharray="3 4""##);
        s
    })
}

/// A clipped yew cone, 60 tall.
fn cone_stamp(c: &mut Canvas) -> String {
    c.stamp("cone", |_| {
        let mut s = shape("M-16 0Q-12 -40 0 -62Q12 -40 16 0Z", "#0e1c14");
        s += &shape("M-12 -4Q-9 -38 0 -58Q-2 -30 -2 -4Z", "#24402c");
        s += &with(
            line(
                "M-10 -14Q0 -18 10 -14M-7 -30Q0 -33 7 -30M-4 -44Q0 -46 4 -44",
                "#3e5e44",
                1.4,
            ),
            r#"opacity=".7""#,
        );
        s
    })
}

/// A stone obelisk on a pedestal with a gilded tip catching the light.
fn obelisk(c: &mut Canvas, x: f32, y: f32, h: f32) -> String {
    let gold = c.glow("#ffd070");
    let mut s = ground_shadow(x + 10.0, y + 2.0, 22.0, 5.0, 0.4);
    s += &rect(x - 14.0, y - 22.0, 28.0, 22.0, "#6a645c");
    s += &rect(x - 16.0, y - 26.0, 32.0, 5.0, "#a8a094");
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x - 9.0,
            y - 26.0,
            x - 5.0,
            y - h,
            x + 5.0,
            x + 9.0,
            y - 26.0
        ),
        "#9a8e84",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x - 9.0,
            y - 26.0,
            x - 5.0,
            y - h,
            x,
            x,
            y - 26.0
        ),
        "#5a544e",
    );
    s += &shape(
        &nf!(
            "M{} {}L{} {}L{} {}Z",
            x - 5.0,
            y - h,
            x,
            y - h - 14.0,
            x + 5.0,
            y - h
        ),
        "#f0c860",
    );
    s += &with(circle(x, y - h - 6.0, 14.0, &gold), r#"opacity=".6""#);
    s
}

/// The forecourt of the palace: pale paving, a gilded railing along its front with the royal
/// gate, two fountains, candelabra, and the red-and-gold carpet from the way to the door.
fn forecourt(c: &mut Canvas, l: &mut Layer) {
    let pav = c.def("pav9", |id| {
        format!(r##"<pattern id="{id}" patternUnits="userSpaceOnUse" width="44" height="44"><rect width="44" height="44" fill="#e6dcc8"/><path d="M22 0L44 22L22 44L0 22Z" fill="#b8ac98"/><path d="M22 0L44 22L22 44L0 22Z" fill="none" stroke="#d8b860" stroke-width=".8"/></pattern>"##)
    });
    c.add(&shape("M1080 790H1790L1810 960H1100Z", &pav));
    let warm = c.glow("#ffc870");
    c.add(&with(
        ellipse(1430.0, 860.0, 420.0, 120.0, &warm),
        r#"opacity=".6""#,
    ));
    // the carpet: from the door, through the gate and over the rill to the way
    let pts: Vec<(f32, f32)> = (0..=30)
        .map(|i| {
            cubic(
                [
                    (1430.0, 790.0),
                    (1430.0, 980.0),
                    (1380.0, 1060.0),
                    (1316.0, 1120.0),
                ],
                i as f32 / 30.0,
            )
        })
        .collect();
    let d = polyline(&pts);
    c.add(&with(line(&d, "#0a0810", 70.0), r#"opacity=".3""#));
    c.add(&line(&d, "#cfc6b4", 64.0));
    c.add(&line(&d, "#d8a840", 50.0));
    c.add(&line(&d, "#7a0e1e", 44.0));
    c.add(&line(&d, "#b01830", 36.0));
    c.add(&with(
        line(&d, "#f0c860", 3.0),
        r#"stroke-dasharray="0 16""#,
    ));
    for off in [-18.0, 18.0] {
        c.add(&line(&polyline(&offset(&pts, off)), "#f0c860", 1.2));
    }
    // fountains and candelabra in the court
    for x in [1220.0, 1640.0] {
        let f = fountain(c, x, 880.0, 46.0);
        l.put(880.0, f);
    }
    for x in [1120.0, 1340.0, 1520.0, 1740.0] {
        let lp = candelabra(c, x, 930.0, 76.0);
        l.put(930.0, lp);
    }
    // the gilded railing with spear tips, the gate posts crowned with urns
    let mut bars = String::new();
    let mut tips = String::new();
    let mut x: f32 = 1104.0;
    while x < 1800.0 {
        if (x - 1430.0).abs() > 40.0 {
            bars += &nf!("M{} 962V926", x);
            tips += &nf!("M{} 926l-2.4 4h4.8Z", x);
        }
        x += 9.0;
    }
    let mut rail = String::new();
    rail += &line(&bars, "#1a1418", 2.4);
    rail += &line(
        "M1100 944H1390M1470 944H1806M1100 930H1390M1470 930H1806",
        "#c9a040",
        2.0,
    );
    rail += &shape(&tips, "#f0c860");
    for gx in [1390.0, 1470.0] {
        rail += &rect(gx - 9.0, 900.0, 18.0, 64.0, "#d8ccb4");
        rail += &rect(gx - 11.0, 896.0, 22.0, 6.0, "#efe4cc");
        rail += &shape(
            &nf!(
                "M{} 896c-8 0 -10 -12 -4 -16c-3 -5 1 -9 4 -9c3 0 7 4 4 9c6 4 4 16 -4 16Z",
                gx
            ),
            "#e8c060",
        );
    }
    rail += &line("M1399 960V920Q1430 900 1461 920V960", "#c9a040", 2.4);
    rail += &with(
        line(
            "M1408 960V926M1416 960V918M1424 960V914M1436 960V914M1444 960V918M1452 960V926",
            "#c9a040",
            1.6,
        ),
        "",
    );
    l.put(964.0, rail);
}

/// The channel of a hundred fountains along the right of the way: a marble rill in which small
/// jets arc from the kerb, falling in short cascades where the way climbs.
fn water_rill(c: &mut Canvas, tr: &Track) {
    let mut pts: Vec<(f32, f32)> = tr
        .side_pts(0.0, 0.78, 96.0)
        .into_iter()
        .filter(|p| tr.dist(p.0, p.1) > 92.0)
        .collect();
    for p in pts.iter_mut() {
        for s in tr.stops {
            let (dx, dy) = (p.0 - s.0, p.1 - s.1);
            let d = (dx * dx + dy * dy).sqrt();
            if d < 112.0 {
                *p = (s.0 + dx / d * 112.0, s.1 + dy / d * 112.0);
            }
        }
    }
    let d = polyline(&pts);
    let water = c.lin(
        "rlw",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[(0.0, "#2a4060", 1.0), (1.0, "#1a2c48", 1.0)],
    );
    c.add(&with(line(&d, "#05080c", 38.0), r#"opacity=".4""#));
    c.add(&line(&d, "#e8e2d4", 28.0));
    c.add(&line(&d, &water, 16.0));
    if let Some(&(ex, ey)) = pts.last() {
        c.add(&ellipse(ex, ey, 30.0, 18.0, "#e8e2d4"));
        c.add(&ellipse(ex, ey, 22.0, 12.0, &water));
    }
    c.add(&with(
        line(&d, "#b8d4f4", 3.0),
        r#"opacity=".5" transform="translate(-1 -3)""#,
    ));
    c.add(&with(
        band(&d, "#ffffff", 20.0),
        r#"stroke-dasharray="2 70" opacity=".8""#,
    ));
    c.add(&with(
        band(&d, "#ffd890", 16.0),
        r#"stroke-dasharray="1 23" stroke-dashoffset="-11" opacity=".5""#,
    ));
    let mut jets = String::new();
    for w in pts.windows(2).step_by(3) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / l, dx / l);
        jets += &nf!(
            "M{} {}Q{} {} {} {}",
            a.0 + nx * 16.0,
            a.1 + ny * 16.0,
            a.0 + nx * 10.0,
            a.1 + ny * 10.0 - 18.0,
            a.0 + nx * 2.0,
            a.1 + ny * 2.0 - 2.0
        );
    }
    c.add(&with(line(&jets, "#f0f8ff", 1.3), r#"opacity=".8""#));
}

/// The royal way: white marble in great slabs bordered with gold, gilded fleurs-de-lis inlaid
/// along it, round landings with a golden sun in a ring of lapis, steps up the hill, and the
/// red-and-gold carpet on the last ascent.
fn royal_way(c: &mut Canvas, tr: &Track) {
    let d = path_d(9);
    let marble = flagstones(
        c,
        "mbl9",
        110.0,
        2,
        "#c8c0b4",
        &["#f4f0e8", "#ece6dc", "#f8f4ec", "#e8e2d8"],
        93,
    );
    c.add(&with(line(&d, "#05080c", 156.0), r#"opacity=".5""#));
    c.add(&line(&d, "#8a8478", 128.0));
    c.add(&line(&d, "#f4f0e8", 122.0));
    c.add(&line(&d, &marble, 110.0));
    for off in [-48.0, 48.0] {
        c.add(&line(
            &polyline(&tr.side_pts(0.0, 1.0, off)),
            "#d8b050",
            3.0,
        ));
    }
    for off in [-42.0, 42.0] {
        c.add(&line(
            &polyline(&tr.side_pts(0.0, 1.0, off)),
            "#d8b050",
            1.1,
        ));
    }
    // gilded fleurs-de-lis along the axis
    let fl = c.id("fl9");
    c.defs += &format!(
        r##"<g id="{fl}" fill="#e0b850" stroke="#8a6420" stroke-width=".7"><path d="M0 -17C6 -10 6 -2 2 4H-2C-6 -2 -6 -10 0 -17Z"/><path d="M-2 2C-9 -1 -17 -3 -15 -11C-13 -15 -6 -13 -8 -7C-9 -4 -6 -1 -2 2Z"/><path d="M2 2C9 -1 17 -3 15 -11C13 -15 6 -13 8 -7C9 -4 6 -1 2 2Z"/><rect x="-8" y="3" width="16" height="3.4"/><path d="M-2 7L-6 13L0 10L6 13L2 7Z"/></g>"##
    );
    for t in tr.every(0.02, 0.8, 120.0, 110.0) {
        let (p, dir) = tr.at(t);
        c.add(&format!(
            r##"<use href="#{fl}" transform="translate({} {}) rotate({})"/>"##,
            f(p.0),
            f(p.1),
            f(angle(dir) + 90.0)
        ));
    }
    // the carpet on the last ascent, and the steps up the hill
    let last = polyline(&tr.side_pts(0.8, 1.0, 0.0));
    c.add(&line(&last, "#d8a840", 52.0));
    c.add(&line(&last, "#7a0e1e", 46.0));
    c.add(&line(&last, "#b01830", 38.0));
    c.add(&with(
        band(&last, "#f0c860", 3.0),
        r#"stroke-dasharray="3 13""#,
    ));
    for off in [-19.0, 19.0] {
        c.add(&line(
            &polyline(&tr.side_pts(0.8, 1.0, off)),
            "#f0c860",
            1.4,
        ));
    }
    let climb = polyline(&tr.side_pts(0.84, 1.0, 0.0));
    c.add(&with(
        band(&climb, "#5a4a40", 112.0),
        r#"stroke-dasharray="3 15" opacity=".45""#,
    ));
    c.add(&with(
        band(&climb, "#ffffff", 112.0),
        r#"stroke-dasharray="1.2 16.8" stroke-dashoffset="-3" opacity=".7""#,
    ));
    // moonlight on the marble, gold toward the palace and the torches
    let sheen = c.lin(
        "rsh",
        (0.0, 0.0),
        (0.0, REGION_H),
        &[
            (0.0, "#3a4a80", 0.3),
            (0.5, "#c89040", 0.12),
            (1.0, "#2a3a70", 0.25),
        ],
    );
    c.add(&line(&d, &sheen, 122.0));
    // landings: a golden sun in a ring of lapis lazuli
    let sun = c.id("sun9");
    let mut rays = String::new();
    for i in 0..24 {
        let a = (i as f32 * 15.0).to_radians();
        let (r0, r1, w) = if i % 2 == 0 {
            (24.0, 60.0, 0.09)
        } else {
            (24.0, 46.0, 0.07)
        };
        rays += &poly(&[
            (r0 * (a - w).cos(), r0 * (a - w).sin()),
            (r1 * a.cos(), r1 * a.sin()),
            (r0 * (a + w).cos(), r0 * (a + w).sin()),
        ]);
    }
    c.defs += &format!(
        r##"<g id="{sun}"><circle r="84" fill="#c9a040"/><circle r="80" fill="#14206a"/><circle r="70" fill="#c9a040"/><circle r="67" fill="#f4f0e8"/><path d="{rays}" fill="#e0b850" stroke="#9a7428" stroke-width=".8"/><circle r="24" fill="#e8c060" stroke="#9a7428" stroke-width="1.2"/><circle r="75" fill="none" stroke="#e8c060" stroke-width="1" stroke-dasharray="2 6"/></g>"##
    );
    let shade = c.radb(
        "lsh9",
        0.4,
        0.3,
        &[
            (0.0, "#fff4e0", 0.12),
            (0.7, "#2a3060", 0.08),
            (1.0, "#1a2050", 0.3),
        ],
    );
    for (x, y) in tr.stops {
        c.add(&with(
            circle(x, y + 6.0, 98.0, "#05080c"),
            r#"opacity=".45""#,
        ));
        c.add(&with(
            circle(x, y, 92.0, "#f4f0e8"),
            r##"stroke="#8a8478" stroke-width="4""##,
        ));
        c.add(&format!(
            r##"<use href="#{sun}" x="{}" y="{}"/>"##,
            f(x),
            f(y)
        ));
        c.add(&circle(x, y, 92.0, &shade));
    }
}

/// Along the left of the way: marble urns on pedestals and torches burning in gilded tripods,
/// in turn; a pair of torches at every landing.
fn way_props(c: &mut Canvas, tr: &Track, l: &mut Layer) {
    for (i, t) in tr.every(0.02, 0.99, 78.0, 112.0).into_iter().enumerate() {
        let (x, y) = tr.side_pt(t, -84.0);
        if tr.dist(x, y) < 80.0 || near_cascade(x, y) {
            continue;
        }
        if i % 2 == 0 {
            let pool = light_pool(c, x, y + 4.0, 80.0, "#ffb050", 0.55);
            c.add(&pool);
            let b = brazier(c, x, y);
            l.put(y, b);
        } else {
            l.put(y, urn(x, y));
        }
    }
    for (x, y) in tr.stops {
        for side in [-1.0, 1.0] {
            let b = brazier(c, x + 108.0 * side, y + 4.0);
            l.put(y + 4.0, b);
        }
    }
}

/// A torch: a flame in a gilded bowl on a tall tripod, with its glow.
fn brazier(c: &mut Canvas, x: f32, y: f32) -> String {
    let fire = c.linb(
        "fire",
        (0.0, 1.0),
        (0.0, 0.0),
        &[
            (0.0, "#fff4c0", 1.0),
            (0.4, "#ffb030", 1.0),
            (1.0, "#d83a10", 0.9),
        ],
    );
    let g = c.glow("#ffa040");
    let top = y - 52.0;
    note(
        y,
        Life::Lamp {
            x,
            y: top - 12.0,
            r: 34.0,
            fire: true,
        },
    );
    let mut s = ground_shadow(x + 4.0, y + 1.0, 12.0, 3.4, 0.4);
    s += &line(
        &nf!(
            "M{} {}L{} {}M{} {}L{} {}M{} {}V{}",
            x - 9.0,
            y,
            x - 2.0,
            top + 6.0,
            x + 9.0,
            y,
            x + 2.0,
            top + 6.0,
            x,
            y - 2.0,
            top + 6.0
        ),
        "#a88030",
        2.2,
    );
    s += &shape(
        &nf!(
            "M{} {}Q{} {} {} {}Z",
            x - 11.0,
            top,
            x,
            top + 14.0,
            x + 11.0,
            top
        ),
        "#e0b850",
    );
    s += &rect(x - 12.0, top - 2.0, 24.0, 3.0, "#f8dc8a");
    s += &circle(x, top - 10.0, 46.0, &g);
    s += &shape(
        &nf!(
            "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
            x - 8.0,
            top - 1.0,
            x - 10.0,
            top - 12.0,
            x - 2.0,
            top - 16.0,
            x,
            top - 28.0,
            x + 3.0,
            top - 18.0,
            x + 10.0,
            top - 12.0,
            x + 8.0,
            top - 1.0
        ),
        &fire,
    );
    s += &shape(
        &nf!(
            "M{} {}C{} {} {} {} {} {}Z",
            x - 3.0,
            top - 1.0,
            x - 4.0,
            top - 8.0,
            x + 2.0,
            top - 12.0,
            x + 3.0,
            top - 1.0
        ),
        "#fffae0",
    );
    s
}

/// A marble urn on a pedestal, garlanded in gold.
fn urn(x: f32, y: f32) -> String {
    let mut s = ground_shadow(x + 6.0, y + 1.0, 14.0, 4.0, 0.4);
    s += &rect(x - 9.0, y - 30.0, 18.0, 30.0, "#d8d0c0");
    s += &rect(x - 9.0, y - 30.0, 6.0, 30.0, "#a8a090");
    s += &rect(x - 11.0, y - 33.0, 22.0, 4.0, "#f0e8d8");
    s += &rect(x - 11.0, y - 3.0, 22.0, 3.0, "#a8a090");
    s += &shape(
        &nf!(
            "M{} {}h8l-1 -4C{} {} {} {} {} {}H{}C{} {} {} {} {} {}l-1 4Z",
            x - 4.0,
            y - 33.0,
            x + 12.0,
            y - 40.0,
            x + 12.0,
            y - 52.0,
            x + 7.0,
            y - 56.0,
            x - 7.0,
            x - 12.0,
            y - 52.0,
            x - 12.0,
            y - 40.0,
            x - 3.0,
            y - 37.0
        ),
        "#ece4d4",
    );
    s += &shape(
        &nf!(
            "M{} {}C{} {} {} {} {} {}L{} {}C{} {} {} {} {} {}Z",
            x - 3.0,
            y - 37.0,
            x - 12.0,
            y - 40.0,
            x - 12.0,
            y - 52.0,
            x - 7.0,
            y - 56.0,
            x - 2.0,
            y - 56.0,
            x - 6.0,
            y - 50.0,
            x - 6.0,
            y - 42.0,
            x,
            y - 37.0
        ),
        "#b8b0a0",
    );
    s += &rect(x - 8.0, y - 59.0, 16.0, 3.0, "#e8c060");
    s += &line(
        &nf!("M{} {}q{} 6 {} 0", x - 10.0, y - 48.0, 10.0, 20.0),
        "#e8c060",
        1.4,
    );
    s += &circle(x, y - 62.0, 3.0, "#e8c060");
    s
}

/// The seven of coins, the settebello, as a great golden medallion: seven gold coins on a
/// crimson field (two columns of three and one at the heart, as on the card) in a beaded gold
/// frame, a glory of rays behind and the royal crown above.
fn settebello(c: &mut Canvas, x: f32, y: f32, r: f32) -> String {
    let gold = c.radb(
        "sbg",
        0.35,
        0.3,
        &[
            (0.0, "#fff6c8", 1.0),
            (0.45, "#e8c060", 1.0),
            (1.0, "#8a5a14", 1.0),
        ],
    );
    let field = c.radb(
        "sbf",
        0.4,
        0.35,
        &[(0.0, "#c0203a", 1.0), (1.0, "#5a0814", 1.0)],
    );
    let glory = c.glow("#ffd060");
    let mut s = circle(x, y, r * 2.8, &glory);
    let mut rays = String::new();
    for i in 0..32 {
        let a = (i as f32 * 11.25).to_radians();
        let (r1, w) = if i % 2 == 0 {
            (r * 1.62, 0.07)
        } else {
            (r * 1.32, 0.05)
        };
        rays += &poly(&[
            (x + r * (a - w).cos(), y + r * (a - w).sin()),
            (x + r1 * a.cos(), y + r1 * a.sin()),
            (x + r * (a + w).cos(), y + r * (a + w).sin()),
        ]);
    }
    s += &shape(&rays, "#f0c860");
    s += &circle(x, y + 3.0, r + 2.0, "#3a2408");
    s += &circle(x, y, r, &gold);
    s += &circle(x, y, r * 0.84, &field);
    s += &with(
        circle(x, y, r * 0.84, "none"),
        r##"stroke="#5a3a0a" stroke-width="1.6""##,
    );
    let mut beads = String::new();
    for i in 0..36 {
        let a = (i as f32 * 10.0).to_radians();
        beads += &nf!("M{} {}h.1", x + r * 0.92 * a.cos(), y + r * 0.92 * a.sin());
    }
    s += &line(&beads, "#fff4c8", r * 0.06);
    let k = r / 60.0;
    let coin_r = 10.5 * k;
    for (cx, cy) in [
        (-24.0, -27.0),
        (24.0, -27.0),
        (-24.0, 0.0),
        (24.0, 0.0),
        (-24.0, 27.0),
        (24.0, 27.0),
        (0.0, 0.0),
    ] {
        let (px, py) = (x + cx * k, y + cy * k);
        s += &circle(px + 1.0, py + 1.6, coin_r, "#3a1a08");
        s += &circle(px, py, coin_r, &gold);
        s += &with(
            circle(px, py, coin_r * 0.78, "none"),
            r##"stroke="#8a5a14" stroke-width="1""##,
        );
        s += &shape(
            &star(px, py, coin_r * 0.6, coin_r * 0.26, 8, -90.0),
            "#fff6d0",
        );
        s += &circle(px, py, coin_r * 0.18, "#b07a20");
    }
    // the crown
    s += &format!(
        r##"<g transform="translate({} {}) scale({})">{}<g fill="{gold}" stroke="#6a4410" stroke-width="1">{}</g>{}</g>"##,
        f(x),
        f(y - r - 26.0 * k),
        f(k * 0.95),
        crown_velvet("#7a0e1e", "#4a0810"),
        crown_paths(),
        crown_detail(&GOLD, "#c0203a", "#fff8e8")
    );
    s
}

/// The Royal Palace of Caserta at night, its whole length floodlit: a long symmetric façade of
/// five storeys between end pavilions, the central portico of giant columns, the golden dome,
/// royal banners and flags, and the settebello blazing above the entrance.
fn caserta(c: &mut Canvas, l: &mut Layer) {
    let (x0, x1, base, top, cx) = (1090.0, 1770.0, 780.0, 474.0, 1430.0);
    let wall = c.lin(
        "pwl",
        (0.0, 400.0),
        (0.0, 780.0),
        &[
            (0.0, "#5a4058", 1.0),
            (0.45, "#a8704e", 1.0),
            (1.0, "#d89a62", 1.0),
        ],
    );
    let trav = c.lin(
        "ptv",
        (0.0, 380.0),
        (0.0, 780.0),
        &[
            (0.0, "#a8a0b0", 1.0),
            (0.5, "#ead8bc", 1.0),
            (1.0, "#fff0d4", 1.0),
        ],
    );
    let gold = c.linb(
        "pgd",
        (0.0, 0.0),
        (1.0, 1.0),
        &[
            (0.0, "#fff2b8", 1.0),
            (0.45, "#e8b840", 1.0),
            (1.0, "#8a5a10", 1.0),
        ],
    );
    let dome = c.linb(
        "pdm",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#7a5010", 1.0),
            (0.35, "#f8d878", 1.0),
            (0.55, "#fff2c0", 1.0),
            (1.0, "#8a5a14", 1.0),
        ],
    );
    let column = c.linb(
        "pcl",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#a89070", 1.0),
            (0.35, "#fff6e0", 1.0),
            (0.7, "#e8d4b0", 1.0),
            (1.0, "#8a7458", 1.0),
        ],
    );
    let door = c.linb(
        "pdr",
        (0.0, 0.0),
        (0.0, 1.0),
        &[(0.0, "#ffc860", 1.0), (1.0, "#fff6d8", 1.0)],
    );
    let banner = c.linb(
        "pbn",
        (0.0, 0.0),
        (1.0, 0.0),
        &[
            (0.0, "#0e1650", 1.0),
            (0.45, "#2a3a9a", 1.0),
            (1.0, "#101a58", 1.0),
        ],
    );
    let warm = c.glow("#ffd080");
    let mut s = with(
        ellipse(cx, 560.0, 560.0, 360.0, &c.glow("#ffb050")),
        r#"opacity=".5""#,
    );
    // the roof terrace and the golden dome over the centre
    s += &shape(
        &nf!(
            "M{} {}L{} {}H{}L{} {}Z",
            x0 + 8.0,
            top,
            x0 + 34.0,
            418.0,
            x1 - 34.0,
            x1 - 8.0,
            top
        ),
        "#4a4658",
    );
    s += &rect(cx - 92.0, 330.0, 184.0, 86.0, &trav);
    let mut drum = String::new();
    for k in 0..8 {
        let wx = cx - 80.0 + k as f32 * 21.0;
        drum += &nf!("M{} 400V362a6 6 0 0 1 12 0V400Z", wx);
    }
    s += &shape(&drum, &door);
    s += &rect(cx - 98.0, 324.0, 196.0, 8.0, "#fff2d8");
    s += &shape(
        &nf!(
            "M{} 326C{} 250 {} 200 {} 196C{} 200 {} 250 {} 326Z",
            cx - 92.0,
            cx - 90.0,
            cx - 40.0,
            cx,
            cx + 40.0,
            cx + 90.0,
            cx + 92.0
        ),
        &dome,
    );
    let mut ribs = String::new();
    for k in 1..8 {
        let bx = cx - 92.0 + 184.0 * k as f32 / 8.0;
        ribs += &nf!("M{} 198Q{} {} {} 326", cx, cx + (bx - cx) * 1.12, 240.0, bx);
    }
    s += &with(line(&ribs, "#8a5a14", 1.6), r#"opacity=".7""#);
    s += &rect(cx - 12.0, 168.0, 24.0, 30.0, "#fff0d0");
    s += &rect(cx - 6.0, 174.0, 12.0, 20.0, "#ffd070");
    s += &shape(
        &nf!("M{} 170Q{} 150 {} 170Z", cx - 15.0, cx, cx + 15.0),
        &gold,
    );
    s += &circle(cx, 146.0, 6.0, "#f8d878");
    s += &line(
        &nf!("M{} 140V124M{} 130H{}", cx, cx - 6.0, cx + 6.0),
        "#f8d878",
        2.4,
    );
    s += &circle(cx, 140.0, 60.0, &warm);
    // the long façade: ochre walls, travertine dressings, five storeys of lit windows
    s += &rect(x0, top, x1 - x0, base - top, &wall);
    s += &rect(x0, 696.0, x1 - x0, base - 696.0, &trav);
    let mut rust = String::new();
    for k in 0..6 {
        rust += &nf!("M{} {}H{}", x0, 708.0 + k as f32 * 13.0, x1);
    }
    s += &with(line(&rust, "#b09878", 1.0), r#"opacity=".6""#);
    for y in [600.0, 538.0, 486.0] {
        s += &rect(x0, y, x1 - x0, 5.0, "#f4e4c8");
    }
    let mut x = x0 + 112.0;
    while x < x1 - 100.0 {
        if (x - cx).abs() > 104.0 {
            s += &shape(&nf!("M{} 776V732a8 8 0 0 1 16 0V776Z", x - 8.0), &door);
            s += &rect(x - 9.0, 618.0, 18.0, 56.0, "#6a4a38");
            s += &rect(x - 7.0, 620.0, 14.0, 54.0, &door);
            s += &line(&nf!("M{} 620V674M{} 640h14", x, x - 7.0), "#a87a40", 0.9);
            s += &shape(
                &nf!("M{} 616L{} 606L{} 616Z", x - 12.0, x, x + 12.0),
                "#fff0d4",
            );
            s += &rect(x - 12.0, 674.0, 24.0, 4.0, "#fff0d4");
            s += &rect(x - 6.0, 550.0, 12.0, 32.0, &door);
            s += &rect(x - 5.0, 494.0, 10.0, 16.0, &door);
            s += &with(ellipse(x, 640.0, 22.0, 40.0, &warm), r#"opacity=".7""#);
        }
        x += 32.0;
    }
    // cornice, balustrade and urns along the skyline
    s += &rect(x0 - 4.0, top - 6.0, x1 - x0 + 8.0, 12.0, "#fff2d8");
    s += &rect(x0 - 4.0, top + 6.0, x1 - x0 + 8.0, 3.0, "#8a7060");
    s += &rect(x0 - 4.0, top + 1.0, x1 - x0 + 8.0, 1.6, "#e8c060");
    let mut bal = String::new();
    let mut x = x0;
    while x < x1 {
        bal += &nf!("M{} {}v-14", x, top - 7.0);
        x += 7.0;
    }
    s += &line(&bal, "#efe0c4", 3.0);
    s += &rect(x0 - 2.0, top - 26.0, x1 - x0 + 4.0, 6.0, "#fff2d8");
    let mut x = x0 + 40.0;
    while x < x1 {
        s += &shape(
            &nf!(
                "M{} {}c-7 0 -8 -10 -3 -13c-2 -4 0 -7 3 -7c3 0 5 3 3 7c5 3 4 13 -3 13Z",
                x,
                top - 26.0
            ),
            &gold,
        );
        x += 70.0;
    }
    // the end pavilions, a little higher, with flags flying
    for px in [x0 + 45.0, x1 - 45.0] {
        s += &rect(px - 52.0, top - 30.0, 104.0, base - top + 30.0, &wall);
        s += &rect(px - 52.0, top - 30.0, 12.0, base - top + 30.0, &trav);
        s += &rect(px + 40.0, top - 30.0, 12.0, base - top + 30.0, &trav);
        s += &rect(px - 52.0, 696.0, 104.0, base - 696.0, &trav);
        s += &rect(px - 56.0, top - 36.0, 112.0, 10.0, "#fff4dc");
        s += &shape(
            &nf!(
                "M{} {}L{} {}L{} {}Z",
                px - 58.0,
                top - 36.0,
                px,
                top - 70.0,
                px + 58.0,
                top - 36.0
            ),
            "#fff2d8",
        );
        s += &shape(
            &nf!(
                "M{} {}L{} {}L{} {}Z",
                px - 46.0,
                top - 39.0,
                px,
                top - 63.0,
                px + 46.0,
                top - 39.0
            ),
            "#c8a888",
        );
        s += &circle(px, top - 48.0, 7.0, "#e8c060");
        for wy in [496.0, 552.0, 624.0] {
            s += &shape(
                &nf!(
                    "M{} {}v{}a10 10 0 0 1 20 0v{}Z",
                    px - 10.0,
                    wy + 48.0,
                    -38.0,
                    38.0
                ),
                &door,
            );
        }
        s += &shape(&nf!("M{} 776V720a14 14 0 0 1 28 0V776Z", px - 14.0), &door);
        s += &line(
            &nf!("M{} {}V{}", px, top - 70.0, top - 160.0),
            "#c9a040",
            2.4,
        );
        s += &shape(
            &nf!(
                "M{} {}q20 -8 40 0t40 2v36q-20 -6 -40 0t-40 -2Z",
                px,
                top - 158.0
            ),
            &banner,
        );
        note_flat(Life::Flag {
            b: [px, top - 166.0, px + 80.0, top - 118.0],
            dir: 1.0,
        });
        s += &shape(
            &nf!(
                "M{} {}q20 -8 40 0t40 2v6q-20 -6 -40 0t-40 -2Z",
                px,
                top - 158.0
            ),
            "#e8c060",
        );
        s += &circle(px, top - 162.0, 3.0, "#f8d878");
    }
    // the royal banners hanging from the cornice
    for bx in [1236.0, 1300.0, 1560.0, 1624.0] {
        let d = nf!("M{} {}h28v150l-14 -12l-14 12Z", bx - 14.0, top + 10.0);
        s += &shape(&d, &banner);
        note_flat(Life::Hang {
            b: [bx - 14.0, top + 10.0, bx + 14.0, top + 160.0],
        });
        s += &with(
            shape(&d, "none"),
            r##"stroke="#e8c060" stroke-width="1.8""##,
        );
        s += &format!(
            r##"<use href="#{}" transform="translate({} {}) scale(.8)"/>"##,
            c.id("fl9"),
            f(bx),
            f(top + 70.0)
        );
    }
    // the central pavilion: giant columns, the great door, an attic for the settebello
    s += &rect(cx - 100.0, top - 50.0, 200.0, base - top + 50.0, &trav);
    s += &rect(cx - 104.0, top - 56.0, 208.0, 10.0, "#fff4dc");
    s += &with(ellipse(cx, 700.0, 140.0, 110.0, &warm), "");
    s += &shape(
        &nf!("M{} 780V700a26 26 0 0 1 52 0V780Z", cx - 26.0),
        "#5a3a1a",
    );
    s += &shape(&nf!("M{} 780V702a22 22 0 0 1 44 0V780Z", cx - 22.0), &door);
    s += &line(&nf!("M{} 780V690M{} 724h44", cx, cx - 22.0), "#c99a50", 1.4);
    for wx in [cx - 46.0, cx + 46.0] {
        s += &shape(&nf!("M{} 680V610a12 12 0 0 1 24 0V680Z", wx - 12.0), &door);
        s += &chandelier(wx, 630.0, 8.0);
        s += &rect(wx - 16.0, 680.0, 32.0, 5.0, &gold);
    }
    s += &shape(&nf!("M{} 680V610a14 14 0 0 1 28 0V680Z", cx - 14.0), &door);
    s += &chandelier(cx, 628.0, 10.0);
    for k in 0..4 {
        let px = cx - 75.0 + k as f32 * 50.0;
        s += &rect(px - 12.0, 548.0, 24.0, 226.0, &column);
        s += &with(
            line(
                &nf!("M{} 550V772M{} 550V772M{} 550V772", px - 6.0, px, px + 6.0),
                "#9a8468",
                0.8,
            ),
            r#"opacity=".6""#,
        );
        s += &shape(&nf!("M{} 548h32l-4 -10h-24Z", px - 16.0), &gold);
        s += &rect(px - 16.0, 772.0, 32.0, 8.0, "#efe2c8");
    }
    s += &rect(cx - 104.0, 518.0, 208.0, 22.0, "#fff2d8");
    s += &rect(cx - 104.0, 530.0, 208.0, 2.0, "#a89070");
    let mut dent = String::new();
    for k in 0..26 {
        dent += &nf!("M{} 536h4v4h-4Z", cx - 102.0 + k as f32 * 8.0);
    }
    s += &shape(&dent, "#e8c060");
    // the steps before the door, the carpet climbing them
    for k in 0..4 {
        let w = 120.0 + k as f32 * 22.0;
        s += &rect(
            cx - w,
            780.0 + k as f32 * 4.0,
            w * 2.0,
            4.0,
            if k % 2 == 0 { "#f4ead4" } else { "#c8baa0" },
        );
    }
    s += &rect(cx - 18.0, 766.0, 36.0, 30.0, "#b01830");
    s += &settebello(c, cx, 444.0, 70.0);
    l.put(800.0, s);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{check, render};

    #[test]
    fn every_upper_region_is_valid_opaque_in_the_middle_and_faded_at_the_edges() {
        for n in 5..=9u8 {
            let name = format!("journey region {n}");
            let svg = region(n);
            check(&name, &svg, 480_000);
            let (w, h) = (192, 160);
            let pm = render(&svg, w, h);
            let alpha = |x: u32, y: u32| pm.pixel(x, y).map_or(0, |p| p.alpha());
            assert!(
                (0..w).all(|x| alpha(x, h / 2) == 255),
                "{name}: the middle row is not opaque"
            );
            for y in [0, h - 1] {
                assert!(alpha(0, y) < 16, "{name}: corner at row {y} is not faded");
            }
        }
    }
}
