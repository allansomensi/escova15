// No console window behind the game on Windows (release builds).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Escova 15 on the desktop. The game itself is the library (`src/lib.rs`), which the Android
//! app (`crates/android`) shares.

fn main() {
    escova15::run();
}
