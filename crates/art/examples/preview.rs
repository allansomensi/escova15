//! Renders contact sheets of the vector art to PNG files for visual review.
//!
//! Usage: cargo run -p escova-art --example preview -- <group> <out_dir> [cell_px]
//! Groups: icons, icons_small, coin, flags, leagues, venues, frames, avatars, backs, logo, appicon,
//! journey, all. `journey` composes each venue as the game's map shows it (sky, land, a stand-in
//! road, the building) into journey_<n>.png, plus journey_all.png with the ten side by side.
//! Every item is drawn on a dark felt panel (the game's typical background).

use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use escova_art::*;

fn options() -> usvg::Options<'static> {
    let mut opt = usvg::Options::default();
    let mut db = usvg::fontdb::Database::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for f in std::fs::read_dir(root).unwrap().flatten() {
        if f.path().extension().is_some_and(|e| e == "ttf") {
            db.load_font_data(std::fs::read(f.path()).unwrap());
        }
    }
    opt.fontdb = Arc::new(db);
    opt
}

fn render(svg: &str, opt: &usvg::Options, max_w: u32, max_h: u32) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_str(svg, opt).unwrap_or_else(|e| panic!("invalid svg: {e}\n{svg}"));
    let size = tree.size();
    let s = (max_w as f32 / size.width()).min(max_h as f32 / size.height());
    let w = (size.width() * s).ceil().max(1.0) as u32;
    let h = (size.height() * s).ceil().max(1.0) as u32;
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    pm
}

fn sheet(name: &str, items: Vec<(String, String)>, out: &Path, cell: u32, opt: &usvg::Options, tall: f32) {
    let cols = ((items.len() as f32).sqrt().ceil() as u32).clamp(1, 8);
    let rows = (items.len() as u32).div_ceil(cols);
    let cw = cell;
    let ch = (cell as f32 * tall) as u32;
    let pad = 12;
    let mut pm = tiny_skia::Pixmap::new(cols * (cw + pad) + pad, rows * (ch + pad) + pad).unwrap();
    // game-like background: dark green felt
    let bg = tiny_skia::LinearGradient::new(
        tiny_skia::Point::from_xy(0.0, 0.0),
        tiny_skia::Point::from_xy(0.0, pm.height() as f32),
        vec![
            tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(26, 92, 67, 255)),
            tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(12, 44, 33, 255)),
        ],
        tiny_skia::SpreadMode::Pad,
        tiny_skia::Transform::identity(),
    )
    .unwrap();
    let mut paint = tiny_skia::Paint::default();
    paint.shader = bg;
    let rect = tiny_skia::Rect::from_xywh(0.0, 0.0, pm.width() as f32, pm.height() as f32).unwrap();
    pm.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
    for (i, (_label, svg)) in items.iter().enumerate() {
        let img = render(svg, opt, cw, ch);
        let col = i as u32 % cols;
        let row = i as u32 / cols;
        let x = pad + col * (cw + pad) + cw.saturating_sub(img.width()) / 2;
        let y = pad + row * (ch + pad) + ch.saturating_sub(img.height()) / 2;
        pm.draw_pixmap(x as i32, y as i32, img.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    let path = out.join(format!("{name}.png"));
    pm.save_png(&path).unwrap();
    println!("{} ({} items): {}", name, items.len(), path.display());
    for (i, (label, _)) in items.iter().enumerate() {
        print!("{i}:{label}  ");
    }
    println!();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let group = args.first().map(String::as_str).unwrap_or("all");
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| ".".into()));
    let cell: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(160);
    std::fs::create_dir_all(&out).unwrap();
    let opt = options();
    let all = group == "all";
    if all || group == "icons" {
        let items = Icon::ALL.iter().map(|i| (format!("{i:?}"), icon(*i))).collect();
        sheet("icons", items, &out, cell, &opt, 1.0);
    }
    if all || group == "icons_small" {
        // legibility check: every icon at 32 px on the same sheet
        let items = Icon::ALL.iter().map(|i| (format!("{i:?}"), icon(*i))).collect();
        sheet("icons_small", items, &out, 32, &opt, 1.0);
    }
    if all || group == "coin" {
        sheet("coin", vec![("coin".into(), coin()), ("coin small".into(), coin())], &out, cell, &opt, 1.0);
    }
    if all || group == "flags" {
        let items = COUNTRIES.iter().map(|c| (c.to_string(), flag(c).expect("flag"))).collect();
        sheet("flags", items, &out, cell, &opt, 0.7);
    }
    if all || group == "leagues" {
        let items = (0..LEAGUE_COUNT).map(|t| (t.to_string(), league(t))).collect();
        sheet("leagues", items, &out, cell, &opt, 1.0);
    }
    if all || group == "venues" {
        let items = (0..VENUE_COUNT).map(|t| (t.to_string(), venue(t))).collect();
        sheet("venues", items, &out, cell, &opt, 1.0);
    }
    if all || group == "frames" {
        // draw each frame over a sample avatar disc to check the transparent center
        let items = (0..FRAME_COUNT)
            .map(|i| {
                let f = frame(i);
                let inner = f.split_once('>').map(|x| x.1).unwrap_or("").trim_end_matches("</svg>").to_string();
                let body = format!(r##"<circle cx="100" cy="100" r="78" fill="#d9c7a0"/>{inner}"##);
                (i.to_string(), doc(200, 200, &body))
            })
            .collect();
        sheet("frames", items, &out, cell, &opt, 1.0);
    }
    if all || group == "avatars" {
        let items = (0..AVATAR_COUNT).map(|i| (avatars::NAMES[i as usize].to_string(), avatar(i))).collect();
        sheet("avatars", items, &out, cell, &opt, 1.0);
    }
    if all || group == "backs" {
        let items = (0..BACK_COUNT).map(|i| (i.to_string(), card_back(i))).collect();
        sheet("backs", items, &out, cell, &opt, 1.5625);
    }
    if all || group == "logo" {
        sheet("logo", vec![("logo".into(), logo())], &out, cell.max(800), &opt, 0.36);
    }
    if all || group == "journey" {
        journey(&out, &opt);
    }
    if all || group == "appicon" {
        let items = vec![("icon".into(), app_icon()), ("small".into(), app_icon_small())];
        sheet("appicon", items, &out, cell, &opt, 1.0);
        sheet("appicon_tiny", vec![("16".into(), app_icon_small()), ("32".into(), app_icon_small())], &out, 32, &opt, 1.0);
    }
}

/// One venue of the Journey map as the game lays it out: the sky gradient, the land band, a
/// stand-in road along the ground, and the building standing on the road's far edge.
fn journey_svg(n: u8) -> String {
    use escova_art::journey::{land, scene, LAND_H, LAND_W, SCENE_H, SCENE_W, SKY};
    let inner = |s: String| s.split_once('>').map(|x| x.1.trim_end_matches("</svg>").to_string()).unwrap_or_default();
    let (top, horizon) = SKY[n as usize];
    let body = format!(
        r##"<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="0.8" stop-color="{horizon}"/></linearGradient></defs>
<rect width="{LAND_W}" height="{LAND_H}" fill="url(#sky)"/>
<svg x="0" y="0" width="{LAND_W}" height="{LAND_H}" viewBox="0 0 {LAND_W} {LAND_H}">{land}</svg>
<path d="M-20 500 C 300 470, 600 530, 900 490 S 1400 470, 1620 500" fill="none" stroke="#2a2018" stroke-width="58" stroke-linecap="round" opacity="0.85"/>
<path d="M-20 500 C 300 470, 600 530, 900 490 S 1400 470, 1620 500" fill="none" stroke="#8a7458" stroke-width="46" stroke-linecap="round"/>
<path d="M-20 500 C 300 470, 600 530, 900 490 S 1400 470, 1620 500" fill="none" stroke="#f3dfa2" stroke-width="3" stroke-dasharray="14 18"/>
<svg x="840" y="58" width="{SCENE_W}" height="{SCENE_H}" viewBox="0 0 {SCENE_W} {SCENE_H}">{scene}</svg>"##,
        land = inner(land(n)),
        scene = inner(scene(n)),
    );
    doc(LAND_W, LAND_H, &body)
}

fn journey(out: &Path, opt: &usvg::Options) {
    let mut all = tiny_skia::Pixmap::new(10 * 640, 224).unwrap();
    for n in 0..VENUE_COUNT {
        let pm = render(&journey_svg(n), opt, 1600, 560);
        let path = out.join(format!("journey_{n}.png"));
        pm.save_png(&path).unwrap();
        println!("venue {n}: {}", path.display());
        let small = render(&journey_svg(n), opt, 640, 224);
        all.draw_pixmap(n as i32 * 640, 0, small.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    let path = out.join("journey_all.png");
    all.save_png(&path).unwrap();
    println!("all venues: {}", path.display());
}
