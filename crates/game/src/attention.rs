//! Asking for the player's attention when something happens while the game is in the
//! background (an online match was found, a rematch was offered).
//!
//! On Windows the taskbar button flashes until the window comes to the front, the usual
//! signal games use. On Android the phone shows a notification (`title` and `text`), which
//! opens the game. Elsewhere nothing is shown besides the game's own sounds.

/// Flashes the game's taskbar button if the window is minimized or behind other windows; on
/// a phone, a notification while the game is off the screen.
pub fn request(title: &str, text: &str) {
    #[cfg(target_os = "android")]
    if crate::touch::off_screen() {
        crate::android::notify(title, text);
    }
    let _ = (title, text);
    imp::request();
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
mod imp {
    pub fn request() {}
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod imp {
    use std::mem::size_of;

    use winapi::um::winuser::{FLASHW_ALL, FLASHW_TIMERNOFG, FLASHWINFO, FlashWindowEx, GetForegroundWindow, IsIconic};

    fn focused() -> bool {
        let hwnd = crate::screen::game_window();
        hwnd.is_null() || unsafe { GetForegroundWindow() == hwnd && IsIconic(hwnd) == 0 }
    }

    pub fn request() {
        let hwnd = crate::screen::game_window();
        if hwnd.is_null() || focused() {
            return;
        }
        // flash the caption and the taskbar button until the window comes to the front
        let mut info = FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
        unsafe {
            FlashWindowEx(&mut info);
        }
    }
}
