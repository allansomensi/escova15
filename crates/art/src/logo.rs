//! Game wordmark "Escova 15", viewBox 1000×360, transparent background.
//!
//! "Escova" is set in Playfair Display Bold Italic (ivory, a fine shadow); the "15" is struck
//! in relief on a brass medallion like the currency coin. The figures are the lining "1" and
//! "5" of Playfair Display Bold converted to outlines (SIL Open Font License, see
//! `assets/fonts/OFL-PlayfairDisplay.txt`), so the app icon can reuse them without text.

use crate::kit::f;
use crate::palette::{BRASS, BRASS_HI, BRASS_LINE, BRASS_LO, IVORY};

/// Playfair Display Bold `one.lf`, font units (1000 per em), baseline at y = 0, y down.
const ONE: &str = "M285-718V-98Q285-67 291-50Q297-34 313-28Q329-21 357-21V0Q335-1 296-2Q257-4 215-4Q166-4 118-2Q70-1 43 0V-21Q81-21 102-29Q123-37 132-58Q141-78 141-116V-558Q141-593 131-610Q121-626 97-631Q73-636 31-636V-657Q129-669 188-686Q247-702 285-718Z";
/// Playfair Display Bold `five.lf`, same units, drawn at the origin.
const FIVE: &str = "M441-758Q440-745 439-726Q438-706 438-689Q438-666 440-643Q441-620 445-593H112L97-385Q131-412 172-424Q213-435 260-435Q328-435 380-410Q432-385 462-337Q493-289 493-222Q493-148 457-96Q421-43 360-14Q300 14 224 14Q190 14 154 6Q117-2 89-21Q63-38 49-60Q35-83 35-108Q35-140 56-162Q77-184 113-184Q144-184 164-166Q185-148 185-113Q185-82 168-61Q150-40 121-30Q132-19 154-12Q177-5 204-5Q232-5 257-14Q282-23 301-46Q320-69 331-110Q342-151 342-215Q342-277 326-320Q310-363 282-386Q254-409 215-409Q194-409 161-400Q128-392 94-362L76-366L104-712Q124-708 149-708H347Q382-708 399-719Q416-730 421-758Z";
/// Where the 5 starts after the 1 (its advance, tightened a little).
const FIVE_AT: f32 = 372.0;
/// Ink box of "15" in font units: x0, y0, x1, y1.
const BOX: (f32, f32, f32, f32) = (31.0, -758.0, FIVE_AT + 493.0, 14.0);

/// Path data of "15" (lining Playfair Display Bold figures), font units, ink box [`BOX`].
fn fifteen_d() -> String {
    format!("{ONE}{}", shift(FIVE, FIVE_AT))
}

/// Moves every absolute x coordinate of a path made of M/L/H/V/Q/Z commands by `dx`.
fn shift(d: &str, dx: f32) -> String {
    let mut out = String::new();
    let mut cmd = 'M';
    let mut idx = 0; // index of the number within the current command's argument list
    let mut num = String::new();
    let flush = |num: &mut String, out: &mut String, cmd: char, idx: &mut usize| {
        if num.is_empty() {
            return;
        }
        let v: f32 = num.parse().unwrap();
        let is_x = match cmd {
            'H' => true,
            'V' => false,
            _ => idx.is_multiple_of(2),
        };
        let v = if is_x { v + dx } else { v };
        if !out.ends_with(|c: char| c.is_ascii_alphabetic()) && v >= 0.0 {
            out.push(' ');
        }
        out.push_str(&f(v));
        *idx += 1;
        num.clear();
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            flush(&mut num, &mut out, cmd, &mut idx);
            cmd = c;
            idx = 0;
            out.push(c);
        } else if c == '-' {
            flush(&mut num, &mut out, cmd, &mut idx);
            num.push(c);
        } else if c == ' ' || c == ',' {
            flush(&mut num, &mut out, cmd, &mut idx);
        } else {
            num.push(c);
        }
    }
    flush(&mut num, &mut out, cmd, &mut idx);
    out
}

/// "15" as a path element whose ink box is centered on (cx, cy) and `h` units tall, with
/// extra attributes (fill, stroke...).
pub(crate) fn fifteen(cx: f32, cy: f32, h: f32, attrs: &str) -> String {
    let (x0, y0, x1, y1) = BOX;
    let k = h / (y1 - y0);
    let (tx, ty) = (cx - (x0 + x1) / 2.0 * k, cy - (y0 + y1) / 2.0 * k);
    format!(
        r#"<path d="{}" transform="translate({} {}) scale({})" {attrs}/>"#,
        fifteen_d(),
        f(tx),
        f(ty),
        k
    )
}

/// How the brass medallion is drawn.
pub(crate) struct Medal<'a> {
    /// Prefix of its gradient ids (unique per document).
    pub id: &'a str,
    /// Beads on the rim (0 for none).
    pub beads: usize,
    /// Small lozenge mint marks above and below the figures.
    pub marks: bool,
    /// Height of "15" on the radius-100 grid.
    pub figures: f32,
    /// Figures cut into the metal (dark, with a bright lower lip) instead of raised.
    pub engraved: bool,
    /// Extra outline added to the figures (font units), to strengthen hairlines at small sizes.
    pub bold: f32,
}

/// Brass medallion with beaded rim and "15", centered on (cx, cy), radius `r`, with a soft
/// shadow below it.
pub(crate) fn medallion(cx: f32, cy: f32, r: f32, m: &Medal) -> String {
    let p = m.id;
    let u = r / 100.0; // drawn on a radius-100 grid
    let mut s = format!(
        r##"<defs><linearGradient id="{p}rim" x1="0.18" y1="0.08" x2="0.82" y2="0.92"><stop offset="0" stop-color="{BRASS_HI}"/><stop offset="0.5" stop-color="{BRASS}"/><stop offset="1" stop-color="#83601f"/></linearGradient><radialGradient id="{p}field" cx="0.4" cy="0.34" r="0.72"><stop offset="0" stop-color="#ddb965"/><stop offset="0.6" stop-color="#ba903c"/><stop offset="1" stop-color="#916a27"/></radialGradient><linearGradient id="{p}wall" x1="0.2" y1="0.1" x2="0.8" y2="0.9"><stop offset="0" stop-color="{BRASS_LO}"/><stop offset="1" stop-color="#fbeec4"/></linearGradient><linearGradient id="{p}relief" x1="0.2" y1="0" x2="0.6" y2="1"><stop offset="0" stop-color="#fff5d6"/><stop offset="0.55" stop-color="#ecd28e"/><stop offset="1" stop-color="#c89f4c"/></linearGradient><linearGradient id="{p}cut" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3f2c0e"/><stop offset="1" stop-color="#6a4c1c"/></linearGradient></defs>"##
    );
    let circle = |rr: f32, attrs: &str| {
        format!(
            r#"<circle cx="{}" cy="{}" r="{}" {attrs}/>"#,
            f(cx),
            f(cy),
            f(rr * u)
        )
    };
    // soft shadow on the table
    for (dr, o) in [(3.0, 0.16), (1.2, 0.22), (-0.6, 0.3)] {
        s += &format!(
            r##"<circle cx="{}" cy="{}" r="{}" fill="#03100a" opacity="{o}"/>"##,
            f(cx + 1.5 * u),
            f(cy + 4.5 * u),
            f((100.0 + dr) * u)
        );
    }
    s += &circle(100.0, &format!(r##"fill="{BRASS_LINE}""##));
    s += &circle(97.4, &format!(r##"fill="url(#{p}rim)""##));
    if m.beads > 0 {
        let mut d = String::new();
        let mut sh = String::new();
        let br = 3.4 * u;
        for k in 0..m.beads {
            let a = (k as f32 * 360.0 / m.beads as f32).to_radians();
            let (x, y) = (cx + 88.8 * u * a.cos(), cy + 88.8 * u * a.sin());
            d += &format!(
                "M{} {}a{b} {b} 0 1 0 {d2} 0a{b} {b} 0 1 0-{d2} 0Z",
                f(x - br),
                f(y),
                b = f(br),
                d2 = f(2.0 * br)
            );
            sh += &format!(
                "M{} {}a{b} {b} 0 1 0 {d2} 0a{b} {b} 0 1 0-{d2} 0Z",
                f(x - br + 0.5 * u),
                f(y + 1.1 * u),
                b = f(br),
                d2 = f(2.0 * br)
            );
        }
        s += &format!(
            r##"<path d="{sh}" fill="{BRASS_LO}" opacity="0.55"/><path d="{d}" fill="url(#{p}relief)"/>"##
        );
    }
    s += &circle(80.0, &format!(r##"fill="url(#{p}wall)""##));
    s += &circle(77.6, &format!(r##"fill="url(#{p}field)""##));
    s += &circle(
        70.0,
        &format!(
            r##"fill="none" stroke="{BRASS_LO}" stroke-width="{}" opacity="0.7""##,
            f(1.6 * u)
        ),
    );
    if m.marks {
        for dy in [-61.0f32, 61.0] {
            let (x, y) = (cx, cy + dy * u);
            s += &format!(
                r##"<path d="M{} {}L{} {}L{} {}L{} {}Z" fill="url(#{p}relief)" stroke="{BRASS_LINE}" stroke-width="{}" stroke-linejoin="round"/>"##,
                f(x),
                f(y - 7.0 * u),
                f(x + 5.0 * u),
                f(y),
                f(x),
                f(y + 7.0 * u),
                f(x - 5.0 * u),
                f(y),
                f(1.4 * u)
            );
        }
    }
    let h = m.figures * u;
    let fu = 772.0 / m.figures; // font units per grid unit
    let join = r#"stroke-linejoin="round""#;
    if m.engraved {
        // cut into the metal: a bright lip along the lower right edge, then the dark cut
        let w = f(m.bold + 1.0 * fu);
        s += &fifteen(
            cx + 1.1 * u,
            cy + 1.7 * u,
            h,
            &format!(
                r##"fill="#fff1c4" stroke="#fff1c4" stroke-width="{w}" {join} opacity="0.85""##
            ),
        );
        s += &fifteen(
            cx,
            cy,
            h,
            &format!(r##"fill="url(#{p}cut)" stroke="url(#{p}cut)" stroke-width="{w}" {join}"##),
        );
    } else {
        // in relief: a soft shadow, then the face with a dark brass edge
        s += &fifteen(
            cx + 1.4 * u,
            cy + 2.6 * u,
            h,
            &format!(
                r##"fill="{BRASS_LO}" stroke="{BRASS_LO}" stroke-width="{}" {join} opacity="0.65""##,
                f(m.bold + 0.1)
            ),
        );
        s += &fifteen(
            cx,
            cy,
            h,
            &format!(
                r##"fill="url(#{p}relief)" stroke="{BRASS_LINE}" stroke-width="{}" {join}"##,
                f(m.bold + 2.4 * fu)
            ),
        );
    }
    // thin bright bevel on the rim
    let (a0, a1) = (200.0f32.to_radians(), 250.0f32.to_radians());
    let rr = 98.6 * u;
    s += &format!(
        r##"<path d="M{} {}A{} {} 0 0 1 {} {}" fill="none" stroke="#fff7dc" stroke-width="{}" stroke-linecap="round" opacity="0.8"/>"##,
        f(cx + rr * a0.cos()),
        f(cy + rr * a0.sin()),
        f(rr),
        f(rr),
        f(cx + rr * a1.cos()),
        f(cy + rr * a1.sin()),
        f(1.2 * u)
    );
    s
}

/// A fine rule ending in dots with a small lozenge in the middle.
fn rule(x0: f32, x1: f32, y: f32) -> String {
    let m = (x0 + x1) / 2.0;
    format!(
        r##"<path d="M{} {y}H{}M{} {y}H{}" stroke="{BRASS}" stroke-width="2.4" stroke-linecap="round"/><path d="M{m} {}L{} {y}L{m} {}L{} {y}Z" fill="{BRASS}"/><circle cx="{}" cy="{y}" r="3.6" fill="{BRASS}"/><circle cx="{}" cy="{y}" r="3.6" fill="{BRASS}"/>"##,
        f(x0 + 12.0),
        f(m - 22.0),
        f(m + 22.0),
        f(x1 - 12.0),
        f(y - 9.0),
        f(m + 12.0),
        f(y + 9.0),
        f(m - 12.0),
        f(x0),
        f(x1),
        y = f(y),
        m = f(m)
    )
}

pub fn svg() -> String {
    let mut s = format!(
        r##"<defs><linearGradient id="ink" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fdf8ec"/><stop offset="0.55" stop-color="{IVORY}"/><stop offset="1" stop-color="#e4cf98"/></linearGradient></defs>"##
    );
    let word =
        r#"font-family="Playfair Display" font-style="italic" font-weight="700" font-size="200""#;
    let (wx, wy) = (44.0, 226.0);
    s += &format!(
        r##"<text x="{}" y="{}" {word} fill="#050f0a" opacity="0.5">Escova</text>"##,
        f(wx + 3.0),
        f(wy + 5.0)
    );
    s += &format!(
        r##"<text x="{}" y="{}" {word} fill="url(#ink)">Escova</text>"##,
        f(wx),
        f(wy)
    );
    s += &rule(70.0, 640.0, 282.0);
    s += &medallion(
        836.0,
        176.0,
        116.0,
        &Medal {
            id: "m",
            beads: 44,
            marks: true,
            figures: 84.0,
            engraved: true,
            bold: 6.0,
        },
    );
    crate::doc(1000, 360, &s)
}

#[cfg(test)]
mod tests {
    use resvg::{tiny_skia, usvg};
    use std::sync::Arc;

    fn options() -> usvg::Options<'static> {
        let mut db = usvg::fontdb::Database::new();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().extension().is_some_and(|x| x == "ttf") {
                db.load_font_data(std::fs::read(e.path()).unwrap());
            }
        }
        usvg::Options {
            fontdb: Arc::new(db),
            ..Default::default()
        }
    }

    #[test]
    fn logo_parses_and_renders_with_the_game_fonts() {
        let s = super::svg();
        assert!(s.starts_with("<svg") && s.ends_with("</svg>"));
        assert!(s.contains(r#"font-family="Playfair Display""#));
        assert!(!s.contains("<image") && !s.contains("<style"));
        let opt = options();
        let tree = usvg::Tree::from_str(&s, &opt).expect("logo parses");
        assert_eq!((tree.size().width(), tree.size().height()), (1000.0, 360.0));
        let mut pm = tiny_skia::Pixmap::new(1000, 360).unwrap();
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
        // the word renders (text found in the fonts), the corners stay transparent
        let ink = |x0: u32, x1: u32| {
            (60..300)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| pm.pixel(x, y).unwrap().alpha() > 200)
                .count()
        };
        assert!(ink(40, 680) > 20_000, "the word Escova did not render");
        assert!(ink(700, 960) > 30_000, "the medallion did not render");
        assert_eq!(pm.pixel(2, 2).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(997, 357).unwrap().alpha(), 0);
    }

    #[test]
    fn fifteen_is_well_formed() {
        let d = super::fifteen_d();
        assert!(!d.contains("NaN") && d.matches('Z').count() == 2);
    }
}
