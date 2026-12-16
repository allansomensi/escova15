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
//! 14 Card Case, 15 Candlestick, then the game's places and its history: 16 Cornicello (the
//! Neapolitan lucky horn), 17 Chimarrão (the gourd and bombilla of southern Brazil and the River
//! Plate), 18 Espresso, 19 Mandolin, 20 Carnival Mask, 21 Hourglass, 22 Gramophone, 23 Rose.
use crate::kit::{f, poly};
use crate::leagues::{
    bead_grad, beads, club, crown_detail, crown_paths, crown_velvet, cubic, fold_grads, lin, lin_u, metal_grad, metal_grad_rev, mix,
    pt, rad, ring, rosette, sym_path, Metal, Seg, GOLD,
};
use crate::palette::*;

/// English names, by id.
pub const NAMES: [&str; crate::AVATAR_COUNT as usize] = [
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
    "Cornicello",
    "Chimarrão",
    "Espresso",
    "Mandolin",
    "Carnival Mask",
    "Hourglass",
    "Gramophone",
    "Rose",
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
const FIELDS: [(&str, Tex); crate::AVATAR_COUNT as usize] = [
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
    ("#16403c", Tex::Damask),  // Cornicello: pine
    ("#1f3552", Tex::Rosette), // Chimarrão: steel blue
    ("#1d4672", Tex::Engine),  // Espresso: Naples blue
    ("#4a1a1a", Tex::Linen),   // Mandolin: oxblood
    ("#2a1842", Tex::Damask),  // Carnival Mask: violet
    ("#223a48", Tex::Engine),  // Hourglass: slate teal
    ("#2c2a3a", Tex::Sunray),  // Gramophone: graphite
    ("#e6dac2", Tex::Damask),  // Rose: ivory
];

pub fn svg(id: u16) -> String {
    let i = (id % crate::AVATAR_COUNT) as usize;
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
        15 => candlestick(&mut d, &mut b),
        16 => cornicello(&mut d, &mut b),
        17 => chimarrao(&mut d, &mut b),
        18 => espresso(&mut d, &mut b),
        19 => mandolin(&mut d, &mut b),
        20 => carnival_mask(&mut d, &mut b),
        21 => hourglass(&mut d, &mut b),
        22 => gramophone(&mut d, &mut b),
        _ => rose(&mut d, &mut b),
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
                format!(r##"<stop offset="{}" stop-color="{c}" stop-opacity="{}"/>"##, f(o), f(a))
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
    lin(id, 0.0, 0.0, 1.0, 0.0, &[(0.0, &mix(m.lo, m.mid, 0.45)), (0.24, m.hi), (0.5, m.mid), (0.84, m.lo), (1.0, &mix(m.lo, m.mid, 0.5))])
}

/// Vertical shading of a horizontal bar (bounding-box units), lit from above.
fn bar(id: &str, m: &Metal) -> String {
    lin(id, 0.0, 0.0, 0.0, 1.0, &[(0.0, m.hi), (0.45, m.mid), (0.85, m.lo), (1.0, &mix(m.lo, m.mid, 0.4))])
}

/// Soft cast shadow of the silhouette `sil` (shapes without fill, already placed), lit from the
/// top left: a few offset copies of fading opacity, no filter. `k` scales the darkness.
fn cast(d: &mut String, b: &mut String, sil: &str, k: f32) {
    d.push_str(&format!(r##"<g id="sil">{sil}</g>"##));
    for (dx, dy, op) in [(1.0f32, 1.5f32, 0.2f32), (2.2, 3.4, 0.14), (3.8, 5.8, 0.09), (5.8, 8.4, 0.05)] {
        b.push_str(&format!(
            r##"<use href="#sil" fill="#000" opacity="{}" transform="translate({} {})"/>"##,
            f(op * k),
            f(dx),
            f(dy)
        ));
    }
}

pub(crate) fn lum(c: &str) -> f32 {
    let v = u32::from_str_radix(&c[1..7], 16).unwrap_or(0);
    let (r, g, b) = ((v >> 16) & 255, (v >> 8) & 255, v & 255);
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

/// The enamel field: full disc, light behind the object, darker edge, quiet texture.
pub(crate) fn field(d: &mut String, b: &mut String, e: &str, tex: Tex) {
    let light = lum(e) > 0.5;
    let (hi, lo, ink) = if light {
        (mix(e, "#ffffff", 0.45), mix(e, "#4a3418", 0.5), mix(e, "#3a2810", 0.6))
    } else {
        (mix(e, "#ffffff", 0.16), mix(e, "#000000", 0.62), mix(e, "#ffffff", 0.55))
    };
    let edge = mix(e, &lo, 0.55);
    d.push_str(&radu("fd", 100.0, 94.0, 106.0, &[(0.0, &hi, 1.0), (0.5, e, 1.0), (0.82, &edge, 1.0), (1.0, &lo, 1.0)]));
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
            b.push_str(&format!(r##"<path d="{p}" stroke="{ink}" stroke-width=".55" opacity="{}"/>"##, f(op)));
        }
        Tex::Rosette => {
            b.push_str(&format!(r##"<g fill="none" stroke="{ink}" stroke-width=".5" opacity="{}">"##, f(op)));
            for i in 0..40 {
                let (x, y) = pt(100.0, 100.0, 47.0, i as f32 * 9.0);
                b.push_str(&format!(r##"<circle cx="{}" cy="{}" r="52"/>"##, f(x), f(y)));
            }
            b.push_str("</g>");
        }
        Tex::Engine => {
            b.push_str(&format!(r##"<g fill="none" stroke="{ink}" stroke-width=".5" opacity="{}">"##, f(op)));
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
            b.push_str(&format!(r##"<circle cx="100" cy="100" r="100" fill="url(#dm)" opacity="{}"/>"##, f(op * 0.85)));
        }
        Tex::Linen => {
            d.push_str(&format!(
                r##"<pattern id="ln" patternUnits="userSpaceOnUse" width="3" height="3"><path d="M0 .75H3M.75 0V3" stroke="{ink}" stroke-width=".55"/><path d="M0 2.25H3" stroke="{ink}" stroke-width=".3"/></pattern>"##
            ));
            b.push_str(&format!(r##"<circle cx="100" cy="100" r="100" fill="url(#ln)" opacity="{}"/>"##, f(op * 0.85)));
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

const WOOD: Metal = Metal { hi: "#e9c48c", mid: "#a06a3a", lo: "#5e3a1c", line: "#2c180a", deep: "#1a0e06" };
const PEARL: Metal = Metal { hi: "#ffffff", mid: "#e8e2d4", lo: "#9c9484", line: "#5a5448", deep: "#3a362e" };
const STEEL: Metal = Metal { hi: "#f6f7f5", mid: "#b9bdc5", lo: "#5d636e", line: "#2e323a", deep: "#1e2127" };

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
    d.push_str(&lin("st", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#6e4e1c"), (0.22, "#ecd48c"), (0.5, "#cfa955"), (0.82, "#8a6626"), (1.0, "#5e4418")]));
    d.push_str(&lin("wd", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#3a2010"), (0.28, "#c48c54"), (0.52, "#94602f"), (0.85, "#4a2a14"), (1.0, "#5a3418")]));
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
        let s = format!("M{} 2Q{} 30 {} {}", f(x0), f((x0 + x1) / 2.0), f(x1), f(bottom(x1) - 0.6));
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
        rows.push_str(&format!("M{} {}Q0 {} {} {}", f(-w), f(y), f(y + 3.8), f(w), f(y)));
    }
    b.push_str(&format!(
        r##"<path d="{rows}" fill="none" stroke="#3e0a14" stroke-width="2.8" stroke-dasharray="3 1.7"/><path d="{rows}" fill="none" stroke="#b03a46" stroke-width="1.2" stroke-dasharray="3 1.7"/>"##
    ));
    // the wire-bound neck
    b.push_str(&format!(r##"<path d="{neck}" fill="url(#st)" stroke="#5a4016" stroke-width=".8"/>"##));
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
    d.push_str(&lin("iv", 0.0, 0.0, 0.5, 1.0, &[(0.0, "#fbf6e8"), (1.0, "#e2d3b0")]));
    d.push_str(&lin("rd", 0.0, 0.0, 0.4, 1.0, &[(0.0, "#962838"), (1.0, "#5a1220")]));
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
    let rect = |k: f32, rx: f32| format!(r##"x="{}" y="{}" width="{}" height="{}" rx="{}""##, f(x + k), f(y + k), f(w - 2.0 * k), f(h - 2.0 * k), f(rx));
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
    let sil: String = rots.iter().map(|r| format!(r##"<use href="#cs" transform="{}"/>"##, tr(*r))).collect();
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
    d.push_str(&radu("ry", 100.0, 100.0, 73.0, &[(0.3, BRASS_HI, 0.95), (0.72, BRASS, 0.6), (1.0, BRASS, 0.0)]));
    let mut p = String::new();
    for i in 0..36 {
        let a = i as f32 * 10.0 - 90.0;
        let (len, half) = if i % 2 == 0 { (73.0, 4.6) } else { (61.0, 3.2) };
        p.push_str(&poly(&[pt(100.0, 100.0, 18.0, a - half), pt(100.0, 100.0, len, a), pt(100.0, 100.0, 18.0, a + half)]));
    }
    b.push_str(&format!(r##"<path d="{p}" fill="url(#ry)"/>"##));
    let g = "translate(100 101) rotate(-8)";
    let (w, h) = (68.0f32, 104.0f32);
    let rect = |k: f32, rx: f32| format!(r##"x="{}" y="{}" width="{}" height="{}" rx="{}""##, f(-w / 2.0 + k), f(-h / 2.0 + k), f(w - 2.0 * k), f(h - 2.0 * k), f(rx));
    cast(d, b, &format!(r##"<g transform="{g}"><rect {}/></g>"##, rect(0.0, 4.5)), 1.1);
    d.push_str(&lin("iv", 0.0, 0.0, 0.5, 1.0, &[(0.0, "#fcf8ec"), (1.0, "#e8dbbc")]));
    d.push_str(&lin("gl", 0.0, 0.0, 1.0, 1.0, &[(0.0, BRASS_HI), (0.3, BRASS), (0.5, "#f6e2a0"), (0.75, BRASS), (1.0, BRASS_LO)]));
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
    let edge = format!("M0 {}H{}A{} {} 0 0 1 {} {}H0Z", f(-r), f(t), f(rx), f(r), f(t), f(r));
    cast(d, b, &format!(r##"<g transform="{g}"><ellipse rx="{}" ry="{}"/><path d="{edge}"/></g>"##, f(rx), f(r)), 1.0);
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&metal_grad_rev("stp", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&fold_grads("pt", &m));
    d.push_str(&lin("fld", 0.2, 0.0, 0.8, 1.0, &[(0.0, &mix(m.lo, m.mid, 0.55)), (0.55, &mix(m.lo, m.mid, 0.25)), (1.0, &mix(m.lo, m.mid, 0.6))]));
    d.push_str(&lin("edg", 0.0, 0.0, 0.0, 1.0, &[(0.0, m.mid), (0.25, m.hi), (0.6, m.lo), (1.0, m.deep)]));
    b.push_str(&format!(r##"<g transform="{g}"><path d="{edge}" fill="url(#edg)" stroke="{}" stroke-width="1.2"/>"##, m.line));
    // milled edge
    let mut p = String::new();
    for k in 0..=36 {
        let a = (-87.5 + k as f32 * 5.0).to_radians();
        let (x, y) = (rx * a.cos(), r * a.sin());
        p.push_str(&format!("M{} {}h{}", f(x + 0.6), f(y), f(t - 0.8)));
    }
    b.push_str(&format!(r##"<path d="{p}" stroke="{}" stroke-width=".9" opacity=".6"/>"##, m.line));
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
    b.push_str(&format!(r##"<circle r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"##, f(r - 11.0), m.line));
    b.push_str(&format!(r##"<circle r="{}" fill="url(#fld)" stroke="{}" stroke-width=".8"/>"##, f(r - 13.8), m.line));
    let mut p = String::new();
    for i in 0..72 {
        let a = i as f32 * 5.0;
        let (x0, y0) = pt(0.0, 0.0, 9.0, a);
        let (x1, y1) = pt(0.0, 0.0, r - 14.5, a);
        p.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
    }
    b.push_str(&format!(r##"<path d="{p}" stroke="{}" stroke-width=".6" opacity=".3"/>"##, m.mid));
    b.push_str(&format!(
        r##"<path d="M{} -3A{} {} 0 0 1 {} -3" fill="none" stroke="#000" stroke-width="2.2" opacity=".3"/>"##,
        f(-(r - 15.0)),
        f(r - 15.0),
        f(r - 15.0),
        f(r - 15.0)
    ));
    b.push_str(&format!(r##"<g transform="translate(1.3 1.9)" opacity=".45">{}</g>"##, rosette(32.0, 20.0, "#000", "#000", "none", 0.0)));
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
    let bowl = sym_path((0.0, -56.0), &[Seg::L(34.0, -56.0), Seg::C(35.0, -30.0, 26.0, -10.0, 9.0, -5.0), Seg::L(0.0, -5.0)]);
    let stem = sym_path((0.0, 10.0), &[Seg::L(4.6, 10.0), Seg::C(3.8, 20.0, 3.8, 28.0, 5.2, 34.0), Seg::L(0.0, 34.0)]);
    let foot = sym_path(
        (0.0, 31.0),
        &[Seg::L(5.0, 31.0), Seg::C(9.0, 41.0, 25.0, 43.0, 31.0, 48.5), Seg::L(32.0, 53.0), Seg::C(30.0, 57.0, 16.0, 59.0, 0.0, 59.0)],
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
    d.push_str(&lin("gi", 0.0, 0.0, 1.0, 0.4, &[(0.0, m.lo), (0.6, &mix(m.lo, m.deep, 0.4)), (1.0, m.mid)]));
    d.push_str(&lin("en", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#c8343f"), (0.45, "#8e1626"), (1.0, "#4a0610")]));
    d.push_str(&rad("ek", 0.38, 0.32, 0.7, &[(0.0, "#d84a54"), (0.5, "#8e1626"), (1.0, "#4a0610")]));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&format!(r##"<clipPath id="cb"><path d="{bowl}"/></clipPath>"##));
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
    d.push_str(&lin_u("sl", -8.5, 0.0, 0.0, 0.0, &[(0.0, "#8e949e"), (0.4, STEEL.hi), (1.0, "#d4d8de")]));
    d.push_str(&lin_u("sr", 0.0, 0.0, 8.5, 0.0, &[(0.0, "#80868f"), (0.6, "#5a606b"), (1.0, "#8a909a")]));
    d.push_str(&bar("gg", &m));
    d.push_str(&metal_grad("gb", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&cyl("gp", &Metal { hi: "#7a5236", mid: "#4a2c1a", lo: "#24140a", line: "#140a04", deep: "#0a0502" }));
    d.push_str(&rad("rb", 0.38, 0.32, 0.7, &[(0.0, "#e05a64"), (0.5, "#9a1a2a"), (1.0, "#4a0610")]));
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
    d.push_str(&lin_u("wd", -20.0, 0.0, 20.0, 0.0, &[(0.0, "#5a3418"), (0.24, "#cf9a5e"), (0.48, "#9e6638"), (0.8, "#5a3418"), (1.0, "#43260f")]));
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
    cast(d, b, &format!(r##"<g transform="{g}">{}<path d="{velvet}"/></g>"##, crown_paths()), 1.0);
    d.push_str(&lin_u("cg", -45.0, -55.0, 40.0, 40.0, &[(0.0, m.hi), (0.5, m.mid), (1.0, &mix(m.mid, m.lo, 0.7))]));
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
    let bez = |t: f32| cubic([(10.0, -50.0), (32.0, -44.0), (47.0, -12.0), (42.0, 24.0)], t);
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
            grooves.push_str(&format!("M{} {}L{} {}", f(c.0 - nx * 0.5), f(c.1 - ny * 0.5), f(c.0 - nx * 9.0 + 1.0), f(c.1 - ny * 9.0 + 3.0)));
        }
        let o = ((a.0 + c.0) / 2.0 - nx * 11.0, (a.1 + c.1) / 2.0 - ny * 11.0);
        inner.push_str(&format!("{}{} {}", if i == 0 { 'M' } else { 'L' }, f(o.0), f(o.1)));
    }
    d.push_str("C40 36 41 47 45 58L-18 58C-15 44 -9 32 -5 23C-2 16 -5 10 -13 8C-21 7 -29 9 -35 8L-38 4.5L-44 5C-50 3 -52 -5 -47 -10C-38 -20 -22 -34 -10 -44C-6 -50 -3 -58 1 -66Z");
    let det = format!(
        r##"<path d="M-19 -27.5Q-14 -31 -9.5 -28Q-14 -25 -19 -27.5Z" fill="{l}"/><path d="M-45 -5.5Q-42 -9.5 -38.5 -7" fill="none" stroke="{l}" stroke-width="1.7" stroke-linecap="round"/><path d="M-3 -20C9 -12 9 3 -5 8" fill="none" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="M3 -59L8 -51" stroke="{l}" stroke-width="1.5" stroke-linecap="round"/><path d="{grooves}" stroke="{l}" stroke-width="1.3" stroke-linecap="round" opacity=".8"/><path d="{inner}C28 34 29 46 31 57" fill="none" stroke="{l}" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" opacity=".65"/><path d="M-46 -11C-37 -20 -22 -33 -9 -43C-5 -49 -2 -56 0 -61" fill="none" stroke="{h}" stroke-width="1.6" stroke-linecap="round" opacity=".75"/><path d="M-16 57C-13 44 -7 32 -3 24" fill="none" stroke="{h}" stroke-width="1.4" stroke-linecap="round" opacity=".7"/>"##
    );
    (d, det)
}

fn knight(d: &mut String, b: &mut String) {
    let m = Metal { hi: "#e8c890", mid: "#9a7240", lo: "#4e3418", line: "#2a1a0a", deep: "#1a1006" };
    let (head, det) = horse(m.line, m.hi);
    let x = |v: f32| f(13.5 + v);
    let collar = format!("M{} 56H{}Q{} 60 {} 64H{}Q{} 60 {} 56Z", x(-24.0), x(24.0), x(27.5), x(24.0), x(-24.0), x(-27.5), x(-24.0));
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
    cast(d, b, &format!(r##"<g transform="{g}"><path d="{head}"/><path d="{collar}"/><path d="{plinth}"/></g>"##), 0.8);
    d.push_str(&lin_u("hz", -45.0, -62.0, 42.0, 60.0, &[(0.0, m.hi), (0.45, m.mid), (1.0, &mix(m.lo, m.deep, 0.3))]));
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
    let hw = |t: f32| w * (std::f32::consts::PI * t.powf(0.7)).sin().max(0.0).powf(0.6) * (1.0 - 0.3 * t);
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
        let wob = if side > 0.0 { (i as f32 * 1.9).sin() } else { (i as f32 * 2.3).cos() };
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
            let seg = format!("M{} {}Q{} {} {} {}", f(p.0), f(p.1), f((c.0 + e.0) / 2.0), f((c.1 + e.1) / 2.0), f(e.0), f(e.1));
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
    let spine = [(30.0f32, 5.0f32), (44.0, -34.0), (6.0, -68.0), (-44.0, -44.0)];
    let (pl, la, sh) = plume(spine, 12.5, 46);
    let spine2 = [(34.0f32, 7.0f32), (56.0, -16.0), (52.0, -46.0), (28.0, -58.0)];
    let (p2, la2, sh2) = plume(spine2, 7.0, 30);
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{crown}"/><path d="{band}"/><path d="{pl}"/><path d="{p2}"/></g>"##),
        1.0,
    );
    d.push_str(&rad("vv", 0.38, 0.15, 0.85, &[(0.0, "#c03848"), (0.45, "#8a1a2c"), (1.0, "#3a0612")]));
    d.push_str(&lin("vb", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#2e040c"), (0.35, "#7a1424"), (0.6, "#6a1020"), (1.0, "#2e040c")]));
    d.push_str(&lin("pf", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#fffaf0"), (0.55, "#eee4cc"), (1.0, "#b8a888")]));
    d.push_str(&lin("pg", 0.0, 0.0, 1.0, 1.0, &[(0.0, BRASS_HI), (0.5, "#d8b46a"), (1.0, "#8a6a2a")]));
    d.push_str(&bead_grad("bd", &GOLD));
    d.push_str(&bead_grad("pl", &PEARL));
    d.push_str(&rad("gm", 0.38, 0.32, 0.7, &[(0.0, "#6ad0a8"), (0.5, "#1f7a5a"), (1.0, "#0a3a28")]));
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
    d.push_str(&lin("pp", 0.0, 0.0, 0.4, 1.0, &[(0.0, "#fcf8ea"), (1.0, "#e4d6b4")]));
    d.push_str(&lin("tp", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#a03a44"), (0.45, "#6e1a26"), (1.0, "#3a0810")]));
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
                ta.push_str(&format!("M{} {}L{} {}", f(x0 - 1.4), f(yc + 2.0), f(x0 + 8.4), f(yc - 2.2)));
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
    d.push_str(&lin("pk", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#4f8a6a"), (0.3, "#2a6048"), (0.36, "#1d4a36"), (0.66, "#143828"), (0.7, "#0e281c"), (1.0, "#0a1e15")]));
    d.push_str(&lin("pw", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#f0cc96"), (1.0, "#a87a48")]));
    d.push_str(&bar("pf", &GOLD));
    d.push_str(&lin("pe", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#c06a58"), (0.5, "#9a4a3a"), (1.0, "#5e2a1e")]));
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
    let segs = [[(cx - 9.0, top - 22.0), (-24.0, -62.0), (-50.0, -40.0), (-55.0, -8.0)], [(-55.0, -8.0), (-60.0, 22.0), (-46.0, 46.0), (-30.0, 52.0)]];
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
                    sil_links.push_str(&format!(r##"<circle cx="{}" cy="{}" r="2.4"/>"##, f(p.0), f(p.1)));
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
    d.push_str(&rad("dl", 0.42, 0.36, 0.72, &[(0.0, "#fdf9ee"), (0.7, "#f0e6cc"), (1.0, "#d6c8a4")]));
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
    b.push_str(&format!(r##"<circle cx="{}" cy="{}" r="{}" fill="url(#rim)" stroke="{}" stroke-width="1.4"/>"##, f(cx), f(cy), f(r), m.line));
    ring(b, cx, cy, r - 1.4, m.hi, 0.9, 0.75);
    b.push_str(&format!(r##"<circle cx="{}" cy="{}" r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"##, f(cx), f(cy), f(r - 4.6), m.line));
    let rd = r - 7.2;
    b.push_str(&format!(r##"<circle cx="{}" cy="{}" r="{}" fill="url(#dl)" stroke="{}" stroke-width=".8"/>"##, f(cx), f(cy), f(rd), m.line));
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
        &[Seg::L(24.0, rim), Seg::C(28.0, -45.0, 31.0, -25.0, 26.0, -11.0), Seg::C(21.0, 1.0, 9.0, 6.0, 3.2, 8.0), Seg::L(0.0, 8.0)],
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
        &format!(r##"<g transform="{g}"><path d="{bowl}" opacity=".5"/><path d="{stem}"/><ellipse cy="50" rx="27" ry="6"/></g>"##),
        0.9,
    );
    d.push_str(&format!(r##"<clipPath id="cw"><path d="{bowl}"/></clipPath>"##));
    d.push_str(&rad("wn", 0.62, 0.72, 0.75, &[(0.0, "#d0384a"), (0.35, "#8e1426"), (0.8, "#4a0612"), (1.0, "#2a0208")]));
    d.push_str(&lin("ws", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#5a0a18"), (0.5, "#a42234"), (1.0, "#6a0e1e")]));
    d.push_str(&glow("ft", &[(0.0, "#ff8a8a", 0.35), (1.0, "#ff8a8a", 0.0)]));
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
        &[Seg::L(7.0, 31.0), Seg::C(16.0, 32.0, 27.0, 36.0, 31.0, 42.0), Seg::L(33.0, 47.0), Seg::C(28.0, 50.5, 15.0, 51.5, 0.0, 51.5)],
    );
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{shade}"/><rect x="-48" y="-17" width="96" height="4.4" rx="2"/><rect x="-2.8" y="-14" width="5.6" height="46"/><path d="{base}"/></g>"##),
        1.0,
    );
    d.push_str(&lin(
        "gs",
        0.0,
        0.0,
        0.0,
        1.0,
        &[(0.0, "#0a2e1e"), (0.22, "#1a6040"), (0.42, "#4aa478"), (0.5, "#2c8058"), (0.8, "#135438"), (1.0, "#2a7a52")],
    ));
    d.push_str(&glow("lg", &[(0.0, "#fff2c8", 0.95), (0.45, "#ffd98a", 0.55), (1.0, "#ffc860", 0.0)]));
    d.push_str(&glow("pool", &[(0.0, "#ffd98a", 0.34), (0.6, "#ffc860", 0.12), (1.0, "#ffc860", 0.0)]));
    d.push_str(&cyl("bs", &m));
    d.push_str(&bar("rimb", &m));
    d.push_str(&bead_grad("bd", &m));
    b.push_str(&format!(r##"<g transform="{g}"><ellipse cy="10" rx="56" ry="42" fill="url(#pool)"/>"##));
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
    let card = |x: f32, top: f32, r: f32| format!("translate({} {}) rotate({}) translate(0 40)", f(x), f(top), f(r));
    let cards = [(4.0f32, -50.0f32, 7.0f32), (-2.0, -48.0, -4.0), (1.0, -43.0, 1.0)];
    let mut sil = format!(r##"<g transform="{g}"><path d="{front}"/><path d="{side}"/><path d="{flap}"/>"##);
    for (x, t, r) in cards {
        sil.push_str(&format!(r##"<use href="#cs" transform="{}"/>"##, card(x, t, r)));
    }
    sil.push_str("</g>");
    cast(d, b, &sil, 1.0);
    d.push_str(&lin("bx", 0.0, 0.0, 0.3, 1.0, &[(0.0, "#34508a"), (0.5, "#1e3262"), (1.0, "#111d3c")]));
    d.push_str(&lin("bs2", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#182850"), (1.0, "#0a1228")]));
    d.push_str(&lin("fl", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#bdb398"), (1.0, "#ebe2cc")]));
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
            b.push_str(&format!(r##"<use href="#cs" fill="#000" opacity=".2" transform="translate(1.4 1.8) {}"/>"##, card(*x, *t, *r)));
        }
        b.push_str(&format!(r##"<use href="#cd" transform="{}"/>"##, card(*x, *t, *r)));
    }
    // shadow of the front panel's edge on the cards, then the side and front panels
    let border = "M-24.5 -10.5H-13.6A13.6 13.6 0 0 0 13.6 -10.5H24.5V56.5H-24.5Z";
    let inner = "M-22 -8H-16A16 16 0 0 0 16 -8H22V54H-22Z";
    b.push_str(&format!(
        r##"<path d="M-28 -14H-10A10 10 0 0 0 10 -14H28V-10H-28Z" fill="#000" opacity=".3" transform="translate(0 -3)"/><path d="{side}" fill="url(#bs2)" stroke="#060a16" stroke-width=".8"/><path d="M28.6 -12.6L34.4 -16.6M28.6 57.6L34.4 53.6" stroke="{BRASS}" stroke-width=".7" opacity=".8"/><path d="{front}" fill="url(#bx)" stroke="#060a16" stroke-width=".9"/><path d="{border}" fill="none" stroke="{BRASS_LINE}" stroke-width="2.1"/><path d="{border}" fill="none" stroke="{BRASS}" stroke-width="1.1"/><path d="{inner}" fill="none" stroke="{BRASS}" stroke-width=".5" opacity=".8"/><path d="M-28 -14H-10A10 10 0 0 0 10 -14H28" fill="none" stroke="#6a82b8" stroke-width=".8" opacity=".7"/><ellipse cy="28" rx="15" ry="18.5" fill="none" stroke="{BRASS}" stroke-width=".6" opacity=".85"/><path d="M-12 46.5H12M-8 49H8" stroke="{BRASS}" stroke-width=".6" opacity=".7"/>"##
    ));
    b.push_str(&format!(r##"<g transform="translate(0 28)">{}</g>"##, small_coin(12.5)));
    for (x, y) in [(-24.5f32, -10.5f32), (24.5, -10.5), (-24.5, 56.5), (24.5, 56.5)] {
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
        &[Seg::L(7.0, 30.0), Seg::C(9.0, 38.0, 24.0, 40.0, 30.0, 44.0), Seg::L(31.0, 48.0), Seg::C(28.0, 52.0, 15.0, 53.0, 0.0, 53.0)],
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
    d.push_str(&radu("hl", 0.0, -55.0, 44.0, &[(0.0, "#fff0c0", 0.66), (0.18, "#ffd27a", 0.34), (0.45, "#ffc060", 0.09), (1.0, "#ffc060", 0.0)]));
    d.push_str(&cyl("bs", &m));
    d.push_str(&lin("cdl", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#d8caa4"), (0.3, "#fffaec"), (0.6, "#f0e6cc"), (1.0, "#b8a880")]));
    d.push_str(&glow("fl", &[(0.0, "#fffdf0", 1.0), (0.45, "#ffe08a", 1.0), (0.8, "#f0a040", 0.95), (1.0, "#d06020", 0.85)]));
    let l = m.line;
    b.push_str(&format!(r##"<g transform="{g}"><circle cy="-55" r="44" fill="url(#hl)"/>"##));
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

// ───────────────────────── 16 Cornicello ─────────────────────────

/// Outline of a tapering body along the cubic spine `s` (`w(t)` its half width at `t`), with the
/// spine points and normals: (outline, points, normals).
#[allow(clippy::type_complexity)]
fn tube(s: [(f32, f32); 4], n: usize, w: impl Fn(f32) -> f32) -> (String, Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let mut pts = Vec::with_capacity(n + 1);
    let mut nrm = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = cubic(s, (t - 0.01).max(0.0));
        let c = cubic(s, (t + 0.01).min(1.0));
        let (dx, dy) = (c.0 - a.0, c.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        pts.push(cubic(s, t));
        nrm.push((-dy / l, dx / l));
    }
    let side = |k: f32| -> Vec<(f32, f32)> { pts.iter().zip(&nrm).enumerate().map(|(i, (p, m))| (p.0 + m.0 * w(i as f32 / n as f32) * k, p.1 + m.1 * w(i as f32 / n as f32) * k)).collect() };
    let mut out = side(1.0);
    let mut back = side(-1.0);
    back.reverse();
    out.extend(back);
    (poly(&out), pts, nrm)
}

/// A line along a tube at `k` times its half width, from `t0` to `t1`.
fn along(pts: &[(f32, f32)], nrm: &[(f32, f32)], w: impl Fn(f32) -> f32, k: f32, t0: f32, t1: f32) -> String {
    let n = pts.len() - 1;
    let (i0, i1) = ((t0 * n as f32) as usize, (t1 * n as f32) as usize);
    let mut s = String::new();
    for i in i0..=i1.min(n) {
        let ww = w(i as f32 / n as f32) * k;
        let (x, y) = (pts[i].0 + nrm[i].0 * ww, pts[i].1 + nrm[i].1 * ww);
        s.push_str(&format!("{}{} {}", if i == i0 { 'M' } else { 'L' }, f(x), f(y)));
    }
    s
}

fn cornicello(d: &mut String, b: &mut String) {
    let spine = [(114.0f32, 64.0f32), (131.0, 100.0), (110.0, 138.0), (70.0, 140.0)];
    let w = |t: f32| 15.0 * (1.0 - t).powf(0.78) + 0.35;
    let (horn, pts, nrm) = tube(spine, 44, w);
    let cap = "translate(114 64) rotate(-25)";
    let cap_body = "M-15 3.4L-13 -8.6Q0 -11.8 13 -8.6L15 3.4Q0 6.8 -15 3.4Z";
    cast(
        d,
        b,
        &format!(r##"<path d="{horn}"/><g transform="{cap}"><path d="{cap_body}"/><circle cy="-16" r="4.8" fill="none" stroke="#000" stroke-width="2.6"/></g>"##),
        1.0,
    );
    d.push_str(&lin_u("co", 88.0, 90.0, 130.0, 116.0, &[(0.0, "#ff8a6a"), (0.3, "#e0342c"), (0.66, "#a8121c"), (1.0, "#5a0610")]));
    d.push_str(&cyl("cg", &GOLD));
    d.push_str(&bead_grad("bd", &GOLD));
    b.push_str(&format!(r##"<path d="{horn}" fill="url(#co)" stroke="#4a040c" stroke-width=".9" stroke-linejoin="round"/>"##));
    // a slow twist in the coral, the glint on the lit side and the light it throws back
    let mut tw = String::new();
    for k in 0..6 {
        let t = 0.16 + k as f32 * 0.12;
        let i = (t * 44.0) as usize;
        let j = ((t + 0.07) * 44.0).min(44.0) as usize;
        let (p, q) = (pts[i], pts[j]);
        let (wa, wb) = (w(t) * 0.92, w(t + 0.07) * 0.92);
        tw.push_str(&format!(
            "M{} {}Q{} {} {} {}",
            f(p.0 + nrm[i].0 * wa),
            f(p.1 + nrm[i].1 * wa),
            f((p.0 + q.0) / 2.0 + 2.0),
            f((p.1 + q.1) / 2.0),
            f(q.0 - nrm[j].0 * wb),
            f(q.1 - nrm[j].1 * wb)
        ));
    }
    b.push_str(&format!(
        r##"<path d="{tw}" stroke="#6a0610" stroke-width="1.1" fill="none" opacity=".3"/><path d="{}" stroke="#fff" stroke-width="4.4" fill="none" stroke-linecap="round" opacity=".16"/><path d="{}" stroke="#fff" stroke-width="1.4" fill="none" stroke-linecap="round" opacity=".7"/><path d="{}" stroke="#ff9a84" stroke-width="1.2" fill="none" stroke-linecap="round" opacity=".35"/>"##,
        along(&pts, &nrm, w, 0.48, 0.1, 0.78),
        along(&pts, &nrm, w, 0.56, 0.12, 0.62),
        along(&pts, &nrm, w, -0.74, 0.14, 0.7)
    ));
    // the gold cap with its bail
    b.push_str(&format!(
        r##"<g transform="{cap}"><circle cy="-16" r="4.8" fill="none" stroke="{BRASS_LINE}" stroke-width="3"/><circle cy="-16" r="4.8" fill="none" stroke="{BRASS}" stroke-width="1.6"/><path d="M-3.8 -18.4A4.8 4.8 0 0 1 .4 -20.8" stroke="{BRASS_HI}" stroke-width=".8" fill="none"/><path d="{cap_body}" fill="url(#cg)" stroke="{BRASS_LINE}" stroke-width=".9"/><path d="M-14.8 2.6Q-12.6 7.8 -10.2 3.8Q-7.6 8.8 -5 4.6Q-2.5 9.2 0 4.6Q2.5 9.2 5 4.6Q7.6 8.8 10.2 3.8Q12.6 7.8 14.8 2.6" fill="url(#cg)" stroke="{BRASS_LINE}" stroke-width=".7" stroke-linejoin="round"/><path d="M-13.6 -3.4Q0 -.4 13.6 -3.4M-14.2 -.4Q0 2.6 14.2 -.4" stroke="{BRASS_LINE}" stroke-width=".7" fill="none" opacity=".8"/><path d="M-12.4 -6.2l2 1.4M-8.4 -6.8l2 1.4M-4.2 -7.2l2 1.4M0 -7.4l2 1.4M4.2 -7.2l2 1.4M8.4 -6.8l2 1.4" stroke="{BRASS_LINE}" stroke-width=".6" opacity=".6"/><ellipse cy="-8.8" rx="13" ry="2.8" fill="url(#cg)" stroke="{BRASS_LINE}" stroke-width=".7"/><circle cy="-11.4" r="2.2" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".6"/></g>"##
    ));
}

// ───────────────────────── 17 Chimarrão ─────────────────────────

fn chimarrao(d: &mut String, b: &mut String) {
    let g = "translate(95 106)";
    let gourd = sym_path(
        (0.0, -30.0),
        &[Seg::L(21.0, -30.0), Seg::C(20.0, -22.0, 19.0, -17.0, 23.0, -9.0), Seg::C(34.5, 5.0, 37.0, 29.0, 22.0, 41.0), Seg::C(14.0, 47.0, 6.0, 48.5, 0.0, 48.5)],
    );
    let straw = "translate(7 -33) rotate(19)";
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{gourd}"/><ellipse cy="-31" rx="22.6" ry="5.8"/><g transform="{straw}"><rect x="-1.8" y="-32" width="3.6" height="32"/></g></g>"##),
        1.0,
    );
    d.push_str(&rad("gd", 0.32, 0.3, 0.82, &[(0.0, "#d29458"), (0.42, "#8a4c24"), (0.8, "#4a240e"), (1.0, "#2a1206")]));
    d.push_str(&cyl("sv", &STEEL));
    d.push_str(&cyl("gb", &GOLD));
    d.push_str(&lin("yb", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#a8d06a"), (0.6, "#5e8a30"), (1.0, "#3a5c1c")]));
    b.push_str(&format!(r##"<g transform="{g}"><path d="{gourd}" fill="url(#gd)" stroke="#1e0e04" stroke-width="1"/>"##));
    // a pyrographed vine round the belly, the varnish catching the light
    b.push_str(r##"<path d="M-33 8Q0 20 33 8M-34.4 14Q0 26 34.4 14" stroke="#2a1206" stroke-width=".9" fill="none" opacity=".7"/><path d="M-30 11Q-24 6 -18 12T-6 12T6 12T18 12T30 11" stroke="#2a1206" stroke-width="1" fill="none" opacity=".75"/><path d="M-26 -4C-30 6 -30 18 -24 30" stroke="#ffe0b0" stroke-width="2.6" fill="none" stroke-linecap="round" opacity=".28"/><path d="M-20 -8C-23 -2 -24 4 -24 10" stroke="#fff4dc" stroke-width="1.2" fill="none" stroke-linecap="round" opacity=".5"/>"##);
    // the engraved silver band and the rim
    b.push_str(&format!(
        r##"<path d="M-22.6 -31V-22.6Q0 -17.6 22.6 -22.6V-31Z" fill="url(#sv)" stroke="{l}" stroke-width=".8"/><path d="M-21.6 -26.6Q0 -21.8 21.6 -26.6" stroke="{l}" stroke-width="2.6" stroke-dasharray=".7 1.6" fill="none" opacity=".55"/><path d="M-22.4 -23.6Q0 -18.6 22.4 -23.6" stroke="#fff" stroke-width=".6" fill="none" opacity=".6"/><ellipse cy="-31" rx="22.6" ry="5.8" fill="url(#sv)" stroke="{l}" stroke-width=".8"/>"##,
        l = STEEL.line
    ));
    // the yerba, heaped on the far side, a little froth by the bombilla
    b.push_str(r##"<ellipse cy="-31" rx="20" ry="4.5" fill="url(#yb)"/><path d="M-19.4 -31.6Q-12 -38.4 0 -37.4Q12 -36.6 19.4 -31.6Q8 -34.4 0 -33.6Q-10 -33 -19.4 -31.6Z" fill="#3e6420"/><path d="M-16 -33.4l1.4 -.6M-8 -35.6l1.2 .4M2 -36l1.4 -.2M10 -35l1 .6M-4 -34.2l1 -.4" stroke="#c8e08a" stroke-width=".8" stroke-linecap="round" opacity=".7"/><ellipse cx="4" cy="-29.6" rx="7" ry="1.9" fill="#e4eeb8" opacity=".55"/>"##);
    // the bombilla, its gold ring and flattened mouthpiece
    b.push_str(&format!(
        r##"<g transform="{straw}"><rect x="-1.8" y="-32" width="3.6" height="32" fill="url(#sv)" stroke="{l}" stroke-width=".6"/><path d="M-1.8 -31L-2.8 -35.6Q0 -37.6 2.8 -35.6L1.8 -31Z" fill="url(#sv)" stroke="{l}" stroke-width=".6"/><rect x="-2.4" y="-20" width="4.8" height="3.6" rx="1" fill="url(#gb)" stroke="{BRASS_LINE}" stroke-width=".5"/><path d="M-.8 -30V-2" stroke="#fff" stroke-width=".7" opacity=".8"/></g></g>"##,
        l = STEEL.line
    ));
}

// ───────────────────────── 18 Espresso ─────────────────────────

fn espresso(d: &mut String, b: &mut String) {
    let g = "translate(100 104)";
    let body = "M-25 -14C-25 2 -20 16 -14 22Q0 27 14 22C20 16 25 2 25 -14Z";
    let handle = "M23.6 -7C37.6 -9.4 39.6 11.4 20.4 12.4L21 7.6C32.4 6.6 31.4 -3.4 23.6 -2.4Z";
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><ellipse cy="27.6" rx="46" ry="14"/><path d="{body}"/><ellipse cy="-14" rx="25" ry="7.6"/><path d="{handle}"/></g>"##),
        0.9,
    );
    d.push_str(&lin("pz", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#c4bfb6"), (0.2, "#ffffff"), (0.55, "#f0ece4"), (0.86, "#b4aea4"), (1.0, "#ccc6bc")]));
    d.push_str(&lin("pv", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#ffffff"), (1.0, "#d8d2c8")]));
    d.push_str(&rad("cm", 0.42, 0.4, 0.62, &[(0.0, "#e2ac6a"), (0.5, "#b06a30"), (0.85, "#6a3412"), (1.0, "#3a1a08")]));
    d.push_str(&glow("st", &[(0.0, "#ffffff", 0.0), (1.0, "#ffffff", 0.0)]));
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // the saucer: its edge, its face with a gilt line and the well the cup sits in
    b.push_str(&format!(
        r##"<ellipse cy="29.4" rx="46" ry="13.6" fill="#a8a296"/><ellipse cy="27" rx="46" ry="13.6" fill="url(#pv)" stroke="#9a948a" stroke-width=".7"/><ellipse cy="27" rx="42.6" ry="12.2" fill="none" stroke="{BRASS}" stroke-width=".9"/><ellipse cy="26" rx="24" ry="6.6" fill="#e2ddd2"/><ellipse cx="5" cy="25.6" rx="19" ry="4.6" fill="#000" opacity=".2"/><path d="M-40 22Q-24 15.4 -6 15" stroke="#fff" stroke-width="1.4" fill="none" stroke-linecap="round" opacity=".8"/>"##
    ));
    // a small silver spoon on the saucer
    b.push_str(r##"<g transform="translate(28 30) rotate(-14)"><path d="M-6 0H12" stroke="#5d636e" stroke-width="2.6" stroke-linecap="round"/><path d="M-6 0H12" stroke="#d6dae0" stroke-width="1.4" stroke-linecap="round"/><ellipse cx="-10" rx="5" ry="2.8" fill="#c8ccd4" stroke="#5d636e" stroke-width=".6"/><ellipse cx="-11" cy="-.8" rx="2.2" ry=".9" fill="#fff" opacity=".8"/></g>"##);
    // the cup, its handle and a gilt rim
    b.push_str(&format!(
        r##"<path d="{handle}" fill="url(#pz)" stroke="#8a8478" stroke-width=".7"/><path d="{body}" fill="url(#pz)" stroke="#8a8478" stroke-width=".8"/><path d="M-19 -6C-19 4 -16 12 -12 17" stroke="#fff" stroke-width="2.2" fill="none" stroke-linecap="round" opacity=".9"/><path d="M-24 -10Q0 -1.6 24 -10" stroke="{BRASS}" stroke-width="1.1" fill="none"/><ellipse cy="-14" rx="25" ry="7.6" fill="#fbf8f2" stroke="#8a8478" stroke-width=".7"/><ellipse cy="-14" rx="24.2" ry="7" fill="none" stroke="{BRASS}" stroke-width=".9"/>"##
    ));
    // the coffee under a crema with a slow swirl
    b.push_str(r##"<ellipse cy="-13.2" rx="21.8" ry="5.8" fill="url(#cm)"/><path d="M-12 -13.6Q-6 -17.4 2 -16.4Q10 -15 8 -12.4Q5 -10.4 -2 -11.4" stroke="#f4d098" stroke-width="1.1" fill="none" stroke-linecap="round" opacity=".55"/><path d="M-18 -16.4Q0 -19.8 18 -16.4" stroke="#2a1206" stroke-width="1" fill="none" opacity=".5"/>"##);
    // steam
    b.push_str(r##"<path d="M-7 -24C-12 -30 -2 -36 -7 -44C-10 -50 -4 -54 -6 -60M5 -24C1 -31 10 -37 5 -46C2 -52 8 -55 6 -60" stroke="#fff" stroke-width="3.4" fill="none" stroke-linecap="round" opacity=".14"/><path d="M-7 -24C-12 -30 -2 -36 -7 -44C-10 -50 -4 -54 -6 -60M5 -24C1 -31 10 -37 5 -46C2 -52 8 -55 6 -60" stroke="#fff" stroke-width="1.1" fill="none" stroke-linecap="round" opacity=".4"/></g>"##);
}

// ───────────────────────── 19 Mandolin ─────────────────────────

fn mandolin(d: &mut String, b: &mut String) {
    let g = "translate(101 102) rotate(38) scale(1.12)";
    let body = sym_path((0.0, -6.0), &[Seg::L(7.5, -6.0), Seg::C(14.0, 2.0, 25.0, 9.0, 25.5, 24.0), Seg::C(26.0, 40.0, 15.0, 52.0, 0.0, 53.0)]);
    let head = "M-5 -37L-7.6 -46Q-8.2 -55 0 -57Q8.2 -55 7.6 -46L5 -37Z";
    let board = "M-4.4 -38H4.4L5.4 6Q0 7.6 -5.4 6Z";
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{body}" transform="translate(2.4 3)"/><path d="{body}"/><path d="{board}"/><path d="{head}"/></g>"##),
        1.0,
    );
    // the staved bowl: hard stops make the ribs
    let mut st = String::new();
    for k in 0..8 {
        let (o0, o1) = (k as f32 / 8.0, (k + 1) as f32 / 8.0);
        let c = if k % 2 == 0 { "#7a3a1a" } else { "#3e1a0a" };
        st.push_str(&format!(r##"<stop offset="{}" stop-color="{c}"/><stop offset="{}" stop-color="{c}"/>"##, f(o0), f(o1)));
    }
    d.push_str(&format!(r##"<linearGradient id="bw" x1="0" y1="0" x2="1" y2="0">{st}</linearGradient>"##));
    d.push_str(&lin("tp", 0.0, 0.0, 1.0, 0.3, &[(0.0, "#f6dca4"), (0.45, "#e0b674"), (1.0, "#a8743a")]));
    d.push_str(&lin("eb", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#4a3428"), (0.4, "#2a1c14"), (1.0, "#140c08")]));
    d.push_str(&lin("rw", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#8a4a24"), (0.5, "#5a2c12"), (1.0, "#2e1406")]));
    d.push_str(&cyl("tg", &GOLD));
    d.push_str(&bead_grad("pk", &PEARL));
    b.push_str(&format!(
        r##"<g transform="{g}"><path d="{body}" transform="translate(2.4 3)" fill="url(#bw)" stroke="#1e0a04" stroke-width=".9"/><path d="{body}" fill="url(#tp)" stroke="#2a160a" stroke-width="1.3"/><path d="{body}" fill="none" stroke="#f6ead0" stroke-width=".5" transform="translate(0 1.4) scale(.92)"/><path d="M-25.4 30Q0 26.6 25.4 30" stroke="#6a4420" stroke-width=".9" fill="none" opacity=".45"/><path d="M-25 31Q0 27.6 25 31L24 40Q0 37 -22 44Z" fill="#000" opacity=".06"/>"##
    ));
    // rosette, soundhole and the tortoiseshell guard
    b.push_str(r##"<ellipse cy="13" rx="10.4" ry="11.6" fill="none" stroke="#2a160a" stroke-width="1.6"/><ellipse cy="13" rx="9.2" ry="10.4" fill="none" stroke="#f4ecd8" stroke-width="1.3" stroke-dasharray="1.2 .8"/><ellipse cy="13" rx="7.2" ry="8.4" fill="#120804"/><path d="M-8 26Q-10 32 -6 36Q0 38.6 6 36Q10 32 8 26Q0 23.6 -8 26Z" fill="#3a1a0a" stroke="#1e0a04" stroke-width=".6"/><path d="M-5 28l2 1.6M1 30l2.6-.6M-3 33l2.2.4M4 33l1-1.6" stroke="#c8783a" stroke-width="1.4" stroke-linecap="round" opacity=".45"/>"##);
    // fingerboard over the neck with its frets, the nut and the head with its tuners
    let mut frets = String::new();
    let mut y = -34.6;
    let mut k = 0.0;
    while y < 5.0 {
        frets.push_str(&format!("M-4.6 {}H4.6", f(y)));
        k += 1.0;
        y = -38.0 + 44.0 * (1.0 - 0.944f32.powf(k)) / (1.0 - 0.944f32.powi(18)) * 1.0;
    }
    b.push_str(&format!(
        r##"<path d="{board}" fill="url(#eb)" stroke="#0a0604" stroke-width=".7"/><path d="{frets}" stroke="#c8ccd2" stroke-width=".55"/><circle cy="-17" r=".9" fill="url(#pk)"/><circle cy="-10" r=".9" fill="url(#pk)"/><path d="{head}" fill="url(#rw)" stroke="#1e0a04" stroke-width=".8"/><path d="M0 -54.6l1.6 2.6l-1.6 2.6l-1.6 -2.6Z" fill="url(#pk)"/><rect x="-5" y="-38.6" width="10" height="2" rx=".6" fill="#efe6d0" stroke="#8a7a58" stroke-width=".3"/>"##
    ));
    let mut pegs = String::new();
    for k in 0..4 {
        let yy = -41.0 - k as f32 * 3.6;
        let wx = 7.2 - k as f32 * 0.2;
        pegs.push_str(&format!(
            r##"<path d="M{} {}H{}M{} {}H{}" stroke="{BRASS_LINE}" stroke-width="1.1"/><ellipse cx="{}" cy="{}" rx="1.7" ry="1.3" fill="url(#pk)" stroke="#5a5448" stroke-width=".4"/><ellipse cx="{}" cy="{}" rx="1.7" ry="1.3" fill="url(#pk)" stroke="#5a5448" stroke-width=".4"/>"##,
            f(-wx),
            f(yy),
            f(-wx - 2.4),
            f(wx),
            f(yy),
            f(wx + 2.4),
            f(-wx - 3.6),
            f(yy),
            f(wx + 3.6),
            f(yy)
        ));
    }
    b.push_str(&pegs);
    // bridge, tailpiece and the four pairs of strings
    let mut s = String::new();
    for (top, bot) in [(-3.6f32, -5.4f32), (-1.2, -1.8), (1.2, 1.8), (3.6, 5.4)] {
        for dx in [-0.35f32, 0.35] {
            s.push_str(&format!("M{} -37L{} 49", f(top + dx), f(bot + dx * 1.3)));
        }
    }
    b.push_str(&format!(
        r##"<path d="M-9.6 39.6H9.6" stroke="#1a0c04" stroke-width="2.4" stroke-linecap="round"/><path d="M-6.4 47.6L-7.6 53Q0 55.4 7.6 53L6.4 47.6Q0 46.4 -6.4 47.6Z" fill="url(#tg)" stroke="{BRASS_LINE}" stroke-width=".6"/><path d="{s}" stroke="#eef0f2" stroke-width=".42" opacity=".9"/><path d="M-3 48.6H3" stroke="{BRASS_LINE}" stroke-width=".5" opacity=".7"/><path d="M-21 6C-19 0 -14 -3 -9 -4" stroke="#fffaf0" stroke-width="1.6" fill="none" stroke-linecap="round" opacity=".55"/></g>"##
    ));
}

// ───────────────────────── 20 Carnival Mask ─────────────────────────

fn carnival_mask(d: &mut String, b: &mut String) {
    let g = "translate(100 110)";
    let mask = sym_path(
        (0.0, -12.0),
        &[
            Seg::C(8.0, -20.0, 26.0, -24.0, 40.0, -24.0),
            Seg::C(46.0, -24.0, 50.0, -28.0, 52.0, -33.0),
            Seg::C(57.0, -24.0, 55.0, -8.0, 44.0, 4.0),
            Seg::C(36.0, 12.0, 24.0, 16.0, 14.0, 14.0),
            Seg::C(8.0, 13.0, 5.0, 8.0, 0.0, 6.0),
        ],
    );
    let eye = "M6 -4Q16 -16 31 -8Q19 4 6 -4ZM-6 -4Q-16 -16 -31 -8Q-19 4 -6 -4Z";
    let feathers = [
        ([(36.0f32, -20.0f32), (45.0, -38.0), (40.0, -53.0), (26.0, -61.0)], 8.4f32, "f1"),
        ([(40.0, -20.0), (51.0, -30.0), (55.0, -41.0), (50.0, -51.0)], 6.6, "f2"),
        ([(33.0, -20.0), (30.0, -34.0), (20.0, -44.0), (8.0, -48.0)], 6.0, "f3"),
    ];
    let pl: Vec<(String, String, String)> = feathers.iter().map(|(s, w, _)| plume(*s, *w, 30)).collect();
    let mut sil = format!(r##"<g transform="{g}"><path d="{mask}"/>"##);
    for (o, _, _) in &pl {
        sil.push_str(&format!(r##"<path d="{o}"/>"##));
    }
    sil.push_str("</g>");
    cast(d, b, &sil, 1.0);
    d.push_str(&rad("mk", 0.36, 0.3, 0.8, &[(0.0, "#fffcf4"), (0.55, "#f0e6d0"), (1.0, "#c4ae86")]));
    d.push_str(&lin("f1", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#e04a5a"), (0.6, "#9a1a2e"), (1.0, "#4a0614")]));
    d.push_str(&lin("f2", 0.0, 0.0, 1.0, 1.0, &[(0.0, BRASS_HI), (0.5, "#d8b46a"), (1.0, "#8a6a2a")]));
    d.push_str(&lin("f3", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#5a4a7a"), (0.6, "#2a1a3e"), (1.0, "#120a1c")]));
    d.push_str(&bead_grad("bd", &GOLD));
    d.push_str(&rad("gm", 0.38, 0.3, 0.7, &[(0.0, "#ff8a8a"), (0.5, "#b8202e"), (1.0, "#4a0610")]));
    // gilt filigree, drawn once and mirrored
    d.push_str(r##"<path id="fg" d="M28 -17c4 -4 10 -3 9 2c-1 3 -5 3 -5 0M40 -18c3 -1 6 1 5 4M34 2c5 1 9 -2 7 -6c-1 -2 -4 -1 -3 1M20 8c3 2 7 1 8 -2M12 -16q4 -3 9 -3"/>"##);
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // feathers behind the mask, the gold one at the back
    for i in [1usize, 0, 2] {
        let (o, la, sh) = &pl[i];
        let id = feathers[i].2;
        let line = ["#3a0610", "#7a5a22", "#0a0410"][i];
        b.push_str(&format!(
            r##"<path d="{o}" fill="url(#{id})" stroke="{line}" stroke-width=".6" stroke-linejoin="round"/><path d="{la}" fill="none" stroke="#fff" stroke-width=".5" opacity=".35"/><path d="{sh}" fill="none" stroke="#000" stroke-width=".5" opacity=".3"/>"##
        ));
    }
    b.push_str(&format!(
        r##"<path d="{mask}" fill="url(#mk)" stroke="{BRASS_LINE}" stroke-width="2.6" stroke-linejoin="round"/><path d="{mask}" fill="none" stroke="{BRASS}" stroke-width="1.2" stroke-linejoin="round"/><path d="M-46 -24C-40 -22 -26 -20 -12 -12" stroke="#fff" stroke-width="1.6" fill="none" stroke-linecap="round" opacity=".7"/><g fill="none" stroke="{BRASS}" stroke-width="1.1" stroke-linecap="round"><use href="#fg"/><use href="#fg" transform="scale(-1 1)"/></g><path d="{eye}" fill="#1a0c12" stroke="{BRASS_LINE}" stroke-width="2"/><path d="{eye}" fill="none" stroke="{BRASS}" stroke-width=".9"/><path d="M10 -7Q17 -13 26 -10" stroke="#5a3a4a" stroke-width="1" fill="none" opacity=".7"/>"##
    ));
    // a jewel between the brows, pearls round it
    b.push_str(&format!(
        r##"<path d="M0 -21.6C3.4 -18 3.6 -14.4 0 -12C-3.6 -14.4 -3.4 -18 0 -21.6Z" fill="url(#gm)" stroke="{BRASS_LINE}" stroke-width=".8"/><path d="M-1 -18.4Q-.4 -19.6 .6 -19.8" stroke="#fff" stroke-width=".7" fill="none" opacity=".8"/><circle cx="-5.4" cy="-14.6" r="1.5" fill="url(#bd)"/><circle cx="5.4" cy="-14.6" r="1.5" fill="url(#bd)"/><circle cy="-23.6" r="1.4" fill="url(#bd)"/><circle cx="36" cy="-20.6" r="3" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".6"/></g>"##
    ));
}

// ───────────────────────── 21 Hourglass ─────────────────────────

fn hourglass(d: &mut String, b: &mut String) {
    let g = "translate(100 100)";
    let glass = sym_path(
        (0.0, -42.0),
        &[
            Seg::L(19.0, -42.0),
            Seg::C(25.5, -33.0, 24.0, -15.0, 3.2, -2.2),
            Seg::C(2.4, -1.2, 2.4, 1.2, 3.2, 2.2),
            Seg::C(24.0, 15.0, 25.5, 33.0, 19.0, 42.0),
            Seg::L(0.0, 42.0),
        ],
    );
    let spindle = sym_path(
        (0.0, -42.0),
        &[
            Seg::L(2.6, -42.0),
            Seg::C(2.6, -38.0, 4.4, -36.0, 4.4, -33.0),
            Seg::C(4.4, -30.0, 2.0, -29.0, 2.0, -24.0),
            Seg::L(2.4, -6.0),
            Seg::C(4.0, -4.0, 4.0, 4.0, 2.4, 6.0),
            Seg::L(2.0, 24.0),
            Seg::C(2.0, 29.0, 4.4, 30.0, 4.4, 33.0),
            Seg::C(4.4, 36.0, 2.6, 38.0, 2.6, 42.0),
            Seg::L(0.0, 42.0),
        ],
    );
    let plate = |y: f32| format!("M-34 {}V{}A34 7 0 0 0 34 {}V{}Z", f(y), f(y + 5.0), f(y + 5.0), f(y));
    let (top, bot) = (plate(-50.0), plate(43.0));
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{top}"/><ellipse cy="-50" rx="34" ry="7"/><path d="{bot}"/><ellipse cy="43" rx="34" ry="7"/><path d="{glass}" opacity=".5"/><path d="{spindle}" transform="translate(-27 0)"/><path d="{spindle}" transform="translate(27 0)"/></g>"##),
        1.0,
    );
    d.push_str(&format!(r##"<clipPath id="cgl"><path d="{glass}"/></clipPath>"##));
    d.push_str(&cyl("wd", &WOOD));
    d.push_str(&lin("wt", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#d8a868"), (0.5, "#8a5a2e"), (1.0, "#4a2a12")]));
    d.push_str(&lin("sd", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#a87828"), (0.3, "#f0cc78"), (0.6, "#dcae56"), (1.0, "#8a6020")]));
    d.push_str(&cyl("gr", &GOLD));
    let gl = "#eef6f2";
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // the back spindle, seen through the glass
    b.push_str(&format!(r##"<path d="{spindle}" fill="url(#wd)" opacity=".55" transform="translate(6 -2) scale(.9 .96)"/>"##));
    // sand: the top bulb runs out through the neck onto a cone below
    b.push_str(
        r##"<g clip-path="url(#cgl)"><path d="M-26 -17Q0 -9 26 -17V1H-26Z" fill="url(#sd)"/><path d="M-22 -16.4Q0 -8.8 22 -16.4" stroke="#fff0c0" stroke-width=".9" fill="none" opacity=".6"/><path d="M-26 44V36Q-12 34 -3.4 25Q0 21 3.4 25Q12 34 26 36V44Z" fill="url(#sd)"/><path d="M-20 35Q-10 32 -3 25" stroke="#fff0c0" stroke-width=".8" fill="none" opacity=".6"/></g><path d="M0 -2V25" stroke="#e8c070" stroke-width="1.1"/>"##
    );
    // the glass
    b.push_str(&format!(
        r##"<path d="{glass}" fill="{gl}" fill-opacity=".1" stroke="{gl}" stroke-width="1.2" stroke-opacity=".7"/><path d="M-16 -37C-20 -28 -19 -18 -8 -8M-16 37C-20 28 -19 18 -8 8" stroke="#fff" stroke-width="2.4" fill="none" stroke-linecap="round" opacity=".5"/><path d="M15 -36C18 -30 18 -24 14 -18M15 36C18 30 18 24 14 18" stroke="#fff" stroke-width="1.1" fill="none" stroke-linecap="round" opacity=".4"/><ellipse cy="-41.4" rx="19.4" ry="3" fill="url(#gr)" stroke="{BRASS_LINE}" stroke-width=".6"/><ellipse cy="41.6" rx="19.4" ry="3" fill="url(#gr)" stroke="{BRASS_LINE}" stroke-width=".6"/>"##
    ));
    // the two front spindles
    for x in [-27.0f32, 27.0] {
        b.push_str(&format!(r##"<path d="{spindle}" fill="url(#wd)" stroke="#2c180a" stroke-width=".7" transform="translate({} 0)"/>"##, f(x)));
    }
    // the plates, lathe-turned, with brass edges
    for (pth, y) in [(&top, -50.0f32), (&bot, 43.0)] {
        b.push_str(&format!(
            r##"<path d="{pth}" fill="url(#wd)" stroke="#2c180a" stroke-width=".8"/><path d="M-34 {}A34 7 0 0 0 34 {}" stroke="{BRASS}" stroke-width="1.1" fill="none"/><ellipse cy="{}" rx="34" ry="7" fill="url(#wt)" stroke="#2c180a" stroke-width=".8"/><ellipse cy="{}" rx="29" ry="5.4" fill="none" stroke="#2c180a" stroke-width=".6" opacity=".5"/><path d="M-28 {}Q-12 {} 6 {}" stroke="#ffe4b0" stroke-width="1.2" fill="none" stroke-linecap="round" opacity=".5"/>"##,
            f(y + 2.6),
            f(y + 2.6),
            f(y),
            f(y),
            f(y - 2.0),
            f(y - 5.4),
            f(y - 6.4)
        ));
    }
    b.push_str("</g>");
}

// ───────────────────────── 22 Gramophone ─────────────────────────

fn gramophone(d: &mut String, b: &mut String) {
    let g = "translate(98 104)";
    // the bell's mouth: an ellipse turned towards the viewer and up to the left
    let (cx, cy, rx, ry, rot) = (-10.0f32, -30.0f32, 29.0f32, 21.0f32, -32.0f32);
    let (ca, sa) = (rot.to_radians().cos(), rot.to_radians().sin());
    let rim = |th: f32| {
        let (x, y) = (rx * th.cos(), ry * th.sin());
        (cx + x * ca - y * sa, cy + x * sa + y * ca)
    };
    let throat = (14.0f32, -6.0f32);
    let axis = (cx - throat.0, cy - throat.1);
    let al = (axis.0 * axis.0 + axis.1 * axis.1).sqrt();
    let perp = (-axis.1 / al, axis.0 / al);
    let (mut lo, mut hi) = ((0.0f32, f32::MAX), (0.0f32, f32::MIN));
    for i in 0..128 {
        let th = i as f32 / 128.0 * std::f32::consts::TAU;
        let p = rim(th);
        let k = (p.0 - cx) * perp.0 + (p.1 - cy) * perp.1;
        if k < lo.1 {
            lo = (th, k);
        }
        if k > hi.1 {
            hi = (th, k);
        }
    }
    let (pa, pb) = (rim(lo.0), rim(hi.0));
    let tw = 3.0;
    let (t1, t2) = ((throat.0 + perp.0 * tw, throat.1 + perp.1 * tw), (throat.0 - perp.0 * tw, throat.1 - perp.1 * tw));
    let along = |p: (f32, f32), k: f32| (p.0 + axis.0 / al * k, p.1 + axis.1 / al * k);
    let (c1, c2) = (along(t1, 16.0), along(t2, 16.0));
    let horn = format!(
        "M{} {}C{} {} {} {} {} {}L{} {}C{} {} {} {} {} {}Z",
        f(t2.0),
        f(t2.1),
        f(c2.0),
        f(c2.1),
        f(pa.0 + axis.0 / al * -8.0),
        f(pa.1 + axis.1 / al * -8.0),
        f(pa.0),
        f(pa.1),
        f(pb.0),
        f(pb.1),
        f(pb.0 + axis.0 / al * -8.0),
        f(pb.1 + axis.1 / al * -8.0),
        f(c1.0),
        f(c1.1),
        f(t1.0),
        f(t1.1)
    );
    let mouth = format!(r##"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" transform="rotate({} {} {})""##, f(cx), f(cy), f(rx), f(ry), f(rot), f(cx), f(cy));
    let neck = "M17 -6C19 2 24 6 24 13";
    let front = "M-34 22H20V50H-34Z";
    let top = "M-34 22L-24 13H30L20 22Z";
    let side = "M20 22L30 13V41L20 50Z";
    cast(
        d,
        b,
        &format!(r##"<g transform="{g}"><path d="{front}"/><path d="{top}"/><path d="{side}"/><path d="{horn}"/>{mouth}/><path d="{neck}" fill="none" stroke="#000" stroke-width="5"/></g>"##),
        1.0,
    );
    d.push_str(&lin("hb", 0.0, 0.0, 1.0, 1.0, &[(0.0, BRASS_HI), (0.35, BRASS), (0.8, BRASS_LO), (1.0, "#5a4218")]));
    d.push_str(&format!(
        r##"<radialGradient id="hi" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}"><stop offset="0" stop-color="#1a1206"/><stop offset=".45" stop-color="#5a4218"/><stop offset=".85" stop-color="{BRASS}"/><stop offset="1" stop-color="{BRASS_HI}"/></radialGradient>"##,
        f(cx + 6.0),
        f(cy + 4.0),
        f(rx)
    ));
    d.push_str(&lin("wf", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#b07040"), (0.5, "#7a4422"), (1.0, "#3e200c")]));
    d.push_str(&lin("wt", 0.0, 0.0, 1.0, 0.0, &[(0.0, "#c88a52"), (1.0, "#8a5a2e")]));
    d.push_str(&cyl("gb", &GOLD));
    d.push_str(&bead_grad("bd", &GOLD));
    b.push_str(&format!(r##"<g transform="{g}">"##));
    // the walnut cabinet with brass corners and a crank
    b.push_str(&format!(
        r##"<path d="{side}" fill="#3a1e0c" stroke="#1a0c04" stroke-width=".8"/><path d="{front}" fill="url(#wf)" stroke="#1a0c04" stroke-width=".8"/><path d="M-30 26H16V46H-30Z" fill="none" stroke="#2a1406" stroke-width=".8" opacity=".7"/><path d="M-29 27H15" stroke="#e8b880" stroke-width=".7" opacity=".5"/><path d="{top}" fill="url(#wt)" stroke="#1a0c04" stroke-width=".8"/><path d="M-34 22H20M20 22V50" stroke="{BRASS}" stroke-width="1"/><path d="M-34 46L-30 50H-34ZM20 46L16 50H20Z" fill="{BRASS}"/><path d="M30 26L36 28L37 21" stroke="{BRASS_LINE}" stroke-width="2.4" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M30 26L36 28L37 21" stroke="{BRASS}" stroke-width="1.2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><ellipse cx="37" cy="20" rx="1.8" ry="2.4" fill="#2a1406"/>"##
    ));
    // the record on its platter
    b.push_str(
        r##"<ellipse cx="-2" cy="17.6" rx="23" ry="4.6" fill="#141010" stroke="#000" stroke-width=".6"/><ellipse cx="-2" cy="17.6" rx="18" ry="3.6" fill="none" stroke="#3a3434" stroke-width=".5"/><ellipse cx="-2" cy="17.6" rx="13" ry="2.6" fill="none" stroke="#3a3434" stroke-width=".5"/><ellipse cx="-2" cy="17.6" rx="6" ry="1.3" fill="#a82a2a"/><path d="M-20 16.2Q-10 14.4 2 14.6" stroke="#fff" stroke-width=".8" fill="none" opacity=".4"/>"##
    );
    // tone arm and sound box resting on the record, the neck up to the horn
    b.push_str(&format!(
        r##"<path d="{neck}" stroke="{BRASS_LINE}" stroke-width="5" fill="none" stroke-linecap="round"/><path d="{neck}" stroke="url(#gb)" stroke-width="3.4" fill="none" stroke-linecap="round"/><path d="M24 13Q12 12 4 15" stroke="{BRASS_LINE}" stroke-width="3" fill="none" stroke-linecap="round"/><path d="M24 13Q12 12 4 15" stroke="{BRASS}" stroke-width="1.6" fill="none" stroke-linecap="round"/><circle cx="3" cy="15.4" r="3.2" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".7"/><circle cx="24" cy="13" r="2.6" fill="url(#bd)" stroke="{BRASS_LINE}" stroke-width=".7"/>"##
    ));
    // the brass horn: its outside, then the mouth with ribs running into the dark throat
    b.push_str(&format!(r##"<path d="{horn}" fill="url(#hb)" stroke="{BRASS_LINE}" stroke-width="1"/>"##));
    let mut ribs = String::new();
    for i in 0..10 {
        let th = i as f32 / 10.0 * std::f32::consts::TAU + 0.3;
        let p = rim(th);
        ribs.push_str(&format!("M{} {}L{} {}", f(cx + 6.0 + (p.0 - cx) * 0.12), f(cy + 4.0 + (p.1 - cy) * 0.12), f(p.0), f(p.1)));
    }
    b.push_str(&format!(
        r##"{mouth} fill="url(#hi)" stroke="{BRASS_LINE}" stroke-width="1.2"/><path d="{ribs}" stroke="#3a2a0e" stroke-width=".7" opacity=".45"/>{mouth} fill="none" stroke="{BRASS_HI}" stroke-width="1.1" opacity=".9"/><path d="M{} {}Q{} {} {} {}" stroke="#fff" stroke-width="1.4" fill="none" stroke-linecap="round" opacity=".5"/></g>"##,
        f(t1.0 - 2.0),
        f(t1.1 - 2.0),
        f((t1.0 + pb.0) / 2.0 - 4.0),
        f((t1.1 + pb.1) / 2.0 + 2.0),
        f(pb.0 + 3.0),
        f(pb.1 + 3.0)
    ));
}

// ───────────────────────── 23 Rose ─────────────────────────

fn rose(d: &mut String, b: &mut String) {
    let bloom = "translate(88 82) rotate(-10) scale(1.22)";
    let stem = "M92 108C100 120 114 130 138 142";
    let leaf = "M0 0C6 -7 18 -8 26 0C18 8 6 7 0 0Z";
    let leaves = [("translate(117 128) rotate(-58)", 1.0f32), ("translate(103 121) rotate(150)", 0.85)];
    let mut sil = format!(r##"<path d="{stem}" fill="none" stroke="#000" stroke-width="3.6"/><g transform="{bloom}"><circle r="27"/></g>"##);
    for (t, s) in leaves {
        sil.push_str(&format!(r##"<path d="{leaf}" transform="{t} scale({})"/>"##, f(s)));
    }
    cast(d, b, &sil, 0.8);
    d.push_str(&lin("sm", 0.0, 0.0, 1.0, 1.0, &[(0.0, "#6a9a4a"), (1.0, "#2a4a1a")]));
    d.push_str(&lin("lf", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#7aae54"), (0.5, "#3e7030"), (0.52, "#2a5420"), (1.0, "#1a3a14")]));
    d.push_str(&rad("pa", 0.4, 0.25, 0.9, &[(0.0, "#f0505a"), (0.55, "#b8182a"), (1.0, "#5a0614")]));
    d.push_str(&rad("pb", 0.5, 0.9, 0.9, &[(0.0, "#5a0614"), (0.5, "#a01424"), (1.0, "#e03a48")]));
    d.push_str(&lin("pc", 0.0, 0.0, 0.0, 1.0, &[(0.0, "#ff6a70"), (0.4, "#d02434"), (1.0, "#6a0816")]));
    // stem with thorns, the leaves with their veins
    b.push_str(&format!(
        r##"<path d="{stem}" stroke="#1e3a12" stroke-width="3.8" fill="none" stroke-linecap="round"/><path d="{stem}" stroke="url(#sm)" stroke-width="2.4" fill="none" stroke-linecap="round"/><path d="M99 111l-1.4 -4.4l3.6 2.6ZM118 128l1 -4.6l2.4 3.6ZM127 136l-2.2 3.6l4 -.6Z" fill="#3a2a14"/>"##
    ));
    for (t, s) in leaves {
        b.push_str(&format!(
            r##"<g transform="{t} scale({})"><path d="{leaf}" fill="url(#lf)" stroke="#16300e" stroke-width=".7"/><path d="M1 0H24M7 0l4 -4M13 0l4 -4.4M19 0l3 -3M7 0l4 4M13 0l4 4.4M19 0l3 3" stroke="#1a3a12" stroke-width=".7" fill="none" opacity=".7"/><path d="M3 -2C9 -6 16 -6.4 22 -3" stroke="#b8e090" stroke-width=".8" fill="none" opacity=".5"/></g>"##,
            f(s)
        ));
    }
    // the bloom, back petals first, then the cup, the wraps and the spiral at the heart
    b.push_str(&format!(
        r##"<g transform="{bloom}"><path d="M-4 18L-10 26L-2 23L2 28L4 21L12 24Z" fill="#2a5420"/><ellipse cy="3" rx="16" ry="13" fill="#5a0614"/><path d="M-4 -6C-20 -10 -30 -2 -27 12C-24 22 -10 22 -4 12Z" fill="url(#pb)"/><path d="M4 -6C20 -12 30 -2 27 12C24 22 10 22 4 12Z" fill="url(#pb)"/><path d="M-14 -8C-16 -24 0 -30 12 -22C18 -16 14 -6 8 -4Z" fill="url(#pb)"/><path d="M-26 0C-28 18 -12 26 0 26C12 26 28 18 26 0C18 8 8 10 0 10C-8 10 -18 8 -26 0Z" fill="url(#pa)" stroke="#5a0614" stroke-width=".5"/><path d="M-24 -2C-24 -14 -12 -18 -4 -14C-10 -8 -14 0 -10 10C-18 8 -24 4 -24 -2Z" fill="url(#pc)" stroke="#5a0614" stroke-width=".5"/><path d="M24 -4C22 -16 10 -20 2 -16C8 -8 10 0 8 10C16 8 24 4 24 -4Z" fill="url(#pa)" stroke="#5a0614" stroke-width=".5"/><path d="M-9 -7C-10 -16 9 -17 9 -7C9 -1 4 2 0 2C-4 2 -9 -1 -9 -7Z" fill="#7a0a1a" stroke="#4a0410" stroke-width=".6"/><path d="M-8 -8.4C-4 -12.6 4 -12.6 8 -8.4" stroke="#ff7a84" stroke-width="1.1" fill="none" stroke-linecap="round" opacity=".8"/><path d="M-3.4 -7.6C-3.2 -10.4 3.2 -10.6 3.4 -7.4C3.4 -5 0 -4.4 -1.4 -6" stroke="#3a0208" stroke-width=".9" fill="none" stroke-linecap="round"/><path d="M-9 -4C-6 0 -2 1.4 2 1" stroke="#e8404c" stroke-width=".8" fill="none" opacity=".7"/><path d="M-24 2C-22 14 -10 22 0 23M-22 -6C-20 -12 -14 -15 -8 -14M-6 -13C-2 -16 4 -16 7 -12" stroke="#ff9aa0" stroke-width=".9" fill="none" stroke-linecap="round" opacity=".6"/></g>"##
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
                    let diff = (p.red() as i32 - q.red() as i32).abs() + (p.green() as i32 - q.green() as i32).abs() + (p.blue() as i32 - q.blue() as i32).abs();
                    if diff > 60 {
                        let (dx, dy) = (x as f32 + 0.5 - 100.0, y as f32 + 0.5 - 100.0);
                        far = far.max((dx * dx + dy * dy).sqrt());
                    }
                }
            }
            if std::env::var("AVATAR_EXTENT").is_ok() {
                println!("avatar {id} ({}): object reaches radius {far:.1}", super::NAMES[id as usize]);
            }
            assert!(far < 70.0, "avatar {id} reaches radius {far} (the frame covers 78 and up)");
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
                assert_eq!(pm.pixel(x, y).unwrap().alpha(), 0, "{name} corner ({x}, {y})");
            }
            for r in [0.0f32, 20.0, 45.0, 64.0, 76.0] {
                for a in 0..24 {
                    let t = (a as f32 * 15.0 + 7.0).to_radians();
                    let (x, y) = (100.0 + r * t.cos(), 100.0 + r * t.sin());
                    assert_eq!(pm.pixel(x as u32, y as u32).unwrap().alpha(), 255, "{name} not opaque at r {r}, angle {a}");
                }
            }
        }
    }
}
