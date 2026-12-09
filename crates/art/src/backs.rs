//! Card backs: 16 two-way designs drawn like premium printed playing cards.
//!
//! Every back is a 640×1000 document, opaque and full bleed, with a printed border and a design
//! that is symmetric under a 180° rotation (the classic two-way back). Fine ornament is built
//! from `<pattern>`, `<use>` and clip paths so every document stays compact.

use std::f32::consts::TAU;
use std::fmt::Write as _;

/// English display names of the designs, by id.
pub const NAMES: [&str; 16] = [
    "Royal Blue",
    "Crimson",
    "Emerald",
    "Ivory",
    "Deco",
    "Azulejo",
    "Bordeaux",
    "Compass",
    "Olive",
    "Sunburst",
    "Lagoon",
    "Laurel",
    "Banknote",
    "Celestial",
    "Settebello",
    "The Legend",
];

pub fn svg(id: u16) -> String {
    let body = match id % 16 {
        0 => royal(),
        1 => crimson(),
        2 => emerald(),
        3 => ivory(),
        4 => deco(),
        5 => azulejo(),
        6 => bordeaux(),
        7 => compass(),
        8 => olive(),
        9 => sunburst(),
        10 => lagoon(),
        11 => laurel(),
        12 => banknote(),
        13 => celestial(),
        14 => settebello(),
        _ => legend(),
    };
    crate::doc(640, 1000, &body)
}

// ───────────────────────── helpers ─────────────────────────

type Pt = (f32, f32);
const W: f32 = 640.0;
const H: f32 = 1000.0;
const C: Pt = (320.0, 500.0);
const O: Pt = (0.0, 0.0);

/// Tenths to a compact decimal string.
fn tn(v: i32) -> String {
    let s = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    match (a / 10, a % 10) {
        (0, 0) => "0".to_string(),
        (0, d) => format!("{s}.{d}"),
        (i, 0) => format!("{s}{i}"),
        (i, d) => format!("{s}{i}.{d}"),
    }
}

/// Number with one decimal at most.
fn n(v: f32) -> String {
    tn((v * 10.0).round() as i32)
}

fn p(q: Pt) -> String {
    format!("{} {}", n(q.0), n(q.1))
}

fn pol(c: Pt, r: f32, deg: f32) -> Pt {
    let a = deg.to_radians();
    (c.0 + r * a.cos(), c.1 + r * a.sin())
}

/// Polyline as compact relative path data.
fn rel(pts: &[Pt], close: bool) -> String {
    if pts.len() < 2 {
        return String::new();
    }
    let mut d = String::with_capacity(pts.len() * 9);
    let mut last = (0, 0);
    for (i, q) in pts.iter().enumerate() {
        let cur = ((q.0 * 10.0).round() as i32, (q.1 * 10.0).round() as i32);
        if i == 0 {
            let _ = write!(d, "M{} {}l", tn(cur.0), tn(cur.1));
        } else {
            if i > 1 {
                d.push(' ');
            }
            let _ = write!(d, "{} {}", tn(cur.0 - last.0), tn(cur.1 - last.1));
        }
        last = cur;
    }
    if close {
        d.push('Z');
    }
    d
}

/// Pointed leaf from `a` to `b`; `w` controls the width, `bend` curves it sideways.
fn leaf(a: Pt, b: Pt, w: f32, bend: f32) -> String {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(0.01);
    let (nx, ny) = (-dy / l, dx / l);
    let at = |t: f32, o: f32| (a.0 + dx * t + nx * o, a.1 + dy * t + ny * o);
    format!(
        "M{}C{} {} {}C{} {} {}Z",
        p(a),
        p(at(0.3, w + bend)),
        p(at(0.78, 0.7 * w + bend)),
        p(b),
        p(at(0.78, bend - 0.7 * w)),
        p(at(0.3, bend - w)),
        p(a)
    )
}

fn leaf_at(base: Pt, deg: f32, len: f32, w: f32, bend: f32) -> String {
    leaf(base, pol(base, len, deg), w, bend)
}

/// Circle as path data.
fn cp(c: Pt, r: f32) -> String {
    format!(
        "M{} {}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0Z",
        n(c.0 - r),
        n(c.1),
        r = n(r),
        d = n(2.0 * r)
    )
}

/// Dots for a round-capped stroke.
fn dots(pts: &[Pt]) -> String {
    pts.iter().map(|q| format!("M{}h.1", p(*q))).collect()
}

fn circle_pts(c: Pt, r: f32, k: usize, off: f32) -> Vec<Pt> {
    (0..k)
        .map(|i| pol(c, r, off + 360.0 * i as f32 / k as f32))
        .collect()
}

/// Annular sector from angle `a0` to `a1` (degrees, clockwise on screen).
fn wedge(c: Pt, r0: f32, r1: f32, a0: f32, a1: f32) -> String {
    let lg = if a1 - a0 > 180.0 { 1 } else { 0 };
    if r0 <= 0.0 {
        return format!(
            "M{}L{}A{} {} 0 {lg} 1 {}Z",
            p(c),
            p(pol(c, r1, a0)),
            n(r1),
            n(r1),
            p(pol(c, r1, a1))
        );
    }
    format!(
        "M{}L{}A{r1} {r1} 0 {lg} 1 {}L{}A{r0} {r0} 0 {lg} 0 {}Z",
        p(pol(c, r0, a0)),
        p(pol(c, r1, a0)),
        p(pol(c, r1, a1)),
        p(pol(c, r0, a1)),
        p(pol(c, r0, a0)),
        r0 = n(r0),
        r1 = n(r1)
    )
}

/// Arc (open) of radius r from a0 to a1, clockwise.
fn arc(c: Pt, r: f32, a0: f32, a1: f32) -> String {
    let lg = if a1 - a0 > 180.0 { 1 } else { 0 };
    format!(
        "M{}A{} {} 0 {lg} 1 {}",
        p(pol(c, r, a0)),
        n(r),
        n(r),
        p(pol(c, r, a1))
    )
}

/// Wavy ring r(θ) = r + a·sin(kθ + ph).
fn wring(c: Pt, r: f32, a: f32, k: f32, ph: f32, steps: usize) -> Vec<Pt> {
    (0..steps)
        .map(|i| {
            let t = TAU * i as f32 / steps as f32;
            let rr = r + a * (k * t + ph).sin();
            (c.0 + rr * t.cos(), c.1 + rr * t.sin())
        })
        .collect()
}

/// Trochoid p(θ) = r·e^{iθ} + d·e^{ikθ}: looping lathe curve with |k−1| lobes.
fn troch(c: Pt, r: f32, d: f32, k: f32, steps: usize) -> Vec<Pt> {
    (0..steps)
        .map(|i| {
            let t = TAU * i as f32 / steps as f32;
            (
                c.0 + r * t.cos() + d * (k * t).cos(),
                c.1 + r * t.sin() + d * (k * t).sin(),
            )
        })
        .collect()
}

fn spiral(c: Pt, r0: f32, r1: f32, a0: f32, sweep: f32, steps: usize) -> Vec<Pt> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            pol(c, r0 + (r1 - r0) * t, a0 + sweep * t)
        })
        .collect()
}

/// Outline of `k` overlapping circular lobes (quatrefoil and friends).
fn lobes(c: Pt, k: usize, d: f32, r: f32, rot: f32) -> String {
    let h = 180.0 / k as f32;
    let hr = h.to_radians();
    let t = d * hr.cos() + (r * r - d * d * hr.sin() * hr.sin()).max(0.0).sqrt();
    let notch = |i: usize| pol(c, t, rot + (2 * i + 1) as f32 * h);
    let mut s = format!("M{}", p(notch(k - 1)));
    for i in 0..k {
        let lc = pol(c, d, rot + 2.0 * h * i as f32);
        let (a, b) = (notch((i + k - 1) % k), notch(i));
        let ang = |q: Pt| (q.1 - lc.1).atan2(q.0 - lc.0).to_degrees();
        let base = rot + 2.0 * h * i as f32;
        let norm = |x: f32| (x - base + 540.0).rem_euclid(360.0) - 180.0;
        let span = norm(ang(b)) - norm(ang(a));
        let lg = if span > 180.0 { 1 } else { 0 };
        let _ = write!(s, "A{} {} 0 {lg} 1 {}", n(r), n(r), p(b));
    }
    s.push('Z');
    s
}

/// Rectangle inset `i` from the card edges.
fn rr(i: f32, rx: f32, attrs: &str) -> String {
    format!(
        r#"<rect x="{0}" y="{0}" width="{1}" height="{2}" rx="{3}" {attrs}/>"#,
        n(i),
        n(W - 2.0 * i),
        n(H - 2.0 * i),
        n(rx)
    )
}

/// A row of dots on a rounded rectangle, spaced so the row is two-way symmetric.
fn dot_rect(i: f32, rx: f32, gap: f32, wd: f32, col: &str) -> String {
    let per = 2.0 * (W - 2.0 * i + H - 2.0 * i) - (8.0 - TAU) * rx;
    let cnt = 2.0 * (per / (2.0 * gap)).round();
    rr(
        i,
        rx,
        &format!(
            r#"fill="none" stroke="{col}" stroke-width="{}" stroke-linecap="round" stroke-dasharray="0 {}""#,
            n(wd),
            f3(per / cnt)
        ),
    )
}

fn f3(v: f32) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `inner` plus a copy turned 180° around the card centre.
fn two(id: &str, inner: &str) -> String {
    format!(r##"<g id="{id}">{inner}</g><use href="#{id}" transform="rotate(180 320 500)"/>"##)
}

/// `inner` mirrored into the four quadrants of the card.
fn quad(id: &str, inner: &str) -> String {
    format!(
        r##"<g id="{id}">{inner}</g><use href="#{id}" transform="matrix(-1 0 0 1 640 0)"/><use href="#{id}" transform="matrix(1 0 0 -1 0 1000)"/><use href="#{id}" transform="rotate(180 320 500)"/>"##
    )
}

/// Rotated copies of `id` around `c`, `step` degrees apart (the original is not repeated).
fn ring_uses(id: &str, c: Pt, count: usize, step: f32) -> String {
    let mut s = String::new();
    for i in 1..count {
        let _ = write!(
            s,
            r##"<use href="#{id}" transform="rotate({} {} {})"/>"##,
            n(step * i as f32),
            n(c.0),
            n(c.1)
        );
    }
    s
}

/// Guilloche band: one closed lathe curve plus rotated copies.
fn guil(id: &str, c: Pt, pts: &[Pt], copies: usize, step: f32, attrs: &str) -> String {
    format!(
        r#"<path id="{id}" d="{}" {attrs}/>{}"#,
        rel(pts, true),
        ring_uses(id, c, copies, step)
    )
}

/// User-space pattern whose tile centre sits on the card centre.
fn pat(id: &str, w: f32, h: f32, extra: &str, content: &str) -> String {
    format!(
        r#"<pattern id="{id}" patternUnits="userSpaceOnUse" x="{}" y="{}" width="{}" height="{}" {extra}>{content}</pattern>"#,
        n(C.0 - w / 2.0),
        n(C.1 - h / 2.0),
        n(w),
        n(h)
    )
}

type Unit<'a> = &'a dyn Fn(&dyn Fn(Pt) -> Pt, usize, usize) -> String;

/// Ornament repeated clockwise along the four sides of a band `i0` from the edge and `dep`
/// deep, leaving square corner blocks. `unit(map, j, k)` draws period `j` of `k` through
/// `map((u, v))`: u along the side in 0..per, v inward from the band's outer edge.
fn band(i0: f32, dep: f32, per: f32, unit: Unit) -> String {
    let cs = [(i0, i0), (W - i0, i0), (W - i0, H - i0), (i0, H - i0)];
    let mut s = String::new();
    for k in 0..4 {
        let (a, b) = (cs[k], cs[(k + 1) % 4]);
        let len = (b.0 - a.0).abs() + (b.1 - a.1).abs();
        let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let nv = (-d.1, d.0);
        let inner = len - 2.0 * dep;
        let cnt = (inner / per).round().max(1.0) as usize;
        let sc = inner / (cnt as f32 * per);
        for j in 0..cnt {
            let map = |q: Pt| {
                let u = dep + (j as f32 * per + q.0) * sc;
                (a.0 + d.0 * u + nv.0 * q.1, a.1 + d.1 * u + nv.1 * q.1)
            };
            s += &unit(&map, j, cnt);
        }
    }
    s
}

fn lin(id: &str, stops: &[(&str, f32)]) -> String {
    let mut s = format!(r#"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1">"#);
    for (c, o) in stops {
        let _ = write!(s, r#"<stop offset="{}" stop-color="{c}"/>"#, f3(*o));
    }
    s + "</linearGradient>"
}

fn radial(id: &str, c: Pt, r: f32, stops: &[(&str, f32)]) -> String {
    let mut s = format!(
        r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">"#,
        n(c.0),
        n(c.1),
        n(r)
    );
    for (col, o) in stops {
        let _ = write!(s, r#"<stop offset="{}" stop-color="{col}"/>"#, f3(*o));
    }
    s + "</radialGradient>"
}

fn bg(col: &str) -> String {
    format!(r#"<rect width="640" height="1000" fill="{col}"/>"#)
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % 100_000) as f32 / 100_000.0
    }
}

// ───────────────────────── 0 Royal Blue ─────────────────────────

/// Navy damask in an ogee lattice, tone on tone, with a fine gold beaded border.
fn royal() -> String {
    let (margin, ground, motif, gold) = ("#111b37", "#1a2a55", "#30508f", "#c9a24a");
    let (tw, th) = (150.0f32, 216.0f32);
    // main medallion, one quadrant (x >= 0, y <= 0) around its centre
    let mut m = String::new();
    m += "M0 -30C12 -30 18 -16 18 0L0 0Z";
    m += &leaf((0.0, -26.0), (0.0, -62.0), 8.0, 0.0);
    m += &leaf((3.0, -26.0), (20.0, -54.0), 6.0, -2.0);
    m += &leaf((14.0, -12.0), (56.0, -34.0), 10.0, -9.0);
    m += &leaf((44.0, -40.0), (30.0, -70.0), 5.5, 3.0);
    m += &leaf((20.0, -4.0), (62.0, -2.0), 6.0, 3.0);
    m += &leaf((0.0, -68.0), (0.0, -90.0), 5.0, 0.0);
    m += &cp((0.0, -96.0), 3.2);
    m += &cp((68.0, 0.0), 3.0);
    m += &cp((22.0, -76.0), 2.4);
    let curl = rel(&spiral((50.0, -46.0), 9.0, 2.0, -30.0, -330.0, 30), false);
    let vein = format!(
        "M0 -22C8 -22 12 -12 12 0M16 -12C30 -24 42 -28 52 -33M0 -30V-56M22 -6C34 -4 46 -3 58 -2{curl}"
    );
    let mut cm = String::new();
    cm += &leaf((3.0, -3.0), (22.0, -26.0), 7.0, 0.0);
    cm += &leaf((0.0, -6.0), (0.0, -30.0), 4.0, 0.0);
    cm += &leaf((6.0, 0.0), (30.0, 0.0), 4.0, 0.0);
    cm += &cp(O, 5.0);
    let la: Vec<Pt> = (0..=36)
        .map(|i| {
            let y = th * i as f32 / 36.0;
            (tw / 4.0 * (1.0 + (TAU * y / th).cos()), y)
        })
        .collect();
    let lb: Vec<Pt> = la.iter().map(|q| (tw - q.0, q.1)).collect();
    let lat = format!("{}{}", rel(&la, false), rel(&lb, false));
    // one cell: lattice, the medallion in the middle, the small motif on the corner
    let mid = [1.0, 0.0, 0.0, 1.0, tw / 2.0, th / 2.0];
    let [f1, f2] = mirror4(&m, mid);
    let [c1, c2] = mirror4(&cm, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let [v1, v2] = mirror4(&vein, mid);
    let tile = format!(
        r##"<g id="rt"><path d="{lat}" fill="none" stroke="{motif}" stroke-width="3.6"/><path d="{lat}" fill="none" stroke="{ground}" stroke-width="1.2"/><g fill="{motif}"><path d="{f1}{c1}"/><path d="{f2}{c2}"/></g><path d="{v1}{v2}" fill="none" stroke="{ground}" stroke-width="1.2"/><path d="{}" stroke="{gold}" stroke-width="4" stroke-linecap="round"/></g>"##,
        dots(&[(tw / 2.0, 0.0), (0.0, th / 2.0)])
    );
    let defs = format!(r#"<defs>{tile}{}</defs>"#, field_clip("rk", 54.0, 12.0));
    let mut s = defs + &bg(margin);
    s += &rr(54.0, 12.0, &format!(r#"fill="{ground}""#));
    let _ = write!(
        s,
        r#"<g clip-path="url(#rk)">{}</g>"#,
        tiled("rt", tw, th, 54.0, 1)
    );
    s += &rr(
        41.0,
        20.0,
        &format!(r#"fill="none" stroke="{gold}" stroke-width="2.2""#),
    );
    s += &dot_rect(47.5, 16.0, 6.5, 2.2, gold);
    s += &rr(
        54.0,
        12.0,
        &format!(r#"fill="none" stroke="{gold}" stroke-width="1""#),
    );
    s
}

// ───────────────────────── 1 Crimson ─────────────────────────

/// Deep red banknote guilloche: a large lathe-work rosette, two satellite rosettes and a wide
/// braided border, in ivory lines.
fn crimson() -> String {
    let iv = "#f2e4c4";
    let mesh = {
        let a: Vec<Pt> = (0..=16)
            .map(|i| (2.0 * i as f32, 6.0 + 4.4 * (TAU * i as f32 / 16.0).sin()))
            .collect();
        let b: Vec<Pt> = a.iter().map(|q| (q.0, 12.0 - q.1)).collect();
        format!(
            r#"<path d="{}{}" fill="none" stroke="{iv}" stroke-width=".7" stroke-opacity=".28"/>"#,
            rel(&a, false),
            rel(&b, false)
        )
    };
    let mut s = format!(
        "<defs>{}{}</defs>",
        radial("cg", C, 560.0, &[("#951f30", 0.0), ("#5e0e1a", 1.0)]),
        pat("cm", 32.0, 12.0, "", &mesh)
    );
    s += &bg("#4c0a15");
    s += &rr(50.0, 12.0, r#"fill="url(#cg)""#);
    s += &rr(88.0, 4.0, r#"fill="url(#cm)""#);
    let line = |w: f32, o: f32| {
        format!(
            r#"fill="none" stroke="{iv}" stroke-width="{}" stroke-opacity="{}""#,
            n(w),
            f3(o)
        )
    };
    // braided border: four interlaced waves between corner rosettes
    let (i0, dep) = (52.0, 34.0);
    let unit = |m: &dyn Fn(Pt) -> Pt, _j: usize, _k: usize| {
        let mut d = String::new();
        for ph in 0..4 {
            let pts: Vec<Pt> = (0..=12)
                .map(|i| {
                    let u = 28.0 * i as f32 / 12.0;
                    m((
                        u,
                        dep / 2.0 + 12.0 * (TAU * u / 28.0 + ph as f32 * TAU / 4.0).sin(),
                    ))
                })
                .collect();
            d += &rel(&pts, false);
        }
        d
    };
    let _ = write!(
        s,
        r#"<path d="{}" {} stroke-linecap="round"/>"#,
        band(i0, dep, 28.0, &unit),
        line(0.8, 0.85)
    );
    s += &rr(i0, 10.0, &line(1.2, 0.9));
    s += &rr(i0 + dep, 4.0, &line(1.2, 0.9));
    s += &rr(40.0, 18.0, &line(1.6, 0.9));
    let cc = (i0 + dep / 2.0, i0 + dep / 2.0);
    let mut corner = format!(
        r##"<rect x="{0}" y="{0}" width="{1}" height="{1}" fill="#6e1322" stroke="{iv}" stroke-opacity=".9"/>"##,
        n(i0),
        n(dep)
    );
    corner += &guil(
        "c6",
        cc,
        &troch(cc, 7.0, 6.0, -5.0, 96),
        3,
        20.0,
        &line(0.6, 0.9),
    );
    corner += &format!(
        r#"<circle cx="{}" cy="{}" r="14" {}/>"#,
        n(cc.0),
        n(cc.1),
        line(0.8, 0.9)
    );
    s += &quad("cq", &corner);
    // central rosette
    let _ = write!(s, r#"<circle cx="320" cy="500" r="216" fill="url(#cg)"/>"#);
    s += &guil(
        "c1",
        C,
        &wring(C, 186.0, 19.0, 18.0, 0.0, 216),
        6,
        360.0 / 18.0 / 6.0,
        &line(0.8, 0.85),
    );
    s += &guil(
        "c2",
        C,
        &troch(C, 124.0, 20.0, -15.0, 384),
        4,
        360.0 / 16.0 / 4.0,
        &line(0.8, 0.8),
    );
    s += &guil(
        "c3",
        C,
        &troch(C, 48.0, 35.0, -11.0, 288),
        3,
        10.0,
        &line(0.8, 0.9),
    );
    for (r, w) in [
        (209.0, 1.4),
        (215.0, 0.7),
        (162.0, 1.0),
        (95.0, 1.2),
        (12.0, 1.0),
    ] {
        let _ = write!(
            s,
            r#"<circle cx="320" cy="500" r="{}" {}/>"#,
            n(r),
            line(w, 0.9)
        );
    }
    s += &format!(
        r#"<path d="{}" stroke="{iv}" stroke-width="2.6" stroke-linecap="round" stroke-opacity=".9"/>"#,
        dots(&circle_pts(C, 223.0, 90, 0.0))
    );
    // satellite rosettes, top and bottom
    let rc = (320.0, 170.0);
    let mut sat = String::from(r#"<circle cx="320" cy="170" r="70" fill="url(#cg)"/>"#);
    sat += &guil(
        "c4",
        rc,
        &wring(rc, 52.0, 9.0, 12.0, 0.0, 144),
        5,
        6.0,
        &line(0.7, 0.85),
    );
    sat += &guil(
        "c5",
        rc,
        &troch(rc, 18.0, 14.0, -7.0, 160),
        3,
        15.0,
        &line(0.7, 0.9),
    );
    for (r, w) in [(64.0, 1.0), (68.0, 0.6), (37.0, 0.8)] {
        let _ = write!(
            sat,
            r#"<circle cx="320" cy="170" r="{}" {}/>"#,
            n(r),
            line(w, 0.9)
        );
    }
    for x in [-1.0f32, 1.0] {
        let pts: Vec<Pt> = (0..=80)
            .map(|i| {
                (
                    320.0 + x * (74.0 + 2.0 * i as f32),
                    170.0 + 6.0 * (TAU * i as f32 / 10.0).sin(),
                )
            })
            .collect();
        let pts2: Vec<Pt> = pts.iter().map(|q| (q.0, 340.0 - q.1)).collect();
        sat += &format!(
            r#"<path d="{}{}" {}/>"#,
            rel(&pts, false),
            rel(&pts2, false),
            line(0.8, 0.8)
        );
    }
    s += &two("cs", &sat);
    s
}

// ───────────────────────── 2 Emerald ─────────────────────────

/// Green trellis of hollow gilt-edged slats, gold rivets at the crossings and tiny gold
/// quatrefoils in every diamond.
fn emerald() -> String {
    let (margin, ground, slat, gold) = ("#0a281d", "#0f3a2b", "#3c8164", "#d8b866");
    let (tw, th) = (56.0f32, 80.0f32);
    // slats: long diagonals through the lattice crossings
    let mut a = String::new();
    for k in -11..=11 {
        for sg in [-1.0f32, 1.0] {
            let x = |y: f32| C.0 + k as f32 * tw + sg * (y - C.1) * tw / th;
            let _ = write!(a, "M{} 40L{} 960", n(x(40.0)), n(x(960.0)));
        }
    }
    let slats = format!(
        r##"<g fill="none"><path d="{a}" stroke="{slat}" stroke-width="7.4"/><path d="{a}" stroke="#123f2f" stroke-width="4.6"/><path d="{a}" stroke="#1d5641" stroke-width="1"/></g>"##
    );
    // a block of 2×2 cells: rivets on the crossings, a tiny gold flower in each diamond
    let mut cross = Vec::new();
    let mut small = Vec::new();
    let mut fl = String::new();
    for (ox, oy) in [(0.0, 0.0), (tw, 0.0), (0.0, th), (tw, th)] {
        cross.push((ox, oy));
        cross.push((ox + tw / 2.0, oy + th / 2.0));
        for c in [(ox + tw / 2.0, oy), (ox, oy + th / 2.0)] {
            for k in 0..4 {
                small.push(pol(c, 7.5, 45.0 + 90.0 * k as f32));
                fl += &leaf_at(
                    c,
                    90.0 * k as f32,
                    if k % 2 == 0 { 7.0 } else { 9.0 },
                    2.2,
                    0.0,
                );
            }
        }
    }
    let tile = format!(
        r##"<g id="et"><path d="{}" stroke="#0c3125" stroke-width="9" stroke-linecap="round"/><g stroke="{gold}" stroke-linecap="round"><path d="{}" stroke-width="5"/><path d="{}" stroke-width="2"/></g><path d="{fl}" fill="{gold}"/></g>"##,
        dots(&cross),
        dots(&cross),
        dots(&small)
    );
    let mut s = format!("<defs>{tile}{}</defs>", field_clip("ek", 55.0, 10.0));
    s += &bg(margin);
    s += &rr(55.0, 10.0, &format!(r#"fill="{ground}""#));
    let _ = write!(
        s,
        r#"<g clip-path="url(#ek)">{slats}{}</g>"#,
        tiled("et", 2.0 * tw, 2.0 * th, 55.0, 1)
    );
    // a window in the trellis, following its slats
    let (a, b) = (2.0 * tw, 2.0 * th);
    let dia = |k: f32| {
        poly_d(&[
            (C.0, C.1 - b * k),
            (C.0 + a * k, C.1),
            (C.0, C.1 + b * k),
            (C.0 - a * k, C.1),
        ])
    };
    let mut ros = String::new();
    for k in 0..4 {
        let l = if k % 2 == 0 { 46.0 } else { 70.0 };
        ros += &leaf_at(pol(C, 8.0, 90.0 * k as f32), 90.0 * k as f32, l, 10.0, 0.0);
        ros += &leaf_at(
            pol(C, 8.0, 45.0 + 90.0 * k as f32),
            45.0 + 90.0 * k as f32,
            30.0,
            6.0,
            0.0,
        );
        ros += &cp(
            pol(C, if k % 2 == 0 { 62.0 } else { 88.0 }, 90.0 * k as f32),
            3.2,
        );
    }
    let _ = write!(
        s,
        r##"<path d="{}" fill="{ground}" stroke="#0c3125" stroke-width="10"/><path d="{}" fill="none" stroke="{gold}" stroke-width="2"/><path d="{}" fill="none" stroke="{gold}" stroke-width=".8"/><path d="{ros}" fill="{gold}" stroke="#8a6a2c" stroke-width=".6"/><circle cx="320" cy="500" r="9" fill="{ground}" stroke="{gold}" stroke-width="1.6"/><path d="{}" stroke="{gold}" stroke-width="2.2" stroke-linecap="round"/>"##,
        dia(1.0),
        dia(1.0),
        dia(0.88),
        dots(
            &(0..8)
                .map(|k| pol(C, 38.0, 22.5 + 45.0 * k as f32))
                .collect::<Vec<_>>()
        )
    );
    s += &rr(
        40.0,
        20.0,
        &format!(r#"fill="none" stroke="{gold}" stroke-width="1.8""#),
    );
    s += &dot_rect(47.5, 15.0, 7.0, 2.4, gold);
    s += &rr(
        55.0,
        10.0,
        &format!(r#"fill="none" stroke="{gold}" stroke-width="1.2""#),
    );
    s
}

// ───────────────────────── 3 Ivory ─────────────────────────

/// Ivory paper, sepia engraving: Greek key frame, corner fans and an oval medallion.
fn ivory() -> String {
    let (paper, sepia, brass, tint) = ("#f1e8d3", "#5a3b20", "#a8823c", "#e7dabb");
    let diaper = format!(
        r#"<path d="M0 0L9 12L18 0M0 24L9 12L18 24" fill="none" stroke="{sepia}" stroke-opacity=".16" stroke-width=".7"/><path d="{}" stroke="{sepia}" stroke-opacity=".4" stroke-width="1.6" stroke-linecap="round"/>"#,
        dots(&[
            (9.0, 12.0),
            (0.0, 0.0),
            (18.0, 0.0),
            (0.0, 24.0),
            (18.0, 24.0)
        ])
    );
    let mut s = format!("<defs>{}</defs>", pat("id", 18.0, 24.0, "", &diaper));
    s += &bg(paper);
    s += &rr(78.0, 4.0, r#"fill="url(#id)""#);
    let ln = |w: f32| format!(r#"fill="none" stroke="{sepia}" stroke-width="{}""#, n(w));
    s += &rr(37.0, 18.0, &ln(2.6));
    s += &rr(44.0, 12.0, &ln(0.8));
    s += &rr(74.0, 4.0, &ln(0.8));
    s += &rr(78.0, 2.0, &ln(1.6));
    // Greek key band
    let key = [
        (0.0, 8.0),
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (4.0, 6.0),
        (4.0, 4.0),
        (6.0, 4.0),
        (6.0, 2.0),
        (2.0, 2.0),
        (2.0, 8.0),
        (10.0, 8.0),
    ];
    let (i0, dep) = (48.0, 22.0);
    let unit = |m: &dyn Fn(Pt) -> Pt, _j: usize, _k: usize| {
        let pts: Vec<Pt> = key
            .iter()
            .map(|q| m((q.0 * 2.2, 2.2 + q.1 * 2.2)))
            .collect();
        rel(&pts, false)
    };
    let _ = write!(
        s,
        r#"<path d="{}" {} stroke-linecap="square"/>"#,
        band(i0, dep, 22.0, &unit),
        ln(1.5)
    );
    let mut corner = format!(
        r#"<rect x="{0}" y="{0}" width="{1}" height="{1}" {2}/>"#,
        n(i0 + 2.0),
        n(dep - 4.0),
        ln(1.2)
    );
    let cc = (i0 + dep / 2.0, i0 + dep / 2.0);
    let mut pet = String::new();
    for k in 0..4 {
        pet += &leaf_at(cc, 45.0 + 90.0 * k as f32, 8.0, 3.0, 0.0);
    }
    let _ = write!(
        corner,
        r#"<path d="{pet}" fill="{sepia}"/><circle cx="{}" cy="{}" r="2" fill="{paper}"/>"#,
        n(cc.0),
        n(cc.1)
    );
    // engraved corner fan with scrolls running along both edges
    let fc = (80.0, 80.0);
    let mut fl = arc(fc, 30.0, 0.0, 90.0) + &arc(fc, 36.0, 0.0, 90.0) + &arc(fc, 10.0, 0.0, 90.0);
    for i in 0..=10 {
        let a = 9.0 * i as f32;
        let _ = write!(fl, "M{}L{}", p(pol(fc, 12.0, a)), p(pol(fc, 28.0, a)));
    }
    let mut acc = String::new();
    for flip in [false, true] {
        let f = |q: Pt| if flip { (q.1, q.0) } else { q };
        let sc: Vec<Pt> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                f((fc.0 + 36.0 + 90.0 * t, fc.1 + 6.0 + 9.0 * (t * 3.4).sin()))
            })
            .collect();
        fl += &rel(&sc, false);
        let sp: Vec<Pt> = spiral((fc.0 + 132.0, fc.1 + 10.0), 7.0, 1.2, -60.0, 330.0, 30)
            .into_iter()
            .map(f)
            .collect();
        fl += &rel(&sp, false);
        acc += &leaf(
            f((fc.0 + 62.0, fc.1 + 14.0)),
            f((fc.0 + 82.0, fc.1 + 26.0)),
            4.0,
            -1.5,
        );
        acc += &leaf(
            f((fc.0 + 92.0, fc.1 + 12.0)),
            f((fc.0 + 104.0, fc.1 + 24.0)),
            3.0,
            -1.0,
        );
        acc += &cp(f((fc.0 + 110.0, fc.1 + 4.0)), 1.8);
    }
    acc += &leaf(pol(fc, 40.0, 45.0), pol(fc, 66.0, 45.0), 6.0, 0.0);
    acc += &cp(pol(fc, 72.0, 45.0), 2.4);
    acc += &cp(fc, 4.0);
    corner += &format!(
        r#"<path d="{fl}" {}/><path d="{acc}" fill="{sepia}"/>"#,
        ln(1.0)
    );
    s += &quad("ic", &corner);
    // medallion
    let mut med = String::new();
    let (rx, ry) = (122.0f32, 168.0f32);
    let mut rays = String::new();
    for i in 0..160 {
        let t = TAU * i as f32 / 160.0;
        let (c, sn) = (t.cos(), t.sin());
        let l = if i % 4 == 0 { 30.0 } else { 20.0 };
        let _ = write!(
            rays,
            "M{} {}L{} {}",
            n(C.0 + (rx + 8.0) * c),
            n(C.1 + (ry + 8.0) * sn),
            n(C.0 + (rx + 8.0 + l) * c),
            n(C.1 + (ry + 8.0 + l) * sn)
        );
    }
    let _ = write!(
        med,
        r#"<ellipse cx="320" cy="500" rx="{}" ry="{}" fill="{paper}"/><path d="{rays}" {}/>"#,
        n(rx + 44.0),
        n(ry + 44.0),
        ln(0.8)
    );
    let _ = write!(
        med,
        r#"<ellipse cx="320" cy="500" rx="{}" ry="{}" fill="{tint}" stroke="{sepia}" stroke-width="2.4"/>"#,
        n(rx),
        n(ry)
    );
    let _ = write!(
        med,
        r#"<ellipse cx="320" cy="500" rx="{}" ry="{}" {}/>"#,
        n(rx - 8.0),
        n(ry - 8.0),
        ln(0.8)
    );
    let _ = write!(med, r#"<g transform="translate(320 500) scale(1 1.38)">"#);
    med += &guil(
        "i1",
        O,
        &wring(O, 84.0, 12.0, 16.0, 0.0, 192),
        4,
        360.0 / 16.0 / 4.0,
        &ln(0.6),
    );
    med += &guil(
        "i2",
        O,
        &troch(O, 34.0, 24.0, -9.0, 200),
        3,
        12.0,
        &format!(r#"fill="none" stroke="{brass}" stroke-width=".8""#),
    );
    let _ = write!(
        med,
        r#"<circle r="66" {}/><circle r="100" {}/></g>"#,
        ln(0.8),
        ln(1.0)
    );
    let mut ros = String::new();
    for k in 0..8 {
        ros += &leaf_at(C, 22.5 + 45.0 * k as f32, 18.0, 5.0, 0.0);
    }
    let _ = write!(
        med,
        r#"<path d="{ros}" fill="{brass}" stroke="{sepia}" stroke-width=".6"/><circle cx="320" cy="500" r="5" fill="{sepia}"/>"#
    );
    // palmettes above and below, smaller ones at the sides
    let (p1, l1) = palmette((320.0, 326.0), -90.0, 50.0, 7);
    let (p2, l2) = palmette((194.0, 500.0), 180.0, 34.0, 5);
    let fin = format!(
        r#"<path d="{p1}{p2}" fill="{tint}" stroke="{sepia}" stroke-width=".9"/><path d="{l1}{l2}" {}/><circle cx="320" cy="326" r="4.5" fill="{sepia}"/><circle cx="194" cy="500" r="3.5" fill="{sepia}"/>"#,
        ln(1.0)
    );
    med += &two("if", &fin);
    s += &med;
    s
}

// ───────────────────────── 4 Deco ─────────────────────────

/// Black and gold Art Deco: rising fans, a sunray lozenge and stepped corners.
fn deco() -> String {
    let (ink, gold, pale) = ("#0f0e0d", "#c9a24a", "#e8cf8e");
    let mut s = format!(
        "<defs>{}</defs>",
        lin("dg", &[(pale, 0.0), (gold, 0.5), ("#8a6a2c", 1.0)])
    );
    s += &bg(ink);
    let ln = |w: f32, c: &str| format!(r#"fill="none" stroke="{c}" stroke-width="{}""#, n(w));
    // pinstripes
    let mut ps = String::new();
    let mut x = 320.0 - 14.0 * 18.0;
    while x <= 320.0 + 14.0 * 18.0 + 0.1 {
        let _ = write!(ps, "M{} 64V936", n(x));
        x += 14.0;
    }
    let _ = write!(
        s,
        r#"<path d="{ps}" {} stroke-opacity=".16"/>"#,
        ln(1.0, gold)
    );
    s += &rr(38.0, 18.0, &ln(2.6, gold));
    s += &rr(46.0, 13.0, &ln(1.0, gold));
    // stepped inner frame
    let st = |i: f32, a: f32, b: f32| {
        let (x0, y0, x1, y1) = (i, i, W - i, H - i);
        poly_d(&[
            (x0 + a, y0),
            (x1 - a, y0),
            (x1 - a, y0 + b),
            (x1 - b, y0 + b),
            (x1 - b, y0 + a),
            (x1, y0 + a),
            (x1, y1 - a),
            (x1 - b, y1 - a),
            (x1 - b, y1 - b),
            (x1 - a, y1 - b),
            (x1 - a, y1),
            (x0 + a, y1),
            (x0 + a, y1 - b),
            (x0 + b, y1 - b),
            (x0 + b, y1 - a),
            (x0, y1 - a),
            (x0, y0 + a),
            (x0 + b, y0 + a),
            (x0 + b, y0 + b),
            (x0 + a, y0 + b),
        ])
    };
    let _ = write!(
        s,
        r#"<path d="{}" {}/><path d="{}" {}/>"#,
        st(58.0, 30.0, 14.0),
        ln(1.8, gold),
        st(64.0, 30.0, 14.0),
        ln(0.8, gold)
    );
    // top fan (and its rotated twin)
    let fc = (320.0, 64.0);
    let mut fan = String::new();
    for i in 0..13 {
        let a = 180.0 / 13.0 * (i as f32 + 0.5);
        fan += &wedge(fc, 44.0, 150.0, a - 2.4, a + 2.4);
    }
    let mut fan_l =
        arc(fc, 158.0, 0.0, 180.0) + &arc(fc, 165.0, 0.0, 180.0) + &arc(fc, 36.0, 0.0, 180.0);
    for i in 0..13 {
        let a = 180.0 / 13.0 * i as f32;
        fan_l += &arc(fc, 150.0, a + 2.6, a + 180.0 / 13.0 - 2.6);
        fan_l += &arc(fc, 104.0, a + 3.0, a + 180.0 / 13.0 - 3.0);
    }
    let half = format!(
        r#"<path d="{fan}" fill="url(#dg)"/><path d="{fan_l}" {}/><path d="{}" fill="{gold}"/><path d="{}" {}/>"#,
        ln(1.3, gold),
        wedge(fc, 0.0, 28.0, 0.0, 180.0),
        arc(fc, 21.0, 0.0, 180.0),
        ln(1.0, ink)
    );
    // corner quarter fans and side chevrons
    let qc = (64.0, 64.0);
    let mut qf = String::new();
    for i in 0..4 {
        let a = 11.25 + 22.5 * i as f32;
        qf += &wedge(qc, 26.0, 78.0, a - 2.4, a + 2.4);
    }
    let mut chev = String::new();
    let mut ends = Vec::new();
    for (k, l) in [36.0f32, 58.0, 82.0, 58.0, 36.0].iter().enumerate() {
        let y = 476.0 + 12.0 * k as f32;
        let _ = write!(chev, "M64 {}H{}", n(y), n(64.0 + l));
        ends.push((64.0 + l + 6.0, y));
    }
    let corner = format!(
        r#"<path d="{qf}" fill="{gold}" fill-opacity=".9"/><path d="{}{}{chev}" {}/><path d="{}" stroke="{gold}" stroke-width="3.4" stroke-linecap="round"/>"#,
        arc(qc, 86.0, 0.0, 90.0),
        arc(qc, 20.0, 0.0, 90.0),
        ln(1.2, gold),
        dots(&ends)
    );
    s += &quad("dq", &corner);
    s += &two("dh", &half);
    // central sunray lozenge
    let lz = |k: f32| {
        poly_d(&[
            (320.0, 500.0 - 214.0 * k),
            (320.0 + 146.0 * k, 500.0),
            (320.0, 500.0 + 214.0 * k),
            (320.0 - 146.0 * k, 500.0),
        ])
    };
    let _ = write!(s, r#"<path d="{}" fill="{ink}"/>"#, lz(1.08));
    let mut rays = String::new();
    for i in 0..48 {
        let t = i as f32 / 48.0;
        let q = lozenge_pt(t, 146.0, 214.0);
        let a = if i % 2 == 0 { 0.0 } else { 0.18 };
        let _ = write!(
            rays,
            "M{}L{}",
            p((320.0 + q.0 * (0.26 + a), 500.0 + q.1 * (0.26 + a))),
            p((320.0 + q.0 * 0.95, 500.0 + q.1 * 0.95))
        );
    }
    let _ = write!(s, r#"<path d="{rays}" {}/>"#, ln(1.5, gold));
    let _ = write!(
        s,
        r#"<path d="{}" {}/><path d="{}" {}/><path d="{}" {}/>"#,
        lz(1.0),
        ln(2.2, gold),
        lz(1.08),
        ln(0.9, gold),
        lz(0.22),
        ln(1.4, gold)
    );
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="30" fill="{ink}" stroke="{gold}" stroke-width="1.4"/><circle cx="320" cy="500" r="22" {}/><path d="{}" fill="url(#dg)"/>"#,
        ln(0.8, gold),
        lz(0.075)
    );
    s
}

fn poly_d(pts: &[Pt]) -> String {
    let mut d = String::new();
    for (i, q) in pts.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&p(*q));
    }
    d.push('Z');
    d
}

/// Point on the perimeter of a lozenge with half-axes (a, b), t in 0..1.
fn lozenge_pt(t: f32, a: f32, b: f32) -> Pt {
    let v = [(0.0, -b), (a, 0.0), (0.0, b), (-a, 0.0)];
    let s = t * 4.0;
    let i = (s.floor() as usize).min(3);
    let f = s - i as f32;
    let (p0, p1) = (v[i], v[(i + 1) % 4]);
    (p0.0 + (p1.0 - p0.0) * f, p0.1 + (p1.1 - p0.1) * f)
}

// ───────────────────────── 5 Azulejo ─────────────────────────

/// Blue and white Portuguese tiles: a painted rosette per tile, quarter flowers that meet at
/// the joints, and a cobalt frieze.
fn azulejo() -> String {
    let (glaze, cob, mid, wash, joint) = ("#f4f2eb", "#1b3a8a", "#3d63b0", "#a6bde3", "#d6d2c6");
    let t = 132.0f32;
    let h = t / 2.0;
    let c = (h, h);
    // a quarter of the ornament; four turns about the tile centre complete the tile
    let (mut dark, mut midf, mut light, mut lines) =
        (String::new(), String::new(), String::new(), String::new());
    // central rosette
    dark += &leaf_at(pol(c, 8.0, -90.0), -90.0, 36.0, 10.0, 0.0);
    light += &leaf_at(pol(c, 14.0, -90.0), -90.0, 22.0, 4.0, 0.0);
    midf += &leaf_at(pol(c, 8.0, -45.0), -45.0, 27.0, 8.0, 0.0);
    light += &leaf_at(pol(c, 13.0, -45.0), -45.0, 15.0, 3.0, 0.0);
    // quarter flower at the tile corner
    dark += &leaf((4.0, 4.0), (30.0, 30.0), 9.0, 0.0);
    light += &leaf((9.0, 9.0), (24.0, 24.0), 3.6, 0.0);
    midf += &leaf((3.0, 6.0), (8.0, 30.0), 4.0, -1.5);
    midf += &leaf((6.0, 3.0), (30.0, 8.0), 4.0, 1.5);
    lines += &arc((0.0, 0.0), 42.0, 0.0, 90.0);
    // half fleur on the tile edge, pointing in
    dark += &leaf((h, 0.0), (h, 22.0), 6.5, 0.0);
    dark += &leaf((h - 3.0, 2.0), (h - 19.0, 12.0), 4.0, 3.0);
    dark += &leaf((h + 3.0, 2.0), (h + 19.0, 12.0), 4.0, -3.0);
    lines += &format!(
        "M{} 0C{} 18 {} 22 {} 34",
        n(h - 28.0),
        n(h - 26.0),
        n(h - 16.0),
        n(h - 10.0)
    );
    lines += &format!(
        "M{} 0C{} 18 {} 22 {} 34",
        n(h + 28.0),
        n(h + 26.0),
        n(h + 16.0),
        n(h + 10.0)
    );
    let dot_pts = [
        pol(c, 40.0, -45.0),
        (h, 30.0),
        (h - 30.0, 26.0),
        (h + 30.0, 26.0),
    ];
    let mut tile = format!(
        r#"<g id="at"><path d="{}" fill="none" stroke="{mid}" stroke-width="2.2" stroke-linecap="round"/><path d="{}" fill="{wash}"/><path d="{}" fill="{mid}"/><path d="{}" fill="{cob}"/><path d="{}" stroke="{cob}" stroke-width="3.6" stroke-linecap="round"/>"#,
        turns(&lines, c, 4),
        turns(&light, c, 4),
        turns(&midf, c, 4),
        turns(&dark, c, 4),
        turns(&dots(&dot_pts), c, 4)
    );
    let _ = write!(
        tile,
        r#"<circle cx="{h}" cy="{h}" r="9" fill="{glaze}" stroke="{cob}" stroke-width="2.6"/><circle cx="{h}" cy="{h}" r="3.4" fill="{cob}"/>"#
    );
    let _ = write!(tile, r#"<circle r="6" fill="{cob}"/></g>"#);
    let mut joints = String::new();
    for k in -3..=3 {
        let _ = write!(joints, "M{} 0V1000", n(C.0 + (k as f32 + 0.5) * t));
    }
    for k in -4..=4 {
        let _ = write!(joints, "M0 {}H640", n(C.1 + (k as f32 + 0.5) * t));
    }
    let mut s = format!("<defs>{tile}{}</defs>", field_clip("ak", 58.0, 6.0));
    s += &bg(glaze);
    let _ = write!(
        s,
        r#"<g clip-path="url(#ak)"><path d="{joints}" stroke="{joint}" stroke-width="2"/>{}</g>"#,
        tiled("at", t, t, 58.0, 1)
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{cob}" stroke-width="{}""#, n(w));
    s += &rr(58.0, 6.0, &ln(3.0));
    s += &rr(36.0, 18.0, &ln(2.2));
    s += &rr(
        43.0,
        12.0,
        &format!(r#"fill="none" stroke="{cob}" stroke-width="7""#),
    );
    s += &dot_rect(43.0, 12.0, 9.0, 2.6, glaze);
    s += &rr(51.0, 8.0, &ln(1.2));
    s
}

// ───────────────────────── 6 Bordeaux ─────────────────────────

/// Wine-red paisley in interlocking two-way pairs, gold outlines and an arabesque border.
fn bordeaux() -> String {
    let (margin, ground, fill, gold, deep) =
        ("#3d0b19", "#5a1426", "#7a2338", "#c9a24a", "#40101d");
    let body = "M0 46C-30 46 -42 18 -34 -6C-26 -28 -6 -36 8 -50C16 -58 20 -66 30 -70C40 -72 48 -62 40 -56C36 -53 32 -56 34 -60C32 -50 28 -46 30 -38C38 -20 40 8 26 30C18 42 8 46 0 46Z";
    let mut fl = String::new();
    for k in 0..6 {
        fl += &leaf_at((0.0, 16.0), 30.0 + 60.0 * k as f32, 11.0, 3.4, 0.0);
    }
    for a in [-112.0, -78.0, -44.0] {
        fl += &leaf_at((2.0, -2.0), a, 14.0, 3.2, 0.0);
    }
    fl += &cp((2.0, -2.0), 2.4);
    let (tw, th) = (124.0f32, 156.0f32);
    // the pair: one boteh and its twin turned 180° about the cell centre
    let a = place(32.0, 48.0, -18.0, 0.8);
    let b = mat([-1.0, 0.0, 0.0, -1.0, tw, th], a);
    let pair = |d: &str, k: f32| {
        let sc = [k, 0.0, 0.0, k, 0.0, 8.0 - 8.0 * k];
        xf(d, mat(a, sc)) + &xf(d, mat(b, sc))
    };
    let mut tile = format!(
        r##"<g id="bt"><path d="{}" fill="none" stroke="{gold}" stroke-width="2.2" stroke-linecap="round" stroke-dasharray="0 4.5"/><path d="{}" fill="{fill}" stroke="{gold}" stroke-width="1.5"/><path d="{}" fill="{deep}" stroke="{gold}" stroke-width=".7"/><path d="{}" fill="none" stroke="{gold}" stroke-width="1.2" stroke-linecap="round" stroke-dasharray="0 2.9"/><path d="{}" fill="{gold}"/><path d="{}" fill="{deep}"/>"##,
        pair(body, 1.13),
        pair(body, 1.0),
        pair(body, 0.74),
        pair(body, 0.88),
        pair(&fl, 1.0),
        pair(&cp((0.0, 16.0), 3.0), 1.0)
    );
    let mut dd = Vec::new();
    let mut sprig = String::new();
    for c in [(0.0, 0.0), (0.0, th / 2.0)] {
        for k in 0..4 {
            dd.push(pol(c, 6.0, 45.0 + 90.0 * k as f32));
        }
        dd.push(c);
    }
    for (i, c) in [(tw * 0.5, th * 0.06), (tw * 0.5, th * 0.94)]
        .iter()
        .enumerate()
    {
        for k in 0..3 {
            sprig += &leaf_at(
                *c,
                30.0 + 180.0 * i as f32 + 120.0 * k as f32,
                8.0,
                2.6,
                0.0,
            );
        }
    }
    let _ = write!(
        tile,
        r#"<path d="{}" stroke="{gold}" stroke-width="2.6" stroke-linecap="round"/><path d="{sprig}" fill="{gold}"/></g>"#,
        dots(&dd)
    );
    let mut s = format!("<defs>{tile}{}</defs>", field_clip("bk", 76.0, 6.0));
    s += &bg(margin);
    s += &rr(76.0, 6.0, &format!(r#"fill="{ground}""#));
    let _ = write!(
        s,
        r#"<g clip-path="url(#bk)">{}</g>"#,
        tiled("bt", tw, th, 76.0, 1)
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    s += &rr(38.0, 18.0, &ln(2.2));
    s += &rr(46.0, 12.0, &ln(0.8));
    s += &rr(72.0, 6.0, &ln(0.8));
    s += &rr(76.0, 6.0, &ln(1.6));
    // arabesque band: a running stem with alternating leaves and curls
    let (i0, dep) = (46.0, 26.0);
    let stem = |m: &dyn Fn(Pt) -> Pt, _j: usize, _k: usize| {
        let pts: Vec<Pt> = (0..=12)
            .map(|i| {
                m((
                    30.0 * i as f32 / 12.0,
                    dep / 2.0 + 5.0 * (TAU * i as f32 / 12.0).sin(),
                ))
            })
            .collect();
        let c1: Vec<Pt> = spiral((22.0, dep / 2.0 + 1.0), 4.0, 1.0, 180.0, 300.0, 12)
            .into_iter()
            .map(m)
            .collect();
        rel(&pts, false) + &rel(&c1, false)
    };
    let leaves = |m: &dyn Fn(Pt) -> Pt, _j: usize, _k: usize| {
        leaf(m((7.5, dep / 2.0 + 5.0)), m((17.0, dep - 3.0)), 3.2, 1.0)
            + &leaf(m((22.5, dep / 2.0 - 5.0)), m((32.0, 3.0)), 3.2, -1.0)
    };
    let _ = write!(
        s,
        r#"<path d="{}" {} stroke-linecap="round"/><path d="{}" fill="{gold}"/>"#,
        band(i0, dep, 30.0, &stem),
        ln(1.1),
        band(i0, dep, 30.0, &leaves)
    );
    let mut corner = String::new();
    let cc = (i0 + dep / 2.0, i0 + dep / 2.0);
    for k in 0..4 {
        corner += &leaf_at(cc, 45.0 + 90.0 * k as f32, 10.0, 3.6, 0.0);
    }
    s += &quad("bq", &format!(r#"<path d="{corner}" fill="{gold}"/>"#));
    s
}

// ───────────────────────── 7 Compass ─────────────────────────

/// Navy chart with portolan rhumb lines, a gold compass rose and a graduated neat line.
fn compass() -> String {
    let (margin, sea, gold, pale, dark, line) = (
        "#0d1a30", "#152a4a", "#c9a24a", "#ead08c", "#8c6a2a", "#5a4218",
    );
    let mut s = format!(
        r#"<defs><clipPath id="kc">{}</clipPath>{}</defs>"#,
        rr(58.0, 8.0, ""),
        radial("ks", C, 560.0, &[("#1b3560", 0.0), (sea, 1.0)])
    );
    s += &bg(margin);
    s += &rr(58.0, 8.0, r#"fill="url(#ks)""#);
    // rhumb lines
    let mut net = String::new();
    let mut hubs = vec![C];
    hubs.extend(circle_pts(C, 250.0, 16, -90.0));
    for (hi, h) in hubs.iter().enumerate() {
        let step = 22.5;
        for j in 0..8 {
            let a = j as f32 * step;
            let (p0, p1) = (pol(*h, 1200.0, a), pol(*h, -1200.0, a));
            let _ = write!(net, "M{}L{}", p(p0), p(p1));
        }
        let _ = hi;
    }
    let _ = write!(
        s,
        r#"<g clip-path="url(#kc)"><path d="{net}" fill="none" stroke="{gold}" stroke-width=".7" stroke-opacity=".32"/><circle cx="320" cy="500" r="250" fill="none" stroke="{gold}" stroke-opacity=".5" stroke-width=".8"/><path d="{}" stroke="{gold}" stroke-width="5" stroke-linecap="round"/></g>"#,
        dots(&hubs[1..])
    );
    // graduated rings
    let mut ticks = String::new();
    for i in 0..72 {
        let a = i as f32 * 5.0;
        let l = if i % 6 == 0 {
            14.0
        } else if i % 2 == 0 {
            9.0
        } else {
            6.0
        };
        let _ = write!(
            ticks,
            "M{}L{}",
            p(pol(C, 130.0, a)),
            p(pol(C, 130.0 + l, a))
        );
    }
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="150" fill="{margin}" fill-opacity=".55"/><path d="{ticks}" stroke="{gold}" stroke-width="1"/><circle cx="320" cy="500" r="130" fill="none" stroke="{gold}" stroke-width="1.4"/><circle cx="320" cy="500" r="146" fill="none" stroke="{gold}" stroke-width=".8"/><circle cx="320" cy="500" r="150" fill="none" stroke="{gold}" stroke-width="1.6"/><circle cx="320" cy="500" r="96" fill="none" stroke="{gold}" stroke-width=".8" stroke-dasharray="2 3"/>"#
    );
    // the rose: 32 points in four tiers, each split into a light and a dark half
    let tiers = [
        (3, 106.0, 30.0, 5.625),
        (2, 126.0, 36.0, 11.25),
        (1, 178.0, 28.0, 22.5),
        (0, 236.0, 34.0, 45.0),
    ];
    for (tier, len, rb, da) in tiers {
        let (lt, dk) = match tier {
            0 => (pale, dark),
            1 => ("#d6b870", "#7a5a22"),
            2 => ("#e9e4d6", "#8f8a7c"),
            _ => ("#cfc9b8", "#6f6a5e"),
        };
        let (mut a1, mut a2) = (String::new(), String::new());
        for i in 0..32 {
            let keep = match tier {
                0 => i % 8 == 0,
                1 => i % 8 == 4,
                2 => i % 4 == 2,
                _ => i % 2 == 1,
            };
            if !keep {
                continue;
            }
            let a = -90.0 + 11.25 * i as f32;
            let tip = pol(C, len, a);
            a1 += &poly_d(&[C, pol(C, rb, a - da), tip]);
            a2 += &poly_d(&[C, tip, pol(C, rb, a + da)]);
        }
        let _ = write!(
            s,
            r#"<g stroke="{line}" stroke-width=".8" stroke-linejoin="round"><path d="{a1}" fill="{lt}"/><path d="{a2}" fill="{dk}"/></g>"#
        );
    }
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="16" fill="{gold}" stroke="{line}" stroke-width="1"/><circle cx="320" cy="500" r="10" fill="none" stroke="{line}" stroke-width=".8"/><circle cx="320" cy="500" r="3.5" fill="{line}"/>"#
    );
    // neat line with alternating graduation
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    s += &rr(38.0, 18.0, &ln(2.0));
    s += &rr(46.0, 12.0, &ln(0.9));
    s += &rr(54.0, 9.0, &ln(0.9));
    let unit = |m: &dyn Fn(Pt) -> Pt, j: usize, _k: usize| {
        if j.is_multiple_of(2) {
            poly_d(&[m((0.0, 0.0)), m((20.0, 0.0)), m((20.0, 8.0)), m((0.0, 8.0))])
        } else {
            String::new()
        }
    };
    let _ = write!(
        s,
        r#"<path d="{}" fill="{gold}"/>"#,
        band(46.0, 8.0, 20.0, &unit)
    );
    s += &quad(
        "kq",
        &format!(r#"<rect x="46" y="46" width="8" height="8" fill="{gold}"/>"#),
    );
    s
}

// ───────────────────────── 8 Olive ─────────────────────────

fn bez(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f32) -> (Pt, f32) {
    let u = 1.0 - t;
    let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
    let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
    let dx =
        3.0 * u * u * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t * t * (p3.0 - p2.0);
    let dy =
        3.0 * u * u * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t * t * (p3.1 - p2.1);
    ((x, y), dy.atan2(dx).to_degrees())
}

/// Olive branch along a cubic, as SVG: stem, leaves (top sides and silvery undersides) with
/// engraved midribs, and fruit.
fn olive_branch(id: &str, c: [Pt; 4], leaves: usize, size: f32, fruit: &[f32]) -> String {
    let (sage, deep, under, wood, cream, fruit_a, fruit_b) = (
        "#76875a", "#34401f", "#aab592", "#5d5136", "#efe8d2", "#333c1d", "#6b7a3a",
    );
    let stem = format!("M{}C{} {} {}", p(c[0]), p(c[1]), p(c[2]), p(c[3]));
    let (mut up, mut und, mut ribs, mut ped, mut fr) = (
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    for i in 0..leaves {
        let t = 0.04 + 0.92 * i as f32 / (leaves - 1) as f32;
        let (b, a) = bez(c[0], c[1], c[2], c[3], t);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let len = size * (1.0 - 0.35 * t) * (0.85 + 0.3 * ((i * 7 % 5) as f32 / 4.0));
        let ang = a + side * (24.0 + 14.0 * ((i * 3 % 4) as f32 / 3.0));
        let tip = pol(b, len, ang);
        let l = leaf(b, tip, len * 0.19, side * len * 0.05);
        let _ = write!(
            ribs,
            "M{}Q{} {}",
            p(pol(b, 3.0, ang)),
            p(pol(pol(b, len * 0.5, ang), side * len * 0.04, ang + 90.0)),
            p(pol(b, len * 0.86, ang))
        );
        if i % 3 == 1 {
            und += &l;
        } else {
            up += &l;
        }
    }
    let (tip, ta) = bez(c[0], c[1], c[2], c[3], 1.0);
    up += &leaf_at(tip, ta, size * 0.55, size * 0.08, 0.0);
    for (k, t) in fruit.iter().enumerate() {
        let (b, a) = bez(c[0], c[1], c[2], c[3], *t);
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let fa = a + side * 62.0;
        let fc = pol(b, 19.0, fa);
        let _ = write!(ped, "M{}L{}", p(b), p(pol(b, 9.0, fa)));
        let _ = write!(
            fr,
            r#"<ellipse cx="{x}" cy="{y}" rx="11.5" ry="8" transform="rotate({} {x} {y})" fill="{}"/>"#,
            n(fa),
            if k % 2 == 1 { fruit_b } else { fruit_a },
            x = n(fc.0),
            y = n(fc.1)
        );
    }
    format!(
        r#"<g id="{id}"><path d="{stem}" fill="none" stroke="{wood}" stroke-width="3.2" stroke-linecap="round"/><path d="{ped}" fill="none" stroke="{wood}" stroke-width="1.6"/><g stroke="{deep}" stroke-width=".9"><path d="{up}" fill="{sage}"/><path d="{und}" fill="{under}"/>{fr}</g><path d="{ribs}" fill="none" stroke="{cream}" stroke-opacity=".75" stroke-width=".8"/></g>"#
    )
}

/// Engraved olive branches in sage green on cream, forming a two-way wreath.
fn olive() -> String {
    let (cream, sage, deep, tint) = ("#efe8d2", "#76875a", "#34401f", "#dfe0c4");
    let mut s = String::from(
        r#"<defs><clipPath id="oc"><ellipse cx="320" cy="500" rx="106" ry="176"/></clipPath></defs>"#,
    );
    s += &bg(cream);
    let ln = |w: f32| format!(r#"fill="none" stroke="{deep}" stroke-width="{}""#, n(w));
    s += &rr(
        38.0,
        18.0,
        &format!(r#"fill="{tint}" stroke="{deep}" stroke-width="2.4""#),
    );
    s += &rr(
        58.0,
        6.0,
        &format!(r#"fill="{cream}" stroke="{deep}" stroke-width="1.2""#),
    );
    s += &rr(45.0, 12.0, &ln(0.8));
    s += &dot_rect(51.5, 9.0, 7.0, 2.0, sage);
    s += &rr(63.0, 4.0, &ln(0.6));
    // engraved hatching inside the wreath
    let mut hatch = String::new();
    let mut y = 324.0;
    while y < 677.0 {
        let _ = write!(hatch, "M200 {}H440", n(y));
        y += 4.0;
    }
    let _ = write!(
        s,
        r#"<path d="{hatch}" clip-path="url(#oc)" stroke="{sage}" stroke-opacity=".38" stroke-width=".8"/><ellipse cx="320" cy="500" rx="106" ry="176" {}/><ellipse cx="320" cy="500" rx="50" ry="74" fill="{cream}" stroke="{deep}" stroke-width="1"/><ellipse cx="320" cy="500" rx="44" ry="68" {}/>"#,
        ln(1.0),
        ln(0.5)
    );
    // wreath: one branch up the left side, its twin down the right
    s += &olive_branch(
        "ow",
        [(334.0, 808.0), (60.0, 776.0), (64.0, 250.0), (328.0, 190.0)],
        54,
        56.0,
        &[0.12, 0.28, 0.42, 0.58, 0.74],
    );
    s += r##"<use href="#ow" transform="rotate(180 320 500)"/>"##;
    // corner sprigs
    s += &quad(
        "oq",
        &olive_branch(
            "os",
            [(90.0, 236.0), (88.0, 160.0), (120.0, 104.0), (214.0, 92.0)],
            16,
            38.0,
            &[0.38, 0.62],
        ),
    );
    // central emblem: four leaves and a pair of olives, two-way
    let mut cl = String::new();
    let mut rib = String::new();
    for a in [-62.0f32, -118.0, 62.0, 118.0] {
        let b = pol(C, 6.0, a);
        cl += &leaf_at(b, a, 50.0, 9.0, 0.0);
        let _ = write!(rib, "M{}L{}", p(pol(b, 4.0, a)), p(pol(b, 42.0, a)));
    }
    let _ = write!(
        s,
        r##"<path d="{cl}" fill="{sage}" stroke="{deep}" stroke-width=".9"/><path d="{rib}" stroke="{cream}" stroke-opacity=".75" stroke-width=".8"/><g stroke="{deep}" stroke-width=".9"><ellipse cx="306" cy="500" rx="11" ry="8" transform="rotate(-20 306 500)" fill="#333c1d"/><ellipse cx="334" cy="500" rx="11" ry="8" transform="rotate(-20 334 500)" fill="#6b7a3a"/></g>"##
    );
    s
}

// ───────────────────────── 9 Sunburst ─────────────────────────

/// Midnight blue rays with a gold radiant rosette.
fn sunburst() -> String {
    let (night, gold, pale, dark) = ("#0b1430", "#c9a24a", "#f0d995", "#7a5a22");
    let mut s = format!(
        "<defs>{}{}<clipPath id=\"sc\">{}</clipPath></defs>",
        radial("sr", C, 560.0, &[("#1f3066", 0.0), ("#101a3e", 1.0)]),
        radial(
            "sg",
            C,
            130.0,
            &[(pale, 0.0), (gold, 0.6), ("#a9822f", 1.0)]
        ),
        rr(56.0, 10.0, "")
    );
    s += &bg("#080f26");
    s += &rr(56.0, 10.0, &format!(r#"fill="{night}""#));
    let mut w = String::new();
    for i in 0..36 {
        let a = i as f32 * 10.0;
        let _ = write!(
            w,
            "{}",
            poly_d(&[C, pol(C, 800.0, a - 2.5), pol(C, 800.0, a + 2.5)])
        );
    }
    let _ = write!(s, r#"<path d="{w}" fill="url(#sr)" clip-path="url(#sc)"/>"#);
    // halo of fine rays
    let mut rays = String::new();
    for i in 0..144 {
        let a = i as f32 * 2.5;
        let l = if i % 4 == 0 {
            216.0
        } else if i % 2 == 0 {
            190.0
        } else {
            172.0
        };
        let _ = write!(rays, "M{}L{}", p(pol(C, 132.0, a)), p(pol(C, l, a)));
    }
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="228" fill="{night}" fill-opacity=".5"/><path d="{rays}" stroke="{gold}" stroke-width="1.1"/>"#
    );
    let _ = write!(
        s,
        r#"<path d="{}" stroke="{gold}" stroke-width="3.6" stroke-linecap="round"/><circle cx="320" cy="500" r="226" fill="none" stroke="{gold}" stroke-width="1.2"/><circle cx="320" cy="500" r="128" fill="none" stroke="{gold}" stroke-width="1.2"/>"#,
        dots(&circle_pts(C, 236.0, 72, 2.5))
    );
    let mut back = String::new();
    let mut front = String::new();
    let mut inner = String::new();
    let mut ribs = String::new();
    for i in 0..24 {
        let a = i as f32 * 15.0;
        back += &leaf_at(pol(C, 50.0, a + 7.5), a + 7.5, 64.0, 9.0, 0.0);
        front += &leaf_at(pol(C, 40.0, a), a, 84.0, 11.0, 0.0);
        let _ = write!(ribs, "M{}L{}", p(pol(C, 50.0, a)), p(pol(C, 112.0, a)));
    }
    for i in 0..12 {
        let a = i as f32 * 30.0 + 15.0;
        inner += &leaf_at(pol(C, 16.0, a), a, 34.0, 8.0, 0.0);
    }
    let _ = write!(
        s,
        r#"<g stroke="{dark}" stroke-width=".8"><path d="{back}" fill="{dark}"/><path d="{front}" fill="url(#sg)"/><path d="{ribs}" fill="none" stroke-width=".7"/><circle cx="320" cy="500" r="44" fill="{night}"/><path d="{inner}" fill="url(#sg)"/><circle cx="320" cy="500" r="18" fill="url(#sg)"/></g><circle cx="320" cy="500" r="12" fill="none" stroke="{dark}" stroke-width=".8"/><circle cx="320" cy="500" r="4" fill="{dark}"/>"#
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    s += &rr(40.0, 20.0, &ln(2.2));
    s += &dot_rect(48.0, 15.0, 8.0, 2.0, gold);
    s += &rr(56.0, 10.0, &ln(1.2));
    let cc = (86.0, 86.0);
    let mut cs = String::new();
    for k in 0..8 {
        let a = 45.0 * k as f32;
        cs += &leaf_at(
            pol(cc, 4.0, a),
            a,
            if k % 2 == 0 { 14.0 } else { 9.0 },
            3.0,
            0.0,
        );
    }
    s += &quad(
        "sq",
        &format!(
            r#"<path d="{cs}" fill="{gold}"/><circle cx="86" cy="86" r="2.4" fill="{night}"/>"#
        ),
    );
    s
}

fn star_path(c: Pt, ro: f32, ri: f32, k: usize, rot: f32) -> String {
    let pts: Vec<Pt> = (0..2 * k)
        .map(|i| {
            pol(
                c,
                if i % 2 == 0 { ro } else { ri },
                rot + 180.0 * i as f32 / k as f32,
            )
        })
        .collect();
    poly_d(&pts)
}

// ───────────────────────── 10 Lagoon ─────────────────────────

/// Venetian teal with silver tracery: interlaced circles like Gothic lace, and a quatrefoil
/// window in the middle.
fn lagoon() -> String {
    let (margin, teal, deep, silver, dim) = ("#0a3238", "#0f4a52", "#0b3a41", "#d3dade", "#9dbcc0");
    let g = 60.0f32;
    let r = g / std::f32::consts::SQRT_2;
    // a block of 2×2 cells, one circle per lattice point; their overlaps draw rosettes
    let (mut outer, mut inner, mut fl, mut dd) =
        (String::new(), String::new(), String::new(), Vec::new());
    for (ox, oy) in [(0.0, 0.0), (g, 0.0), (0.0, g), (g, g)] {
        let lc = (ox + g / 2.0, oy + g / 2.0);
        outer += &cp(lc, r);
        inner += &cp(lc, r - 4.0);
        for k in 0..4 {
            fl += &leaf_at(lc, 90.0 * k as f32, 6.0, 2.0, 0.0);
            fl += &leaf_at((ox, oy), 45.0 + 90.0 * k as f32, 7.0, 2.4, 0.0);
        }
        dd.push((ox, oy + g / 2.0));
        dd.push((ox + g / 2.0, oy));
    }
    let tile = format!(
        r#"<g id="lt"><path d="{outer}" fill="none" stroke="{silver}" stroke-width="1.1"/><path d="{inner}" fill="none" stroke="{dim}" stroke-opacity=".55" stroke-width=".7"/><path d="{}" stroke="{silver}" stroke-width="3.2" stroke-linecap="round"/><path d="{fl}" fill="{silver}"/></g>"#,
        dots(&dd)
    );
    let mut s = format!(
        "<defs>{tile}{}{}</defs>",
        field_clip("lk", 56.0, 10.0),
        radial("lg", C, 560.0, &[("#15646d", 0.0), (teal, 1.0)])
    );
    s += &bg(margin);
    s += &rr(56.0, 10.0, r#"fill="url(#lg)""#);
    let _ = write!(
        s,
        r#"<g clip-path="url(#lk)">{}</g>"#,
        tiled("lt", 2.0 * g, 2.0 * g, 56.0, 1)
    );
    // quatrefoil window with tracery
    let qf = lobes(C, 4, 64.0, 74.0, -90.0);
    let qf2 = lobes(C, 4, 64.0, 86.0, -90.0);
    let qf3 = lobes(C, 4, 64.0, 66.0, -90.0);
    let _ = write!(
        s,
        r#"<path d="{qf2}" fill="{margin}" stroke="{silver}" stroke-width="1"/><path d="{qf}" fill="{deep}" stroke="{silver}" stroke-width="2.4"/><path d="{qf3}" fill="none" stroke="{dim}" stroke-width=".8"/>"#
    );
    let mut tr = String::new();
    let mut lv = String::new();
    for k in 0..4 {
        let a = -90.0 + 90.0 * k as f32;
        let lc = pol(C, 76.0, a);
        tr += &cp(lc, 26.0);
        for j in 0..4 {
            lv += &leaf_at(
                pol(lc, 3.0, a + 90.0 * j as f32),
                a + 90.0 * j as f32,
                if j == 0 { 20.0 } else { 17.0 },
                5.0,
                0.0,
            );
        }
        lv += &cp(pol(C, 58.0, a + 45.0), 3.0);
    }
    tr += &cp(C, 42.0);
    for k in 0..8 {
        lv += &leaf_at(
            pol(C, 5.0, 45.0 * k as f32),
            45.0 * k as f32,
            if k % 2 == 0 { 34.0 } else { 26.0 },
            6.5,
            0.0,
        );
    }
    let _ = write!(
        s,
        r#"<path d="{tr}" fill="none" stroke="{silver}" stroke-width="1.2"/><path d="{lv}" fill="{silver}" fill-opacity=".92"/><circle cx="320" cy="500" r="7" fill="{deep}" stroke="{silver}" stroke-width="1.6"/><path d="{}" stroke="{silver}" stroke-width="2.6" stroke-linecap="round"/>"#,
        dots(&circle_pts(C, 48.0, 16, 11.25))
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{silver}" stroke-width="{}""#, n(w));
    s += &rr(39.0, 19.0, &ln(1.8));
    s += &dot_rect(47.0, 14.0, 6.0, 2.0, silver);
    s += &rr(56.0, 10.0, &ln(1.2));
    s
}

// ───────────────────────── 11 Laurel ─────────────────────────

/// Dark green regency stripes, a gold laurel garland around a medal with a double
/// fleur-de-lis, and a running laurel border.
fn laurel() -> String {
    let (margin, green, stripe, gold, pale, dark) = (
        "#0a231b", "#12352a", "#163d31", "#c9a24a", "#ecd58f", "#6e5020",
    );
    let mut stripes = String::new();
    for k in -13..=13 {
        let _ = write!(stripes, "M{} 78h9v844h-9Z", n(C.0 - 4.5 + 18.0 * k as f32));
    }
    let mut s = format!(
        "<defs>{}{}<clipPath id=\"lk\">{}</clipPath></defs>",
        radial(
            "lgg",
            C,
            200.0,
            &[(pale, 0.0), (gold, 0.7), ("#9c7a32", 1.0)]
        ),
        lin("lgf", &[(pale, 0.0), (gold, 0.6), ("#8a6a2c", 1.0)]),
        rr(78.0, 6.0, "")
    );
    s += &bg(margin);
    s += &rr(78.0, 6.0, &format!(r#"fill="{green}""#));
    let _ = write!(
        s,
        r#"<path d="{stripes}" fill="{stripe}" clip-path="url(#lk)"/>"#
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    s += &rr(38.0, 18.0, &ln(2.2));
    s += &rr(44.0, 13.0, &ln(0.8));
    s += &rr(74.0, 6.0, &ln(0.8));
    s += &rr(78.0, 6.0, &ln(1.4));
    // laurel border: leaves flow from the middle of each side toward the corners
    let (i0, dep) = (46.0, 26.0);
    let per = 24.0;
    let unit = |m: &dyn Fn(Pt) -> Pt, j: usize, k: usize| {
        let mid = dep / 2.0;
        if 2 * j + 1 == k {
            return cp(m((per / 2.0, mid)), 3.4)
                + &cp(m((per / 2.0 - 7.0, mid - 5.0)), 2.2)
                + &cp(m((per / 2.0 + 7.0, mid + 5.0)), 2.2);
        }
        let fwd = 2 * j + 1 > k;
        let u = |x: f32| if fwd { x } else { per - x };
        leaf(
            m((u(1.0), mid)),
            m((u(15.0), mid - 9.5)),
            3.6,
            if fwd { 1.0 } else { -1.0 },
        ) + &leaf(
            m((u(11.0), mid)),
            m((u(25.0), mid + 9.5)),
            3.6,
            if fwd { -1.0 } else { 1.0 },
        )
    };
    let stem = |m: &dyn Fn(Pt) -> Pt, j: usize, k: usize| {
        if 2 * j + 1 == k {
            String::new()
        } else {
            format!("M{}L{}", p(m((0.0, dep / 2.0))), p(m((per, dep / 2.0))))
        }
    };
    let _ = write!(
        s,
        r#"<path d="{}" {}/><path d="{}" fill="{gold}"/>"#,
        band(i0, dep, per, &stem),
        ln(1.2),
        band(i0, dep, per, &unit)
    );
    let mut corner = String::new();
    let cc = (i0 + dep / 2.0, i0 + dep / 2.0);
    for k in 0..4 {
        corner += &leaf_at(cc, 45.0 + 90.0 * k as f32, 10.0, 4.0, 0.0);
    }
    s += &quad(
        "lq",
        &format!(
            r#"<path d="{corner}" fill="{gold}"/><circle cx="{}" cy="{}" r="2" fill="{margin}"/>"#,
            n(cc.0),
            n(cc.1)
        ),
    );
    // garland
    let r = 168.0;
    let mut lv = String::new();
    let mut lv2 = String::new();
    for i in 0..40 {
        let a = i as f32 * 9.0;
        let b = pol(C, r, a);
        let l1 = leaf(b, pol(C, r + 24.0, a + 7.5), 5.6, 0.0);
        let l2 = leaf(b, pol(C, r - 22.0, a + 7.5), 5.4, 0.0);
        if i % 2 == 0 {
            lv += &l1;
            lv2 += &l2;
        } else {
            lv2 += &l1;
            lv += &l2;
        }
    }
    let berries: Vec<Pt> = (0..20)
        .map(|i| pol(C, r + 2.0, i as f32 * 18.0 + 4.5))
        .collect();
    let _ = write!(
        s,
        r##"<circle cx="320" cy="500" r="{}" fill="none" stroke="{dark}" stroke-width="2.4"/><g stroke="{dark}" stroke-width=".7"><path d="{lv2}" fill="#a8873c"/><path d="{lv}" fill="url(#lgg)"/></g><path d="{}" stroke="{pale}" stroke-width="4" stroke-linecap="round"/>"##,
        n(r),
        dots(&berries)
    );
    // clasps top and bottom
    let clasp = format!(
        r#"<path d="{}" fill="url(#lgf)" stroke="{dark}" stroke-width=".9"/><circle cx="320" cy="{}" r="2.6" fill="{dark}"/>"#,
        poly_d(&[
            (320.0, 500.0 - r - 16.0),
            (330.0, 500.0 - r),
            (320.0, 500.0 - r + 16.0),
            (310.0, 500.0 - r)
        ]),
        n(500.0 - r)
    );
    s += &two("lb", &clasp);
    // inner medal with a double fleur-de-lis
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="120" fill="{margin}"/><circle cx="320" cy="500" r="120" {}/><circle cx="320" cy="500" r="112" {}/><path d="{}" stroke="{gold}" stroke-width="2.4" stroke-linecap="round"/>"#,
        ln(1.8),
        ln(0.8),
        dots(&circle_pts(C, 104.0, 48, 0.0))
    );
    let fleur = "M0 -86C12 -70 17 -46 10 -26L5 -10H-5L-10 -26C-17 -46 -12 -70 0 -86ZM7 -9C14 -24 22 -42 38 -46C53 -49 62 -37 56 -27C52 -20 43 -22 45 -29C47 -35 40 -37 34 -33C25 -26 19 -15 14 -6ZM-7 -9C-14 -24 -22 -42 -38 -46C-53 -49 -62 -37 -56 -27C-52 -20 -43 -22 -45 -29C-47 -35 -40 -37 -34 -33C-25 -26 -19 -15 -14 -6Z";
    let _ = write!(
        s,
        r##"<g transform="translate(320 500)" stroke="{dark}" stroke-width="1"><path id="lf" d="{fleur}" fill="url(#lgf)"/><use href="#lf" transform="scale(1 -1)"/><rect x="-20" y="-7" width="40" height="14" rx="3" fill="url(#lgf)"/><path d="M-20 -2H20M-20 2H20" fill="none" stroke-width=".7"/><path d="M0 -76V-30M0 76V30" fill="none" stroke-width=".7"/></g>"##
    );
    s
}

// ───────────────────────── 12 Banknote ─────────────────────────

/// Old banknote: green guilloche on pale paper, a large oval rosette and four corner rosettes.
fn banknote() -> String {
    let (paper, ink, mid, light) = ("#e2e7d1", "#143a27", "#2f6448", "#8db095");
    let waves = {
        let a: Vec<Pt> = (0..=16)
            .map(|i| (3.0 * i as f32, 4.0 + 2.6 * (TAU * i as f32 / 16.0).sin()))
            .collect();
        format!(
            r#"<path d="{}" fill="none" stroke="{light}" stroke-width=".8"/>"#,
            rel(&a, false)
        )
    };
    let mut s = format!(
        "<defs>{}{}</defs>",
        pat("np", 48.0, 8.0, "", &waves),
        radial("ng", C, 520.0, &[("#eef1e3", 0.0), (paper, 1.0)])
    );
    s += &bg(paper);
    s += &rr(60.0, 6.0, r#"fill="url(#ng)""#);
    s += &rr(60.0, 6.0, r#"fill="url(#np)""#);
    let line = |c: &str, w: f32| format!(r#"fill="none" stroke="{c}" stroke-width="{}""#, n(w));
    // guilloche ribbons linking the corner rosettes
    let ribbon = |a: Pt, b: Pt, amp: f32| {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let cnt = (len / 22.0).round();
        let mut out = String::new();
        for ph in 0..3 {
            let pts: Vec<Pt> = (0..=(cnt as usize * 10))
                .map(|i| {
                    let t = i as f32 / (cnt * 10.0);
                    let o = amp * (TAU * cnt * t + ph as f32 * TAU / 3.0).sin();
                    (a.0 + d.0 * len * t - d.1 * o, a.1 + d.1 * len * t + d.0 * o)
                })
                .collect();
            out += &rel(&pts, false);
        }
        out
    };
    let rb = ribbon((94.0, 242.0), (94.0, 758.0), 8.0)
        + &ribbon((546.0, 242.0), (546.0, 758.0), 8.0)
        + &ribbon((226.0, 186.0), (414.0, 186.0), 9.0)
        + &ribbon((226.0, 814.0), (414.0, 814.0), 9.0);
    let _ = write!(s, r#"<path d="{rb}" {}/>"#, line(mid, 0.8));
    // central oval rosette over a clear window
    let _ = write!(
        s,
        r#"<ellipse cx="320" cy="500" rx="200" ry="270" fill="url(#ng)"/><g transform="translate(320 500) scale(1 1.32)">"#
    );
    s += &guil(
        "n1",
        O,
        &wring(O, 168.0, 20.0, 20.0, 0.0, 240),
        7,
        360.0 / 20.0 / 7.0,
        &line(ink, 0.75),
    );
    s += &guil(
        "n2",
        O,
        &troch(O, 112.0, 16.0, -17.0, 432),
        4,
        360.0 / 18.0 / 4.0,
        &line(mid, 0.85),
    );
    s += &guil(
        "n3",
        O,
        &troch(O, 40.0, 32.0, -13.0, 336),
        4,
        360.0 / 14.0 / 4.0,
        &line(ink, 0.75),
    );
    for (r, w) in [(194.0, 1.6), (199.0, 0.7), (142.0, 1.0), (84.0, 1.0)] {
        let _ = write!(s, r#"<circle r="{}" {}/>"#, n(r), line(ink, w));
    }
    s += "</g>";
    // corner rosettes
    let cc = (150.0, 186.0);
    let mut cr = format!(
        r#"<circle cx="{}" cy="{}" r="74" fill="{paper}"/>"#,
        n(cc.0),
        n(cc.1)
    );
    cr += &guil(
        "n4",
        cc,
        &wring(cc, 56.0, 12.0, 12.0, 0.0, 144),
        5,
        6.0,
        &line(ink, 0.75),
    );
    cr += &guil(
        "n5",
        cc,
        &troch(cc, 22.0, 15.0, -9.0, 200),
        3,
        13.0,
        &line(mid, 0.85),
    );
    for (r, w) in [(70.0, 1.4), (40.0, 0.8)] {
        let _ = write!(
            cr,
            r#"<circle cx="{}" cy="{}" r="{}" {}/>"#,
            n(cc.0),
            n(cc.1),
            n(r),
            line(ink, w)
        );
    }
    s += &quad("nq", &cr);
    // border: dark band with a light rope
    s += &rr(36.0, 18.0, &line(ink, 2.0));
    s += &rr(
        47.0,
        13.0,
        &format!(r#"fill="none" stroke="{ink}" stroke-width="14""#),
    );
    let rope = |ph: f32| {
        let mut pts = Vec::new();
        let i = 47.0;
        let cs = [(i, i), (W - i, i), (W - i, H - i), (i, H - i)];
        for k in 0..4 {
            let (a, b) = (cs[k], cs[(k + 1) % 4]);
            let len = (b.0 - a.0).abs() + (b.1 - a.1).abs();
            let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
            let cnt = (len / 14.0).round();
            let steps = (cnt * 8.0) as usize;
            for st in 0..steps {
                let t = st as f32 / steps as f32;
                let o = 4.0 * (TAU * cnt * t + ph).sin();
                pts.push((a.0 + d.0 * len * t - d.1 * o, a.1 + d.1 * len * t + d.0 * o));
            }
        }
        rel(&pts, true)
    };
    let _ = write!(
        s,
        r#"<path d="{}{}" {}/>"#,
        rope(0.0),
        rope(std::f32::consts::PI),
        line(paper, 0.8)
    );
    s += &rr(60.0, 6.0, &line(ink, 1.2));
    s
}

// ───────────────────────── 13 Celestial ─────────────────────────

/// Deep navy star map: constellations, a planisphere grid, a gold sun and two crescent moons.
fn celestial() -> String {
    let (night, gold, pale, dark, star_c) = ("#0e1735", "#c9a24a", "#f0d995", "#7a5a22", "#efe7cf");
    let mut s = format!(
        "<defs>{}{}</defs>",
        radial("cn", C, 560.0, &[("#1a2856", 0.0), (night, 1.0)]),
        radial("cs", C, 48.0, &[(pale, 0.0), (gold, 0.7), ("#a9822f", 1.0)])
    );
    s += &bg("#0a1029");
    s += &rr(56.0, 10.0, r#"fill="url(#cn)""#);
    // planisphere grid
    let mut grid = String::new();
    for r in [80.0, 160.0, 240.0] {
        grid += &cp(C, r);
    }
    for i in 0..12 {
        let a = i as f32 * 15.0;
        let _ = write!(grid, "M{}L{}", p(pol(C, -240.0, a)), p(pol(C, 240.0, a)));
    }
    let mut limb = String::new();
    for i in 0..120 {
        let a = i as f32 * 3.0;
        let l = if i % 10 == 0 {
            12.0
        } else if i % 5 == 0 {
            8.0
        } else {
            4.5
        };
        let _ = write!(limb, "M{}L{}", p(pol(C, 240.0, a)), p(pol(C, 240.0 + l, a)));
    }
    let _ = write!(
        s,
        r#"<path d="{limb}" stroke="{gold}" stroke-opacity=".7" stroke-width=".9"/><circle cx="320" cy="500" r="254" fill="none" stroke="{gold}" stroke-opacity=".7" stroke-width="1"/><circle cx="320" cy="500" r="240" fill="none" stroke="{gold}" stroke-opacity=".7" stroke-width="1"/>"#
    );
    let _ = write!(
        s,
        r##"<path d="{grid}" fill="none" stroke="#7f93c8" stroke-opacity=".28" stroke-width=".8"/><ellipse cx="320" cy="500" rx="238" ry="96" transform="rotate(-28 320 500)" fill="none" stroke="{gold}" stroke-opacity=".55" stroke-width="1" stroke-dasharray="4 4"/>"##
    );
    // stars (generated for the top half and turned for the bottom)
    let mut rng = Rng(0x2545_f491);
    let (mut s1, mut s2, mut s3) = (Vec::new(), Vec::new(), Vec::new());
    let mut tries = 0;
    while s1.len() + s2.len() + s3.len() < 150 && tries < 5000 {
        tries += 1;
        let q = (64.0 + 512.0 * rng.next(), 64.0 + 436.0 * rng.next());
        let dc = ((q.0 - C.0).powi(2) + (q.1 - C.1).powi(2)).sqrt();
        let dm = ((q.0 - 320.0).powi(2) + (q.1 - 196.0).powi(2)).sqrt();
        if dc < 122.0 || dm < 58.0 {
            continue;
        }
        let r = rng.next();
        if r < 0.62 {
            s1.push(q);
        } else if r < 0.9 {
            s2.push(q);
        } else {
            s3.push(q);
        }
    }
    let mut stars = format!(
        r#"<g stroke="{star_c}" stroke-linecap="round"><path d="{}" stroke-width="1.4" stroke-opacity=".6"/><path d="{}" stroke-width="2.2" stroke-opacity=".8"/><path d="{}" stroke-width="3.2"/></g>"#,
        dots(&s1),
        dots(&s2),
        dots(&s3)
    );
    // constellations
    let cons: [(Pt, &[Pt]); 5] = [
        (
            (104.0, 110.0),
            &[
                (0.0, 0.0),
                (24.0, 22.0),
                (50.0, 8.0),
                (72.0, 32.0),
                (98.0, 14.0),
            ],
        ),
        (
            (396.0, 96.0),
            &[
                (0.0, 0.0),
                (26.0, 8.0),
                (50.0, 4.0),
                (70.0, 18.0),
                (96.0, 20.0),
                (100.0, 46.0),
                (74.0, 44.0),
                (70.0, 18.0),
            ],
        ),
        (
            (452.0, 300.0),
            &[
                (0.0, 40.0),
                (34.0, 0.0),
                (64.0, 34.0),
                (40.0, 74.0),
                (0.0, 40.0),
            ],
        ),
        (
            (96.0, 300.0),
            &[(0.0, 0.0), (20.0, 52.0), (54.0, 58.0), (76.0, 8.0)],
        ),
        (
            (180.0, 210.0),
            &[(0.0, 0.0), (30.0, -12.0), (58.0, 4.0), (84.0, -6.0)],
        ),
    ];
    let mut cl = String::new();
    let mut nodes = Vec::new();
    for (o, pts) in cons.iter() {
        let v: Vec<Pt> = pts.iter().map(|q| (o.0 + q.0, o.1 + q.1)).collect();
        cl += &rel(&v, false);
        nodes.extend(v);
    }
    let mut sparks = String::new();
    for (i, q) in nodes.iter().enumerate() {
        if i % 3 == 0 {
            sparks += &star_path(*q, 7.0, 1.4, 4, -90.0);
        }
    }
    let _ = write!(
        stars,
        r##"<path d="{cl}" fill="none" stroke="#a9b8e0" stroke-opacity=".55" stroke-width=".9"/><path d="{}" stroke="{star_c}" stroke-width="4" stroke-linecap="round"/><path d="{sparks}" fill="{pale}"/>"##,
        dots(&nodes)
    );
    // crescent moon
    let mc = (320.0, 196.0);
    let (rm, rin, dx) = (34.0f32, 29.0f32, 15.0f32);
    let x = (rm * rm - rin * rin + dx * dx) / (2.0 * dx);
    let y = (rm * rm - x * x).max(0.0).sqrt();
    let lg_in = if x - dx > 0.0 { 1 } else { 0 };
    let moon = format!(
        "M{}A{rm} {rm} 0 1 0 {}A{rin} {rin} 0 {lg_in} 1 {}Z",
        p((mc.0 + x, mc.1 - y)),
        p((mc.0 + x, mc.1 + y)),
        p((mc.0 + x, mc.1 - y))
    );
    let _ = write!(
        stars,
        r#"<path d="{moon}" fill="url(#cs)" stroke="{dark}" stroke-width="1"/>"#
    );
    s += &two("cst", &stars);
    // sun
    let mut sr = String::new();
    for i in 0..16 {
        let a = i as f32 * 22.5;
        sr += &poly_d(&[
            pol(C, 50.0, a - 7.0),
            pol(C, 104.0, a),
            pol(C, 50.0, a + 7.0),
        ]);
        let b = a + 11.25;
        sr += &poly_d(&[
            pol(C, 50.0, b - 4.0),
            pol(C, 80.0, b),
            pol(C, 50.0, b + 4.0),
        ]);
    }
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="114" fill="{night}" fill-opacity=".45"/><path d="{sr}" fill="url(#cs)" stroke="{dark}" stroke-width=".8" stroke-linejoin="round"/><circle cx="320" cy="500" r="50" fill="url(#cs)" stroke="{dark}" stroke-width="1.2"/><circle cx="320" cy="500" r="40" fill="none" stroke="{dark}" stroke-width=".8"/><circle cx="320" cy="500" r="30" fill="none" stroke="{dark}" stroke-width=".6" stroke-dasharray="1.5 2.5"/><path d="{}" fill="{dark}"/>"#,
        star_path(C, 16.0, 6.0, 8, -90.0)
    );
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    s += &rr(40.0, 20.0, &ln(2.0));
    s += &rr(47.0, 14.0, &ln(0.8));
    s += &rr(56.0, 10.0, &ln(1.2));
    s
}

// ───────────────────────── 14 Settebello ─────────────────────────

/// The precious one: black-emerald and gold, a central oro coin and the four suits in corner
/// roundels, all over a fine gold guilloche.
fn settebello() -> String {
    let (black, green, gold, pale, dark) = ("#06130e", "#0c2a1f", "#c9a24a", "#f3dfa2", "#5a4218");
    let mesh = {
        let a: Vec<Pt> = (0..=16)
            .map(|i| (1.75 * i as f32, 5.0 + 3.6 * (TAU * i as f32 / 16.0).sin()))
            .collect();
        let b: Vec<Pt> = a.iter().map(|q| (q.0, 10.0 - q.1)).collect();
        format!(
            r#"<path d="{}{}" fill="none" stroke="{gold}" stroke-width=".6" stroke-opacity=".22"/>"#,
            rel(&a, false),
            rel(&b, false)
        )
    };
    let mut s = format!(
        "<defs>{}{}{}{}</defs>",
        pat("tp", 28.0, 10.0, "", &mesh),
        radial(
            "tg",
            C,
            560.0,
            &[("#123a2b", 0.0), (green, 0.5), (black, 1.0)]
        ),
        radial(
            "tc",
            C,
            104.0,
            &[(pale, 0.0), (gold, 0.65), ("#8a6a2c", 1.0)]
        ),
        lin("tl", &[(pale, 0.0), (gold, 0.55), ("#8a6a2c", 1.0)])
    );
    s += &bg(black);
    s += &rr(56.0, 10.0, r#"fill="url(#tg)""#);
    s += &rr(56.0, 10.0, r#"fill="url(#tp)""#);
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    // guilloche crown around the coin
    let _ = write!(
        s,
        r#"<circle cx="320" cy="500" r="200" fill="{black}" fill-opacity=".7"/>"#
    );
    s += &guil(
        "t1",
        C,
        &wring(C, 172.0, 16.0, 24.0, 0.0, 288),
        6,
        360.0 / 24.0 / 6.0,
        &ln(0.7),
    );
    s += &guil(
        "t2",
        C,
        &troch(C, 132.0, 10.0, -23.0, 432),
        3,
        360.0 / 24.0 / 3.0,
        &ln(0.6),
    );
    for (r, w) in [(194.0, 1.6), (199.0, 0.6), (150.0, 1.0), (116.0, 1.2)] {
        let _ = write!(s, r#"<circle cx="320" cy="500" r="{}" {}/>"#, n(r), ln(w));
    }
    s += &format!(
        r#"<path d="{}" stroke="{gold}" stroke-width="3" stroke-linecap="round"/>"#,
        dots(&circle_pts(C, 207.0, 72, 0.0))
    );
    // the oro coin
    s += &coin_d(C, 100.0, "tc", dark);
    // corner roundels with the suits
    let spots = [
        ((126.0, 160.0), 0u8, 0.0),
        ((514.0, 160.0), 1, 0.0),
        ((126.0, 840.0), 3, 180.0),
        ((514.0, 840.0), 2, 180.0),
    ];
    for (c, suit, rot) in spots {
        let _ = write!(
            s,
            r#"<circle cx="{x}" cy="{y}" r="56" fill="{black}" stroke="{gold}" stroke-width="1.6"/><circle cx="{x}" cy="{y}" r="50" {}/><path d="{}" stroke="{gold}" stroke-width="2.2" stroke-linecap="round"/>"#,
            ln(0.6),
            dots(&circle_pts(c, 62.0, 36, 0.0)),
            x = n(c.0),
            y = n(c.1)
        );
        let _ = write!(
            s,
            r#"<g transform="translate({} {}) rotate({rot})">{}</g>"#,
            n(c.0),
            n(c.1),
            suit_d(suit, dark)
        );
    }
    // palmettes on the axes
    let (p1, l1) = palmette((320.0, 288.0), -90.0, 46.0, 7);
    let (p2, l2) = palmette((108.0, 500.0), 180.0, 30.0, 5);
    s += &two(
        "tf",
        &format!(
            r#"<path d="{p1}{p2}" fill="url(#tl)" stroke="{dark}" stroke-width=".8"/><path d="{l1}{l2}" {}/><circle cx="320" cy="288" r="4" fill="{gold}"/><circle cx="108" cy="500" r="3" fill="{gold}"/>"#,
            ln(1.1)
        ),
    );
    // border
    s += &rr(38.0, 18.0, &ln(2.4));
    s += &rr(45.0, 13.0, &ln(0.8));
    s += &dot_rect(50.5, 11.0, 6.0, 1.8, gold);
    s += &rr(56.0, 10.0, &ln(1.4));
    s
}

// ───────────────────────── 15 The Legend ─────────────────────────

/// The Legend's own back, earned only by beating the last stage of the Journey: black lacquer
/// and gold leaf. A sunburst radiates from an ivory cartouche that holds the seven coins of
/// the settebello, a ruby at its heart; crowns close both ends, and a jewelled double border
/// frames it all.
fn legend() -> String {
    let (black, gold, pale, dark, ruby) = ("#07060a", "#c9a24a", "#f6e3a6", "#4a3410", "#9b1c2e");
    let (rx, ry) = (134.0f32, 204.0f32);
    // a point on the cartouche's ellipse, `grow` units further out, at angle `deg`
    let on = |deg: f32, grow: f32| {
        let a = deg.to_radians();
        (C.0 + (rx + grow) * a.cos(), C.1 + (ry + grow) * a.sin())
    };
    let mut s = format!(
        "<defs>{}{}{}{}{}{}{}<clipPath id=\"xk\">{}</clipPath></defs>",
        radial(
            "xb",
            C,
            620.0,
            &[("#2b2030", 0.0), ("#16101a", 0.5), (black, 1.0)]
        ),
        lin("xg", &[(pale, 0.0), (gold, 0.55), ("#8a6a2c", 1.0)]),
        radial(
            "tl",
            C,
            260.0,
            &[(pale, 0.0), (gold, 0.7), ("#8a6a2c", 1.0)]
        ),
        radial(
            "xc",
            O,
            40.0,
            &[(pale, 0.0), (gold, 0.62), ("#86662a", 1.0)]
        ),
        radial(
            "xi",
            C,
            230.0,
            &[("#fffaf0", 0.0), ("#f3e8cc", 0.55), ("#d6c294", 1.0)]
        ),
        radial(
            "xr",
            C,
            330.0,
            &[(gold, 0.0), (gold, 0.55), ("#8a6a2c", 1.0)]
        ),
        format!(
            r#"<radialGradient id="xh" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="{pale}" stop-opacity=".35"/><stop offset=".6" stop-color="{gold}" stop-opacity=".12"/><stop offset="1" stop-color="{gold}" stop-opacity="0"/></radialGradient>"#
        ),
        rr(56.0, 10.0, "")
    );
    s += &bg(black);
    s += &rr(56.0, 10.0, r#"fill="url(#xb)""#);
    let ln = |w: f32| format!(r#"fill="none" stroke="{gold}" stroke-width="{}""#, n(w));
    // engraved rays over the whole field, faint
    let mut fine = String::new();
    for i in 0..120 {
        let a = i as f32 * 3.0;
        fine += &wedge(C, 0.0, 720.0, a, a + 0.9);
    }
    let _ = write!(
        s,
        r#"<path d="{fine}" fill="{gold}" fill-opacity=".07" clip-path="url(#xk)"/>"#
    );
    // the sunburst: long and short flames from the cartouche's rim
    let mut long = String::new();
    let mut short = String::new();
    for i in 0..36 {
        let a = i as f32 * 10.0;
        let (len, half) = if i % 2 == 0 {
            (128.0, 3.6)
        } else {
            (78.0, 3.0)
        };
        let tri = poly_d(&[on(a - half, 6.0), on(a, len), on(a + half, 6.0)]);
        if i % 2 == 0 {
            long += &tri;
        } else {
            short += &tri;
        }
    }
    let _ = write!(
        s,
        r#"<path d="{long}" fill="url(#xr)" stroke="{dark}" stroke-width=".8"/><path d="{short}" fill="url(#xr)" fill-opacity=".75" stroke="{dark}" stroke-width=".6"/>"#
    );
    // beads at the tips of the long rays
    let tips: Vec<Pt> = (0..18).map(|i| on(i as f32 * 20.0, 140.0)).collect();
    let _ = write!(
        s,
        r#"<path d="{}" stroke="{pale}" stroke-width="5" stroke-linecap="round"/>"#,
        dots(&tips)
    );
    // a warm glow behind the cartouche
    let _ = write!(
        s,
        r#"<ellipse cx="320" cy="500" rx="{}" ry="{}" fill="url(#xh)"/>"#,
        n(rx + 90.0),
        n(ry + 90.0)
    );
    // the cartouche
    let _ = write!(
        s,
        r#"<ellipse cx="320" cy="500" rx="{}" ry="{}" fill="{black}"/><ellipse cx="320" cy="500" rx="{}" ry="{}" fill="url(#xi)" stroke="{dark}" stroke-width="2"/><ellipse cx="320" cy="500" rx="{}" ry="{}" fill="none" stroke="url(#xg)" stroke-width="6"/><ellipse cx="320" cy="500" rx="{}" ry="{}" fill="none" stroke="{dark}" stroke-width=".8"/>"#,
        n(rx + 12.0),
        n(ry + 12.0),
        n(rx),
        n(ry),
        n(rx + 6.0),
        n(ry + 6.0),
        n(rx - 10.0),
        n(ry - 10.0)
    );
    let rim: Vec<Pt> = (0..64).map(|i| on(i as f32 * 360.0 / 64.0, 6.0)).collect();
    let rim2: Vec<Pt> = (0..48).map(|i| on(i as f32 * 7.5 + 3.75, -16.0)).collect();
    let _ = write!(
        s,
        r#"<path d="{}" stroke="{pale}" stroke-width="2.6" stroke-linecap="round"/><path d="{}" stroke="{gold}" stroke-width="2" stroke-linecap="round"/>"#,
        dots(&rim),
        dots(&rim2)
    );
    // the seven coins of the settebello, 2-3-2, with a ruby in the middle one
    let coins = [
        (-50.0, -122.0),
        (50.0, -122.0),
        (-80.0, 0.0),
        (0.0, 0.0),
        (80.0, 0.0),
        (-50.0, 122.0),
        (50.0, 122.0),
    ];
    for (k, (dx, dy)) in coins.iter().enumerate() {
        let r = if k == 3 { 40.0 } else { 34.0 };
        let _ = write!(
            s,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{dark}" fill-opacity=".25"/>"#,
            n(C.0 + dx),
            n(C.1 + dy + 3.0),
            n(r + 1.0)
        );
        let _ = write!(
            s,
            r#"<g transform="translate({} {})">{}</g>"#,
            n(C.0 + dx),
            n(C.1 + dy),
            coin_d(O, r, "xc", dark)
        );
    }
    let _ = write!(
        s,
        r##"<path d="{}" fill="{ruby}" stroke="{dark}" stroke-width="1"/><path d="{}" fill="#ffffff" fill-opacity=".45"/>"##,
        star_path(C, 13.0, 8.0, 8, -90.0),
        star_path((C.0 - 3.0, C.1 - 4.0), 4.0, 2.0, 4, -90.0)
    );
    // crowns over both ends of the cartouche
    let cy = C.1 - ry - 52.0;
    let crown = format!(
        "M{l} {b}L{l2} {m}L{x1} {t1}L{x2} {m2}L320 {t0}L{x3} {m2}L{x4} {t1}L{r2} {m}L{r} {b}Z",
        l = n(276.0),
        l2 = n(270.0),
        r = n(364.0),
        r2 = n(370.0),
        b = n(cy + 22.0),
        m = n(cy - 4.0),
        x1 = n(286.0),
        x2 = n(302.0),
        x3 = n(338.0),
        x4 = n(354.0),
        t0 = n(cy - 30.0),
        t1 = n(cy - 18.0),
        m2 = n(cy + 2.0)
    );
    let jewels: Vec<Pt> = vec![
        (270.0, cy - 8.0),
        (286.0, cy - 22.0),
        (320.0, cy - 34.0),
        (354.0, cy - 22.0),
        (370.0, cy - 8.0),
    ];
    s += &two(
        "xw",
        &format!(
            r#"<path d="{crown}" fill="url(#xg)" stroke="{dark}" stroke-width="1.2"/><rect x="274" y="{}" width="92" height="9" rx="2" fill="url(#xg)" stroke="{dark}" stroke-width="1"/><path d="{}" stroke="{pale}" stroke-width="6.5" stroke-linecap="round"/><circle cx="320" cy="{}" r="4.5" fill="{ruby}" stroke="{dark}"/><circle cx="300" cy="{}" r="3" fill="{ruby}"/><circle cx="340" cy="{}" r="3" fill="{ruby}"/>"#,
            n(cy + 20.0),
            dots(&jewels),
            n(cy + 8.0),
            n(cy + 24.5),
            n(cy + 24.5)
        ),
    );
    // corner stars
    let star = star_path((122.0, 150.0), 30.0, 9.0, 4, -90.0);
    let star2 = star_path((122.0, 150.0), 16.0, 5.0, 4, -45.0);
    s += &quad(
        "xq",
        &format!(
            r#"<path d="{star}" fill="url(#xg)" stroke="{dark}" stroke-width=".9"/><path d="{star2}" fill="{gold}" fill-opacity=".55"/><circle cx="122" cy="150" r="4.5" fill="{ruby}" stroke="{dark}" stroke-width=".8"/>"#
        ),
    );
    // the border: gold rules, a jewelled row and a fine inner line
    s += &rr(36.0, 20.0, &ln(3.0));
    s += &rr(43.0, 14.0, &ln(0.9));
    s += &dot_rect(49.5, 12.0, 7.0, 2.2, pale);
    s += &rr(56.0, 10.0, &ln(1.6));
    s += &rr(
        68.0,
        8.0,
        &format!(r#"fill="none" stroke="{gold}" stroke-opacity=".45" stroke-width=".8""#),
    );
    s
}

/// A gold coin with beaded rim and engraved rosette, centred on `c`.
fn coin_d(c: Pt, r: f32, grad: &str, dark: &str) -> String {
    let mut ros = String::new();
    for k in 0..8 {
        ros += &leaf_at(c, -90.0 + 45.0 * k as f32, r * 0.5, r * 0.1, 0.0);
    }
    let mut ros2 = String::new();
    for k in 0..8 {
        ros2 += &leaf_at(
            pol(c, r * 0.08, -67.5 + 45.0 * k as f32),
            -67.5 + 45.0 * k as f32,
            r * 0.3,
            r * 0.07,
            0.0,
        );
    }
    format!(
        r#"<circle cx="{x}" cy="{y}" r="{}" fill="url(#{grad})" stroke="{dark}" stroke-width="{}"/><path d="{}" stroke="{dark}" stroke-width="{}" stroke-linecap="round"/><circle cx="{x}" cy="{y}" r="{}" fill="none" stroke="{dark}" stroke-width="{}"/><circle cx="{x}" cy="{y}" r="{}" fill="none" stroke="{dark}" stroke-width="{}"/><path d="{ros}" fill="none" stroke="{dark}" stroke-width="{}"/><path d="{ros2}" fill="{dark}" fill-opacity=".55"/><circle cx="{x}" cy="{y}" r="{}" fill="{dark}"/>"#,
        n(r),
        n(r * 0.025),
        dots(&circle_pts(c, r * 0.9, 48, 0.0)),
        n(r * 0.06),
        n(r * 0.8),
        n(r * 0.014),
        n(r * 0.62),
        n(r * 0.01),
        n(r * 0.012),
        n(r * 0.07),
        x = n(c.0),
        y = n(c.1)
    )
}

/// Spanish suit symbol drawn around the origin, about 76 units tall: 0 coins, 1 cups,
/// 2 swords, 3 clubs.
fn suit_d(suit: u8, dark: &str) -> String {
    match suit {
        0 => coin_d(O, 34.0, "tl", dark),
        1 => format!(
            r#"<path d="M-24 -30H24C24 -8 13 4 0 6C-13 4 -24 -8 -24 -30ZM-3.5 6H3.5V22H-3.5ZM-18 34C-16 26 -8 22 0 22C8 22 16 26 18 34Z" fill="url(#tl)" stroke="{dark}" stroke-width="1"/><path d="M-24 -30H24M-20 -21H20M-13 0H13M-15 29H15" fill="none" stroke="{dark}" stroke-width=".9"/><circle cy="14" r="5.5" fill="url(#tl)" stroke="{dark}"/>"#
        ),
        2 => format!(
            r#"<path d="M0 -40L5 -32V14H-5V-32Z" fill="url(#tl)" stroke="{dark}"/><path d="M0 -33V12" stroke="{dark}" stroke-width=".8"/><path d="M-20 13C-14 13 -10 14 0 14C10 14 14 13 20 13C21 17 18 19 14 19H-14C-18 19 -21 17 -20 13ZM-3.2 19H3.2V33H-3.2Z" fill="url(#tl)" stroke="{dark}"/><path d="M-3.2 23L3.2 25M-3.2 27L3.2 29" stroke="{dark}" stroke-width=".7"/><circle cy="37" r="4.5" fill="url(#tl)" stroke="{dark}"/>"#
        ),
        _ => format!(
            r#"<path d="M9 -18L19 -27L24 -20L11 -9ZM-8 0L-19 -8L-23 -1L-8 10ZM6 14L14 8L17 14L6 22Z" fill="url(#tl)" stroke="{dark}"/><path d="M-4.5 38C-5 26 -7 12 -9 -2C-12 -16 -16 -26 -12 -34C-8 -42 8 -42 12 -34C16 -26 12 -14 9 -2C7 12 5 26 4.5 38Z" fill="url(#tl)" stroke="{dark}"/><path d="M-5 30H5M-4.8 34H4.8" stroke="{dark}" stroke-width=".8"/><g fill="url(#tl)" stroke="{dark}" stroke-width=".9"><ellipse cx="21.5" cy="-23.5" rx="3" ry="4.6" transform="rotate(45 21.5 -23.5)"/><ellipse cx="-21" cy="-4.5" rx="3" ry="4.6" transform="rotate(-50 -21 -4.5)"/><ellipse cx="15.5" cy="11" rx="2.2" ry="3.6" transform="rotate(55 15.5 11)"/></g><path d="M-4 -30C-5 -12 -3 10 -2 26M4 -32C5 -14 3 8 2 26" fill="none" stroke="{dark}" stroke-width=".8"/>"#
        ),
    }
}

/// Engraved palmette (anthemion): `k` outlined petals fanning from `base` toward `dir`, with a
/// pair of scrolls at the foot.
fn palmette(base: Pt, dir: f32, size: f32, k: usize) -> (String, String) {
    let mut petals = String::new();
    for i in 0..k {
        let t = i as f32 / (k - 1) as f32 - 0.5;
        let a = dir + t * 128.0;
        let l = size * (1.0 - 0.5 * (2.0 * t).powi(2));
        petals += &leaf_at(
            pol(base, size * 0.1, a),
            a,
            l,
            size * 0.13,
            -t * size * 0.16,
        );
    }
    let mut lines = String::new();
    for s in [-1.0f32, 1.0] {
        let c = pol(base, size * 0.28, dir + s * 95.0);
        lines += &rel(
            &spiral(
                c,
                size * 0.2,
                size * 0.04,
                dir + 180.0 + s * 20.0,
                -s * 400.0,
                30,
            ),
            false,
        );
    }
    (petals, lines)
}

/// Repeats `#id` (drawn in a `w`×`h` cell from the origin) on a lattice whose cell is centred on
/// the card centre, covering the card inset by `inset`, plus `extra` cells of margin for
/// ornament that spills out of its cell. Unlike `<pattern>`, the copies stay exact at any
/// raster size, so the design keeps its two-way symmetry.
fn tiled(id: &str, w: f32, h: f32, inset: f32, extra: i32) -> String {
    let (x0, y0) = (C.0 - w / 2.0, C.1 - h / 2.0);
    let mx = ((C.0 - inset) / w + 0.5).ceil() as i32 - 1 + extra;
    let my = ((C.1 - inset) / h + 0.5).ceil() as i32 - 1 + extra;
    let mut s = String::new();
    for j in -my..=my {
        for i in -mx..=mx {
            let _ = write!(
                s,
                r##"<use href="#{id}" x="{}" y="{}"/>"##,
                n(x0 + i as f32 * w),
                n(y0 + j as f32 * h)
            );
        }
    }
    s
}

/// Clip path with the rounded field rectangle inset by `i`.
fn field_clip(id: &str, i: f32, rx: f32) -> String {
    format!(r#"<clipPath id="{id}">{}</clipPath>"#, rr(i, rx, ""))
}

/// Applies the similarity transform `m` = (a, b, c, d, e, f) to path data written by this
/// module (single-letter commands, space-separated numbers; no S or T). The result uses
/// absolute M, L, C, Q, A and Z only.
fn xf(d: &str, m: [f32; 6]) -> String {
    let mut toks: Vec<(char, Vec<f32>)> = Vec::new();
    let mut num = String::new();
    let flush = |num: &mut String, toks: &mut Vec<(char, Vec<f32>)>| {
        if !num.is_empty() {
            if let (Some(last), Ok(v)) = (toks.last_mut(), num.parse::<f32>()) {
                last.1.push(v);
            }
            num.clear();
        }
    };
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            flush(&mut num, &mut toks);
            toks.push((ch, Vec::new()));
        } else if ch == ' ' || ch == ',' {
            flush(&mut num, &mut toks);
        } else if ch == '-' && !num.is_empty() && !num.ends_with('e') {
            flush(&mut num, &mut toks);
            num.push(ch);
        } else {
            num.push(ch);
        }
    }
    flush(&mut num, &mut toks);
    let ap = |q: Pt| {
        (
            m[0] * q.0 + m[2] * q.1 + m[4],
            m[1] * q.0 + m[3] * q.1 + m[5],
        )
    };
    let det = m[0] * m[3] - m[1] * m[2];
    let k = det.abs().sqrt();
    let mut out = String::new();
    let (mut cur, mut start) = (O, O);
    for (cmd, v) in toks {
        let rel = cmd.is_ascii_lowercase();
        let abs = |q: Pt, cur: Pt| if rel { (cur.0 + q.0, cur.1 + q.1) } else { q };
        match cmd.to_ascii_uppercase() {
            'M' | 'L' => {
                for (i, c) in v.chunks(2).enumerate() {
                    let q = abs((c[0], c[1]), cur);
                    out.push(if i == 0 && cmd.eq_ignore_ascii_case(&'M') {
                        'M'
                    } else {
                        'L'
                    });
                    out += &p(ap(q));
                    if i == 0 && cmd.eq_ignore_ascii_case(&'M') {
                        start = q;
                    }
                    cur = q;
                }
            }
            'H' | 'V' => {
                for x in v {
                    let q = if cmd.eq_ignore_ascii_case(&'H') {
                        (if rel { cur.0 + x } else { x }, cur.1)
                    } else {
                        (cur.0, if rel { cur.1 + x } else { x })
                    };
                    out.push('L');
                    out += &p(ap(q));
                    cur = q;
                }
            }
            'C' => {
                for c in v.chunks(6) {
                    let (q1, q2, q3) = (
                        abs((c[0], c[1]), cur),
                        abs((c[2], c[3]), cur),
                        abs((c[4], c[5]), cur),
                    );
                    let _ = write!(out, "C{} {} {}", p(ap(q1)), p(ap(q2)), p(ap(q3)));
                    cur = q3;
                }
            }
            'Q' => {
                for c in v.chunks(4) {
                    let (q1, q2) = (abs((c[0], c[1]), cur), abs((c[2], c[3]), cur));
                    let _ = write!(out, "Q{} {}", p(ap(q1)), p(ap(q2)));
                    cur = q2;
                }
            }
            'A' => {
                for c in v.chunks(7) {
                    let q = abs((c[5], c[6]), cur);
                    let sweep = if det < 0.0 { 1.0 - c[4] } else { c[4] };
                    let _ = write!(
                        out,
                        "A{} {} 0 {} {} {}",
                        n(c[0] * k),
                        n(c[1] * k),
                        c[3] as i32,
                        sweep as i32,
                        p(ap(q))
                    );
                    cur = q;
                }
            }
            _ => {
                out.push('Z');
                cur = start;
            }
        }
    }
    out
}

/// Path data mirrored into the four quadrants around the origin, as two paths: the mirror
/// images wind the other way, so they must not share a path with the originals (the nonzero
/// rule would cut holes where they overlap).
fn mirror4(d: &str, m: [f32; 6]) -> [String; 2] {
    let t = |a: f32, dd: f32| xf(d, [a * m[0], 0.0, 0.0, dd * m[3], m[4], m[5]]);
    [t(1.0, 1.0) + &t(-1.0, -1.0), t(-1.0, 1.0) + &t(1.0, -1.0)]
}

/// Path data turned `k` times by 360/k degrees around `c`.
fn turns(d: &str, c: Pt, k: usize) -> String {
    let mut s = d.to_string();
    for i in 1..k {
        let a = (360.0 * i as f32 / k as f32).to_radians();
        let (cs, sn) = (a.cos(), a.sin());
        s += &xf(
            d,
            [
                cs,
                sn,
                -sn,
                cs,
                c.0 - cs * c.0 + sn * c.1,
                c.1 - sn * c.0 - cs * c.1,
            ],
        );
    }
    s
}

/// Composition of affine maps: `a` after `b`.
fn mat(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

/// Translation, then rotation by `deg` and uniform scale `k`, as one affine map.
fn place(x: f32, y: f32, deg: f32, k: f32) -> [f32; 6] {
    let (sn, cs) = deg.to_radians().sin_cos();
    [k * cs, k * sn, -k * sn, k * cs, x, y]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{check, render};

    #[test]
    fn backs_are_valid_opaque_and_compact() {
        for id in 0..15u16 {
            let s = svg(id);
            check(NAMES[id as usize], &s, 120_000);
            let pm = render(&s, 64, 100);
            assert!(
                pm.pixels().iter().all(|px| px.alpha() == 255),
                "{} is not opaque",
                NAMES[id as usize]
            );
        }
    }

    #[test]
    fn backs_are_two_way() {
        // 180° symmetry, loosely: the Settebello corners carry four different suits
        for id in 0..15u16 {
            let pm = render(&svg(id), 64, 100);
            let px = pm.pixels();
            let len = px.len();
            let mut diff = 0u64;
            for i in 0..len {
                let (a, b) = (px[i], px[len - 1 - i]);
                diff += (a.red() as i32 - b.red() as i32).unsigned_abs() as u64
                    + (a.green() as i32 - b.green() as i32).unsigned_abs() as u64
                    + (a.blue() as i32 - b.blue() as i32).unsigned_abs() as u64;
            }
            let mean = diff as f32 / (len as f32 * 3.0);
            assert!(
                mean < 6.0,
                "{} is not two-way (mean difference {mean})",
                NAMES[id as usize]
            );
        }
    }
}
