//! Avatar frames, viewBox 200×200: a jewelry ring around the avatar portrait.
//!
//! The ring body sits between radius 79 and 96 around (100, 100); ornaments may reach the
//! edge. Nothing is drawn inside radius 77, so the inner disc of radius 76 stays fully
//! transparent (the avatar is drawn below the frame).
//!
//! 0 Walnut (polished wood, brass fillets and pins), 1 Bronze, 2 Silver (twisted cable),
//! 3 Gold (beads, guilloche wave, rosettes), 4 Emerald (gold, green enamel cartouches), 5 Ruby
//! (gold, red cabochons), 6 Sapphire (silver, faceted blue stones), 7 Pearl (silver, a row of
//! pearls), 8 Laurel (gold laurel wreath), 9 Settebello (gold guilloche with four suit
//! medallions: coin, cup, sword, club).
use crate::kit::{f, poly};
use crate::leagues::{
    GOLD, Metal, SILVER, bead_grad, beads, bow, chalice, club, fold_grads, laurel, leaf_def, lin,
    metal_grad, mix, pt, rad, ring, rosette, sword,
};
use crate::palette::*;

const C: f32 = 100.0;

const BRONZE: Metal = Metal {
    hi: "#e4c690",
    mid: "#9e7442",
    lo: "#4e3419",
    line: "#33220e",
    deep: "#21160a",
};

/// Annulus between radii `ri` and `ro` (use with fill-rule evenodd).
fn annulus(ri: f32, ro: f32) -> String {
    format!(
        "M{} {}A{ro} {ro} 0 1 0 {} {}A{ro} {ro} 0 1 0 {} {}ZM{} {}A{ri} {ri} 0 1 1 {} {}A{ri} {ri} 0 1 1 {} {}Z",
        f(C - ro),
        f(C),
        f(C + ro),
        f(C),
        f(C - ro),
        f(C),
        f(C - ri),
        f(C),
        f(C + ri),
        f(C),
        f(C - ri),
        f(C),
        ro = f(ro),
        ri = f(ri)
    )
}

/// Soft shadow just outside the ring, a little lower (lifts it off the table).
fn shadow(d: &mut String, b: &mut String, ro: f32) {
    let outer = (ro + 5.0).min(100.0);
    d.push_str(&format!(
        r##"<radialGradient id="sh" gradientUnits="userSpaceOnUse" cx="100" cy="101.5" r="{}"><stop offset="{}" stop-color="#000" stop-opacity=".5"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>"##,
        f(outer),
        f((ro - 2.0) / outer)
    ));
    b.push_str(&format!(
        r#"<path fill-rule="evenodd" d="{}" fill="url(#sh)"/>"#,
        annulus(ro - 3.0, outer)
    ));
}

/// A metal band between `ri` and `ro`: diagonal sheen, convex shading across the band, dark
/// edges and a bright bevel just inside each edge.
fn band(d: &mut String, b: &mut String, id: &str, m: &Metal, ri: f32, ro: f32) {
    d.push_str(&metal_grad(id, m));
    let mid = (ri + ro) / 2.0;
    d.push_str(&format!(
        r##"<radialGradient id="{id}c" gradientUnits="userSpaceOnUse" cx="100" cy="100" r="{}"><stop offset="{}" stop-color="#000" stop-opacity=".38"/><stop offset="{}" stop-color="#000" stop-opacity="0"/><stop offset="{}" stop-color="#fff" stop-opacity=".12"/><stop offset="1" stop-color="#000" stop-opacity=".42"/></radialGradient>"##,
        f(ro),
        f(ri / ro),
        f((ri + (mid - ri) * 0.7) / ro),
        f(mid / ro)
    ));
    let a = annulus(ri, ro);
    b.push_str(&format!(r#"<path fill-rule="evenodd" d="{a}" fill="url(#{id})"/><path fill-rule="evenodd" d="{a}" fill="url(#{id}c)"/>"#));
    ring(b, C, C, ro - 0.5, m.line, 1.0, 1.0);
    ring(b, C, C, ri + 0.5, m.line, 1.0, 1.0);
    ring(b, C, C, ro - 1.6, m.hi, 0.7, 0.55);
    ring(b, C, C, ri + 1.6, m.hi, 0.7, 0.45);
}

/// Wave guilloche: `k` interlaced sine lines around radius `r`.
#[allow(clippy::too_many_arguments)]
fn guilloche(
    b: &mut String,
    r: f32,
    amp: f32,
    periods: usize,
    k: usize,
    stroke: &str,
    w: f32,
    op: f32,
) {
    let n = periods * 6;
    let mut p = String::new();
    for j in 0..k {
        let ph = j as f32 * std::f32::consts::TAU / k as f32;
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let a = i as f32 / n as f32 * 360.0;
            let rr = r + amp * (a.to_radians() * periods as f32 + ph).sin();
            pts.push(pt(C, C, rr, a));
        }
        p.push_str(&poly(&pts));
    }
    b.push_str(&format!(
        r#"<path d="{p}" fill="none" stroke="{stroke}" stroke-width="{}" stroke-linejoin="round" opacity="{}"/>"#,
        f(w),
        f(op)
    ));
}

fn walnut(d: &mut String, b: &mut String) {
    shadow(d, b, 97.0);
    let m = GOLD;
    // brass fillets
    d.push_str(&metal_grad("br", &m));
    b.push_str(&format!(
        r#"<path fill-rule="evenodd" d="{}" fill="url(#br)" stroke="{}" stroke-width=".8"/>"#,
        annulus(77.8, 97.0),
        m.line
    ));
    // wood
    d.push_str(&lin(
        "wd",
        0.15,
        0.0,
        0.85,
        1.0,
        &[
            (0.0, "#8a5a3a"),
            (0.4, WALNUT_HI),
            (0.75, WALNUT),
            (1.0, "#2a170e"),
        ],
    ));
    d.push_str(&format!(
        r#"<clipPath id="wc"><path fill-rule="evenodd" clip-rule="evenodd" d="{}"/></clipPath>"#,
        annulus(80.6, 95.0)
    ));
    b.push_str(&format!(
        r#"<path fill-rule="evenodd" d="{}" fill="url(#wd)" stroke="{}" stroke-width=".8"/>"#,
        annulus(80.6, 95.0),
        "#24140b"
    ));
    // grain: slightly eccentric ellipses so the lines drift closer and apart like real wood
    b.push_str(r#"<g clip-path="url(#wc)" fill="none">"#);
    let grain = [
        (81.8, 0.6, -0.4, 1.006, "#24130a", 0.9, 0.55),
        (83.0, -0.5, 0.3, 0.996, "#9a6a48", 0.6, 0.35),
        (84.1, 0.9, 0.6, 1.01, "#24130a", 1.2, 0.5),
        (85.6, -0.8, -0.6, 0.99, "#24130a", 0.7, 0.45),
        (86.8, 0.4, 1.0, 1.008, "#a87452", 0.7, 0.3),
        (88.0, -0.3, -1.0, 0.995, "#24130a", 1.4, 0.45),
        (89.4, 1.1, 0.2, 1.004, "#24130a", 0.6, 0.5),
        (90.7, -1.0, 0.7, 0.992, "#9a6a48", 0.8, 0.3),
        (91.9, 0.5, -0.8, 1.01, "#24130a", 1.0, 0.5),
        (93.3, -0.6, 0.5, 0.997, "#24130a", 0.7, 0.4),
    ];
    for (r, dx, dy, sq, col, w, op) in grain {
        b.push_str(&format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" stroke="{col}" stroke-width="{}" opacity="{}"/>"#,
            f(C + dx),
            f(C + dy),
            f(r),
            f(r * sq),
            f(w),
            f(op)
        ));
    }
    // a soft polish along the lit upper left
    let (x0, y0) = pt(C, C, 87.8, 160.0);
    let (x1, y1) = pt(C, C, 87.8, 290.0);
    b.push_str(&format!(
        r##"<path d="M{} {}A87.8 87.8 0 0 1 {} {}" fill="none" stroke="#f3d9b8" stroke-width="5" stroke-linecap="round" opacity=".14"/></g>"##,
        f(x0),
        f(y0),
        f(x1),
        f(y1)
    ));
    ring(b, C, C, 95.9, m.hi, 0.6, 0.6);
    ring(b, C, C, 79.2, m.hi, 0.6, 0.5);
    // brass pins
    d.push_str(&bead_grad("pn", &m));
    b.push_str(&format!(r#"<g stroke="{}" stroke-width=".6">"#, m.line));
    beads(b, C, C, 87.8, 8, 2.5, "url(#pn)", 22.5);
    b.push_str("</g>");
}

fn bronze(d: &mut String, b: &mut String) {
    let m = BRONZE;
    shadow(d, b, 95.0);
    band(d, b, "bz", &m, 78.0, 95.0);
    // engraved double line along the middle
    ring(b, C, C, 87.0, m.line, 1.1, 0.75);
    ring(b, C, C, 88.2, m.hi, 0.8, 0.6);
    // four small lozenges at the cardinal points
    d.push_str(&bead_grad("bb", &m));
    for a in [0.0f32, 90.0, 180.0, 270.0] {
        let p = [
            pt(C, C, 82.5, a),
            pt(C, C, 87.6, a - 3.6),
            pt(C, C, 92.5, a),
            pt(C, C, 87.6, a + 3.6),
        ];
        b.push_str(&format!(
            r#"<path d="{}" fill="url(#bb)" stroke="{}" stroke-width=".8"/>"#,
            poly(&p),
            m.line
        ));
    }
}

fn silver(d: &mut String, b: &mut String) {
    let m = SILVER;
    shadow(d, b, 95.0);
    band(d, b, "sv", &m, 78.0, 95.0);
    // twisted cable along the middle
    let (mut dark, mut lit) = (String::new(), String::new());
    let n = 60;
    for i in 0..n {
        let a = i as f32 * 360.0 / n as f32;
        let (x0, y0) = pt(C, C, 83.6, a - 2.6);
        let (x1, y1) = pt(C, C, 91.4, a + 2.6);
        dark.push_str(&format!(
            "M{} {}L{} {}",
            f(x0 + 0.5),
            f(y0 + 0.6),
            f(x1 + 0.5),
            f(y1 + 0.6)
        ));
        lit.push_str(&format!("M{} {}L{} {}", f(x0), f(y0), f(x1), f(y1)));
    }
    ring(b, C, C, 87.5, m.lo, 8.6, 0.55);
    b.push_str(&format!(
        r#"<path d="{dark}" stroke="{}" stroke-width="3.4" stroke-linecap="round"/><path d="{lit}" stroke="url(#svh)" stroke-width="2.6" stroke-linecap="round"/><path d="{lit}" stroke="{}" stroke-width=".8" stroke-linecap="round" opacity=".7"/>"#,
        m.line, m.hi
    ));
    d.push_str(&format!(
        r#"<linearGradient id="svh" gradientUnits="userSpaceOnUse" x1="30" y1="20" x2="170" y2="180"><stop offset="0" stop-color="{}"/><stop offset=".55" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
        m.hi, m.mid, m.lo
    ));
}

fn gold(d: &mut String, b: &mut String) {
    let m = GOLD;
    shadow(d, b, 96.0);
    band(d, b, "gd", &m, 78.0, 96.0);
    d.push_str(&bead_grad("gb", &m));
    beads(b, C, C, 81.4, 64, 1.45, "url(#gb)", 0.0);
    beads(b, C, C, 92.6, 76, 1.55, "url(#gb)", 0.0);
    guilloche(b, 87.0, 2.2, 24, 2, m.line, 0.7, 0.75);
    // four rosettes
    d.push_str(&fold_grads("gp", &m));
    for a in [0.0f32, 90.0, 180.0, 270.0] {
        let (x, y) = pt(C, C, 87.0, a);
        b.push_str(&format!(
            r#"<circle cx="{}" cy="{}" r="5.8" fill="url(#gd)" stroke="{}" stroke-width=".8"/><g transform="translate({} {})">{}<circle r="1.6" fill="url(#gb)"/></g>"#,
            f(x),
            f(y),
            m.line,
            f(x),
            f(y),
            rosette(5.0, 3.2, "url(#gp)", "url(#gpr)", m.line, 0.35)
        ));
    }
}

fn emerald(d: &mut String, b: &mut String) {
    let m = GOLD;
    shadow(d, b, 96.0);
    band(d, b, "gd", &m, 78.0, 96.0);
    d.push_str(&bead_grad("gb", &m));
    d.push_str(&format!(
        r#"<linearGradient id="em" gradientUnits="userSpaceOnUse" x1="25" y1="15" x2="175" y2="185"><stop offset="0" stop-color="{}"/><stop offset=".5" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
        "#4fae86",
        "#1f7352",
        "#0f3a2a"
    ));
    // twelve enamel cartouches in a channel
    let (ri, ro) = (81.6, 92.2);
    let mut p = String::new();
    let mut gloss = String::new();
    for i in 0..12 {
        let a0 = i as f32 * 30.0 + 4.0;
        let a1 = a0 + 22.0;
        let (p0, p1, p2, p3) = (
            pt(C, C, ro, a0),
            pt(C, C, ro, a1),
            pt(C, C, ri, a1),
            pt(C, C, ri, a0),
        );
        p.push_str(&format!(
            "M{} {}A{ro} {ro} 0 0 1 {} {}Q{} {} {} {}A{ri} {ri} 0 0 0 {} {}Q{} {} {} {}Z",
            f(p0.0),
            f(p0.1),
            f(p1.0),
            f(p1.1),
            f(pt(C, C, (ri + ro) / 2.0, a1 + 2.2).0),
            f(pt(C, C, (ri + ro) / 2.0, a1 + 2.2).1),
            f(p2.0),
            f(p2.1),
            f(p3.0),
            f(p3.1),
            f(pt(C, C, (ri + ro) / 2.0, a0 - 2.2).0),
            f(pt(C, C, (ri + ro) / 2.0, a0 - 2.2).1),
            f(p0.0),
            f(p0.1),
            ro = f(ro),
            ri = f(ri)
        ));
        let (g0, g1) = (pt(C, C, ro - 2.0, a0 + 3.0), pt(C, C, ro - 2.0, a1 - 3.0));
        gloss.push_str(&format!(
            "M{} {}A{} {} 0 0 1 {} {}",
            f(g0.0),
            f(g0.1),
            f(ro - 2.0),
            f(ro - 2.0),
            f(g1.0),
            f(g1.1)
        ));
    }
    b.push_str(&format!(
        r#"<path d="{p}" fill="url(#em)" stroke="{}" stroke-width="1"/><path d="{p}" fill="none" stroke="{}" stroke-width=".6" transform="translate(.5 .6)" opacity=".5"/><path d="{gloss}" fill="none" stroke="{}" stroke-width=".9" stroke-linecap="round" opacity=".35"/>"#,
        m.line,
        m.line,
        mix(EMERALD, "#ffffff", 0.7)
    ));
    // gold studs between the cartouches
    b.push_str(&format!(r#"<g stroke="{}" stroke-width=".5">"#, m.line));
    beads(b, C, C, 86.9, 12, 2.2, "url(#gb)", 0.0);
    b.push_str("</g>");
}

fn ruby(d: &mut String, b: &mut String) {
    let m = GOLD;
    shadow(d, b, 96.0);
    band(d, b, "gd", &m, 78.0, 96.0);
    d.push_str(&bead_grad("gb", &m));
    d.push_str(&rad(
        "rb",
        0.4,
        0.36,
        0.72,
        &[
            (0.0, "#f0707a"),
            (0.3, "#c11d33"),
            (0.75, "#7a0a1a"),
            (1.0, "#3e040c"),
        ],
    ));
    // small beads between the stones
    for i in 0..8 {
        for k in [-1.0f32, 0.0, 1.0] {
            let (x, y) = pt(C, C, 87.0, i as f32 * 45.0 + 22.5 + k * 7.0);
            b.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="{}" fill="url(#gb)"/>"#,
                f(x),
                f(y),
                if k == 0.0 { "1.9" } else { "1.3" }
            ));
        }
    }
    for i in 0..8 {
        let (x, y) = pt(C, C, 87.0, i as f32 * 45.0);
        b.push_str(&format!(
            r##"<circle cx="{x}" cy="{y}" r="7.2" fill="url(#gd)" stroke="{l}" stroke-width=".8"/><circle cx="{x}" cy="{y}" r="5.6" fill="url(#rb)" stroke="{l}" stroke-width=".7"/><path d="M{} {}A3.6 3.6 0 0 1 {} {}" fill="none" stroke="#ffe6e6" stroke-width=".9" stroke-linecap="round" opacity=".75"/>"##,
            f(x - 3.4),
            f(y - 0.6),
            f(x - 0.6),
            f(y - 3.4),
            x = f(x),
            y = f(y),
            l = m.line
        ));
    }
}

fn sapphire(d: &mut String, b: &mut String) {
    let m = SILVER;
    shadow(d, b, 96.0);
    band(d, b, "sv", &m, 78.0, 96.0);
    d.push_str(&bead_grad("sb", &m));
    // a row of fine beads under the stones
    ring(b, C, C, 87.0, m.line, 4.4, 0.25);
    beads(b, C, C, 87.0, 70, 1.5, "url(#sb)", 0.0);
    let facets = [
        "#7ea4f0", "#2c5ab6", "#5580d8", "#22489e", "#3a68c6", "#1c3f8e", "#4874d0", "#24499c",
    ];
    for i in 0..6 {
        let (x, y) = pt(C, C, 87.0, i as f32 * 60.0 - 90.0);
        // prongs
        for k in 0..4 {
            let (px, py) = pt(x, y, 7.6, 45.0 + k as f32 * 90.0);
            b.push_str(&format!(r#"<circle cx="{}" cy="{}" r="1.5" fill="url(#sb)" stroke="{}" stroke-width=".4"/>"#, f(px), f(py), m.line));
        }
        b.push_str(&format!(
            r##"<circle cx="{}" cy="{}" r="7.5" fill="#0e2050" stroke="{}" stroke-width=".8"/>"##,
            f(x),
            f(y),
            m.line
        ));
        // brilliant cut seen from above: eight kite facets around an octagonal table
        for (k, col) in facets.iter().enumerate() {
            let a0 = k as f32 * 45.0 - 112.5;
            let p = [
                pt(x, y, 6.9, a0),
                pt(x, y, 6.9, a0 + 45.0),
                pt(x, y, 3.5, a0 + 45.0),
                pt(x, y, 3.5, a0),
            ];
            b.push_str(&format!(r#"<path d="{}" fill="{col}"/>"#, poly(&p)));
        }
        let table: Vec<(f32, f32)> = (0..8)
            .map(|k| pt(x, y, 3.5, k as f32 * 45.0 - 112.5))
            .collect();
        b.push_str(&format!(
            r##"<path d="{}" fill="#3563c4" stroke="#c9dcff" stroke-width=".35" stroke-opacity=".6"/>"##,
            poly(&table)
        ));
    }
}

fn pearl(d: &mut String, b: &mut String) {
    let m = SILVER;
    shadow(d, b, 96.0);
    band(d, b, "sv", &m, 78.0, 96.0);
    ring(b, C, C, 87.0, m.lo, 10.6, 0.9);
    ring(b, C, C, 87.0, m.line, 10.6, 0.4);
    d.push_str(&rad(
        "pl",
        0.36,
        0.3,
        0.75,
        &[
            (0.0, "#ffffff"),
            (0.3, "#f6f1e8"),
            (0.7, "#ddd3c6"),
            (1.0, "#9e958c"),
        ],
    ));
    let n = 54;
    b.push_str(r##"<g fill="url(#pl)" stroke="#6e675f" stroke-width=".4">"##);
    for i in 0..n {
        let (x, y) = pt(C, C, 87.0, i as f32 * 360.0 / n as f32);
        b.push_str(&format!(r#"<circle cx="{}" cy="{}" r="4.6"/>"#, f(x), f(y)));
    }
    b.push_str("</g>");
    // faint rosy and bluish orient
    b.push_str(r##"<g fill="none" stroke-width=".7" opacity=".35">"##);
    for i in 0..n {
        let (x, y) = pt(C, C, 87.0, i as f32 * 360.0 / n as f32);
        b.push_str(&format!(
            r##"<path d="M{} {}A3.6 3.6 0 0 0 {} {}" stroke="#d8a8b8"/>"##,
            f(x - 3.4),
            f(y + 1.2),
            f(x + 1.2),
            f(y + 3.4)
        ));
    }
    b.push_str("</g>");
}

fn laurel_ring(d: &mut String, b: &mut String) {
    let m = GOLD;
    shadow(d, b, 95.0);
    d.push_str(&metal_grad("gd", &m));
    d.push_str(&bead_grad("gb", &m));
    d.push_str(&leaf_def("lf", &m));
    // the band the branches are bound to
    b.push_str(&format!(
        r#"<path fill-rule="evenodd" d="{}" fill="url(#gd)" stroke="{}" stroke-width=".8"/>"#,
        annulus(84.6, 91.0),
        m.line
    ));
    laurel(b, C, C, 88.4, 97.0, 266.0, 17, 0.7, "lf", "url(#gb)", &m);
    laurel(b, C, C, 88.4, 83.0, -86.0, 17, 0.7, "lf", "url(#gb)", &m);
    // a small gem where the tips meet, a bow where the stems cross
    b.push_str(&format!(
        r#"<circle cx="100" cy="11.6" r="3.6" fill="url(#gd)" stroke="{}" stroke-width=".7"/><circle cx="100" cy="11.6" r="2" fill="{}"/>"#,
        m.line,
        mix(EMERALD, "#3a9a74", 0.4)
    ));
    bow(b, C, 186.5, 0.78, &mix(BURGUNDY, "#ffffff", 0.12), &m);
}

fn settebello(d: &mut String, b: &mut String) {
    let m = GOLD;
    shadow(d, b, 96.0);
    band(d, b, "gd", &m, 78.0, 96.0);
    d.push_str(&bead_grad("gb", &m));
    guilloche(b, 87.0, 3.4, 28, 3, m.lo, 0.55, 0.8);
    beads(b, C, C, 80.8, 72, 1.0, "url(#gb)", 0.0);
    beads(b, C, C, 93.5, 84, 1.05, "url(#gb)", 0.0);
    d.push_str(&fold_grads("gp", &m));
    d.push_str(&lin(
        "sf",
        0.15,
        0.0,
        0.85,
        1.0,
        &[(0.0, m.hi), (0.6, m.mid), (1.0, m.lo)],
    ));
    d.push_str(&rad(
        "me",
        0.4,
        0.35,
        0.75,
        &[
            (0.0, &mix(EMERALD, "#ffffff", 0.25)),
            (0.65, EMERALD),
            (1.0, &mix(EMERALD, "#000000", 0.45)),
        ],
    ));
    let (cup, _) = chalice(&m);
    let (swd, _) = sword(&m);
    let (clb, _) = club(&m);
    let suits = [
        (270.0f32, String::new()),
        (
            0.0,
            format!(r#"<g transform="scale(.105) translate(0 -1)">{cup}</g>"#),
        ),
        (
            90.0,
            format!(r#"<g transform="rotate(35) scale(.088) translate(0 -4)">{swd}</g>"#),
        ),
        (
            180.0,
            format!(r#"<g transform="rotate(35) scale(.095)">{clb}</g>"#),
        ),
    ];
    for (a, sym) in suits {
        let (x, y) = pt(C, C, 87.6, a);
        b.push_str(&format!(
            r##"<circle cx="{x}" cy="{y}" r="11.8" fill="#000" opacity=".3" transform="translate(.4 .8)"/><circle cx="{x}" cy="{y}" r="11.2" fill="url(#gd)" stroke="{l}" stroke-width=".8"/><circle cx="{x}" cy="{y}" r="10" fill="none" stroke="{h}" stroke-width=".5" opacity=".7"/><circle cx="{x}" cy="{y}" r="8.5" fill="url(#me)" stroke="{l}" stroke-width=".8"/>"##,
            x = f(x),
            y = f(y),
            l = m.line,
            h = m.hi
        ));
        let inner = if sym.is_empty() {
            // the oro: a small coin with its rosette
            format!(
                r#"<circle r="6.2" fill="url(#sf)" stroke="{}" stroke-width=".5"/><circle r="4.9" fill="none" stroke="{}" stroke-width=".4"/>{}<circle r="1.1" fill="url(#gb)"/>"#,
                m.line,
                m.line,
                rosette(4.4, 2.8, "url(#gp)", "url(#gpr)", m.line, 0.25)
            )
        } else {
            format!(
                r##"<g fill="#000" opacity=".35" transform="translate(.4 .6)">{sym}</g><g fill="url(#sf)" stroke="{}" stroke-width="5">{sym}</g>"##,
                m.line
            )
        };
        b.push_str(&format!(
            r#"<g transform="translate({} {})">{inner}</g>"#,
            f(x),
            f(y)
        ));
    }
}

pub fn svg(id: u16) -> String {
    let mut d = String::new();
    let mut b = String::new();
    match id % 10 {
        0 => walnut(&mut d, &mut b),
        1 => bronze(&mut d, &mut b),
        2 => silver(&mut d, &mut b),
        3 => gold(&mut d, &mut b),
        4 => emerald(&mut d, &mut b),
        5 => ruby(&mut d, &mut b),
        6 => sapphire(&mut d, &mut b),
        7 => pearl(&mut d, &mut b),
        8 => laurel_ring(&mut d, &mut b),
        _ => settebello(&mut d, &mut b),
    }
    crate::doc(200, 200, &format!("<defs>{d}</defs>{b}"))
}

#[cfg(test)]
mod tests {
    use crate::testkit::{check, render};

    #[test]
    fn every_frame_is_a_ring_with_a_clear_center() {
        for id in 0..crate::FRAME_COUNT {
            let s = super::svg(id);
            check(&format!("frame {id}"), &s, 30_000);
            let pm = render(&s, 200, 200);
            for y in 0..200u32 {
                for x in 0..200u32 {
                    let (dx, dy) = (x as f32 + 0.5 - 100.0, y as f32 + 0.5 - 100.0);
                    if dx * dx + dy * dy < 74.0 * 74.0 {
                        assert_eq!(
                            pm.pixel(x, y).unwrap().alpha(),
                            0,
                            "frame {id} paints the avatar at ({x}, {y})"
                        );
                    }
                }
            }
            // the ring itself is opaque all around
            for a in 0..16 {
                let t = (a as f32 * 22.5 + 11.0).to_radians();
                let (x, y) = (100.0 + 88.0 * t.cos(), 100.0 + 88.0 * t.sin());
                assert_eq!(
                    pm.pixel(x as u32, y as u32).unwrap().alpha(),
                    255,
                    "frame {id} ring at {a}"
                );
            }
        }
    }
}
