//! The touch screen (the Android app): what changes when the game is played with fingers
//! instead of a mouse and a keyboard.
//!
//! - The first finger is the mouse (vendor/miniquad's Android backend), so every screen works
//!   as it does with a mouse. Nothing stays highlighted where the last finger was, and a tap
//!   goes to the widget nearest the finger ([`crate::ui::Ui::interact`]).
//! - Sizes follow the screen's density, in millimetres ([`px_per_mm`]): every button takes a
//!   fingertip's touch around it ([`finger_units`]), and the dialogs are drawn as large as
//!   the screen lets them on a phone ([`dialog_zoom`]).
//! - A text field brings up the on-screen keyboard ([`Keyboard`]), and the interface slides
//!   up to keep the field in sight above it.
//! - Back is Esc; on the main menu it asks before leaving for the phone's home screen (a
//!   setting turns the question off).
//!
//! A desktop build turns it on with `ESCOVA_TOUCH=1` (with `ESCOVA_WINDOW=2400x1080`, a
//! phone's screen, and `ESCOVA_DPI=420`, its density) to see the phone's interface without
//! one; `ESCOVA_KEYBOARD_HEIGHT=500` plays a keyboard of that many pixels.

use std::sync::OnceLock;

/// The game is played on a touch screen.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "android") || crate::debug::var("ESCOVA_TOUCH").is_some())
}

/// The screen's density (dots per inch), where the game knows it: the Android app tells it
/// (`ESCOVA_DPI`, the density Android sizes its own apps by, which follows the player's
/// "display size" setting). `None` on a desktop.
pub fn dpi() -> Option<f32> {
    static DPI: OnceLock<Option<f32>> = OnceLock::new();
    *DPI.get_or_init(|| {
        std::env::var("ESCOVA_DPI").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|d| (60.0..2000.0).contains(d))
    })
}

/// Screen pixels in a millimetre (see [`dpi`]).
pub fn px_per_mm() -> Option<f32> {
    dpi().map(|d| d / 25.4)
}

/// The design height of a screen `px` physical pixels tall ([`crate::gfx::DESIGN_H`] on a
/// desktop): on a phone, about 0.11 mm a unit, as a phone's games are drawn (a 16-unit text
/// about 1.8 mm, a 60-unit button 6.5 mm), between [`crate::gfx::PHONE_H`] and the desktop's
/// design height (a tablet's screen is tall enough for the desktop's).
pub fn design_h(px: f32) -> f32 {
    use crate::gfx::{DESIGN_H, PHONE_H};
    const UNIT_MM: f32 = 0.108;
    if !on() {
        return DESIGN_H;
    }
    if let Some(h) = crate::debug::var("ESCOVA_DESIGN_H").and_then(|v| v.parse::<f32>().ok()) {
        return h.clamp(300.0, 2000.0);
    }
    px_per_mm().map_or(PHONE_H, |k| (px / k / UNIT_MM).clamp(PHONE_H, DESIGN_H))
}

/// Millimetres of the screen one design unit takes, where the density is known. `s` is
/// [`crate::gfx::Gfx::s`] (design units → points) and `dpi_scale` the points → pixels.
fn unit_mm(s: f32, dpi_scale: f32) -> Option<f32> {
    px_per_mm().map(|k| s * dpi_scale / k)
}

/// How many design units a fingertip's target takes: 7 mm, about what Android asks of a
/// touch target (48 dp). Without the density, a phone's.
pub fn finger_units(s: f32, dpi_scale: f32) -> f32 {
    const TARGET_MM: f32 = 7.0;
    TARGET_MM / unit_mm(s, dpi_scale).unwrap_or(0.075)
}

/// How much larger a dialog of `w × h` design units is drawn on this screen (`sw × sh`
/// units): enough for its body text (16 units) to stand about 2 mm tall, as a phone's own
/// apps print theirs, as long as it still fits. 1 on a desktop, and on a tablet whose
/// dialogs are large already.
pub fn dialog_zoom(s: f32, dpi_scale: f32, sw: f32, sh: f32, w: f32, h: f32) -> f32 {
    /// One design unit of a dialog, on the screen.
    const UNIT_MM: f32 = 0.13;
    if !on() {
        return 1.0;
    }
    let want = unit_mm(s, dpi_scale).map_or(1.2, |u| (UNIT_MM / u).clamp(1.0, 1.6));
    let fits = ((sh - 16.0) / h).min((sw - 40.0) / w);
    // a dialog drawn for the desktop's taller screen shrinks to fit a phone's
    want.min(fits).max(0.5)
}

/// The game isn't on the screen: the phone's app is in the background (home, another app,
/// the screen off). A computer's window always counts as on it.
pub fn off_screen() -> bool {
    #[cfg(target_os = "android")]
    return !crate::android::in_foreground();
    #[cfg(not(target_os = "android"))]
    false
}

/// The on-screen keyboard: up while a text field has the focus, and the field let go when
/// the player puts the keyboard away.
#[derive(Default)]
pub struct Keyboard {
    /// The game asked for the keyboard (a field has the focus).
    asked: bool,
    /// The keyboard came up since it was asked for.
    seen: bool,
    /// The field it was asked for.
    field: Option<u64>,
}

impl Keyboard {
    /// Call once a frame with the text field that has the focus (if one has) and whether a
    /// field was tapped; returns true when the player put the keyboard away (the field should
    /// let go of the focus, so a tap on it brings the keyboard back).
    pub fn update(&mut self, field: Option<u64>, tapped_field: bool) -> bool {
        if !on() {
            return false;
        }
        let typing = field.is_some();
        // asked again for another field: the keyboard starts afresh there (nothing it was
        // composing goes on in the new field)
        if typing && (!self.asked || field != self.field || tapped_field && !self.up_now()) {
            self.asked = true;
            self.seen = false;
            self.field = field;
            macroquad::miniquad::window::show_keyboard(true);
        } else if !typing && self.asked {
            self.asked = false;
            self.field = None;
            macroquad::miniquad::window::show_keyboard(false);
        }
        if self.asked && self.up_now() {
            self.seen = true;
        }
        if self.asked && self.seen && !self.up_now() {
            self.asked = false;
            self.field = None;
            return true;
        }
        false
    }

    /// How many pixels of the screen the keyboard covers, from the bottom (0 when it is
    /// away): the interface slides up by as much as the field being typed in needs.
    pub fn covers(&self) -> f32 {
        #[cfg(target_os = "android")]
        return crate::android::keyboard_height() as f32;
        #[cfg(not(target_os = "android"))]
        if self.asked {
            crate::debug::var("ESCOVA_KEYBOARD_HEIGHT").and_then(|h| h.parse().ok()).unwrap_or(0.0)
        } else {
            0.0
        }
    }

    fn up_now(&self) -> bool {
        if cfg!(target_os = "android") {
            #[cfg(target_os = "android")]
            return crate::android::keyboard_visible();
        }
        // the keyboard a desktop plays is up as long as it is asked for
        self.asked && self.covers() > 0.0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dialogs_keep_their_size_on_a_desktop() {
        // ESCOVA_TOUCH is unset in tests
        assert_eq!(super::dialog_zoom(1.2, 1.0, 2000.0, 900.0, 900.0, 600.0), 1.0);
    }
}
