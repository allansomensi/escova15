//! League medallions, viewBox 240×240, transparent background.
//!
//! Seven struck medals named after the deck, lowest to highest: 0 Clubs (dark bronze),
//! 1 Cups (copper), 2 Swords (silver), 3 Coins (gold), 4 Knight (gold, navy enamel, half
//! laurel), 5 King (gold, burgundy enamel, laurel wreath, crown crest), 6 Settebello (gold,
//! emerald enamel, laurel, crest and a radiant star burst behind).
//!
//! Every medal is built the same way: soft cast shadow, a metal rim with a bright bevel line,
//! a beaded ring, a stepped-down field (matte metal or enamel with guilloche), and the tier
//! symbol struck in relief (cast shadow, dark lower edge, bright upper edge, engraved detail).
//!
//! The metal helpers here are shared with `venues.rs` and `frames.rs`.
use crate::kit::{f, poly};
use crate::palette::*;

// ───────────────────────── shared metal kit ─────────────────────────

/// A metal: light, mid and dark tones, an outline shade and a deep shadow shade.
#[derive(Clone, Copy)]
pub(crate) struct Metal {
    pub hi: &'static str,
    pub mid: &'static str,
    pub lo: &'static str,
    pub line: &'static str,
    pub deep: &'static str,
}

pub(crate) const GOLD: Metal = Metal {
    hi: BRASS_HI,
    mid: BRASS,
    lo: BRASS_LO,
    line: BRASS_LINE,
    deep: "#3a2a0e",
};
pub(crate) const SILVER: Metal = Metal {
    hi: SILVER_HI,
    mid: crate::palette::SILVER,
    lo: SILVER_LO,
    line: "#3b3f48",
    deep: "#24272d",
};
pub(crate) const COPPER: Metal = Metal {
    hi: COPPER_HI,
    mid: crate::palette::COPPER,
    lo: COPPER_LO,
    line: "#3c1b08",
    deep: "#2a1205",
};
pub(crate) const BRONZE: Metal = Metal {
    hi: "#d3bd8e",
    mid: "#8f7646",
    lo: "#4a3b1f",
    line: "#2b2111",
    deep: "#1d160b",
};

/// Linear blend of two `#rrggbb` colors (`t` = 0 gives `a`).
pub(crate) fn mix(a: &str, b: &str, t: f32) -> String {
    let p = |s: &str| {
        let v = u32::from_str_radix(&s[1..7], 16).unwrap_or(0);
        [(v >> 16) & 255, (v >> 8) & 255, v & 255]
    };
    let (x, y) = (p(a), p(b));
    let c = |i: usize| {
        (x[i] as f32 * (1.0 - t) + y[i] as f32 * t)
            .round()
            .clamp(0.0, 255.0) as u32
    };
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

fn stops(st: &[(f32, &str)]) -> String {
    st.iter()
        .map(|(o, c)| format!(r#"<stop offset="{}" stop-color="{c}"/>"#, f(*o)))
        .collect()
}

/// Linear gradient in bounding-box units (0..1).
pub(crate) fn lin(id: &str, x1: f32, y1: f32, x2: f32, y2: f32, st: &[(f32, &str)]) -> String {
    format!(
        r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
        f(x1),
        f(y1),
        f(x2),
        f(y2),
        stops(st)
    )
}

/// Linear gradient in user space units.
pub(crate) fn lin_u(id: &str, x1: f32, y1: f32, x2: f32, y2: f32, st: &[(f32, &str)]) -> String {
    format!(
        r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{}</linearGradient>"#,
        f(x1),
        f(y1),
        f(x2),
        f(y2),
        stops(st)
    )
}

/// Radial gradient in bounding-box units, focus at (fx, fy).
pub(crate) fn rad(id: &str, fx: f32, fy: f32, r: f32, st: &[(f32, &str)]) -> String {
    format!(
        r#"<radialGradient id="{id}" cx="{}" cy="{}" fx="{}" fy="{}" r="{}">{}</radialGradient>"#,
        f(fx),
        f(fy),
        f(fx),
        f(fy),
        f(r),
        stops(st)
    )
}

/// Diagonal metal sheen, lit from the top left.
pub(crate) fn metal_grad(id: &str, m: &Metal) -> String {
    lin(
        id,
        0.15,
        0.0,
        0.85,
        1.0,
        &[
            (0.0, m.hi),
            (0.45, m.mid),
            (0.8, m.lo),
            (1.0, &mix(m.lo, m.mid, 0.35)),
        ],
    )
}

/// The same sheen reversed: a surface sloping inwards (bevel of a recess).
pub(crate) fn metal_grad_rev(id: &str, m: &Metal) -> String {
    lin(
        id,
        0.15,
        0.0,
        0.85,
        1.0,
        &[(0.0, m.lo), (0.55, m.mid), (1.0, m.hi)],
    )
}

/// Spherical bead (used for beaded rims, pearls of crowns, berries).
pub(crate) fn bead_grad(id: &str, m: &Metal) -> String {
    rad(
        id,
        0.38,
        0.32,
        0.7,
        &[(0.0, m.hi), (0.55, m.mid), (1.0, m.lo)],
    )
}

/// Soft round cast shadow (no filter): a radial gradient fading out past `r`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn soft_shadow(
    defs: &mut String,
    body: &mut String,
    id: &str,
    cx: f32,
    cy: f32,
    r: f32,
    spread: f32,
    alpha: f32,
) {
    let outer = r + spread;
    defs.push_str(&format!(
        r##"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}"><stop offset="{}" stop-color="#000" stop-opacity="{}"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>"##,
        f(cx),
        f(cy),
        f(outer),
        f((r - spread * 0.4) / outer),
        f(alpha)
    ));
    body.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#{id})"/>"#,
        f(cx),
        f(cy),
        f(outer)
    ));
}

/// `n` beads of radius `br` on a circle of radius `r`, the first at angle `rot`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn beads(
    body: &mut String,
    cx: f32,
    cy: f32,
    r: f32,
    n: usize,
    br: f32,
    fill: &str,
    rot: f32,
) {
    body.push_str(&format!(r#"<g fill="{fill}">"#));
    for i in 0..n {
        let a = (rot + i as f32 * 360.0 / n as f32).to_radians();
        body.push_str(&format!(
            r#"<circle cx="{}" cy="{}" r="{}"/>"#,
            f(cx + r * a.cos()),
            f(cy + r * a.sin()),
            f(br)
        ));
    }
    body.push_str("</g>");
}

/// Circle outline.
pub(crate) fn ring(body: &mut String, cx: f32, cy: f32, r: f32, stroke: &str, w: f32, op: f32) {
    let o = if op < 1.0 {
        format!(r#" opacity="{}""#, f(op))
    } else {
        String::new()
    };
    body.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="{stroke}" stroke-width="{}"{o}/>"#,
        f(cx),
        f(cy),
        f(r),
        f(w)
    ));
}

/// Draws the `<g id>` in defs (paths without fill) as raised metal: cast shadow, dark lower edge,
/// bright upper edge, then the face. `e` scales the relief.
pub(crate) fn emboss(body: &mut String, id: &str, m: &Metal, face: &str, e: f32) {
    body.push_str(&format!(
        r##"<use href="#{id}" fill="#000" fill-opacity=".42" transform="translate({} {})"/><use href="#{id}" fill="{}" transform="translate({} {})"/><use href="#{id}" fill="{}" transform="translate({} {})"/><use href="#{id}" fill="{face}"/>"##,
        f(1.5 * e),
        f(2.4 * e),
        m.line,
        f(0.8 * e),
        f(1.0 * e),
        m.hi,
        f(-0.7 * e),
        f(-0.8 * e)
    ));
}

/// Point on a circle, angle in degrees (SVG orientation: 0 = right, 90 = down).
pub(crate) fn pt(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.cos(), cy + r * a.sin())
}

/// One side of a symmetric outline. The right half is given from the top of the axis down;
/// the left half is mirrored back up. `C` holds two control points and the end point.
pub(crate) enum Seg {
    L(f32, f32),
    C(f32, f32, f32, f32, f32, f32),
}

pub(crate) fn sym_path(start: (f32, f32), segs: &[Seg]) -> String {
    let mut d = format!("M{} {}", f(start.0), f(start.1));
    let mut pts = vec![start];
    for s in segs {
        match *s {
            Seg::L(x, y) => {
                d.push_str(&format!("L{} {}", f(x), f(y)));
                pts.push((x, y));
            }
            Seg::C(a, b, c, e, x, y) => {
                d.push_str(&format!(
                    "C{} {} {} {} {} {}",
                    f(a),
                    f(b),
                    f(c),
                    f(e),
                    f(x),
                    f(y)
                ));
                pts.push((x, y));
            }
        }
    }
    let last = *pts.last().unwrap_or(&start);
    if last.0.abs() > 0.01 {
        d.push_str(&format!("L{} {}", f(-last.0), f(last.1)));
    }
    for (i, s) in segs.iter().enumerate().rev() {
        let p0 = pts[i];
        match *s {
            Seg::L(..) => d.push_str(&format!("L{} {}", f(-p0.0), f(p0.1))),
            Seg::C(a, b, c, e, _, _) => d.push_str(&format!(
                "C{} {} {} {} {} {}",
                f(-c),
                f(e),
                f(-a),
                f(b),
                f(-p0.0),
                f(p0.1)
            )),
        }
    }
    d.push('Z');
    d
}

/// Laurel leaf definition (pointing along +x from its base at the origin, 22 long) and its
/// folded-leaf gradient. `id` names the leaf group, `id`g its gradient.
pub(crate) fn leaf_def(id: &str, m: &Metal) -> String {
    format!(
        r#"{}<g id="{id}"><path d="M0 0C6 -5.2 15 -5.6 22 0C15 5.6 6 5.2 0 0Z" fill="url(#{id}g)" stroke="{}" stroke-width=".8"/><path d="M2.5 0Q11 -.5 19 0" fill="none" stroke="{}" stroke-width=".7" opacity=".75"/></g>"#,
        lin(
            &format!("{id}g"),
            0.0,
            0.0,
            0.0,
            1.0,
            &[
                (0.0, m.hi),
                (0.46, m.mid),
                (0.54, m.lo),
                (1.0, &mix(m.lo, m.mid, 0.4))
            ]
        ),
        m.line,
        m.line
    )
}

/// A laurel branch on the arc of radius `r` around (cx, cy), growing from angle `a0` to `a1`
/// (degrees), with `n` leaf pairs of base scale `s`. Uses the leaf `leaf` and the bead fill
/// `berry` (pass "" for none).
#[allow(clippy::too_many_arguments)]
pub(crate) fn laurel(
    body: &mut String,
    cx: f32,
    cy: f32,
    r: f32,
    a0: f32,
    a1: f32,
    n: usize,
    s: f32,
    leaf: &str,
    berry: &str,
    m: &Metal,
) {
    let dir = if a1 > a0 { 1.0 } else { -1.0 };
    // stem
    let (x0, y0) = pt(cx, cy, r, a0);
    let (x1, y1) = pt(cx, cy, r, a1);
    let large = if (a1 - a0).abs() > 180.0 { 1 } else { 0 };
    let sweep = if dir > 0.0 { 1 } else { 0 };
    body.push_str(&format!(
        r#"<path d="M{} {}A{} {} 0 {large} {sweep} {} {}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
        f(x0),
        f(y0),
        f(r),
        f(r),
        f(x1),
        f(y1),
        m.line,
        f(2.6 * s)
    ));
    body.push_str(&format!(
        r#"<path d="M{} {}A{} {} 0 {large} {sweep} {} {}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/>"#,
        f(x0),
        f(y0),
        f(r),
        f(r),
        f(x1),
        f(y1),
        m.mid,
        f(1.2 * s)
    ));
    let mut berries = String::new();
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let sc = s * (1.0 - 0.38 * t);
        for (k, side) in [(0.0f32, 1.0f32), (0.45, -1.0)] {
            let a = a0 + (a1 - a0) * (t + k / n as f32 * 0.9).min(0.97);
            let (px, py) = pt(cx, cy, r, a);
            // tangent (direction of growth) in degrees, then tilt outwards or inwards
            let tan = a + 90.0 * dir;
            let rot = tan - side * dir * 33.0;
            body.push_str(&format!(
                r##"<use href="#{leaf}" transform="translate({} {}) rotate({}) scale({})"/>"##,
                f(px),
                f(py),
                f(rot),
                f(sc)
            ));
        }
        if !berry.is_empty() && i % 3 == 1 {
            let a = a0 + (a1 - a0) * (t + 0.25 / n as f32);
            let (bx, by) = pt(cx, cy, r - 7.0 * s, a);
            berries.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                f(bx),
                f(by),
                f(2.6 * s)
            ));
        }
    }
    // terminal leaf
    let (px, py) = pt(cx, cy, r, a1);
    body.push_str(&format!(
        r##"<use href="#{leaf}" transform="translate({} {}) rotate({}) scale({})"/>"##,
        f(px),
        f(py),
        f(a1 + 90.0 * dir),
        f(s * 0.62)
    ));
    if !berries.is_empty() {
        body.push_str(&format!(
            r#"<g fill="{berry}" stroke="{}" stroke-width=".6">{berries}</g>"#,
            m.line
        ));
    }
}

/// A small ribbon bow tying the two laurel branches, centered at (x, y).
pub(crate) fn bow(body: &mut String, x: f32, y: f32, s: f32, color: &str, m: &Metal) {
    let hi = mix(color, "#ffffff", 0.3);
    let lo = mix(color, "#000000", 0.45);
    body.push_str(&format!(
        r#"<g transform="translate({} {}) scale({})" stroke="{}" stroke-width=".9" stroke-linejoin="round"><path d="M-2 2L-12 17L-8 15.5L-6.5 19.5L2 4ZM2 2L12 17L8 15.5L6.5 19.5L-2 4Z" fill="{lo}"/><path d="M0 0C-5 -8 -17 -9 -17 -1C-17 6 -6 5 0 0ZM0 0C5 -8 17 -9 17 -1C17 6 6 5 0 0Z" fill="{color}"/><path d="M-3 -1.5C-7 -5.5 -13 -6 -14 -2M3 -1.5C7 -5.5 13 -6 14 -2" fill="none" stroke="{hi}" stroke-width="1.2" stroke-linecap="round"/><ellipse cx="0" cy=".5" rx="3.6" ry="4.2" fill="{color}"/><path d="M-1.5 -2Q0 -3 1.5 -2" fill="none" stroke="{hi}"/></g>"#,
        f(x),
        f(y),
        f(s),
        m.line
    ));
}

/// Point on a cubic Bézier.
pub(crate) fn cubic(p: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0,
        a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1,
    )
}

/// Arched royal crown, gold parts only (local coordinates, about 90 wide, from y -55 to 34):
/// band, two side arches dipping to the orb, the front arch, two trefoils, orb and cross.
pub(crate) fn crown_paths() -> String {
    let band = "M-42 8Q0 20 42 8L42 28Q0 40 -42 28Z";
    let arch = "M-42 9C-46 -14 -34 -36 -18 -39C-10 -40.5 -4 -37 0 -31L0 -24C-4 -30 -10 -32.5 -17 -31.5C-30 -29 -37 -12 -34 9Z";
    let arch_r = "M42 9C46 -14 34 -36 18 -39C10 -40.5 4 -37 0 -31L0 -24C4 -30 10 -32.5 17 -31.5C30 -29 37 -12 34 9Z";
    let front = "M-4.5 12L-3 -27H3L4.5 12Z";
    let cross = "M-2 -41V-45H-6V-49H-2V-53H2V-49H6V-45H2V-41Z";
    let mut s = format!(
        r#"<path d="{band}"/><path d="{arch}"/><path d="{arch_r}"/><path d="{front}"/><circle cx="0" cy="-35" r="6.5"/><path d="{cross}"/>"#
    );
    for x in [-21.0f32, 21.0] {
        s.push_str(&format!(
            r#"<path d="M{} 10L{} -1L{} 10Z"/><circle cx="{}" cy="-2.5" r="3"/>"#,
            f(x - 4.5),
            f(x),
            f(x + 4.5),
            f(x)
        ));
    }
    s
}

/// The velvet cap under the arches of the crown.
pub(crate) fn crown_velvet(color: &str, line: &str) -> String {
    format!(
        r#"<path d="M-37 9C-40 -12 -30 -31 -17 -33C-10 -34 -4 -31 0 -27C4 -31 10 -34 17 -33C30 -31 40 -12 37 9Q0 19 -37 9Z" fill="{color}" stroke="{line}" stroke-width="1"/><path d="M-30 4C-32 -12 -25 -24 -15 -27M30 4C32 -12 25 -24 15 -27" fill="none" stroke="{}" stroke-width="2.4" stroke-linecap="round" opacity=".3"/>"#,
        mix(color, "#ffffff", 0.4)
    )
}

/// Engraved detail of the crown: pearls on the arches, band lines and set stones in `stone`.
pub(crate) fn crown_detail(m: &Metal, stone: &str, pearl: &str) -> String {
    let mut s = format!(
        r#"<path d="M-41 11Q0 23 41 11" fill="none" stroke="{}" stroke-width="1.1" opacity=".75"/><path d="M-41 26Q0 38 41 26" fill="none" stroke="{}" stroke-width="1.2" opacity=".8"/><path d="M-6.5 -35H6.5M0 -41.5V-28.5" fill="none" stroke="{}" stroke-width="1" opacity=".7"/>"#,
        m.line, m.hi, m.line
    );
    s.push_str(&format!(r#"<g fill="{pearl}">"#));
    let c = [(-38.0, 7.0), (-41.5, -13.0), (-32.0, -32.5), (-17.5, -35.2)];
    for i in 0..7 {
        let (x, y) = cubic(c, 0.07 + i as f32 * 0.155);
        s.push_str(&format!(
            r#"<circle cx="{}" cy="{}" r="2"/><circle cx="{}" cy="{}" r="2"/>"#,
            f(x),
            f(y),
            f(-x),
            f(y)
        ));
    }
    for y in [-19.0, -11.0, -3.0, 5.0] {
        s.push_str(&format!(r#"<circle cx="0" cy="{y}" r="2"/>"#));
    }
    s.push_str(r#"<circle cx="-33" cy="18.5" r="2.4"/><circle cx="33" cy="18.5" r="2.4"/><circle cx="-11" cy="21.5" r="2.4"/><circle cx="11" cy="21.5" r="2.4"/></g>"#);
    s.push_str(&format!(
        r#"<g fill="{stone}" stroke="{}" stroke-width="1.1"><ellipse cx="0" cy="23" rx="6.5" ry="4.8"/><path d="M-22 16.5L-17.5 21L-22 25.5L-26.5 21Z"/><path d="M22 16.5L26.5 21L22 25.5L17.5 21Z"/></g><path d="M-3 20.5Q0 19 3 20.5" fill="none" stroke="{}" stroke-width="1.2" opacity=".7"/>"#,
        m.line,
        mix(stone, "#ffffff", 0.6)
    ));
    s
}

/// Folded-petal gradients: `id` is lit on its left half, `id`r on its right half.
pub(crate) fn fold_grads(id: &str, m: &Metal) -> String {
    let dark = mix(m.lo, m.mid, 0.5);
    format!(
        "{}{}",
        lin(
            id,
            0.0,
            0.0,
            1.0,
            0.0,
            &[(0.0, m.hi), (0.5, m.mid), (0.52, m.lo), (1.0, &dark)]
        ),
        lin(
            &format!("{id}r"),
            1.0,
            0.0,
            0.0,
            0.0,
            &[(0.0, m.hi), (0.5, m.mid), (0.52, m.lo), (1.0, &dark)]
        )
    )
}

/// The oro of the Spanish deck: a rosette of eight petals with eight small ones between,
/// around the origin. Each petal is a folded ridge: the half facing the light (top left) takes
/// `lit_l` when it is the left half of the petal, `lit_r` when it is the right half.
pub(crate) fn rosette(
    big: f32,
    small: f32,
    lit_l: &str,
    lit_r: &str,
    line: &str,
    w: f32,
) -> String {
    let petal = |len: f32| {
        let k = len / 32.0;
        format!(
            "M0 0C{} {} {} {} 0 {}C{} {} {} {} 0 0Z",
            f(8.0 * k),
            f(-8.0 * k),
            f(7.5 * k),
            f(-23.0 * k),
            f(-len),
            f(-7.5 * k),
            f(-23.0 * k),
            f(-8.0 * k),
            f(-8.0 * k)
        )
    };
    let (pb, ps) = (petal(big), petal(small));
    let mut s = format!(
        r#"<g stroke="{line}" stroke-width="{}" stroke-linejoin="round">"#,
        f(w)
    );
    let fill = |r: f32| {
        if (r - 45.0).to_radians().cos() >= 0.0 {
            lit_l
        } else {
            lit_r
        }
    };
    for i in 0..8 {
        let r = 22.5 + i as f32 * 45.0;
        s.push_str(&format!(
            r#"<path d="{ps}" fill="{}" transform="rotate({})"/>"#,
            fill(r),
            f(r)
        ));
    }
    for i in 0..8 {
        let r = i as f32 * 45.0;
        s.push_str(&format!(
            r#"<path d="{pb}" fill="{}" transform="rotate({})"/>"#,
            fill(r),
            f(r)
        ));
    }
    s.push_str("</g>");
    s
}

// ───────────────────────── symbols (local coordinates about ±60) ─────────────────────────

/// Knotted wooden club (basto): a gently tapering staff with lopped branch stubs.
pub(crate) fn club(m: &Metal) -> (String, String) {
    // half width of the staff at height y (wider at the head)
    let xr = |y: f32| 16.5 - (y + 55.0) * (7.0 / 111.0);
    let mut faces = Vec::new();
    let mut stub = |side: f32, y0: f32, up: bool| -> String {
        let b1 = (side * xr(y0 - 4.0), y0 - 4.0);
        let t1 = (side * (xr(y0) + 8.0), y0 - 13.0);
        let t2 = (side * (xr(y0) + 12.5), y0 - 6.5);
        let c = (side * (xr(y0 + 2.0) + 2.5), y0 + 1.5);
        let b2 = (side * xr(y0 + 7.0), y0 + 7.0);
        faces.push((
            (t1.0 + t2.0) / 2.0,
            (t1.1 + t2.1) / 2.0,
            (t2.1 - t1.1).atan2(t2.0 - t1.0).to_degrees(),
        ));
        let p = |q: (f32, f32)| format!("{} {}", f(q.0), f(q.1));
        if up {
            format!("L{}Q{} {}L{}L{}", p(b2), p(c), p(t2), p(t1), p(b1))
        } else {
            format!("L{}L{}L{}Q{} {}", p(b1), p(t1), p(t2), p(c), p(b2))
        }
    };
    let mut d = String::from("M0 -71C10 -71 16.5 -65 16.5 -55");
    for y in [-38.0, 12.0] {
        d.push_str(&stub(1.0, y, false));
    }
    d.push_str(&format!(
        "L{} 56C9.5 64 5 67 0 67C-5 67 -9.5 64 {} 56",
        f(xr(56.0)),
        f(-xr(56.0))
    ));
    for y in [36.0, -14.0, -56.0] {
        d.push_str(&stub(-1.0, y, true));
    }
    d.push_str("L-16.5 -55C-16.5 -65 -10 -71 0 -71Z");
    let out = format!(r#"<path d="{d}"/>"#);
    let mut det = String::new();
    for (x, y, a) in faces {
        let tr = format!(r#" transform="rotate({} {} {})""#, f(a), f(x), f(y));
        det.push_str(&format!(
            r#"<ellipse cx="{}" cy="{}" rx="3.9" ry="1.9"{tr} fill="{}" stroke="{}" stroke-width="1"/><ellipse cx="{}" cy="{}" rx="1.8" ry=".8"{tr} fill="none" stroke="{}" stroke-width=".7"/>"#,
            f(x),
            f(y),
            m.hi,
            m.line,
            f(x),
            f(y),
            m.lo
        ));
    }
    // grain flowing around the knots, knot eyes and a polished edge on the lit side
    det.push_str(&format!(
        r#"<path d="M-4 -64C-7 -36 -3 -4 -3 30C-3 44 -2 54 -2 62M6 -66C8 -40 5 -8 4 20C3.5 36 3 48 3.5 60M9 -46C12 -44 15 -46 18 -49M-6 -20C-9 -20 -12 -22 -14 -25M7 6C10 8 12 7 15 4M-6 30C-8 30 -10 28 -11 26" fill="none" stroke="{}" stroke-width="1.3" stroke-linecap="round" opacity=".6"/><path d="M-11.5 -58C-11.5 -30 -9.5 0 -7 30C-6.5 44 -6.5 52 -6.5 58" fill="none" stroke="{}" stroke-width="1.6" stroke-linecap="round" opacity=".7"/><g fill="none" stroke="{}" stroke-width="1.1" opacity=".85"><ellipse cx="1.5" cy="-28" rx="2" ry="3.8"/><ellipse cx="-1" cy="44" rx="1.6" ry="3"/></g><path d="M-8.5 58Q0 62 8.5 58" fill="none" stroke="{}" stroke-width="1.2" opacity=".7"/>"#,
        m.line, m.hi, m.line, m.line
    ));
    (out, det)
}

/// Chalice (copa).
pub(crate) fn chalice(m: &Metal) -> (String, String) {
    let bowl = sym_path(
        (0.0, -56.0),
        &[
            Seg::L(34.0, -56.0),
            Seg::C(35.0, -30.0, 26.0, -10.0, 9.0, -5.0),
            Seg::L(5.0, 0.0),
            Seg::C(13.0, 1.0, 14.0, 13.0, 5.0, 14.0),
            Seg::C(4.0, 22.0, 4.0, 30.0, 5.0, 34.0),
            Seg::C(9.0, 42.0, 26.0, 44.0, 32.0, 50.0),
            Seg::L(32.0, 57.0),
            Seg::L(0.0, 57.0),
        ],
    );
    let out = format!(r#"<path d="{bowl}"/>"#);
    let det = format!(
        r#"<ellipse cx="0" cy="-55" rx="32" ry="5.5" fill="{}" stroke="{}" stroke-width="1"/><path d="M-32 -54Q0 -46 32 -54" fill="none" stroke="{}" stroke-width="1.4" opacity=".9"/><path d="M-33 -42Q0 -34 33 -42M-31 -34Q0 -26 31 -34M-6 -4Q0 -2.5 6 -4M-11 7Q0 9 11 7M-5 34Q0 35.5 5 34M-31 50Q0 54 31 50" fill="none" stroke="{}" stroke-width="1.2" opacity=".75"/><path d="M-18 -30Q-17 -14 -6 -6M-6 -31Q-6 -16 -2 -5M6 -31Q6 -16 2 -5M18 -30Q17 -14 6 -6" fill="none" stroke="{}" stroke-width="1.1" opacity=".55"/><path d="M-27 -40Q-27 -20 -12 -9M-9 3Q-11 8 -9 12M-26 47Q-14 41 -6 37" fill="none" stroke="{}" stroke-width="1.6" stroke-linecap="round" opacity=".7"/>"#,
        m.lo, m.line, m.hi, m.line, m.line, m.hi
    );
    (out, det)
}

/// Straight sword (espada), point up.
pub(crate) fn sword(m: &Metal) -> (String, String) {
    let blade = sym_path(
        (0.0, -82.0),
        &[Seg::L(12.0, -62.0), Seg::L(12.0, 12.0), Seg::L(0.0, 12.0)],
    );
    let guard = "M-33 10Q-41 6 -43 13.5Q-44 22.5 -35 22.5Q-17 19.5 0 22.5Q17 19.5 35 22.5Q44 22.5 43 13.5Q41 6 33 10Q16 13.5 0 10Q-16 13.5 -33 10Z";
    let grip = sym_path(
        (0.0, 21.0),
        &[
            Seg::L(7.0, 21.0),
            Seg::C(6.0, 30.0, 6.0, 36.0, 7.5, 44.0),
            Seg::L(0.0, 44.0),
        ],
    );
    let out = format!(
        r#"<path d="{blade}"/><path d="{guard}"/><path d="{grip}"/><circle cx="0" cy="16" r="7.5"/><ellipse cx="0" cy="51" rx="10.5" ry="9"/><circle cx="0" cy="62.5" r="4"/>"#
    );
    let det = format!(
        r#"<path d="M0 -70V9" stroke="{}" stroke-width="3"/><path d="M-2.6 -68V9" stroke="{}" stroke-width="1.4" opacity=".9"/><path d="M-8 9V-60L0 -74M8 9V-60L0 -74" fill="none" stroke="{}" stroke-width="1" opacity=".55"/><path d="M-6 24L6 27.5M-6 29.5L6 33M-6 35L6 38.5M-6.5 40.5L6.5 44" stroke="{}" stroke-width="1.5" opacity=".8"/><circle cx="0" cy="16" r="3.6" fill="{}" stroke="{}" stroke-width=".9"/><path d="M-33 16Q-18 14 -9 16M9 16Q18 14 33 16" fill="none" stroke="{}" stroke-width="1.1" opacity=".7"/><path d="M-6 46.5Q0 43 6 46.5" fill="none" stroke="{}" stroke-width="1.4" opacity=".8"/><path d="M-36 11Q-40 12 -40 17" fill="none" stroke="{}" stroke-width="1.2" opacity=".8"/>"#,
        m.line, m.hi, m.hi, m.line, m.lo, m.line, m.line, m.hi, m.hi
    );
    (out, det)
}

/// The oro coin with its rosette.
fn oro(m: &Metal, petal: &str) -> (String, String) {
    let out = r#"<circle r="54"/>"#.to_string();
    let mut det = format!(
        r#"<circle r="45" fill="{}" stroke="{}" stroke-width="1.2"/><circle r="46.5" fill="none" stroke="{}" stroke-width="1" opacity=".55"/><circle r="51.5" fill="none" stroke="{}" stroke-width="1" opacity=".8"/>"#,
        mix(m.lo, m.mid, 0.3),
        m.line,
        m.line,
        m.hi
    );
    let mut dots = String::new();
    for i in 0..36 {
        let (x, y) = pt(0.0, 0.0, 49.0, i as f32 * 10.0);
        dots.push_str(&format!(r#"<circle cx="{}" cy="{}" r="1.3"/>"#, f(x), f(y)));
    }
    det.push_str(&format!(r#"<g fill="{}">{dots}</g>"#, m.line));
    // shadow of the rosette, then the rosette
    det.push_str(&format!(
        r#"<g transform="translate(1.4 2)" opacity=".45">{}</g>"#,
        rosette(38.0, 24.0, "#000", "#000", "none", 0.0)
    ));
    det.push_str(&rosette(
        38.0,
        24.0,
        petal,
        &format!("{}r)", petal.trim_end_matches(')')),
        m.line,
        1.1,
    ));
    det.push_str(&format!(
        r#"<circle r="9" fill="url(#bd)" stroke="{}" stroke-width="1.2"/><circle r="3.2" fill="{}"/>"#,
        m.line, m.line
    ));
    (out, det)
}

/// Horse head in profile (chess knight), facing left, with a scalloped mane.
fn horse(m: &Metal) -> (String, String) {
    let bez = |t: f32| {
        let (p0, p1, p2, p3) = (
            (10.0f32, -50.0f32),
            (32.0f32, -44.0f32),
            (47.0f32, -12.0f32),
            (42.0f32, 24.0f32),
        );
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (
            a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
            a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
        )
    };
    let n = 7;
    let mut d = String::from("M1 -66C5 -60 8 -55 10 -50");
    let mut grooves = String::new();
    let mut inner = String::new();
    for i in 0..n {
        let a = bez(i as f32 / n as f32);
        let b = bez((i + 1) as f32 / n as f32);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (dy / l, -dx / l);
        let c = ((a.0 + b.0) / 2.0 + nx * 5.5, (a.1 + b.1) / 2.0 + ny * 5.5);
        d.push_str(&format!("Q{} {} {} {}", f(c.0), f(c.1), f(b.0), f(b.1)));
        if i + 1 < n {
            grooves.push_str(&format!(
                "M{} {}L{} {}",
                f(b.0 - nx * 0.5),
                f(b.1 - ny * 0.5),
                f(b.0 - nx * 9.0 + 1.0),
                f(b.1 - ny * 9.0 + 3.0)
            ));
        }
        let o = ((a.0 + b.0) / 2.0 - nx * 11.0, (a.1 + b.1) / 2.0 - ny * 11.0);
        inner.push_str(&format!(
            "{}{} {}",
            if i == 0 { 'M' } else { 'L' },
            f(o.0),
            f(o.1)
        ));
    }
    d.push_str("C40 36 41 47 45 58L-18 58C-15 44 -9 32 -5 23C-2 16 -5 10 -13 8C-21 7 -29 9 -35 8L-38 4.5L-44 5C-50 3 -52 -5 -47 -10C-38 -20 -22 -34 -10 -44C-6 -50 -3 -58 1 -66Z");
    let out = format!(r#"<path d="{d}"/>"#);
    let det = format!(
        r#"<path d="M-19 -27.5Q-14 -31 -9.5 -28Q-14 -25 -19 -27.5Z" fill="{l}"/><path d="M-45 -5.5Q-42 -9.5 -38.5 -7" fill="none" stroke="{l}" stroke-width="1.7" stroke-linecap="round"/><path d="M-3 -20C9 -12 9 3 -5 8" fill="none" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="M3 -59L8 -51" stroke="{l}" stroke-width="1.5" stroke-linecap="round"/><path d="{grooves}" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="{inner}C28 34 29 46 31 57" fill="none" stroke="{l}" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" opacity=".65"/><path d="M-46 -11C-37 -20 -22 -33 -9 -43C-5 -49 -2 -56 0 -61" fill="none" stroke="{h}" stroke-width="1.6" stroke-linecap="round" opacity=".75"/><path d="M-16 57C-13 44 -7 32 -3 24" fill="none" stroke="{h}" stroke-width="1.4" stroke-linecap="round" opacity=".7"/><path d="M-17.5 52H44" stroke="{l}" stroke-width="1.2" opacity=".7"/>"#,
        l = m.line,
        h = m.hi
    );
    (out, det)
}

/// The seven of coins: a Didone "7" and a small oro.
fn seven(m: &Metal) -> (String, String) {
    let seven = "M-30 -56H36V-47C18 -24 5 6 2 44Q1.5 52 -3 54Q-10 57 -17 54Q-21 52 -20 46C-16 12 0 -16 18 -40H-14Q-22 -40 -25 -31L-27 -24H-33Z";
    let out = format!(r#"<path d="{seven}"/><circle cx="27" cy="30" r="19"/>"#);
    let mut det = format!(
        r#"<path d="M-28 -53.5H33.5M-24 -38Q-22 -42 -15 -42.5H14" fill="none" stroke="{}" stroke-width="1.3" opacity=".85"/><path d="M-17 50C-14 16 2 -16 21 -42" fill="none" stroke="{}" stroke-width="1.6" stroke-linecap="round" opacity=".7"/><path d="M33 -45C16 -22 6 6 3.5 40" fill="none" stroke="{}" stroke-width="1.3" opacity=".6"/>"#,
        m.hi, m.hi, m.line
    );
    det.push_str(&format!(
        r#"<circle cx="27" cy="30" r="15" fill="{}" stroke="{}" stroke-width="1"/><circle cx="27" cy="30" r="17.5" fill="none" stroke="{}" stroke-width=".9" opacity=".8"/><g transform="translate(27 30)">{}<circle r="3.4" fill="url(#bd)" stroke="{}" stroke-width=".8"/></g>"#,
        mix(m.mid, m.lo, 0.3),
        m.line,
        m.hi,
        rosette(12.5, 8.0, "url(#pt)", "url(#ptr)", m.line, 0.7),
        m.line
    ));
    (out, det)
}

// ───────────────────────── medal ─────────────────────────

pub fn svg(tier: u8) -> String {
    let t = tier.min(6);
    let (m, enamel): (Metal, Option<&str>) = match t {
        0 => (BRONZE, None),
        1 => (COPPER, None),
        2 => (SILVER, None),
        3 => (GOLD, None),
        4 => (GOLD, Some(NAVY)),
        5 => (GOLD, Some(BURGUNDY)),
        _ => (GOLD, Some(EMERALD)),
    };
    let (cx, cy, r) = match t {
        0..=3 => (120.0, 120.0, 100.0),
        4 => (120.0, 114.0, 88.0),
        _ => (120.0, 124.0, 82.0),
    };
    let k = r / 100.0;
    let mut d = String::new();
    let mut b = String::new();

    d.push_str(&metal_grad("rim", &m));
    d.push_str(&metal_grad_rev("stp", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&fold_grads("pt", &m));
    d.push_str(&lin_u(
        "fc",
        -45.0,
        -62.0,
        40.0,
        62.0,
        &[(0.0, m.hi), (0.5, m.mid), (1.0, &mix(m.mid, m.lo, 0.65))],
    ));

    // radiant star burst (Settebello)
    if t == 6 {
        d.push_str(&format!(
            r#"<radialGradient id="ry" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="112">{}</radialGradient>"#,
            f(cx),
            f(cy),
            stops(&[(0.6, m.mid), (1.0, m.hi)])
        ));
        let (mut lit, mut dark) = (String::new(), String::new());
        let n = 21;
        for i in 0..n {
            let a = 195.0 + i as f32 * 7.5;
            let len = if i % 2 == 0 { 116.0 } else { 101.0 };
            let half = if i % 2 == 0 { 3.0 } else { 2.3 };
            let tip = pt(cx, cy, len, a);
            let mid = pt(cx, cy, 70.0, a);
            let l = pt(cx, cy, 70.0, a - half);
            let rr = pt(cx, cy, 70.0, a + half);
            lit.push_str(&poly(&[l, tip, mid]));
            dark.push_str(&poly(&[mid, tip, rr]));
        }
        b.push_str(&format!(
            r#"<path d="{lit}" fill="url(#ry)" stroke="{}" stroke-width=".5" stroke-linejoin="round"/><path d="{dark}" fill="{}" stroke="{}" stroke-width=".5" stroke-linejoin="round"/>"#,
            m.line,
            m.lo,
            m.line
        ));
    }

    // laurel behind the medal
    if t >= 4 {
        d.push_str(&leaf_def("lf", &m));
        let lr = r + 13.0;
        let s = 1.22;
        if t == 4 {
            laurel(&mut b, cx, cy, lr, 97.0, 196.0, 11, s, "lf", "url(#bd)", &m);
            laurel(&mut b, cx, cy, lr, 83.0, -16.0, 11, s, "lf", "url(#bd)", &m);
        } else if t == 6 {
            laurel(&mut b, cx, cy, lr, 97.0, 212.0, 13, s, "lf", "url(#bd)", &m);
            laurel(&mut b, cx, cy, lr, 83.0, -32.0, 13, s, "lf", "url(#bd)", &m);
        } else {
            laurel(&mut b, cx, cy, lr, 97.0, 240.0, 15, s, "lf", "url(#bd)", &m);
            laurel(&mut b, cx, cy, lr, 83.0, -60.0, 15, s, "lf", "url(#bd)", &m);
        }
        let ribbon = match t {
            4 => NAVY,
            5 => BURGUNDY,
            _ => EMERALD,
        };
        bow(
            &mut b,
            cx,
            cy + lr + 1.0,
            1.15,
            &mix(ribbon, "#ffffff", 0.12),
            &m,
        );
    }

    soft_shadow(&mut d, &mut b, "sh", cx, cy + 3.0, r, 9.0, 0.55);

    // rim
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#rim)" stroke="{}" stroke-width="1.6"/>"#,
        f(cx),
        f(cy),
        f(r),
        m.line
    ));
    ring(&mut b, cx, cy, r - 1.8, m.hi, 1.0, 0.7);
    // groove holding the beads
    ring(&mut b, cx, cy, r - 8.0 * k, m.line, 8.6 * k, 0.35);
    let nb = if t >= 4 { 56 } else { 64 };
    beads(&mut b, cx, cy, r - 8.0 * k, nb, 3.1 * k, "url(#bd)", 0.0);
    // inner step down to the field
    let rf = r - 16.0 * k;
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"#,
        f(cx),
        f(cy),
        f(rf),
        m.line
    ));
    let rfi = rf - 3.2 * k;
    match enamel {
        Some(e) => {
            d.push_str(&rad(
                "en",
                0.42,
                0.36,
                0.75,
                &[
                    (0.0, &mix(e, "#ffffff", 0.16)),
                    (0.6, e),
                    (1.0, &mix(e, "#000000", 0.45)),
                ],
            ));
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="url(#en)" stroke="{}" stroke-width="1"/>"#,
                f(cx),
                f(cy),
                f(rfi),
                m.line
            ));
            // guilloche rosette engraved under the enamel
            let gl = mix(e, "#ffffff", 0.45);
            b.push_str(&format!(
                r#"<g fill="none" stroke="{gl}" stroke-width=".6" opacity=".35">"#
            ));
            let (gr, go) = (rfi * 0.52, rfi * 0.42);
            for i in 0..30 {
                let (x, y) = pt(cx, cy, go, i as f32 * 12.0);
                b.push_str(&format!(
                    r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                    f(x),
                    f(y),
                    f(gr)
                ));
            }
            b.push_str("</g>");
            // a thin inner shadow along the top edge of the enamel (it sits below the rim)
            b.push_str(&format!(
                r##"<path d="M{} {}A{} {} 0 0 1 {} {}" fill="none" stroke="#000" stroke-width="{}" opacity=".35"/>"##,
                f(cx - rfi + 1.5),
                f(cy - 3.0),
                f(rfi - 1.5),
                f(rfi - 1.5),
                f(cx + rfi - 1.5),
                f(cy - 3.0),
                f(2.5 * k)
            ));
        }
        None => {
            d.push_str(&lin(
                "fld",
                0.2,
                0.0,
                0.8,
                1.0,
                &[
                    (0.0, &mix(m.lo, m.deep, 0.35)),
                    (0.6, m.lo),
                    (1.0, &mix(m.lo, m.mid, 0.45)),
                ],
            ));
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="url(#fld)" stroke="{}" stroke-width="1"/>"#,
                f(cx),
                f(cy),
                f(rfi),
                m.line
            ));
            if t == 3 {
                // satin sunburst
                let mut p = String::new();
                for i in 0..96 {
                    let a = i as f32 * 3.75;
                    let (x0, y0) = pt(cx, cy, 10.0, a);
                    let (x1, y1) = pt(cx, cy, rfi - 1.0, a);
                    p.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
                }
                b.push_str(&format!(
                    r#"<path d="{p}" stroke="{}" stroke-width=".7" opacity=".35"/>"#,
                    m.mid
                ));
            } else {
                // engine-turned concentric lines
                let step = if t == 2 { 2.6 } else { 3.4 };
                let mut rr = 8.0;
                b.push_str(&format!(
                    r#"<g fill="none" stroke="{}" stroke-width=".55" opacity=".3">"#,
                    m.mid
                ));
                while rr < rfi - 1.0 {
                    b.push_str(&format!(
                        r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                        f(cx),
                        f(cy),
                        f(rr)
                    ));
                    rr += step;
                }
                b.push_str("</g>");
            }
            // shade under the top of the rim
            b.push_str(&format!(
                r##"<path d="M{} {}A{} {} 0 0 1 {} {}" fill="none" stroke="#000" stroke-width="{}" opacity=".3"/>"##,
                f(cx - rfi + 1.5),
                f(cy - 3.0),
                f(rfi - 1.5),
                f(rfi - 1.5),
                f(cx + rfi - 1.5),
                f(cy - 3.0),
                f(2.5 * k)
            ));
        }
    }

    // the symbol in relief
    let (paths, det) = match t {
        0 => club(&m),
        1 => chalice(&m),
        2 => sword(&m),
        3 => oro(&m, "url(#pt)"),
        4 => horse(&m),
        5 => (
            crown_paths(),
            crown_detail(&m, &mix(BURGUNDY, "#c0303e", 0.55), "url(#bd)"),
        ),
        _ => seven(&m),
    };
    let (sx, sy, ss, rot) = match t {
        0 => (cx, cy + 1.0, 1.08 * k, 36.0),
        1 => (cx, cy + 2.0, 1.1 * k, 0.0),
        2 => (cx + 2.0, cy + 3.0, 1.0 * k, 40.0),
        3 => (cx, cy, 1.18 * k, 0.0),
        4 => (cx + 2.0, cy, 1.0, 0.0),
        5 => (cx, cy + 10.0, 1.02, 0.0),
        _ => (cx - 2.0, cy + 1.0, 1.0, 0.0),
    };
    let tr = format!(
        "translate({} {}) rotate({}) scale({})",
        f(sx),
        f(sy),
        f(rot),
        f(ss)
    );
    d.push_str(&format!(r#"<g id="sy" transform="{tr}">{paths}</g>"#));
    if t == 5 {
        b.push_str(&format!(
            r#"<g transform="{tr}">{}</g>"#,
            crown_velvet("#4e0c19", m.line)
        ));
    }
    emboss(&mut b, "sy", &m, "url(#fc)", 1.0);
    b.push_str(&format!(r#"<g transform="{tr}">{det}</g>"#));

    // crest: a small crown sitting on the rim
    if t >= 5 {
        let (ccx, ccy) = (cx, cy - r - 4.0);
        let ct = format!("translate({} {}) scale(.46)", f(ccx), f(ccy));
        d.push_str(&format!(
            r#"<g id="cr" transform="{ct}">{}</g>"#,
            crown_paths()
        ));
        let (stone, velvet) = if t == 5 {
            (mix(BURGUNDY, "#c0303e", 0.55), "#4e0c19")
        } else {
            (mix(EMERALD, "#3a9a74", 0.45), "#0c3326")
        };
        b.push_str(&format!(
            r#"<g transform="{ct}">{}</g>"#,
            crown_velvet(velvet, m.line)
        ));
        emboss(&mut b, "cr", &m, "url(#rim)", 0.6);
        b.push_str(&format!(
            r#"<g transform="{ct}">{}</g>"#,
            crown_detail(&m, &stone, "url(#bd)")
        ));
    }

    crate::doc(240, 240, &format!("<defs>{d}</defs>{b}"))
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn every_league_is_a_clean_medal() {
        for t in 0..crate::LEAGUE_COUNT {
            let s = super::svg(t);
            check(&format!("league {t}"), &s, 40_000);
            let pm = render(&s, 120, 120);
            assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0, "league {t} corner");
            assert_eq!(pm.pixel(119, 119).unwrap().alpha(), 0, "league {t} corner");
            assert_eq!(pm.pixel(60, 62).unwrap().alpha(), 255, "league {t} center");
        }
    }
}
