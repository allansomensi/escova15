//! Fullscreen that fills the monitor the window is on.
//!
//! On Windows, miniquad's `set_fullscreen` always covers the primary monitor, and when leaving
//! fullscreen it puts the window back on the primary monitor too. So there the window is made
//! borderless over its own monitor through the Win32 API, and put back where it was when
//! leaving. Elsewhere macroquad's `set_fullscreen` is used.

/// Enters or leaves fullscreen on the monitor that holds the window.
pub fn set_fullscreen(on: bool) {
    imp::set(on);
}

#[cfg(all(windows, target_pointer_width = "64"))]
pub use imp::game_window;

#[cfg(not(all(windows, target_pointer_width = "64")))]
mod imp {
    pub fn set(on: bool) {
        macroquad::window::set_fullscreen(on);
    }
}

#[cfg(all(windows, target_pointer_width = "64"))]
mod imp {
    use std::cell::RefCell;
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;

    use winapi::shared::minwindef::{BOOL, FALSE, LPARAM, TRUE};
    use winapi::shared::windef::HWND;
    use winapi::um::processthreadsapi::GetCurrentThreadId;
    use winapi::um::winuser::*;

    thread_local! {
        /// The window style and placement from before fullscreen, while in fullscreen.
        static SAVED: RefCell<Option<(isize, WINDOWPLACEMENT)>> = const { RefCell::new(None) };
    }

    /// miniquad's window: it belongs to this (the main) thread, class "MINIQUADAPP".
    pub fn game_window() -> HWND {
        unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> BOOL {
            let mut name = [0u16; 32];
            let n = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
            if n > 0 && String::from_utf16_lossy(&name[..n as usize]) == "MINIQUADAPP" {
                unsafe { *(out as *mut HWND) = hwnd };
                return FALSE;
            }
            TRUE
        }
        let mut hwnd: HWND = null_mut();
        unsafe {
            EnumThreadWindows(GetCurrentThreadId(), Some(find), &mut hwnd as *mut HWND as LPARAM);
            if hwnd.is_null() { GetActiveWindow() } else { hwnd }
        }
    }

    pub fn set(on: bool) {
        let hwnd = game_window();
        if hwnd.is_null() {
            macroquad::window::set_fullscreen(on);
            return;
        }
        unsafe {
            if on {
                let mut mi: MONITORINFO = zeroed();
                mi.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
                    macroquad::window::set_fullscreen(true);
                    return;
                }
                let style = SAVED.with(|s| {
                    let mut s = s.borrow_mut();
                    if s.is_none() {
                        let mut wp: WINDOWPLACEMENT = zeroed();
                        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
                        GetWindowPlacement(hwnd, &mut wp);
                        *s = Some((GetWindowLongPtrW(hwnd, GWL_STYLE), wp));
                    }
                    s.as_ref().map(|(style, _)| *style).unwrap_or(0)
                });
                let borderless = (style & !(WS_OVERLAPPEDWINDOW as isize)) | (WS_POPUP | WS_VISIBLE) as isize;
                SetWindowLongPtrW(hwnd, GWL_STYLE, borderless);
                let r = mi.rcMonitor;
                SetWindowPos(hwnd, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
            } else if let Some((style, wp)) = SAVED.with(|s| s.borrow_mut().take()) {
                SetWindowLongPtrW(hwnd, GWL_STYLE, style);
                SetWindowPlacement(hwnd, &wp);
                SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
            }
        }
    }
}
