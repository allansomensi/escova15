//! Renders contact sheets of the vector art to PNG files for visual review.
//!
//! Usage: cargo run -p escova-art --example preview -- <group> <out_dir> [cell_px]
//! Groups: icons, icons_small, coin, flags, leagues, venues, frames, avatars, backs, logo, appicon, all.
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
    if all || group == "appicon" {
        let items = vec![("icon".into(), app_icon()), ("small".into(), app_icon_small())];
        sheet("appicon", items, &out, cell, &opt, 1.0);
        sheet("appicon_tiny", vec![("16".into(), app_icon_small()), ("32".into(), app_icon_small())], &out, 32, &opt, 1.0);
    }
}
