//! Easing curves, springs and small animation helpers.

use std::f32::consts::PI;

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smooth(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

pub fn out_cubic(t: f32) -> f32 {
    let t = clamp01(t) - 1.0;
    t * t * t + 1.0
}

/// Ease out with a small overshoot (things that pop into place).
pub fn out_back(t: f32) -> f32 {
    let t = clamp01(t) - 1.0;
    let c1 = 1.70158;
    1.0 + (c1 + 1.0) * t * t * t + c1 * t * t
}

pub fn in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) * 0.5 }
}

/// 0 → 1 → 0 bump.
pub fn bump(t: f32) -> f32 {
    (clamp01(t) * PI).sin()
}

/// Frame-rate independent exponential approach of `cur` toward `target`.
pub fn approach(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    let k = 1.0 - (-speed * dt).exp();
    cur + (target - cur) * k
}

/// Damped spring (value + velocity). Good for squash / pop feedback.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn new(x: f32) -> Spring {
        Spring { x, v: 0.0 }
    }

    /// Advances toward `target`. `k` = stiffness, `d` = damping.
    pub fn step(&mut self, target: f32, k: f32, d: f32, dt: f32) -> f32 {
        // sub-step for stability on slow frames
        let n = ((dt / 0.008).ceil() as usize).clamp(1, 8);
        let h = dt / n as f32;
        for _ in 0..n {
            let a = (target - self.x) * k - self.v * d;
            self.v += a * h;
            self.x += self.v * h;
        }
        self.x
    }

    pub fn kick(&mut self, v: f32) {
        self.v += v;
    }
}

/// Deterministic per-id pseudo random in 0..1 (for stable jitter).
pub fn hash01(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    (x >> 40) as f32 / (1u64 << 24) as f32
}
