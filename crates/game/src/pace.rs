//! Frame timing. The time between frames is measured with the monotonic clock (the wall
//! clock macroquad uses can jump when the system syncs it, and is coarse on some
//! machines), steadied when the display is clearly running at a fixed rate, and capped
//! when the driver ignores vertical sync and frames come as fast as they can. An uneven
//! step is what makes every animation tremble.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The most frames a second the player's graphics setting allows (0: as many as the
/// display shows). Fewer frames is what keeps a phone cool: most of a frame's cost is the
/// screen's every pixel being shaded again.
static MAX_FPS: AtomicU32 = AtomicU32::new(0);

/// Limits the frames a second (0 lifts the limit).
pub fn set_cap(fps: u32) {
    MAX_FPS.store(fps, Ordering::Relaxed);
}

/// Whether the window is out of the player's sight or attention: minimized, hidden behind
/// others (macOS), or another window has the keyboard (Linux and Windows report that the
/// same way). Few frames are drawn then: a match still plays out, less smoothly.
#[derive(Default)]
pub struct Away {
    sub: Option<usize>,
    away: bool,
}

/// The window events [`Away`] reads.
struct WindowEvents(Option<bool>);

impl macroquad::miniquad::EventHandler for WindowEvents {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn window_minimized_event(&mut self) {
        self.0 = Some(true);
    }
    fn window_restored_event(&mut self) {
        self.0 = Some(false);
    }
}

impl Away {
    /// Call once a frame (the events queued for it are drained here).
    pub fn update(&mut self) -> bool {
        let sub = *self.sub.get_or_insert_with(macroquad::input::utils::register_input_subscriber);
        let mut e = WindowEvents(None);
        macroquad::input::utils::repeat_all_miniquad_input(&mut e, sub);
        if let Some(away) = e.0 {
            self.away = away;
        }
        self.away
    }
}

/// Refresh rates a steady run of frames is recognised as.
const RATES: [f32; 12] = [30.0, 48.0, 50.0, 60.0, 72.0, 75.0, 90.0, 100.0, 120.0, 144.0, 165.0, 240.0];
/// Frames in a row that must agree before the step is taken from the rate.
const STEADY: u32 = 12;
/// A frame shorter than this did not wait for the display.
const UNSYNCED: f32 = 1.0 / 320.0;
/// The frame length kept when nothing else paces the game.
const CAP: f32 = 1.0 / 120.0;

pub struct Pace {
    last: Instant,
    /// The rate the last frames agreed on, and for how many frames.
    rate: Option<usize>,
    run: u32,
    /// Frames in a row that came too fast, and that did not.
    fast: u32,
    slow: u32,
    capped: bool,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace { last: Instant::now(), rate: None, run: 0, fast: 0, slow: 0, capped: false }
    }
}

/// The rate whose frame length `dt` is within 6% of.
fn bucket(dt: f32) -> Option<usize> {
    RATES.iter().position(|r| (dt * r - 1.0).abs() < 0.06)
}

impl Pace {
    /// Seconds to advance the game by this frame.
    pub fn tick(&mut self) -> f32 {
        let mut raw = self.last.elapsed().as_secs_f32();
        // vertical sync is not holding the frames back: hold them here (and let go once it
        // does again: a window minimized for a while, then shown on a fast display)
        self.fast = if raw < UNSYNCED { self.fast + 1 } else { 0 };
        self.slow = if raw >= UNSYNCED { self.slow + 1 } else { 0 };
        if self.fast > 30 {
            self.capped = true;
        } else if self.slow > 30 && self.capped {
            self.capped = false;
        }
        // a frame limit: wait out the rest of the frame asleep, which is what saves the
        // power (a frame within 2 ms of it is let through, so a display already at the
        // limit is not pushed back a whole refresh)
        let fps = MAX_FPS.load(Ordering::Relaxed);
        if fps > 0 {
            let want = 1.0 / fps as f32;
            if raw < want - 0.002 {
                std::thread::sleep(Duration::from_secs_f32(want - raw - 0.001));
                raw = self.last.elapsed().as_secs_f32();
            }
        }
        if self.capped && raw < CAP {
            std::thread::sleep(Duration::from_secs_f32((CAP - raw - 0.0015).max(0.0)));
            while self.last.elapsed().as_secs_f32() < CAP {
                std::hint::spin_loop();
            }
            raw = self.last.elapsed().as_secs_f32();
        }
        self.last = Instant::now();
        self.step(raw)
    }

    /// The step for a frame that took `raw` seconds.
    fn step(&mut self, raw: f32) -> f32 {
        let b = bucket(raw);
        if b.is_some() && b == self.rate {
            self.run += 1;
        } else {
            self.rate = b;
            self.run = 0;
        }
        match self.rate {
            Some(i) if self.run >= STEADY => 1.0 / RATES[i],
            _ => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_display_gives_an_even_step() {
        let mut p = Pace::default();
        let mut last = 0.0;
        for k in 0..40 {
            // 60 Hz measured with a jittery clock
            last = p.step(1.0 / 60.0 + if k % 2 == 0 { 0.0006 } else { -0.0005 });
        }
        assert_eq!(last, 1.0 / 60.0);
        // a hitch is passed on as it is, and the even step comes back after it
        assert_eq!(p.step(0.041), 0.041);
        assert_ne!(p.step(1.0 / 60.0), 0.0);
        for _ in 0..STEADY + 1 {
            last = p.step(0.0167);
        }
        assert_eq!(last, 1.0 / 60.0);
    }

    #[test]
    fn an_odd_rate_is_left_alone() {
        let mut p = Pace::default();
        for _ in 0..40 {
            assert_eq!(p.step(0.0235), 0.0235);
        }
    }
}
