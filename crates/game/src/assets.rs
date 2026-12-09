//! Textures: card faces (decoded in background threads, mipmapped) and the vector art cache
//! (SVG rasterized on worker threads at the exact pixel size needed).

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use escova_art::Icon;
use macroquad::miniquad::{FilterMode as MqFilter, MipmapFilterMode};
use macroquad::prelude::*;
use resvg::{tiny_skia, usvg};

use crate::gfx::Gfx;

const CARD_FILES: [&[u8]; 40] = [
    include_bytes!("../../../assets/cards/coins_01.jpg"),
    include_bytes!("../../../assets/cards/coins_02.jpg"),
    include_bytes!("../../../assets/cards/coins_03.jpg"),
    include_bytes!("../../../assets/cards/coins_04.jpg"),
    include_bytes!("../../../assets/cards/coins_05.jpg"),
    include_bytes!("../../../assets/cards/coins_06.jpg"),
    include_bytes!("../../../assets/cards/coins_07.jpg"),
    include_bytes!("../../../assets/cards/coins_08.jpg"),
    include_bytes!("../../../assets/cards/coins_09.jpg"),
    include_bytes!("../../../assets/cards/coins_10.jpg"),
    include_bytes!("../../../assets/cards/cups_01.jpg"),
    include_bytes!("../../../assets/cards/cups_02.jpg"),
    include_bytes!("../../../assets/cards/cups_03.jpg"),
    include_bytes!("../../../assets/cards/cups_04.jpg"),
    include_bytes!("../../../assets/cards/cups_05.jpg"),
    include_bytes!("../../../assets/cards/cups_06.jpg"),
    include_bytes!("../../../assets/cards/cups_07.jpg"),
    include_bytes!("../../../assets/cards/cups_08.jpg"),
    include_bytes!("../../../assets/cards/cups_09.jpg"),
    include_bytes!("../../../assets/cards/cups_10.jpg"),
    include_bytes!("../../../assets/cards/swords_01.jpg"),
    include_bytes!("../../../assets/cards/swords_02.jpg"),
    include_bytes!("../../../assets/cards/swords_03.jpg"),
    include_bytes!("../../../assets/cards/swords_04.jpg"),
    include_bytes!("../../../assets/cards/swords_05.jpg"),
    include_bytes!("../../../assets/cards/swords_06.jpg"),
    include_bytes!("../../../assets/cards/swords_07.jpg"),
    include_bytes!("../../../assets/cards/swords_08.jpg"),
    include_bytes!("../../../assets/cards/swords_09.jpg"),
    include_bytes!("../../../assets/cards/swords_10.jpg"),
    include_bytes!("../../../assets/cards/clubs_01.jpg"),
    include_bytes!("../../../assets/cards/clubs_02.jpg"),
    include_bytes!("../../../assets/cards/clubs_03.jpg"),
    include_bytes!("../../../assets/cards/clubs_04.jpg"),
    include_bytes!("../../../assets/cards/clubs_05.jpg"),
    include_bytes!("../../../assets/cards/clubs_06.jpg"),
    include_bytes!("../../../assets/cards/clubs_07.jpg"),
    include_bytes!("../../../assets/cards/clubs_08.jpg"),
    include_bytes!("../../../assets/cards/clubs_09.jpg"),
    include_bytes!("../../../assets/cards/clubs_10.jpg"),
];

/// Textures the game is done with, shrunk to one texel and kept for reuse: no texture is ever
/// deleted. miniquad remembers which texture each slot has bound and does not forget a deleted
/// one; drivers hand the deleted name to the next texture created, which miniquad then takes
/// for already bound. Its pixels went into the wrong texture and it drew from another for a
/// frame: the screen flickered whenever art was redrawn at a new size (full screen at another
/// resolution, a dialog zooming in).
mod pool {
    use std::cell::RefCell;

    use macroquad::miniquad::{FilterMode as MqFilter, MipmapFilterMode};
    use macroquad::prelude::*;

    thread_local! {
        static FREE: RefCell<Vec<Texture2D>> = const { RefCell::new(Vec::new()) };
    }

    /// A `w`×`h` texture holding `rgba`, linear-filtered without mipmaps.
    pub fn take(w: u16, h: u16, rgba: &[u8]) -> Texture2D {
        let Some(t) = FREE.with(|f| f.borrow_mut().pop()) else {
            let t = Texture2D::from_rgba8(w, h, rgba);
            t.set_filter(FilterMode::Linear);
            return t;
        };
        let id = t.raw_miniquad_id();
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.texture_resize(id, u32::from(w), u32::from(h), Some(rgba));
        ctx.texture_set_min_filter(id, MqFilter::Linear, MipmapFilterMode::None);
        ctx.texture_set_mag_filter(id, MqFilter::Linear);
        t
    }

    /// Hands a texture back. Call it only at the start of a frame, before it may be drawn.
    pub fn give(t: Texture2D) {
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.texture_resize(t.raw_miniquad_id(), 1, 1, Some(&[0; 4]));
        FREE.with(|f| f.borrow_mut().push(t));
    }
}

pub use pool::{give as release_texture, take as texture_plain};

/// Creates a mipmapped, trilinear-filtered texture from RGBA pixels.
pub fn texture_rgba(w: u32, h: u32, rgba: &[u8]) -> Texture2D {
    let t = pool::take(w as u16, h as u16, rgba);
    let id = t.raw_miniquad_id();
    let ctx = unsafe { get_internal_gl() }.quad_context;
    ctx.texture_generate_mipmaps(id);
    ctx.texture_set_min_filter(id, MqFilter::Linear, MipmapFilterMode::Linear);
    ctx.texture_set_mag_filter(id, MqFilter::Linear);
    t
}

/// Creates a linear-filtered texture without mipmaps, for art drawn at about its own size
/// (the Journey's regions: rasterized for the window's width, never shrunk by more than a
/// fifth). Skipping the mipmaps saves a third of the memory and the main-thread pass that
/// builds them, the biggest hitch when a region arrives.
pub fn texture_rgba_flat(w: u32, h: u32, rgba: &[u8]) -> Texture2D {
    let t = pool::take(w as u16, h as u16, rgba);
    let id = t.raw_miniquad_id();
    let ctx = unsafe { get_internal_gl() }.quad_context;
    ctx.texture_set_min_filter(id, MqFilter::Linear, MipmapFilterMode::None);
    ctx.texture_set_mag_filter(id, MqFilter::Linear);
    t
}

/// Decoded image waiting for upload.
struct Decoded {
    slot: usize,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

/// The forty card faces, decoded on background threads.
pub struct CardTextures {
    pub faces: Vec<Option<Texture2D>>,
    rx: Receiver<Decoded>,
    pub loaded: usize,
    /// How the faces are printed.
    print: Print,
}

/// How card faces are printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Print {
    /// The pictures as they are.
    Plain,
    /// With corner numbers, as on an indexed deck.
    Indexed,
    /// High contrast: larger, heavier corner numbers.
    Bold,
}

impl Print {
    pub fn from_settings(indices: bool, contrast: bool) -> Print {
        if contrast {
            Print::Bold
        } else if indices {
            Print::Indexed
        } else {
            Print::Plain
        }
    }

    fn ink(self) -> Option<Ink> {
        match self {
            Print::Plain => None,
            Print::Indexed => Some(Ink::NORMAL),
            Print::Bold => Some(Ink::BOLD),
        }
    }
}

/// The look of the corner numbers.
#[derive(Clone, Copy, Debug)]
struct Ink {
    /// Scale of the picture on the card (smaller leaves the corners free).
    art: f32,
    /// Corner box, as a fraction of the face.
    corner: (f32, f32),
    /// Font size and centre of the number, as fractions of the face height / width.
    size: f32,
    at: (f32, f32),
    weight: u16,
}

impl Ink {
    /// Real indexed decks print the picture a little smaller, so the corners stay free.
    const NORMAL: Ink = Ink { art: 0.9, corner: (0.2, 0.16), size: 0.099, at: (0.092, 0.072), weight: 700 };
    const BOLD: Ink = Ink { art: 0.85, corner: (0.24, 0.19), size: 0.122, at: (0.104, 0.074), weight: 900 };
}

impl CardTextures {
    /// Starts decoding every card, printed as `print` says.
    pub fn start(print: Print) -> CardTextures {
        let (_, rx) = channel();
        let mut t = CardTextures { faces: vec![None; 40], rx, loaded: 0, print };
        t.spawn(print);
        t
    }

    /// Reprints the faces with or without corner indices. The current faces stay on screen
    /// until their replacements are ready.
    pub fn set_print(&mut self, print: Print) {
        if print != self.print {
            self.spawn(print);
        }
    }

    fn spawn(&mut self, print: Print) {
        let (tx, rx) = channel();
        self.rx = rx;
        self.loaded = 0;
        self.print = print;
        let jobs: Vec<(usize, &'static [u8])> = CARD_FILES.iter().enumerate().map(|(i, b)| (i, *b)).collect();
        let jobs = Arc::new(Mutex::new(jobs));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
        for _ in 0..threads {
            let jobs = jobs.clone();
            let tx: Sender<Decoded> = tx.clone();
            std::thread::spawn(move || {
                let opt = print.ink().map(|ink| (svg_options(), ink));
                loop {
                    let job = jobs.lock().ok().and_then(|mut j| j.pop());
                    let Some((slot, bytes)) = job else { break };
                    let Some(img) = decode_face(slot, bytes, opt.as_ref().map(|(o, i)| (o, *i))) else { continue };
                    if tx.send(Decoded { slot, w: img.width(), h: img.height(), rgba: img.into_raw() }).is_err() {
                        break;
                    }
                }
            });
        }
    }

    /// Uploads finished decodes (a few per frame to avoid hitches).
    pub fn poll(&mut self, budget: usize) {
        for _ in 0..budget {
            let Ok(d) = self.rx.try_recv() else { break };
            if let Some(old) = self.faces[d.slot].replace(texture_rgba(d.w, d.h, &d.rgba)) {
                pool::give(old);
            }
            self.loaded += 1;
        }
    }

    pub fn done(&self) -> bool {
        self.loaded >= 40
    }
}

/// Height card faces are kept at (see [`decode_face`]).
const FACE_H: u32 = 700;

/// Decodes card `slot`. With `opt` (the fonts) the face is printed like an indexed deck.
fn decode_face(slot: usize, bytes: &[u8], opt: Option<(&usvg::Options, Ink)>) -> Option<image::RgbaImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
    // The scans are 640×1000; a hand card is about 230 design units tall, ~550 px on a 4K
    // screen. 448×700 keeps them sharp there and saves ~70 MB of texture memory (and makes
    // the indexed print twice as fast).
    let img = if img.height() > FACE_H { img.resize_exact(FACE_H * img.width() / img.height(), FACE_H, image::imageops::FilterType::CatmullRom) } else { img };
    let img = img.to_rgba8();
    match (opt, escova_core::card::Card::from_id(slot as u8)) {
        (Some((opt, ink)), Some(card)) => Some(print_indexed(&img, card.value(), opt, ink)),
        _ => Some(img),
    }
}

/// Prints a face the way indexed Neapolitan decks are printed: the picture slightly smaller on
/// the white card and the value in black ink in the top-left and bottom-right corners (the
/// second one upside down, so the card reads the same both ways).
fn print_indexed(img: &image::RgbaImage, value: u8, opt: &usvg::Options, look: Ink) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = indexed_art(img, look);
    if let Some((bw, _, ink)) = index_ink(w, h, value, opt, look) {
        for (i, src) in ink.chunks_exact(4).enumerate() {
            if src[3] == 0 {
                continue;
            }
            let a = src[3] as f32 / 255.0;
            let (x, y) = (i as u32 % bw, i as u32 / bw);
            // the same corner turned half a turn about the card's center
            for (px, py) in [(x, y), (w - 1 - x, h - 1 - y)] {
                let p = out.get_pixel_mut(px, py);
                for k in 0..3 {
                    p[k] = (src[k] as f32 * a + p[k] as f32 * (1.0 - a)).round() as u8;
                }
            }
        }
    }
    out
}

/// The picture of a face set slightly smaller on the white card.
fn indexed_art(img: &image::RgbaImage, look: Ink) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let aw = (w as f32 * look.art).round() as u32;
    let ah = (h as f32 * look.art).round() as u32;
    let art = image::imageops::resize(img, aw, ah, image::imageops::FilterType::CatmullRom);
    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    image::imageops::overlay(&mut out, &art, ((w - aw) / 2) as i64, ((h - ah) / 2) as i64);
    out
}

/// The top-left index of a `w`×`h` face rendered in its corner box: (box width, box height,
/// straight-alpha RGBA). The bottom-right index is the same box turned half a turn.
fn index_ink(w: u32, h: u32, value: u8, opt: &usvg::Options, look: Ink) -> Option<(u32, u32, Vec<u8>)> {
    let bw = (w as f32 * look.corner.0).round() as u32;
    let bh = (h as f32 * look.corner.1).round() as u32;
    let (wf, hf) = (w as f32, h as f32);
    let size = hf * look.size;
    let (x, y) = (wf * look.at.0, hf * look.at.1 + size * 0.36);
    let weight = look.weight;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{bw}" height="{bh}" viewBox="0 0 {bw} {bh}"><text transform="translate({x} {y}) scale(0.86 1)" font-family="&apos;Source Sans 3&apos;" font-weight="{weight}" font-size="{size}" text-anchor="middle" fill="#1d1916" fill-opacity="0.94">{value}</text></svg>"##
    );
    rasterize(&svg, opt, bw.max(bh)).filter(|&(iw, ih, _)| iw == bw && ih == bh)
}

// ───────────────────────── vector art ─────────────────────────

/// Every piece of vector art the game draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    Icon(Icon),
    Coin,
    Flag([u8; 2]),
    League(u8),
    Venue(u8),
    /// A venue's illustrated region of the Journey map.
    Region(u8),
    /// A cloud of the mist between the Journey's venues, crisp or out of focus.
    Cloud(u8, bool),
    Frame(u16),
    Avatar(u16),
    /// A Journey character's portrait.
    Portrait(u16),
    Back(u16),
    Logo,
}

impl Art {
    pub fn flag(code: &str) -> Option<Art> {
        let b = code.as_bytes();
        (b.len() == 2).then(|| Art::Flag([b[0], b[1]]))
    }

    fn svg(self) -> Option<String> {
        Some(match self {
            Art::Icon(i) => escova_art::icon(i),
            Art::Coin => escova_art::coin(),
            Art::Flag(c) => escova_art::flag(std::str::from_utf8(&c).ok()?)?,
            Art::League(t) => escova_art::league(t),
            Art::Venue(n) => escova_art::venue(n),
            Art::Region(n) => escova_art::journey_region(n),
            Art::Cloud(i, soft) => escova_art::journey::cloud(i, soft),
            Art::Frame(f) => escova_art::frame(f),
            Art::Avatar(a) => escova_art::avatar(a),
            Art::Portrait(a) => escova_art::portrait(a),
            Art::Back(b) => escova_art::card_back(b),
            Art::Logo => escova_art::logo(),
        })
    }

    /// Width / height of the art's viewBox.
    pub fn aspect(self) -> f32 {
        match self {
            Art::Icon(_) | Art::Coin | Art::League(_) | Art::Venue(_) | Art::Frame(_) | Art::Avatar(_) | Art::Portrait(_) => 1.0,
            Art::Flag(_) => 1.5,
            Art::Region(_) => escova_art::journey::REGION_W / escova_art::journey::REGION_H,
            Art::Cloud(..) => escova_art::journey::CLOUD_W / escova_art::journey::CLOUD_H,
            Art::Back(_) => 0.64,
            Art::Logo => 1000.0 / 360.0,
        }
    }
}

struct Raster {
    art: Art,
    px: u32,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

struct Entry {
    tex: Option<Texture2D>,
    px: u32,
    pending: u32,
    /// Frame it was last asked for.
    used: u64,
}

impl Art {
    /// Large art that is let go a moment after it stops being drawn (the Journey's regions
    /// are megabytes each).
    fn expires(self) -> bool {
        matches!(self, Art::Region(_))
    }
}

/// Texture pixels [`ArtCache::poll`] uploads in one frame before leaving the rest for the next.
const UPLOAD_PIXELS: u32 = 1 << 20;

/// Rasterizes SVG art on worker threads and keeps the textures.
pub struct ArtCache {
    map: HashMap<Art, Entry>,
    req: Sender<(Art, u32)>,
    rx: Receiver<Raster>,
    pub in_flight: usize,
    frame: u64,
}

fn svg_options() -> usvg::Options<'static> {
    let mut opt = usvg::Options::default();
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(include_bytes!("../../../assets/fonts/PlayfairDisplay_700Bold.ttf").to_vec());
    db.load_font_data(include_bytes!("../../../assets/fonts/PlayfairDisplay_700Bold_Italic.ttf").to_vec());
    db.load_font_data(include_bytes!("../../../assets/fonts/SourceSans3_700Bold.ttf").to_vec());
    opt.fontdb = Arc::new(db);
    opt
}

/// Renders an SVG to straight-alpha RGBA at a maximum box of `px` pixels on the long side.
pub fn rasterize(svg: &str, opt: &usvg::Options, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    let tree = usvg::Tree::from_str(svg, opt).ok()?;
    let size = tree.size();
    let s = px as f32 / size.width().max(size.height());
    let w = (size.width() * s).round().max(1.0) as u32;
    let h = (size.height() * s).round().max(1.0) as u32;
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pm.as_mut());
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for p in pm.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some((w, h, out))
}

impl ArtCache {
    pub fn new() -> ArtCache {
        let (req_tx, req_rx) = channel::<(Art, u32)>();
        let (tx, rx) = channel();
        let req_rx = Arc::new(Mutex::new(req_rx));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 3);
        for _ in 0..threads {
            let req_rx = req_rx.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                let opt = svg_options();
                loop {
                    let job = req_rx.lock().ok().and_then(|r| r.recv().ok());
                    let Some((art, px)) = job else { break };
                    let Some(svg) = art.svg() else { continue };
                    if let Some((w, h, rgba)) = rasterize(&svg, &opt, px)
                        && tx.send(Raster { art, px, w, h, rgba }).is_err() {
                            break;
                        }
                }
            });
        }
        ArtCache { map: HashMap::new(), req: req_tx, rx, in_flight: 0, frame: 0 }
    }

    /// Bucketed raster size for a display size in physical pixels.
    fn bucket(px: f32) -> u32 {
        let px = px.clamp(16.0, 2048.0);
        // steps of ~19%: 16, 19, 23, ... keeps memory and re-rasterization low
        let step = (px.log2() * 4.0).ceil() / 4.0;
        2f32.powf(step).ceil() as u32
    }

    /// Asks for `art` at a display size of `px` physical pixels (long side).
    pub fn want(&mut self, art: Art, px: f32) {
        let b = Self::bucket(px);
        let e = self.map.entry(art).or_insert(Entry { tex: None, px: 0, pending: 0, used: 0 });
        e.used = self.frame;
        if e.px >= b || e.pending >= b {
            return;
        }
        e.pending = b;
        self.in_flight += 1;
        let _ = self.req.send((art, b));
    }

    /// Returns the best texture available for `art` (requesting a sharper one if needed).
    pub fn get(&mut self, art: Art, px: f32) -> Option<&Texture2D> {
        self.want(art, px);
        self.map.get(&art).and_then(|e| e.tex.as_ref())
    }

    /// Uploads finished rasters: at most `budget` of them, and past the first, no more than
    /// [`UPLOAD_PIXELS`] in one frame (uploading and mipmapping a large texture costs the frame
    /// it happens in; on a big screen the art is rasterized bigger).
    pub fn poll(&mut self, budget: usize) {
        self.frame += 1;
        if self.frame.is_multiple_of(30) {
            let now = self.frame;
            self.map.retain(|art, e| {
                let keep = !art.expires() || now - e.used < 90 || e.pending > 0;
                if !keep && let Some(t) = e.tex.take() {
                    pool::give(t);
                }
                keep
            });
        }
        let mut pixels = 0;
        for _ in 0..budget {
            if pixels >= UPLOAD_PIXELS {
                break;
            }
            let Ok(r) = self.rx.try_recv() else { break };
            pixels += r.w * r.h;
            self.in_flight = self.in_flight.saturating_sub(1);
            let used = self.frame;
            let e = self.map.entry(r.art).or_insert(Entry { tex: None, px: 0, pending: 0, used });
            if r.px >= e.px {
                let tex = if matches!(r.art, Art::Region(_)) { texture_rgba_flat(r.w, r.h, &r.rgba) } else { texture_rgba(r.w, r.h, &r.rgba) };
                if let Some(old) = e.tex.replace(tex) {
                    pool::give(old);
                }
                e.px = r.px;
            }
            if e.pending <= r.px {
                e.pending = 0;
            }
        }
    }

    /// Draws `art` centered at (cx, cy), `h` design units tall (width from the aspect).
    pub fn draw(&mut self, g: &mut Gfx, art: Art, cx: f32, cy: f32, h: f32, tint: Color) {
        self.draw_rot(g, art, cx, cy, h, 0.0, tint);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rot(&mut self, g: &mut Gfx, art: Art, cx: f32, cy: f32, h: f32, rot: f32, tint: Color) {
        let w = h * art.aspect();
        let px = g.len(w.max(h)) * g.dpi;
        if let Some(t) = self.get(art, px) {
            let t = t.clone();
            g.image_rot(&t, cx, cy, w, h, rot, tint);
        }
    }

    /// Draws art fitted inside a square of side `size` (keeping aspect).
    pub fn draw_fit(&mut self, g: &mut Gfx, art: Art, cx: f32, cy: f32, size: f32, tint: Color) {
        let a = art.aspect();
        let h = if a > 1.0 { size / a } else { size };
        self.draw(g, art, cx, cy, h, tint);
    }
}

/// Window / taskbar icon rendered from the vector app icon.
pub fn window_icon() -> Option<macroquad::miniquad::conf::Icon> {
    let opt = usvg::Options::default();
    let full = escova_art::app_icon();
    let tiny = escova_art::app_icon_small();
    let px = |svg: &str, n: u32| rasterize(svg, &opt, n).map(|(_, _, d)| d);
    let small: [u8; 16 * 16 * 4] = px(&tiny, 16)?.try_into().ok()?;
    let medium: [u8; 32 * 32 * 4] = px(&tiny, 32)?.try_into().ok()?;
    let big: [u8; 64 * 64 * 4] = px(&full, 64)?.try_into().ok()?;
    Some(macroquad::miniquad::conf::Icon { small, medium, big })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The corner numbers render (the font is found) and land on blank paper on every card:
    /// no part of the picture lies under them or within a few pixels of them.
    #[test]
    fn indices_print_on_blank_corners() {
        let opt = svg_options();
        for look in [Ink::NORMAL, Ink::BOLD] {
            corners_are_blank(&opt, look);
        }
    }

    fn corners_are_blank(opt: &usvg::Options, look: Ink) {
        let mut sheet = std::env::var("ESCOVA_CARD_SHEET").ok().map(|_| image::RgbaImage::from_pixel(10 * 256 + 110, 4 * 400 + 50, image::Rgba([26, 92, 67, 255])));
        for (slot, bytes) in CARD_FILES.iter().enumerate() {
            let card = escova_core::card::Card::from_id(slot as u8).unwrap();
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).unwrap().to_rgba8();
            let (w, h) = img.dimensions();
            let (bw, bh, ink) = index_ink(w, h, card.value(), opt, look).expect("index box");
            let inked = ink.chunks_exact(4).filter(|p| p[3] > 128).count();
            assert!(inked > 200, "card {slot}: the index did not render ({inked} px)");
            // the ink stays inside its box: its edges are blank
            for (i, p) in ink.chunks_exact(4).enumerate() {
                let (x, y) = (i as u32 % bw, i as u32 / bw);
                if x == 0 || y == 0 || x == bw - 1 || y == bh - 1 {
                    assert!(p[3] < 8, "card {slot}: the index is cut by its box at ({x}, {y})");
                }
            }
            let art = indexed_art(&img, look);
            let pad = 6i32;
            for (i, p) in ink.chunks_exact(4).enumerate() {
                if p[3] < 40 {
                    continue;
                }
                let (bx, by) = ((i as u32 % bw) as i32, (i as u32 / bw) as i32);
                for (x, y) in [(bx, by), (w as i32 - 1 - bx, h as i32 - 1 - by)] {
                    for (dx, dy) in [(-pad, 0), (pad, 0), (0, -pad), (0, pad), (0, 0)] {
                        let (px, py) = ((x + dx).clamp(0, w as i32 - 1) as u32, (y + dy).clamp(0, h as i32 - 1) as u32);
                        let q = art.get_pixel(px, py);
                        let lum = (q[0] as u32 + q[1] as u32 + q[2] as u32) / 3;
                        assert!(lum > 200, "card {slot}: the index at ({x}, {y}) touches the picture");
                    }
                }
            }
            if let Some(sheet) = sheet.as_mut() {
                let face = image::imageops::resize(&print_indexed(&img, card.value(), opt, look), 256, 400, image::imageops::FilterType::Triangle);
                image::imageops::overlay(sheet, &face, 10 + (slot % 10) as i64 * 266, 10 + (slot / 10) as i64 * 410);
            }
        }
        if let (Some(sheet), Ok(path)) = (sheet, std::env::var("ESCOVA_CARD_SHEET")) {
            sheet.save(path.replace(".png", &format!("_{}.png", look.weight))).unwrap();
        }
    }
}
