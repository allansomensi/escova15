//! Escova 15 on Android: the library the app's activity loads
//! (`android/java/io/github/allansomensi/escova15/MainActivity.java`, packed by
//! `tools/android.py`).
//!
//! The game is the same as on the desktop (`escova15::run`); this crate only gives Java the
//! names it calls: miniquad's own start (`quad_main`, called once the activity exists) and
//! what the activity tells the game about the phone. The rest of the conversation with the
//! activity lives in the game (`crates/game/src/android.rs`).
#![cfg(target_os = "android")]

use std::ffi::c_void;

/// miniquad's Java side calls this once the activity is created.
#[unsafe(no_mangle)]
pub extern "C" fn quad_main() {
    escova15::run();
}

/// `MainActivity.nativeKeyboardShown(boolean, int)`: the on-screen keyboard came up, covering
/// `height` pixels of the game from the bottom, or went away (the player can hide it at any
/// time).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_allansomensi_escova15_MainActivity_nativeKeyboardShown(
    _env: *mut c_void,
    _class: *mut c_void,
    shown: u8,
    height: i32,
) {
    escova15::android::keyboard_shown(shown != 0, height.max(0) as u32);
}

/// `MainActivity.nativeForeground(boolean)`: the game is on the screen, or went to the
/// background (home, another app, the screen turned off).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_allansomensi_escova15_MainActivity_nativeForeground(
    _env: *mut c_void,
    _class: *mut c_void,
    foreground: u8,
) {
    escova15::android::foreground(foreground != 0);
}

/// `MainActivity.nativeReader(boolean)`: a screen reader was turned on or off.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_allansomensi_escova15_MainActivity_nativeReader(_env: *mut c_void, _class: *mut c_void, on: u8) {
    escova15::android::reader(on != 0);
}

/// `MainActivity.nativeReaderAsks(int, int)`: the reader's user pressed (0) the thing `id`, or
/// moved it on (1) or back (2).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_allansomensi_escova15_MainActivity_nativeReaderAsks(_env: *mut c_void, _class: *mut c_void, id: i32, what: i32) {
    escova15::android::reader_asks(id, what);
}
