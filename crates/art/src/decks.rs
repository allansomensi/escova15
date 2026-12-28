//! Card faces of the decks drawn here (the Neapolitan deck is a set of scans kept by the
//! game): the French deck, the French-suited deck of Brazilian tables; the same deck in gold
//! on black; and a spare modern deck of large numerals.
//!
//! Suits map the way Brazilian players map them: coins are diamonds, cups are hearts,
//! swords are spades, clubs are clubs. With French suits the queen is worth 8, the jack 9
//! and the king 10.

use crate::kit::f;

/// Width and height of a face.
pub const W: f32 = 448.0;
pub const H: f32 = 700.0;

/// The decks drawn here, by look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    French,
    Gold,
    Modern,
}

struct Theme {
    paper: &'static str,
    paper_edge: &'static str,
    /// Ink of diamonds and hearts, then of spades and clubs.
    red: &'static str,
    black: &'static str,
    /// The frame of the court cards and the thin line around the face.
    line: &'static str,
}

const FRENCH: Theme = Theme { paper: "#fdfbf5", paper_edge: "#efe9da", red: "#c3202c", black: "#1b1714", line: "#1b1714" };
const GOLD: Theme = Theme { paper: "#17120d", paper_edge: "#0d0a07", red: "#e9a383", black: "#e9cf8a", line: "#c9a24a" };

/// Suit outlines around the origin, about 100 units tall.
fn suit_path(suit: usize) -> &'static str {
    match suit {
        // diamonds
        0 => "M0 -50Q13 -22 35 0Q13 22 0 50Q-13 22 -35 0Q-13 -22 0 -50Z",
        // hearts
        1 => "M0 44C-18 26 -46 6 -46 -18C-46 -36 -34 -46 -22 -46C-11 -46 -3 -39 0 -30C3 -39 11 -46 22 -46C34 -46 46 -36 46 -18C46 6 18 26 0 44Z",
        // spades
        2 => "M0 -48C18 -28 46 -10 46 12C46 27 35 35 24 35C14 35 6 30 2 22C4 34 9 43 18 48L-18 48C-9 43 -4 34 -2 22C-6 30 -14 35 -24 35C-35 35 -46 27 -46 12C-46 -10 -18 -28 0 -48Z",
        // clubs
        _ => "M0 -48A19 19 0 0 1 16 -19A19 19 0 1 1 3 14C5 30 10 42 18 48L-18 48C-10 42 -5 30 -3 14A19 19 0 1 1 -16 -19A19 19 0 0 1 0 -48Z",
    }
}

fn is_red(suit: usize) -> bool {
    suit < 2
}

/// What a French-suited card of `value` shows in its corner.
fn index(value: u8) -> &'static str {
    match value {
        1 => "A",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        6 => "6",
        7 => "7",
        8 => "Q",
        9 => "J",
        _ => "K",
    }
}

fn pip(suit: usize, x: f32, y: f32, scale: f32, flip: bool, fill: &str) -> String {
    let rot = if flip { " rotate(180)" } else { "" };
    format!(r#"<path transform="translate({} {}){rot} scale({})" d="{}" fill="{fill}"/>"#, f(x), f(y), f(scale), suit_path(suit))
}

/// Where the pips of a number card go: (column -1..1, row 0..1 from top to bottom).
fn layout(value: u8) -> &'static [(f32, f32)] {
    match value {
        2 => &[(0.0, 0.0), (0.0, 1.0)],
        3 => &[(0.0, 0.0), (0.0, 0.5), (0.0, 1.0)],
        4 => &[(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
        5 => &[(-1.0, 0.0), (1.0, 0.0), (0.0, 0.5), (-1.0, 1.0), (1.0, 1.0)],
        6 => &[(-1.0, 0.0), (1.0, 0.0), (-1.0, 0.5), (1.0, 0.5), (-1.0, 1.0), (1.0, 1.0)],
        7 => &[(-1.0, 0.0), (1.0, 0.0), (0.0, 0.25), (-1.0, 0.5), (1.0, 0.5), (-1.0, 1.0), (1.0, 1.0)],
        _ => &[(0.0, 0.5)],
    }
}

/// Corner numbers and letters: the same face, size and place on every deck, scans included
/// (the game prints those the same way). Source Sans 3 has lining figures, all one height.
const INDEX_FONT: &str = "font-family=\"'Source Sans 3'\" font-weight=\"700\"";
const INDEX_SIZE: f32 = 66.0;
const INDEX_SQUEEZE: f32 = 0.86;
/// Centre and baseline of the top-left index: "10", the widest label, then has 12 units of
/// blank paper both to its left and above it, inside a frame whose inner edge is 23.5 units
/// from the edge of the card (the scanned deck's). The small pip goes under it.
const INDEX_AT: (f32, f32) = (62.5, 78.0);
const INDEX_PIP_Y: f32 = 114.0;

/// How far the ink of a label sits right of the middle of its advance, per unit of font size
/// (Source Sans 3 Bold). Labels are centred by their ink, so "1", "10" and "K" all stand on
/// the same axis.
fn ink_centre(label: &str) -> f32 {
    match label {
        "1" => 0.008,
        "2" => -0.0055,
        "3" => -0.0135,
        "4" => -0.0025,
        "5" => -0.0125,
        "6" => 0.0025,
        "7" | "8" => 0.001,
        "9" => -0.004,
        "10" => 0.0165,
        "11" => 0.008,
        "12" => 0.013,
        "A" => -0.0005,
        "Q" => 0.017,
        "J" => -0.028,
        "K" => 0.0415,
        _ => 0.0,
    }
}

/// A corner label (a number or a letter), condensed a little so "10" stays compact, its ink
/// centred on `x` with its baseline on `y`.
fn index_text(x: f32, y: f32, size: f32, label: &str, ink: &str) -> String {
    let x = x - ink_centre(label) * size * INDEX_SQUEEZE;
    format!(
        r#"<text transform="translate({} {}) scale({INDEX_SQUEEZE} 1)" {INDEX_FONT} font-size="{}" text-anchor="middle" fill="{ink}">{label}</text>"#,
        f(x),
        f(y),
        f(size)
    )
}

/// The corner index, drawn twice: upright in the top-left and turned in the bottom-right.
fn corners(suit: usize, label: &str, ink: &str) -> String {
    let (x, y) = INDEX_AT;
    let one = format!("{}{}", index_text(x, y, INDEX_SIZE, label, ink), pip(suit, x, INDEX_PIP_Y, 0.36, false, ink));
    format!(r#"{one}<g transform="rotate(180 {} {})">{one}</g>"#, f(W / 2.0), f(H / 2.0))
}

// ───────────────────────── the scanned deck's print ─────────────────────────

/// How the scanned (Neapolitan) faces are printed, the classic way: the picture inside a
/// fine frame whose top and bottom rules are broken once for cups, twice for swords and three
/// times for clubs (coins keep them whole), and the value in the top-left and bottom-right
/// corners inside the frame, at the place and size of the drawn decks' indices.
///
/// Lengths are in units of a face (`W`×`H`: the scans' 640×1000 at the faces' height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScanPrint {
    /// Scale of the picture on the card: the largest at which no picture of the deck comes
    /// near the frame or the numbers (the game's tests check every face).
    pub art: f32,
    /// Font size of the numbers (0: no numbers) and the centre and baseline of the top-left
    /// one. The place fits "10", the widest value, so every value sits at the same place and
    /// at the same size.
    pub size: f32,
    pub at: (f32, f32),
    /// Extra weight: an outline of the number in its own ink.
    pub stroke: f32,
}

impl ScanPrint {
    /// The frame alone.
    pub const PLAIN: ScanPrint = ScanPrint { art: 0.88, size: 0.0, at: (0.0, 0.0), stroke: 0.0 };
    /// With numbers, as the drawn decks have them.
    pub const INDEXED: ScanPrint = ScanPrint { art: 0.86, size: INDEX_SIZE, at: INDEX_AT, stroke: 0.0 };
    /// High contrast: larger, heavier numbers.
    pub const BOLD: ScanPrint = ScanPrint { art: 0.82, size: 84.0, at: (70.0, 90.0), stroke: 1.6 };
}

/// The shift (in pixels, x and y) that brings the picture of a scan to the middle of its
/// face: the scans are not all centred alike, off by up to 2.5% of the card. The picture's
/// box is the span of the rows and columns holding at least three pixels of ink, so stray
/// specks of the scan do not count. `rgba` is `w`×`h` straight RGBA.
pub fn scan_offset(rgba: &[u8], w: u32, h: u32) -> (f32, f32) {
    let (w, h) = (w as usize, h as usize);
    let (mut cols, mut rows) = (vec![0u32; w], vec![0u32; h]);
    for (i, p) in rgba.chunks_exact(4).enumerate().take(w * h) {
        if p[0].min(p[1]).min(p[2]) < 215 && p[3] > 128 {
            cols[i % w] += 1;
            rows[i / w] += 1;
        }
    }
    let span = |v: &[u32]| {
        let first = v.iter().position(|&n| n >= 3)?;
        let last = v.iter().rposition(|&n| n >= 3)?;
        Some((first as f32 + last as f32) / 2.0)
    };
    match (span(&cols), span(&rows)) {
        (Some(cx), Some(cy)) => ((w as f32 - 1.0) / 2.0 - cx, (h as f32 - 1.0) / 2.0 - cy),
        _ => (0.0, 0.0),
    }
}

/// Whether a face is printed as it lies on its canvas: the 2 to the 7 of coins, cups and
/// swords, whose pips `tools/decks/settle.py` sets about the very middle. A box around their
/// picture would put them off it, by a guard that bows to one side or a speck of the scan.
pub fn as_laid(suit: usize, number: u8) -> bool {
    suit < 3 && (2..=7).contains(&number)
}

/// The frame: the middle of its rule, from the edge of the face, and the rule's width.
pub const FRAME_AT: f32 = 22.0;
pub const FRAME_RULE: f32 = 3.0;
const FRAME_INK: &str = "#3d3933";
const NUMBER_INK: &str = "#1d1916";

/// The frame of a scanned card of `suit` (0 coins, 1 cups, 2 swords, 3 clubs), in face units.
pub fn scan_frame(suit: usize) -> String {
    let (x0, y0, x1, y1) = (FRAME_AT, FRAME_AT, W - FRAME_AT, H - FRAME_AT);
    // the top and bottom rules in 2n + 1 equal pieces, rule and gap in turn
    let pieces = 2 * suit.min(3) + 1;
    let step = (x1 - x0) / pieces as f32;
    let d = if pieces == 1 {
        format!("M{} {}H{}V{}H{}Z", f(x0), f(y0), f(x1), f(y1), f(x0))
    } else {
        // the two sides with the end pieces of the rules, then the pieces in between
        let (a, b) = (x0 + step, x1 - step);
        let mut d = format!("M{a} {y0}H{x0}V{y1}H{a}M{b} {y0}H{x1}V{y1}H{b}", a = f(a), b = f(b), x0 = f(x0), x1 = f(x1), y0 = f(y0), y1 = f(y1));
        for i in (2..pieces - 1).step_by(2) {
            let (a, b) = (f(x0 + i as f32 * step), f(x0 + (i + 1) as f32 * step));
            d.push_str(&format!("M{a} {y0}H{b}M{a} {y1}H{b}", y0 = f(y0), y1 = f(y1)));
        }
        d
    };
    format!(r#"<path d="{d}" fill="none" stroke="{FRAME_INK}" stroke-width="{}" stroke-linejoin="miter"/>"#, f(FRAME_RULE))
}

/// The number of a scanned card (its value, or what its deck calls it: a Spanish king is a
/// 12) in the top-left corner and, turned half a turn, in the bottom-right one, in face
/// units.
pub fn scan_numbers(value: u8, print: ScanPrint) -> String {
    if print.size <= 0.0 {
        return String::new();
    }
    let (x, y) = print.at;
    let mut one = index_text(x, y, print.size, &value.to_string(), NUMBER_INK);
    if print.stroke > 0.0 {
        one = one.replace("<text ", &format!(r#"<text stroke="{NUMBER_INK}" stroke-width="{}" stroke-linejoin="round" "#, f(print.stroke)));
    }
    format!(r#"{one}<g transform="rotate(180 {} {})">{one}</g>"#, f(W / 2.0), f(H / 2.0))
}

/// The ink a scanned face is printed with (frame and numbers), as an SVG document of
/// `w`×`h` pixels with a transparent ground, to lay over the picture set at `print.art`.
pub fn scan_overlay(w: u32, h: u32, suit: usize, value: u8, print: ScanPrint) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {} {}" preserveAspectRatio="none">{}{}</svg>"#,
        f(W),
        f(H),
        scan_frame(suit),
        scan_numbers(value, print)
    )
}

/// A crown for the king, a coronet for the queen, a plumed cap for the jack, about 120 wide,
/// sitting on y = 0.
fn headwear(value: u8, ink: &str, paper: &str) -> String {
    match value {
        10 => format!(
            r#"<path d="M-58 0L-66 -58L-34 -30L0 -74L34 -30L66 -58L58 0Z" fill="{ink}"/><rect x="-58" y="4" width="116" height="12" rx="3" fill="{ink}"/><circle cx="0" cy="-80" r="8" fill="{ink}"/><circle cx="-68" cy="-64" r="6" fill="{ink}"/><circle cx="68" cy="-64" r="6" fill="{ink}"/><circle cx="0" cy="-20" r="7" fill="{paper}"/>"#
        ),
        8 => format!(
            r#"<path d="M-56 0C-56 -30 -40 -44 -28 -20C-22 -48 -8 -58 0 -30C8 -58 22 -48 28 -20C40 -44 56 -30 56 0Z" fill="{ink}"/><rect x="-56" y="4" width="112" height="10" rx="3" fill="{ink}"/><circle cx="-36" cy="-46" r="7" fill="{ink}"/><circle cx="0" cy="-62" r="8" fill="{ink}"/><circle cx="36" cy="-46" r="7" fill="{ink}"/><circle cx="0" cy="-12" r="6" fill="{paper}"/>"#
        ),
        _ => format!(
            r#"<path d="M-56 0C-58 -34 -30 -52 6 -50C34 -48 54 -30 58 0Z" fill="{ink}"/><rect x="-62" y="2" width="124" height="12" rx="6" fill="{ink}"/><path d="M26 -44C30 -78 54 -92 78 -86C62 -78 52 -62 48 -34Z" fill="{ink}"/>"#
        ),
    }
}

/// A court card: a framed panel with the letter under its headwear, mirrored so the card
/// reads the same both ways (the corners carry the suit).
fn court(value: u8, t: &Theme, ink: &str) -> String {
    let (cx, cy) = (W / 2.0, H / 2.0);
    // The letter (Playfair Display, 112: cap height 80, tails 21) stands between the
    // headwear (down to y = 222) and the middle rule, its cap 14 below the one and its tail 13
    // above the other; centred by its ink.
    let ink_x = match value {
        8 => 0.0155,
        9 => -0.025,
        _ => 0.022,
    };
    let half = format!(
        r#"<g transform="translate({cx} 206)">{}</g><text x="{}" y="316" font-family="'Playfair Display'" font-weight="700" font-size="112" text-anchor="middle" fill="{ink}">{}</text>"#,
        headwear(value, ink, t.paper),
        f(cx - ink_x * 112.0),
        index(value),
        cx = f(cx),
    );
    format!(
        r#"<rect x="104" y="104" width="240" height="492" rx="14" fill="none" stroke="{line}" stroke-width="4"/><rect x="114" y="114" width="220" height="472" rx="8" fill="none" stroke="{line}" stroke-width="1.5" stroke-opacity="0.6"/><path d="M114 {cy}H334" stroke="{line}" stroke-width="1.5" stroke-opacity="0.6"/>{half}<g transform="rotate(180 {cx} {cy})">{half}</g>"#,
        line = t.line,
        cx = f(cx),
        cy = f(cy),
    )
}

fn french(suit: usize, value: u8, t: &Theme) -> String {
    let ink = if is_red(suit) { t.red } else { t.black };
    let mut body = format!(
        r#"<rect width="{w}" height="{h}" fill="{}"/><rect x="5" y="5" width="{iw}" height="{ih}" rx="26" fill="none" stroke="{}" stroke-width="10"/>"#,
        t.paper,
        t.paper_edge,
        w = f(W),
        h = f(H),
        iw = f(W - 10.0),
        ih = f(H - 10.0),
    );
    body.push_str(&corners(suit, index(value), ink));
    if value >= 8 {
        body.push_str(&court(value, t, ink));
    } else if value == 1 {
        body.push_str(&pip(suit, W / 2.0, H / 2.0, 2.1, false, ink));
    } else {
        let (top, bottom) = (178.0, H - 178.0);
        for &(col, row) in layout(value) {
            let y = top + (bottom - top) * row;
            body.push_str(&pip(suit, W / 2.0 + col * 82.0, y, 0.82, row > 0.5, ink));
        }
    }
    crate::doc(W as u32, H as u32, &body)
}

/// The modern deck: one large numeral (the card's `number`) and its suit, a colour for each
/// suit.
fn modern(suit: usize, number: u8) -> String {
    let ink = ["#c98a1b", "#b3262f", "#22365f", "#1f6a4a"][suit.min(3)];
    let paper = "#f6f1e6";
    let value_s = number.to_string();
    let big = index_text(W / 2.0, 548.0, 236.0, &value_s, ink);
    let body = format!(
        r#"<rect width="{w}" height="{h}" fill="{paper}"/><rect x="20" y="20" width="{iw}" height="{ih}" rx="24" fill="none" stroke="{ink}" stroke-width="3" stroke-opacity="0.35"/>{}{}{big}"#,
        corners(suit, &value_s, ink),
        // the pip and the numeral, one group centred on the card
        pip(suit, W / 2.0, 227.0, 1.5, false, ink),
        w = f(W),
        h = f(H),
        iw = f(W - 40.0),
        ih = f(H - 40.0),
    );
    crate::doc(W as u32, H as u32, &body)
}

/// The number a card worth `value` carries: the value itself or, numbered the Spanish way,
/// 10, 11 and 12 for the page, the knight and the king (worth 8, 9 and 10 all the same).
pub fn number(value: u8, spanish: bool) -> u8 {
    if spanish && value >= 8 { value + 2 } else { value }
}

/// The face of the card of `suit` (0 coins, 1 cups, 2 swords, 3 clubs) and `value` (1..=10),
/// its courts numbered the `spanish` way or by what they are worth (see [`number`]; the
/// French courts carry letters either way).
pub fn face(deck: Drawn, suit: usize, value: u8, spanish: bool) -> String {
    let (suit, value) = (suit.min(3), value.clamp(1, 10));
    match deck {
        Drawn::French => french(suit, value, &FRENCH),
        Drawn::Gold => french(suit, value, &GOLD),
        Drawn::Modern => modern(suit, number(value, spanish)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_renders() {
        for deck in [Drawn::French, Drawn::Gold, Drawn::Modern] {
            for suit in 0..4 {
                for (value, spanish) in (1..=10).flat_map(|v| [(v, false), (v, true)]) {
                    let svg = face(deck, suit, value, spanish);
                    let name = format!("{deck:?} {suit} {value} {spanish}");
                    assert!(svg.len() < 6000, "{name} is {} bytes", svg.len());
                    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
                    assert_eq!((tree.size().width(), tree.size().height()), (W, H));
                }
            }
        }
    }

    #[test]
    fn the_modern_courts_take_either_numbering() {
        for (value, spanish, shown) in [(7, true, ">7<"), (8, false, ">8<"), (8, true, ">10<"), (9, true, ">11<"), (10, false, ">10<"), (10, true, ">12<")] {
            assert!(face(Drawn::Modern, 0, value, spanish).contains(shown), "{value} {spanish}");
        }
        assert_eq!(face(Drawn::French, 0, 10, false), face(Drawn::French, 0, 10, true));
    }

    #[test]
    fn number_cards_show_their_value_in_pips() {
        for value in 2..=7u8 {
            assert_eq!(layout(value).len(), value as usize);
        }
    }
}
