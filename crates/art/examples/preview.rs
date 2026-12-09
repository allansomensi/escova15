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
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(s, s),
        &mut pm.as_mut(),
    );
    pm
}

fn sheet(
    name: &str,
    items: Vec<(String, String)>,
    out: &Path,
    cell: u32,
    opt: &usvg::Options,
    tall: f32,
) {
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
    let paint = tiny_skia::Paint {
        shader: bg,
        ..Default::default()
    };
    let rect = tiny_skia::Rect::from_xywh(0.0, 0.0, pm.width() as f32, pm.height() as f32).unwrap();
    pm.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
    for (i, (_label, svg)) in items.iter().enumerate() {
        let img = render(svg, opt, cw, ch);
        let col = i as u32 % cols;
        let row = i as u32 / cols;
        let x = pad + col * (cw + pad) + cw.saturating_sub(img.width()) / 2;
        let y = pad + row * (ch + pad) + ch.saturating_sub(img.height()) / 2;
        pm.draw_pixmap(
            x as i32,
            y as i32,
            img.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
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
        let items = Icon::ALL
            .iter()
            .map(|i| (format!("{i:?}"), icon(*i)))
            .collect();
        sheet("icons", items, &out, cell, &opt, 1.0);
    }
    if all || group == "icons_small" {
        // legibility check: every icon at 32 px on the same sheet
        let items = Icon::ALL
            .iter()
            .map(|i| (format!("{i:?}"), icon(*i)))
            .collect();
        sheet("icons_small", items, &out, 32, &opt, 1.0);
    }
    if all || group == "coin" {
        sheet(
            "coin",
            vec![("coin".into(), coin()), ("coin small".into(), coin())],
            &out,
            cell,
            &opt,
            1.0,
        );
    }
    if all || group == "flags" {
        let items = COUNTRIES
            .iter()
            .map(|c| (c.to_string(), flag(c).expect("flag")))
            .collect();
        sheet("flags", items, &out, cell, &opt, 0.7);
    }
    if all || group == "leagues" {
        let items = (0..LEAGUE_COUNT)
            .map(|t| (t.to_string(), league(t)))
            .collect();
        sheet("leagues", items, &out, cell, &opt, 1.0);
    }
    if all || group == "venues" {
        let items = (0..VENUE_COUNT)
            .map(|t| (t.to_string(), venue(t)))
            .collect();
        sheet("venues", items, &out, cell, &opt, 1.0);
    }
    if all || group == "frames" {
        // draw each frame over a sample avatar disc to check the transparent center
        let items = (0..FRAME_COUNT)
            .map(|i| {
                let f = frame(i);
                let inner = f
                    .split_once('>')
                    .map(|x| x.1)
                    .unwrap_or("")
                    .trim_end_matches("</svg>")
                    .to_string();
                let body = format!(r##"<circle cx="100" cy="100" r="78" fill="#d9c7a0"/>{inner}"##);
                (i.to_string(), doc(200, 200, &body))
            })
            .collect();
        sheet("frames", items, &out, cell, &opt, 1.0);
    }
    if all || group == "avatars" {
        let items = (0..AVATAR_COUNT)
            .map(|i| (avatars::NAMES[i as usize].to_string(), avatar(i)))
            .collect();
        sheet("avatars", items, &out, cell, &opt, 1.0);
    }
    if all || group == "backs" {
        let items = (0..BACK_COUNT)
            .map(|i| (i.to_string(), card_back(i)))
            .collect();
        sheet("backs", items, &out, cell, &opt, 1.5625);
    }
    if all || group == "logo" {
        sheet(
            "logo",
            vec![("logo".into(), logo())],
            &out,
            cell.max(800),
            &opt,
            0.36,
        );
    }
    if group == "clouds" {
        let clouds = (0..escova_art::journey::CLOUDS)
            .flat_map(|i| {
                [
                    (format!("cloud {i}"), escova_art::journey::cloud(i, false)),
                    (format!("soft {i}"), escova_art::journey::cloud(i, true)),
                ]
            })
            .collect();
        sheet(
            "journey_clouds",
            clouds,
            &out,
            320,
            &opt,
            escova_art::journey::CLOUD_H / escova_art::journey::CLOUD_W,
        );
    }
    if all || group == "portraits" {
        let items = (0..escova_art::portraits::PORTRAIT_COUNT)
            .map(|i| (format!("{i}"), escova_art::portrait(i)))
            .collect();
        sheet("portraits", items, &out, 200, &opt, 1.0);
    }
    if group == "regions" {
        // only the regions named in JOURNEY_REGIONS (e.g. "0,3"), each with its stops marked
        use escova_art::journey::{REGION_H, REGION_W, STOP_T, point, region};
        let which = std::env::var("JOURNEY_REGIONS").unwrap_or_default();
        for v in which.split(',').filter_map(|v| v.trim().parse::<u8>().ok()) {
            let mut svg = region(v);
            if std::env::var("JOURNEY_STOPS").is_ok() {
                let marks: String = STOP_T.iter().map(|t| point(v, *t)).map(|(x, y)| format!(r##"<circle cx="{x}" cy="{y}" r="34" fill="#c9a24a" stroke="#5a4218" stroke-width="5"/>"##)).collect();
                svg = svg.replacen("</svg>", &format!("{marks}</svg>"), 1);
            }
            if std::env::var("JOURNEY_SVG").is_ok() {
                std::fs::write(out.join(format!("journey_{v}.svg")), &svg).unwrap();
            }
            let t = std::time::Instant::now();
            let pm = render(&svg, &opt, REGION_W as u32, REGION_H as u32);
            let path = out.join(format!("journey_{v}.png"));
            pm.save_png(&path).unwrap();
            println!(
                "region {v}: {} ({} KB of SVG, drawn in {} ms)",
                path.display(),
                svg.len() / 1024,
                t.elapsed().as_millis()
            );
        }
    }
    if all || group == "journey" {
        journey(&out, &opt);
    }
    if all || group == "appicon" {
        let items = vec![
            ("icon".into(), app_icon()),
            ("small".into(), app_icon_small()),
        ];
        sheet("appicon", items, &out, cell, &opt, 1.0);
        sheet(
            "appicon_tiny",
            vec![
                ("16".into(), app_icon_small()),
                ("32".into(), app_icon_small()),
            ],
            &out,
            32,
            &opt,
            1.0,
        );
    }
}

/// The whole Journey map as the game stacks it: region 0 at the bottom, each region
/// overlapping the one below by `OVERLAP`, over the regions' base colors, with the four stage
/// stops marked.
fn journey(out: &Path, opt: &usvg::Options) {
    use escova_art::journey::{GROUND, OVERLAP, REGION_H, REGION_W, STOP_T, point, region};
    let inner = |s: String| {
        s.split_once('>')
            .map(|x| x.1.trim_end_matches("</svg>").to_string())
            .unwrap_or_default()
    };
    let n = VENUE_COUNT as f32;
    let step = REGION_H - OVERLAP;
    let total = step * (n - 1.0) + REGION_H;
    let top_of = |v: u8| total - REGION_H - v as f32 * step;
    let mut body = String::from("<defs>");
    body += r##"<linearGradient id="base" x1="0" y1="1" x2="0" y2="0">"##;
    for v in 0..VENUE_COUNT {
        let off = 1.0 - (top_of(v) + REGION_H * 0.5) / total;
        body += &format!(
            r##"<stop offset="{off:.4}" stop-color="{}"/>"##,
            GROUND[v as usize]
        );
    }
    body += "</linearGradient></defs>";
    body += &format!(r##"<rect width="{REGION_W}" height="{total}" fill="url(#base)"/>"##);
    let mut stops = String::new();
    for v in 0..VENUE_COUNT {
        let y0 = top_of(v);
        body += &format!(
            r##"<svg x="0" y="{y0}" width="{REGION_W}" height="{REGION_H}" viewBox="0 0 {REGION_W} {REGION_H}">{}</svg>"##,
            inner(region(v))
        );
        for t in STOP_T {
            let (x, y) = point(v, t);
            stops += &format!(
                r##"<circle cx="{x}" cy="{}" r="34" fill="#c9a24a" stroke="#5a4218" stroke-width="5"/>"##,
                y + y0
            );
        }
    }
    body += &stops;
    let svg = doc(REGION_W as u32, total as u32, &body);
    // each region alone, at the size a 1920 px wide screen shows it
    for v in 0..VENUE_COUNT {
        let pm = render(&region(v), opt, 1920, 1600);
        let path = out.join(format!("journey_{v}.png"));
        pm.save_png(&path).unwrap();
        println!("region {v}: {}", path.display());
    }
    let pm = render(&svg, opt, 480, 6000);
    let path = out.join("journey_map.png");
    pm.save_png(&path).unwrap();
    println!("whole map, stops marked: {}", path.display());
    // two neighbours at a time, to check the seams
    for v in 0..VENUE_COUNT - 1 {
        let y = top_of(v + 1);
        let h = REGION_H * 2.0 - OVERLAP;
        let pair = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{REGION_W}" height="{h}" viewBox="0 {y} {REGION_W} {h}">{}</svg>"##,
            svg.split_once('>')
                .map(|x| x.1.trim_end_matches("</svg>"))
                .unwrap_or_default()
        );
        let pm = render(&pair, opt, 960, 1500);
        let path = out.join(format!("journey_seam_{v}_{}.png", v + 1));
        pm.save_png(&path).unwrap();
    }
    println!("seams: journey_seam_<n>_<n+1>.png");
}
