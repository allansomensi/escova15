//! The touch screen (the Android app): what changes when the game is played with fingers
//! instead of a mouse and a keyboard.
//!
//! A desktop build turns it on with `ESCOVA_TOUCH=1` (with `ESCOVA_WINDOW=2400x1080`, a
//! phone's screen, and `ESCOVA_DPI=420`, its density) to see the phone's interface.

use std::sync::OnceLock;

/// The game is played on a touch screen.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "android") || crate::debug::var("ESCOVA_TOUCH").is_some())
}
