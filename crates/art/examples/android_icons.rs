//! Generates the Android app's icons from the vector art (see docs/ANDROID.md).
//!
//! Usage: cargo run -p escova-art --example android_icons --release
//!
//! Writes, relative to the workspace root:
//! * `android/res/mipmap-<density>/ic_launcher_{background,foreground,monochrome}.png`: the
//!   adaptive icon's layers (108 dp), which `mipmap-anydpi-v26/ic_launcher.xml` names. The
//!   launcher cuts them to its own shape; the monochrome layer is the medallion's silhouette,
//!   the figures cut out, for Android 13's themed icons.
//! * `android/res/drawable-<density>/ic_notification.png` (24 dp): the same silhouette in
//!   white, the icon of the game's notifications.
//! * `packaging/android/play-icon-512.png`: the icon of the Google Play page (Play rounds its
//!   corners itself).
//!
//! The output is deterministic: run it again after changing the art.

use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};

/// Android's densities and their scale (mdpi = 1 px per dp).
const DENSITIES: [(&str, f32); 5] = [("mdpi", 1.0), ("hdpi", 1.5), ("xhdpi", 2.0), ("xxhdpi", 3.0), ("xxxhdpi", 4.0)];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("workspace root")
}

fn render(doc: &str, px: u32) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_str(doc, &usvg::Options::default()).expect("valid SVG");
    let mut pm = tiny_skia::Pixmap::new(px, px).expect("pixmap");
    let k = px as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    pm
}

/// The art as a white silhouette: what is dark in it (the engraved figures, the shadow)
/// becomes transparent, the metal opaque.
fn silhouette(mut pm: tiny_skia::Pixmap) -> tiny_skia::Pixmap {
    for p in pm.pixels_mut() {
        let c = p.demultiply();
        let lum = (0.2126 * c.red() as f32 + 0.7152 * c.green() as f32 + 0.0722 * c.blue() as f32) / 255.0;
        let k = ((lum - 0.3) / 0.06).clamp(0.0, 1.0);
        let a = (c.alpha() as f32 * k).round() as u8;
        *p = tiny_skia::ColorU8::from_rgba(255, 255, 255, a).premultiply();
    }
    pm
}

fn save(path: &Path, pm: &tiny_skia::Pixmap) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    pm.save_png(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    println!("{}", path.display());
}

fn main() {
    let root = workspace();
    let res = root.join("android/res");
    let (bg, fg, small) = (escova_art::app_icon_background(), escova_art::app_icon_foreground(false), escova_art::app_icon_foreground(true));
    for (name, k) in DENSITIES {
        let px = (108.0 * k) as u32;
        let dir = res.join(format!("mipmap-{name}"));
        save(&dir.join("ic_launcher_background.png"), &render(&bg, px));
        save(&dir.join("ic_launcher_foreground.png"), &render(&fg, px));
        save(&dir.join("ic_launcher_monochrome.png"), &silhouette(render(&fg, px)));
        let px = (24.0 * k) as u32;
        save(&res.join(format!("drawable-{name}/ic_notification.png")), &silhouette(render(&small, px)));
    }
    save(&root.join("packaging/android/play-icon-512.png"), &render(&escova_art::app_icon(), 512));
}
