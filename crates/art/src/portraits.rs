//! Portraits of the Journey's opponents and visiting guests: a head-and-shoulders character on
//! the enamel field of the avatars, dressed for the venue and era they belong to (a waiter's
//! apron in the Naples café, a captain's cap at the harbor, masks at the carnival, tailcoats
//! at the opera, a crown in the hall of masters).
//!
//! Same canvas as the avatars: viewBox 200×200, an opaque disc of radius 100, the face inside
//! radius 64 so the frame (radius 78 to 97) never covers it; shoulders run under the frame.

use std::fmt::Write;

use crate::avatars::{Tex, field, hairline};
use crate::kit::f;
use crate::leagues::mix;

/// Opponents (40, in Journey order) then guests (10).
pub const PORTRAIT_COUNT: u16 = 50;

#[derive(Clone, Copy, PartialEq)]
enum Hair {
    Bald,
    Short,
    Slick,
    Curly,
    Long,
    Bun,
    Bob,
    Wild,
}

#[derive(Clone, Copy, PartialEq)]
enum Hat {
    None,
    FlatCap,
    Sailor,
    Captain,
    Straw,
    Bicorn,
    Skullcap,
    TopHat,
    Pillbox,
    Beret,
    Beanie,
    Fur,
    Conductor,
    Fedora,
    Crown,
    Tiara,
    Laurel,
    Headband,
}

#[derive(Clone, Copy, PartialEq)]
enum Neck {
    Shirt,
    BowTie,
    Tie,
    SailorCollar,
    Kerchief,
    Scarf,
    Turtle,
    Apron,
    Pearls,
    Ruff,
    Ermine,
}

// extras
const MUST: u16 = 1;
const BEARD: u16 = 2;
const GLASSES: u16 = 4;
const MONOCLE: u16 = 8;
const MASK: u16 = 16;
const EARRING: u16 = 32;
const FLOWER: u16 = 64;
const SHADES: u16 = 128;
const LIPS: u16 = 256;
const OLD: u16 = 512;
const GOATEE: u16 = 1024;

struct P {
    bg: &'static str,
    skin: &'static str,
    hair: &'static str,
    style: Hair,
    hat: Hat,
    hat_col: &'static str,
    coat: &'static str,
    accent: &'static str,
    neck: Neck,
    x: u16,
}

const SK: [&str; 6] = [
    "#f3d4b8", "#e9bf98", "#d6a275", "#b67c50", "#8e5b37", "#6b4229",
];
const BLACK: &str = "#1f1713";
const DARK: &str = "#3b2519";
const BROWN: &str = "#6b4227";
const AUBURN: &str = "#8c3b1f";
const BLOND: &str = "#d8b264";
const GREY: &str = "#a9a39a";
const WHITE: &str = "#ece7de";

// venue fields
const CAFE: &str = "#7a3a1c";
const HARBOR: &str = "#1d4a5e";
const VINE: &str = "#4e1f38";
const CARNIVAL: &str = "#4f2468";
const HOTEL: &str = "#2b2752";
const RIVIERA: &str = "#145763";
const LODGE: &str = "#36465e";
const NIGHT: &str = "#151c3d";
const OPERA: &str = "#521630";
const MASTERS: &str = "#4a3412";

#[allow(clippy::too_many_arguments)]
const fn p(
    bg: &'static str,
    skin: usize,
    hair: &'static str,
    style: Hair,
    hat: Hat,
    hat_col: &'static str,
    coat: &'static str,
    accent: &'static str,
    neck: Neck,
    x: u16,
) -> P {
    P {
        bg,
        skin: SK[skin],
        hair,
        style,
        hat,
        hat_col,
        coat,
        accent,
        neck,
        x,
    }
}

use Hair as H;
use Hat as T;
use Neck as K;

const ALL: [P; PORTRAIT_COUNT as usize] = [
    // Corner Café, Naples
    p(
        CAFE,
        1,
        BROWN,
        H::Short,
        T::FlatCap,
        "#6e6a60",
        "#5c6a3a",
        "#b8442e",
        K::Kerchief,
        0,
    ),
    p(
        CAFE,
        2,
        BLACK,
        H::Long,
        T::None,
        "",
        "#a8322e",
        "#e8c25a",
        K::Shirt,
        FLOWER | EARRING | LIPS,
    ),
    p(
        CAFE,
        1,
        GREY,
        H::Bald,
        T::None,
        "",
        "#2c2622",
        "#f2ede4",
        K::Apron,
        MUST | OLD,
    ),
    p(
        CAFE,
        2,
        BLACK,
        H::Slick,
        T::FlatCap,
        "#4a3424",
        "#4a3a2c",
        "#7a2a22",
        K::Tie,
        MUST,
    ),
    // Harbor Tavern, Genoa
    p(
        HARBOR,
        1,
        AUBURN,
        H::Bun,
        T::None,
        "",
        "#24486e",
        "#f2ede4",
        K::SailorCollar,
        EARRING | LIPS,
    ),
    p(
        HARBOR,
        3,
        GREY,
        H::Short,
        T::Beanie,
        "#2c3e5a",
        "#3a4a5c",
        "#2c3e5a",
        K::Turtle,
        BEARD | OLD,
    ),
    p(
        HARBOR,
        2,
        DARK,
        H::Curly,
        T::Sailor,
        "#f2f0ea",
        "#f2f0ea",
        "#b8442e",
        K::Kerchief,
        0,
    ),
    p(
        HARBOR,
        1,
        DARK,
        H::Long,
        T::Captain,
        "#1c2a48",
        "#1c2a48",
        "#d9b04a",
        K::Shirt,
        EARRING | LIPS,
    ),
    // Vineyard Terrace, Serra Gaúcha
    p(
        VINE,
        0,
        BLOND,
        H::Long,
        T::Straw,
        "#e2c27a",
        "#f0e8d8",
        "#7a2a3a",
        K::Shirt,
        LIPS,
    ),
    p(
        VINE,
        2,
        BLACK,
        H::Curly,
        T::None,
        "",
        "#6a4a2c",
        "#b8442e",
        K::Kerchief,
        MUST,
    ),
    p(
        VINE,
        1,
        BROWN,
        H::Bun,
        T::None,
        "",
        "#4a6a3a",
        "#e8c25a",
        K::Scarf,
        EARRING | LIPS,
    ),
    p(
        VINE,
        1,
        WHITE,
        H::Curly,
        T::Laurel,
        "#5a8a3a",
        "#5e2a5a",
        "#d9b04a",
        K::Shirt,
        BEARD | OLD,
    ),
    // Carnival Hall, Rio
    p(
        CARNIVAL,
        2,
        BLACK,
        H::Short,
        T::Bicorn,
        "#1f1a1a",
        "#b8302a",
        "#2f8a4a",
        K::Ruff,
        MASK,
    ),
    p(
        CARNIVAL,
        1,
        BROWN,
        H::Long,
        T::None,
        "",
        "#2e5aa0",
        "#d9b04a",
        K::Pearls,
        MASK | FLOWER | LIPS,
    ),
    p(
        CARNIVAL,
        0,
        BLACK,
        H::Bald,
        T::Skullcap,
        "#1f1a1a",
        "#f4f0ea",
        "#1f1a1a",
        K::Ruff,
        LIPS,
    ),
    p(
        CARNIVAL,
        2,
        BLACK,
        H::Slick,
        T::TopHat,
        "#1f1a1a",
        "#1f1a1a",
        "#f2ede4",
        K::BowTie,
        MASK | MUST,
    ),
    // Grand Hotel, Buenos Aires
    p(
        HOTEL,
        1,
        AUBURN,
        H::Bun,
        T::None,
        "",
        "#6e1e34",
        "#e8e0d0",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        HOTEL,
        2,
        BLACK,
        H::Slick,
        T::None,
        "",
        "#1f1a1a",
        "#f2ede4",
        K::BowTie,
        MUST,
    ),
    p(
        HOTEL,
        1,
        BROWN,
        H::Short,
        T::Pillbox,
        "#a8302a",
        "#a8302a",
        "#d9b04a",
        K::Shirt,
        0,
    ),
    p(
        HOTEL,
        0,
        WHITE,
        H::Slick,
        T::TopHat,
        "#1f1a1a",
        "#1f1a1a",
        "#f2ede4",
        K::BowTie,
        MONOCLE | GOATEE | OLD,
    ),
    // Riviera Club, Sanremo
    p(
        RIVIERA,
        3,
        BLACK,
        H::Long,
        T::Headband,
        "#d9b04a",
        "#1e7a7a",
        "#d9b04a",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        RIVIERA,
        3,
        BLACK,
        H::Short,
        T::None,
        "",
        "#f2ede4",
        "#1e5a7a",
        K::Shirt,
        SHADES | BEARD,
    ),
    p(
        RIVIERA,
        0,
        BLOND,
        H::Long,
        T::Straw,
        "#efd9a0",
        "#2e6aa0",
        "#2e6aa0",
        K::Shirt,
        LIPS,
    ),
    p(
        RIVIERA,
        3,
        DARK,
        H::Slick,
        T::Fedora,
        "#efe6d2",
        "#efe6d2",
        "#1f1a1a",
        K::BowTie,
        MUST,
    ),
    // Mountain Lodge, Gramado
    p(
        LODGE,
        0,
        BLOND,
        H::Long,
        T::Beanie,
        "#a8302a",
        "#3e5a7a",
        "#a8302a",
        K::Scarf,
        LIPS,
    ),
    p(
        LODGE,
        1,
        BLACK,
        H::Bob,
        T::None,
        "",
        "#6a3a5a",
        "#6a3a5a",
        K::Turtle,
        GLASSES | LIPS,
    ),
    p(
        LODGE,
        1,
        AUBURN,
        H::Short,
        T::Fur,
        "#7a5a3a",
        "#5a3a2a",
        "#3e6a4a",
        K::Scarf,
        BEARD,
    ),
    p(
        LODGE,
        0,
        WHITE,
        H::Bun,
        T::None,
        "",
        "#5a3a6a",
        "#e8e0d0",
        K::Pearls,
        GLASSES | OLD | LIPS,
    ),
    // Night Express
    p(
        NIGHT,
        1,
        DARK,
        H::Short,
        T::Fedora,
        "#3a3a44",
        "#2e3240",
        "#8a2a2a",
        K::Tie,
        0,
    ),
    p(
        NIGHT,
        2,
        BLACK,
        H::Slick,
        T::Fedora,
        "#6a4a2c",
        "#8a7a5a",
        "#2a2a30",
        K::Tie,
        MUST,
    ),
    p(
        NIGHT,
        1,
        BROWN,
        H::Bun,
        T::None,
        "",
        "#2a2a3a",
        "#2a2a3a",
        K::Turtle,
        GLASSES | LIPS,
    ),
    p(
        NIGHT,
        0,
        AUBURN,
        H::Slick,
        T::TopHat,
        "#6a1e22",
        "#6a1e22",
        "#d9b04a",
        K::BowTie,
        GOATEE | MONOCLE,
    ),
    // Opera House, Milan
    p(
        OPERA,
        0,
        BLACK,
        H::Long,
        T::Tiara,
        "#c8ccd6",
        "#1e2a5a",
        "#c8ccd6",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        OPERA,
        2,
        BROWN,
        H::Curly,
        T::None,
        "",
        "#1f1a1a",
        "#f2ede4",
        K::BowTie,
        0,
    ),
    p(
        OPERA,
        1,
        BLOND,
        H::Bun,
        T::Tiara,
        "#d9b04a",
        "#a8202a",
        "#e8e0d0",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        OPERA,
        1,
        WHITE,
        H::Wild,
        T::None,
        "",
        "#1f1a1a",
        "#f2ede4",
        K::BowTie,
        MUST | OLD,
    ),
    // Hall of Masters, Caserta
    p(
        MASTERS,
        2,
        BLACK,
        H::Slick,
        T::Laurel,
        "#d9b04a",
        "#8a6a1e",
        "#d9b04a",
        K::Shirt,
        MUST,
    ),
    p(
        MASTERS,
        1,
        DARK,
        H::Bun,
        T::Headband,
        "#d9b04a",
        "#4a1e5a",
        "#d9b04a",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        MASTERS,
        1,
        WHITE,
        H::Bald,
        T::Laurel,
        "#d9b04a",
        "#2a2440",
        "#d9b04a",
        K::Shirt,
        BEARD | GLASSES | OLD,
    ),
    p(
        MASTERS,
        2,
        DARK,
        H::Short,
        T::Crown,
        "#e0b84a",
        "#8a1e22",
        "#f4f0ea",
        K::Ermine,
        BEARD,
    ),
    // guests: Hans, Tom, Odile, Bauta, Ada, Leo, Anouk, Pim, Vale, Aldo
    p(
        CAFE,
        0,
        BLOND,
        H::Short,
        T::Straw,
        "#e2c27a",
        "#5a8aa0",
        "#e8c25a",
        K::Shirt,
        GLASSES,
    ),
    p(
        HARBOR,
        3,
        BLACK,
        H::Short,
        T::Sailor,
        "#f2f0ea",
        "#f2f0ea",
        "#24486e",
        K::SailorCollar,
        0,
    ),
    p(
        VINE,
        0,
        AUBURN,
        H::Bob,
        T::Beret,
        "#2a2a3a",
        "#2a2a3a",
        "#a8302a",
        K::Scarf,
        LIPS,
    ),
    p(
        CARNIVAL,
        0,
        DARK,
        H::Short,
        T::Bicorn,
        "#1f1a1a",
        "#1f1a1a",
        "#f4f0ea",
        K::Ruff,
        MASK,
    ),
    p(
        HOTEL,
        1,
        AUBURN,
        H::Bob,
        T::Beret,
        "#3e6a4a",
        "#3e6a4a",
        "#e8c25a",
        K::Pearls,
        EARRING | LIPS,
    ),
    p(
        RIVIERA,
        1,
        BLOND,
        H::Slick,
        T::None,
        "",
        "#f2ede4",
        "#2e6aa0",
        K::Shirt,
        SHADES,
    ),
    p(
        LODGE,
        1,
        BROWN,
        H::Long,
        T::Beanie,
        "#3e7a4a",
        "#a86a2a",
        "#3e7a4a",
        K::Scarf,
        LIPS,
    ),
    p(
        NIGHT,
        2,
        DARK,
        H::Short,
        T::Conductor,
        "#1c2a48",
        "#1c2a48",
        "#d9b04a",
        K::Tie,
        MUST,
    ),
    p(
        OPERA,
        1,
        BLACK,
        H::Slick,
        T::Fedora,
        "#2a2a30",
        "#3a3a44",
        "#a8302a",
        K::Scarf,
        GLASSES,
    ),
    p(
        MASTERS,
        1,
        WHITE,
        H::Short,
        T::Beret,
        "#2a2a3a",
        "#4a3a2a",
        "#d9b04a",
        K::Scarf,
        BEARD | OLD,
    ),
];

/// Portrait `id` (0..40: the Journey's opponents in order; 40..50: its guests).
pub fn svg(id: u16) -> String {
    let p = &ALL[(id % PORTRAIT_COUNT) as usize];
    let mut d = String::new();
    let mut b = String::new();
    field(&mut d, &mut b, p.bg, Tex::Sunray);
    // a soft light behind the head
    d.push_str(r##"<radialGradient id="pl" cx="100" cy="92" r="70" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#fff3d8" stop-opacity=".28"/><stop offset="1" stop-color="#fff3d8" stop-opacity="0"/></radialGradient>"##);
    b.push_str(r##"<circle cx="100" cy="92" r="70" fill="url(#pl)"/>"##);
    let start = b.len();
    let skin = p.skin;
    let shade = mix(skin, "#5a2a18", 0.28);
    let hair_dk = mix(p.hair, "#000000", 0.35);
    let coat_hi = mix(p.coat, "#ffffff", 0.18);
    let coat_lo = mix(p.coat, "#000000", 0.35);
    let _ = write!(
        d,
        r##"<linearGradient id="pc" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{coat_hi}"/><stop offset="1" stop-color="{coat_lo}"/></linearGradient>"##
    );
    let _ = write!(
        d,
        r##"<radialGradient id="ps" cx=".42" cy=".38" r=".7"><stop offset="0" stop-color="{}"/><stop offset=".7" stop-color="{skin}"/><stop offset="1" stop-color="{shade}"/></radialGradient>"##,
        mix(skin, "#ffffff", 0.18)
    );
    // long hair falls behind the shoulders
    if matches!(p.style, H::Long) {
        let _ = write!(
            b,
            r##"<path d="M68 92C62 58 84 54 100 54C116 54 138 58 132 92L138 150C126 158 114 148 112 134H88C86 148 74 158 62 150Z" fill="{}"/>"##,
            p.hair
        );
    }
    if p.style == H::Bun {
        let _ = write!(
            b,
            r##"<circle cx="100" cy="56" r="14" fill="{}"/><path d="M90 50q10-8 20 0" stroke="{hair_dk}" stroke-width="1.6" fill="none"/>"##,
            p.hair
        );
    }
    // shoulders and the neck
    let _ = write!(
        b,
        r##"<path d="M26 206C28 168 60 151 100 149C140 151 172 168 174 206Z" fill="url(#pc)"/>"##
    );
    let _ = write!(
        b,
        r##"<path d="M88 118H112V150Q100 158 88 150Z" fill="{shade}"/>"##
    );
    neck(&mut b, p);
    // ears and head
    let _ = write!(
        b,
        r##"<ellipse cx="71" cy="101" rx="5.5" ry="8.5" fill="{shade}"/><ellipse cx="129" cy="101" rx="5.5" ry="8.5" fill="{shade}"/>"##
    );
    b.push_str(r##"<ellipse cx="100" cy="98" rx="29.5" ry="34.5" fill="url(#ps)"/>"##);
    if p.x & EARRING != 0 {
        b.push_str(r##"<circle cx="71" cy="112" r="2.6" fill="#e8c25a"/><circle cx="129" cy="112" r="2.6" fill="#e8c25a"/>"##);
    }
    hair(&mut b, p, &hair_dk);
    face(&mut b, p, &shade);
    hat(&mut b, p);
    if p.x & FLOWER != 0 {
        let at = if p.hat == T::None {
            (124.0, 70.0)
        } else {
            (128.0, 82.0)
        };
        for i in 0..5 {
            let a = i as f32 * 72.0_f32.to_radians();
            let _ = write!(
                b,
                r##"<circle cx="{}" cy="{}" r="4.2" fill="#e8506a"/>"##,
                f(at.0 + a.cos() * 4.5),
                f(at.1 + a.sin() * 4.5)
            );
        }
        let _ = write!(
            b,
            r##"<circle cx="{}" cy="{}" r="2.6" fill="#f6d65a"/>"##,
            f(at.0),
            f(at.1)
        );
    }
    // a little larger than drawn, cut to the disc
    let ch = b.split_off(start);
    d.push_str(r##"<clipPath id="pk"><circle cx="100" cy="100" r="99.5"/></clipPath>"##);
    let _ = write!(
        b,
        r##"<g clip-path="url(#pk)"><g transform="translate(100 122) scale(1.16) translate(-100 -122)">{ch}</g></g>"##
    );
    hairline(&mut b);
    crate::doc(200, 200, &format!("<defs>{d}</defs>{b}"))
}

fn neck(b: &mut String, p: &P) {
    let a = p.accent;
    let white = "#f4f0e8";
    let shirt = |b: &mut String| {
        let _ = write!(
            b,
            r##"<path d="M84 148L100 172L116 148L110 145L100 160L90 145Z" fill="{white}"/>"##
        );
    };
    match p.neck {
        K::Shirt => shirt(b),
        K::BowTie => {
            shirt(b);
            let _ = write!(
                b,
                r##"<path d="M86 152L100 158L114 152V166L100 160L86 166Z" fill="{a}"/><circle cx="100" cy="159" r="3.2" fill="{}"/>"##,
                mix(a, "#000000", 0.3)
            );
            // lapels
            let _ = write!(
                b,
                r##"<path d="M84 150L98 184L80 196L70 160Z" fill="{}"/><path d="M116 150L102 184L120 196L130 160Z" fill="{}"/>"##,
                mix(p.coat, "#000000", 0.2),
                mix(p.coat, "#000000", 0.2)
            );
        }
        K::Tie => {
            shirt(b);
            let _ = write!(
                b,
                r##"<path d="M96 156H104L107 184L100 194L93 184Z" fill="{a}"/>"##
            );
        }
        K::SailorCollar => {
            let _ = write!(
                b,
                r##"<path d="M68 154L100 190L132 154L122 150L100 174L78 150Z" fill="{a}"/><path d="M73 155L100 185L127 155" stroke="{white}" stroke-width="2" fill="none"/><path d="M93 166L100 178L107 166Z" fill="#b8442e"/>"##
            );
        }
        K::Kerchief => {
            let _ = write!(
                b,
                r##"<path d="M84 146Q100 156 116 146L100 174Z" fill="{a}"/><circle cx="100" cy="152" r="4" fill="{}"/>"##,
                mix(a, "#000000", 0.25)
            );
        }
        K::Scarf => {
            let _ = write!(
                b,
                r##"<path d="M80 140Q100 154 120 140L124 154Q100 168 76 154Z" fill="{a}"/><path d="M106 154L112 186L102 188L98 158Z" fill="{}"/>"##,
                mix(a, "#000000", 0.2)
            );
        }
        K::Turtle => {
            let _ = write!(
                b,
                r##"<path d="M85 134H115V154Q100 162 85 154Z" fill="{}"/><path d="M85 140H115M85 146H115" stroke="{}" stroke-width="1.2"/>"##,
                mix(a, p.coat, 0.5),
                mix(a, "#000000", 0.3)
            );
        }
        K::Apron => {
            shirt(b);
            let _ = write!(
                b,
                r##"<path d="M86 152L100 158L114 152V164L100 159L86 164Z" fill="#1f1a1a"/><path d="M72 172L80 206M128 172L120 206" stroke="{white}" stroke-width="5"/><path d="M78 182H122L124 206H76Z" fill="{white}"/>"##
            );
        }
        K::Pearls => {
            let mut s = String::new();
            for i in 0..11 {
                let t = i as f32 / 10.0;
                let x = 82.0 + t * 36.0;
                let y = 150.0 + (1.0 - (2.0 * t - 1.0).powi(2)) * 10.0;
                let _ = write!(
                    s,
                    r##"<circle cx="{}" cy="{}" r="2.4" fill="{a}"/>"##,
                    f(x),
                    f(y)
                );
            }
            b.push_str(&s);
        }
        K::Ruff => {
            let mut s = String::new();
            for i in 0..9 {
                let x = 76.0 + i as f32 * 6.0;
                let y = 152.0 - (1.0 - ((i as f32 - 4.0) / 4.0).powi(2)) * 4.0;
                let _ = write!(
                    s,
                    r##"<circle cx="{}" cy="{}" r="6" fill="#f4f0ea" stroke="#c8c0b4" stroke-width="1"/>"##,
                    f(x),
                    f(y)
                );
            }
            b.push_str(&s);
            if p.coat != "#f4f0ea" {
                // harlequin diamonds
                let _ = write!(
                    b,
                    r##"<path d="M60 178L72 166L84 178L72 190ZM116 178L128 166L140 178L128 190ZM88 192L100 180L112 192L100 204Z" fill="{a}"/>"##
                );
            } else {
                b.push_str(r##"<circle cx="100" cy="176" r="4" fill="#1f1a1a"/><circle cx="100" cy="192" r="4" fill="#1f1a1a"/>"##);
            }
        }
        K::Ermine => {
            let _ = write!(
                b,
                r##"<path d="M40 182Q70 156 100 160Q130 156 160 182L166 200Q100 176 34 200Z" fill="{a}"/>"##
            );
            for (x, y) in [
                (58.0, 182.0),
                (80.0, 172.0),
                (100.0, 176.0),
                (120.0, 172.0),
                (142.0, 182.0),
            ] {
                let _ = write!(
                    b,
                    r##"<path d="M{} {}l2 6l-2 -1l-2 1Z" fill="#1f1a1a"/>"##,
                    f(x),
                    f(y)
                );
            }
        }
    }
}

fn hair(b: &mut String, p: &P, dk: &str) {
    let c = p.hair;
    match p.style {
        H::Bald => {
            let _ = write!(
                b,
                r##"<path d="M70 106C68 92 71 84 76 80L79 106Z" fill="{c}"/><path d="M130 106C132 92 129 84 124 80L121 106Z" fill="{c}"/>"##
            );
        }
        H::Short | H::Long | H::Bun => {
            let _ = write!(
                b,
                r##"<path d="M70 100C66 66 84 58 100 58C118 58 134 66 130 100C127 84 120 76 106 74C96 82 82 84 70 100Z" fill="{c}"/>"##
            );
        }
        H::Slick => {
            let _ = write!(
                b,
                r##"<path d="M70 98C68 66 86 60 102 60C120 60 132 68 130 98C128 82 120 74 100 72C88 72 76 80 70 98Z" fill="{c}"/><path d="M84 66Q100 62 122 72" stroke="{dk}" stroke-width="1.5" fill="none" opacity=".6"/>"##
            );
        }
        H::Bob => {
            let _ = write!(
                b,
                r##"<path d="M68 118C62 70 82 58 100 58C118 58 138 70 132 118L122 118C126 98 122 82 100 78C80 80 76 98 78 118Z" fill="{c}"/>"##
            );
        }
        H::Curly | H::Wild => {
            let r = if p.style == H::Wild { 9.5 } else { 7.5 };
            let mut s = String::new();
            for i in 0..11 {
                let a = (190.0 + i as f32 * 16.0_f32).to_radians();
                let (x, y) = (100.0 + a.cos() * 30.0, 92.0 + a.sin() * 33.0);
                let _ = write!(
                    s,
                    r##"<circle cx="{}" cy="{}" r="{}" fill="{c}"/>"##,
                    f(x),
                    f(y),
                    f(r)
                );
            }
            b.push_str(&s);
        }
    }
}

fn face(b: &mut String, p: &P, shade: &str) {
    let x = p.x;
    let ink = "#2a1d16";
    let brow: String = if p.hair == WHITE || p.hair == GREY {
        "#8a8278".into()
    } else {
        mix(p.hair, "#000000", 0.3)
    };
    let _ = write!(
        b,
        r##"<circle cx="83" cy="112" r="5.5" fill="#e8806a" opacity=".22"/><circle cx="117" cy="112" r="5.5" fill="#e8806a" opacity=".22"/>"##
    );
    if x & MASK != 0 {
        let col = if p.coat == "#1f1a1a" || p.hat == T::TopHat {
            "#1f1a1a"
        } else if p.accent == "#d9b04a" {
            "#d9b04a"
        } else {
            "#f4f0ea"
        };
        let _ = write!(
            b,
            r##"<path d="M74 96C78 84 96 86 100 93C104 86 122 84 126 96C124 110 106 110 100 103C94 110 76 110 74 96Z" fill="{col}" stroke="{}" stroke-width="1"/>"##,
            mix(col, "#000000", 0.4)
        );
    }
    if x & SHADES != 0 {
        b.push_str(r##"<path d="M78 95H122" stroke="#1f1a1a" stroke-width="2"/><rect x="79" y="93" width="18" height="12" rx="5" fill="#1f1a1a"/><rect x="103" y="93" width="18" height="12" rx="5" fill="#1f1a1a"/><path d="M83 96l5 0" stroke="#ffffff" stroke-width="1.4" opacity=".5"/>"##);
    } else {
        let _ = write!(
            b,
            r##"<ellipse cx="89" cy="100" rx="3.2" ry="3.9" fill="{ink}"/><ellipse cx="111" cy="100" rx="3.2" ry="3.9" fill="{ink}"/><circle cx="90.1" cy="98.7" r="1.1" fill="#ffffff"/><circle cx="112.1" cy="98.7" r="1.1" fill="#ffffff"/>"##
        );
        if x & LIPS != 0 {
            let _ = write!(
                b,
                r##"<path d="M85 97l-2.5 -2M93 97l1.6 -2.6M107 97l-1.6 -2.6M115 97l2.5 -2" stroke="{ink}" stroke-width="1.2" stroke-linecap="round"/>"##
            );
        }
    }
    let _ = write!(
        b,
        r##"<path d="M82 90q7-5 14-1M104 89q7-4 14 1" stroke="{brow}" stroke-width="2.6" fill="none" stroke-linecap="round"/>"##
    );
    if x & OLD != 0 {
        let _ = write!(
            b,
            r##"<path d="M78 101l-4 2M122 101l4 2M86 84q14-3 28 0" stroke="{shade}" stroke-width="1.2" fill="none" stroke-linecap="round" opacity=".8"/>"##
        );
    }
    let _ = write!(
        b,
        r##"<path d="M100 101q-4 10 -1 13q3 1 5 -1" stroke="{shade}" stroke-width="1.8" fill="none" stroke-linecap="round"/>"##
    );
    if x & BEARD != 0 {
        let _ = write!(
            b,
            r##"<path d="M71 102C72 134 86 144 100 144C114 144 128 134 129 102C124 120 116 125 100 125C84 125 76 120 71 102Z" fill="{}"/>"##,
            p.hair
        );
    }
    if x & GOATEE != 0 {
        let _ = write!(
            b,
            r##"<path d="M94 126Q100 140 106 126Q100 129 94 126Z" fill="{}"/>"##,
            p.hair
        );
    }
    if x & (MUST | BEARD | GOATEE) != 0 {
        let _ = write!(
            b,
            r##"<path d="M88 117q6-5 12-1q6-4 12 1q-6 4-12 1q-6 3-12-1Z" fill="{}"/>"##,
            p.hair
        );
    }
    if x & LIPS != 0 {
        b.push_str(r##"<path d="M92 119q8 6 16 0q-8 3-16 0Z" fill="#b8464e"/><path d="M92 119q4-2 8 0q4-2 8 0" stroke="#b8464e" stroke-width="1.6" fill="none"/>"##);
    } else {
        b.push_str(r##"<path d="M92 120q8 6 16 0" stroke="#7a3a2c" stroke-width="2.2" fill="none" stroke-linecap="round"/>"##);
    }
    if x & GLASSES != 0 {
        b.push_str(r##"<circle cx="89" cy="100" r="8" fill="#ffffff" fill-opacity=".12" stroke="#3a2a20" stroke-width="2"/><circle cx="111" cy="100" r="8" fill="#ffffff" fill-opacity=".12" stroke="#3a2a20" stroke-width="2"/><path d="M97 99q3-2 6 0M81 99l-9-2M119 99l9-2" stroke="#3a2a20" stroke-width="2" fill="none"/>"##);
    }
    if x & MONOCLE != 0 {
        b.push_str(r##"<circle cx="111" cy="100" r="8" fill="#ffffff" fill-opacity=".15" stroke="#d9b04a" stroke-width="2"/><path d="M118 104Q126 130 120 150" stroke="#d9b04a" stroke-width="1.2" fill="none"/>"##);
    }
}

fn hat(b: &mut String, p: &P) {
    if p.hat == T::None {
        return;
    }
    let c = p.hat_col;
    let dk = mix(c, "#000000", 0.3);
    let hi = mix(c, "#ffffff", 0.25);
    let a = p.accent;
    match p.hat {
        T::None => {}
        T::FlatCap => {
            let _ = write!(
                b,
                r##"<path d="M68 84C66 58 86 50 104 52C124 54 136 66 134 82C120 74 90 74 68 84Z" fill="{c}"/><path d="M68 84C90 74 120 74 134 82C142 84 146 88 140 92C120 84 92 84 70 90Z" fill="{dk}"/><circle cx="100" cy="53" r="2.4" fill="{dk}"/>"##
            );
        }
        T::Sailor => {
            let _ = write!(
                b,
                r##"<ellipse cx="100" cy="62" rx="34" ry="9" fill="{c}" stroke="#c8c4bc" stroke-width="1"/><path d="M72 64C72 74 128 74 128 64V74C128 82 72 82 72 74Z" fill="{c}" stroke="#c8c4bc" stroke-width="1"/><path d="M72 72Q100 80 128 72" stroke="#24486e" stroke-width="4" fill="none"/>"##
            );
        }
        T::Captain | T::Conductor => {
            let top = if p.hat == T::Captain {
                r##"<ellipse cx="100" cy="58" rx="36" ry="9" fill="HI"/>"##
            } else {
                ""
            };
            let _ = write!(
                b,
                r##"<path d="M70 78C68 58 132 58 130 78Z" fill="{c}"/>{}<path d="M70 78Q100 70 130 78" stroke="{a}" stroke-width="4" fill="none"/><path d="M72 80Q100 90 128 80L132 86Q100 100 68 86Z" fill="#1a1414"/><circle cx="100" cy="68" r="5" fill="{a}"/>"##,
                top.replace("HI", &hi)
            );
        }
        T::Straw => {
            let _ = write!(
                b,
                r##"<ellipse cx="100" cy="74" rx="54" ry="13" fill="{c}"/><ellipse cx="100" cy="76" rx="54" ry="13" fill="none" stroke="{dk}" stroke-width="1.2"/><path d="M76 74C76 46 124 46 124 74Z" fill="{hi}"/><path d="M76 66H124V74H76Z" fill="{a}"/>"##
            );
        }
        T::Bicorn => {
            let _ = write!(
                b,
                r##"<path d="M58 80Q100 26 142 80Q100 64 58 80Z" fill="{c}"/><path d="M62 78Q100 64 138 78" stroke="{a}" stroke-width="2" fill="none"/><circle cx="100" cy="60" r="4" fill="{a}"/>"##
            );
        }
        T::Skullcap => {
            let _ = write!(
                b,
                r##"<path d="M70 90C66 58 134 58 130 90C120 74 80 74 70 90Z" fill="{c}"/>"##
            );
        }
        T::TopHat => {
            let _ = write!(
                b,
                r##"<path d="M78 70L80 26H120L122 70Z" fill="{c}"/><path d="M79 60H121V68H79Z" fill="{a}"/><ellipse cx="100" cy="70" rx="38" ry="8" fill="{c}"/><path d="M84 30H92V64H84Z" fill="{hi}" opacity=".25"/>"##
            );
        }
        T::Pillbox => {
            let _ = write!(
                b,
                r##"<g transform="rotate(-8 100 64)"><path d="M80 70V52Q100 46 120 52V70Q100 74 80 70Z" fill="{c}"/><path d="M80 64Q100 68 120 64V70Q100 74 80 70Z" fill="{a}"/><ellipse cx="100" cy="51" rx="20" ry="4" fill="{hi}"/></g>"##
            );
        }
        T::Beret => {
            let _ = write!(
                b,
                r##"<ellipse cx="96" cy="66" rx="38" ry="14" fill="{c}"/><ellipse cx="96" cy="64" rx="34" ry="10" fill="{hi}" opacity=".3"/><path d="M96 52v-6" stroke="{c}" stroke-width="3" stroke-linecap="round"/>"##
            );
        }
        T::Beanie => {
            let _ = write!(
                b,
                r##"<path d="M68 86C66 50 134 50 132 86Z" fill="{c}"/><path d="M66 78H134V90H66Z" fill="{hi}"/><path d="M76 60v18M88 54v24M100 52v26M112 54v24M124 60v18" stroke="{dk}" stroke-width="1.4"/><circle cx="100" cy="48" r="10" fill="#f4f0ea"/>"##
            );
        }
        T::Fur => {
            let _ = write!(
                b,
                r##"<ellipse cx="69" cy="104" rx="8" ry="16" fill="{c}"/><ellipse cx="131" cy="104" rx="8" ry="16" fill="{c}"/><path d="M66 86C64 50 136 50 134 86Z" fill="{dk}"/><path d="M64 80H136V94H64Z" fill="{c}" stroke="{hi}" stroke-width="2" stroke-dasharray="2 3"/>"##
            );
        }
        T::Fedora => {
            let _ = write!(
                b,
                r##"<ellipse cx="100" cy="74" rx="48" ry="10" fill="{dk}"/><path d="M74 74C74 46 126 46 126 74Z" fill="{c}"/><path d="M92 52Q100 60 108 52" stroke="{dk}" stroke-width="2" fill="none"/><path d="M74 66H126V74H74Z" fill="{a}"/>"##
            );
        }
        T::Crown => {
            let _ = write!(
                b,
                r##"<path d="M72 74L72 44L86 58L100 38L114 58L128 44L128 74Z" fill="{c}" stroke="{dk}" stroke-width="1.2"/><path d="M72 66H128V74H72Z" fill="{dk}"/><circle cx="100" cy="70" r="3.2" fill="#b8202a"/><circle cx="86" cy="70" r="2.6" fill="#2a6ab8"/><circle cx="114" cy="70" r="2.6" fill="#2a6ab8"/><circle cx="72" cy="44" r="3" fill="{hi}"/><circle cx="100" cy="38" r="3" fill="{hi}"/><circle cx="128" cy="44" r="3" fill="{hi}"/>"##
            );
        }
        T::Tiara => {
            let _ = write!(
                b,
                r##"<path d="M78 70Q100 50 122 70" stroke="{c}" stroke-width="3" fill="none"/><path d="M94 60L100 50L106 60Z" fill="{c}"/><circle cx="100" cy="58" r="2.4" fill="#e8506a"/>"##
            );
        }
        T::Laurel => {
            let mut s = String::new();
            for side in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let a = (200.0 + i as f32 * 14.0_f32).to_radians();
                    let (x, y) = (100.0 + side * a.cos().abs() * 31.0, 82.0 + a.sin() * 26.0);
                    let rot = side * (40.0 + i as f32 * 12.0);
                    let _ = write!(
                        s,
                        r##"<ellipse cx="{}" cy="{}" rx="7" ry="3.2" fill="{c}" transform="rotate({} {} {})"/>"##,
                        f(x),
                        f(y),
                        f(rot),
                        f(x),
                        f(y)
                    );
                }
            }
            b.push_str(&s);
        }
        T::Headband => {
            let _ = write!(
                b,
                r##"<path d="M71 82Q100 70 129 82" stroke="{c}" stroke-width="4" fill="none"/><circle cx="100" cy="75" r="4" fill="#2a8a7a" stroke="{c}" stroke-width="1.4"/>"##
            );
        }
    }
}
