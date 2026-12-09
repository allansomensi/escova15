//! Monochrome line icons: viewBox 128×128, pure white so the game can tint them, strokes 9
//! units wide with round caps and joins, filling roughly the central 104×104.
//!
//! The generic interface pictograms in [`lucide`] (home, gear, lock, arrows...) are adapted
//! from Lucide (ISC license, see `crates/art/LICENSE-lucide.txt`): rescaled from its 24-unit
//! grid by 5.2 and drawn a touch finer than the original weight. Every other icon (the four
//! Spanish suits, coin, broom, cards, deck, hand, felt, ring, laurel, settebello, sevens,
//! primiera, map, scroll, podium, medal, music note) is an original drawing for Escova 15.

use crate::Icon;
use crate::kit::{f, poly};

/// Wraps the icon body in the shared stroke style.
fn doc(body: &str) -> String {
    crate::doc(
        128,
        128,
        &format!(
            r##"<g fill="none" stroke="#fff" stroke-width="9" stroke-linecap="round" stroke-linejoin="round">{body}</g>"##
        ),
    )
}

/// A solid white shape (no stroke, so its tips stay sharp).
fn solid(d: &str) -> String {
    format!(r##"<path fill="#fff" stroke="none" d="{d}"/>"##)
}

/// A stroked path.
fn p(d: &str) -> String {
    format!(r#"<path d="{d}"/>"#)
}

fn circle(cx: f32, cy: f32, r: f32) -> String {
    format!(r#"<circle cx="{}" cy="{}" r="{}"/>"#, f(cx), f(cy), f(r))
}

fn dot(cx: f32, cy: f32, r: f32) -> String {
    format!(
        r##"<circle fill="#fff" stroke="none" cx="{}" cy="{}" r="{}"/>"##,
        f(cx),
        f(cy),
        f(r)
    )
}

/// Rounded rectangle as path data (clockwise).
fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (x1, y1) = (x + w, y + h);
    format!(
        "M{} {}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}H{}A{r} {r} 0 0 1 {} {}V{}A{r} {r} 0 0 1 {} {}Z",
        f(x + r),
        f(y),
        f(x1 - r),
        f(x1),
        f(y + r),
        f(y1 - r),
        f(x1 - r),
        f(y1),
        f(x + r),
        f(x),
        f(y1 - r),
        f(y + r),
        f(x + r),
        f(y),
        r = f(r)
    )
}

/// Lens-shaped leaf or petal from (x0, y0) to (x1, y1), `w` controls the width (the widest
/// point is about 0.75 `w` from the axis), `bias` moves the widest point toward the base.
fn leaf(x0: f32, y0: f32, x1: f32, y1: f32, w: f32, bias: f32) -> String {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * w, dx / len * w);
    let (a, b) = (0.15 * bias, 0.55 + 0.1 * (1.0 - bias));
    format!(
        "M{} {}C{} {} {} {} {} {}C{} {} {} {} {} {}Z",
        f(x0),
        f(y0),
        f(x0 + dx * a + nx),
        f(y0 + dy * a + ny),
        f(x0 + dx * b + nx),
        f(y0 + dy * b + ny),
        f(x1),
        f(y1),
        f(x0 + dx * b - nx),
        f(y0 + dy * b - ny),
        f(x0 + dx * a - nx),
        f(y0 + dy * a - ny),
        f(x0),
        f(y0)
    )
}

/// The figure 7 in the box (x, y, w, h), as path data for a stroke.
fn seven(x: f32, y: f32, w: f32, h: f32) -> String {
    format!(
        "M{} {}H{}C{} {} {} {} {} {}",
        f(x),
        f(y),
        f(x + w),
        f(x + w * 0.62),
        f(y + h * 0.32),
        f(x + w * 0.4),
        f(y + h * 0.64),
        f(x + w * 0.36),
        f(y + h)
    )
}

/// A playing card: rounded rectangle centered on (cx, cy), turned `a` degrees.
#[derive(Clone, Copy)]
struct Card {
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    r: f32,
    a: f32,
}

impl Card {
    fn tf(&self) -> String {
        if self.a == 0.0 {
            String::new()
        } else {
            format!(
                r#" transform="rotate({} {} {})""#,
                f(self.a),
                f(self.cx),
                f(self.cy)
            )
        }
    }

    fn path(&self, grow: f32) -> String {
        rrect(
            self.cx - self.w / 2.0 - grow,
            self.cy - self.h / 2.0 - grow,
            self.w + 2.0 * grow,
            self.h + 2.0 * grow,
            self.r + grow,
        )
    }

    fn outline(&self) -> String {
        format!(r#"<path d="{}"{}/>"#, self.path(0.0), self.tf())
    }
}

/// Gap kept between a line and a shape drawn in front of it (outer edge to outer edge).
const GAP: f32 = 5.5;

/// Grow applied to a card outline to make the hole it cuts in the layers behind it.
const CUT: f32 = 4.5 + GAP;

/// An area cleared in every layer drawn before it: path data and optional transform.
type Hole = Option<(String, String)>;

impl Card {
    fn cut(&self) -> Hole {
        Some((self.path(CUT), self.tf()))
    }
}

/// Draws `layers` back to front; each layer is clipped away under the holes of every later
/// layer, so overlapping outlines stay clean.
fn layered(layers: &[(String, Hole)]) -> String {
    let mut body = String::from("<defs>");
    for (i, (_, hole)) in layers.iter().enumerate() {
        if let Some((d, tf)) = hole {
            body += &format!(
                r#"<clipPath id="h{i}"><path clip-rule="evenodd" d="M-128-128H256V256H-128Z{d}"{tf}/></clipPath>"#
            );
        }
    }
    body.push_str("</defs>");
    for (i, (layer, _)) in layers.iter().enumerate() {
        let mut s = layer.clone();
        for (j, (_, hole)) in layers.iter().enumerate().skip(i + 1) {
            if hole.is_some() {
                s = format!(r#"<g clip-path="url(#h{j})">{s}</g>"#);
            }
        }
        body.push_str(&s);
    }
    body
}

/// Rotates `(x, y)` by `a` degrees around `(cx, cy)`.
fn turn(x: f32, y: f32, cx: f32, cy: f32, a: f32) -> (f32, f32) {
    let (s, c) = a.to_radians().sin_cos();
    let (dx, dy) = (x - cx, y - cy);
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}

// ───────────────────────── original game icons ─────────────────────────

/// Currency: a ring with a six-petal compass rosette.
fn coin() -> String {
    let mut s = circle(64.0, 64.0, 49.0);
    let (len, rho) = (32.0, 20.0);
    let mut d = String::new();
    for k in 0..6 {
        let a = (k as f32 * 60.0 - 90.0).to_radians();
        let (x, y) = (64.0 + len * a.cos(), 64.0 + len * a.sin());
        d += &format!(
            "M64 64A{r} {r} 0 0 1 {x} {y}A{r} {r} 0 0 1 64 64Z",
            r = f(rho),
            x = f(x),
            y = f(y)
        );
    }
    s += &solid(&d);
    doc(&s)
}

/// Spanish oro: a ring, a radiant sun of short rays, a solid boss.
fn suit_coins() -> String {
    let mut s = circle(64.0, 64.0, 49.0);
    s += &dot(64.0, 64.0, 12.0);
    let mut rays = String::new();
    for k in 0..12 {
        let a = (k as f32 * 30.0).to_radians();
        let (r0, r1) = (22.0, if k % 3 == 0 { 34.0 } else { 31.0 });
        rays += &format!(
            "M{} {}L{} {}",
            f(64.0 + r0 * a.cos()),
            f(64.0 + r0 * a.sin()),
            f(64.0 + r1 * a.cos()),
            f(64.0 + r1 * a.sin())
        );
    }
    s += &format!(r#"<path stroke-width="6" d="{rays}"/>"#);
    doc(&s)
}

/// Spanish copa: a chalice with a wide bowl, a knotted stem and a domed foot.
fn suit_cups() -> String {
    let mut s = p("M26 20H102C102 48 86 64 64 64C42 64 26 48 26 20Z");
    s += &p("M64 64V98");
    s += &solid("M53 81C53 75 58 73 64 73C70 73 75 75 75 81C75 87 70 89 64 89C58 89 53 87 53 81Z");
    s += &p("M40 110Q44 98 64 98Q84 98 88 110Z");
    doc(&s)
}

/// Spanish espada: a straight sword, point up.
fn suit_swords() -> String {
    let mut s = p("M64 12L73 26V80H55V26Z");
    s += &p("M36 92Q38 84 48 84H80Q90 84 92 92");
    s += &p("M64 88V102");
    s += &dot(64.0, 110.0, 8.0);
    doc(&s)
}

/// Spanish basto: a knotted wooden cudgel, leaning right.
fn suit_clubs() -> String {
    let body = "M-8 50C-9 26-13 0-15-22C-17-42-10-54 0-54C10-54 17-42 15-22C13 0 9 26 8 50C8 56-8 56-8 50Z";
    let stubs = "M-15-24L-26-31M14-36L23-43M13-4L24-11M-11 18L-21 12";
    let s = format!(
        r#"<g transform="translate(64 64) rotate(30)"><path d="{body}"/><path d="{stubs}"/>{}</g>"#,
        dot(-1.0, -37.0, 4.0)
    );
    doc(&s)
}

/// Escova: a corn broom, handle up and to the right.
fn broom() -> String {
    let s = format!(
        r#"<g transform="translate(64 64) rotate(40)">{}{}{}{}</g>"#,
        p("M0-62V-18"),
        solid(&rrect(-12.0, -18.0, 24.0, 13.0, 3.0)),
        p("M-11 -1L-26 52Q0 60 26 52L11-1Z"),
        p("M-5 13L-9 46M5 13L9 46")
    );
    doc(&s)
}

/// The seven of coins: a card with a 7 and a coin.
fn sette_bello() -> String {
    let mut s = p(&rrect(24.0, 12.0, 80.0, 104.0, 11.0));
    s += &p(&seven(38.0, 28.0, 30.0, 42.0));
    s += &circle(77.0, 91.0, 12.0);
    s += &dot(77.0, 91.0, 3.5);
    doc(&s)
}

/// Four cards fanned from a common pivot; the front one shows a 7.
fn sevens() -> String {
    let (px, py) = (64.0, 114.0);
    let angles = [-33.0, -11.0, 11.0, 33.0];
    let (w, h) = (40.0, 58.0);
    let mut layers = Vec::new();
    for (i, a) in angles.iter().enumerate() {
        let (cx, cy) = turn(px, py - 46.0, px, py, *a);
        let c = Card {
            cx,
            cy,
            w,
            h,
            r: 7.0,
            a: *a,
        };
        let mut el = c.outline();
        if i == angles.len() - 1 {
            el += &format!(
                r#"<path d="{}"{}/>"#,
                seven(cx - 9.0, cy - 15.0, 17.0, 28.0),
                c.tf()
            );
        }
        layers.push((el, c.cut()));
    }
    doc(&layered(&layers))
}

/// Two cards fanned.
fn cards() -> String {
    let back = Card {
        cx: 50.0,
        cy: 62.0,
        w: 54.0,
        h: 78.0,
        r: 9.0,
        a: -14.0,
    };
    let front = Card {
        cx: 78.0,
        cy: 68.0,
        w: 54.0,
        h: 78.0,
        r: 9.0,
        a: 10.0,
    };
    let (dx, dy) = (front.cx, front.cy);
    let pip = solid(&poly(&[
        (dx, dy - 13.0),
        (dx + 9.0, dy),
        (dx, dy + 13.0),
        (dx - 9.0, dy),
    ]));
    let fe = format!(r#"{}<g{}>{pip}</g>"#, front.outline(), front.tf());
    doc(&layered(&[(back.outline(), back.cut()), (fe, front.cut())]))
}

/// A stack of card backs.
fn deck() -> String {
    let mut layers = Vec::new();
    for k in (0..3).rev() {
        let k = k as f32;
        let c = Card {
            cx: 54.0 + 13.0 * k,
            cy: 74.0 - 13.0 * k,
            w: 62.0,
            h: 80.0,
            r: 9.0,
            a: 0.0,
        };
        let mut el = c.outline();
        if k == 0.0 {
            el += &solid(&poly(&[
                (c.cx, c.cy - 18.0),
                (c.cx + 12.0, c.cy),
                (c.cx, c.cy + 18.0),
                (c.cx - 12.0, c.cy),
            ]));
        }
        layers.push((el, c.cut()));
    }
    doc(&layered(&layers))
}

/// An open hand, palm up, taking two fanned cards (the capture button).
fn hand() -> String {
    let back = Card {
        cx: 54.0,
        cy: 42.0,
        w: 40.0,
        h: 58.0,
        r: 8.0,
        a: -14.0,
    };
    let front = Card {
        cx: 80.0,
        cy: 45.0,
        w: 40.0,
        h: 58.0,
        r: 8.0,
        a: 13.0,
    };
    let thumb = "M14 90L36 74C39 72 42 71 46 71H70C75 71 78 74 78 78C78 82 75 85 70 85H56";
    let fingers = "M30 112L42 102C45 99 49 98 54 98H80C86 98 91 96 95 92L111 76C115 72 114 67 110 66C107 65 104 66 102 68L88 82";
    let cuff = "M6 82L34 114";
    // the hand's upper outline, grown by the cut: it hides the lower ends of the cards
    let hole = "M0 128V80L29 60C33 57 39 61 46 61H70C80 61 88 68 88 72L96 62C100 57 106 55 111 56C121 58 126 66 124 76L128 128Z";
    doc(&layered(&[
        (back.outline(), back.cut()),
        (front.outline(), front.cut()),
        (
            format!("{}{}{}", p(thumb), p(fingers), p(cuff)),
            Some((hole.to_string(), String::new())),
        ),
    ]))
}

/// A card table seen from above: rim, felt, a lozenge in the middle.
fn felt() -> String {
    let mut s = p(&rrect(12.0, 26.0, 104.0, 76.0, 38.0));
    s += &p(&rrect(29.0, 43.0, 70.0, 42.0, 21.0));
    s += &solid(&poly(&[
        (64.0, 54.0),
        (74.0, 64.0),
        (64.0, 74.0),
        (54.0, 64.0),
    ]));
    doc(&s)
}

/// Ornate ring (avatar frames): a double band with a lozenge jewel set across it at the top.
fn ring() -> String {
    let mut s = format!("{}{}", circle(64.0, 70.0, 44.0), circle(64.0, 70.0, 29.0));
    s += &solid(&poly(&[
        (64.0, 10.0),
        (79.0, 33.5),
        (64.0, 57.0),
        (49.0, 33.5),
    ]));
    doc(&s)
}

/// Laurel wreath: two branches crossing at the bottom, leaves on both sides.
fn laurel() -> String {
    let mut s = String::new();
    let (cx, cy, r) = (64.0f32, 62.0f32, 42.0f32);
    for side in [1.0f32, -1.0] {
        // side 1 is the left branch, side -1 its mirror image
        let at = |deg: f32| {
            let a = deg.to_radians();
            (cx + side * r * a.cos(), cy + r * a.sin())
        };
        let mut stem = String::new();
        for k in 0..=14 {
            let (x, y) = at(76.0 + 146.0 * k as f32 / 14.0);
            stem += &format!("{}{} {}", if k == 0 { 'M' } else { 'L' }, f(x), f(y));
        }
        s += &format!(r#"<path stroke-width="5" d="{stem}"/>"#);
        let mut leaf_at = |deg: f32, turn_deg: f32, len: f32, w: f32| {
            let (x, y) = at(deg);
            let (xa, ya) = at(deg + 1.0);
            let (dx, dy) = (xa - x, ya - y);
            let l = (dx * dx + dy * dy).sqrt();
            let (tx, ty) = (dx / l, dy / l);
            let (sa, ca) = (turn_deg * side).to_radians().sin_cos();
            let (lx, ly) = (tx * ca - ty * sa, tx * sa + ty * ca);
            s += &solid(&leaf(x, y, x + lx * len, y + ly * len, w, 1.0));
        };
        for k in 0..6 {
            leaf_at(100.0 + k as f32 * 23.0, -42.0, 25.0, 9.0);
        }
        for k in 0..5 {
            leaf_at(111.0 + k as f32 * 23.0, 40.0, 19.0, 7.5);
        }
        leaf_at(222.0, -6.0, 21.0, 8.0);
    }
    doc(&s)
}

/// Balance scale: pillar, beam and two pans.
fn primiera() -> String {
    let mut s = p("M64 24V108M42 110H86M24 34H104");
    s += &dot(64.0, 20.0, 7.0);
    s += &p("M24 34L13 72M24 34L35 72M104 34L93 72M104 34L115 72");
    s += &p("M11 74H37Q34 90 24 90Q14 90 11 74ZM91 74H117Q114 90 104 90Q94 90 91 74Z");
    doc(&s)
}

/// Folded map with a dotted route to a cross.
fn map() -> String {
    let mut s = p("M16 32L46 20L82 32L112 20V96L82 108L46 96L16 108Z");
    s += r#"<path stroke-dasharray="0 14" d="M32 88C44 88 46 74 56 70C64 67 70 66 74 62"/>"#;
    s += &p("M81 45L91 55M91 45L81 55");
    doc(&s)
}

/// Paper with two checked rows.
fn scroll() -> String {
    let mut s = p(&rrect(24.0, 12.0, 80.0, 104.0, 11.0));
    s += &p("M40 46L48 54L62 40M72 47H88M40 82L48 90L62 76M72 83H88");
    doc(&s)
}

/// Round medal on a ribbon, a star in the middle.
fn medal() -> String {
    let mut s = p("M42 14L56 52M86 14L72 52");
    s += &circle(64.0, 82.0, 30.0);
    s += &format!(
        r##"<path fill="#fff" stroke-width="3" d="{}"/>"##,
        crate::kit::star(64.0, 83.0, 14.0, 6.0, 5, -90.0)
    );
    doc(&s)
}

/// Three-step podium.
fn podium() -> String {
    let mut s = p("M12 112V80H44V52H84V68H116V112Z");
    s += &p("M44 80V112M84 68V112");
    s += &format!(
        r##"<path fill="#fff" stroke-width="3" d="{}"/>"##,
        crate::kit::star(64.0, 28.0, 14.0, 6.0, 5, -90.0)
    );
    doc(&s)
}

/// An eighth note: solid oval head, stem and a curved flag.
const NOTE: &str = r##"<ellipse fill="#fff" stroke="none" cx="43" cy="95" rx="19" ry="13.5" transform="rotate(-22 43 95)"/><path d="M60 90V15C62 32 92 36 90 66"/>"##;

/// The eighth note with a slash.
fn music_off() -> String {
    // a band around the slash is cleared in the note
    let o = (4.5 + GAP) / std::f32::consts::SQRT_2;
    let band = poly(&[
        (4.0 + o, 4.0 - o),
        (124.0 + o, 124.0 - o),
        (124.0 - o, 124.0 + o),
        (4.0 - o, 4.0 + o),
    ]);
    doc(&layered(&[
        (NOTE.to_string(), None),
        (p("M14 14L114 114"), Some((band, String::new()))),
    ]))
}

// ───────────────────────── Lucide-derived interface icons ─────────────────────────

fn lucide(i: Icon) -> &'static str {
    match i {
        Icon::Home => {
            r#"<path d="M79.6 110.8V69.2A5.2 5.2 0 0 0 74.4 64H53.6A5.2 5.2 0 0 0 48.4 69.2V110.8"/><path d="M17.2 53.6A10.4 10.4 0 0 1 20.89 45.65L57.29 14.45A10.4 10.4 0 0 1 70.71 14.45L107.11 45.65A10.4 10.4 0 0 1 110.8 53.6V100.4A10.4 10.4 0 0 1 100.4 110.8H27.6A10.4 10.4 0 0 1 17.2 100.4Z"/>"#
        }
        Icon::Play => {
            r#"<path d="M27.6 27.6A10.4 10.4 0 0 1 43.24 18.61L105.63 55A10.4 10.4 0 0 1 105.64 72.99L43.24 109.39A10.4 10.4 0 0 1 27.6 100.4Z"/>"#
        }
        Icon::Globe => {
            r#"<circle cx="64" cy="64" r="52"/><path d="M64 12A75.4 75.4 0 0 0 64 116A75.4 75.4 0 0 0 64 12"/><path d="M12 64H116"/>"#
        }
        Icon::Album => {
            r#"<path d="M64 27.6V110.8"/><path d="M105.61 100.4A10.4 10.4 0 0 0 116 90V27.6A10.4 10.4 0 0 0 105.61 17.2L84.8 17.21A26 26 0 0 0 64 27.6A26 26 0 0 0 43.2 17.2H22.4A10.4 10.4 0 0 0 12 27.6V90A10.4 10.4 0 0 0 22.39 100.4H43.2A26 26 0 0 1 64 110.8A26 26 0 0 1 84.8 100.4Z"/>"#
        }
        Icon::User => {
            r#"<path d="M100.4 110.8V100.4A20.8 20.8 0 0 0 79.6 79.6H48.4A20.8 20.8 0 0 0 27.6 100.4V110.8"/><circle cx="64" cy="38" r="20.8"/>"#
        }
        Icon::Users => {
            r#"<path d="M84.8 110.8V100.4A20.8 20.8 0 0 0 64 79.6H32.8A20.8 20.8 0 0 0 12 100.4V110.8"/><path d="M84.8 17.87A20.8 20.8 0 0 1 84.8 58.13"/><path d="M116 110.8V100.4A20.8 20.8 0 0 0 100.4 80.28"/><circle cx="48.4" cy="38" r="20.8"/>"#
        }
        Icon::Robot => {
            r#"<path d="M64 43.2V22.4H43.2"/><rect x="22.4" y="43.2" width="83.2" height="62.4" rx="10.4"/><path d="M12 74.4H22.4"/><path d="M105.6 74.4H116"/><path d="M79.6 69.2V79.6"/><path d="M48.4 69.2V79.6"/>"#
        }
        Icon::Gear => {
            r#"<path d="M51.89 23.11A12.17 12.17 0 0 1 76.12 23.11A12.17 12.17 0 0 0 93.37 33.07A12.17 12.17 0 0 1 105.49 54.04A12.17 12.17 0 0 0 105.49 73.96A12.17 12.17 0 0 1 93.37 94.93A12.17 12.17 0 0 0 76.12 104.89A12.17 12.17 0 0 1 51.89 104.89A12.17 12.17 0 0 0 34.63 94.93A12.17 12.17 0 0 1 22.51 73.96A12.17 12.17 0 0 0 22.51 54.04A12.17 12.17 0 0 1 34.62 33.07A12.17 12.17 0 0 0 51.88 23.11"/><circle cx="64" cy="64" r="15.6"/>"#
        }
        Icon::Book => {
            r#"<path d="M22.4 103V25A13 13 0 0 1 35.4 12H100.4A5.2 5.2 0 0 1 105.6 17.2V110.8A5.2 5.2 0 0 1 100.4 116H35.4A5.2 5.2 0 0 1 35.4 90H105.6"/>"#
        }
        Icon::Gift => {
            r#"<path d="M64 38V110.8"/><path d="M105.6 58.8V100.4A10.4 10.4 0 0 1 95.2 110.8H32.8A10.4 10.4 0 0 1 22.4 100.4V58.8"/><path d="M40.6 38A5.2 5.2 0 0 1 40.6 12A24.96 41.6 0 0 1 64 38A24.96 41.6 0 0 1 87.4 12A5.2 5.2 0 0 1 87.4 38"/><rect x="17.2" y="38" width="93.6" height="20.8" rx="5.2"/>"#
        }
        Icon::Handshake => {
            r#"<path d="M58.8 90L69.2 100.4A5.2 5.2 0 1 0 84.8 84.8"/><path d="M74.4 74.4L87.4 87.4A5.2 5.2 0 1 0 103 71.8L82.82 51.62A15.6 15.6 0 0 0 60.78 51.62L56.2 56.2A5.2 5.2 0 1 1 40.6 40.6L55.21 25.99A30.11 30.11 0 0 1 91.92 21.46L94.37 22.92A10.4 10.4 0 0 0 101.75 24.22L110.8 22.4"/><path d="M110.8 17.2L116 74.4H105.6"/><path d="M17.2 17.2L12 74.4L45.8 108.2A5.2 5.2 0 1 0 61.4 92.6"/><path d="M17.2 22.4H58.8"/>"#
        }
        Icon::Key => {
            r#"<path d="M12 110.8L61.92 60.88"/><path d="M40.6 82.2L52.56 94.16A5.2 5.2 0 0 1 52.56 101.44L41.64 112.36A5.2 5.2 0 0 1 34.36 112.36L22.4 100.4"/><circle cx="82.2" cy="40.6" r="28.6"/>"#
        }
        Icon::Link => {
            r#"<path d="M58.8 32.8L66.6 25A26 26 0 0 1 110.36 43.25A26 26 0 0 1 103 61.4L95.2 69.2"/><path d="M69.2 95.2L61.4 103A26 26 0 0 1 17.64 84.75A26 26 0 0 1 25 66.6L32.8 58.8"/><path d="M48.4 79.6L79.6 48.4"/>"#
        }
        Icon::Close => r#"<path d="M95.2 32.8L32.8 95.2"/><path d="M32.8 32.8L95.2 95.2"/>"#,
        Icon::Check => r#"<path d="M105.6 32.8L48.4 90L22.4 64"/>"#,
        Icon::Plus => r#"<path d="M27.6 64H100.4"/><path d="M64 27.6V100.4"/>"#,
        Icon::Minus => r#"<path d="M27.6 64H100.4"/>"#,
        Icon::ArrowLeft => r#"<path d="M64 100.4L27.6 64L64 27.6"/><path d="M100.4 64H27.6"/>"#,
        Icon::ArrowRight => r#"<path d="M27.6 64H100.4"/><path d="M64 27.6L100.4 64L64 100.4"/>"#,
        Icon::ChevronDown => r#"<path d="M32.8 48.4L64 79.6L95.2 48.4"/>"#,
        Icon::ChevronUp => r#"<path d="M95.2 79.6L64 48.4L32.8 79.6"/>"#,
        Icon::Lock => {
            r#"<rect x="17.2" y="58.8" width="93.6" height="57.2" rx="10.4"/><path d="M38 58.8V38A26 26 0 0 1 90 38V58.8"/>"#
        }
        Icon::Info => {
            r#"<circle cx="64" cy="64" r="52"/><path d="M64 84.8V64"/><path d="M64 43.2H64.05"/>"#
        }
        Icon::Question => {
            r#"<circle cx="64" cy="64" r="52"/><path d="M48.4 51A15.6 13 0 0 1 79.6 51C79.6 61.4 69.2 61.4 64 69.2"/><path d="M64 90H64.05"/>"#
        }
        Icon::Warning => {
            r#"<path d="M114.6 95.2L73 22.4A10.4 10.4 0 0 0 54.9 22.4L13.3 95.2A10.4 10.4 0 0 0 22.4 110.8H105.6A10.4 10.4 0 0 0 114.6 95.2"/><path d="M64 48.4V69.2"/><path d="M64 90H64.05"/>"#
        }
        Icon::Refresh => {
            r#"<path d="M17.2 64A46.8 46.8 0 0 1 64 17.2A50.7 50.7 0 0 1 99.05 31.45L110.8 43.2"/><path d="M110.8 17.2V43.2H84.8"/><path d="M110.8 64A46.8 46.8 0 0 1 64 110.8A50.7 50.7 0 0 1 28.95 96.55L17.2 84.8"/><path d="M43.2 84.8H17.2V110.8"/>"#
        }
        Icon::Copy => {
            r#"<rect x="43.2" y="43.2" width="72.8" height="72.8" rx="10.4"/><path d="M22.4 84.8C16.68 84.8 12 80.12 12 74.4V22.4C12 16.68 16.68 12 22.4 12H74.4C80.12 12 84.8 16.68 84.8 22.4"/>"#
        }
        Icon::Pencil => {
            r#"<path d="M111.7 37.02A5.2 5.2 0 0 0 90.98 16.29L21.58 85.7A10.4 10.4 0 0 0 18.98 90.02L12.11 112.65A2.6 2.6 0 0 0 15.35 115.89L37.98 109.02A10.4 10.4 0 0 0 42.3 106.44Z"/><path d="M79.6 27.6L100.4 48.4"/>"#
        }
        Icon::Exit => {
            r#"<path d="M84.8 90L110.8 64L84.8 38"/><path d="M110.8 64H48.4"/><path d="M48.4 110.8H27.6A10.4 10.4 0 0 1 17.2 100.4V27.6A10.4 10.4 0 0 1 27.6 17.2H48.4"/>"#
        }
        Icon::Clock => r#"<circle cx="64" cy="64" r="52"/><path d="M64 32.8V64L84.8 74.4"/>"#,
        Icon::Hourglass => {
            r#"<path d="M27.6 116H100.4"/><path d="M27.6 12H100.4"/><path d="M90 116V94.31A10.4 10.4 0 0 0 86.95 86.95L64 64L41.05 86.95A10.4 10.4 0 0 0 38 94.31V116"/><path d="M38 12V33.69A10.4 10.4 0 0 0 41.05 41.05L64 64L86.95 41.05A10.4 10.4 0 0 0 90 33.69V12"/>"#
        }
        Icon::Calendar => {
            r#"<path d="M43.2 12V27.6"/><path d="M84.8 12V27.6"/><rect x="17.2" y="17.2" width="93.6" height="93.6" rx="10.4"/><path d="M17.2 48.4H110.8"/>"#
        }
        Icon::Chat => {
            r#"<path d="M116 90A10.4 10.4 0 0 1 105.6 100.4H37.11A10.4 10.4 0 0 0 29.75 103.45L18.3 114.9A3.69 3.69 0 0 1 12 112.29V27.6A10.4 10.4 0 0 1 22.4 17.2H105.6A10.4 10.4 0 0 1 116 27.6Z"/><path d="M64 58.8H64.05"/><path d="M84.8 58.8H84.85"/><path d="M43.2 58.8H43.25"/>"#
        }
        Icon::SoundOn => {
            r#"<path d="M58.8 26.05A3.67 3.67 0 0 0 52.54 23.46L34.95 41.05A7.28 7.28 0 0 1 29.76 43.2H17.2A5.2 5.2 0 0 0 12 48.4V79.6A5.2 5.2 0 0 0 17.2 84.8H29.76A7.28 7.28 0 0 1 34.95 86.95L52.54 104.54A3.67 3.67 0 0 0 58.8 101.95Z"/><path d="M84.8 48.4A26 26 0 0 1 84.8 79.6"/><path d="M102.29 97.09A46.8 46.8 0 0 0 102.29 30.91"/>"#
        }
        Icon::SoundOff => {
            r#"<path d="M58.8 26.05A3.64 3.64 0 0 0 52.54 23.46L34.95 41.05A7.28 7.28 0 0 1 29.76 43.2H17.2A5.2 5.2 0 0 0 12 48.4V79.6A5.2 5.2 0 0 0 17.2 84.8H29.76A7.28 7.28 0 0 1 34.95 86.95L52.54 104.54A3.64 3.64 0 0 0 58.8 101.95Z"/><path d="M87.4 77L113.4 51"/><path d="M87.4 51L113.4 77"/>"#
        }
        Icon::Wifi => {
            r#"<path d="M64 105.6H64.05"/><path d="M12 47.46A78 78 0 0 1 116 47.46"/><path d="M27.6 68.47A52 52 0 0 1 100.4 68.47"/><path d="M45.8 87.03A26 26 0 0 1 82.2 87.03"/>"#
        }
        Icon::WifiOff => {
            r#"<path d="M64 105.6H64.05"/><path d="M45.8 87.03A26 26 0 0 1 82.2 87.03"/><path d="M27.6 68.47A52 52 0 0 1 54.48 54.48"/><path d="M100.4 68.47A52 52 0 0 0 89.96 60.55"/><path d="M12 47.46A78 78 0 0 1 33.72 33.72"/><path d="M116 47.46A78 78 0 0 0 57.3 27.89"/><path d="M12 12L116 116"/>"#
        }
        Icon::Fullscreen => {
            r#"<path d="M43.2 17.2H27.6A10.4 10.4 0 0 0 17.2 27.6V43.2"/><path d="M110.8 43.2V27.6A10.4 10.4 0 0 0 100.4 17.2H84.8"/><path d="M17.2 84.8V100.4A10.4 10.4 0 0 0 27.6 110.8H43.2"/><path d="M84.8 110.8H100.4A10.4 10.4 0 0 0 110.8 100.4V84.8"/>"#
        }
        Icon::Eye => {
            r#"<path d="M12.32 65.81A5.2 5.2 0 0 1 12.32 62.19A55.9 55.9 0 0 1 115.68 62.19A5.2 5.2 0 0 1 115.68 65.81A55.9 55.9 0 0 1 12.32 65.81"/><circle cx="64" cy="64" r="15.6"/>"#
        }
        Icon::Bell => {
            r#"<path d="M54.99 110.8A10.4 10.4 0 0 0 73.01 110.8"/><path d="M18.56 81.3A5.2 5.2 0 0 0 22.4 90H105.6A5.2 5.2 0 0 0 109.45 81.3C102.53 74.17 95.2 66.59 95.2 43.2A31.2 31.2 0 0 0 32.8 43.2C32.8 66.59 25.46 74.17 18.56 81.3"/>"#
        }
        Icon::Cloud => {
            r#"<path d="M92.6 100.4H48.4A36.4 36.4 0 1 1 83.29 53.6H92.6A23.4 23.4 0 1 1 92.6 100.4Z"/>"#
        }
        Icon::Star => {
            r##"<path fill="#fff" d="M61.53 13.53A2.76 2.76 0 0 1 66.47 13.53L78.48 37.86A11.02 11.02 0 0 0 86.78 43.9L113.64 47.83A2.76 2.76 0 0 1 115.17 52.53L95.74 71.45A11.02 11.02 0 0 0 92.56 81.21L97.15 107.94A2.76 2.76 0 0 1 93.14 110.85L69.13 98.23A11.02 11.02 0 0 0 58.87 98.23L34.86 110.85A2.76 2.76 0 0 1 30.86 107.94L35.44 81.22A11.02 11.02 0 0 0 32.26 71.45L12.83 52.53A2.76 2.76 0 0 1 14.36 47.82L41.22 43.9A11.02 11.02 0 0 0 49.52 37.86Z"/>"##
        }
        Icon::StarOutline => {
            r#"<path d="M61.53 13.53A2.76 2.76 0 0 1 66.47 13.53L78.48 37.86A11.02 11.02 0 0 0 86.78 43.9L113.64 47.83A2.76 2.76 0 0 1 115.17 52.53L95.74 71.45A11.02 11.02 0 0 0 92.56 81.21L97.15 107.94A2.76 2.76 0 0 1 93.14 110.85L69.13 98.23A11.02 11.02 0 0 0 58.87 98.23L34.86 110.85A2.76 2.76 0 0 1 30.86 107.94L35.44 81.22A11.02 11.02 0 0 0 32.26 71.45L12.83 52.53A2.76 2.76 0 0 1 14.36 47.82L41.22 43.9A11.02 11.02 0 0 0 49.52 37.86Z"/>"#
        }
        Icon::Trophy => {
            r#"<path d="M53.6 77.83V90A5.2 5.2 0 0 1 48.4 95.2A10.4 10.4 0 0 0 38 105.6V116"/><path d="M74.4 77.83V90A5.2 5.2 0 0 0 79.6 95.2A10.4 10.4 0 0 1 90 105.6V116"/><path d="M94.76 53.6H103A13 13 0 0 0 116 40.6V27.6A5.2 5.2 0 0 0 110.8 22.4H95.2"/><path d="M22.4 116H105.6"/><path d="M32.8 48.4A31.2 31.2 0 0 0 95.2 48.4V17.2A5.2 5.2 0 0 0 90 12H38A5.2 5.2 0 0 0 32.8 17.2Z"/><path d="M33.24 53.6H25A13 13 0 0 1 12 40.6V27.6A5.2 5.2 0 0 1 17.2 22.4H32.8"/>"#
        }
        Icon::Crown => {
            r#"<path d="M61.72 18.58A2.6 2.6 0 0 1 66.28 18.58L81.63 47.72A5.2 5.2 0 0 0 89.51 49.25L111.75 30.2A2.6 2.6 0 0 1 115.9 32.9L101.16 86.18A5.2 5.2 0 0 1 96.19 89.99H31.81A5.2 5.2 0 0 1 26.84 86.18L12.1 32.9A2.6 2.6 0 0 1 16.25 30.21L38.49 49.26A5.2 5.2 0 0 0 46.37 47.73Z"/><path d="M27.6 110.8H100.4"/>"#
        }
        Icon::Flame => {
            r#"<path d="M64 17.2Q69.2 38 84.8 51T100.4 79.6A5.2 5.2 0 0 1 27.6 79.6A26 26 0 0 1 32.8 64A5.2 5.2 0 0 0 58.8 64C58.8 53.6 51 48.4 51 38Q51 27.6 64 17.2"/>"#
        }
        Icon::Target => {
            r#"<circle cx="64" cy="64" r="52"/><circle cx="64" cy="64" r="31.2"/><circle cx="64" cy="64" r="10.4"/>"#
        }
        Icon::Sparkle => {
            r#"<path d="M58.89 16.23A5.2 5.2 0 0 1 69.11 16.23L74.58 45.13A10.4 10.4 0 0 0 82.87 53.42L111.77 58.89A5.2 5.2 0 0 1 111.77 69.11L82.87 74.58A10.4 10.4 0 0 0 74.58 82.87L69.11 111.77A5.2 5.2 0 0 1 58.89 111.77L53.42 82.87A10.4 10.4 0 0 0 45.13 74.58L16.23 69.11A5.2 5.2 0 0 1 16.23 58.89L45.13 53.42A10.4 10.4 0 0 0 53.42 45.13Z"/>"#
        }
        Icon::Bolt => {
            r#"<path d="M84.35 22.4A7.8 7.8 0 0 0 71.49 14.28L24.69 61.08A7.8 7.8 0 0 0 30.2 74.4H51.01A2.6 2.6 0 0 1 53.46 77.86L43.65 105.6A7.8 7.8 0 0 0 56.52 113.71L103.32 66.91A7.8 7.8 0 0 0 97.8 53.6H77.02A2.6 2.6 0 0 1 74.56 50.13Z"/>"#
        }
        Icon::Heart => {
            r#"<path d="M12 51A28.6 28.6 0 0 1 61.87 31.88A2.91 2.91 0 0 0 66.13 31.88A28.55 28.55 0 0 1 116 51C116 62.91 108.2 71.8 100.4 79.6L71.84 107.23A10.4 10.4 0 0 1 56.24 107.33L27.6 79.6C19.8 71.8 12 62.96 12 51"/>"#
        }
        Icon::Shield => {
            r#"<path d="M105.6 69.2C105.6 95.2 87.4 108.2 65.77 115.74A5.2 5.2 0 0 1 62.28 115.69C40.6 108.2 22.4 95.2 22.4 69.2V32.8A5.2 5.2 0 0 1 27.6 27.6C38 27.6 51 21.36 60.05 13.46A6.08 6.08 0 0 1 67.95 13.46C77.05 21.41 90 27.6 100.4 27.6A5.2 5.2 0 0 1 105.6 32.8Z"/>"#
        }
        Icon::Swords => {
            r#"<path d="M69.2 100.4L100.4 69.2"/><path d="M77 92.6L20.25 35.85A10.4 10.4 0 0 1 17.2 28.49V17.2H28.49A10.4 10.4 0 0 1 35.85 20.25L92.6 77"/><path d="M78.71 33.69L92.15 20.25A10.4 10.4 0 0 1 99.51 17.2H110.8V28.49A10.4 10.4 0 0 1 107.75 35.85L94.31 49.29"/><path d="M84.8 84.8L105.6 105.6"/><path d="M100.4 110.8L110.8 100.4"/><path d="M27.6 74.4L48.4 95.2"/><path d="M27.6 110.8L17.2 100.4"/><path d="M40.6 87.4L22.4 105.6"/>"#
        }
        _ => "",
    }
}

pub fn svg(i: Icon) -> String {
    match i {
        Icon::Coin => coin(),
        Icon::SuitCoins => suit_coins(),
        Icon::SuitCups => suit_cups(),
        Icon::SuitSwords => suit_swords(),
        Icon::SuitClubs => suit_clubs(),
        Icon::Broom => broom(),
        Icon::SetteBello => sette_bello(),
        Icon::Sevens => sevens(),
        Icon::Cards => cards(),
        Icon::Deck => deck(),
        Icon::Hand => hand(),
        Icon::Felt => felt(),
        Icon::Ring => ring(),
        Icon::Laurel => laurel(),
        Icon::Primiera => primiera(),
        Icon::Map => map(),
        Icon::Scroll => scroll(),
        Icon::Medal => medal(),
        Icon::Podium => podium(),
        Icon::MusicOn => doc(NOTE),
        Icon::MusicOff => music_off(),
        _ => doc(lucide(i)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{check, render};

    #[test]
    fn every_icon_is_valid_white_and_inked() {
        for &i in Icon::ALL {
            let name = format!("{i:?}");
            let s = svg(i);
            check(&name, &s, 6_000);
            // only white paint
            for attr in ["fill=\"", "stroke=\""] {
                for part in s.split(attr).skip(1) {
                    let v = part.split('"').next().unwrap_or_default();
                    assert!(v == "#fff" || v == "none", "{name} uses color {v}");
                }
            }
            let pm = render(&s, 128, 128);
            let mut ink = 0;
            for px in pm.pixels() {
                if px.alpha() == 0 {
                    continue;
                }
                let c = px.demultiply();
                assert!(
                    c.red() >= 250 && c.green() >= 250 && c.blue() >= 250,
                    "{name} paints a non-white pixel"
                );
                if px.alpha() > 128 {
                    ink += 1;
                }
            }
            let total = 128 * 128;
            assert!(
                ink > total / 40 && ink < total / 2,
                "{name} paints {ink} opaque pixels"
            );
        }
    }

    #[test]
    fn icons_differ() {
        let mut seen = std::collections::HashSet::new();
        for &i in Icon::ALL {
            assert!(seen.insert(svg(i)), "{i:?} duplicates another icon");
        }
    }
}
