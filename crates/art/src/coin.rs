//! The currency: an antique brass coin seen from the front, viewBox 128×128.
//!
//! A darker brass edge line, a polished rim with fine beading, a slightly recessed field and,
//! in the middle, the rosette of the Spanish "oro" struck in relief: eight petals around a
//! round boss, outlined with an engraved line so it still reads at 28 px.

use crate::kit::f;
use crate::palette::{BRASS, BRASS_HI, BRASS_LINE, BRASS_LO};

/// Lens-shaped petal from the center outward, `w` is its half width.
fn petal(cx: f32, cy: f32, deg: f32, r0: f32, r1: f32, w: f32) -> String {
    let a = deg.to_radians();
    let (ux, uy) = (a.cos(), a.sin());
    let (nx, ny) = (-uy * w * 1.33, ux * w * 1.33);
    let at = |r: f32| (cx + ux * r, cy + uy * r);
    let (x0, y0) = at(r0);
    let (x1, y1) = at(r1);
    let (ma, mb) = (at(r0 + (r1 - r0) * 0.22), at(r0 + (r1 - r0) * 0.7));
    format!(
        "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
        f(x0),
        f(y0),
        f(ma.0 + nx),
        f(ma.1 + ny),
        f(mb.0 + nx),
        f(mb.1 + ny),
        f(x1),
        f(y1),
        f(mb.0 - nx),
        f(mb.1 - ny),
        f(ma.0 - nx),
        f(ma.1 - ny),
        f(x0),
        f(y0)
    )
}

pub fn svg() -> String {
    let (c, r) = (64.0f32, 59.0f32);
    let mut s = String::new();
    s += &format!(
        r##"<defs><linearGradient id="rim" x1="0.18" y1="0.08" x2="0.82" y2="0.92"><stop offset="0" stop-color="{BRASS_HI}"/><stop offset="0.48" stop-color="{BRASS}"/><stop offset="1" stop-color="#8a6326"/></linearGradient><radialGradient id="field" cx="0.4" cy="0.36" r="0.7"><stop offset="0" stop-color="#d8b261"/><stop offset="0.62" stop-color="#b58b39"/><stop offset="1" stop-color="#916a27"/></radialGradient><linearGradient id="wall" x1="0.2" y1="0.1" x2="0.8" y2="0.9"><stop offset="0" stop-color="{BRASS_LO}"/><stop offset="1" stop-color="#fbeec4"/></linearGradient><linearGradient id="relief" x1="0.25" y1="0.1" x2="0.75" y2="0.9"><stop offset="0" stop-color="#fcf0c8"/><stop offset="1" stop-color="#d0a64e"/></linearGradient></defs>"##
    );
    // edge line, polished rim
    s += &format!(
        r##"<circle cx="64" cy="64" r="{}" fill="{BRASS_LINE}"/>"##,
        f(r)
    );
    s += &format!(
        r##"<circle cx="64" cy="64" r="{}" fill="url(#rim)"/>"##,
        f(r - 1.8)
    );
    // beading on the rim
    let n = 36;
    let mut beads = String::new();
    let mut shade = String::new();
    for k in 0..n {
        let a = (k as f32 * 360.0 / n as f32).to_radians();
        let (x, y) = (c + 52.6 * a.cos(), c + 52.6 * a.sin());
        beads += &format!(
            "M{} {}a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0Z",
            f(x - 2.5),
            f(y)
        );
        shade += &format!(
            "M{} {}a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0Z",
            f(x - 2.0),
            f(y + 0.7)
        );
    }
    s += &format!(
        r##"<path d="{shade}" fill="{BRASS_LO}" opacity="0.55"/><path d="{beads}" fill="url(#relief)"/>"##
    );
    // recessed field: a shadowed wall at the top left, a lit one at the bottom right
    s += r##"<circle cx="64" cy="64" r="47.2" fill="url(#wall)"/>"##;
    s += r##"<circle cx="64" cy="64" r="45.6" fill="url(#field)"/>"##;
    // a fine engraved ring around the rosette
    s += &format!(
        r##"<circle cx="64" cy="64" r="40.5" fill="none" stroke="{BRASS_LO}" stroke-width="1.2" opacity="0.7"/>"##
    );
    // rosette in relief: eight petals and a boss, outlined by an engraved line
    let mut petals = String::new();
    for k in 0..8 {
        let deg = k as f32 * 45.0 - 90.0;
        let (len, w) = if k % 2 == 0 { (36.0, 8.2) } else { (26.0, 6.2) };
        petals += &petal(c, c, deg, 4.0, len, w);
    }
    s += &format!(
        r##"<path d="{petals}" fill="{BRASS_LO}" opacity="0.6" transform="translate(0.9 1.4)"/>"##
    );
    s += &format!(
        r##"<path d="{petals}" fill="url(#relief)" stroke="{BRASS_LINE}" stroke-width="2.3" stroke-linejoin="round"/>"##
    );
    // petal ribs
    let mut ribs = String::new();
    for k in (0..8).step_by(2) {
        let a = (k as f32 * 45.0 - 90.0).to_radians();
        ribs += &format!(
            "M{} {}L{} {}",
            f(c + 12.0 * a.cos()),
            f(c + 12.0 * a.sin()),
            f(c + 27.0 * a.cos()),
            f(c + 27.0 * a.sin())
        );
    }
    s += &format!(
        r##"<path d="{ribs}" stroke="{BRASS_LO}" stroke-width="1.3" stroke-linecap="round" opacity="0.75"/>"##
    );
    s += &format!(
        r##"<circle cx="64" cy="64" r="9" fill="url(#rim)" stroke="{BRASS_LINE}" stroke-width="2"/>"##
    );
    s += r##"<circle cx="61.8" cy="61.6" r="3" fill="#fff6da" opacity="0.8"/>"##;
    // bright bevels: the outer rim catches the light at the top left, the field wall below
    s += r##"<path d="M17.5 50A48 48 0 0 1 50 17.5" fill="none" stroke="#fff7dc" stroke-width="1.4" stroke-linecap="round" opacity="0.75"/>"##;
    crate::doc(128, 128, &s)
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn coin_is_valid_round_and_opaque() {
        let s = super::svg();
        check("coin", &s, 12_000);
        let pm = render(&s, 128, 128);
        // corners transparent, center opaque brass
        assert_eq!(pm.pixel(1, 1).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(126, 126).unwrap().alpha(), 0);
        let mid = pm.pixel(64, 30).unwrap();
        assert_eq!(mid.alpha(), 255);
        assert!(mid.red() > mid.blue(), "the coin is golden");
        // still renders at small sizes
        let small = render(&s, 28, 28);
        assert_eq!(small.pixel(14, 14).unwrap().alpha(), 255);
    }
}
