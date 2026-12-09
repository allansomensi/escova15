//! Player avatars, viewBox 200×200: one object from the card room per portrait.
//!
//! Every avatar is a full disc of radius 100 around (100, 100) with transparent corners: an
//! enamel field in a color of its own (a quiet sunray, rosette, engine-turned, damask or linen
//! texture, lighter behind the object and darker towards the edge), a fine brass hairline at
//! radius 75, and one object drawn in its real materials (ivory paper, glass, wood, brass,
//! velvet, enamel) inside radius 64, lit from the top left with a soft cast shadow. The game
//! draws an avatar frame (radius 78 to 97) on top.
//!
//! 0 Broom, 1 Fan of Cards, 2 Settebello, 3 Gold Coin, 4 Cup, 5 Sword, 6 Club, 7 Crown,
//! 8 Knight, 9 Plumed Cap, 10 Score Pad, 11 Pocket Watch, 12 Wine Glass, 13 Card-Room Lamp,
//! 14 Card Case, 15 Candlestick.
use crate::kit::{f, poly};
use crate::leagues::{
    GOLD, Metal, Seg, bead_grad, beads, club, crown_detail, crown_paths, crown_velvet, cubic,
    fold_grads, lin, lin_u, metal_grad, metal_grad_rev, mix, pt, rad, ring, rosette, sym_path,
};
use crate::palette::*;

/// English names, by id.
pub const NAMES: [&str; 16] = [
    "Broom",
    "Fan of Cards",
    "Settebello",
    "Gold Coin",
    "Cup",
    "Sword",
    "Club",
    "Crown",
    "Knight",
    "Plumed Cap",
    "Score Pad",
    "Pocket Watch",
    "Wine Glass",
    "Card-Room Lamp",
    "Card Case",
    "Candlestick",
];

#[derive(Clone, Copy)]
pub(crate) enum Tex {
    Sunray,
    Rosette,
    Engine,
    Damask,
    Linen,
}

/// Field color and texture of each avatar.
const FIELDS: [(&str, Tex); 16] = [
    ("#1f5c46", Tex::Sunray),  // Broom: emerald
    ("#1c2c4c", Tex::Damask),  // Fan of Cards: navy
    ("#6e1a26", Tex::Sunray),  // Settebello: burgundy
    ("#125a5e", Tex::Engine),  // Gold Coin: teal
    ("#17120e", Tex::Damask),  // Cup: ebony
    ("#3d4220", Tex::Linen),   // Sword: deep olive
    ("#3b4d68", Tex::Rosette), // Club: slate blue
    ("#43213f", Tex::Damask),  // Crown: plum
    ("#e2d5b6", Tex::Linen),   // Knight: ivory
    ("#1b4752", Tex::Sunray),  // Plumed Cap: petrol
    ("#3a2418", Tex::Engine),  // Score Pad: walnut
    ("#1d3a6e", Tex::Rosette), // Pocket Watch: sapphire
    ("#183c2c", Tex::Damask),  // Wine Glass: forest green
    ("#4f1530", Tex::Linen),   // Card-Room Lamp: wine
    ("#5e4220", Tex::Engine),  // Card Case: tobacco
    ("#141b3c", Tex::Sunray),  // Candlestick: midnight
];

pub fn svg(id: u16) -> String {
    let i = (id % 16) as usize;
    let (e, tex) = FIELDS[i];
    let mut d = String::new();
    let mut b = String::new();
    field(&mut d, &mut b, e, tex);
    match i {
        0 => broom(&mut d, &mut b),
        1 => fan(&mut d, &mut b),
        2 => settebello(&mut d, &mut b),
        3 => gold_coin(&mut d, &mut b),
        4 => cup(&mut d, &mut b),
        5 => sword(&mut d, &mut b),
        6 => club_obj(&mut d, &mut b),
        7 => crown(&mut d, &mut b),
        8 => knight(&mut d, &mut b),
        9 => cap(&mut d, &mut b),
        10 => score_pad(&mut d, &mut b),
        11 => watch(&mut d, &mut b),
        12 => wine_glass(&mut d, &mut b),
        13 => lamp(&mut d, &mut b),
        14 => card_case(&mut d, &mut b),
        _ => candlestick(&mut d, &mut b),
    }
    hairline(&mut b);
    crate::doc(200, 200, &format!("<defs>{d}</defs>{b}"))
}

// ───────────────────────── helpers ─────────────────────────

/// Gradient stops with opacity.
fn sto(s: &[(f32, &str, f32)]) -> String {
    s.iter()
        .map(|&(o, c, a)| {
            if a < 1.0 {
                format!(
                    r##"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"##,
                    f(o),
                    f(a)
                )
            } else {
                format!(r##"<stop offset="{}" stop-color="{c}"/>"##, f(o))
            }
        })
        .collect()
}

/// Radial gradient filling the bounding box of the shape it paints (an ellipse gets an
/// elliptical glow).
fn glow(id: &str, s: &[(f32, &str, f32)]) -> String {
    format!(r##"<radialGradient id="{id}">{}</radialGradient>"##, sto(s))
}

/// Radial gradient in user space.
fn radu(id: &str, cx: f32, cy: f32, r: f32, s: &[(f32, &str, f32)]) -> String {
    format!(
        r##"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}">{}</radialGradient>"##,
        f(cx),
        f(cy),
        f(r),
        sto(s)
    )
}

/// Horizontal cylinder shading (bounding-box units), lit from the left.
fn cyl(id: &str, m: &Metal) -> String {
    lin(
        id,
        0.0,
        0.0,
        1.0,
        0.0,
        &[
            (0.0, &mix(m.lo, m.mid, 0.45)),
            (0.24, m.hi),
            (0.5, m.mid),
            (0.84, m.lo),
            (1.0, &mix(m.lo, m.mid, 0.5)),
        ],
    )
}

/// Vertical shading of a horizontal bar (bounding-box units), lit from above.
fn bar(id: &str, m: &Metal) -> String {
    lin(
        id,
        0.0,
        0.0,
        0.0,
        1.0,
        &[
            (0.0, m.hi),
            (0.45, m.mid),
            (0.85, m.lo),
            (1.0, &mix(m.lo, m.mid, 0.4)),
        ],
    )
}

/// Soft cast shadow of the silhouette `sil` (shapes without fill, already placed), lit from the
/// top left: a few offset copies of fading opacity, no filter. `k` scales the darkness.
fn cast(d: &mut String, b: &mut String, sil: &str, k: f32) {
    d.push_str(&format!(r##"<g id="sil">{sil}</g>"##));
    for (dx, dy, op) in [
        (1.0f32, 1.5f32, 0.2f32),
        (2.2, 3.4, 0.14),
        (3.8, 5.8, 0.09),
        (5.8, 8.4, 0.05),
    ] {
        b.push_str(&format!(
            r##"<use href="#sil" fill="#000" opacity="{}" transform="translate({} {})"/>"##,
            f(op * k),
            f(dx),
            f(dy)
        ));
    }
}

fn lum(c: &str) -> f32 {
    let v = u32::from_str_radix(&c[1..7], 16).unwrap_or(0);
    let (r, g, b) = ((v >> 16) & 255, (v >> 8) & 255, v & 255);
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

/// The enamel field: full disc, light behind the object, darker edge, quiet texture.
pub(crate) fn field(d: &mut String, b: &mut String, e: &str, tex: Tex) {
    let light = lum(e) > 0.5;
    let (hi, lo, ink) = if light {
        (
            mix(e, "#ffffff", 0.45),
            mix(e, "#4a3418", 0.5),
            mix(e, "#3a2810", 0.6),
        )
    } else {
        (
            mix(e, "#ffffff", 0.16),
            mix(e, "#000000", 0.62),
            mix(e, "#ffffff", 0.55),
        )
    };
    let edge = mix(e, &lo, 0.55);
    d.push_str(&radu(
        "fd",
        100.0,
        94.0,
        106.0,
        &[
            (0.0, &hi, 1.0),
            (0.5, e, 1.0),
            (0.82, &edge, 1.0),
            (1.0, &lo, 1.0),
        ],
    ));
    b.push_str(r##"<circle cx="100" cy="100" r="100" fill="url(#fd)"/>"##);
    let op = if light { 0.2 } else { 0.13 };
    match tex {
        Tex::Sunray => {
            let mut p = String::new();
            for i in 0..144 {
                let a = i as f32 * 2.5;
                let (x0, y0) = pt(100.0, 100.0, 3.0, a);
                let (x1, y1) = pt(100.0, 100.0, 99.5, a);
                p.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
            }
            b.push_str(&format!(
                r##"<path d="{p}" stroke="{ink}" stroke-width=".55" opacity="{}"/>"##,
                f(op)
            ));
        }
        Tex::Rosette => {
            b.push_str(&format!(
                r##"<g fill="none" stroke="{ink}" stroke-width=".5" opacity="{}">"##,
                f(op)
            ));
            for i in 0..40 {
                let (x, y) = pt(100.0, 100.0, 47.0, i as f32 * 9.0);
                b.push_str(&format!(
                    r##"<circle cx="{}" cy="{}" r="52"/>"##,
                    f(x),
                    f(y)
                ));
            }
            b.push_str("</g>");
        }
        Tex::Engine => {
            b.push_str(&format!(
                r##"<g fill="none" stroke="{ink}" stroke-width=".5" opacity="{}">"##,
                f(op)
            ));
            let mut r = 3.0;
            while r < 100.0 {
                b.push_str(&format!(r##"<circle cx="100" cy="100" r="{}"/>"##, f(r)));
                r += 2.4;
            }
            b.push_str("</g>");
        }
        Tex::Damask => {
            d.push_str(&format!(
                r##"<pattern id="dm" patternUnits="userSpaceOnUse" x="-2" y="-2" width="24" height="24"><path d="M0 0C6 3 6 9 12 12C18 15 18 21 24 24M24 0C18 3 18 9 12 12C6 15 6 21 0 24" fill="none" stroke="{ink}" stroke-width=".55"/><path d="M12 -3.4Q12.9 -0.9 15.4 0Q12.9 0.9 12 3.4Q11.1 0.9 8.6 0Q11.1 -0.9 12 -3.4ZM12 20.6Q12.9 23.1 15.4 24Q12.9 24.9 12 27.4Q11.1 24.9 8.6 24Q11.1 23.1 12 20.6ZM0 8.6Q0.9 11.1 3.4 12Q0.9 12.9 0 15.4Q-0.9 12.9 -3.4 12Q-0.9 11.1 0 8.6ZM24 8.6Q24.9 11.1 27.4 12Q24.9 12.9 24 15.4Q23.1 12.9 20.6 12Q23.1 11.1 24 8.6Z" fill="{ink}"/><circle cx="12" cy="12" r="1.1" fill="{ink}"/></pattern>"##
            ));
            b.push_str(&format!(
                r##"<circle cx="100" cy="100" r="100" fill="url(#dm)" opacity="{}"/>"##,
                f(op * 0.85)
            ));
        }
        Tex::Linen => {
            d.push_str(&format!(
                r##"<pattern id="ln" patternUnits="userSpaceOnUse" width="3" height="3"><path d="M0 .75H3M.75 0V3" stroke="{ink}" stroke-width=".55"/><path d="M0 2.25H3" stroke="{ink}" stroke-width=".3"/></pattern>"##
            ));
            b.push_str(&format!(
                r##"<circle cx="100" cy="100" r="100" fill="url(#ln)" opacity="{}"/>"##,
                f(op * 0.85)
            ));
        }
    }
}

/// Fine brass hairline inside the frame ring and a quiet dark edge on the disc.
pub(crate) fn hairline(b: &mut String) {
    ring(b, 100.0, 100.0, 75.4, BRASS_LINE, 2.0, 0.75);
    ring(b, 100.0, 100.0, 75.4, BRASS, 0.9, 1.0);
    ring(b, 100.0, 100.0, 74.9, BRASS_HI, 0.35, 0.6);
    ring(b, 100.0, 100.0, 99.3, "#000", 1.4, 0.3);
}

const WOOD: Metal = Metal {
    hi: "#e9c48c",
    mid: "#a06a3a",
    lo: "#5e3a1c",
    line: "#2c180a",
    deep: "#1a0e06",
};
const PEARL: Metal = Metal {
    hi: "#ffffff",
    mid: "#e8e2d4",
    lo: "#9c9484",
    line: "#5a5448",
    deep: "#3a362e",
};
const STEEL: Metal = Metal {
    hi: "#f6f7f5",
    mid: "#b9bdc5",
    lo: "#5d636e",
    line: "#2e323a",
    deep: "#1e2127",
};

// ───────────────────────── 0 Broom ─────────────────────────

fn broom(d: &mut String, b: &mut String) {
    let g = "translate(100 100) rotate(40) translate(0 -2)";
    let jit = [1.4f32, -0.6, 2.0, 0.2, 1.0, -1.0, 1.8, 0.4, -0.4, 1.2, -0.2];
    let bottom = |x: f32| 56.0 + 5.0 * (1.0 - (x / 30.0).powi(2));
    let mut fan = String::from("M-10.5 0C-15 18 -23 38 -30 56");
    for i in 0..=30 {
        let x = -30.0 + i as f32 * 2.0;
        fan.push_str(&format!("L{} {}", f(x), f(bottom(x) + jit[i % 11])));
    }
    fan.push_str("C23 38 15 18 10.5 0Z");
    let handle = "M-4.2 -14L-3.6 -42C-3.6 -45 -6 -46.5 -6 -50.5A6 6 0 0 1 6 -50.5C6 -46.5 3.6 -45 3.6 -42L4.2 -14Z";
    let neck = "M-9.4 -18Q0 -16.4 9.4 -18L10.6 1Q0 3 -10.6 1Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{fan}"/><path d="{neck}"/><path d="{handle}"/><circle cy="-57.4" r="4.6" fill="none" stroke="#000" stroke-width="1.8"/></g>"##
        ),
        1.0,
    );
    d.push_str(&lin(
        "st",
        0.0,
        0.0,
        1.0,
        0.0,
        &[
            (0.0, "#6e4e1c"),
            (0.22, "#ecd48c"),
            (0.5, "#cfa955"),
            (0.82, "#8a6626"),
            (1.0, "#5e4418"),
        ],
    ));
    d.push_str(&lin(
        "wd",
        0.0,
        0.0,
        1.0,
        0.0,
        &[
            (0.0, "#3a2010"),
            (0.28, "#c48c54"),
            (0.52, "#94602f"),
            (0.85, "#4a2a14"),
            (1.0, "#5a3418"),
        ],
    ));
    d.push_str(&cyl("br", &GOLD));
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // hanging ring and turned handle
    b.push_str(&format!(
        r##"<circle cy="-57.4" r="4.6" fill="none" stroke="{BRASS_LINE}" stroke-width="2.8"/><circle cy="-57.4" r="4.6" fill="none" stroke="{BRASS}" stroke-width="1.4"/><path d="M-3.8 -59.8A4.6 4.6 0 0 1 .6 -62" fill="none" stroke="{BRASS_HI}" stroke-width=".8"/><path d="{handle}" fill="url(#wd)" stroke="#2a160a" stroke-width=".9"/><path d="M-3.6 -42H3.6M-3.8 -39.4H3.8M-4.1 -19.5H4.1" stroke="#2a160a" stroke-width=".8"/><path d="M-2.1 -37V-21M-3.2 -52.5A3.2 3.2 0 0 1 -.5 -55" fill="none" stroke="#f0c48c" stroke-width=".9" stroke-linecap="round" opacity=".6"/>"##
    ));
    // straw fan with strands and two rows of stitching
    b.push_str(&format!(r##"<path d="{fan}" fill="url(#st)" stroke="#5a4016" stroke-width=".9" stroke-linejoin="round"/>"##));
    let (mut lt, mut dk) = (String::new(), String::new());
    for i in 0..46 {
        let t = (i as f32 + 0.5) / 46.0;
        let x0 = -9.5 + 19.0 * t;
        let x1 = -29.0 + 58.0 * t;
        let s = format!(
            "M{} 2Q{} 30 {} {}",
            f(x0),
            f((x0 + x1) / 2.0),
            f(x1),
            f(bottom(x1) - 0.6)
        );
        if i % 2 == 0 {
            lt.push_str(&s)
        } else {
            dk.push_str(&s)
        }
    }
    b.push_str(&format!(
        r##"<path d="{lt}" fill="none" stroke="#f6e6ac" stroke-width=".75" opacity=".55"/><path d="{dk}" fill="none" stroke="#5a4014" stroke-width=".75" opacity=".55"/>"##
    ));
    let mut rows = String::new();
    for y in [21.0f32, 37.0] {
        let w = 10.5 + y / 56.0 * 19.5 - 0.8;
        rows.push_str(&format!(
            "M{} {}Q0 {} {} {}",
            f(-w),
            f(y),
            f(y + 3.8),
            f(w),
            f(y)
        ));
    }
    b.push_str(&format!(
        r##"<path d="{rows}" fill="none" stroke="#3e0a14" stroke-width="2.8" stroke-dasharray="3 1.7"/><path d="{rows}" fill="none" stroke="#b03a46" stroke-width="1.2" stroke-dasharray="3 1.7"/>"##
    ));
    // the wire-bound neck
    b.push_str(&format!(
        r##"<path d="{neck}" fill="url(#st)" stroke="#5a4016" stroke-width=".8"/>"##
    ));
    for y in [-16.6f32, -12.2, -7.8, -3.4] {
        let w = 9.5 + (y + 18.0) / 19.0 * 1.1;
        b.push_str(&format!(
            r##"<path d="M{} {}Q0 {} {} {}L{} {}Q0 {} {} {}Z" fill="url(#br)" stroke="{BRASS_LINE}" stroke-width=".5"/>"##,
            f(-w),
            f(y),
            f(y + 1.6),
            f(w),
            f(y),
            f(w + 0.1),
            f(y + 2.9),
            f(y + 4.5),
            f(-w - 0.1),
            f(y + 2.9)
        ));
    }
    b.push_str("</g>");
}

// ───────────────────────── card backs (1 Fan of Cards, 14 Card Case) ─────────────────────────

/// Defines `cd` (an ivory card back with a gilt edge, a burgundy lattice panel and a small
/// medallion, centered on the origin) and `cs` (its silhouette).
fn card_def(d: &mut String, w: f32, h: f32) {
    let (x, y) = (-w / 2.0, -h / 2.0);
    let i = 4.6;
    let (px, py, pw, ph) = (x + i, y + i, w - 2.0 * i, h - 2.0 * i);
    d.push_str(&lin(
        "iv",
        0.0,
        0.0,
        0.5,
        1.0,
        &[(0.0, "#fbf6e8"), (1.0, "#e2d3b0")],
    ));
    d.push_str(&lin(
        "rd",
        0.0,
        0.0,
        0.4,
        1.0,
        &[(0.0, "#962838"), (1.0, "#5a1220")],
    ));
    d.push_str(&format!(
        r##"<clipPath id="cpp"><rect x="{}" y="{}" width="{}" height="{}" rx="1.6"/></clipPath>"##,
        f(px),
        f(py),
        f(pw),
        f(ph)
    ));
    let mut lat = String::new();
    let mut o = 0.0;
    while o < pw + ph {
        lat.push_str(&format!(
            "M{} {}l{} {}M{} {}l{} {}",
            f(px + o - ph),
            f(py + ph),
            f(ph),
            f(-ph),
            f(px + o - ph),
            f(py),
            f(ph),
            f(ph)
        ));
        o += 4.0;
    }
    let rect = |k: f32, rx: f32| {
        format!(
            r##"x="{}" y="{}" width="{}" height="{}" rx="{}""##,
            f(x + k),
            f(y + k),
            f(w - 2.0 * k),
            f(h - 2.0 * k),
            f(rx)
        )
    };
    d.push_str(&format!(
        r##"<g id="cd"><rect {} fill="url(#iv)" stroke="#9c7630" stroke-width="1.3"/><rect {} fill="none" stroke="{BRASS_HI}" stroke-width=".5" opacity=".8"/><rect {} fill="url(#rd)"/><path d="{lat}" clip-path="url(#cpp)" stroke="#f4e6c8" stroke-width=".45" opacity=".4"/><rect {} fill="none" stroke="#f4e6c8" stroke-width=".6" opacity=".85"/><ellipse rx="8" ry="11.5" fill="url(#iv)" stroke="{BRASS}" stroke-width="1.1"/>{}<circle r="1.4" fill="{BRASS_LINE}"/></g><rect id="cs" {}/>"##,
        rect(0.0, 4.0),
        rect(1.3, 3.0),
        rect(i, 1.6),
        rect(i + 1.6, 1.0),
        rosette(6.6, 4.2, BRASS, BRASS_LO, BRASS_LINE, 0.35),
        rect(0.0, 4.0)
    ));
}

// ───────────────────────── 1 Fan of Cards ─────────────────────────

fn fan(d: &mut String, b: &mut String) {
    card_def(d, 54.0, 84.0);
    let tr = |r: f32| format!("translate(100 130) rotate({}) translate(0 -36)", f(r));
    let rots = [24.0f32, 0.0, -24.0];
    let sil: String = rots
        .iter()
        .map(|r| format!(r##"<use href="#cs" transform="{}"/>"##, tr(*r)))
        .collect();
    cast(d, b, &sil, 1.0);
    for (k, r) in rots.iter().enumerate() {
        if k > 0 {
            // the card above casts a soft shadow on the one below
            b.push_str(&format!(
                r##"<use href="#cs" fill="#000" opacity=".1" transform="translate(3.2 3.6) {t}"/><use href="#cs" fill="#000" opacity=".18" transform="translate(1.4 1.8) {t}"/>"##,
                t = tr(*r)
            ));
        }
        b.push_str(&format!(r##"<use href="#cd" transform="{}"/>"##, tr(*r)));
    }
}

// ───────────────────────── 2 Settebello ─────────────────────────

const SEVEN: &str = "M-30 -56H36V-47C18 -24 5 6 2 44Q1.5 52 -3 54Q-10 57 -17 54Q-21 52 -20 46C-16 12 0 -16 18 -40H-14Q-22 -40 -25 -31L-27 -24H-33Z";

/// A struck gold coin with a beaded rim and the oro rosette, radius `r`, at the origin.
/// Needs the gradients `rim`, `bd`, `pt`/`ptr`.
fn small_coin(r: f32) -> String {
    let k = r / 22.0;
    let mut s = format!(
        r##"<circle r="{}" fill="url(#rim)" stroke="{BRASS_LINE}" stroke-width="1"/><circle r="{}" fill="none" stroke="{BRASS_HI}" stroke-width=".6" opacity=".7"/>"##,
        f(r),
        f(r - 1.2)
    );
    beads(&mut s, 0.0, 0.0, r - 3.6 * k, 28, 0.95 * k, BRASS_LINE, 0.0);
    s.push_str(&format!(
        r##"<circle r="{}" fill="{}" stroke="{BRASS_LINE}" stroke-width=".6"/>{}<circle r="{}" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".6"/>"##,
        f(r - 6.0 * k),
        mix(BRASS_LO, BRASS, 0.3),
        rosette(r - 7.6 * k, (r - 7.6 * k) * 0.64, "url(#pt)", "url(#ptr)", BRASS_LINE, 0.55),
        f(3.0 * k)
    ));
    s
}

fn settebello(d: &mut String, b: &mut String) {
    let m = GOLD;
    // radiant gold-leaf burst behind the card
    d.push_str(&radu(
        "ry",
        100.0,
        100.0,
        73.0,
        &[(0.3, BRASS_HI, 0.95), (0.72, BRASS, 0.6), (1.0, BRASS, 0.0)],
    ));
    let mut p = String::new();
    for i in 0..36 {
        let a = i as f32 * 10.0 - 90.0;
        let (len, half) = if i % 2 == 0 { (73.0, 4.6) } else { (61.0, 3.2) };
        p.push_str(&poly(&[
            pt(100.0, 100.0, 18.0, a - half),
            pt(100.0, 100.0, len, a),
            pt(100.0, 100.0, 18.0, a + half),
        ]));
    }
    b.push_str(&format!(r##"<path d="{p}" fill="url(#ry)"/>"##));
    let g = "translate(100 101) rotate(-8)";
    let (w, h) = (68.0f32, 104.0f32);
    let rect = |k: f32, rx: f32| {
        format!(
            r##"x="{}" y="{}" width="{}" height="{}" rx="{}""##,
            f(-w / 2.0 + k),
            f(-h / 2.0 + k),
            f(w - 2.0 * k),
            f(h - 2.0 * k),
            f(rx)
        )
    };
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><rect {}/></g>"##, rect(0.0, 4.5)),
        1.1,
    );
    d.push_str(&lin(
        "iv",
        0.0,
        0.0,
        0.5,
        1.0,
        &[(0.0, "#fcf8ec"), (1.0, "#e8dbbc")],
    ));
    d.push_str(&lin(
        "gl",
        0.0,
        0.0,
        1.0,
        1.0,
        &[
            (0.0, BRASS_HI),
            (0.3, BRASS),
            (0.5, "#f6e2a0"),
            (0.75, BRASS),
            (1.0, BRASS_LO),
        ],
    ));
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&fold_grads("pt", &m));
    b.push_str(&format!(
        r##"<g transform="{g}"><rect {} fill="url(#iv)" stroke="url(#gl)" stroke-width="2.4"/><rect {} fill="none" stroke="{BRASS_LINE}" stroke-width=".4" opacity=".5"/><rect {} fill="none" stroke="url(#gl)" stroke-width="2.4"/><rect {} fill="none" stroke="{BRASS_LINE}" stroke-width=".5" opacity=".7"/><rect {} fill="none" stroke="{BRASS_LINE}" stroke-width=".5" opacity=".55"/>"##,
        rect(0.0, 4.5),
        rect(1.7, 3.4),
        rect(4.8, 2.6),
        rect(6.4, 1.6),
        rect(3.6, 3.0)
    ));
    // corner fleurons of the frame
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (cx, cy) = (sx * (w / 2.0 - 4.8), sy * (h / 2.0 - 4.8));
        b.push_str(&format!(
            r##"<path d="M{} {}l2.6 2.6l-2.6 2.6l-2.6 -2.6Z" fill="url(#gl)" stroke="{BRASS_LINE}" stroke-width=".5"/>"##,
            f(cx),
            f(cy - 2.6)
        ));
    }
    // corner indices: a red "7"
    for (x, y, r) in [(-21.5f32, -33.0f32, 0.0f32), (21.5, 33.0, 180.0)] {
        b.push_str(&format!(
            r##"<g transform="translate({} {}) rotate({}) scale(.2) translate(-1.5 -.5)"><path d="{SEVEN}" fill="#8e1c2c" stroke="#4a0812" stroke-width="3"/><path d="M-28 -53.5H33.5" stroke="#d24a58" stroke-width="3" opacity=".6"/></g>"##,
            f(x),
            f(y),
            f(r)
        ));
    }
    b.push_str(&format!(r##"<g transform="translate(0 1)"><circle r="24.5" fill="#000" opacity=".12" transform="translate(1 1.6)"/>{}</g></g>"##, small_coin(23.5)));
}

// ───────────────────────── 3 Gold Coin ─────────────────────────

fn gold_coin(d: &mut String, b: &mut String) {
    let m = GOLD;
    let (r, sx, t) = (57.0f32, 0.8f32, 8.4f32);
    let rx = r * sx;
    let g = "translate(96 99) rotate(-12)";
    let edge = format!(
        "M0 {}H{}A{} {} 0 0 1 {} {}H0Z",
        f(-r),
        f(t),
        f(rx),
        f(r),
        f(t),
        f(r)
    );
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><ellipse rx="{}" ry="{}"/><path d="{edge}"/></g>"##,
            f(rx),
            f(r)
        ),
        1.0,
    );
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&metal_grad_rev("stp", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&fold_grads("pt", &m));
    d.push_str(&lin(
        "fld",
        0.2,
        0.0,
        0.8,
        1.0,
        &[
            (0.0, &mix(m.lo, m.mid, 0.55)),
            (0.55, &mix(m.lo, m.mid, 0.25)),
            (1.0, &mix(m.lo, m.mid, 0.6)),
        ],
    ));
    d.push_str(&lin(
        "edg",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, m.mid), (0.25, m.hi), (0.6, m.lo), (1.0, m.deep)],
    ));
    b.push_str(&format!(r##"<g transform="{g}"><path d="{edge}" fill="url(#edg)" stroke="{}" stroke-width="1.2"/>"##, m.line));
    // milled edge
    let mut p = String::new();
    for k in 0..=36 {
        let a = (-87.5 + k as f32 * 5.0).to_radians();
        let (x, y) = (rx * a.cos(), r * a.sin());
        p.push_str(&format!("M{} {}h{}", f(x + 0.6), f(y), f(t - 0.8)));
    }
    b.push_str(&format!(
        r##"<path d="{p}" stroke="{}" stroke-width=".9" opacity=".6"/>"##,
        m.line
    ));
    // the face
    b.push_str(&format!(
        r##"<g transform="scale({} 1)"><circle r="{}" fill="url(#rim)" stroke="{}" stroke-width="1.4"/>"##,
        f(sx),
        f(r),
        m.line
    ));
    ring(b, 0.0, 0.0, r - 1.5, m.hi, 1.0, 0.7);
    ring(b, 0.0, 0.0, r - 6.6, m.line, 6.4, 0.3);
    beads(b, 0.0, 0.0, r - 6.6, 52, 1.9, "url(#bd)", 0.0);
    b.push_str(&format!(
        r##"<circle r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"##,
        f(r - 11.0),
        m.line
    ));
    b.push_str(&format!(
        r##"<circle r="{}" fill="url(#fld)" stroke="{}" stroke-width=".8"/>"##,
        f(r - 13.8),
        m.line
    ));
    let mut p = String::new();
    for i in 0..72 {
        let a = i as f32 * 5.0;
        let (x0, y0) = pt(0.0, 0.0, 9.0, a);
        let (x1, y1) = pt(0.0, 0.0, r - 14.5, a);
        p.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
    }
    b.push_str(&format!(
        r##"<path d="{p}" stroke="{}" stroke-width=".6" opacity=".3"/>"##,
        m.mid
    ));
    b.push_str(&format!(
        r##"<path d="M{} -3A{} {} 0 0 1 {} -3" fill="none" stroke="#000" stroke-width="2.2" opacity=".3"/>"##,
        f(-(r - 15.0)),
        f(r - 15.0),
        f(r - 15.0),
        f(r - 15.0)
    ));
    b.push_str(&format!(
        r##"<g transform="translate(1.3 1.9)" opacity=".45">{}</g>"##,
        rosette(32.0, 20.0, "#000", "#000", "none", 0.0)
    ));
    b.push_str(&rosette(32.0, 20.0, "url(#pt)", "url(#ptr)", m.line, 1.0));
    b.push_str(&format!(
        r##"<circle r="7.4" fill="url(#bd)" stroke="{}" stroke-width="1"/><circle r="2.6" fill="{}"/></g></g>"##,
        m.line, m.line
    ));
}

// ───────────────────────── 4 Cup ─────────────────────────

fn cup(d: &mut String, b: &mut String) {
    let m = GOLD;
    let g = "translate(100 98) scale(.95)";
    let bowl = sym_path(
        (0.0, -56.0),
        &[
            Seg::L(34.0, -56.0),
            Seg::C(35.0, -30.0, 26.0, -10.0, 9.0, -5.0),
            Seg::L(0.0, -5.0),
        ],
    );
    let stem = sym_path(
        (0.0, 10.0),
        &[
            Seg::L(4.6, 10.0),
            Seg::C(3.8, 20.0, 3.8, 28.0, 5.2, 34.0),
            Seg::L(0.0, 34.0),
        ],
    );
    let foot = sym_path(
        (0.0, 31.0),
        &[
            Seg::L(5.0, 31.0),
            Seg::C(9.0, 41.0, 25.0, 43.0, 31.0, 48.5),
            Seg::L(32.0, 53.0),
            Seg::C(30.0, 57.0, 16.0, 59.0, 0.0, 59.0),
        ],
    );
    let neck = "M-6.5 -7H6.5L5 4H-5Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{bowl}"/><ellipse cy="-56" rx="34.5" ry="6.2"/><path d="{neck}"/><ellipse cy="6" rx="11" ry="7"/><path d="{stem}"/><path d="{foot}"/></g>"##
        ),
        1.0,
    );
    d.push_str(&cyl("gc", &m));
    d.push_str(&lin(
        "gi",
        0.0,
        0.0,
        1.0,
        0.4,
        &[(0.0, m.lo), (0.6, &mix(m.lo, m.deep, 0.4)), (1.0, m.mid)],
    ));
    d.push_str(&lin(
        "en",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#c8343f"), (0.45, "#8e1626"), (1.0, "#4a0610")],
    ));
    d.push_str(&rad(
        "ek",
        0.38,
        0.32,
        0.7,
        &[(0.0, "#d84a54"), (0.5, "#8e1626"), (1.0, "#4a0610")],
    ));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&format!(
        r##"<clipPath id="cb"><path d="{bowl}"/></clipPath>"##
    ));
    let l = m.line;
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // foot, stem, knop and neck
    b.push_str(&format!(
        r##"<path d="{foot}" fill="url(#gc)" stroke="{l}" stroke-width="1"/><path d="M-31 47.6Q0 55 31 47.6L31.8 51.2Q0 58.8 -31.8 51.2Z" fill="url(#en)" stroke="{l}" stroke-width=".8"/><path d="M-29.6 46.8Q0 54 29.6 46.8" fill="none" stroke="{}" stroke-width=".9" opacity=".8"/><path d="M-24 44Q-14 39 -6.5 36" fill="none" stroke="{}" stroke-width="1.4" stroke-linecap="round" opacity=".7"/><path d="{stem}" fill="url(#gc)" stroke="{l}" stroke-width="1"/><ellipse cy="33" rx="8" ry="2.6" fill="url(#gc)" stroke="{l}" stroke-width=".9"/><path d="{neck}" fill="url(#gc)" stroke="{l}" stroke-width=".9"/><ellipse cy="6" rx="11" ry="7" fill="url(#ek)" stroke="{l}" stroke-width="1"/><path d="M-11 6Q0 9.5 11 6M-11 6Q0 2.5 11 6" fill="none" stroke="{}" stroke-width="1.1"/><path d="M-6.5 2.5Q-4 1 -1 1" fill="none" stroke="#f0a0a0" stroke-width=".9" stroke-linecap="round" opacity=".7"/><ellipse cy="-6" rx="7.5" ry="2" fill="url(#gc)" stroke="{l}" stroke-width=".8"/><ellipse cy="13" rx="5.4" ry="1.6" fill="url(#gc)" stroke="{l}" stroke-width=".8"/>"##,
        m.hi, m.hi, m.mid
    ));
    // bowl with an enamel band, gadroons and its rim
    b.push_str(&format!(
        r##"<path d="{bowl}" fill="url(#gc)" stroke="{l}" stroke-width="1"/><g clip-path="url(#cb)"><path d="M-36 -46Q0 -38 36 -46V-35Q0 -27 -36 -35Z" fill="url(#en)"/><path d="M-36 -46Q0 -38 36 -46M-36 -35Q0 -27 -36 -35M-36 -35Q0 -27 36 -35" fill="none" stroke="{l}" stroke-width="1"/><path d="M-36 -47.4Q0 -39.4 36 -47.4M-36 -33.4Q0 -25.4 36 -33.4" fill="none" stroke="{}" stroke-width=".9"/></g><path d="M-18 -30Q-17 -14 -6 -6M-6 -31Q-6 -16 -2 -5M6 -31Q6 -16 2 -5M18 -30Q17 -14 6 -6" fill="none" stroke="{l}" stroke-width="1" opacity=".55"/><path d="M-27 -31Q-26 -18 -13 -9" fill="none" stroke="{}" stroke-width="1.6" stroke-linecap="round" opacity=".75"/>"##,
        m.hi, m.hi
    ));
    for x in [-22.0f32, 0.0, 22.0] {
        let t = (x + 36.0) / 72.0;
        let y = -40.5 + 16.0 * t * (1.0 - t);
        b.push_str(&format!(
            r##"<circle cx="{}" cy="{}" r="3" fill="url(#bd)" stroke="{l}" stroke-width=".7"/>"##,
            f(x),
            f(y)
        ));
    }
    b.push_str(&format!(
        r##"<ellipse cy="-56" rx="34.5" ry="6.2" fill="url(#gc)" stroke="{l}" stroke-width="1"/><ellipse cy="-56" rx="31.5" ry="4.6" fill="url(#gi)" stroke="{l}" stroke-width=".8"/><path d="M-33 -54.6Q0 -47 33 -54.6" fill="none" stroke="{}" stroke-width=".9" opacity=".8"/></g>"##,
        m.hi
    ));
}

// ───────────────────────── 5 Sword ─────────────────────────

fn sword(d: &mut String, b: &mut String) {
    let m = GOLD;
    let g = "translate(100 100) rotate(42) scale(.86) translate(0 12)";
    let guard = "M-38 10.5Q-19 13 0 10.5Q19 13 38 10.5Q42.5 10.5 42.5 14.5Q42.5 18.5 38 18.5Q19 16 0 18.5Q-19 16 -38 18.5Q-42.5 18.5 -42.5 14.5Q-42.5 10.5 -38 10.5Z";
    let block = "M-8.5 9L0 4.5L8.5 9V20L0 24.5L-8.5 20Z";
    let grip = "M-6 23H6C5.4 30 5.4 34 6.4 41H-6.4C-5.4 34 -5.4 30 -6 23Z";
    let blade = "M0 -86L8.5 -70V8H-8.5V-70Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{blade}"/><path d="{guard}"/><circle cx="-44" cy="14.5" r="4"/><circle cx="44" cy="14.5" r="4"/><path d="{block}"/><path d="{grip}"/><ellipse cy="48" rx="9.6" ry="8.6"/><circle cy="58.4" r="4"/></g>"##
        ),
        1.0,
    );
    d.push_str(&lin_u(
        "sl",
        -8.5,
        0.0,
        0.0,
        0.0,
        &[(0.0, "#8e949e"), (0.4, STEEL.hi), (1.0, "#d4d8de")],
    ));
    d.push_str(&lin_u(
        "sr",
        0.0,
        0.0,
        8.5,
        0.0,
        &[(0.0, "#80868f"), (0.6, "#5a606b"), (1.0, "#8a909a")],
    ));
    d.push_str(&bar("gg", &m));
    d.push_str(&metal_grad("gb", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&cyl(
        "gp",
        &Metal {
            hi: "#7a5236",
            mid: "#4a2c1a",
            lo: "#24140a",
            line: "#140a04",
            deep: "#0a0502",
        },
    ));
    d.push_str(&rad(
        "rb",
        0.38,
        0.32,
        0.7,
        &[(0.0, "#e05a64"), (0.5, "#9a1a2a"), (1.0, "#4a0610")],
    ));
    let l = m.line;
    // blade: two facets meeting at the central ridge, bright bevels, a fuller and an etched ricasso
    b.push_str(&format!(
        r##"<g transform="{g}"><path d="M0 -86L-8.5 -70V8H0Z" fill="url(#sl)"/><path d="M0 -86L8.5 -70V8H0Z" fill="url(#sr)"/><path d="{blade}" fill="none" stroke="{sl}" stroke-width="1"/><path d="M-7.7 -69.6V7M-7.7 -69.6L-.4 -84" fill="none" stroke="#fff" stroke-width=".7" opacity=".75"/><path d="M7.7 -69.6V7" stroke="#2e323a" stroke-width=".6" opacity=".5"/><path d="M0 -66V-8" stroke="{sl}" stroke-width="2.4" opacity=".5"/><path d="M-1 -66V-8" stroke="#fff" stroke-width=".8" opacity=".7"/><path d="M-5.5 -3Q0 -7 5.5 -3M-5.5 1Q0 -3 5.5 1" fill="none" stroke="{BRASS}" stroke-width=".8" opacity=".9"/>"##,
        sl = STEEL.line
    ));
    // grip bound in brass wire, cross guard with ball finials, pommel
    b.push_str(&format!(
        r##"<path d="{grip}" fill="url(#gp)" stroke="#140a04" stroke-width=".8"/><path d="M-5.8 25L5.8 28M-5.6 29.2L5.6 32.2M-5.5 33.4L5.5 36.4M-5.9 37.6L5.9 40.6" stroke="{BRASS_LINE}" stroke-width="1.8"/><path d="M-5.8 25L5.8 28M-5.6 29.2L5.6 32.2M-5.5 33.4L5.5 36.4M-5.9 37.6L5.9 40.6" stroke="{BRASS}" stroke-width=".9"/><path d="{guard}" fill="url(#gg)" stroke="{l}" stroke-width="1"/><path d="M-38 12.4Q-20 14.6 -9 12.6M9 12.6Q20 14.6 38 12.4" fill="none" stroke="{h}" stroke-width=".8" opacity=".85"/><circle cx="-44" cy="14.5" r="4" fill="url(#bd)" stroke="{l}" stroke-width=".9"/><circle cx="44" cy="14.5" r="4" fill="url(#bd)" stroke="{l}" stroke-width=".9"/><path d="{block}" fill="url(#gb)" stroke="{l}" stroke-width="1"/><path d="M-6.4 10.2L0 6.8L6.4 10.2V18.8L0 22.2L-6.4 18.8Z" fill="none" stroke="{h}" stroke-width=".6" opacity=".7"/><circle cy="14.5" r="3.9" fill="url(#rb)" stroke="{l}" stroke-width=".7"/><path d="M-1.7 12.8Q-.6 11.7 1 11.9" fill="none" stroke="#ffc0c0" stroke-width=".7" stroke-linecap="round" opacity=".8"/><ellipse cy="48" rx="9.6" ry="8.6" fill="url(#bd)" stroke="{l}" stroke-width="1"/><path d="M-6 43.6Q0 40.2 6 43.6M-8.6 48H8.6" fill="none" stroke="{l}" stroke-width=".8" opacity=".6"/><circle cy="58.4" r="4" fill="url(#bd)" stroke="{l}" stroke-width=".9"/></g>"##,
        h = m.hi
    ));
}

// ───────────────────────── 6 Club ─────────────────────────

fn club_obj(d: &mut String, b: &mut String) {
    let (out, det) = club(&WOOD);
    let g = "translate(100 100) rotate(36) scale(.93) translate(0 2)";
    cast(d, b, &format!(r##"<g transform="{g}">{out}</g>"##), 1.0);
    d.push_str(&lin_u(
        "wd",
        -20.0,
        0.0,
        20.0,
        0.0,
        &[
            (0.0, "#5a3418"),
            (0.24, "#cf9a5e"),
            (0.48, "#9e6638"),
            (0.8, "#5a3418"),
            (1.0, "#43260f"),
        ],
    ));
    d.push_str(&cyl("br", &GOLD));
    b.push_str(&format!(
        r##"<g transform="{g}"><g fill="url(#wd)" stroke="{}" stroke-width="1.4">{out}</g>{det}<path d="M-12 -40C-13 -20 -11 6 -9 36M10 -50C11 -24 10 4 8 32" fill="none" stroke="{}" stroke-width=".8" opacity=".45"/><path d="M-10.8 46Q0 49.5 10.8 46L10.4 52Q0 55.5 -10.4 52Z" fill="url(#br)" stroke="{BRASS_LINE}" stroke-width=".8"/><path d="M-10.6 48Q0 51.5 10.6 48" fill="none" stroke="{BRASS_HI}" stroke-width=".6" opacity=".8"/></g>"##,
        WOOD.line, WOOD.line
    ));
}

// ───────────────────────── 7 Crown ─────────────────────────

fn crown(d: &mut String, b: &mut String) {
    let m = GOLD;
    let g = "translate(100 110) scale(1.1)";
    let velvet = "M-37 9C-40 -12 -30 -31 -17 -33C-10 -34 -4 -31 0 -27C4 -31 10 -34 17 -33C30 -31 40 -12 37 9Q0 19 -37 9Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}">{}<path d="{velvet}"/></g>"##,
            crown_paths()
        ),
        1.0,
    );
    d.push_str(&lin_u(
        "cg",
        -45.0,
        -55.0,
        40.0,
        40.0,
        &[(0.0, m.hi), (0.5, m.mid), (1.0, &mix(m.mid, m.lo, 0.7))],
    ));
    d.push_str(&cyl("cb", &m));
    d.push_str(&bead_grad("pl", &PEARL));
    let band = "M-42 8Q0 20 42 8L42 28Q0 40 -42 28Z";
    b.push_str(&format!(
        r##"<g transform="{g}">{}<g fill="url(#cg)" stroke="{l}" stroke-width="1">{}</g><path d="{band}" fill="url(#cb)" stroke="{l}" stroke-width="1"/>{}<path d="M-38 -16C-37 -26 -30 -34 -20 -36" fill="none" stroke="{h}" stroke-width="1.2" stroke-linecap="round" opacity=".8"/></g>"##,
        crown_velvet("#7c1430", m.line),
        crown_paths(),
        crown_detail(&m, "#1f7a5a", "url(#pl)"),
        l = m.line,
        h = m.hi
    ));
}

// ───────────────────────── 8 Knight ─────────────────────────

/// Horse head in profile (chess knight), facing left, with a scalloped mane. Returns the
/// outline and the engraved detail (stroke color `l`, highlight `h`).
fn horse(l: &str, h: &str) -> (String, String) {
    let bez = |t: f32| {
        cubic(
            [(10.0, -50.0), (32.0, -44.0), (47.0, -12.0), (42.0, 24.0)],
            t,
        )
    };
    let n = 7;
    let mut d = String::from("M1 -66C5 -60 8 -55 10 -50");
    let mut grooves = String::new();
    let mut inner = String::new();
    for i in 0..n {
        let a = bez(i as f32 / n as f32);
        let c = bez((i + 1) as f32 / n as f32);
        let (dx, dy) = (c.0 - a.0, c.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (dy / len, -dx / len);
        let q = ((a.0 + c.0) / 2.0 + nx * 5.5, (a.1 + c.1) / 2.0 + ny * 5.5);
        d.push_str(&format!("Q{} {} {} {}", f(q.0), f(q.1), f(c.0), f(c.1)));
        if i + 1 < n {
            grooves.push_str(&format!(
                "M{} {}L{} {}",
                f(c.0 - nx * 0.5),
                f(c.1 - ny * 0.5),
                f(c.0 - nx * 9.0 + 1.0),
                f(c.1 - ny * 9.0 + 3.0)
            ));
        }
        let o = ((a.0 + c.0) / 2.0 - nx * 11.0, (a.1 + c.1) / 2.0 - ny * 11.0);
        inner.push_str(&format!(
            "{}{} {}",
            if i == 0 { 'M' } else { 'L' },
            f(o.0),
            f(o.1)
        ));
    }
    d.push_str("C40 36 41 47 45 58L-18 58C-15 44 -9 32 -5 23C-2 16 -5 10 -13 8C-21 7 -29 9 -35 8L-38 4.5L-44 5C-50 3 -52 -5 -47 -10C-38 -20 -22 -34 -10 -44C-6 -50 -3 -58 1 -66Z");
    let det = format!(
        r##"<path d="M-19 -27.5Q-14 -31 -9.5 -28Q-14 -25 -19 -27.5Z" fill="{l}"/><path d="M-45 -5.5Q-42 -9.5 -38.5 -7" fill="none" stroke="{l}" stroke-width="1.7" stroke-linecap="round"/><path d="M-3 -20C9 -12 9 3 -5 8" fill="none" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="M3 -59L8 -51" stroke="{l}" stroke-width="1.5" stroke-linecap="round"/><path d="{grooves}" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="{inner}C28 34 29 46 31 57" fill="none" stroke="{l}" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" opacity=".65"/><path d="M-46 -11C-37 -20 -22 -33 -9 -43C-5 -49 -2 -56 0 -61" fill="none" stroke="{h}" stroke-width="1.6" stroke-linecap="round" opacity=".75"/><path d="M-16 57C-13 44 -7 32 -3 24" fill="none" stroke="{h}" stroke-width="1.4" stroke-linecap="round" opacity=".7"/>"##
    );
    (d, det)
}

fn knight(d: &mut String, b: &mut String) {
    let m = Metal {
        hi: "#e8c890",
        mid: "#9a7240",
        lo: "#4e3418",
        line: "#2a1a0a",
        deep: "#1a1006",
    };
    let (head, det) = horse(m.line, m.hi);
    let x = |v: f32| f(13.5 + v);
    let collar = format!(
        "M{} 56H{}Q{} 60 {} 64H{}Q{} 60 {} 56Z",
        x(-24.0),
        x(24.0),
        x(27.5),
        x(24.0),
        x(-24.0),
        x(-27.5),
        x(-24.0)
    );
    let plinth = format!(
        "M{} 64H{}C{} 65.5 {} 68.5 {} 72V74Q{} 78 {} 74V72C{} 68.5 {} 65.5 {} 64Z",
        x(-23.0),
        x(23.0),
        x(27.0),
        x(29.0),
        x(29.0),
        x(0.0),
        x(-29.0),
        x(-29.0),
        x(-27.0),
        x(-23.0)
    );
    let g = "translate(95.5 92) scale(.84)";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{head}"/><path d="{collar}"/><path d="{plinth}"/></g>"##
        ),
        0.8,
    );
    d.push_str(&lin_u(
        "hz",
        -45.0,
        -62.0,
        42.0,
        60.0,
        &[(0.0, m.hi), (0.45, m.mid), (1.0, &mix(m.lo, m.deep, 0.3))],
    ));
    d.push_str(&cyl("bz", &m));
    b.push_str(&format!(
        r##"<g transform="{g}"><path d="{plinth}" fill="url(#bz)" stroke="{l}" stroke-width="1.1"/><path d="M{} 71.5Q{} 75.5 {} 71.5" fill="none" stroke="{l}" stroke-width=".9" opacity=".7"/><path d="M{} 66.2H{}" stroke="{h}" stroke-width=".8" opacity=".6"/><path d="{collar}" fill="url(#bz)" stroke="{l}" stroke-width="1.1"/><path d="{head}" fill="url(#hz)" stroke="{l}" stroke-width="1.2"/>{det}</g>"##,
        x(-28.0),
        x(0.0),
        x(28.0),
        x(-22.0),
        x(22.0),
        l = m.line,
        h = m.hi
    ));
}

// ───────────────────────── 9 Plumed Cap ─────────────────────────

/// Ostrich plume along the cubic spine `s` (quill to tip), `w` its greatest half width.
/// Returns the outline, the barbs on the lit side and the barbs on the shaded side.
fn plume(s: [(f32, f32); 4], w: f32, n: usize) -> (String, String, String) {
    let hw = |t: f32| {
        w * (std::f32::consts::PI * t.powf(0.7))
            .sin()
            .max(0.0)
            .powf(0.6)
            * (1.0 - 0.3 * t)
    };
    let norm = |t: f32| {
        let a = cubic(s, (t - 0.01).max(0.0));
        let c = cubic(s, (t + 0.01).min(1.0));
        let (dx, dy) = (c.0 - a.0, c.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        (-dy / l, dx / l)
    };
    let edge = |t: f32, side: f32, i: usize| {
        let p = cubic(s, t);
        let (nx, ny) = norm(t);
        let wob = if side > 0.0 {
            (i as f32 * 1.9).sin()
        } else {
            (i as f32 * 2.3).cos()
        };
        let ww = hw(t) * (1.0 + 0.1 * wob) * side;
        (p.0 + nx * ww, p.1 + ny * ww)
    };
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        left.push(edge(t, 1.0, i));
        right.push(edge(t, -1.0, i));
    }
    right.reverse();
    left.extend(right);
    let out = poly(&left);
    let (mut la, mut sh) = (String::new(), String::new());
    let m = n * 2 / 3;
    for i in 1..m {
        let t = i as f32 / m as f32 * 0.94;
        let p = cubic(s, t);
        for side in [1.0f32, -1.0] {
            let tt = (t + 0.07).min(1.0);
            let e = edge(tt, side * 0.92, i * 3);
            let c = cubic(s, (t + 0.02).min(1.0));
            let seg = format!(
                "M{} {}Q{} {} {} {}",
                f(p.0),
                f(p.1),
                f((c.0 + e.0) / 2.0),
                f((c.1 + e.1) / 2.0),
                f(e.0),
                f(e.1)
            );
            if side > 0.0 {
                la.push_str(&seg)
            } else {
                sh.push_str(&seg)
            }
        }
    }
    (out, la, sh)
}

fn cap(d: &mut String, b: &mut String) {
    let g = "translate(100 105)";
    let crown = "M-50 8C-57 -2 -48 -14 -28 -18.5C-12 -21.5 14 -21.5 32 -16.5C50 -11.5 58 0 51 10Q0 22 -50 8Z";
    let band = "M-41 10Q0 24 41 10L42 21Q0 36 -42 21Z";
    let spine = [
        (30.0f32, 5.0f32),
        (44.0, -34.0),
        (6.0, -68.0),
        (-44.0, -44.0),
    ];
    let (pl, la, sh) = plume(spine, 12.5, 46);
    let spine2 = [
        (34.0f32, 7.0f32),
        (56.0, -16.0),
        (52.0, -46.0),
        (28.0, -58.0),
    ];
    let (p2, la2, sh2) = plume(spine2, 7.0, 30);
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{crown}"/><path d="{band}"/><path d="{pl}"/><path d="{p2}"/></g>"##
        ),
        1.0,
    );
    d.push_str(&rad(
        "vv",
        0.38,
        0.15,
        0.85,
        &[(0.0, "#c03848"), (0.45, "#8a1a2c"), (1.0, "#3a0612")],
    ));
    d.push_str(&lin(
        "vb",
        0.0,
        0.0,
        0.0,
        1.0,
        &[
            (0.0, "#2e040c"),
            (0.35, "#7a1424"),
            (0.6, "#6a1020"),
            (1.0, "#2e040c"),
        ],
    ));
    d.push_str(&lin(
        "pf",
        0.0,
        0.0,
        1.0,
        1.0,
        &[(0.0, "#fffaf0"), (0.55, "#eee4cc"), (1.0, "#b8a888")],
    ));
    d.push_str(&lin(
        "pg",
        0.0,
        0.0,
        1.0,
        1.0,
        &[(0.0, BRASS_HI), (0.5, "#d8b46a"), (1.0, "#8a6a2a")],
    ));
    d.push_str(&bead_grad("bd", &GOLD));
    d.push_str(&bead_grad("pl", &PEARL));
    d.push_str(&rad(
        "gm",
        0.38,
        0.32,
        0.7,
        &[(0.0, "#6ad0a8"), (0.5, "#1f7a5a"), (1.0, "#0a3a28")],
    ));
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // band with gold braid and a row of pearls
    b.push_str(&format!(
        r##"<path d="{band}" fill="url(#vb)" stroke="#2a040c" stroke-width=".9"/><path d="M-41.6 19.6Q0 34.6 41.6 19.6" fill="none" stroke="{BRASS_LINE}" stroke-width="2.2"/><path d="M-41.6 19.6Q0 34.6 41.6 19.6" fill="none" stroke="{BRASS}" stroke-width="1.1" stroke-dasharray="1.6 .8"/>"##
    ));
    for k in 0..7 {
        let x = -30.0 + k as f32 * 10.0;
        let t = (x + 42.0) / 84.0;
        let y = 16.4 + 28.0 * t * (1.0 - t);
        b.push_str(&format!(r##"<circle cx="{}" cy="{}" r="1.6" fill="url(#pl)" stroke="#5a5448" stroke-width=".4"/>"##, f(x), f(y)));
    }
    // the small golden plume behind, then the soft velvet beret
    b.push_str(&format!(
        r##"<path d="{p2}" fill="url(#pg)" stroke="#7a5a22" stroke-width=".6" stroke-linejoin="round"/><path d="{la2}" fill="none" stroke="#fff4d0" stroke-width=".5" opacity=".5"/><path d="{sh2}" fill="none" stroke="#6a4a14" stroke-width=".5" opacity=".5"/>"##
    ));
    b.push_str(&format!(
        r##"<path d="{crown}" fill="url(#vv)" stroke="#2a040c" stroke-width=".9"/><path d="M-42 6C-46 -2 -40 -9 -27 -13M-22 12C-24 3 -18 -7 -6 -14M4 14C4 4 10 -6 20 -12M26 13C30 5 36 -2 44 -4" fill="none" stroke="#2a040c" stroke-width="1.7" stroke-linecap="round" opacity=".4"/><path d="M-39 5C-43 -2 -37 -8 -25 -12M-19 11C-21 3 -15 -6 -3 -13M7 13C7 4 13 -5 23 -11" fill="none" stroke="#e86876" stroke-width="1.1" stroke-linecap="round" opacity=".28"/><path d="M-46 0C-46 -8 -38 -14 -26 -17C-12 -20 10 -20 26 -16.5" fill="none" stroke="#f08890" stroke-width="1.5" stroke-linecap="round" opacity=".38"/><path d="M-48 9.6Q0 23.4 50 11.4" fill="none" stroke="#1a0206" stroke-width="1.2" opacity=".6"/><circle cx="-2" cy="-17" r="2.2" fill="#6a1020" stroke="#2a040c" stroke-width=".6"/>"##
    ));
    // the great ivory plume over the beret, pinned by a brooch
    b.push_str(&format!(
        r##"<path d="{pl}" fill="url(#pf)" stroke="#8a7a5a" stroke-width=".7" stroke-linejoin="round"/><path d="{la}" fill="none" stroke="#ffffff" stroke-width=".55" opacity=".7"/><path d="{sh}" fill="none" stroke="#8a7a5a" stroke-width=".55" opacity=".55"/><path d="M30 5C44 -34 6 -68 -44 -44" fill="none" stroke="#c8b890" stroke-width="1.4" stroke-linecap="round"/><path d="M30 5C44 -34 6 -68 -44 -44" fill="none" stroke="#fffaf0" stroke-width=".6" stroke-linecap="round"/>"##
    ));
    b.push_str(&format!(
        r##"<ellipse cx="31" cy="8" rx="7.4" ry="8.4" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".9"/>"##
    ));
    beads(b, 31.0, 8.0, 6.0, 10, 0.9, "url(#pl)", 0.0);
    b.push_str(&format!(
        r##"<ellipse cx="31" cy="8" rx="3.8" ry="4.6" fill="url(#gm)" stroke="{BRASS_LINE}" stroke-width=".7"/><path d="M29.4 5.6Q30.4 4.6 31.8 4.8" fill="none" stroke="#e0fff0" stroke-width=".8" stroke-linecap="round" opacity=".8"/></g>"##
    ));
}

// ───────────────────────── 10 Score Pad ─────────────────────────

fn score_pad(d: &mut String, b: &mut String) {
    let g = "translate(100 101) rotate(-6)";
    let gp = "translate(100 104) rotate(-35)";
    let pencil = "M-56 0L-44.6 -3.7H55Q57 -3.7 57 0Q57 3.7 55 3.7H-44.6Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><rect x="-34" y="-48" width="71" height="104" rx="1.5"/></g><g transform="{gp}"><path d="{pencil}"/></g>"##
        ),
        1.0,
    );
    d.push_str(&lin(
        "pp",
        0.0,
        0.0,
        0.4,
        1.0,
        &[(0.0, "#fcf8ea"), (1.0, "#e4d6b4")],
    ));
    d.push_str(&lin(
        "tp",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#a03a44"), (0.45, "#6e1a26"), (1.0, "#3a0810")],
    ));
    d.push_str(&bead_grad("bd", &GOLD));
    b.push_str(&format!(
        r##"<g transform="{g}"><rect x="-31.2" y="-41" width="68" height="96" fill="#bfae88" stroke="#7a6a48" stroke-width=".5"/><rect x="-32.6" y="-41.6" width="68" height="96" fill="#d4c6a2" stroke="#8a7a58" stroke-width=".5"/><rect x="-34" y="-42.2" width="68" height="96" fill="url(#pp)" stroke="#9a8a66" stroke-width=".6"/>"##
    ));
    // ruling: header, rows, the red double rule between the two columns
    let mut rules = String::new();
    let mut y = -19.0;
    while y < 52.0 {
        rules.push_str(&format!("M-31 {}H31", f(y)));
        y += 7.4;
    }
    b.push_str(&format!(
        r##"<path d="{rules}" stroke="#6f8aa6" stroke-width=".6" opacity=".75"/><path d="M-31 -27.2H31M-31 -25.4H31" stroke="#2c3a5a" stroke-width=".7"/><path d="M-.9 -38V52M.9 -38V52" stroke="#b03a3a" stroke-width=".6"/><path d="M-17 -35.4l2.6 2.6l-2.6 2.6l-2.6 -2.6Z" fill="#2c3a5a"/><circle cx="17" cy="-32.8" r="2.4" fill="none" stroke="#2c3a5a" stroke-width=".9"/>"##
    ));
    // tallies in graphite
    let mut ta = String::new();
    let rows: [(u8, u8); 6] = [(5, 5), (5, 3), (4, 5), (5, 5), (2, 4), (0, 0)];
    for (k, (l, r)) in rows.iter().enumerate() {
        let yc = -19.0 + 7.4 * k as f32 + 3.7;
        for (x0, n) in [(-26.0f32, *l), (5.0, *r)] {
            for i in 0..n.min(4) {
                let x = x0 + i as f32 * 2.3;
                ta.push_str(&format!("M{} {}l.3 {}", f(x), f(yc - 2.5), f(5.0)));
            }
            if n == 5 {
                ta.push_str(&format!(
                    "M{} {}L{} {}",
                    f(x0 - 1.4),
                    f(yc + 2.0),
                    f(x0 + 8.4),
                    f(yc - 2.2)
                ));
            }
        }
    }
    b.push_str(&format!(
        r##"<path d="{ta}" stroke="#46464e" stroke-width=".95" stroke-linecap="round" opacity=".85"/><path d="M-26 37.6H-12M5 37.6H19" stroke="#46464e" stroke-width=".7" opacity=".7"/>"##
    ));
    // cloth binding with brass staples
    b.push_str(&format!(
        r##"<rect x="-35" y="-48" width="70" height="10" rx="1.2" fill="url(#tp)" stroke="#2a050c" stroke-width=".7"/><path d="M-34 -46.6H34" stroke="#d06a72" stroke-width=".5" opacity=".5"/><g fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".5"><rect x="-22" y="-44.4" width="9" height="2.4" rx="1.2"/><rect x="13" y="-44.4" width="9" height="2.4" rx="1.2"/></g></g>"##
    ));
    // pencil, its shadow on the pad first
    d.push_str(&lin(
        "pk",
        0.0,
        0.0,
        0.0,
        1.0,
        &[
            (0.0, "#4f8a6a"),
            (0.3, "#2a6048"),
            (0.36, "#1d4a36"),
            (0.66, "#143828"),
            (0.7, "#0e281c"),
            (1.0, "#0a1e15"),
        ],
    ));
    d.push_str(&lin(
        "pw",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#f0cc96"), (1.0, "#a87a48")],
    ));
    d.push_str(&bar("pf", &GOLD));
    d.push_str(&lin(
        "pe",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#c06a58"), (0.5, "#9a4a3a"), (1.0, "#5e2a1e")],
    ));
    b.push_str(&format!(
        r##"<g transform="{gp}"><path d="{pencil}" fill="#000" opacity=".22" transform="translate(1.2 3)"/><path d="M-56 0L-44.6 -3.7V3.7Z" fill="url(#pw)" stroke="#6a4a26" stroke-width=".5"/><path d="M-56 0L-51.6 -1.45V1.45Z" fill="#3a3a42"/><path d="M-44.8 -3.7Q-43.2 -2.5 -44.4 -1.2Q-43 0 -44.4 1.2Q-43.2 2.5 -44.8 3.7H38V-3.7Z" fill="url(#pk)" stroke="#06140c" stroke-width=".5"/><path d="M-8 0H16" stroke="{BRASS}" stroke-width=".8" stroke-dasharray="2.4 .9" opacity=".9"/><path d="M32 -3.7V3.7M34 -3.7V3.7" stroke="{BRASS}" stroke-width=".7"/><rect x="38" y="-3.95" width="10" height="7.9" fill="url(#pf)" stroke="{BRASS_LINE}" stroke-width=".5"/><path d="M40 -3.9V3.9M41.4 -3.9V3.9M44.6 -3.9V3.9M46 -3.9V3.9" stroke="{BRASS_LINE}" stroke-width=".55"/><path d="M48 -3.6H55Q57 -3.6 57 0Q57 3.6 55 3.6H48Z" fill="url(#pe)" stroke="#4a1e14" stroke-width=".5"/></g>"##
    ));
}

// ───────────────────────── 11 Pocket Watch ─────────────────────────

fn watch(d: &mut String, b: &mut String) {
    let m = GOLD;
    let (cx, cy, r) = (8.0f32, 10.0f32, 44.0f32);
    let top = cy - r;
    // chain from the bow, sweeping left and down, ending in a T-bar
    let segs = [
        [
            (cx - 9.0, top - 22.0),
            (-24.0, -62.0),
            (-50.0, -40.0),
            (-55.0, -8.0),
        ],
        [(-55.0, -8.0), (-60.0, 22.0), (-46.0, 46.0), (-30.0, 52.0)],
    ];
    let mut links = String::new();
    let mut sil_links = String::new();
    let mut k = 0;
    for s in segs {
        let mut acc = 0.0;
        let mut prev = cubic(s, 0.0);
        for i in 1..=200 {
            let p = cubic(s, i as f32 / 200.0);
            acc += ((p.0 - prev.0).powi(2) + (p.1 - prev.1).powi(2)).sqrt();
            if acc >= 4.4 {
                acc = 0.0;
                let a = (p.1 - prev.1).atan2(p.0 - prev.0).to_degrees();
                let ry = if k % 2 == 0 { 1.7 } else { 0.55 };
                links.push_str(&format!(
                    r##"<ellipse cx="{}" cy="{}" rx="2.9" ry="{}" transform="rotate({} {} {})"/>"##,
                    f(p.0),
                    f(p.1),
                    f(ry),
                    f(a),
                    f(p.0),
                    f(p.1)
                ));
                if k % 3 == 0 {
                    sil_links.push_str(&format!(
                        r##"<circle cx="{}" cy="{}" r="2.4"/>"##,
                        f(p.0),
                        f(p.1)
                    ));
                }
                k += 1;
            }
            prev = p;
        }
    }
    let tbar = "M-37 48.6L-23 55.4L-22 53.4L-36 46.6Z";
    let g = "translate(100 100)";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><circle cx="{}" cy="{}" r="{}"/><rect x="{}" y="{}" width="12" height="11" rx="2"/><ellipse cx="{}" cy="{}" rx="9.5" ry="8.4" fill="none" stroke="#000" stroke-width="3.4"/>{sil_links}<path d="{tbar}"/></g>"##,
            f(cx),
            f(cy),
            f(r),
            f(cx - 6.0),
            f(top - 12.0),
            f(cx),
            f(top - 20.0)
        ),
        1.0,
    );
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&metal_grad_rev("stp", &m));
    d.push_str(&cyl("cr", &m));
    d.push_str(&rad(
        "dl",
        0.42,
        0.36,
        0.72,
        &[(0.0, "#fdf9ee"), (0.7, "#f0e6cc"), (1.0, "#d6c8a4")],
    ));
    d.push_str(&format!(r##"<g id="ch" fill="none">{links}</g>"##));
    b.push_str(&format!(
        r##"<g transform="{g}"><use href="#ch" stroke="{BRASS_LINE}" stroke-width="2.1"/><use href="#ch" stroke="{BRASS}" stroke-width="1.1"/><use href="#ch" stroke="{BRASS_HI}" stroke-width=".4" transform="translate(-.3 -.4)"/><path d="{tbar}" fill="url(#cr)" stroke="{BRASS_LINE}" stroke-width=".6"/>"##
    ));
    // bow, crown and pendant
    b.push_str(&format!(
        r##"<ellipse cx="{x}" cy="{by}" rx="9.5" ry="8.4" fill="none" stroke="{BRASS_LINE}" stroke-width="3.6"/><ellipse cx="{x}" cy="{by}" rx="9.5" ry="8.4" fill="none" stroke="{BRASS}" stroke-width="2"/><path d="M{} {}A9.5 8.4 0 0 1 {} {}" fill="none" stroke="{BRASS_HI}" stroke-width=".8"/><rect x="{}" y="{}" width="8" height="6" fill="url(#cr)" stroke="{BRASS_LINE}" stroke-width=".7"/><rect x="{}" y="{}" width="12" height="7.5" rx="2" fill="url(#cr)" stroke="{BRASS_LINE}" stroke-width=".8"/><path d="M{} {}v6M{} {}v6M{} {}v6M{} {}v6M{} {}v6" stroke="{BRASS_LINE}" stroke-width=".6" opacity=".8"/>"##,
        f(cx - 8.4),
        f(top - 22.0),
        f(cx - 2.0),
        f(top - 28.2),
        f(cx - 4.0),
        f(top - 5.5),
        f(cx - 6.0),
        f(top - 12.0),
        f(cx - 3.6),
        f(top - 11.2),
        f(cx - 1.8),
        f(top - 11.2),
        f(cx),
        f(top - 11.2),
        f(cx + 1.8),
        f(top - 11.2),
        f(cx + 3.6),
        f(top - 11.2),
        x = f(cx),
        by = f(top - 20.0)
    ));
    // case, bezel and dial
    b.push_str(&format!(
        r##"<circle cx="{}" cy="{}" r="{}" fill="url(#rim)" stroke="{}" stroke-width="1.4"/>"##,
        f(cx),
        f(cy),
        f(r),
        m.line
    ));
    ring(b, cx, cy, r - 1.4, m.hi, 0.9, 0.75);
    b.push_str(&format!(
        r##"<circle cx="{}" cy="{}" r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"##,
        f(cx),
        f(cy),
        f(r - 4.6),
        m.line
    ));
    let rd = r - 7.2;
    b.push_str(&format!(
        r##"<circle cx="{}" cy="{}" r="{}" fill="url(#dl)" stroke="{}" stroke-width=".8"/>"##,
        f(cx),
        f(cy),
        f(rd),
        m.line
    ));
    let ink = "#2a2219";
    ring(b, cx, cy, rd - 2.4, ink, 0.45, 0.8);
    ring(b, cx, cy, rd - 4.6, ink, 0.45, 0.8);
    let (mut ticks, mut hours) = (String::new(), String::new());
    for i in 0..60 {
        let a = i as f32 * 6.0;
        if i % 5 == 0 {
            if i == 30 {
                continue;
            }
            let (x0, y0) = pt(cx, cy, rd - 11.0, a);
            let (x1, y1) = pt(cx, cy, rd - 2.4, a);
            hours.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
        } else {
            let (x0, y0) = pt(cx, cy, rd - 4.6, a);
            let (x1, y1) = pt(cx, cy, rd - 2.4, a);
            ticks.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
        }
    }
    b.push_str(&format!(
        r##"<path d="{ticks}" stroke="{ink}" stroke-width=".45"/><path d="{hours}" stroke="{ink}" stroke-width="2"/>"##
    ));
    // small seconds dial at six
    let (sx, sy) = (cx, cy + 15.0);
    ring(b, sx, sy, 7.0, ink, 0.5, 0.85);
    let (hx, hy) = pt(sx, sy, 6.0, -30.0);
    b.push_str(&format!(
        r##"<path d="M{} {}L{} {}" stroke="#1f2a4e" stroke-width=".7"/><circle cx="{}" cy="{}" r=".9" fill="#1f2a4e"/>"##,
        f(sx),
        f(sy),
        f(hx),
        f(hy),
        f(sx),
        f(sy)
    ));
    // Breguet hands in blued steel at ten past ten
    for (a, len, w) in [(-150.0f32, 17.5f32, 2.1f32), (-30.0, 27.0, 1.5)] {
        let (tx, ty) = pt(cx, cy, len, a);
        let (mx, my) = pt(cx, cy, len * 0.68, a);
        let (l0x, l0y) = pt(cx, cy, w, a - 90.0);
        let (r0x, r0y) = pt(cx, cy, w, a + 90.0);
        let (bx, by) = pt(cx, cy, 5.0, a + 180.0);
        b.push_str(&format!(
            r##"<path d="M{} {}L{} {}L{} {}L{} {}Z" fill="#1f2a4e"/><circle cx="{}" cy="{}" r="{}" fill="none" stroke="#1f2a4e" stroke-width="1"/>"##,
            f(bx),
            f(by),
            f(l0x),
            f(l0y),
            f(tx),
            f(ty),
            f(r0x),
            f(r0y),
            f(mx),
            f(my),
            f(w + 0.6)
        ));
    }
    b.push_str(&format!(
        r##"<circle cx="{x}" cy="{y}" r="2.3" fill="#1f2a4e"/><circle cx="{x}" cy="{y}" r=".8" fill="{BRASS_HI}"/>"##,
        x = f(cx),
        y = f(cy)
    ));
    // a faint reflection on the crystal
    let (a0x, a0y) = pt(cx, cy, rd - 1.5, 200.0);
    let (a1x, a1y) = pt(cx, cy, rd - 1.5, 268.0);
    let (b1x, b1y) = pt(cx, cy, rd - 7.0, 262.0);
    let (b0x, b0y) = pt(cx, cy, rd - 7.0, 206.0);
    b.push_str(&format!(
        r##"<path d="M{} {}A{} {} 0 0 1 {} {}L{} {}A{} {} 0 0 0 {} {}Z" fill="#fff" opacity=".22"/></g>"##,
        f(a0x),
        f(a0y),
        f(rd - 1.5),
        f(rd - 1.5),
        f(a1x),
        f(a1y),
        f(b1x),
        f(b1y),
        f(rd - 7.0),
        f(rd - 7.0),
        f(b0x),
        f(b0y)
    ));
}

// ───────────────────────── 12 Wine Glass ─────────────────────────

fn wine_glass(d: &mut String, b: &mut String) {
    let g = "translate(100 101)";
    let rim = -57.0f32;
    let curve = [(24.0f32, rim), (28.0, -45.0), (31.0, -25.0), (26.0, -11.0)];
    let bowl = sym_path(
        (0.0, rim),
        &[
            Seg::L(24.0, rim),
            Seg::C(28.0, -45.0, 31.0, -25.0, 26.0, -11.0),
            Seg::C(21.0, 1.0, 9.0, 6.0, 3.2, 8.0),
            Seg::L(0.0, 8.0),
        ],
    );
    let stem = "M-3.2 7C-2.2 20 -2.2 36 -3 47H3C2.2 36 2.2 20 3.2 7Z";
    // half width of the bowl at the wine level
    let level = -29.0f32;
    let mut hw = 26.0;
    for i in 0..=100 {
        let p = cubic(curve, i as f32 / 100.0);
        if p.1 >= level {
            hw = p.0;
            break;
        }
    }
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{bowl}" opacity=".5"/><path d="{stem}"/><ellipse cy="50" rx="27" ry="6"/></g>"##
        ),
        0.9,
    );
    d.push_str(&format!(
        r##"<clipPath id="cw"><path d="{bowl}"/></clipPath>"##
    ));
    d.push_str(&rad(
        "wn",
        0.62,
        0.72,
        0.75,
        &[
            (0.0, "#d0384a"),
            (0.35, "#8e1426"),
            (0.8, "#4a0612"),
            (1.0, "#2a0208"),
        ],
    ));
    d.push_str(&lin(
        "ws",
        0.0,
        0.0,
        1.0,
        0.0,
        &[(0.0, "#5a0a18"), (0.5, "#a42234"), (1.0, "#6a0e1e")],
    ));
    d.push_str(&glow(
        "ft",
        &[(0.0, "#ff8a8a", 0.35), (1.0, "#ff8a8a", 0.0)],
    ));
    let gl = "#eef6f2";
    b.push_str(&format!(
        r##"<g transform="{g}"><ellipse cy="50" rx="27" ry="6" fill="{gl}" fill-opacity=".1" stroke="{gl}" stroke-width="1.2" stroke-opacity=".6"/><ellipse cx="2" cy="50.5" rx="12" ry="3" fill="url(#ft)"/><path d="M-24 49Q-16 46 -6 45.6M8 54.8Q18 54 24 51.6" fill="none" stroke="#fff" stroke-width="1" stroke-linecap="round" opacity=".55"/><path d="{stem}" fill="{gl}" fill-opacity=".14" stroke="{gl}" stroke-width=".8" stroke-opacity=".55"/><path d="M-1 10V44" stroke="#fff" stroke-width=".8" opacity=".6"/><path d="M-6 46.6Q0 45 6 46.6" fill="none" stroke="{gl}" stroke-width="1" opacity=".6"/>"##
    ));
    // the wine
    b.push_str(&format!(
        r##"<g clip-path="url(#cw)"><rect x="-32" y="{}" width="64" height="40" fill="url(#wn)"/></g><ellipse cy="{}" rx="{}" ry="3.6" fill="url(#ws)" stroke="#d04a5a" stroke-width=".6" stroke-opacity=".6"/><path d="M{} {}Q0 {} {} {}" fill="none" stroke="#ff9aa4" stroke-width=".9" opacity=".55"/><path d="M14 -18Q18 -12 16 -5" fill="none" stroke="#ff7a86" stroke-width="2" stroke-linecap="round" opacity=".35"/>"##,
        f(level),
        f(level),
        f(hw - 0.5),
        f(-hw + 4.0),
        f(level + 1.6),
        f(level + 4.2),
        f(hw - 4.0),
        f(level + 1.6),
    ));
    // the glass bowl: faint body, edges and reflections
    b.push_str(&format!(
        r##"<path d="{bowl}" fill="{gl}" fill-opacity=".07" stroke="{gl}" stroke-width="1.3" stroke-opacity=".6"/><ellipse cy="{}" rx="24" ry="3.4" fill="{gl}" fill-opacity=".06" stroke="{gl}" stroke-width="1.1" stroke-opacity=".8"/><path d="M-19.5 -50C-23 -38 -23.4 -24 -18 -13" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".5"/><path d="M-13.5 -52C-15.4 -46 -15.6 -41 -15 -37" fill="none" stroke="#fff" stroke-width="1.1" stroke-linecap="round" opacity=".45"/><path d="M22 -47C24.4 -39 24.6 -31 22.6 -24" fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="round" opacity=".4"/><path d="M-10 -55.6Q0 -54.4 10 -55.6" fill="none" stroke="#fff" stroke-width=".8" opacity=".7"/></g>"##,
        f(rim)
    ));
}

// ───────────────────────── 13 Card-Room Lamp ─────────────────────────

fn lamp(d: &mut String, b: &mut String) {
    let m = GOLD;
    let g = "translate(100 99) scale(1.08)";
    let shade = "M-47 -15C-48.5 -22 -47.5 -32 -42 -37.5C-36 -42.5 -20 -44.5 0 -44.5C20 -44.5 36 -42.5 42 -37.5C47.5 -32 48.5 -22 47 -15Z";
    let base = sym_path(
        (0.0, 31.0),
        &[
            Seg::L(7.0, 31.0),
            Seg::C(16.0, 32.0, 27.0, 36.0, 31.0, 42.0),
            Seg::L(33.0, 47.0),
            Seg::C(28.0, 50.5, 15.0, 51.5, 0.0, 51.5),
        ],
    );
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{shade}"/><rect x="-48" y="-17" width="96" height="4.4" rx="2"/><rect x="-2.8" y="-14" width="5.6" height="46"/><path d="{base}"/></g>"##
        ),
        1.0,
    );
    d.push_str(&lin(
        "gs",
        0.0,
        0.0,
        0.0,
        1.0,
        &[
            (0.0, "#0a2e1e"),
            (0.22, "#1a6040"),
            (0.42, "#4aa478"),
            (0.5, "#2c8058"),
            (0.8, "#135438"),
            (1.0, "#2a7a52"),
        ],
    ));
    d.push_str(&glow(
        "lg",
        &[
            (0.0, "#fff2c8", 0.95),
            (0.45, "#ffd98a", 0.55),
            (1.0, "#ffc860", 0.0),
        ],
    ));
    d.push_str(&glow(
        "pool",
        &[
            (0.0, "#ffd98a", 0.34),
            (0.6, "#ffc860", 0.12),
            (1.0, "#ffc860", 0.0),
        ],
    ));
    d.push_str(&cyl("bs", &m));
    d.push_str(&bar("rimb", &m));
    d.push_str(&bead_grad("bd", &m));
    b.push_str(&format!(
        r##"<g transform="{g}"><ellipse cy="10" rx="56" ry="42" fill="url(#pool)"/>"##
    ));
    // base and stem
    b.push_str(&format!(
        r##"<path d="{base}" fill="url(#bs)" stroke="{l}" stroke-width="1"/><path d="M-31 42.4Q0 48.6 31 42.4" fill="none" stroke="{l}" stroke-width=".9" opacity=".8"/><path d="M-30 41.2Q0 47.4 30 41.2" fill="none" stroke="{h}" stroke-width=".8" opacity=".7"/><path d="M-26 37Q0 31 26 37" fill="none" stroke="#ffe8a8" stroke-width="1.8" stroke-linecap="round" opacity=".55"/><rect x="-2.8" y="-14" width="5.6" height="46" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><ellipse cy="4" rx="5.4" ry="2.6" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><ellipse cy="30.5" rx="7.4" ry="2.4" fill="url(#bs)" stroke="{l}" stroke-width=".8"/>"##,
        l = m.line,
        h = m.hi
    ));
    // pull chain
    let mut beads_s = String::new();
    let mut y = -12.0;
    while y < 6.0 {
        beads_s.push_str(&format!(r##"<circle cx="27" cy="{}" r=".85"/>"##, f(y)));
        y += 2.1;
    }
    b.push_str(&format!(
        r##"<g fill="{BRASS}" stroke="{BRASS_LINE}" stroke-width=".3">{beads_s}</g><path d="M27 6C29.4 8 29.6 11.5 27 13.4C24.4 11.5 24.6 8 27 6Z" fill="url(#bs)" stroke="{BRASS_LINE}" stroke-width=".6"/>"##
    ));
    // the light under the shade
    b.push_str(r##"<ellipse cy="-11" rx="44" ry="11" fill="url(#lg)"/>"##);
    // green glass shade with a brass rim and finial
    b.push_str(&format!(
        r##"<path d="{shade}" fill="url(#gs)" stroke="#06200f" stroke-width="1"/><path d="M-44 -17C-45.5 -23 -45 -31 -40 -35.8" fill="none" stroke="#8ad8a8" stroke-width="1.6" stroke-linecap="round" opacity=".35"/><path d="M-38 -32H38" stroke="#e6fff0" stroke-width="1.4" stroke-linecap="round" opacity=".5"/><path d="M-30 -36.6Q0 -39 30 -36.6" fill="none" stroke="#e6fff0" stroke-width=".7" opacity=".3"/><path d="M-44 -18.6H44" stroke="#9af0b8" stroke-width="2" opacity=".45"/><rect x="-48" y="-17" width="96" height="4.4" rx="2" fill="url(#rimb)" stroke="{l}" stroke-width=".8"/><path d="M-46 -16H46" stroke="{h}" stroke-width=".6" opacity=".8"/><path d="M-4 -44.5Q-4 -49 0 -49Q4 -49 4 -44.5Z" fill="url(#bs)" stroke="{l}" stroke-width=".7"/><circle cy="-50.5" r="2.4" fill="url(#bd)" stroke="{l}" stroke-width=".6"/><circle cx="-47.4" cy="-14.8" r="2.4" fill="url(#bd)" stroke="{l}" stroke-width=".6"/><circle cx="47.4" cy="-14.8" r="2.4" fill="url(#bd)" stroke="{l}" stroke-width=".6"/></g>"##,
        l = m.line,
        h = m.hi
    ));
}

// ───────────────────────── 14 Card Case ─────────────────────────

fn card_case(d: &mut String, b: &mut String) {
    let m = GOLD;
    card_def(d, 52.0, 80.0);
    let g = "translate(96 95.7) rotate(-8) scale(.97)";
    let front = "M-28 -14H-10A10 10 0 0 0 10 -14H28V60H-28Z";
    let side = "M28 -14L35 -19V55L28 60Z";
    let flap = "M-24 -17L-20 -38Q-19 -41 -15 -41H23Q27 -41 28 -38L32 -17Z";
    let card = |x: f32, top: f32, r: f32| {
        format!(
            "translate({} {}) rotate({}) translate(0 40)",
            f(x),
            f(top),
            f(r)
        )
    };
    let cards = [
        (4.0f32, -50.0f32, 7.0f32),
        (-2.0, -48.0, -4.0),
        (1.0, -43.0, 1.0),
    ];
    let mut sil =
        format!(r##"<g transform="{g}"><path d="{front}"/><path d="{side}"/><path d="{flap}"/>"##);
    for (x, t, r) in cards {
        sil.push_str(&format!(
            r##"<use href="#cs" transform="{}"/>"##,
            card(x, t, r)
        ));
    }
    sil.push_str("</g>");
    cast(d, b, &sil, 1.0);
    d.push_str(&lin(
        "bx",
        0.0,
        0.0,
        0.3,
        1.0,
        &[(0.0, "#34508a"), (0.5, "#1e3262"), (1.0, "#111d3c")],
    ));
    d.push_str(&lin(
        "bs2",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#182850"), (1.0, "#0a1228")],
    ));
    d.push_str(&lin(
        "fl",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#bdb398"), (1.0, "#ebe2cc")],
    ));
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&fold_grads("pt", &m));
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // the open flap (inside face), the dark mouth of the box, the cards
    b.push_str(&format!(
        r##"<path d="{flap}" fill="url(#fl)" stroke="#6a604c" stroke-width=".7"/><path d="M-18 -37H26" stroke="#8a806a" stroke-width=".6" opacity=".6"/><path d="M-28 -14L-24 -17H35L28 -14Z" fill="#0a0e1a"/>"##
    ));
    for (k, (x, t, r)) in cards.iter().enumerate() {
        if k > 0 {
            b.push_str(&format!(
                r##"<use href="#cs" fill="#000" opacity=".2" transform="translate(1.4 1.8) {}"/>"##,
                card(*x, *t, *r)
            ));
        }
        b.push_str(&format!(
            r##"<use href="#cd" transform="{}"/>"##,
            card(*x, *t, *r)
        ));
    }
    // shadow of the front panel's edge on the cards, then the side and front panels
    let border = "M-24.5 -10.5H-13.6A13.6 13.6 0 0 0 13.6 -10.5H24.5V56.5H-24.5Z";
    let inner = "M-22 -8H-16A16 16 0 0 0 16 -8H22V54H-22Z";
    b.push_str(&format!(
        r##"<path d="M-28 -14H-10A10 10 0 0 0 10 -14H28V-10H-28Z" fill="#000" opacity=".3" transform="translate(0 -3)"/><path d="{side}" fill="url(#bs2)" stroke="#060a16" stroke-width=".8"/><path d="M28.6 -12.6L34.4 -16.6M28.6 57.6L34.4 53.6" stroke="{BRASS}" stroke-width=".7" opacity=".8"/><path d="{front}" fill="url(#bx)" stroke="#060a16" stroke-width=".9"/><path d="{border}" fill="none" stroke="{BRASS_LINE}" stroke-width="2.1"/><path d="{border}" fill="none" stroke="{BRASS}" stroke-width="1.1"/><path d="{inner}" fill="none" stroke="{BRASS}" stroke-width=".5" opacity=".8"/><path d="M-28 -14H-10A10 10 0 0 0 10 -14H28" fill="none" stroke="#6a82b8" stroke-width=".8" opacity=".7"/><ellipse cy="28" rx="15" ry="18.5" fill="none" stroke="{BRASS}" stroke-width=".6" opacity=".85"/><path d="M-12 46.5H12M-8 49H8" stroke="{BRASS}" stroke-width=".6" opacity=".7"/>"##
    ));
    b.push_str(&format!(
        r##"<g transform="translate(0 28)">{}</g>"##,
        small_coin(12.5)
    ));
    for (x, y) in [
        (-24.5f32, -10.5f32),
        (24.5, -10.5),
        (-24.5, 56.5),
        (24.5, 56.5),
    ] {
        b.push_str(&format!(r##"<path d="M{} {}l2.2 2.2l-2.2 2.2l-2.2 -2.2Z" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".4"/>"##, f(x), f(y - 2.2)));
    }
    b.push_str("</g>");
}

// ───────────────────────── 15 Candlestick ─────────────────────────

fn candlestick(d: &mut String, b: &mut String) {
    let m = GOLD;
    let g = "translate(100 104) scale(.98)";
    let foot = sym_path(
        (0.0, 30.0),
        &[
            Seg::L(7.0, 30.0),
            Seg::C(9.0, 38.0, 24.0, 40.0, 30.0, 44.0),
            Seg::L(31.0, 48.0),
            Seg::C(28.0, 52.0, 15.0, 53.0, 0.0, 53.0),
        ],
    );
    let stem = sym_path(
        (0.0, -9.0),
        &[
            Seg::L(4.8, -9.0),
            Seg::L(4.4, 0.0),
            Seg::C(10.0, 1.0, 10.0, 10.0, 4.6, 11.0),
            Seg::L(5.2, 18.0),
            Seg::C(12.5, 19.0, 13.5, 28.0, 6.5, 30.0),
            Seg::L(0.0, 30.0),
        ],
    );
    let flame = "M0 -71C3.4 -64 6.4 -58 6 -53.4C5.5 -49.4 3 -47.4 0 -47.4C-3 -47.4 -5.5 -49.4 -6 -53.4C-6.4 -58 -3.4 -64 0 -71Z";
    cast(
        d,
        b,
        &format!(
            r##"<g transform="{g}"><path d="{foot}"/><path d="{stem}"/><ellipse cy="-9" rx="21" ry="5"/><rect x="-9" y="-23" width="18" height="13"/><rect x="-8" y="-46" width="16" height="24"/></g>"##
        ),
        1.0,
    );
    d.push_str(&radu(
        "hl",
        0.0,
        -55.0,
        44.0,
        &[
            (0.0, "#fff0c0", 0.66),
            (0.18, "#ffd27a", 0.34),
            (0.45, "#ffc060", 0.09),
            (1.0, "#ffc060", 0.0),
        ],
    ));
    d.push_str(&cyl("bs", &m));
    d.push_str(&lin(
        "cdl",
        0.0,
        0.0,
        1.0,
        0.0,
        &[
            (0.0, "#d8caa4"),
            (0.3, "#fffaec"),
            (0.6, "#f0e6cc"),
            (1.0, "#b8a880"),
        ],
    ));
    d.push_str(&glow(
        "fl",
        &[
            (0.0, "#fffdf0", 1.0),
            (0.45, "#ffe08a", 1.0),
            (0.8, "#f0a040", 0.95),
            (1.0, "#d06020", 0.85),
        ],
    ));
    let l = m.line;
    b.push_str(&format!(
        r##"<g transform="{g}"><circle cy="-55" r="44" fill="url(#hl)"/>"##
    ));
    // foot and baluster stem
    b.push_str(&format!(
        r##"<path d="{foot}" fill="url(#bs)" stroke="{l}" stroke-width="1"/><path d="M-30 44.6Q0 50.6 30 44.6" fill="none" stroke="{l}" stroke-width=".9" opacity=".8"/><path d="M-29 43.4Q0 49.4 29 43.4" fill="none" stroke="{h}" stroke-width=".7" opacity=".7"/><path d="M-9.4 35.6C-14 38.8 -20 40.6 -25 42.2" fill="none" stroke="#ffe8b0" stroke-width="1.5" stroke-linecap="round" opacity=".55"/><path d="{stem}" fill="url(#bs)" stroke="{l}" stroke-width="1"/><ellipse cy="30" rx="9" ry="2.8" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><path d="M-7.4 5.5Q0 7.5 7.4 5.5M-10.4 24Q0 26.5 10.4 24" fill="none" stroke="{l}" stroke-width=".8" opacity=".7"/><path d="M-6 2.6Q-4 1.6 -2 1.4M-8.4 20.6Q-6 19.6 -3 19.4" fill="none" stroke="#fff0c0" stroke-width="1" stroke-linecap="round" opacity=".7"/>"##,
        h = m.hi
    ));
    // drip pan, socket, candle
    b.push_str(&format!(
        r##"<ellipse cy="-8.6" rx="21" ry="5" fill="url(#bs)" stroke="{l}" stroke-width="1"/><ellipse cy="-10.4" rx="20" ry="4.2" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><ellipse cy="-10.6" rx="15" ry="2.9" fill="{}" stroke="{l}" stroke-width=".6"/><path d="M-18 -11.8Q0 -15.8 18 -11.8" fill="none" stroke="#ffeab8" stroke-width="1" opacity=".7"/><rect x="-9" y="-23" width="18" height="13" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><ellipse cy="-23" rx="10.6" ry="2.6" fill="url(#bs)" stroke="{l}" stroke-width=".8"/><path d="M-9.6 -23.8Q0 -26.6 9.6 -23.8" fill="none" stroke="#fff0c0" stroke-width=".8" opacity=".8"/><rect x="-8" y="-46" width="16" height="23.4" fill="url(#cdl)" stroke="#8a7a58" stroke-width=".6"/><path d="M-8 -46V-37.5Q-8 -35.2 -6.3 -35.2Q-4.6 -35.2 -4.6 -37.5V-44Q-2.4 -45 0 -45" fill="#fffaee" stroke="#a8987a" stroke-width=".4"/><path d="M5 -45.6V-41.5Q5 -40 6 -40Q7 -40 7 -41.5V-45.6Z" fill="#fffaee" stroke="#a8987a" stroke-width=".4"/><rect x="-8" y="-46" width="16" height="11" fill="#ffd890" opacity=".24"/><ellipse cy="-46" rx="8" ry="2" fill="#fff6dc" stroke="#a8987a" stroke-width=".5"/>"##,
        mix(m.lo, m.mid, 0.4)
    ));
    // wick and flame
    b.push_str(&format!(
        r##"<path d="M0 -46V-49.6" stroke="#2a1c10" stroke-width="1.2" stroke-linecap="round"/><path d="{flame}" fill="url(#fl)"/><path d="M0 -62C1.9 -57.6 2.8 -54.4 2.6 -52.2C2.4 -50.4 1.2 -49.6 0 -49.6C-1.2 -49.6 -2.4 -50.4 -2.6 -52.2C-2.8 -54.4 -1.9 -57.6 0 -62Z" fill="#fffef6" opacity=".85"/><ellipse cy="-48.8" rx="2.8" ry="1.5" fill="#5a78d8" opacity=".35"/></g>"##
    ));
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    /// The bare field and hairline of avatar `id`, without the object.
    fn field_only(id: u16) -> String {
        let (e, tex) = super::FIELDS[id as usize];
        let (mut d, mut b) = (String::new(), String::new());
        super::field(&mut d, &mut b, e, tex);
        super::hairline(&mut b);
        crate::doc(200, 200, &format!("<defs>{d}</defs>{b}"))
    }

    #[test]
    fn objects_stay_clear_of_the_frame_ring() {
        for id in 0..crate::AVATAR_COUNT {
            let a = render(&super::svg(id), 200, 200);
            let z = render(&field_only(id), 200, 200);
            let mut far = 0.0f32;
            for y in 0..200u32 {
                for x in 0..200u32 {
                    let (p, q) = (a.pixel(x, y).unwrap(), z.pixel(x, y).unwrap());
                    let diff = (p.red() as i32 - q.red() as i32).abs()
                        + (p.green() as i32 - q.green() as i32).abs()
                        + (p.blue() as i32 - q.blue() as i32).abs();
                    if diff > 60 {
                        let (dx, dy) = (x as f32 + 0.5 - 100.0, y as f32 + 0.5 - 100.0);
                        far = far.max((dx * dx + dy * dy).sqrt());
                    }
                }
            }
            if std::env::var("AVATAR_EXTENT").is_ok() {
                println!(
                    "avatar {id} ({}): object reaches radius {far:.1}",
                    super::NAMES[id as usize]
                );
            }
            assert!(
                far < 70.0,
                "avatar {id} reaches radius {far} (the frame covers 78 and up)"
            );
        }
    }

    #[test]
    fn every_avatar_is_a_clean_opaque_disc() {
        let mut seen = std::collections::HashSet::new();
        for id in 0..crate::AVATAR_COUNT {
            let name = format!("avatar {id} ({})", super::NAMES[id as usize]);
            let s = super::svg(id);
            check(&name, &s, 40_000);
            assert!(seen.insert(s.clone()), "{name} repeats another avatar");
            let pm = render(&s, 200, 200);
            for (x, y) in [(0, 0), (199, 0), (0, 199), (199, 199), (14, 14), (185, 185)] {
                assert_eq!(
                    pm.pixel(x, y).unwrap().alpha(),
                    0,
                    "{name} corner ({x}, {y})"
                );
            }
            for r in [0.0f32, 20.0, 45.0, 64.0, 76.0] {
                for a in 0..24 {
                    let t = (a as f32 * 15.0 + 7.0).to_radians();
                    let (x, y) = (100.0 + r * t.cos(), 100.0 + r * t.sin());
                    assert_eq!(
                        pm.pixel(x as u32, y as u32).unwrap().alpha(),
                        255,
                        "{name} not opaque at r {r}, angle {a}"
                    );
                }
            }
        }
    }
}
