//! Journey venue emblems, viewBox 240×240, transparent background.
//!
//! One family: a round enamel medallion in the venue's color (enamel over a fine sunray
//! guilloche), a brass rim with a beaded ring, a thin engraved brass border line, the venue's
//! symbol in raised, engraved brass, and a small swallow-tailed ribbon across the bottom.
use crate::kit::{f, poly, star};
use crate::leagues::{
    GOLD, bead_grad, beads, crown_detail, crown_paths, crown_velvet, cubic, emboss, laurel,
    leaf_def, lin, lin_u, metal_grad, metal_grad_rev, mix, pt, rad, ring, soft_shadow,
};
use crate::palette::*;

/// Enamel color of each venue.
const COLORS: [&str; 10] = [
    EMERALD,   // Corner Café
    NAVY,      // Harbor Tavern
    "#5a1832", // Vineyard Terrace (wine)
    PLUM,      // Carnival Hall
    "#7a1f18", // Grand Hotel (deep red)
    "#125a5e", // Riviera Club (teal)
    "#3b4d68", // Mountain Lodge (slate blue)
    "#141b3c", // Night Express (midnight blue)
    "#8a1a2e", // Opera House (crimson)
    "#171310", // Hall of Masters (black)
];

/// Tapered band along a chain of cubic segments; `w` holds the width at each segment joint.
fn tapered(segs: &[[(f32, f32); 4]], w: &[f32], n: usize) -> String {
    let mut left = Vec::new();
    let mut right = Vec::new();
    for (si, s) in segs.iter().enumerate() {
        for i in 0..=n {
            if si > 0 && i == 0 {
                continue;
            }
            let t = i as f32 / n as f32;
            let p = cubic(*s, t);
            let (ta, tb) = ((t - 0.01).max(0.0), (t + 0.01).min(1.0));
            let (a, b) = (cubic(*s, ta), cubic(*s, tb));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = (dx * dx + dy * dy).sqrt().max(1e-4);
            let (nx, ny) = (-dy / l, dx / l);
            let hw = (w[si] + (w[si + 1] - w[si]) * t) / 2.0;
            left.push((p.0 + nx * hw, p.1 + ny * hw));
            right.push((p.0 - nx * hw, p.1 - ny * hw));
        }
    }
    right.reverse();
    left.extend(right);
    poly(&left)
}

/// Tapered wisp of steam rising from (x, y), `h` tall, swaying with phase `s` (±1).
fn wisp(x: f32, y: f32, h: f32, s: f32) -> String {
    let seg = [
        (x, y),
        (x + 10.0 * s, y - h * 0.3),
        (x - 10.0 * s, y - h * 0.62),
        (x + 3.0 * s, y - h),
    ];
    tapered(&[seg], &[4.2, 0.6], 16)
}

// ───────────────────────── symbols (local coordinates about ±52) ─────────────────────────

/// Coffee cup on a saucer with three wisps of steam.
fn cup(m: &crate::leagues::Metal, enamel: &str) -> (String, String) {
    let out = format!(
        r#"<ellipse cx="0" cy="33" rx="48" ry="10"/><path d="M-32 -6C-32 12 -26 24 -14 30Q0 33 14 30C26 24 32 12 32 -6Z"/><ellipse cx="0" cy="-6" rx="32" ry="6.5"/><path d="M30 0C47 -4 50 18 27 23L28 16.5C41 14 40 4 31 6Z"/><path d="{}"/><path d="{}"/><path d="{}"/>"#,
        wisp(-13.0, -17.0, 30.0, 1.0),
        wisp(0.0, -18.0, 38.0, -1.0),
        wisp(13.0, -17.0, 30.0, 1.0)
    );
    let det = format!(
        r#"<ellipse cx="0" cy="-6" rx="28" ry="4.3" fill="{dk}" stroke="{l}" stroke-width="1"/><path d="M-27 -4.5Q0 1 27 -4.5" fill="none" stroke="{l}" stroke-width=".8" opacity=".6"/><path d="M-32 -5Q0 4 32 -5" fill="none" stroke="{h}" stroke-width="1.1" opacity=".9"/><path d="M-31 6Q0 14 31 6M-29 11Q0 19 29 11" fill="none" stroke="{l}" stroke-width="1.1" opacity=".7"/><path d="M-27 -1C-27 12 -22 21 -14 26" fill="none" stroke="{h}" stroke-width="2" stroke-linecap="round" opacity=".6"/><ellipse cx="0" cy="33.5" rx="30" ry="5.5" fill="none" stroke="{l}" stroke-width="1.1" opacity=".75"/><path d="M-47 35Q0 50 47 35" fill="none" stroke="{l}" stroke-width="1.1" opacity=".7"/><path d="M-44 29Q-30 24 -18 23" fill="none" stroke="{h}" stroke-width="1.4" stroke-linecap="round" opacity=".8"/>"#,
        dk = mix(enamel, "#000000", 0.35),
        l = m.line,
        h = m.hi
    );
    (out, det)
}

/// Anchor with a ring, stock and barbed flukes.
fn anchor(m: &crate::leagues::Metal) -> (String, String) {
    let out = r#"<path fill-rule="evenodd" d="M-10 -45A10 10 0 1 0 10 -45A10 10 0 1 0 -10 -45ZM-5.5 -45A5.5 5.5 0 1 1 5.5 -45A5.5 5.5 0 1 1 -5.5 -45Z"/><path d="M-28 -33H28V-26H-28Z"/><circle cx="-29" cy="-29.5" r="5"/><circle cx="29" cy="-29.5" r="5"/><path d="M-4.5 -36H4.5L5.5 42H-5.5Z"/><path d="M-43 6C-41 34 -21 50 0 50C21 50 41 34 43 6L36 8C34 29 18 42 0 42C-18 42 -34 29 -36 8Z"/><path d="M-39.5 -9L-29 13L-38.5 8.5L-50 14Z"/><path d="M39.5 -9L50 14L38.5 8.5L29 13Z"/><path d="M-7 46L0 58L7 46Z"/>"#.to_string();
    let det = format!(
        r#"<path d="M0 -24V38" stroke="{l}" stroke-width="1.2" opacity=".7"/><path d="M-2.5 -24V38" stroke="{h}" stroke-width="1" opacity=".8"/><path d="M-26 -31H26" stroke="{h}" stroke-width="1" opacity=".8"/><path d="M-40 10C-38 32 -20 46 0 46" fill="none" stroke="{h}" stroke-width="1.3" opacity=".7"/><path d="M-39.5 -4L-44 9M39.5 -4L35 9" stroke="{l}" stroke-width="1" opacity=".7"/><path d="M-8 -48A8 8 0 0 1 4 -52" fill="none" stroke="{h}" stroke-width="1.2" stroke-linecap="round" opacity=".8"/><path fill="none" stroke="{l}" stroke-width="4.4" stroke-linecap="round" d="M-7 -40C-30 -36 -26 -14 -2 -10C22 -6 26 14 4 20C-14 24 -20 34 -12 42"/><path fill="none" stroke="{mid}" stroke-width="3" stroke-linecap="round" stroke-dasharray="2.2 1.6" d="M-7 -40C-30 -36 -26 -14 -2 -10C22 -6 26 14 4 20C-14 24 -20 34 -12 42"/>"#,
        l = m.line,
        h = m.hi,
        mid = m.mid
    );
    (out, det)
}

/// A five-lobed vine leaf around the origin, tip up, about 42 across.
fn vine_leaf() -> String {
    let pts: [(f32, f32); 11] = [
        (90.0, 4.0),
        (150.0, 15.0),
        (183.0, 8.0),
        (212.0, 19.0),
        (243.0, 9.0),
        (270.0, 22.0),
        (297.0, 9.0),
        (328.0, 19.0),
        (357.0, 8.0),
        (390.0, 15.0),
        (450.0, 4.0),
    ];
    let mut d = String::new();
    for (i, (a, r)) in pts.iter().enumerate() {
        let p = pt(0.0, 0.0, *r, *a);
        if i == 0 {
            d.push_str(&format!("M{} {}", f(p.0), f(p.1)));
        } else {
            let (pa, pr) = pts[i - 1];
            let c = pt(0.0, 0.0, (pr + r) * 0.62, (pa + a) / 2.0);
            d.push_str(&format!("Q{} {} {} {}", f(c.0), f(c.1), f(p.0), f(p.1)));
        }
    }
    d.push('Z');
    d
}

/// Bunch of grapes with a vine leaf and a tendril.
fn grapes(m: &crate::leagues::Metal) -> (String, String) {
    let berries: [(f32, f32); 10] = [
        (-21.0, -10.0),
        (-7.0, -12.0),
        (7.0, -12.0),
        (21.0, -10.0),
        (-14.0, 3.0),
        (0.0, 2.0),
        (14.0, 3.0),
        (-7.0, 16.0),
        (7.0, 16.0),
        (0.0, 29.0),
    ];
    let mut out = format!(
        r#"<path d="M-2.5 -20C-2 -32 3 -42 11 -48L13.5 -45C6 -40 2 -31 2.5 -20Z"/><path transform="translate(-22 -36) rotate(-28) scale(1.08)" d="{}"/>"#,
        vine_leaf()
    );
    for (x, y) in berries {
        out.push_str(&format!(r#"<circle cx="{}" cy="{}" r="8.4"/>"#, f(x), f(y)));
    }
    let mut det = format!(
        r#"<g transform="translate(-22 -36) rotate(-28) scale(1.08)" fill="none" stroke="{l}" stroke-width="1" stroke-linecap="round" opacity=".75"><path d="M0 4L0 -18M0 2L-15 -9M0 2L15 -9M0 3L-11 7M0 3L11 7"/></g><path d="M12 -46C20 -52 30 -50 31 -43C32 -37 25 -35 23 -40C22 -43 25 -45 27 -43" fill="none" stroke="{l}" stroke-width="2.6" stroke-linecap="round"/><path d="M12 -46C20 -52 30 -50 31 -43C32 -37 25 -35 23 -40C22 -43 25 -45 27 -43" fill="none" stroke="{h}" stroke-width="1.2" stroke-linecap="round"/>"#,
        l = m.line,
        h = m.hi
    );
    // engraved highlight on each grape
    for (x, y) in berries {
        det.push_str(&format!(
            r#"<path d="M{} {}A5.6 5.6 0 0 1 {} {}" fill="none" stroke="{}" stroke-width="1.4" stroke-linecap="round" opacity=".85"/>"#,
            f(x - 5.4),
            f(y + 0.5),
            f(x + 0.4),
            f(y - 5.6),
            m.hi
        ));
    }
    (out, det)
}

/// Venetian (Colombina) eye mask on a stick, with a plume.
fn mask(m: &crate::leagues::Metal) -> (String, String) {
    let face = "M0 -10C8 -15 22 -18 34 -20C42 -21 48 -25 54 -32C56 -22 52 -6 44 4C36 14 20 20 10 14C6 11 3 6 0 6C-3 6 -6 11 -10 14C-20 20 -36 14 -44 4C-52 -6 -56 -22 -54 -32C-48 -25 -42 -21 -34 -20C-22 -18 -8 -15 0 -10Z";
    let eyes =
        "M9 -5C14 -12 26 -13 33 -7C28 0 16 2 9 -5ZM-9 -5C-16 2 -28 0 -33 -7C-26 -13 -14 -12 -9 -5Z";
    let plume = tapered(
        &[
            [
                (-46.0, -24.0),
                (-54.0, -34.0),
                (-52.0, -44.0),
                (-44.0, -50.0),
            ],
            [
                (-44.0, -50.0),
                (-36.0, -56.0),
                (-26.0, -60.0),
                (-14.0, -58.0),
            ],
        ],
        &[2.5, 12.0, 0.5],
        12,
    );
    let out = format!(
        r#"<path fill-rule="evenodd" d="{face}{eyes}"/><path d="{plume}"/><path d="M40 8L44 6L52 48L48 49Z"/><circle cx="50.5" cy="52" r="4.2"/>"#
    );
    let det = format!(
        r#"<path d="M7 -5C13 -15 27 -16 35 -7M-7 -5C-13 -15 -27 -16 -35 -7" fill="none" stroke="{h}" stroke-width="1.3" opacity=".85"/><path d="M8 -3C15 4 28 3 34 -5M-8 -3C-15 4 -28 3 -34 -5" fill="none" stroke="{l}" stroke-width="1.1" opacity=".8"/><path d="M0 -6C-3 -10 -3 -14 0 -16C3 -14 3 -10 0 -6ZM-5 -14C-8 -16 -9 -19 -7 -21M5 -14C8 -16 9 -19 7 -21" fill="none" stroke="{l}" stroke-width="1" opacity=".85"/><path d="M-48 -10C-46 2 -36 10 -24 12M48 -10C46 2 36 10 24 12" fill="none" stroke="{l}" stroke-width="1" stroke-dasharray="1.2 2.6" stroke-linecap="round" opacity=".9"/><path d="M-46 -24C-54 -34 -52 -44 -44 -50C-36 -56 -26 -60 -14 -58" fill="none" stroke="{l}" stroke-width="1.1" opacity=".85"/><path d="M-50 -38L-45 -36M-49 -44L-42 -41M-45 -49L-39 -45M-40 -53L-35 -48M-34 -56L-30 -51M-28 -58L-25 -53M-52 -36L-56 -39M-50 -44L-54 -49M-46 -49L-48 -55M-40 -53L-41 -59M-33 -56L-33 -62" stroke="{l}" stroke-width=".8" opacity=".7"/><path d="M47 18L50 33" stroke="{h}" stroke-width="1" opacity=".8"/>"#,
        l = m.line,
        h = m.hi
    );
    (out, det)
}

/// Ornate key, the bow a quatrefoil with pierced center.
fn key(m: &crate::leagues::Metal, enamel: &str) -> (String, String) {
    let out = r#"<circle cx="0" cy="-48" r="10"/><circle cx="0" cy="-28" r="10"/><circle cx="-10" cy="-38" r="10"/><circle cx="10" cy="-38" r="10"/><circle cx="0" cy="-38" r="10"/><path d="M-7.5 -22H7.5V-17H-7.5ZM-6 -16H6V-12.5H-6Z"/><path d="M-4 -13H4V46H-4Z"/><path d="M3 24H23V30H18V34.5H23V41H18V44H3Z"/><path d="M-6 44H6L4.5 50H-4.5Z"/>"#.to_string();
    let hole = mix(enamel, "#000000", 0.25);
    let det = format!(
        r#"<path fill="{hole}" stroke="{l}" stroke-width="1.1" d="M0 -46C2.5 -43 5 -40.5 8 -38C5 -35.5 2.5 -33 0 -30C-2.5 -33 -5 -35.5 -8 -38C-5 -40.5 -2.5 -43 0 -46Z"/><g fill="{hole}" stroke="{l}" stroke-width=".9"><circle cx="0" cy="-51.5" r="2.3"/><circle cx="0" cy="-24.5" r="2.3"/><circle cx="-13.5" cy="-38" r="2.3"/><circle cx="13.5" cy="-38" r="2.3"/></g><path d="M-0.5 -10V42" stroke="{h}" stroke-width="1.1" opacity=".8"/><path d="M2.5 -10V42" stroke="{l}" stroke-width="1" opacity=".6"/><path d="M-7.5 -19.5H7.5M-6 -14H6" stroke="{l}" stroke-width=".9" opacity=".8"/><path d="M6 27H20M6 38H15" stroke="{l}" stroke-width="1" opacity=".7"/><path d="M-17 -45A10 10 0 0 1 -8 -54" fill="none" stroke="{h}" stroke-width="1.2" stroke-linecap="round" opacity=".8"/>"#,
        l = m.line,
        h = m.hi
    );
    (out, det)
}

/// Rising sun over three rows of waves.
fn sun(m: &crate::leagues::Metal) -> (String, String) {
    let mut rays = String::new();
    for i in 0..11 {
        let a = 195.0 + i as f32 * 15.0;
        let (len, half) = if i % 2 == 0 { (49.0, 4.2) } else { (41.0, 3.6) };
        rays.push_str(&poly(&[
            pt(0.0, 6.0, 30.0, a - half),
            pt(0.0, 6.0, len, a),
            pt(0.0, 6.0, 30.0, a + half),
        ]));
    }
    let mut out = format!(
        r#"<path d="M-25 7A25 25 0 0 1 25 7Z"/><path d="{rays}"/><path d="M-50 8.5H50V12H-50Z"/>"#
    );
    // waves: three sinuous bands tapering at their ends
    let mut det = String::new();
    for (row, (y0, w)) in [(21.0f32, 46.0f32), (32.0, 42.0), (43.0, 33.0)]
        .iter()
        .enumerate()
    {
        let ph = row as f32 * 1.6;
        let wave = |x: f32| y0 + 2.3 * ((x / 19.0) * std::f32::consts::TAU + ph).sin();
        let th = |x: f32| 4.6 * (1.0 - (x / w).powi(6)).max(0.15);
        let n = (2.0 * w / 2.0) as i32;
        let mut top = Vec::new();
        let mut bot = Vec::new();
        for i in 0..=n {
            let x = -w + 2.0 * w * i as f32 / n as f32;
            let y = wave(x);
            top.push((x, y - th(x) / 2.0));
            bot.push((x, y + th(x) / 2.0));
        }
        bot.reverse();
        top.extend(bot);
        out.push_str(&format!(r#"<path d="{}"/>"#, poly(&top)));
    }
    det.push_str(&format!(
        r#"<path d="M-20 3A21 21 0 0 1 10 -12" fill="none" stroke="{}" stroke-width="1.4" stroke-linecap="round" opacity=".8"/><path d="M-50 10.2H50" stroke="{}" stroke-width=".9" opacity=".7"/>"#,
        m.hi, m.line
    ));
    (out, det)
}

/// Two peaks with snow and a fir tree in front.
fn peaks(m: &crate::leagues::Metal) -> (String, String) {
    let out = r#"<path d="M-20 34L14 -44L23 -31L29 -37L54 34Z"/><path d="M-44 34L-12 -12L2 6L12 34Z"/><path d="M-54 31Q0 25 54 31V38Q0 33 -54 38Z"/>"#.to_string();
    let det = format!(
        r#"<path d="M14 -44L5.3 -24L10.5 -26.5L14.5 -21.5L18.5 -27.5L23 -24L25 -28.5L23 -31Z" fill="{h}" stroke="{l}" stroke-width=".8"/><path d="M-12 -12L-18 -3.2L-13 -5L-9 -1L-5 -4L-3 -1.5Z" fill="{h}" stroke="{l}" stroke-width=".8"/><path d="M20 -26L28 -6M26 -20L36 0M32 -28L42 -4M36 -10L46 12M28 0L36 18M42 4L50 24M40 18L46 30M0 2L6 18M-4 -4L4 26" stroke="{l}" stroke-width="1" opacity=".55"/><path d="M14 -38L-10 18" stroke="{h}" stroke-width="1.2" opacity=".55"/><path d="M-54 33Q0 27 54 33" fill="none" stroke="{h}" stroke-width="1" opacity=".7"/>"#,
        l = m.line,
        h = m.hi
    );
    (out, det)
}

/// The fir in front of the peaks (its own relief layer so it stands out against them).
fn fir(m: &crate::leagues::Metal) -> (String, String) {
    let out = r#"<path d="M0 -36L-8 -22L-4 -23L-11 -10L-6 -11L-14 2L-8 1L-17 15L-2 14V26H2V14L17 15L8 1L14 2L6 -11L11 -10L4 -23L8 -22Z"/>"#.to_string();
    let det = format!(
        r#"<path d="M0 -30V22M-6 -17L0 -13L6 -17M-9 -4L0 1L9 -4M-12 9L0 14L12 9" fill="none" stroke="{}" stroke-width="1" opacity=".7"/><path d="M-1 -33L-7.5 -21.5M-4.5 -21.5L-10.5 -9.5M-6.5 -9.5L-13.5 2.5M-8.5 1.5L-16 14.5" fill="none" stroke="{}" stroke-width=".9" stroke-linecap="round" opacity=".75"/>"#,
        m.line, m.hi
    );
    (out, det)
}

/// Crescent moon and stars over railway tracks running to the horizon.
fn rails(m: &crate::leagues::Metal) -> (String, String) {
    // crescent: outer circle minus an offset circle
    let (x1, y1, r1) = (-8.0f32, -28.0f32, 20.0f32);
    let (x2, y2, r2) = (1.0f32, -33.0f32, 16.5f32);
    let (dx, dy) = (x2 - x1, y2 - y1);
    let d = (dx * dx + dy * dy).sqrt();
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let (px, py) = (x1 + a * dx / d, y1 + a * dy / d);
    let i1 = (px - h * dy / d, py + h * dx / d);
    let i2 = (px + h * dy / d, py - h * dx / d);
    // the inner edge runs counter-clockwise on the second circle from i2 back to i1
    let ang = |p: (f32, f32)| (p.1 - y2).atan2(p.0 - x2).to_degrees();
    let span = (ang(i2) - ang(i1)).rem_euclid(360.0);
    let large = if span > 180.0 { 1 } else { 0 };
    let moon = format!(
        "M{} {}A{} {} 0 1 1 {} {}A{} {} 0 {large} 0 {} {}Z",
        f(i1.0),
        f(i1.1),
        f(r1),
        f(r1),
        f(i2.0),
        f(i2.1),
        f(r2),
        f(r2),
        f(i1.0),
        f(i1.1)
    );
    // rails converge on the vanishing point (0, 4); k runs from 0 at the horizon to 1 at the bottom
    let k = |y: f32| (y - 4.0) / 50.0;
    let rx = |y: f32| 1.2 + k(y) * 27.0;
    let rw = |y: f32| 0.7 + k(y) * 4.3;
    let mut out = format!(r#"<path d="{moon}"/>"#);
    for s in [-1.0f32, 1.0] {
        out.push_str(&format!(
            r#"<path d="{}"/>"#,
            poly(&[
                (s * (rx(54.0) + rw(54.0)), 54.0),
                (s * (rx(5.0) + rw(5.0)), 5.0),
                (s * rx(5.0), 5.0),
                (s * rx(54.0), 54.0)
            ])
        ));
    }
    let mut ties = String::new();
    for i in 0..9 {
        let y = 4.0 + 50.0 / (1.0 + i as f32 * 0.55);
        let half = rx(y) * 1.32 + 1.0;
        let th = 0.8 + k(y) * 4.2;
        ties.push_str(&poly(&[
            (-half, y - th),
            (half, y - th),
            (half * 1.02, y),
            (-half * 1.02, y),
        ]));
    }
    out.push_str(&format!(
        r#"<path d="{ties}"/><path d="M-50 3H50V5.5H-50Z"/>"#
    ));
    for (sx, sy, sr) in [
        (22.0, -44.0, 5.5),
        (32.0, -24.0, 4.0),
        (16.0, -16.0, 3.2),
        (-36.0, -46.0, 3.2),
    ] {
        out.push_str(&format!(
            r#"<path d="{}"/>"#,
            star(sx, sy, sr, sr * 0.32, 4, -90.0)
        ));
    }
    let det = format!(
        r#"<path d="M-25 -21A18 18 0 0 1 -18 -44" fill="none" stroke="{h}" stroke-width="1.4" stroke-linecap="round" opacity=".8"/><path d="M-50 4.2H50" stroke="{h}" stroke-width=".8" opacity=".7"/><path d="M-31 54L-2 5M31 54L2 5" stroke="{h}" stroke-width=".9" opacity=".75"/>"#,
        h = m.hi
    );
    (out, det)
}

/// Lyre with curled arms, a yoke and five strings.
fn lyre(m: &crate::leagues::Metal) -> (String, String) {
    let arm = |s: f32| {
        tapered(
            &[
                [
                    (s * 10.0, 40.0),
                    (s * 42.0, 26.0),
                    (s * 42.0, -8.0),
                    (s * 24.0, -24.0),
                ],
                [
                    (s * 24.0, -24.0),
                    (s * 14.0, -33.0),
                    (s * 22.0, -48.0),
                    (s * 34.0, -46.0),
                ],
            ],
            &[10.0, 6.0, 4.0],
            14,
        )
    };
    let out = format!(
        r#"<path d="{}"/><path d="{}"/><circle cx="-35" cy="-45" r="4.8"/><circle cx="35" cy="-45" r="4.8"/><path d="M-27 -31Q0 -36 27 -31L27 -25Q0 -30 -27 -25Z"/><path d="M-24 33Q0 28 24 33L19 46Q0 51 -19 46Z"/>"#,
        arm(-1.0),
        arm(1.0)
    );
    let mut det = String::new();
    let mut strings = String::new();
    for i in 0..5 {
        let x = -10.0 + i as f32 * 5.0;
        strings.push_str(&format!("M{} -28V32", f(x)));
    }
    det.push_str(&format!(
        r##"<path d="{strings}" transform="translate(.9 .9)" stroke="#000" stroke-opacity=".45" stroke-width="1.3"/><path d="{strings}" stroke="{h}" stroke-width="1.3"/><path d="M-20 37Q0 33 20 37M-18 43Q0 47 18 43" fill="none" stroke="{l}" stroke-width="1" opacity=".7"/><circle cx="0" cy="40" r="3" fill="url(#bd)" stroke="{l}" stroke-width=".8"/><path d="M-12 36C-34 26 -38 -4 -24 -20M12 36C34 26 38 -4 24 -20" fill="none" stroke="{l}" stroke-width="1" opacity=".55"/><path d="M-26 -28.5Q0 -33.5 26 -28.5" fill="none" stroke="{h}" stroke-width="1" opacity=".8"/><path d="M-36 -42A5 5 0 0 1 -38 -48" fill="none" stroke="{h}" stroke-width="1.2" opacity=".8"/>"##,
        l = m.line,
        h = m.hi
    ));
    (out, det)
}

// ───────────────────────── emblem ─────────────────────────

pub fn svg(n: u8) -> String {
    let n = n.min(9) as usize;
    let m = GOLD;
    let e = COLORS[n];
    let (cx, cy, r) = (120.0f32, 104.0f32, 94.0f32);
    let mut d = String::new();
    let mut b = String::new();
    d.push_str(&metal_grad("rim", &m));
    d.push_str(&metal_grad_rev("stp", &m));
    d.push_str(&bead_grad("bd", &m));
    d.push_str(&lin_u(
        "fc",
        -45.0,
        -55.0,
        40.0,
        55.0,
        &[(0.0, m.hi), (0.5, m.mid), (1.0, &mix(m.mid, m.lo, 0.6))],
    ));
    let lift = if n == 9 { 0.3 } else { 0.18 };
    d.push_str(&rad(
        "en",
        0.42,
        0.34,
        0.75,
        &[
            (0.0, &mix(e, "#ffffff", lift)),
            (0.6, e),
            (1.0, &mix(e, "#000000", 0.5)),
        ],
    ));

    soft_shadow(&mut d, &mut b, "sh", cx, cy + 3.0, r, 9.0, 0.55);
    // ribbon tails behind the medal
    ribbon_back(&mut b, e, &m);

    // rim, beads, step and enamel
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#rim)" stroke="{}" stroke-width="1.6"/>"#,
        f(cx),
        f(cy),
        f(r),
        m.line
    ));
    ring(&mut b, cx, cy, r - 1.8, m.hi, 1.0, 0.7);
    ring(&mut b, cx, cy, r - 7.5, m.line, 7.6, 0.35);
    beads(&mut b, cx, cy, r - 7.5, 60, 2.75, "url(#bd)", 0.0);
    let rf = r - 14.5;
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#stp)" stroke="{}" stroke-width="1"/>"#,
        f(cx),
        f(cy),
        f(rf),
        m.line
    ));
    let re = rf - 3.0;
    b.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="{}" fill="url(#en)" stroke="{}" stroke-width="1"/>"#,
        f(cx),
        f(cy),
        f(re),
        m.line
    ));
    // sunray guilloche under the enamel
    let mut p = String::new();
    for i in 0..120 {
        let a = i as f32 * 3.0;
        let (x0, y0) = pt(cx, cy, 6.0, a);
        let (x1, y1) = pt(cx, cy, re - 1.0, a);
        p.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
    }
    b.push_str(&format!(
        r#"<path d="{p}" stroke="{}" stroke-width=".6" opacity=".16"/>"#,
        mix(e, "#ffffff", 0.6)
    ));
    // inner shadow under the rim, thin engraved brass border line
    b.push_str(&format!(
        r##"<path d="M{} {}A{} {} 0 0 1 {} {}" fill="none" stroke="#000" stroke-width="2.4" opacity=".35"/>"##,
        f(cx - re + 1.4),
        f(cy - 3.0),
        f(re - 1.4),
        f(re - 1.4),
        f(cx + re - 1.4),
        f(cy - 3.0)
    ));
    ring(&mut b, cx, cy, re - 6.0, m.lo, 1.8, 0.9);
    ring(&mut b, cx, cy, re - 6.4, m.hi, 0.8, 0.8);

    // the symbol
    let (paths, det) = match n {
        0 => cup(&m, e),
        1 => anchor(&m),
        2 => grapes(&m),
        3 => mask(&m),
        4 => key(&m, e),
        5 => sun(&m),
        6 => peaks(&m),
        7 => rails(&m),
        8 => lyre(&m),
        _ => {
            d.push_str(&leaf_def("lf", &m));
            (
                crown_paths(),
                crown_detail(&m, &mix(EMERALD, "#3a9a74", 0.4), "url(#bd)"),
            )
        }
    };
    let (sx, sy, ss, rot) = match n {
        0 => (cx, cy + 4.0, 1.0, 0.0),
        1 => (cx, cy + 1.0, 1.0, 0.0),
        2 => (cx + 3.0, cy + 6.0, 1.0, 0.0),
        3 => (cx, cy + 6.0, 1.0, 0.0),
        4 => (cx - 2.0, cy + 2.0, 1.05, 38.0),
        5 => (cx, cy, 1.0, 0.0),
        6 => (cx, cy, 1.0, 0.0),
        7 => (cx, cy + 2.0, 1.0, 0.0),
        8 => (cx, cy + 3.0, 1.0, 0.0),
        _ => (cx, cy + 7.0, 0.7, 0.0),
    };
    let tr = format!(
        "translate({} {}) rotate({}) scale({})",
        f(sx),
        f(sy),
        f(rot),
        f(ss)
    );
    if n == 9 {
        // laurel wreath around the crown
        laurel(
            &mut b,
            cx,
            cy + 2.0,
            53.0,
            100.0,
            240.0,
            10,
            0.95,
            "lf",
            "url(#bd)",
            &m,
        );
        laurel(
            &mut b,
            cx,
            cy + 2.0,
            53.0,
            80.0,
            -60.0,
            10,
            0.95,
            "lf",
            "url(#bd)",
            &m,
        );
        b.push_str(&format!(
            r#"<g transform="{tr}">{}</g>"#,
            crown_velvet("#4e0c19", m.line)
        ));
    }
    d.push_str(&format!(r#"<g id="sy" transform="{tr}">{paths}</g>"#));
    emboss(&mut b, "sy", &m, "url(#fc)", 0.85);
    b.push_str(&format!(r#"<g transform="{tr}">{det}</g>"#));
    if n == 6 {
        let (tree, tdet) = fir(&m);
        let tt = format!("translate({} {})", f(sx - 33.0), f(sy + 8.0));
        d.push_str(&format!(r#"<g id="s2" transform="{tt}">{tree}</g>"#));
        emboss(&mut b, "s2", &m, "url(#fc)", 0.85);
        b.push_str(&format!(r#"<g transform="{tt}">{tdet}</g>"#));
    }

    ribbon_front(&mut b, e, &m);
    crate::doc(240, 240, &format!("<defs>{d}</defs>{b}"))
}

/// Swallow-tailed ends of the ribbon, behind the medal (the front band spans x 58..182).
fn ribbon_back(b: &mut String, e: &str, m: &crate::leagues::Metal) {
    let tail = mix(e, "#000000", 0.25);
    let fold = mix(e, "#000000", 0.55);
    for s in [-1.0f32, 1.0] {
        let x = |v: f32| 120.0 + s * v;
        let hem = format!(
            "M{} 198.5L{} 200.2M{} 218.5L{} 216.8",
            f(x(56.0)),
            f(x(93.0)),
            f(x(56.0)),
            f(x(93.0))
        );
        b.push_str(&format!(
            r#"<path d="{}" fill="{tail}" stroke="{}" stroke-width="1.1" stroke-linejoin="round"/><path d="{}" fill="none" stroke="{}" stroke-width=".8" opacity=".8"/><path d="{}" fill="{fold}" stroke="{}" stroke-width="1" stroke-linejoin="round"/>"#,
            poly(&[(x(50.0), 195.0), (x(98.0), 197.0), (x(88.0), 208.5), (x(98.0), 220.0), (x(50.0), 222.0)]),
            m.line,
            hem,
            m.mid,
            poly(&[(x(62.0), 212.0), (x(52.0), 220.0), (x(52.0), 210.0)]),
            m.line
        ));
    }
}

/// Front band of the ribbon across the bottom of the medal, with a brass hem and a lozenge.
fn ribbon_front(b: &mut String, e: &str, m: &crate::leagues::Metal) {
    let band = mix(e, "#ffffff", 0.08);
    b.push_str(&format!(
        r#"{}<path d="M58 188Q120 204 182 188L182 210Q120 226 58 210Z" fill="url(#rb)" stroke="{l}" stroke-width="1.2"/><path d="M60 191.5Q120 207.5 180 191.5M60 206.5Q120 222.5 180 206.5" fill="none" stroke="{mid}" stroke-width="1.1"/><path d="M62 194Q120 210 178 194" fill="none" stroke="{hi}" stroke-width=".8" opacity=".35"/><path d="M120 203.5L125 207.5L120 211.5L115 207.5Z" fill="url(#bd)" stroke="{l}" stroke-width=".8"/><circle cx="108" cy="206.6" r="1.6" fill="{mid}"/><circle cx="132" cy="206.6" r="1.6" fill="{mid}"/>"#,
        lin("rb", 0.0, 0.0, 0.0, 1.0, &[(0.0, &mix(&band, "#ffffff", 0.12)), (0.5, &band), (1.0, &mix(&band, "#000000", 0.3))]),
        l = m.line,
        mid = m.mid,
        hi = m.hi
    ));
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn every_venue_is_a_clean_emblem() {
        for n in 0..crate::VENUE_COUNT {
            let s = super::svg(n);
            check(&format!("venue {n}"), &s, 40_000);
            let pm = render(&s, 120, 120);
            assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0, "venue {n} corner");
            assert_eq!(pm.pixel(119, 0).unwrap().alpha(), 0, "venue {n} corner");
            assert_eq!(pm.pixel(60, 52).unwrap().alpha(), 255, "venue {n} center");
        }
    }
}
