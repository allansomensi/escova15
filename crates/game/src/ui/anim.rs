//! Easing curves, springs and small animation helpers.

use std::f32::consts::PI;

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Maps `v` from `a..b` to `0..1` (clamped).
pub fn inv_lerp(a: f32, b: f32, v: f32) -> f32 {
    if (b - a).abs() < 1e-6 { 1.0 } else { clamp01((v - a) / (b - a)) }
}

pub fn smooth(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

pub fn out_cubic(t: f32) -> f32 {
    let t = clamp01(t) - 1.0;
    t * t * t + 1.0
}

pub fn in_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * t
}

pub fn in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) * 0.5 }
}

pub fn out_quint(t: f32) -> f32 {
    1.0 - (1.0 - clamp01(t)).powi(5)
}

pub fn out_expo(t: f32) -> f32 {
    let t = clamp01(t);
    if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t) }
}

/// Overshoots then settles (pop-in).
pub fn out_back(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Stronger overshoot for big reveals.
pub fn out_back_strong(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 2.6;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn out_elastic(t: f32) -> f32 {
    let t = clamp01(t);
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let c4 = (2.0 * PI) / 3.0;
    2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
}

pub fn out_bounce(t: f32) -> f32 {
    let t = clamp01(t);
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984375
    }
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

/// A one-shot timer that runs from 0 to `dur` seconds.
#[derive(Clone, Copy, Debug)]
pub struct Timer {
    pub t: f32,
    pub dur: f32,
}

impl Timer {
    pub fn new(dur: f32) -> Timer {
        Timer { t: 0.0, dur: dur.max(0.0001) }
    }
    pub fn done() -> Timer {
        Timer { t: 1.0, dur: 1.0 }
    }
    pub fn tick(&mut self, dt: f32) {
        self.t = (self.t + dt).min(self.dur);
    }
    pub fn p(&self) -> f32 {
        clamp01(self.t / self.dur)
    }
    pub fn finished(&self) -> bool {
        self.t >= self.dur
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
