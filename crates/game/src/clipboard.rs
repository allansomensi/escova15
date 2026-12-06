//! Text on the system clipboard.
//!
//! On Windows the clipboard is used through the Win32 API with the game window as its owner:
//! miniquad's opens it without a window, which leaves the copied text without an owner, and
//! never unlocks what it reads. Elsewhere miniquad's is used, with the last text copied in the
//! game as a fallback (on X11 it can't read back text it owns itself).

use std::cell::RefCell;

thread_local! {
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Puts `s` on the clipboard.
pub fn set(s: &str) {
    LAST.with(|l| *l.borrow_mut() = s.to_string());
    imp::set(s);
}

/// Text on the clipboard, if any.
pub fn get() -> Option<String> {
    match imp::get() {
        Some(s) if !s.is_empty() => Some(s),
        _ if imp::FALLBACK => LAST.with(|l| Some(l.borrow().clone()).filter(|s| !s.is_empty())),
        _ => None,
    }
}

#[cfg(not(all(windows, target_pointer_width = "64")))]
mod imp {
    use macroquad::miniquad::window;

    pub const FALLBACK: bool = true;

    pub fn set(s: &str) {
        window::clipboard_set(s);
    }

    pub fn get() -> Option<String> {
        window::clipboard_get()
    }
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod imp {
    use std::ptr::copy_nonoverlapping;

    use winapi::um::winbase::{GlobalAlloc, GlobalFree, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use winapi::um::winuser::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData, CF_UNICODETEXT};

    pub const FALLBACK: bool = false;

    /// The clipboard, open until dropped. Another program may hold it for a moment: retry.
    struct Open;

    impl Open {
        fn new() -> Option<Open> {
            let hwnd = crate::screen::game_window();
            for _ in 0..8 {
                if unsafe { OpenClipboard(hwnd) } != 0 {
                    return Some(Open);
                }
                std::thread::sleep(std::time::Duration::from_millis(4));
            }
            None
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    pub fn get() -> Option<String> {
        let _open = Open::new()?;
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT);
            if h.is_null() {
                return None;
            }
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = GlobalSize(h) / 2;
            let wide = std::slice::from_raw_parts(p, n);
            let end = wide.iter().position(|&c| c == 0).unwrap_or(n);
            let text = String::from_utf16_lossy(&wide[..end]);
            GlobalUnlock(h);
            Some(text)
        }
    }

    pub fn set(s: &str) {
        let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
        let Some(_open) = Open::new() else { return };
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if h.is_null() {
                return;
            }
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                GlobalFree(h);
                return;
            }
            copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(h);
            EmptyClipboard();
            // the clipboard owns the memory once it takes it
            if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                GlobalFree(h);
            }
        }
    }
}
