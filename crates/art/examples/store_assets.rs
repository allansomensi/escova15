//! Generates the Microsoft Store / MSIX visual assets and the Windows `.ico` from the vector
//! art, `escova_art::app_icon()`, `escova_art::app_icon_small()` (every icon of 32 px or
//! less) and `escova_art::logo()`. See docs/MS_STORE.md.
//!
//! Usage: cargo run -p escova-art --example store_assets --release
//!
//! Writes, relative to the workspace root:
//! * `packaging/windows/Assets/*.png`: every logo referenced by `AppxManifest.xml`, at
//!   scale-100/125/150/200/400, plus the `Square44x44Logo` target-size icons (plated and
//!   `_altform-unplated`).
//! * `packaging/windows/escova15.ico`: multi-resolution icon embedded into `escova15.exe` by
//!   `crates/game/build.rs` (16-64 px as 32-bit BMP entries, 128/256 px as PNG entries).
//! * `packaging/macos/escova15-1024.png` (with the margin of macOS icons) and
//!   `packaging/linux/escova15.png` (256 px): the icons of the macOS app and the Linux build,
//!   see `.github/workflows/builds.yml`.
//!
//! The example adds no artwork of its own: icons are the app icon as drawn, tiles are the
//! icon or the logo centered on a flat fill of the manifest's `BackgroundColor` (read from
//! `packaging/windows/AppxManifest.xml`, so the color lives in one place; `transparent`
//! gives transparent tiles), and the splash screen is the logo on a transparent canvas that
//! Windows centers on the same color. After changing the art or that color, re-run it.
//! Every font in `assets/fonts` is available to the SVG text. The output is deterministic.

use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// MRT scale qualifiers every scaled asset is produced at.
const SCALES: [u32; 5] = [100, 125, 150, 200, 400];
/// Largest icon drawn from `app_icon_small()`, the version simplified for tiny sizes.
const SMALL_MAX: u32 = 32;
/// Target sizes of the app list / taskbar icon.
const TARGET_SIZES: [u32; 5] = [16, 24, 32, 48, 256];
/// Images inside `escova15.ico`.
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

/// usvg options with every font of `assets/fonts` loaded (and no system fonts, so the
/// output does not depend on the machine).
fn options(root: &Path) -> usvg::Options<'static> {
    let mut db = usvg::fontdb::Database::new();
    let dir = root.join("assets/fonts");
    let mut fonts: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| {
                ["ttf", "otf", "ttc"]
                    .iter()
                    .any(|f| x.eq_ignore_ascii_case(f))
            })
        })
        .collect();
    fonts.sort();
    for f in fonts {
        db.load_font_data(std::fs::read(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display())));
    }
    usvg::Options {
        fontdb: Arc::new(db),
        ..Default::default()
    }
}

/// Panics if `doc` names a `font-family` that is not in `assets/fonts` (resvg would silently
/// fall back or drop the text).
fn check_fonts(name: &str, doc: &str, opt: &usvg::Options) {
    for part in doc.split("font-family=").skip(1) {
        let quote = part.chars().next().unwrap_or('"');
        let families = part[1..].split(quote).next().unwrap_or_default();
        for family in families
            .split(',')
            .map(|f| f.trim().trim_matches(|c| c == '\'' || c == '"'))
        {
            if ["serif", "sans-serif", "monospace", "cursive", "fantasy"].contains(&family) {
                continue;
            }
            let known = opt
                .fontdb
                .faces()
                .any(|f| f.families.iter().any(|(n, _)| n == family));
            assert!(
                known,
                "{name} uses font-family {family:?}, which is not in assets/fonts"
            );
        }
    }
}

fn n(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

/// The body of an SVG document (everything inside the outer `<svg>` element).
fn inner(doc: &str) -> &str {
    let start = doc.find('>').expect("svg start tag") + 1;
    let end = doc.rfind("</svg>").expect("svg end tag");
    &doc[start..end]
}

/// An SVG document and the box (x0, y0, x1, y1, in its own units) that layouts fit and
/// center: the whole canvas for the icon, the visible ink for the logo.
struct Art {
    doc: String,
    bx: (f64, f64, f64, f64),
}

impl Art {
    fn canvas(doc: String, opt: &usvg::Options) -> Art {
        let tree = usvg::Tree::from_str(&doc, opt).expect("valid svg");
        let bx = (
            0.0,
            0.0,
            tree.size().width() as f64,
            tree.size().height() as f64,
        );
        Art { doc, bx }
    }

    /// Box of the pixels with alpha > 96, so faint glows do not offset the centering.
    fn ink(doc: String, opt: &usvg::Options) -> Art {
        let tree = usvg::Tree::from_str(&doc, opt).expect("valid svg");
        let (w, h) = (tree.size().width() as f64, tree.size().height() as f64);
        let k = 1000.0 / w.max(h);
        let (pw, ph) = ((w * k).ceil() as u32, (h * k).ceil() as u32);
        let mut pm = tiny_skia::Pixmap::new(pw, ph).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(k as f32, k as f32),
            &mut pm.as_mut(),
        );
        let (mut x0, mut y0, mut x1, mut y1) = (pw, ph, 0, 0);
        for y in 0..ph {
            for x in 0..pw {
                if pm.pixel(x, y).unwrap().alpha() > 96 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        assert!(x1 > x0 && y1 > y0, "the art renders empty");
        Art {
            doc,
            bx: (x0 as f64 / k, y0 as f64 / k, x1 as f64 / k, y1 as f64 / k),
        }
    }

    /// The art as a group, its box scaled to fit `max_w` × `max_h` and centered on (cx, cy).
    fn place(&self, cx: f64, cy: f64, max_w: f64, max_h: f64) -> String {
        let (x0, y0, x1, y1) = self.bx;
        let k = (max_w / (x1 - x0)).min(max_h / (y1 - y0));
        let (tx, ty) = (cx - (x0 + x1) / 2.0 * k, cy - (y0 + y1) / 2.0 * k);
        format!(
            r#"<g transform="translate({} {}) scale({})">{}</g>"#,
            n(tx),
            n(ty),
            n(k),
            inner(&self.doc)
        )
    }
}

/// `BackgroundColor` of `<uap:VisualElements>` in the manifest template.
fn manifest_background(root: &Path) -> String {
    let path = root.join("packaging/windows/AppxManifest.xml");
    let xml = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let at = xml
        .find("<uap:VisualElements")
        .expect("uap:VisualElements in the manifest");
    let rest = &xml[at..];
    let value = rest
        .split("BackgroundColor=\"")
        .nth(1)
        .and_then(|v| v.split('"').next())
        .expect("VisualElements BackgroundColor");
    let ok = value == "transparent"
        || (value.len() == 7
            && value.starts_with('#')
            && value[1..].chars().all(|c| c.is_ascii_hexdigit()));
    assert!(
        ok,
        "BackgroundColor must be #rrggbb or transparent, got {value:?}"
    );
    value.to_string()
}

struct Ctx {
    opt: usvg::Options<'static>,
    /// Tile fill (`None` = transparent).
    fill: Option<String>,
    icon: Art,
    /// The simplified icon, for icons of at most [`SMALL_MAX`] px.
    small: Art,
    logo: Art,
}

impl Ctx {
    fn render(&self, w: u32, h: u32, body: &str, opaque: bool) -> tiny_skia::Pixmap {
        let bg = match (&self.fill, opaque) {
            (Some(c), true) => format!(r#"<rect width="{w}" height="{h}" fill="{c}"/>"#),
            _ => String::new(),
        };
        let doc = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{bg}{body}</svg>"#
        );
        let tree =
            usvg::Tree::from_str(&doc, &self.opt).unwrap_or_else(|e| panic!("invalid svg: {e}"));
        let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
        pm
    }

    /// The bare icon filling `px` × `px` minus `pad` on each side, transparent around it.
    fn icon(&self, px: u32, pad: f64) -> tiny_skia::Pixmap {
        let s = px as f64;
        let art = if px <= SMALL_MAX {
            &self.small
        } else {
            &self.icon
        };
        self.render(
            px,
            px,
            &art.place(s / 2.0, s / 2.0, s - 2.0 * pad, s - 2.0 * pad),
            false,
        )
    }

    /// Square tile: the icon on the tile fill, `frac` of the side, raised a little when
    /// Windows prints the app name along the bottom edge (`name_band`).
    fn square_tile(&self, px: u32, frac: f64, name_band: bool) -> tiny_skia::Pixmap {
        let s = px as f64;
        let cy = if name_band { s * 0.44 } else { s * 0.5 };
        self.render(
            px,
            px,
            &self.icon.place(s / 2.0, cy, s * frac, s * frac),
            true,
        )
    }

    /// The logo centered on the tile fill (`opaque`) or on a transparent canvas (splash).
    fn banner(&self, w: u32, h: u32, frac_w: f64, frac_h: f64, opaque: bool) -> tiny_skia::Pixmap {
        let (fw, fh) = (w as f64, h as f64);
        self.render(
            w,
            h,
            &self
                .logo
                .place(fw / 2.0, fh / 2.0, fw * frac_w, fh * frac_h),
            opaque,
        )
    }
}

/// Rounds `base * scale / 100` the way Visual Studio names MRT assets (half up).
fn scaled(base: u32, scale: u32) -> u32 {
    (base * scale + 50) / 100
}

/// PNG with adaptive filtering and maximum compression (about a third smaller than
/// `Pixmap::encode_png`).
fn encode_png(pm: &tiny_skia::Pixmap) -> Vec<u8> {
    let rgba: Vec<u8> = pm
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, pm.width(), pm.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Best);
    enc.set_adaptive_filter(png::AdaptiveFilterType::Adaptive);
    let mut w = enc.write_header().expect("png header");
    w.write_image_data(&rgba).expect("png data");
    w.finish().expect("png end");
    out
}

/// Multi-resolution `.ico`: 32-bit BMP (DIB) entries up to 64 px for maximum compatibility,
/// PNG-compressed entries above (Windows Vista and later).
fn ico(images: &[tiny_skia::Pixmap]) -> Vec<u8> {
    let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
    for pm in images {
        let (w, h) = (pm.width(), pm.height());
        assert!(w == h && w <= 256, "icon images are square, at most 256 px");
        let data = if w > 64 {
            encode_png(pm)
        } else {
            let mask_row = w.div_ceil(32) * 4;
            let mut d = Vec::with_capacity((40 + w * h * 4 + mask_row * h) as usize);
            // BITMAPINFOHEADER; the height counts the XOR bitmap and the AND mask
            d.extend_from_slice(&40u32.to_le_bytes());
            d.extend_from_slice(&(w as i32).to_le_bytes());
            d.extend_from_slice(&((h * 2) as i32).to_le_bytes());
            d.extend_from_slice(&1u16.to_le_bytes()); // planes
            d.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
            d.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
            d.extend_from_slice(&(w * h * 4 + mask_row * h).to_le_bytes());
            d.extend_from_slice(&[0; 16]); // resolution, palette counts
            // XOR bitmap: straight-alpha BGRA, bottom-up rows
            for y in (0..h).rev() {
                for x in 0..w {
                    let c = pm.pixel(x, y).unwrap().demultiply();
                    d.extend_from_slice(&[c.blue(), c.green(), c.red(), c.alpha()]);
                }
            }
            // AND mask: 1 = transparent, bottom-up rows padded to 32 bits
            for y in (0..h).rev() {
                let mut row = vec![0u8; mask_row as usize];
                for x in 0..w {
                    if pm.pixel(x, y).unwrap().alpha() == 0 {
                        row[(x / 8) as usize] |= 0x80 >> (x % 8);
                    }
                }
                d.extend_from_slice(&row);
            }
            d
        };
        entries.push((w, data));
    }
    // ICONDIR, then one ICONDIRENTRY per image, then the images
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // 1 = icon
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (w, data) in &entries {
        let dim = if *w >= 256 { 0 } else { *w as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]); // width, height, palette size, reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &entries {
        out.extend_from_slice(data);
    }
    out
}

fn main() {
    let root = workspace();
    let opt = options(&root);
    let (icon_doc, small_doc, logo_doc) = (
        escova_art::app_icon(),
        escova_art::app_icon_small(),
        escova_art::logo(),
    );
    check_fonts("app_icon()", &icon_doc, &opt);
    check_fonts("app_icon_small()", &small_doc, &opt);
    check_fonts("logo()", &logo_doc, &opt);
    let background = manifest_background(&root);
    let ctx = Ctx {
        fill: (background != "transparent").then(|| background.clone()),
        icon: Art::canvas(icon_doc, &opt),
        small: Art::canvas(small_doc, &opt),
        logo: Art::ink(logo_doc, &opt),
        opt,
    };

    let dir = root.join("packaging/windows/Assets");
    std::fs::create_dir_all(&dir).unwrap();
    let mut files: Vec<(String, usize)> = Vec::new();
    let mut save = |name: String, pm: tiny_skia::Pixmap| {
        let data = encode_png(&pm);
        std::fs::write(dir.join(&name), &data).unwrap();
        files.push((name, data.len()));
    };

    for sc in SCALES {
        // App list icon with a little air; the target-size versions below fill the square.
        let px = scaled(44, sc);
        save(
            format!("Square44x44Logo.scale-{sc}.png"),
            ctx.icon(px, (px as f64 * 0.04).round()),
        );
        save(
            format!("Square71x71Logo.scale-{sc}.png"),
            ctx.square_tile(scaled(71, sc), 0.72, false),
        );
        save(
            format!("Square150x150Logo.scale-{sc}.png"),
            ctx.square_tile(scaled(150, sc), 0.6, true),
        );
        save(
            format!("Wide310x150Logo.scale-{sc}.png"),
            ctx.banner(scaled(310, sc), scaled(150, sc), 0.86, 0.86, true),
        );
        save(
            format!("Square310x310Logo.scale-{sc}.png"),
            ctx.banner(scaled(310, sc), scaled(310, sc), 0.86, 0.6, true),
        );
        save(
            format!("StoreLogo.scale-{sc}.png"),
            ctx.icon(scaled(50, sc), 0.0),
        );
        save(
            format!("SplashScreen.scale-{sc}.png"),
            ctx.banner(scaled(620, sc), scaled(300, sc), 0.86, 0.82, false),
        );
    }
    for px in TARGET_SIZES {
        // Plated and unplated are the same image: the icon brings its own shape.
        save(
            format!("Square44x44Logo.targetsize-{px}.png"),
            ctx.icon(px, 0.0),
        );
        save(
            format!("Square44x44Logo.targetsize-{px}_altform-unplated.png"),
            ctx.icon(px, 0.0),
        );
    }

    let ico_path = root.join("packaging/windows/escova15.ico");
    let ico_data = ico(&ICO_SIZES.map(|px| ctx.icon(px, 0.0)));
    std::fs::write(&ico_path, &ico_data).unwrap();

    // macOS draws icons at about 80 % of their canvas; Linux icon themes use the full square
    let mac = root.join("packaging/macos/escova15-1024.png");
    std::fs::write(&mac, encode_png(&ctx.icon(1024, 100.0))).unwrap();
    let linux = root.join("packaging/linux/escova15.png");
    std::fs::write(&linux, encode_png(&ctx.icon(256, 0.0))).unwrap();

    files.sort();
    for (name, len) in &files {
        println!("{len:>9}  {name}");
    }
    let total: usize = files.iter().map(|f| f.1).sum();
    println!(
        "{} PNG files, {} KiB in {}",
        files.len(),
        total.div_ceil(1024),
        dir.display()
    );
    println!(
        "{} bytes: {} ({ICO_SIZES:?} px)",
        ico_data.len(),
        ico_path.display()
    );
    println!("{} and {}", mac.display(), linux.display());
    println!("tile background: {background} (AppxManifest.xml BackgroundColor)");
}
