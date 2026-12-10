//! One copy of the game at a time on a computer: two would each write the same save, and the
//! last to close would undo the other's progress. The first copy holds a lock on a file in
//! the data folder (the system lets it go however the game ends, a crash included); a second
//! copy finds it taken, brings the first one forward where it can (Windows) and leaves.
//! Android keeps one copy by itself.

use std::fs::{File, OpenOptions, TryLockError};
use std::sync::OnceLock;

/// The locked file, held for as long as the game runs.
static HELD: OnceLock<File> = OnceLock::new();

/// Takes the lock: false if another copy of the game holds it. A lock that cannot be made at
/// all (a folder that cannot be written) lets the game run: it is no worse off than before.
pub fn claim() -> bool {
    let dir = crate::save::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let Ok(f) = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("instance.lock")) else { return true };
    match f.try_lock() {
        Ok(()) => {
            let _ = HELD.set(f);
            true
        }
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Error(_)) => true,
    }
}

/// Brings the copy already running to the front (Windows: restored if minimized).
#[cfg(windows)]
pub fn show_other() {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn IsIconic(wnd: *mut c_void) -> i32;
        fn ShowWindow(wnd: *mut c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(wnd: *mut c_void) -> i32;
    }
    const SW_RESTORE: i32 = 9;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (class, title) = (wide("MINIQUADAPP"), wide("Escova 15"));
    // SAFETY: both strings end in a NUL and live through the calls; the handle is checked.
    unsafe {
        let wnd = FindWindowW(class.as_ptr(), title.as_ptr());
        if wnd.is_null() {
            return;
        }
        if IsIconic(wnd) != 0 {
            ShowWindow(wnd, SW_RESTORE);
        }
        SetForegroundWindow(wnd);
    }
}

/// Elsewhere the system already brings an app forward when it is opened again (macOS), or
/// the running window is left as it is.
#[cfg(not(windows))]
pub fn show_other() {
    eprintln!("Escova 15 is already open");
}
