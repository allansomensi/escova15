//! Simplified country flags. viewBox 60×40, full bleed, no outline (the game rounds the corners
//! and draws the border). Emblems are simplified so they stay recognizable around 24 px wide.
use crate::kit::{f, poly, star, star_pts};
use std::fmt::Write as _;

pub fn svg(code: &str) -> Option<String> {
    if !crate::COUNTRIES.contains(&code) {
        return None;
    }
    let body = match code {
        "BR" => brazil(),
        "PT" => portugal(),
        "ES" => spain(),
        "AR" => format!("{}{}", h(&["#74acdf", "#fff", "#74acdf"]), sun(30.0, 20.0, 4.9, 2.4, "#f6b40e", "#85340a")),
        "UY" => uruguay(),
        "PY" => paraguay(),
        "CL" => format!(r##"<rect width="60" height="40" fill="#d52b1e"/><rect width="60" height="20" fill="#fff"/><rect width="20" height="20" fill="#0039a6"/>{}"##, st(10.0, 10.0, 4.6, "#fff")),
        "BO" => h(&["#d52b1e", "#f9e300", "#007934"]),
        "PE" => v(&["#d91023", "#fff", "#d91023"]),
        "EC" => ecuador(),
        "CO" => hw(&[(2.0, "#fcd116"), (1.0, "#003893"), (1.0, "#ce1126")]),
        "VE" => venezuela(),
        "MX" => mexico(),
        "CU" => format!(r##"{}<path d="M0 0L34.6 20L0 40Z" fill="#cf142b"/>{}"##, h(&["#002a8f", "#fff", "#002a8f", "#fff", "#002a8f"]), st(11.5, 20.0, 5.2, "#fff")),
        "DO" => dominican(),
        "PR" => format!(r##"{}<path d="M0 0L34.6 20L0 40Z" fill="#0050f0"/>{}"##, h(&["#ed0000", "#fff", "#ed0000", "#fff", "#ed0000"]), st(11.5, 20.0, 5.2, "#fff")),
        "GT" => guatemala(),
        "HN" => {
            let mut s = h(&["#18a8e0", "#fff", "#18a8e0"]);
            for (x, y) in [(30.0, 20.0), (24.5, 17.0), (35.5, 17.0), (24.5, 23.0), (35.5, 23.0)] {
                s.push_str(&st(x, y, 1.8, "#18a8e0"));
            }
            s
        }
        "SV" => central_american("#0f47af", true),
        "NI" => central_american("#0067c6", false),
        "CR" => hw(&[(1.0, "#002b7f"), (1.0, "#fff"), (2.0, "#ce1126"), (1.0, "#fff"), (1.0, "#002b7f")]),
        "PA" => format!(
            r##"<rect width="60" height="40" fill="#fff"/><rect x="30" width="30" height="20" fill="#d21034"/><rect y="20" width="30" height="20" fill="#005293"/>{}{}"##,
            st(15.0, 10.0, 4.4, "#005293"),
            st(45.0, 30.0, 4.4, "#d21034")
        ),
        "US" => usa(),
        "CA" => canada(),
        "GB" => union_jack("uj"),
        "IE" => v(&["#169b62", "#fff", "#ff883e"]),
        "FR" => v(&["#0055a4", "#fff", "#ef4135"]),
        "IT" => v(&["#009246", "#fff", "#ce2b37"]),
        "DE" => h(&["#000", "#dd0000", "#ffce00"]),
        "NL" => h(&["#ae1c28", "#fff", "#21468b"]),
        "BE" => v(&["#000", "#fdda24", "#ef3340"]),
        "CH" => r##"<rect width="60" height="40" fill="#da291c"/><path d="M26 8H34V16H42V24H34V32H26V24H18V16H26Z" fill="#fff"/>"##.to_string(),
        "AT" => h(&["#ed2939", "#fff", "#ed2939"]),
        "PL" => h(&["#fff", "#dc143c"]),
        "SE" => nordic("#006aa7", None, "#fecc00", 16.0, 10.0),
        "NO" => nordic("#ba0c2f", Some("#fff"), "#00205b", 22.0, 16.0),
        "DK" => nordic("#c8102e", None, "#fff", 37.0, 28.0),
        "FI" => nordic("#fff", None, "#003580", 18.0, 11.0),
        "AO" => angola(),
        "MZ" => mozambique(),
        "CV" => cape_verde(),
        "JP" => r##"<rect width="60" height="40" fill="#fff"/><circle cx="30" cy="20" r="12" fill="#bc002d"/>"##.to_string(),
        "KR" => korea(),
        "CN" => china(),
        "IN" => india(),
        "AU" => australia(),
        "ZA" => south_africa(),
        "MA" => format!(
            r##"<rect width="60" height="40" fill="#c1272d"/><path d="{}" fill="none" stroke="#006233" stroke-width="1.7" stroke-linejoin="miter"/>"##,
            pentagram(30.0, 20.8, 8.6)
        ),
        "TR" => format!(
            r##"<rect width="60" height="40" fill="#e30a17"/><circle cx="21.5" cy="20" r="10" fill="#fff"/><circle cx="24" cy="20" r="8" fill="#e30a17"/><path d="{}" fill="#fff"/>"##,
            star(34.0, 20.0, 5.0, 2.0, 5, 180.0)
        ),
        "RU" => h(&["#fff", "#0039a6", "#d52b1e"]),
        "UA" => h(&["#0057b7", "#ffd700"]),
        "GR" => greece(),
        "RO" => v(&["#002b7f", "#fcd116", "#ce1126"]),
        "IL" => israel(),
        _ => philippines(),
    };
    Some(crate::doc(
        60,
        40,
        &format!(
            r##"<clipPath id="fcl"><rect width="60" height="40"/></clipPath><g clip-path="url(#fcl)">{body}</g><linearGradient id="fsh" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset=".45" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".12"/></linearGradient><rect width="60" height="40" fill="url(#fsh)"/>"##
        ),
    ))
}

// ───────────────────────── helpers ─────────────────────────

/// Weighted horizontal stripes.
fn hw(s: &[(f32, &str)]) -> String {
    let total: f32 = s.iter().map(|x| x.0).sum();
    // opaque base in the first color, then each later stripe from its top edge down to the
    // bottom, so anti-aliased seams can never leave semi-transparent pixels
    let mut out = format!(r#"<rect width="60" height="40" fill="{}"/>"#, s[0].1);
    let mut y = 0.0;
    for (i, (w, c)) in s.iter().enumerate() {
        if i > 0 {
            let _ = write!(
                out,
                r#"<rect y="{}" width="60" height="{}" fill="{c}"/>"#,
                f(y),
                f(40.0 - y)
            );
        }
        y += 40.0 * w / total;
    }
    out
}

fn h(c: &[&str]) -> String {
    hw(&c.iter().map(|c| (1.0, *c)).collect::<Vec<_>>())
}

fn v(c: &[&str]) -> String {
    let w = 60.0 / c.len() as f32;
    let mut out = format!(r#"<rect width="60" height="40" fill="{}"/>"#, c[0]);
    for (i, col) in c.iter().enumerate().skip(1) {
        let x = i as f32 * w;
        let _ = write!(
            out,
            r#"<rect x="{}" width="{}" height="40" fill="{col}"/>"#,
            f(x),
            f(60.0 - x)
        );
    }
    out
}

/// Five-pointed star, one point up.
fn st(cx: f32, cy: f32, r: f32, col: &str) -> String {
    format!(
        r#"<path d="{}" fill="{col}"/>"#,
        star(cx, cy, r, r * 0.382, 5, -90.0)
    )
}

/// Star rotated so its first point aims at angle `rot` degrees.
fn st_rot(cx: f32, cy: f32, r: f32, rot: f32, col: &str) -> String {
    format!(
        r#"<path d="{}" fill="{col}"/>"#,
        star(cx, cy, r, r * 0.382, 5, rot)
    )
}

/// Sun of May style sun: wavy rays and a disc.
fn sun(cx: f32, cy: f32, r: f32, disc: f32, fill: &str, line: &str) -> String {
    format!(
        r#"<path d="{}" fill="{fill}" stroke="{line}" stroke-width=".35" stroke-linejoin="round"/><circle cx="{}" cy="{}" r="{}" fill="{fill}" stroke="{line}" stroke-width=".45"/>"#,
        star(cx, cy, r, r * 0.56, 16, -90.0),
        f(cx),
        f(cy),
        f(disc)
    )
}

fn pentagram(cx: f32, cy: f32, r: f32) -> String {
    let p: Vec<(f32, f32)> = (0..5)
        .map(|i| {
            let a = (-90.0 + i as f32 * 144.0f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    poly(&p)
}

/// Scandinavian cross; `w` × `h` are the official proportions of the flag (the cross is
/// placed with the canonical hoist offset of each flag).
fn nordic(bg: &str, border: Option<&str>, cross: &str, w: f32, hgt: f32) -> String {
    let (ux, uy) = (60.0 / w, 40.0 / hgt);
    let (x0, cw, y0, ch) = match w as u32 {
        16 => (5.0 * ux, 2.0 * ux, 4.0 * uy, 2.0 * uy),
        22 => (7.0 * ux, 2.0 * ux, 7.0 * uy, 2.0 * uy),
        37 => (12.0 * ux, 4.0 * ux, 12.0 * uy, 4.0 * uy),
        _ => (5.0 * ux, 3.0 * ux, 4.0 * uy, 3.0 * uy),
    };
    let mut s = format!(r#"<rect width="60" height="40" fill="{bg}"/>"#);
    if let Some(b) = border {
        let (bx, by) = (ux, uy);
        let _ = write!(
            s,
            r#"<rect x="{}" width="{}" height="40" fill="{b}"/><rect y="{}" width="60" height="{}" fill="{b}"/>"#,
            f(x0 - bx),
            f(cw + 2.0 * bx),
            f(y0 - by),
            f(ch + 2.0 * by)
        );
    }
    let _ = write!(
        s,
        r#"<rect x="{}" width="{}" height="40" fill="{cross}"/><rect y="{}" width="60" height="{}" fill="{cross}"/>"#,
        f(x0),
        f(cw),
        f(y0),
        f(ch)
    );
    s
}

fn union_jack(id: &str) -> String {
    format!(
        r##"<clipPath id="{id}"><path d="M30 20h30v20zv20h-30zh-30v-20zv-20h30z"/></clipPath><clipPath id="{id}b"><rect width="60" height="40"/></clipPath><g clip-path="url(#{id}b)"><rect width="60" height="40" fill="#012169"/><path d="M0 0L60 40M60 0L0 40" stroke="#fff" stroke-width="8"/><path d="M0 0L60 40M60 0L0 40" clip-path="url(#{id})" stroke="#c8102e" stroke-width="5.3"/><path d="M30 0V40M0 20H60" stroke="#fff" stroke-width="13.3"/><path d="M30 0V40M0 20H60" stroke="#c8102e" stroke-width="8"/></g>"##
    )
}

// ───────────────────────── flags ─────────────────────────

fn brazil() -> String {
    let mut s = String::from(
        r##"<rect width="60" height="40" fill="#009c3b"/><path d="M30 4.8L55 20L30 35.2L5 20Z" fill="#fedf00"/><circle cx="30" cy="20" r="9.2" fill="#002776"/><path d="M21.2 17.6Q31 15.2 38.9 21.6" fill="none" stroke="#fff" stroke-width="1.9"/>"##,
    );
    for (x, y, r) in [
        (25.0, 23.5, 0.55),
        (28.0, 26.0, 0.6),
        (31.5, 24.5, 0.55),
        (34.5, 26.5, 0.5),
        (30.0, 29.0, 0.55),
        (26.5, 20.6, 0.45),
        (35.5, 22.6, 0.45),
        (32.0, 21.0, 0.4),
    ] {
        let _ = write!(s, r##"<circle cx="{x}" cy="{y}" r="{r}" fill="#fff"/>"##);
    }
    s
}

fn portugal() -> String {
    let mut s = String::from(
        r##"<rect width="60" height="40" fill="#da291c"/><rect width="24" height="40" fill="#046a38"/><g fill="none" stroke="#ffe000"><circle cx="24" cy="20" r="7.4" stroke-width="1.6"/><ellipse cx="24" cy="20" rx="7.4" ry="2.6" stroke-width="1"/><path d="M17.2 17.2L30.8 22.8M17.2 22.8L30.8 17.2" stroke-width=".9"/></g>"##,
    );
    s.push_str(r##"<path d="M19.6 13.6H28.4V20.6C28.4 24 26.2 25.8 24 26.4C21.8 25.8 19.6 24 19.6 20.6Z" fill="#da291c" stroke="#fff" stroke-width=".5"/><path d="M21.5 15.4H26.5V20.4C26.5 22.4 25.3 23.5 24 24C22.7 23.5 21.5 22.4 21.5 20.4Z" fill="#fff"/>"##);
    for (x, y) in [
        (24.0, 17.2),
        (22.6, 19.4),
        (24.0, 19.4),
        (25.4, 19.4),
        (24.0, 21.6),
    ] {
        let _ = write!(
            s,
            r##"<rect x="{}" y="{}" width="1.1" height="1.4" rx=".3" fill="#003399"/>"##,
            f(x - 0.55),
            f(y - 0.7)
        );
    }
    for (x, y) in [
        (20.6, 14.6),
        (24.0, 14.5),
        (27.4, 14.6),
        (20.6, 19.0),
        (27.4, 19.0),
        (21.6, 23.4),
        (26.4, 23.4),
    ] {
        let _ = write!(
            s,
            r##"<rect x="{}" y="{}" width="1" height="1" fill="#ffe000"/>"##,
            f(x - 0.5),
            f(y - 0.5)
        );
    }
    s
}

fn spain() -> String {
    let mut s = hw(&[(1.0, "#aa151b"), (2.0, "#f1bf00"), (1.0, "#aa151b")]);
    s.push_str(
        r##"<g stroke="#7a4a00" stroke-width=".35"><rect x="13" y="15" width="2.2" height="11" fill="#e8e8e8"/><rect x="24.8" y="15" width="2.2" height="11" fill="#e8e8e8"/><rect x="12.4" y="13.8" width="3.4" height="1.6" fill="#f1bf00"/><rect x="24.2" y="13.8" width="3.4" height="1.6" fill="#f1bf00"/><rect x="12.4" y="25.6" width="3.4" height="1.6" fill="#f1bf00"/><rect x="24.2" y="25.6" width="3.4" height="1.6" fill="#f1bf00"/><path d="M12.2 19.5H15.9M24.1 19.5H27.8" stroke="#aa151b" stroke-width="1.2"/><path d="M16.6 13.6L16 10.4L18 11.8L20 9.6L22 11.8L24 10.4L23.4 13.6Z" fill="#f1bf00"/><path d="M16.6 13.6H23.4V21.6C23.4 24.6 21.6 26.2 20 26.2C18.4 26.2 16.6 24.6 16.6 21.6Z" fill="#c8102e"/><path d="M20 13.6H23.4V19.4H20Z" fill="#f4f4f4"/><path d="M16.6 19.4H20V25.9C18.2 25.4 16.6 24 16.6 21.6Z" fill="#f1bf00"/><path d="M20 19.4H23.4V21.6C23.4 24 22 25.4 20 25.9Z" fill="#c8102e"/></g><path d="M17.3 20.3V24.6M18.3 20.3V25.4M19.3 20.3V25.7" stroke="#c8102e" stroke-width=".55"/><rect x="17.6" y="14.8" width="1.8" height="2.6" fill="#f1bf00"/><circle cx="21.7" cy="16.5" r="1.1" fill="#9b2a8a"/><circle cx="20" cy="19.5" r="1.1" fill="#2a5cb8" stroke="#f1bf00" stroke-width=".4"/>"##,
    );
    s
}

fn uruguay() -> String {
    let mut s = String::from(r##"<rect width="60" height="40" fill="#fff"/>"##);
    let sh = 40.0 / 9.0;
    for i in (1..9).step_by(2) {
        let _ = write!(
            s,
            r##"<rect y="{}" width="60" height="{}" fill="#0038a8"/>"##,
            f(i as f32 * sh),
            f(sh)
        );
    }
    let side = 5.0 * sh;
    let _ = write!(
        s,
        r##"<rect width="{}" height="{}" fill="#fff"/>"##,
        f(side),
        f(side)
    );
    s.push_str(&sun(side / 2.0, side / 2.0, 7.2, 3.4, "#fcd116", "#8c6239"));
    s
}

fn paraguay() -> String {
    format!(
        r##"{}<circle cx="30" cy="20" r="4.6" fill="#fff" stroke="#0038a8" stroke-width=".5"/><circle cx="30" cy="20" r="3.4" fill="none" stroke="#3a9a3a" stroke-width="1.3"/>{}"##,
        h(&["#d52b1e", "#fff", "#0038a8"]),
        st(30.0, 20.0, 2.1, "#fedf00")
    )
}

fn ecuador() -> String {
    format!(
        r##"{}<path d="M23.4 15.6Q30 11.4 36.6 15.6Q33 15.4 30 17.4Q27 15.4 23.4 15.6Z" fill="#4a3018"/><ellipse cx="30" cy="21.6" rx="3.8" ry="4.8" fill="#79c6f0" stroke="#d9a600" stroke-width=".9"/><path d="M26.6 22.6Q28.5 19.6 30.4 21.6Q31.6 19.6 33.4 22.6V24Q30 27 26.6 24Z" fill="#3a9a3a"/><path d="M28.8 16.8H31.2V18H28.8Z" fill="#4a3018"/>"##,
        hw(&[(2.0, "#ffdd00"), (1.0, "#034ea2"), (1.0, "#ed1c24")])
    )
}

fn venezuela() -> String {
    let mut s = h(&["#ffcc00", "#00247d", "#cf142b"]);
    for i in 0..8 {
        let a = (200.0 + i as f32 * (140.0 / 7.0)).to_radians();
        let (x, y) = (30.0 + 9.4 * a.cos(), 29.0 + 9.4 * a.sin());
        s.push_str(&st(x, y, 1.25, "#fff"));
    }
    s
}

fn mexico() -> String {
    format!(
        r##"{}<path d="M24.6 21.2Q25 26.6 30 26.8Q35 26.6 35.4 21.2" fill="none" stroke="#2e7d32" stroke-width="1.2" stroke-linecap="round"/><path d="M27.6 25H32.4" stroke="#6aa84f" stroke-width="1.6" stroke-linecap="round"/><path d="M27 22.6C26.4 19 27.6 15.8 30 15.6C32.6 15.4 33.8 17.6 33.2 20.2C32.8 22.6 31 24 29.4 24C28.2 24 27.2 23.6 27 22.6Z" fill="#8c5a1a"/><path d="M27.6 18.4L24.6 15.2L28.8 16.6Z" fill="#6b4210"/><path d="M31.6 15.8L33.4 14.4L33.2 16.6Z" fill="#6b4210"/><circle cx="31.4" cy="16.8" r=".7" fill="#f2c94c"/><path d="M28 22.6Q30.4 21.4 33 23" fill="none" stroke="#3a9a3a" stroke-width=".8"/>"##,
        v(&["#006847", "#fff", "#ce1126"])
    )
}

fn dominican() -> String {
    r##"<rect width="60" height="40" fill="#fff"/><rect width="26.5" height="16.5" fill="#002d62"/><rect x="33.5" width="26.5" height="16.5" fill="#ce1126"/><rect y="23.5" width="26.5" height="16.5" fill="#ce1126"/><rect x="33.5" y="23.5" width="26.5" height="16.5" fill="#002d62"/><path d="M27.6 17.2H32.4V20.8C32.4 22.4 31.2 23.2 30 23.6C28.8 23.2 27.6 22.4 27.6 20.8Z" fill="#002d62" stroke="#3a7a3a" stroke-width=".5"/><path d="M27.6 20H32.4V20.8C32.4 22.4 31.2 23.2 30 23.6C28.8 23.2 27.6 22.4 27.6 20.8Z" fill="#ce1126"/><path d="M29.3 18.6H30.7V21H29.3Z" fill="#fff"/><path d="M26.6 21.8Q27 24.8 30 25.2Q33 24.8 33.4 21.8" fill="none" stroke="#3a9a3a" stroke-width=".7"/>"##.to_string()
}

fn guatemala() -> String {
    format!(
        r##"{}<path d="M26.4 17.2A4.6 4.6 0 1 0 33.6 17.2" fill="none" stroke="#4c9b48" stroke-width="1.5" stroke-linecap="round"/><path d="M25.8 23.6L34.2 16.4M34.2 23.6L25.8 16.4" stroke="#8a8a8a" stroke-width=".7"/><rect x="27.4" y="18" width="5.2" height="4" rx=".6" fill="#f7eecd" stroke="#c9a65a" stroke-width=".45"/><path d="M29.4 17.6C30.6 16.4 32 16.6 32.4 17.4C31.4 17.4 30.6 17.8 30 18.4Z" fill="#2e8b3a"/>"##,
        v(&["#4997d0", "#fff", "#4997d0"])
    )
}

fn central_american(blue: &str, wreath: bool) -> String {
    let mut s = h(&[blue, "#fff", blue]);
    let _ = write!(
        s,
        r##"<circle cx="30" cy="20" r="4.6" fill="none" stroke="#d9a600" stroke-width=".9"/><path d="M30 16.4L33.4 22.4H26.6Z" fill="#5ab0e0" stroke="#d9a600" stroke-width=".45" stroke-linejoin="round"/><path d="M27.2 22.2L28.6 20.4L30 21.4L31.4 20L32.8 22.2Z" fill="#3a8a3a"/>"##
    );
    if wreath {
        s.push_str(r##"<path d="M24.6 19Q24.6 25.4 30 25.8Q35.4 25.4 35.4 19" fill="none" stroke="#2e8b3a" stroke-width="1" stroke-linecap="round"/>"##);
    }
    s
}

fn usa() -> String {
    let mut s = String::new();
    let sh = 40.0 / 13.0;
    s.push_str(r##"<rect width="60" height="40" fill="#fff"/>"##);
    for i in (0..13).step_by(2) {
        let _ = write!(
            s,
            r##"<rect y="{}" width="60" height="{}" fill="#b22234"/>"##,
            f(i as f32 * sh),
            f(sh)
        );
    }
    let ch = 7.0 * sh;
    let _ = write!(
        s,
        r##"<rect width="24" height="{}" fill="#3c3b6e"/><g fill="#fff">"##,
        f(ch)
    );
    for j in 0..9 {
        let y = ch / 10.0 * (j + 1) as f32;
        let (n, x0) = if j % 2 == 0 { (6, 2.0) } else { (5, 4.0) };
        for i in 0..n {
            let _ = write!(
                s,
                r#"<circle cx="{}" cy="{}" r=".7"/>"#,
                f(x0 + 4.0 * i as f32),
                f(y)
            );
        }
    }
    s.push_str("</g>");
    s
}

fn canada() -> String {
    let half = [
        (0.0, -10.0),
        (1.9, -6.6),
        (3.7, -7.5),
        (2.9, -2.4),
        (6.1, -5.6),
        (6.8, -3.9),
        (9.8, -4.7),
        (8.6, -1.3),
        (9.7, -0.5),
        (4.9, 3.4),
        (5.5, 5.1),
        (0.7, 4.4),
        (0.7, 9.8),
    ];
    let mut pts: Vec<(f32, f32)> = half
        .iter()
        .map(|(x, y)| (30.0 + x * 1.08, 20.0 + y * 1.08))
        .collect();
    pts.extend(
        half.iter()
            .rev()
            .take(half.len() - 1)
            .map(|(x, y)| (30.0 - x * 1.08, 20.0 + y * 1.08)),
    );
    format!(
        r##"<rect width="60" height="40" fill="#fff"/><rect width="15" height="40" fill="#d52b1e"/><rect x="45" width="15" height="40" fill="#d52b1e"/><path d="{}" fill="#d52b1e" stroke="#d52b1e" stroke-width=".3" stroke-linejoin="round"/>"##,
        poly(&pts)
    )
}

fn angola() -> String {
    r##"<rect width="60" height="40" fill="#000"/><rect width="60" height="20" fill="#cc092f"/><g fill="none" stroke="#ffcb00"><path d="M24.6 13.6A8 8 0 1 1 25.6 26.6" stroke-width="2.4"/><path d="M24.6 13.6A8 8 0 1 1 25.6 26.6" stroke-width="1.6" stroke-dasharray="1 1.2" transform="translate(30 20) scale(1.3) translate(-30 -20)"/></g><path d="M23.6 27.6L34.6 15.4C35.8 14.2 37.4 15 36.6 16.4L26 28.6Z" fill="#ffcb00"/><path d="M22.6 26.6L25.4 29.4" stroke="#ffcb00" stroke-width="1.6" stroke-linecap="round"/>"##.to_string()
        + &st(24.6, 16.6, 2.6, "#ffcb00")
}

fn mozambique() -> String {
    format!(
        r##"<rect width="60" height="40" fill="#fce100"/><rect width="60" height="27.6" fill="#fff"/><rect width="60" height="26.3" y=".1" fill="#000"/><rect width="60" height="13.8" fill="#fff"/><rect width="60" height="12.4" fill="#007168"/><path d="M0 0L24 20L0 40Z" fill="#d21034"/>{}<path d="M6.6 21.4H11.4V23.6H6.6Z" fill="#fff" stroke="#000" stroke-width=".4"/><path d="M6.2 18.6L11.8 24.4M11.8 18.6L6.2 24.4" stroke="#000" stroke-width=".7"/>"##,
        st(9.0, 21.0, 6.6, "#fce100")
    )
}

fn cape_verde() -> String {
    let mut s = String::from(
        r##"<rect width="60" height="40" fill="#003893"/><rect y="20" width="60" height="10" fill="#fff"/><rect y="23.3" width="60" height="3.4" fill="#cf2027"/>"##,
    );
    for i in 0..10 {
        let a = (-90.0 + i as f32 * 36.0f32).to_radians();
        s.push_str(&st(
            22.5 + 9.2 * a.cos(),
            25.0 + 9.2 * a.sin(),
            1.5,
            "#f7d116",
        ));
    }
    s
}

fn korea() -> String {
    let mut s = String::from(
        r##"<rect width="60" height="40" fill="#fff"/><g transform="translate(30 20) rotate(33.69)"><circle r="10" fill="#0047a0"/><path d="M-10 0A10 10 0 0 1 10 0A5 5 0 0 1 0 0A5 5 0 0 0 -10 0Z" fill="#cd2e3a"/></g>"##,
    );
    // trigrams: (angle of the outward diagonal, bars from inner to outer; true = solid)
    let tri = [
        (213.69, [true, true, true]),
        (326.31, [false, true, false]),
        (146.31, [true, false, true]),
        (33.69, [false, false, false]),
    ];
    for (a, bars) in tri {
        let r = (a as f32).to_radians();
        let (cx, cy) = (30.0 + 18.3 * r.cos(), 20.0 + 18.3 * r.sin());
        let _ = write!(
            s,
            r##"<g transform="translate({} {}) rotate({})" fill="#000">"##,
            f(cx),
            f(cy),
            a
        );
        for (i, solid) in bars.iter().enumerate() {
            let u = -2.5 + 2.5 * i as f32;
            if *solid {
                let _ = write!(
                    s,
                    r#"<rect x="{}" y="-5" width="1.7" height="10"/>"#,
                    f(u - 0.85)
                );
            } else {
                let _ = write!(
                    s,
                    r#"<rect x="{0}" y="-5" width="1.7" height="4.5"/><rect x="{0}" y=".5" width="1.7" height="4.5"/>"#,
                    f(u - 0.85)
                );
            }
        }
        s.push_str("</g>");
    }
    s
}

fn china() -> String {
    let mut s = String::from(r##"<rect width="60" height="40" fill="#de2910"/>"##);
    s.push_str(&st(10.0, 10.0, 6.0, "#ffde00"));
    for (x, y) in [(20.0, 4.0), (24.0, 8.0), (24.0, 14.0), (20.0, 18.0)] {
        let rot = (10.0f32 - y).atan2(10.0 - x).to_degrees();
        s.push_str(&st_rot(x, y, 2.0, rot, "#ffde00"));
    }
    s
}

fn india() -> String {
    let mut spokes = String::new();
    for i in 0..12 {
        let a = (i as f32 * 15.0).to_radians();
        let (dx, dy) = (4.9 * a.cos(), 4.9 * a.sin());
        let _ = write!(
            spokes,
            "M{} {}L{} {}",
            f(30.0 - dx),
            f(20.0 - dy),
            f(30.0 + dx),
            f(20.0 + dy)
        );
    }
    format!(
        r##"{}<circle cx="30" cy="20" r="5.3" fill="none" stroke="#000080" stroke-width=".9"/><path d="{spokes}" stroke="#000080" stroke-width=".4"/><circle cx="30" cy="20" r="1.1" fill="#000080"/>"##,
        h(&["#ff9933", "#fff", "#138808"])
    )
}

fn seven_star(cx: f32, cy: f32, r: f32) -> String {
    format!(
        r##"<path d="{}" fill="#fff"/>"##,
        poly(&star_pts(cx, cy, r, r * 0.45, 7, -90.0))
    )
}

fn australia() -> String {
    let mut s =
        String::from(r##"<rect width="60" height="40" fill="#012169"/><g transform="scale(.5)">"##);
    s.push_str(&union_jack("ajc"));
    s.push_str("</g>");
    s.push_str(&seven_star(15.0, 30.5, 4.8));
    for (x, y, r) in [
        (45.0, 34.0, 2.4),
        (37.6, 18.0, 2.2),
        (45.0, 7.0, 2.2),
        (51.6, 15.6, 2.2),
    ] {
        s.push_str(&seven_star(x, y, r));
    }
    s.push_str(&st(48.4, 21.6, 1.3, "#fff"));
    s
}

fn south_africa() -> String {
    r##"<rect width="60" height="40" fill="#001489"/><rect width="60" height="20" fill="#e03c31"/><path d="M0 -8.7L26.4 13.3H60V26.7H26.4L0 48.7V34.8L17.8 20L0 5.2Z" fill="#fff"/><path d="M0 -5.2L25.5 16H60V24H25.5L0 45.2V34.8L17.8 20L0 5.2Z" fill="#007749"/><path d="M0 5.2L17.8 20L0 34.8Z" fill="#ffb81c"/><path d="M0 8.7L13.6 20L0 31.3Z" fill="#000"/>"##.to_string()
}

fn greece() -> String {
    let mut s = String::from(r##"<rect width="60" height="40" fill="#0d5eaf"/>"##);
    let sh = 40.0 / 9.0;
    for i in (1..9).step_by(2) {
        let _ = write!(
            s,
            r##"<rect y="{}" width="60" height="{}" fill="#fff"/>"##,
            f(i as f32 * sh),
            f(sh)
        );
    }
    let side = 5.0 * sh;
    let _ = write!(
        s,
        r##"<rect width="{0}" height="{0}" fill="#0d5eaf"/><rect x="{1}" width="{2}" height="{0}" fill="#fff"/><rect y="{1}" width="{0}" height="{2}" fill="#fff"/>"##,
        f(side),
        f(2.0 * sh),
        f(sh)
    );
    s
}

fn israel() -> String {
    let tri = |a0: f32| {
        let p: Vec<(f32, f32)> = (0..3)
            .map(|i| {
                let a = (a0 + i as f32 * 120.0).to_radians();
                (30.0 + 7.2 * a.cos(), 20.0 + 7.2 * a.sin())
            })
            .collect();
        poly(&p)
    };
    format!(
        r##"<rect width="60" height="40" fill="#fff"/><rect y="4" width="60" height="6" fill="#0038b8"/><rect y="30" width="60" height="6" fill="#0038b8"/><path d="{}{}" fill="none" stroke="#0038b8" stroke-width="1.5"/>"##,
        tri(-90.0),
        tri(90.0)
    )
}

fn philippines() -> String {
    format!(
        r##"<rect width="60" height="40" fill="#ce1126"/><rect width="60" height="20" fill="#0038a8"/><path d="M0 0L34.6 20L0 40Z" fill="#fff"/><path d="{}" fill="#fcd116"/><circle cx="11.5" cy="20" r="3.4" fill="#fcd116"/>{}{}{}"##,
        star(11.5, 20.0, 7.0, 2.6, 8, -90.0),
        st(3.6, 4.8, 1.7, "#fcd116"),
        st(3.6, 35.2, 1.7, "#fcd116"),
        st(29.6, 20.0, 1.7, "#fcd116")
    )
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn every_country_has_a_valid_full_bleed_flag() {
        for c in crate::COUNTRIES {
            let s = super::svg(c).unwrap_or_else(|| panic!("no flag for {c}"));
            check(c, &s, 6_000);
            let pm = render(&s, 60, 40);
            assert!(
                pm.pixels().iter().all(|p| p.alpha() == 255),
                "flag {c} is not full bleed"
            );
        }
    }

    #[test]
    fn unknown_codes_have_no_flag() {
        for c in ["", "XX", "br", "BRA", "EU"] {
            assert!(super::svg(c).is_none(), "{c:?} should have no flag");
        }
    }
}
