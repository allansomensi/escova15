//! Textures: card faces (decoded in background threads, mipmapped) and the vector art cache
//! (SVG rasterized on worker threads at the exact pixel size needed).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use escova_art::Icon;
use macroquad::miniquad::{FilterMode as MqFilter, MipmapFilterMode};
use macroquad::prelude::*;
use resvg::{tiny_skia, usvg};

use crate::gfx::Gfx;

/// The ten scans of a suit of a deck in `assets/`, ace to king.
macro_rules! suit {
    ($dir:literal, $suit:literal) => {
        [
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_01.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_02.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_03.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_04.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_05.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_06.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_07.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_08.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_09.jpg")),
            include_bytes!(concat!("../../../assets/", $dir, "/", $suit, "_10.jpg")),
        ]
    };
}

/// The scans of a deck in `assets/`: its four suits, coins, cups, swords and clubs.
macro_rules! scans {
    ($dir:literal) => {
        [suit!($dir, "coins"), suit!($dir, "cups"), suit!($dir, "swords"), suit!($dir, "clubs")]
    };
}

/// The forty scans a deck is printed from, by suit and rank.
type Scans = [[&'static [u8]; 10]; 4];

/// Every scanned deck, by name: the Neapolitan pattern, the Spanish one as printed in 1860
/// and in 1878, an Italian pack of 1827, the Spanish pattern as printed in Burgos, in Cádiz
/// and in Igualada, and an Italian pack of Bologna (the CREDITS.txt beside each says where
/// they come from).
const SCANS: [(&str, Scans); 8] = [
    ("neapolitan", scans!("cards")),
    ("spanish 1860", scans!("decks/spanish_1860")),
    ("spanish 1878", scans!("decks/spanish_1878")),
    ("italian 1827", scans!("decks/italian_1827")),
    ("spanish burgos", scans!("decks/spanish_burgos")),
    ("spanish cadiz", scans!("decks/spanish_cadiz")),
    ("spanish igualada", scans!("decks/spanish_igualada")),
    ("italian bologna", scans!("decks/italian_bologna")),
];

/// The scans `deck` is printed from (see [`crate::data::DECKS`]); the drawn decks have none
/// and never ask.
fn scans_of(deck: u16) -> &'static Scans {
    match deck {
        5 => &SCANS[1].1,
        6 => &SCANS[2].1,
        7 => &SCANS[3].1,
        8 => &SCANS[4].1,
        9 => &SCANS[5].1,
        10 => &SCANS[6].1,
        11 => &SCANS[7].1,
        _ => &SCANS[0].1,
    }
}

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
    /// The deck in play (see [`crate::data::DECKS`]).
    deck: u16,
    /// The decks whose courts are numbered 10, 11 and 12 (see
    /// [`crate::save::Profile::spanish_decks`]).
    spanish: BTreeSet<u16>,
    /// Small faces of any deck, for the collection, printed as the deck would be in play:
    /// made when first asked for, and again when the print or the deck's numbering changes
    /// (the ones on screen stay until then).
    previews: HashMap<(u16, u8), Texture2D>,
    asked: HashSet<(u16, u8)>,
    preview_tx: Sender<Small>,
    preview_rx: Receiver<(Small, Decoded)>,
}

/// A small face to make: of which deck and card, printed how, its courts numbered the
/// Spanish way or not.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Small {
    deck: u16,
    slot: u8,
    print: Print,
    spanish: bool,
}

/// Height of the collection's small faces.
const PREVIEW_H: u32 = 300;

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

    fn ink(self) -> Ink {
        match self {
            Print::Plain => Ink::PLAIN,
            Print::Indexed => Ink::INDEXED,
            Print::Bold => Ink::BOLD,
        }
    }
}

/// How the scans are printed: see [`escova_art::decks::ScanPrint`].
type Ink = escova_art::decks::ScanPrint;

impl CardTextures {
    /// Starts making every card of `deck`, printed as `print` says; the decks in `spanish`
    /// number their courts 10, 11 and 12.
    pub fn start(print: Print, deck: u16, spanish: BTreeSet<u16>) -> CardTextures {
        let (_, rx) = channel();
        let (preview_tx, jobs) = channel::<Small>();
        let (done, preview_rx) = channel();
        std::thread::spawn(move || {
            let opt = svg_options();
            while let Ok(job) = jobs.recv() {
                let Some(img) = make_face(job.deck, job.slot as usize, &opt, job.print, job.spanish, PREVIEW_H) else { continue };
                if done.send((job, Decoded { slot: job.slot as usize, w: img.width(), h: img.height(), rgba: img.into_raw() })).is_err() {
                    break;
                }
            }
        });
        let mut t = CardTextures { faces: vec![None; 40], rx, loaded: 0, print, deck, spanish, previews: HashMap::new(), asked: HashSet::new(), preview_tx, preview_rx };
        t.spawn();
        t
    }

    /// Reprints the faces with or without corner indices. The current faces stay on screen
    /// until their replacements are ready.
    pub fn set_print(&mut self, print: Print) {
        if print != self.print {
            self.print = print;
            self.asked.clear();
            self.spawn();
        }
    }

    /// Numbers the courts of `deck` the Spanish way, 10, 11 and 12, or by what they are
    /// worth. Its faces stay until the new ones are ready.
    pub fn set_spanish(&mut self, deck: u16, spanish: bool) {
        let changed = if spanish { self.spanish.insert(deck) } else { self.spanish.remove(&deck) };
        if changed {
            self.asked.retain(|&(d, _)| d != deck);
            if deck == self.deck {
                self.spawn();
            }
        }
    }

    /// Changes the deck in play. The current faces stay until the new ones are ready.
    pub fn set_deck(&mut self, deck: u16) {
        if deck != self.deck {
            self.deck = deck;
            self.spawn();
        }
    }

    fn spawn(&mut self) {
        let (tx, rx) = channel();
        self.rx = rx;
        self.loaded = 0;
        let (print, deck) = (self.print, self.deck);
        let spanish = self.spanish.contains(&deck);
        let jobs: Vec<usize> = (0..40).collect();
        let jobs = Arc::new(Mutex::new(jobs));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
        for _ in 0..threads {
            let jobs = jobs.clone();
            let tx: Sender<Decoded> = tx.clone();
            std::thread::spawn(move || {
                let opt = svg_options();
                loop {
                    let job = jobs.lock().ok().and_then(|mut j| j.pop());
                    let Some(slot) = job else { break };
                    let Some(img) = make_face(deck, slot, &opt, print, spanish, FACE_H) else { continue };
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
        for _ in 0..budget * 2 {
            let Ok((job, d)) = self.preview_rx.try_recv() else { break };
            // (one asked for before the print or the numbering changed is out of date)
            if job != self.small(job.deck, job.slot) {
                continue;
            }
            if let Some(old) = self.previews.insert((job.deck, job.slot), texture_rgba(d.w, d.h, &d.rgba)) {
                pool::give(old);
            }
        }
    }

    /// The small face of `deck` to show now.
    fn small(&self, deck: u16, slot: u8) -> Small {
        Small { deck, slot, print: self.print, spanish: self.spanish.contains(&deck) }
    }

    /// A small face of any deck, once it is made (asking starts it).
    pub fn preview(&mut self, deck: u16, slot: u8) -> Option<Texture2D> {
        if slot < 40 && self.asked.insert((deck, slot)) {
            let _ = self.preview_tx.send(self.small(deck, slot));
        }
        self.previews.get(&(deck, slot)).cloned()
    }

    pub fn done(&self) -> bool {
        self.loaded >= 40
    }
}

/// Face `slot` of `deck`, `height` pixels tall: a scan (as it is, or aged) or a drawn face,
/// its courts numbered the `spanish` way (10, 11 and 12) or by what they are worth.
fn make_face(deck: u16, slot: usize, opt: &usvg::Options, print: Print, spanish: bool, height: u32) -> Option<image::RgbaImage> {
    use escova_art::decks::Drawn;
    let card = escova_core::card::Card::from_id(slot as u8)?;
    let drawn = match deck {
        2 => Some(Drawn::French),
        3 => Some(Drawn::Modern),
        4 => Some(Drawn::Gold),
        _ => None,
    };
    if let Some(d) = drawn {
        // drawn decks carry their own indices
        let svg = escova_art::decks::face(d, slot / 10, card.value(), spanish);
        let (w, h, rgba) = rasterize(&svg, opt, height)?;
        return image::RgbaImage::from_raw(w, h, rgba);
    }
    let img = decode_face(scans_of(deck).get(slot / 10)?.get(slot % 10)?, height)?;
    // 10, 11 and 12 are told by their numbers alone: those are always printed
    let ink = if spanish && print == Print::Plain { Ink::INDEXED } else { print.ink() };
    let img = print_classic(&img, slot / 10, escova_art::decks::number(card.value(), spanish), opt, ink);
    // the old deck ages as a whole: paper, frame and numbers alike
    Some(if deck == 1 { aged(img, slot as u32) } else { img })
}

/// A scan as an old, much played card: yellowed paper, faded ink, worn darker edges.
fn aged(mut img: image::RgbaImage, seed: u32) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let (wf, hf) = (w as f32, h as f32);
    let mut rng = escova_core::card::Rng::new(0xA6ED_0000 + seed as u64);
    // a few foxing spots per card
    let spots: Vec<(f32, f32, f32)> = (0..7).map(|_| (rng.below(w as usize) as f32, rng.below(h as usize) as f32, 6.0 + rng.below(22) as f32)).collect();
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        let l = 0.3 * r + 0.59 * g + 0.11 * b;
        // faded towards sepia, on yellowed paper
        let (r, g, b) = (r * 0.62 + l * 0.38, g * 0.62 + l * 0.36, b * 0.6 + l * 0.3);
        let (mut r, mut g, mut b) = (r * 0.97 + 6.0, g * 0.9 + 4.0, b * 0.74 + 2.0);
        // worn edges
        let (dx, dy) = ((x as f32 / wf - 0.5).abs() * 2.0, (y as f32 / hf - 0.5).abs() * 2.0);
        let edge = dx.max(dy).powi(6) * 0.3 + (dx * dx + dy * dy).min(2.0) * 0.05;
        let mut dark = 1.0 - edge;
        for &(sx, sy, sr) in &spots {
            let d = ((x as f32 - sx).powi(2) + (y as f32 - sy).powi(2)).sqrt() / sr;
            if d < 1.0 {
                dark -= (1.0 - d).powi(2) * 0.07;
            }
        }
        r *= dark;
        g *= dark * 0.99;
        b *= dark * 0.96;
        p[0] = r.clamp(0.0, 255.0) as u8;
        p[1] = g.clamp(0.0, 255.0) as u8;
        p[2] = b.clamp(0.0, 255.0) as u8;
    }
    img
}

/// Height card faces are kept at (see [`decode_face`]).
const FACE_H: u32 = 700;

/// Decodes a scan at `height` pixels.
fn decode_face(bytes: &[u8], height: u32) -> Option<image::RgbaImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
    // The scans are 640×1000; a hand card is about 230 design units tall, ~550 px on a 4K
    // screen. 448×700 keeps them sharp there and saves ~70 MB of texture memory.
    let img = if img.height() > height { img.resize_exact(height * img.width() / img.height(), height, image::imageops::FilterType::CatmullRom) } else { img };
    Some(img.to_rgba8())
}

/// Prints a scan the classic way (see [`Ink`]): the picture a little smaller on the white
/// card, the frame with its suit breaks, and the card's `number` (see
/// [`escova_art::decks::number`]).
fn print_classic(img: &image::RgbaImage, suit: usize, number: u8, opt: &usvg::Options, look: Ink) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = classic_art(img, look, escova_art::decks::as_laid(suit, number));
    let svg = escova_art::decks::scan_overlay(w, h, suit, number, look);
    if let Some((iw, ih, ink)) = rasterize(&svg, opt, w.max(h))
        && (iw, ih) == (w, h)
    {
        for (src, p) in ink.chunks_exact(4).zip(out.pixels_mut()) {
            if src[3] == 0 {
                continue;
            }
            let a = src[3] as f32 / 255.0;
            for k in 0..3 {
                p[k] = (src[k] as f32 * a + p[k] as f32 * (1.0 - a)).round() as u8;
            }
        }
    }
    out
}

/// The picture of a face set smaller on the white card, in the middle; `as_laid` for one that
/// stands where it should on its canvas (see [`escova_art::decks::as_laid`]).
fn classic_art(img: &image::RgbaImage, look: Ink, as_laid: bool) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let aw = (w as f32 * look.art).round() as u32;
    let ah = (h as f32 * look.art).round() as u32;
    let art = image::imageops::resize(img, aw, ah, image::imageops::FilterType::CatmullRom);
    // centred by the picture itself, not by the scan around it
    let (dx, dy) = if as_laid { (0.0, 0.0) } else { escova_art::decks::scan_offset(art.as_raw(), aw, ah) };
    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    image::imageops::overlay(&mut out, &art, ((w - aw) as f32 / 2.0 + dx).round() as i64, ((h - ah) as f32 / 2.0 + dy).round() as i64);
    out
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

    /// Whether some texture of `art` is ready (without asking for one).
    pub fn has(&self, art: Art) -> bool {
        self.map.get(&art).is_some_and(|e| e.tex.is_some())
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
    use escova_art::decks::{scan_frame, scan_numbers, FRAME_AT, FRAME_RULE, H as FACE_HU, W as FACE_W};

    /// `body` (face units) as an SVG document of `w`×`h` pixels.
    fn face_doc(w: u32, h: u32, body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {FACE_W} {FACE_HU}" preserveAspectRatio="none">{body}</svg>"#)
    }

    /// Every scanned face of every deck printed the classic way, in every print and with
    /// either numbering of the courts: the numbers render, all at one size and place, clear
    /// of the frame; the picture stays clear of the numbers and of the frame.
    #[test]
    fn classic_print_is_clean() {
        let opt = svg_options();
        for (deck, scans) in &SCANS {
            for (name, look) in [("plain", Ink::PLAIN), ("indexed", Ink::INDEXED), ("bold", Ink::BOLD)] {
                check_print(&opt, scans, false, &format!("{deck}, {name}"), look);
                if look.size > 0.0 {
                    check_print(&opt, scans, true, &format!("{deck}, {name}, 10 to 12"), look);
                }
            }
        }
    }

    /// Pixels of a straight-alpha RGBA buffer `w` wide with alpha above `min`.
    fn inked(rgba: &[u8], w: u32, min: u8) -> Vec<(i32, i32)> {
        rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > min).map(|(i, _)| ((i as u32 % w) as i32, (i as u32 / w) as i32)).collect()
    }

    fn check_print(opt: &usvg::Options, scans: &Scans, spanish: bool, name: &str, look: Ink) {
        let mut sheet = std::env::var("ESCOVA_CARD_SHEET").ok().map(|_| image::RgbaImage::from_pixel(10 * 256 + 110, 4 * 400 + 50, image::Rgba([26, 92, 67, 255])));
        let px = FACE_H as f32 / FACE_HU;
        // the inside of the frame, in pixels
        let inner = ((FRAME_AT + FRAME_RULE / 2.0) * px) as i32;
        let mut boxes = Vec::new();
        for (slot, bytes) in scans.iter().flatten().enumerate() {
            let number = escova_art::decks::number(escova_core::card::Card::from_id(slot as u8).unwrap().value(), spanish);
            let img = decode_face(bytes, FACE_H).unwrap();
            let (w, h) = img.dimensions();
            assert_eq!((w, h), (FACE_W as u32, FACE_HU as u32), "card {slot}: the scan is not 640×1000");
            let as_laid = escova_art::decks::as_laid(slot / 10, number);
            let art = classic_art(&img, look, as_laid);
            let blank = |x: i32, y: i32| {
                let q = art.get_pixel(x.clamp(0, w as i32 - 1) as u32, y.clamp(0, h as i32 - 1) as u32);
                (q[0] as u32 + q[1] as u32 + q[2] as u32) / 3 > 200
            };
            // the picture sits in the middle of the card; where its pips do, a guard or a
            // speck may reach farther on one side
            let most = if as_laid { 24.0 } else { 1.0 };
            let (dx, dy) = escova_art::decks::scan_offset(art.as_raw(), w, h);
            assert!(dx.abs() <= most && dy.abs() <= most, "{name}: card {slot}: the picture is off centre by ({dx}, {dy})");
            // the picture keeps clear of the frame
            let pad = 8;
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let near = x < inner + pad || y < inner + pad || x >= w as i32 - inner - pad || y >= h as i32 - inner - pad;
                    if near {
                        assert!(blank(x, y), "{name}: card {slot}: the picture reaches the frame at ({x}, {y})");
                    }
                }
            }
            if look.size > 0.0 {
                let (_, _, ink) = rasterize(&face_doc(w, h, &scan_numbers(number, look)), opt, h).expect("numbers");
                let all = inked(&ink, w, 40);
                assert!(all.len() > 400, "{name}: card {slot}: the numbers did not render ({} px)", all.len());
                // the top-left number: its box, clear of the frame
                let top: Vec<_> = all.iter().filter(|&&(_, y)| y < h as i32 / 2).collect();
                let (x0, x1) = (top.iter().map(|p| p.0).min().unwrap(), top.iter().map(|p| p.0).max().unwrap());
                let (y0, y1) = (top.iter().map(|p| p.1).min().unwrap(), top.iter().map(|p| p.1).max().unwrap());
                assert!(x0 >= inner + 7 && y0 >= inner + 7, "{name}: card {slot}: the number comes within {} px of the frame", (x0 - inner).min(y0 - inner));
                // "10", the widest, has as much paper to its left as above it
                if number == 10 {
                    assert!(((x0 - inner) - (y0 - inner)).abs() <= 2, "{name}: \"10\" stands {} px from the left rule and {} px from the top one", x0 - inner, y0 - inner);
                }
                boxes.push((number, x0, x1, y0, y1));
                // and clear of the picture
                let pad = 6;
                for &(x, y) in &all {
                    for (dx, dy) in [(-pad, 0), (pad, 0), (0, -pad), (0, pad), (0, 0)] {
                        assert!(blank(x + dx, y + dy), "{name}: card {slot}: the number at ({x}, {y}) touches the picture");
                    }
                }
            }
            if let Some(sheet) = sheet.as_mut() {
                let face = image::imageops::resize(&print_classic(&img, slot / 10, number, opt, look), 256, 400, image::imageops::FilterType::Triangle);
                image::imageops::overlay(sheet, &face, 10 + (slot % 10) as i64 * 266, 10 + (slot / 10) as i64 * 410);
            }
        }
        if !boxes.is_empty() {
            // one size and one place for every value: the same height and baseline, the same
            // centre
            let (hmin, hmax) = boxes.iter().fold((i32::MAX, 0), |(a, b), &(_, _, _, y0, y1)| (a.min(y1 - y0), b.max(y1 - y0)));
            assert!(hmax - hmin <= 2, "{name}: number heights run from {hmin} to {hmax} px");
            let base: Vec<i32> = boxes.iter().map(|b| b.4).collect();
            assert!(base.iter().max().unwrap() - base.iter().min().unwrap() <= 2, "{name}: the numbers do not share a baseline");
            let mid: Vec<i32> = boxes.iter().map(|b| b.1 + b.2).collect();
            // (sums of both edges: 2 is a centre within 1 px)
            assert!(mid.iter().max().unwrap() - mid.iter().min().unwrap() <= 2, "{name}: the numbers are not centred alike: {boxes:?}");
        }
        if let (Some(sheet), Ok(path)) = (sheet, std::env::var("ESCOVA_CARD_SHEET")) {
            sheet.save(path.replace(".png", &format!("_{}.png", name.replace(", ", "_").replace(' ', "_")))).unwrap();
        }
    }

    /// The three swords of every deck stand evenly, the middle one on the middle of the card,
    /// whichever side their guards bow to.
    #[test]
    fn three_swords_stand_evenly() {
        for (deck, scans) in &SCANS {
            let img = decode_face(&scans[2][2], FACE_H).unwrap();
            let art = classic_art(&img, Ink::PLAIN, true);
            let (w, h) = art.dimensions();
            // the middles of the three blades, on the rows that cross nothing else
            let mut rows: Vec<[f32; 3]> = Vec::new();
            for y in h * 3 / 10..h * 7 / 10 {
                let mut runs: Vec<(u32, u32)> = Vec::new();
                for x in (0..w).filter(|&x| art.get_pixel(x, y).0[..3].iter().any(|&c| c < 215)) {
                    match runs.last_mut() {
                        Some(r) if x - r.1 <= 24 => r.1 = x,
                        _ => runs.push((x, x)),
                    }
                }
                // blades, not guards or ribbons
                if runs.len() == 3 && runs.iter().all(|r| (12..=48).contains(&(r.1 - r.0))) {
                    rows.push([0, 1, 2].map(|i| (runs[i].0 + runs[i].1) as f32 / 2.0));
                }
            }
            assert!(rows.len() > 20, "{deck}: only {} rows cross three blades", rows.len());
            let at = [0, 1, 2].map(|i| {
                let mut v: Vec<f32> = rows.iter().map(|r| r[i]).collect();
                v.sort_by(f32::total_cmp);
                v[v.len() / 2]
            });
            let (middle, gaps) = ((w as f32 - 1.0) / 2.0, (at[1] - at[0], at[2] - at[1]));
            // the swords of Naples and Bologna are tied by a ribbon, and stand as they were drawn
            let slack = if matches!(*deck, "neapolitan" | "italian bologna") { 6.0 } else { 2.5 };
            assert!((at[1] - middle).abs() <= slack && (gaps.0 - gaps.1).abs() <= slack, "{deck}: the blades stand at {at:?}, the middle of the card at {middle}");
        }
    }

    /// The frame's breaks tell the suit: none for coins, then one, two and three.
    #[test]
    fn frames_break_by_suit() {
        let opt = svg_options();
        for suit in 0..4 {
            let (w, h, ink) = rasterize(&face_doc(448, 700, &scan_frame(suit)), &opt, 700).unwrap();
            // walk the top rule and count the gaps
            let y = FRAME_AT as u32;
            let on: Vec<bool> = (FRAME_AT as u32..w - FRAME_AT as u32).map(|x| ink[((y * w + x) * 4 + 3) as usize] > 128).collect();
            let gaps = on.windows(2).filter(|p| p[0] && !p[1]).count();
            assert_eq!(gaps, suit, "suit {suit}: {gaps} breaks in the top rule");
            // the sides are whole
            let x = FRAME_AT as u32;
            assert!((FRAME_AT as u32..h - FRAME_AT as u32).all(|y| ink[((y * w + x) * 4 + 3) as usize] > 128), "suit {suit}: the left rule is broken");
        }
    }
}

#[cfg(test)]
mod deck_dump {
    use super::*;

    /// `ESCOVA_DECK_DUMP=dir cargo test -p escova15 deck_dump -- --ignored` writes a sheet of
    /// each deck's faces, to look at them: as they are, and with the courts numbered 10, 11
    /// and 12.
    #[test]
    #[ignore]
    fn deck_dump() {
        let Ok(dir) = std::env::var("ESCOVA_DECK_DUMP") else { return };
        let opt = svg_options();
        for (deck, spanish) in (0..crate::data::DECKS.len() as u16).flat_map(|d| [(d, false), (d, true)]) {
            let slots = [0usize, 6, 7, 8, 9, 14, 17, 22, 28, 30, 36, 39];
            let (w, h) = (224u32, 350u32);
            let mut sheet = image::RgbaImage::from_pixel(w * 6 + 70, h * 2 + 30, image::Rgba([40, 90, 70, 255]));
            for (k, &s) in slots.iter().enumerate() {
                let img = make_face(deck, s, &opt, Print::Plain, spanish, h).expect("face");
                image::imageops::overlay(&mut sheet, &img, (10 + (k as u32 % 6) * (w + 10)) as i64, (10 + (k as u32 / 6) * (h + 10)) as i64);
            }
            sheet.save(format!("{dir}/deck_{deck}{}.png", if spanish { "_10_11_12" } else { "" })).unwrap();
        }
    }
}
