//! Generates the Microsoft Store listing images: the Store logos (9:16 poster art, 1:1 box
//! art), the 16:9 super hero art and the app tile icons. See docs/STORE_LISTING.md.
//!
//! Usage: cargo run -p escova-art --example store_listing --release
//!
//! Writes `docs/store/*.png`, relative to the workspace root. Every picture is the game's own
//! material: its red baize, the real Neapolitan card faces of `assets/cards` printed with
//! corner indices as the game prints them, the gold coin and the wordmark. The hero art has no
//! title, as Partner Center asks. The output is deterministic.

use resvg::tiny_skia::{
    self, FillRule, FilterQuality, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};
use resvg::usvg;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Card faces as `assets/cards` stores them.
const FACE_W: f32 = 640.0;
const FACE_H: f32 = 1000.0;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

/// usvg options with every font of `assets/fonts` (and no system fonts).
fn options(root: &Path) -> usvg::Options<'static> {
    let mut db = usvg::fontdb::Database::new();
    let mut fonts: Vec<PathBuf> = std::fs::read_dir(root.join("assets/fonts"))
        .expect("assets/fonts")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ttf"))
        .collect();
    fonts.sort();
    for f in fonts {
        db.load_font_data(std::fs::read(&f).expect("font"));
    }
    usvg::Options {
        fontdb: Arc::new(db),
        ..Default::default()
    }
}

/// Draws SVG `body` (in canvas units) over `pm`.
fn layer(pm: &mut Pixmap, body: &str, opt: &usvg::Options) {
    let doc = escova_art::doc(pm.width(), pm.height(), body);
    let tree = usvg::Tree::from_str(&doc, opt).unwrap_or_else(|e| panic!("invalid svg: {e}"));
    resvg::render(&tree, Transform::identity(), &mut pm.as_mut());
}

/// The inside of a complete SVG document, to nest it in another.
fn inner(svg: &str) -> &str {
    svg.split_once('>')
        .map(|x| x.1)
        .unwrap_or("")
        .trim_end()
        .trim_end_matches("</svg>")
}

/// A face printed the way the game prints it: the picture a little smaller on white card and
/// the value in the top-left and bottom-right corners.
fn face(root: &Path, file: &str, value: u8, opt: &usvg::Options) -> Pixmap {
    let path = root.join("assets/cards").join(format!("{file}.jpg"));
    let img = image::open(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .to_rgba8();
    let (w, h) = img.dimensions();
    let art = Pixmap::from_vec(
        img.into_raw(),
        tiny_skia::IntSize::from_wh(w, h).expect("size"),
    )
    .expect("pixmap");
    let mut pm = Pixmap::new(FACE_W as u32, FACE_H as u32).expect("face");
    pm.fill(tiny_skia::Color::WHITE);
    let k = 0.9;
    let t = Transform::from_translate(FACE_W * (1.0 - k) * 0.5, FACE_H * (1.0 - k) * 0.5)
        .pre_scale(k * FACE_W / w as f32, k * FACE_H / h as f32);
    pm.draw_pixmap(
        0,
        0,
        art.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        },
        t,
        None,
    );
    let size = FACE_H * 0.099;
    let (x, y) = (FACE_W * 0.092, FACE_H * 0.072 + size * 0.36);
    let ink = |rot: &str| {
        format!(
            r##"<text transform="{rot}translate({x} {y}) scale(0.86 1)" font-family="'Source Sans 3'" font-weight="700" font-size="{size}" text-anchor="middle" fill="#1d1916" fill-opacity="0.94">{value}</text>"##
        )
    };
    layer(
        &mut pm,
        &(ink("") + &ink(&format!("rotate(180 {} {}) ", FACE_W * 0.5, FACE_H * 0.5))),
        opt,
    );
    pm
}

/// A card laid on the canvas: its face, centre, height and turn (degrees).
struct Card {
    face: Pixmap,
    x: f32,
    y: f32,
    h: f32,
    deg: f32,
}

impl Card {
    /// From face units to the canvas.
    fn transform(&self) -> Transform {
        let s = self.h / FACE_H;
        Transform::from_translate(self.x, self.y)
            .pre_rotate(self.deg)
            .pre_scale(s, s)
            .pre_translate(-FACE_W * 0.5, -FACE_H * 0.5)
    }

    fn outline() -> tiny_skia::Path {
        let r = FACE_W * 0.075;
        let mut pb = PathBuilder::new();
        let (w, h) = (FACE_W, FACE_H);
        pb.move_to(r, 0.0);
        pb.line_to(w - r, 0.0);
        pb.quad_to(w, 0.0, w, r);
        pb.line_to(w, h - r);
        pb.quad_to(w, h, w - r, h);
        pb.line_to(r, h);
        pb.quad_to(0.0, h, 0.0, h - r);
        pb.line_to(0.0, r);
        pb.quad_to(0.0, 0.0, r, 0.0);
        pb.close();
        pb.finish().expect("outline")
    }

    /// Its soft shadow on the baize, then the card with rounded corners and a fine edge.
    fn draw(&self, pm: &mut Pixmap, opt: &usvg::Options) {
        let (w, h) = (self.h * FACE_W / FACE_H, self.h);
        let drop = h * 0.035;
        layer(
            pm,
            &format!(
                r##"<defs><filter id="sh" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="{b}"/></filter></defs><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" transform="rotate({d} {cx} {cy})" fill="#020a06" fill-opacity=".55" filter="url(#sh)"/>"##,
                b = h * 0.03,
                x = self.x - w * 0.5 + drop * 0.3,
                y = self.y - h * 0.5 + drop,
                r = w * 0.075,
                d = self.deg,
                cx = self.x + drop * 0.3,
                cy = self.y + drop,
            ),
            opt,
        );
        let t = self.transform();
        let outline = Self::outline();
        let mut mask = Mask::new(pm.width(), pm.height()).expect("mask");
        mask.fill_path(&outline, FillRule::Winding, true, t);
        pm.draw_pixmap(
            0,
            0,
            self.face.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..Default::default()
            },
            t,
            Some(&mask),
        );
        let mut edge = Paint::default();
        edge.set_color_rgba8(60, 40, 30, 70);
        edge.anti_alias = true;
        pm.stroke_path(
            &outline,
            &edge,
            &Stroke {
                width: 3.0,
                ..Default::default()
            },
            t,
            None,
        );
    }
}

/// Cards fanned about a pivot below them: `files` from left to right, each with its value.
/// The middle card is laid last, over its neighbours.
fn fan(
    root: &Path,
    opt: &usvg::Options,
    files: &[(&str, u8)],
    cx: f32,
    cy: f32,
    h: f32,
    step: f32,
) -> Vec<Card> {
    let n = files.len();
    let radius = h * 1.9;
    let mid = (n as f32 - 1.0) * 0.5;
    let mut cards: Vec<(f32, Card)> = files
        .iter()
        .enumerate()
        .map(|(i, &(file, value))| {
            let a = (i as f32 - mid) * step;
            let r = a.to_radians();
            let (x, y) = (cx + radius * r.sin(), cy + radius * (1.0 - r.cos()));
            (
                (i as f32 - mid).abs(),
                Card {
                    face: face(root, file, value, opt),
                    x,
                    y,
                    h,
                    deg: a,
                },
            )
        })
        .collect();
    // from the outside in, so the middle card ends on top
    cards.sort_by(|a, b| b.0.total_cmp(&a.0));
    cards.into_iter().map(|c| c.1).collect()
}

/// The red baize of the game's tables, lit from above, with its faint lattice and a darker
/// edge.
fn baize(w: f32, h: f32, light: (f32, f32)) -> String {
    format!(
        r##"<defs><radialGradient id="felt" gradientUnits="userSpaceOnUse" cx="{lx}" cy="{ly}" r="{r}"><stop offset="0" stop-color="#2f7d58"/><stop offset=".45" stop-color="#1d5a3f"/><stop offset="1" stop-color="#0b2a1d"/></radialGradient><pattern id="lat" width="{p}" height="{p}" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0H{p}M0 0V{p}" stroke="#ffffff" stroke-opacity=".045" stroke-width="{lw}"/></pattern><radialGradient id="vig" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="{vr}"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#020d08" stop-opacity=".55"/></radialGradient></defs><rect width="{w}" height="{h}" fill="url(#felt)"/><rect width="{w}" height="{h}" fill="url(#lat)"/><rect width="{w}" height="{h}" fill="url(#vig)"/>"##,
        lx = light.0,
        ly = light.1,
        r = w.max(h) * 0.85,
        p = w.min(h) * 0.055,
        lw = (w.min(h) * 0.0018).max(1.0),
        cx = w * 0.5,
        cy = h * 0.5,
        vr = (w * w + h * h).sqrt() * 0.56,
    )
}

/// A brass frame inset from the edges, like the rim of the game's table.
fn frame(w: f32, h: f32) -> String {
    let m = w.min(h) * 0.035;
    let r = w.min(h) * 0.05;
    let sw = w.min(h) * 0.004;
    format!(
        r##"<rect x="{m}" y="{m}" width="{iw}" height="{ih}" rx="{r}" fill="none" stroke="#e3c07a" stroke-opacity=".75" stroke-width="{sw}"/><rect x="{m2}" y="{m2}" width="{iw2}" height="{ih2}" rx="{r2}" fill="none" stroke="#e3c07a" stroke-opacity=".35" stroke-width="{sw2}"/>"##,
        iw = w - m * 2.0,
        ih = h - m * 2.0,
        m2 = m * 1.45,
        iw2 = w - m * 2.9,
        ih2 = h - m * 2.9,
        r2 = r * 0.8,
        sw2 = sw * 0.6,
    )
}

/// Warm light falling on the cards from above.
fn glow(x: f32, y: f32, r: f32) -> String {
    format!(
        r##"<defs><radialGradient id="gl" gradientUnits="userSpaceOnUse" cx="{x}" cy="{y}" r="{r}"><stop offset="0" stop-color="#ffd98a" stop-opacity=".32"/><stop offset=".5" stop-color="#ffb04a" stop-opacity=".1"/><stop offset="1" stop-color="#ff9a3a" stop-opacity="0"/></radialGradient></defs><circle cx="{x}" cy="{y}" r="{r}" fill="url(#gl)"/>"##
    )
}

/// Gold coins resting on the baize, with their shadows: (x, y, size, turn).
fn coins(list: &[(f32, f32, f32, f32)]) -> String {
    let coin = escova_art::coin();
    let body = inner(&coin);
    let mut s = String::from(
        r##"<defs><filter id="csh" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="6"/></filter></defs>"##,
    );
    for &(x, y, size, deg) in list {
        s += &format!(
            r##"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="#020a06" fill-opacity=".5" filter="url(#csh)"/>"##,
            x + size * 0.04,
            y + size * 0.1,
            size * 0.47,
            size * 0.44
        );
        s += &format!(
            r##"<g transform="rotate({deg} {x} {y})"><svg x="{}" y="{}" width="{size}" height="{size}" viewBox="0 0 128 128">{body}</svg></g>"##,
            x - size * 0.5,
            y - size * 0.5
        );
    }
    s
}

/// Specks of gold in the air, as when an escova is made: (x, y, size).
fn sparkles(seed: u32, n: usize, area: (f32, f32, f32, f32), size: f32) -> String {
    let mut st = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut rnd = move || {
        st ^= st << 13;
        st ^= st >> 17;
        st ^= st << 5;
        (st >> 8) as f32 / 16_777_216.0
    };
    let mut s = String::new();
    for _ in 0..n {
        let (x, y) = (area.0 + rnd() * area.2, area.1 + rnd() * area.3);
        let r = size * (0.4 + rnd());
        let op = 0.35 + rnd() * 0.5;
        s += &format!(
            r##"<path d="M{x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Q{x} {y} {} {y}Q{x} {y} {x} {}Z" fill="#ffe3a0" fill-opacity="{op}"/>"##,
            y - r,
            x + r * 0.55,
            y + r,
            x - r * 0.55,
            y - r
        );
        if rnd() < 0.4 {
            s += &format!(
                r##"<circle cx="{x}" cy="{y}" r="{}" fill="#ffd27a" fill-opacity="{}"/>"##,
                r * 1.4,
                op * 0.18
            );
        }
    }
    s
}

/// The wordmark, `width` wide, centred on `cx` with its top at `y`.
fn wordmark(cx: f32, y: f32, width: f32) -> String {
    let logo = escova_art::logo();
    let h = width * 0.36;
    format!(
        r##"<defs><filter id="lsh" x="-10%" y="-20%" width="120%" height="150%"><feGaussianBlur stdDeviation="{b}"/></filter></defs><g opacity=".6" filter="url(#lsh)" transform="translate(0 {d})"><svg x="{x}" y="{y}" width="{width}" height="{h}" viewBox="0 0 1000 360"><g fill="#000">{body}</g></svg></g><svg x="{x}" y="{y}" width="{width}" height="{h}" viewBox="0 0 1000 360">{body}</svg>"##,
        b = width * 0.008,
        d = width * 0.01,
        x = cx - width * 0.5,
        body = inner(&logo),
    )
}

fn save(pm: &Pixmap, out: &Path, name: &str) {
    let path = out.join(name);
    pm.save_png(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    println!("{}  {}x{}", path.display(), pm.width(), pm.height());
}

/// The four sevens between two court cards: the settebello in the middle.
const HAND: [(&str, u8); 5] = [
    ("cups_09", 9),
    ("clubs_07", 7),
    ("coins_07", 7),
    ("swords_07", 7),
    ("coins_10", 10),
];

fn main() {
    let root = workspace();
    let opt = options(&root);
    let out = root.join("docs/store");
    std::fs::create_dir_all(&out).expect("docs/store");

    // 9:16 poster art: the wordmark over the fan
    {
        let (w, h) = (1440.0, 2160.0);
        let mut pm = Pixmap::new(w as u32, h as u32).expect("poster");
        layer(
            &mut pm,
            &(baize(w, h, (w * 0.5, h * 0.52)) + &glow(w * 0.5, h * 0.6, w * 0.75) + &frame(w, h)),
            &opt,
        );
        layer(&mut pm, &wordmark(w * 0.5, h * 0.085, w * 0.8), &opt);
        for c in fan(&root, &opt, &HAND, w * 0.5, h * 0.56, h * 0.31, 8.5) {
            c.draw(&mut pm, &opt);
        }
        layer(
            &mut pm,
            &coins(&[
                (w * 0.34, h * 0.865, 230.0, -12.0),
                (w * 0.66, h * 0.875, 190.0, 16.0),
            ]),
            &opt,
        );
        layer(
            &mut pm,
            &sparkles(3, 26, (w * 0.08, h * 0.3, w * 0.84, h * 0.6), w * 0.012),
            &opt,
        );
        save(&pm, &out, "poster-1440x2160.png");
    }

    // 1:1 box art
    {
        let (w, h) = (2160.0, 2160.0);
        let mut pm = Pixmap::new(w as u32, h as u32).expect("box");
        layer(
            &mut pm,
            &(baize(w, h, (w * 0.5, h * 0.55)) + &glow(w * 0.5, h * 0.62, w * 0.6) + &frame(w, h)),
            &opt,
        );
        layer(&mut pm, &wordmark(w * 0.5, h * 0.085, w * 0.66), &opt);
        for c in fan(&root, &opt, &HAND, w * 0.5, h * 0.575, h * 0.4, 11.5) {
            c.draw(&mut pm, &opt);
        }
        layer(
            &mut pm,
            &coins(&[
                (w * 0.36, h * 0.9, 260.0, -12.0),
                (w * 0.64, h * 0.91, 220.0, 16.0),
            ]),
            &opt,
        );
        layer(
            &mut pm,
            &sparkles(5, 30, (w * 0.06, h * 0.32, w * 0.88, h * 0.6), w * 0.009),
            &opt,
        );
        save(&pm, &out, "box-2160x2160.png");
    }

    // 16:9 super hero art: no title; the fan in the middle, clear of the edges
    {
        let (w, h) = (3840.0, 2160.0);
        let mut pm = Pixmap::new(w as u32, h as u32).expect("hero");
        layer(
            &mut pm,
            &(baize(w, h, (w * 0.5, h * 0.45)) + &glow(w * 0.5, h * 0.5, h * 0.9)),
            &opt,
        );
        let hand = [
            ("coins_01", 1),
            ("cups_09", 9),
            ("clubs_07", 7),
            ("coins_07", 7),
            ("swords_07", 7),
            ("coins_10", 10),
            ("cups_01", 1),
        ];
        for c in fan(&root, &opt, &hand, w * 0.5, h * 0.45, h * 0.5, 10.5) {
            c.draw(&mut pm, &opt);
        }
        layer(
            &mut pm,
            &coins(&[
                (w * 0.4, h * 0.88, 250.0, -14.0),
                (w * 0.6, h * 0.9, 210.0, 18.0),
            ]),
            &opt,
        );
        layer(
            &mut pm,
            &sparkles(9, 46, (w * 0.18, h * 0.08, w * 0.64, h * 0.8), h * 0.011),
            &opt,
        );
        save(&pm, &out, "hero-3840x2160.png");
    }

    // 1:1 app tile icons
    for size in [300u32, 150, 71] {
        let tree = usvg::Tree::from_str(&escova_art::app_icon(), &opt).expect("app icon");
        let mut pm = Pixmap::new(size, size).expect("tile");
        let s = size as f32 / tree.size().width().max(tree.size().height());
        resvg::render(&tree, Transform::from_scale(s, s), &mut pm.as_mut());
        save(&pm, &out, &format!("tile-{size}x{size}.png"));
    }
    let _ = Rect::from_xywh(0.0, 0.0, 1.0, 1.0);
}
