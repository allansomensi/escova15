//! Application icon: a rounded tile of deep green baize framed by a thin brass rule, with the
//! brass "15" medallion of the logo in the middle. No text: the figures are outlines.
//!
//! `svg()` is the full picture (viewBox 256×256, transparent outside the tile); `svg_small()`
//! is the same picture for 16 to 32 px: the tile fills the square, the rim loses its beads,
//! and the figures are cut dark into the metal and slightly emboldened.
//!
//! Android's adaptive icon is the same picture in two layers, each 108 dp square (viewBox
//! 256×256 here) that the launcher cuts to its own shape: `adaptive_background()` is the felt
//! to every edge, `adaptive_foreground()` the medallion inside the 66 dp safe zone.

use crate::kit::f;
use crate::logo::{medallion, Medal};
use crate::palette::{BRASS, FELT};

/// Felt gradient, lit a little above the center.
fn felt_defs(id: &str) -> String {
    format!(
        r##"<radialGradient id="{id}" cx="0.5" cy="0.4" r="0.78"><stop offset="0" stop-color="#217052"/><stop offset="0.55" stop-color="{FELT}"/><stop offset="1" stop-color="#0d3829"/></radialGradient>"##
    )
}

/// Banknote-like guilloche: a ring of fine offset circles, barely lighter than the felt.
fn guilloche(cx: f32, cy: f32, n: usize, off: f32, r: f32) -> String {
    let mut d = String::new();
    for k in 0..n {
        let a = (k as f32 * 360.0 / n as f32).to_radians();
        let (x, y) = (cx + off * a.cos(), cy + off * a.sin());
        d += &format!("M{} {}a{r} {r} 0 1 0 {d2} 0a{r} {r} 0 1 0-{d2} 0", f(x - r), f(y), r = f(r), d2 = f(2.0 * r));
    }
    format!(r##"<path d="{d}" fill="none" stroke="#e9f2d8" stroke-width="0.8" opacity="0.07"/>"##)
}

pub fn svg() -> String {
    let mut s = format!("<defs>{}</defs>", felt_defs("felt"));
    // the tile, a darker edge line, the felt
    s += r##"<rect x="6" y="6" width="244" height="244" rx="54" fill="#0a2c20"/>"##;
    s += r##"<rect x="7.5" y="7.5" width="241" height="241" rx="52.5" fill="url(#felt)"/>"##;
    s += &guilloche(128.0, 128.0, 36, 22.0, 80.0);
    // brass frame: a rule and a hairline inside it, lozenges at the middle of each side
    s += &format!(r##"<rect x="20" y="20" width="216" height="216" rx="40" fill="none" stroke="{BRASS}" stroke-width="3"/>"##);
    s += &format!(r##"<rect x="27" y="27" width="202" height="202" rx="33" fill="none" stroke="{BRASS}" stroke-width="1.2" opacity="0.6"/>"##);
    for (x, y, h) in [(128.0, 20.0, true), (128.0, 236.0, true), (20.0, 128.0, false), (236.0, 128.0, false)] {
        let (a, b) = if h { (9.0, 5.0) } else { (5.0, 9.0) };
        s += &format!(
            r##"<path d="M{} {}L{} {}L{} {}L{} {}Z" fill="{BRASS}" stroke="#0c3627" stroke-width="2"/>"##,
            f(x - a),
            f(y),
            f(x),
            f(y - b),
            f(x + a),
            f(y),
            f(x),
            f(y + b)
        );
    }
    s += &medallion(128.0, 126.0, 85.0, &Medal { id: "c", beads: 36, marks: false, figures: 94.0, engraved: true, bold: 14.0 });
    crate::doc(256, 256, &s)
}

pub fn svg_small() -> String {
    let mut s = format!("<defs>{}</defs>", felt_defs("felt"));
    s += r##"<rect width="256" height="256" rx="40" fill="#0a2c20"/>"##;
    s += r##"<rect x="4" y="4" width="248" height="248" rx="36" fill="url(#felt)"/>"##;
    s += &format!(r##"<rect x="17" y="17" width="222" height="222" rx="26" fill="none" stroke="{BRASS}" stroke-width="7"/>"##);
    s += &medallion(128.0, 127.0, 96.0, &Medal { id: "c", beads: 0, marks: false, figures: 104.0, engraved: true, bold: 34.0 });
    crate::doc(256, 256, &s)
}

/// The adaptive icon's back layer: the felt and its guilloche, to every edge.
pub fn adaptive_background() -> String {
    let mut s = format!("<defs>{}</defs>", felt_defs("felt"));
    s += r##"<rect width="256" height="256" fill="url(#felt)"/>"##;
    s += &guilloche(128.0, 128.0, 36, 20.0, 70.0);
    // a brass ring around the medallion, inside every launcher's mask
    s += &format!(r##"<circle cx="128" cy="128" r="78" fill="none" stroke="{BRASS}" stroke-width="2.2" opacity="0.75"/>"##);
    crate::doc(256, 256, &s)
}

/// The adaptive icon's front layer: the medallion, in the safe zone (a circle of 66 of the
/// 108 dp), on transparent. `small` draws the bolder medallion of tiny sizes (the
/// notification icon).
pub fn adaptive_foreground(small: bool) -> String {
    let medal = if small {
        Medal { id: "c", beads: 0, marks: false, figures: 104.0, engraved: true, bold: 34.0 }
    } else {
        Medal { id: "c", beads: 36, marks: false, figures: 94.0, engraved: true, bold: 14.0 }
    };
    let r = if small { 112.0 } else { 64.0 };
    crate::doc(256, 256, &medallion(128.0, 126.0, r, &medal))
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn app_icons_are_valid() {
        check("app_icon", &super::svg(), 40_000);
        check("app_icon_small", &super::svg_small(), 40_000);
    }

    #[test]
    fn corners_are_transparent_and_the_tile_is_opaque() {
        let pm = render(&super::svg(), 256, 256);
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255), (10, 10)] {
            assert_eq!(pm.pixel(x, y).unwrap().alpha(), 0, "corner ({x}, {y})");
        }
        assert_eq!(pm.pixel(128, 12).unwrap().alpha(), 255);
        assert_eq!(pm.pixel(128, 128).unwrap().alpha(), 255);
    }

    #[test]
    fn adaptive_layers() {
        check("adaptive_background", &super::adaptive_background(), 40_000);
        check("adaptive_foreground", &super::adaptive_foreground(false), 40_000);
        let bg = render(&super::adaptive_background(), 108, 108);
        assert_eq!(bg.pixel(0, 0).unwrap().alpha(), 255, "the felt reaches the corners");
        let fg = render(&super::adaptive_foreground(false), 108, 108);
        assert_eq!(fg.pixel(0, 0).unwrap().alpha(), 0, "the medallion leaves the corners");
        assert_eq!(fg.pixel(54, 54).unwrap().alpha(), 255);
        // nothing outside the 66 dp safe zone
        for (x, y) in [(54, 18), (54, 92), (18, 54), (92, 54)] {
            assert_eq!(fg.pixel(x, y).unwrap().alpha(), 0, "({x}, {y})");
        }
    }

    #[test]
    fn renders_at_every_size() {
        for px in [16, 32, 256] {
            for s in [super::svg(), super::svg_small()] {
                let pm = render(&s, px, px);
                let c = pm.pixel(px / 2, px / 2).unwrap();
                assert_eq!(c.alpha(), 255, "{px} px center");
            }
        }
    }
}
