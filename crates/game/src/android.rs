//! The Android app around the game (`android/` in the repository).
//!
//! What the game asks of the app's activity through JNI (open a link, the game's page on
//! Google Play, step back to the home screen, close the game, show a notification), and what
//! the activity tells the game: `crates/android` receives its calls and forwards them here.
//!
//! The activity's methods catch their own exceptions; a call never leaves one pending (it
//! would end the process at the next JNI call).

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use macroquad::miniquad::native::android::{ACTIVITY, attach_jni_env, ndk_sys};

static KEYBOARD: AtomicBool = AtomicBool::new(false);
static KEYBOARD_HEIGHT: AtomicU32 = AtomicU32::new(0);
static FOREGROUND: AtomicBool = AtomicBool::new(true);

/// The activity: the on-screen keyboard came up (`true`), covering `height`
/// pixels of the game from the bottom, or went away.
pub fn keyboard_shown(shown: bool, height: u32) {
    KEYBOARD.store(shown, Ordering::Relaxed);
    KEYBOARD_HEIGHT.store(if shown { height } else { 0 }, Ordering::Relaxed);
}

/// How many pixels of the game the on-screen keyboard covers (0 when away).
pub(crate) fn keyboard_height() -> u32 {
    KEYBOARD_HEIGHT.load(Ordering::Relaxed)
}

/// The on-screen keyboard is up (as the activity last said).
pub(crate) fn keyboard_visible() -> bool {
    KEYBOARD.load(Ordering::Relaxed)
}

/// The activity: the game is on the screen (`true`) or in the background.
pub fn foreground(on: bool) {
    FOREGROUND.store(on, Ordering::Relaxed);
}

/// The game is on the screen.
pub(crate) fn in_foreground() -> bool {
    FOREGROUND.load(Ordering::Relaxed)
}

/// Opens `url` in the browser (or the app that takes it).
pub(crate) fn open_url(url: &str) {
    call_with_strings("openUrl", &[url]);
}

/// Opens the game's page on Google Play (to update it).
pub(crate) fn open_store_page() {
    call_with_strings("openStorePage", &[]);
}

/// Steps back to the home screen, the game kept as it is (Back on the main
/// menu, as other apps do).
pub(crate) fn move_to_back() {
    call_with_strings("moveToBack", &[]);
}

/// Closes the game (the menu's Quit): the activity ends and leaves the
/// recent apps, which ends the game's loop and its process.
pub(crate) fn quit() {
    call_with_strings("quit", &[]);
}

/// A notification (the game is in the background): a match was found, a rematch offered.
pub(crate) fn notify(title: &str, text: &str) {
    call_with_strings("notify", &[title, text]);
}

/// Asks, once, for permission to show notifications (Android 13 and later ask the player; the
/// activity does nothing when it was asked already).
pub(crate) fn ask_notification_permission() {
    call_with_strings("askNotificationPermission", &[]);
}

/// A light tap under the finger (a button pressed), as the phone's own keys give one: only
/// when the player keeps "touch feedback" on in the system's settings.
pub(crate) fn haptic() {
    call_with_strings("haptic", &[]);
}

/// Keeps (or lets go of) the Wi-Fi's broadcast reception while this phone hosts a table on
/// the local network.
pub(crate) fn lan_lock(on: bool) {
    call_with_strings("lanLock", &[if on { "1" } else { "0" }]);
}

/// Keeps the screen on, or lets it go dark after the system's usual wait.
pub(crate) fn keep_screen_on(on: bool) {
    call_with_strings("keepScreenOn", &[if on { "1" } else { "0" }]);
}

/// What a screen reader finds on the screen (see `crate::a11y::encode`).
pub(crate) fn a11y_nodes(list: &str) {
    call_with_strings("a11yNodes", &[list, crate::i18n::lang().tag()]);
}

/// Speaks `text` through the screen reader.
pub(crate) fn a11y_say(text: &str) {
    call_with_strings("a11ySay", &[text, crate::i18n::lang().tag()]);
}

/// The system: a screen reader was turned on or off.
pub fn reader(on: bool) {
    crate::a11y::set_on(on);
}

/// The system: the reader's user pressed (0) the node `id`, or moved it on (1) or back (2).
pub fn reader_asks(id: i32, what: i32) {
    use crate::a11y::Ask;
    crate::a11y::request(id, match what {
        0 => Ask::Press,
        1 => Ask::More,
        _ => Ask::Less,
    });
}

/// `s` as Java's `NewStringUTF` reads it: "modified UTF-8", where a character beyond the
/// first 65 536 (an emoji) is its two halves, three bytes each.
fn java_utf8(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut buf = [0u16; 2];
    for c in s.chars() {
        if (c as u32) < 0x1_0000 {
            out.extend(c.encode_utf8(&mut [0; 4]).bytes());
            continue;
        }
        for &half in c.encode_utf16(&mut buf).iter() {
            out.extend([0xe0 | (half >> 12) as u8, 0x80 | (half >> 6 & 0x3f) as u8, 0x80 | (half & 0x3f) as u8]);
        }
    }
    out
}

/// Calls `void method(String…)` on the activity with up to two strings.
fn call_with_strings(method: &str, args: &[&str]) {
    let Ok(strings) = args.iter().map(|s| CString::new(java_utf8(s))).collect::<Result<Vec<_>, _>>() else {
        return;
    };
    // SAFETY: `ACTIVITY` is the global reference miniquad made to the
    // activity before the game started, never released while it runs;
    // `attach_jni_env` gives this thread's JNI environment (attaching it
    // when needed). Each local reference made here is deleted before
    // returning, and a pending exception is cleared.
    unsafe {
        let activity = ACTIVITY;
        if activity.is_null() {
            return;
        }
        let env = attach_jni_env();
        let new_string = (**env).NewStringUTF.unwrap();
        let jstrings: Vec<ndk_sys::jobject> =
            strings.iter().map(|s| new_string(env, s.as_ptr())).collect();
        match jstrings.as_slice() {
            [] => macroquad::miniquad::call_void_method!(env, activity, method, "()V"),
            [a] => macroquad::miniquad::call_void_method!(
                env,
                activity,
                method,
                "(Ljava/lang/String;)V",
                *a
            ),
            [a, b] => macroquad::miniquad::call_void_method!(
                env,
                activity,
                method,
                "(Ljava/lang/String;Ljava/lang/String;)V",
                *a,
                *b
            ),
            _ => {}
        }
        if (**env).ExceptionCheck.unwrap()(env) != 0 {
            (**env).ExceptionClear.unwrap()(env);
        }
        for s in jstrings {
            (**env).DeleteLocalRef.unwrap()(env, s);
        }
    }
}
