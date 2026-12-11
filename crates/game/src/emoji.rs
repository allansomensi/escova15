//! The emoji of the chat: a small curated set drawn as pictures inside text (Twemoji,
//! CC-BY 4.0, see `assets/emoji/README.md`). Text renders any of them in its own colors;
//! other emoji code points have no glyph in the game fonts.

use std::sync::OnceLock;

/// The emoji, in the order of the chat's picker.
pub const EMOJI: [(char, &str); 32] = [
    ('\u{1f600}', include_str!("../../../assets/emoji/1f600.svg")),
    ('\u{1f602}', include_str!("../../../assets/emoji/1f602.svg")),
    ('\u{1f605}', include_str!("../../../assets/emoji/1f605.svg")),
    ('\u{1f609}', include_str!("../../../assets/emoji/1f609.svg")),
    ('\u{1f60d}', include_str!("../../../assets/emoji/1f60d.svg")),
    ('\u{1f60e}', include_str!("../../../assets/emoji/1f60e.svg")),
    ('\u{1f914}', include_str!("../../../assets/emoji/1f914.svg")),
    ('\u{1f62e}', include_str!("../../../assets/emoji/1f62e.svg")),
    ('\u{1f622}', include_str!("../../../assets/emoji/1f622.svg")),
    ('\u{1f62d}', include_str!("../../../assets/emoji/1f62d.svg")),
    ('\u{1f621}', include_str!("../../../assets/emoji/1f621.svg")),
    ('\u{1f634}', include_str!("../../../assets/emoji/1f634.svg")),
    ('\u{1f644}', include_str!("../../../assets/emoji/1f644.svg")),
    ('\u{1f62c}', include_str!("../../../assets/emoji/1f62c.svg")),
    ('\u{1f973}', include_str!("../../../assets/emoji/1f973.svg")),
    ('\u{1f92f}', include_str!("../../../assets/emoji/1f92f.svg")),
    ('\u{1f44d}', include_str!("../../../assets/emoji/1f44d.svg")),
    ('\u{1f44e}', include_str!("../../../assets/emoji/1f44e.svg")),
    ('\u{1f44f}', include_str!("../../../assets/emoji/1f44f.svg")),
    ('\u{1f64f}', include_str!("../../../assets/emoji/1f64f.svg")),
    ('\u{1f44b}', include_str!("../../../assets/emoji/1f44b.svg")),
    ('\u{1f4aa}', include_str!("../../../assets/emoji/1f4aa.svg")),
    ('\u{1f525}', include_str!("../../../assets/emoji/1f525.svg")),
    ('\u{2b50}', include_str!("../../../assets/emoji/2b50.svg")),
    ('\u{2764}', include_str!("../../../assets/emoji/2764.svg")),
    ('\u{1f494}', include_str!("../../../assets/emoji/1f494.svg")),
    ('\u{1f340}', include_str!("../../../assets/emoji/1f340.svg")),
    ('\u{1f389}', include_str!("../../../assets/emoji/1f389.svg")),
    ('\u{1f0cf}', include_str!("../../../assets/emoji/1f0cf.svg")),
    ('\u{1f3c6}', include_str!("../../../assets/emoji/1f3c6.svg")),
    ('\u{2615}', include_str!("../../../assets/emoji/2615.svg")),
    ('\u{1f377}', include_str!("../../../assets/emoji/1f377.svg")),
];

/// The SVG of `ch`, if it is one of the chat's emoji.
pub fn svg(ch: char) -> Option<&'static str> {
    // the code points are few and the lookup is per glyph: a linear scan is fine
    EMOJI.iter().find(|e| e.0 == ch).map(|e| e.1)
}

/// The emoji as straight-alpha RGBA, `px` pixels square.
pub fn raster(svg: &str, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    static OPT: OnceLock<resvg::usvg::Options<'static>> = OnceLock::new();
    crate::assets::rasterize(svg, OPT.get_or_init(resvg::usvg::Options::default), px.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emoji_renders() {
        for (ch, s) in EMOJI {
            let (w, h, rgba) = raster(s, 24).unwrap_or_else(|| panic!("{ch} does not render"));
            assert_eq!((w, h), (24, 24));
            assert!(rgba.chunks(4).any(|p| p[3] > 0), "{ch} is empty");
        }
        // every reaction of the table has its picture
        for r in escova_core::protocol::REACTIONS {
            assert!(svg(r).is_some(), "{r} has no picture");
        }
        assert!(svg('a').is_none());
        assert_eq!(svg('\u{1f525}'), Some(EMOJI[22].1));
    }
}
