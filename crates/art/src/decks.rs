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

/// The corner index, drawn twice: upright in the top-left and turned in the bottom-right.
fn corners(suit: usize, value: u8, ink: &str) -> String {
    let label = index(value);
    let one = format!(
        r#"<text x="56" y="92" font-family="'Playfair Display'" font-weight="700" font-size="74" text-anchor="middle" fill="{ink}">{label}</text>{}"#,
        pip(suit, 56.0, 136.0, 0.42, false, ink)
    );
    format!(r#"{one}<g transform="rotate(180 {} {})">{one}</g>"#, f(W / 2.0), f(H / 2.0))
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
/// reads the same both ways.
fn court(suit: usize, value: u8, t: &Theme, ink: &str) -> String {
    let (cx, cy) = (W / 2.0, H / 2.0);
    let half = format!(
        r#"<g transform="translate({cx} 206)">{}</g><text x="{cx}" y="330" font-family="'Playfair Display'" font-weight="700" font-size="124" text-anchor="middle" fill="{ink}">{}</text>{}"#,
        headwear(value, ink, t.paper),
        index(value),
        pip(suit, 141.0, 150.0, 0.4, false, ink),
        cx = f(cx),
    );
    format!(
        r#"<rect x="104" y="104" width="240" height="492" rx="14" fill="none" stroke="{line}" stroke-width="4"/><rect x="114" y="114" width="220" height="472" rx="8" fill="none" stroke="{line}" stroke-width="1.5" stroke-opacity="0.6"/><path d="M114 {cy}L334 {cy}" stroke="{line}" stroke-width="1.5" stroke-opacity="0.6"/>{half}<g transform="rotate(180 {cx} {cy})">{half}</g>"#,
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
    body.push_str(&corners(suit, value, ink));
    if value >= 8 {
        body.push_str(&court(suit, value, t, ink));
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

/// The modern deck: one large numeral and its suit, a colour for each suit.
fn modern(suit: usize, value: u8) -> String {
    let ink = ["#c98a1b", "#b3262f", "#22365f", "#1f6a4a"][suit.min(3)];
    let paper = "#f6f1e6";
    let small = format!(
        r#"<text x="58" y="88" font-family="'Source Sans 3'" font-weight="700" font-size="66" text-anchor="middle" fill="{ink}">{value}</text>{}"#,
        pip(suit, 58.0, 128.0, 0.36, false, ink)
    );
    let body = format!(
        r#"<rect width="{w}" height="{h}" fill="{paper}"/><rect x="26" y="26" width="{iw}" height="{ih}" rx="22" fill="none" stroke="{ink}" stroke-width="3" stroke-opacity="0.35"/>{small}<g transform="rotate(180 {cx} {cy})">{small}</g>{}<text x="{cx}" y="548" font-family="'Playfair Display'" font-weight="700" font-size="{big}" text-anchor="middle" fill="{ink}">{value}</text>"#,
        pip(suit, W / 2.0, 236.0, 1.5, false, ink),
        big = if value >= 10 { 200 } else { 250 },
        w = f(W),
        h = f(H),
        iw = f(W - 52.0),
        ih = f(H - 52.0),
        cx = f(W / 2.0),
        cy = f(H / 2.0),
    );
    crate::doc(W as u32, H as u32, &body)
}

/// The face of the card of `suit` (0 coins, 1 cups, 2 swords, 3 clubs) and `value` (1..=10).
pub fn face(deck: Drawn, suit: usize, value: u8) -> String {
    let (suit, value) = (suit.min(3), value.clamp(1, 10));
    match deck {
        Drawn::French => french(suit, value, &FRENCH),
        Drawn::Gold => french(suit, value, &GOLD),
        Drawn::Modern => modern(suit, value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_renders() {
        for deck in [Drawn::French, Drawn::Gold, Drawn::Modern] {
            for suit in 0..4 {
                for value in 1..=10 {
                    let svg = face(deck, suit, value);
                    let name = format!("{deck:?} {suit} {value}");
                    assert!(svg.len() < 6000, "{name} is {} bytes", svg.len());
                    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
                    assert_eq!((tree.size().width(), tree.size().height()), (W, H));
                }
            }
        }
    }

    #[test]
    fn number_cards_show_their_value_in_pips() {
        for value in 2..=7u8 {
            assert_eq!(layout(value).len(), value as usize);
        }
    }
}
