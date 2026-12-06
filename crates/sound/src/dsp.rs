//! Low-level DSP building blocks: deterministic RNG, fast sine, band-limited
//! oscillators, filters, envelopes and delay lines.
//!
//! Hot loops avoid `floor`/`round`/`sin` libm calls (they are library calls on
//! baseline x86-64), so phases are kept wrapped in `[0, 1)` and the sine is a
//! quarter-wave folded polynomial.

pub const SR: f32 = 44_100.0;
pub const TAU: f32 = core::f32::consts::TAU;
pub const PI: f32 = core::f32::consts::PI;

/// Seconds to a sample count.
#[inline]
pub fn samples(sec: f32) -> usize {
    if sec <= 0.0 { 0 } else { (sec * SR + 0.5) as usize }
}

/// MIDI note number to Hz.
#[inline]
pub fn midi_hz(m: f32) -> f32 {
    440.0 * ((m - 69.0) * (1.0 / 12.0)).exp2()
}

/// Decibels to linear gain.
#[inline]
pub fn db(d: f32) -> f32 {
    (d * (core::f32::consts::LN_10 / 20.0)).exp()
}

/// Frequency ratio for a detune in cents.
#[inline]
pub fn cents(c: f32) -> f32 {
    (c * (1.0 / 1200.0)).exp2()
}

/// Per-sample multiplier for an exponential decay with time constant `tau` (s).
#[inline]
pub fn tau_coef(tau: f32) -> f32 {
    (-1.0 / (tau.max(1e-5) * SR)).exp()
}

/// Per-sample multiplier reaching -60 dB after `t60` seconds.
#[inline]
pub fn t60_coef(t60: f32) -> f32 {
    (-6.907_755 / (t60.max(1e-5) * SR)).exp()
}

/// One-pole smoothing coefficient for a cutoff frequency.
#[inline]
pub fn onepole_coef(fc: f32) -> f32 {
    1.0 - (-TAU * fc.clamp(1.0, SR * 0.49) / SR).exp()
}

/// Equal-power pan: -1 = left, 0 = centre, 1 = right.
#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * (PI / 4.0);
    (a.cos(), a.sin())
}

/// Smooth saturator (Padé tanh), exactly ±1 at ±3, nearly linear below 0.3.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// Raised-cosine 0..1 ramp for `x` in 0..1.
#[inline]
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Wrap into `[0, 1)` without libm.
#[inline(always)]
pub fn wrap01(p: f32) -> f32 {
    let f = p - (p as i32) as f32;
    if f < 0.0 { f + 1.0 } else { f }
}

/// `sin(2π·phase)` for any moderate phase (turns). Max error ~4e-6.
#[inline(always)]
pub fn sin_t(phase: f32) -> f32 {
    let mut x = wrap01(phase);
    if x >= 0.5 {
        x -= 1.0;
    }
    // fold to [-0.25, 0.25]
    if x > 0.25 {
        x = 0.5 - x;
    } else if x < -0.25 {
        x = -0.5 - x;
    }
    let z = x * TAU;
    let z2 = z * z;
    z * (1.0
        + z2 * (-1.666_666_7e-1
            + z2 * (8.333_333e-3 + z2 * (-1.984_127e-4 + z2 * 2.755_732e-6))))
}

// ---------------------------------------------------------------------------
// RNG

/// xorshift64* seeded through splitmix64. Fully deterministic.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Rng(z | 1)
    }
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in [0, 1).
    #[inline]
    pub fn uni(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / 16_777_216.0)
    }
    /// Uniform in [-1, 1).
    #[inline]
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.uni()
    }
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_u64() >> 33) as usize) % n.max(1)
    }
}

// ---------------------------------------------------------------------------
// Oscillators

/// PolyBLEP residual for a discontinuity at phase 0.
#[inline(always)]
pub fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Phase accumulator in [0, 1).
#[derive(Clone, Copy, Default)]
pub struct Phasor {
    pub p: f32,
}

impl Phasor {
    pub fn at(p: f32) -> Self {
        Phasor { p: wrap01(p) }
    }
    /// Returns the current phase, then advances by `inc` (0 <= inc < 1).
    #[inline(always)]
    pub fn tick(&mut self, inc: f32) -> f32 {
        let p = self.p;
        let mut q = p + inc;
        if q >= 1.0 {
            q -= 1.0;
        }
        self.p = q;
        p
    }
    #[inline(always)]
    pub fn sine(&mut self, inc: f32) -> f32 {
        sin_t(self.tick(inc))
    }
    /// Band-limited sawtooth (PolyBLEP).
    #[inline(always)]
    pub fn saw(&mut self, inc: f32) -> f32 {
        let p = self.tick(inc);
        2.0 * p - 1.0 - blep(p, inc)
    }
    /// Band-limited, DC-free pulse with width `pw` (PolyBLEP).
    #[inline(always)]
    pub fn pulse(&mut self, inc: f32, pw: f32) -> f32 {
        let p = self.tick(inc);
        let mut v = if p < pw { 1.0 } else { -1.0 };
        v += blep(p, inc);
        let mut q = p - pw;
        if q < 0.0 {
            q += 1.0;
        }
        v -= blep(q, inc);
        v - (2.0 * pw - 1.0)
    }
}

// ---------------------------------------------------------------------------
// Filters

/// Topology-preserving state-variable filter (Simper / Cytomic).
#[derive(Clone, Copy, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    pub fn new(fc: f32, q: f32) -> Self {
        let mut s = Svf::default();
        s.set(fc, q);
        s
    }
    #[inline]
    pub fn set(&mut self, fc: f32, q: f32) {
        let fc = fc.clamp(8.0, SR * 0.46);
        let g = (PI * fc / SR).tan();
        self.set_g(g, q);
    }
    /// Set from a precomputed `g = tan(π fc / SR)`.
    #[inline]
    pub fn set_g(&mut self, g: f32, q: f32) {
        let k = 1.0 / q.max(0.05);
        self.k = k;
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    #[inline(always)]
    fn tick(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v1, v2)
    }
    #[inline(always)]
    pub fn lp(&mut self, x: f32) -> f32 {
        self.tick(x).1
    }
    /// Band-pass with unity gain at the centre frequency.
    #[inline(always)]
    pub fn bp(&mut self, x: f32) -> f32 {
        let k = self.k;
        self.tick(x).0 * k
    }
    #[inline(always)]
    pub fn hp(&mut self, x: f32) -> f32 {
        let k = self.k;
        let (b, l) = self.tick(x);
        x - k * b - l
    }
}

/// Fast `tan(π fc / SR)` approximation for per-sample sweeps (fc < ~0.4 SR).
#[inline(always)]
pub fn svf_g(fc: f32) -> f32 {
    let x = PI * fc.clamp(8.0, SR * 0.42) / SR;
    // tan(x) ≈ x (1 - x²/15 ... ) Padé (3,2) — < 0.1% error up to x = 1.2.
    let x2 = x * x;
    x * (15.0 - x2) / (15.0 - 6.0 * x2)
}

/// One-pole low-pass (and high-pass by subtraction).
#[derive(Clone, Copy, Default)]
pub struct OnePole {
    pub a: f32,
    pub z: f32,
}

impl OnePole {
    pub fn new(fc: f32) -> Self {
        OnePole { a: onepole_coef(fc), z: 0.0 }
    }
    #[inline(always)]
    pub fn lp(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }
    #[inline(always)]
    pub fn hp(&mut self, x: f32) -> f32 {
        x - self.lp(x)
    }
}

/// DC blocker (one-zero, one-pole high-pass, ~fc).
#[derive(Clone, Copy)]
pub struct DcBlock {
    x1: f32,
    y1: f32,
    r: f32,
}

impl DcBlock {
    pub fn new(fc: f32) -> Self {
        DcBlock { x1: 0.0, y1: 0.0, r: 1.0 - TAU * fc / SR }
    }
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// RBJ biquad (used for gentle master EQ).
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn from(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn high_shelf(fc: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let w = TAU * fc / SR;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * (2.0f32).sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::from(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }
    pub fn highpass(fc: f32, q: f32) -> Self {
        let w = TAU * fc / SR;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::from((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

// ---------------------------------------------------------------------------
// Envelopes

/// ADSR with linear attack and exponential decay/release.
#[derive(Clone, Copy)]
pub struct Adsr {
    stage: u8,
    pub v: f32,
    att: f32,
    dec: f32,
    sus: f32,
    rel: f32,
}

impl Adsr {
    /// `a`: attack seconds (linear); `d`: decay time constant (s);
    /// `r`: release time to -60 dB (s).
    pub fn new(a: f32, d: f32, s: f32, r: f32) -> Self {
        Adsr {
            stage: 0,
            v: 0.0,
            att: 1.0 / (a.max(0.0005) * SR),
            dec: tau_coef(d),
            sus: s,
            rel: t60_coef(r),
        }
    }
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        match self.stage {
            0 => {
                self.v += self.att;
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = 1;
                }
            }
            1 => self.v = self.sus + (self.v - self.sus) * self.dec,
            _ => self.v *= self.rel,
        }
        self.v
    }
    #[inline]
    pub fn release(&mut self) {
        self.stage = 2;
    }
}

/// Attack/decay "ping" envelope: linear attack then exponential decay.
#[derive(Clone, Copy)]
pub struct Ping {
    v: f32,
    att: f32,
    dec: f32,
    attacking: bool,
}

impl Ping {
    pub fn new(attack: f32, tau: f32) -> Self {
        Ping { v: 0.0, att: 1.0 / (attack.max(0.0002) * SR), dec: tau_coef(tau), attacking: true }
    }
    #[inline(always)]
    pub fn next(&mut self) -> f32 {
        if self.attacking {
            self.v += self.att;
            if self.v >= 1.0 {
                self.v = 1.0;
                self.attacking = false;
            }
        } else {
            self.v *= self.dec;
        }
        self.v
    }
}

// ---------------------------------------------------------------------------
// Delay line

/// Circular delay line with integer and linear-interpolated taps.
pub struct Delay {
    buf: Vec<f32>,
    idx: usize,
}

impl Delay {
    pub fn new(max: usize) -> Self {
        Delay { buf: vec![0.0; max.max(2) + 2], idx: 0 }
    }
    #[inline(always)]
    pub fn write(&mut self, x: f32) {
        self.buf[self.idx] = x;
        self.idx += 1;
        if self.idx == self.buf.len() {
            self.idx = 0;
        }
    }
    /// Sample written `d` writes ago (d >= 1).
    #[inline(always)]
    pub fn tap(&self, d: usize) -> f32 {
        let n = self.buf.len();
        let i = if self.idx >= d { self.idx - d } else { self.idx + n - d };
        self.buf[i]
    }
    /// Linear-interpolated fractional tap (d >= 1).
    #[inline(always)]
    pub fn tap_frac(&self, d: f32) -> f32 {
        let di = d as usize;
        let f = d - di as f32;
        let a = self.tap(di);
        let b = self.tap(di + 1);
        a + (b - a) * f
    }
}

// ---------------------------------------------------------------------------
// Denormals

/// Enables flush-to-zero / denormals-are-zero on the current thread while
/// alive and restores the previous mode on drop. Exponential decays and
/// filter tails otherwise fall into subnormal floats, which are 50-100x
/// slower on x86.
pub struct FtzGuard {
    #[allow(dead_code)]
    old: u64,
}

impl FtzGuard {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        #[cfg(any(target_arch = "x86_64", all(target_arch = "x86", target_feature = "sse")))]
        {
            let mut old: u32 = 0;
            // SAFETY: stmxcsr/ldmxcsr only read/write the SSE control register
            // through a valid pointer to a local.
            unsafe {
                core::arch::asm!("stmxcsr [{}]", in(reg) &mut old as *mut u32, options(nostack, preserves_flags));
                let new = old | 0x8040; // FTZ | DAZ
                core::arch::asm!("ldmxcsr [{}]", in(reg) &new as *const u32, options(nostack, preserves_flags, readonly));
            }
            FtzGuard { old: old as u64 }
        }
        #[cfg(target_arch = "aarch64")]
        {
            let old: u64;
            // SAFETY: reading/writing FPCR only changes floating-point modes.
            unsafe {
                core::arch::asm!("mrs {}, fpcr", out(reg) old, options(nomem, nostack, preserves_flags));
                core::arch::asm!("msr fpcr, {}", in(reg) old | (1 << 24), options(nomem, nostack, preserves_flags));
            }
            FtzGuard { old }
        }
        #[cfg(not(any(target_arch = "x86_64", all(target_arch = "x86", target_feature = "sse"), target_arch = "aarch64")))]
        {
            FtzGuard { old: 0 }
        }
    }
}

impl Drop for FtzGuard {
    fn drop(&mut self) {
        #[cfg(any(target_arch = "x86_64", all(target_arch = "x86", target_feature = "sse")))]
        {
            let old = self.old as u32;
            // SAFETY: restores the value read in `new`.
            unsafe {
                core::arch::asm!("ldmxcsr [{}]", in(reg) &old as *const u32, options(nostack, preserves_flags, readonly));
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            // SAFETY: restores the value read in `new`.
            unsafe {
                core::arch::asm!("msr fpcr, {}", in(reg) self.old, options(nomem, nostack, preserves_flags));
            }
        }
    }
}
