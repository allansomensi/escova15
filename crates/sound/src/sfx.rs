//! Sound-effect designs. Every effect is built from layered voices in
//! `inst`, optionally run through a small reverb, then finished (DC removal,
//! silence trim, click-free fades, peak normalisation to -1 dBFS).
//!
//! Musical stingers share a "house key" of C major so that consecutive
//! rewards (capture → escova → point won …) sound like one family.

use crate::Sfx;
use crate::dsp::*;
use crate::inst::*;
use crate::reverb::*;

/// Peak target: -1 dBFS.
pub const PEAK: f32 = 0.891_250_9;

struct B {
    buf: Vec<f32>,
    rng: Rng,
    ks: KsScratch,
    /// Peak reduction (dB) of the mastering limiter; 0 = off.
    limit_db: f32,
}

impl B {
    fn new(len: f32, seed: u64) -> Self {
        B { buf: vec![0.0; samples(len)], rng: Rng::new(seed), ks: KsScratch::default(), limit_db: 0.0 }
    }
    /// Output slice starting at time `t` plus the RNG.
    fn s(&mut self, t: f32) -> (&mut [f32], &mut Rng) {
        let i = samples(t).min(self.buf.len());
        (&mut self.buf[i..], &mut self.rng)
    }
    fn o(&mut self, t: f32) -> &mut [f32] {
        let i = samples(t).min(self.buf.len());
        &mut self.buf[i..]
    }
    fn reverb(&mut self, size: f32, rt60: f32, damp: f32, pre: f32, wet: f32, tail: f32) {
        let mut r = Reverb::new(size, rt60, damp, pre);
        reverb_mono(&mut self.buf, &mut r, wet, tail);
    }
}

#[inline]
fn hz(m: f32) -> f32 {
    midi_hz(m)
}

// ---------------------------------------------------------------------------
// small reusable gestures

/// Pitched pop: sine sweeping `f0` → `f1` (either direction).
fn pop(o: &mut [f32], f0: f32, f1: f32, ptau: f32, tau: f32, amp: f32) {
    kick(o, f0, f1, ptau, tau, amp, 0.0);
}

/// Soft filtered click.
fn click(o: &mut [f32], fc: f32, tau: f32, amp: f32, rng: &mut Rng) {
    noise_hit(o, &NoiseHit { attack: 0.0004, tau, hp: fc * 0.45, lp: fc * 2.0, bp: Some((fc, 1.1)), len: tau * 8.0 + 0.002 }, amp, rng);
}

/// Warm harmonic tone with a pitch glide and optional closing low-pass
/// ("bonk", "womp").
#[allow(clippy::too_many_arguments)]
fn glide_tone(o: &mut [f32], f0: f32, f1: f32, glide_tau: f32, attack: f32, tau: f32, lp0: f32, lp1: f32, amp: f32, len: f32) {
    let n = samples(len).min(o.len());
    let mut ph = Phasor::default();
    let mut env = Ping::new(attack, tau);
    let gk = tau_coef(glide_tau);
    let mut d = 1.0f32;
    let mut sv = Svf::default();
    let fade = samples(0.02).min(n / 2).max(1);
    for (i, x) in o[..n].iter_mut().enumerate() {
        let f = f1 + (f0 - f1) * d;
        let lpf = lp1 + (lp0 - lp1) * d;
        d *= gk;
        let p = ph.tick(f / SR);
        let v = sin_t(p) + 0.42 * sin_t(2.0 * p) + 0.18 * sin_t(3.0 * p) + 0.07 * sin_t(4.0 * p);
        sv.set_g(svf_g(lpf), 0.8);
        let tail = if i + fade > n { (n - i) as f32 / fade as f32 } else { 1.0 };
        *x += sv.lp(v) * env.next() * amp * tail;
    }
}

/// Coin clink: inharmonic disc modes.
fn coin(o: &mut [f32], f: f32, amp: f32, rng: &mut Rng) {
    let modes = [
        (f, 1.0, 0.16),
        (f * 1.583, 0.55, 0.11),
        (f * 2.31, 0.42, 0.08),
        (f * 2.93, 0.25, 0.06),
        (f * 3.61, 0.14, 0.045),
    ];
    modal(o, &modes, amp * 0.6, 0.0006);
    click(o, 5200.0, 0.0012, amp * 0.25, rng);
}

/// Soft chime: glass bar plus a quiet octave.
fn chime(o: &mut [f32], f: f32, amp: f32, tau: f32) {
    glass(o, f, amp, tau);
    modal(o, &[(f * 2.0, 0.12, tau * 0.5), (f * 3.0, 0.05, tau * 0.3)], amp, 0.002);
}

/// Random glass pings drawn from `notes` (MIDI), denser at the start.
fn sparkle(o: &mut [f32], rng: &mut Rng, dur: f32, count: usize, notes: &[f32], amp: f32, tau: f32) {
    for k in 0..count {
        let u = (k as f32 + rng.uni()) / count as f32;
        let t = dur * u.powf(1.4);
        let m = notes[rng.below(notes.len())];
        let a = amp * (1.0 - 0.8 * u) * rng.range(0.55, 1.0);
        let i = samples(t).min(o.len());
        glass(&mut o[i..], hz(m) * cents(rng.bi() * 4.0), a, tau * rng.range(0.7, 1.2));
    }
}

/// High shimmering tremolo cluster (fairy-dust bed).
fn shimmer_bed(o: &mut [f32], notes: &[f32], dur: f32, attack: f32, amp: f32, rng: &mut Rng) {
    let n = samples(dur).min(o.len());
    let na = samples(attack).max(1);
    const CR: usize = 32;
    for &m in notes {
        let f = hz(m) / SR;
        let mut ph = Phasor::at(rng.uni());
        let mut tr = Phasor::at(rng.uni());
        let tinc = rng.range(9.0, 14.0) * CR as f32 / SR;
        let mut i = 0;
        while i < n {
            let end = (i + CR).min(n);
            let e = if i < na { smooth(i as f32 / na as f32) } else { let u = (n - i) as f32 / (n - na).max(1) as f32; u * u };
            let g = (0.6 + 0.4 * sin_t(tr.tick(tinc))) * e * amp;
            for x in o[i..end].iter_mut() {
                *x += ph.sine(f) * g;
            }
            i = end;
        }
    }
}

const PENTA_HI: [f32; 8] = [84.0, 86.0, 88.0, 91.0, 93.0, 96.0, 98.0, 100.0]; // C6..E7
const PENTA_MID: [f32; 7] = [79.0, 81.0, 84.0, 86.0, 88.0, 91.0, 93.0]; // G5..A6

fn brass_chord(b: &mut B, t: f32, notes: &[f32], hold: f32, amp: f32, bright: f32, attack: f32) {
    brass_chord_r(b, t, notes, hold, amp, bright, attack, 0.45);
}

#[allow(clippy::too_many_arguments)]
fn brass_chord_r(b: &mut B, t: f32, notes: &[f32], hold: f32, amp: f32, bright: f32, attack: f32, release: f32) {
    let mut ns = [(0f32, 1f32); 6];
    let k = notes.len().min(6);
    for (d, &m) in ns.iter_mut().zip(notes.iter()) {
        d.0 = hz(m);
    }
    let fref = hz(notes.iter().cloned().fold(0.0, f32::max) - 7.0);
    let (o, r) = b.s(t);
    let p = Brass { freq: fref, hold: samples(hold), attack, release, bright, vib: 7.0 };
    brass(o, &ns[..k], &p, amp, r);
}

fn pad_chord(b: &mut B, t: f32, notes: &[f32], hold: f32, attack: f32, release: f32, cutoff: f32, amp: f32) {
    let mut fs = [0f32; 8];
    let k = notes.len().min(8);
    for (d, &m) in fs.iter_mut().zip(notes.iter()) {
        *d = hz(m);
    }
    let (o, r) = b.s(t);
    let p = Pad { hold: samples(hold), attack, release, cutoff, detune: 8.0, voices: 2, trem: (0.0, 0.0) };
    saw_pad(o, &fs[..k], &p, amp, r);
}

// ---------------------------------------------------------------------------
// finishing

/// Fade out (raised cosine) so the buffer ends by `max` seconds.
fn cap(buf: &mut Vec<f32>, max: f32, fade: f32) {
    let n = samples(max);
    if buf.len() <= n {
        return;
    }
    buf.truncate(n);
    let f = samples(fade).min(n);
    for i in 0..f {
        let g = smooth(i as f32 / f as f32);
        buf[n - 1 - i] *= g;
    }
}

/// Transparent look-ahead peak limiter: lowers the peaks by `red_db` with a
/// 4 ms linear look-ahead ramp and an 80 ms exponential release. Used to
/// master the big reward stingers so their body is dense and loud once the
/// buffer is peak-normalised.
fn limit(buf: &mut [f32], red_db: f32) {
    let peak = buf.iter().fold(0f32, |a, &v| a.max(v.abs()));
    if peak <= 0.0 || red_db <= 0.0 {
        return;
    }
    let ceil = peak * db(-red_db);
    let mut g: Vec<f32> = buf.iter().map(|&x| if x.abs() > ceil { ceil / x.abs() } else { 1.0 }).collect();
    let step = 1.0 / samples(0.004) as f32;
    for i in (0..g.len().saturating_sub(1)).rev() {
        g[i] = g[i].min(g[i + 1] + step);
    }
    let rel = 1.0 - tau_coef(0.08);
    let mut e = 1.0f32;
    for (x, &h) in buf.iter_mut().zip(g.iter()) {
        e = (e + (1.0 - e) * rel).min(h);
        *x *= e;
    }
}

pub fn finish(mut buf: Vec<f32>) -> Vec<f32> {
    let mut dc = DcBlock::new(12.0);
    for x in buf.iter_mut() {
        *x = dc.tick(*x);
    }
    let peak = buf.iter().fold(0f32, |a, &v| a.max(v.abs()));
    if peak <= 1e-9 || !peak.is_finite() {
        return vec![0.0; 64];
    }
    // trim trailing silence (-66 dB re peak) + 8 ms
    let thr = peak * db(-66.0);
    let mut end = buf.len();
    while end > 1 && buf[end - 1].abs() < thr {
        end -= 1;
    }
    end = (end + samples(0.008)).min(buf.len());
    buf.truncate(end);
    let n = buf.len();
    // click-free fades
    let fi = samples(0.0008).min(n / 4).max(1);
    for i in 0..fi {
        buf[i] *= smooth(i as f32 / fi as f32);
    }
    let fo = samples(0.012).min(n / 3).max(1);
    for i in 0..fo {
        buf[n - 1 - i] *= smooth(i as f32 / fo as f32);
    }
    let peak = buf.iter().fold(0f32, |a, &v| a.max(v.abs()));
    let g = PEAK / peak.max(1e-9);
    for x in buf.iter_mut() {
        *x *= g;
    }
    buf
}

// ---------------------------------------------------------------------------

pub fn render(s: Sfx) -> Vec<f32> {
    let seed = 0xE5C0_0A15 ^ (s as u64).wrapping_mul(0x9E37_79B9);
    let mut b = match s {
        Sfx::UiTap => ui_tap(seed),
        Sfx::UiBack => ui_back(seed),
        Sfx::UiTab => ui_tab(seed),
        Sfx::UiToggle => ui_toggle(seed),
        Sfx::UiError => ui_error(seed),
        Sfx::CardDeal => card_deal(seed),
        Sfx::CardFlip => card_flip(seed),
        Sfx::CardPlace => card_place(seed),
        Sfx::CardSelect => card_select(seed),
        Sfx::CardDeselect => card_deselect(seed),
        Sfx::Capture => capture(seed),
        Sfx::Escova => escova(seed, false),
        Sfx::SetteBello => sette_bello(seed),
        Sfx::InitialEscova => escova(seed, true),
        Sfx::YourTurn => your_turn(seed),
        Sfx::TimerTick => timer_tick(seed),
        Sfx::TimerWarn => timer_warn(seed),
        Sfx::RoundEnd => round_end(seed),
        Sfx::ScoreTick => score_tick(seed),
        Sfx::PointWon => point_won(seed),
        Sfx::Victory => victory(seed),
        Sfx::Defeat => defeat(seed),
        Sfx::Coin => coins(seed),
        Sfx::Gem => gem(seed),
        Sfx::XpGain => xp_gain(seed),
        Sfx::LevelUp => level_up(seed),
        Sfx::TrophyUp => trophy_up(seed),
        Sfx::TrophyDown => trophy_down(seed),
        Sfx::ChestLand => chest_land(seed),
        Sfx::ChestShake => chest_shake(seed),
        Sfx::ChestOpen => chest_open(seed),
        Sfx::RevealCommon => reveal(seed, 0),
        Sfx::RevealRare => reveal(seed, 1),
        Sfx::RevealEpic => reveal(seed, 2),
        Sfx::RevealLegendary => reveal(seed, 3),
        Sfx::Unlock => unlock(seed),
        Sfx::Purchase => purchase(seed),
        Sfx::Claim => claim(seed),
        Sfx::Notify => notify(seed),
        Sfx::MatchFound => match_found(seed),
        Sfx::Countdown => countdown(seed),
        Sfx::EmotePop => emote_pop(seed),
        Sfx::Whoosh => whoosh_sfx(seed),
        Sfx::Star => star(seed),
    };
    // mastering: big rewards are limited harder so they land louder
    let lim = match s {
        Sfx::Escova | Sfx::Victory | Sfx::RevealLegendary => 7.0,
        Sfx::InitialEscova | Sfx::LevelUp | Sfx::RevealEpic | Sfx::ChestOpen | Sfx::MatchFound | Sfx::SetteBello => 5.0,
        Sfx::TrophyUp | Sfx::ChestLand | Sfx::Countdown | Sfx::Capture | Sfx::Claim | Sfx::Purchase | Sfx::Defeat | Sfx::RevealRare => 3.0,
        _ => b.limit_db,
    };
    limit(&mut b.buf, lim);
    finish(core::mem::take(&mut b.buf))
}

// ---------------------------------------------------------------------------
// UI

fn ui_tap(seed: u64) -> B {
    let mut b = B::new(0.065, seed);
    let (o, r) = b.s(0.0);
    pop(o, 930.0, 720.0, 0.006, 0.0125, 1.0);
    modal(o, &[(1580.0, 0.22, 0.006), (2350.0, 0.08, 0.003)], 1.0, 0.0008);
    click(o, 2600.0, 0.0016, 0.45, r);
    b
}

fn ui_back(seed: u64) -> B {
    let mut b = B::new(0.075, seed);
    let (o, r) = b.s(0.0);
    pop(o, 640.0, 520.0, 0.008, 0.015, 1.0);
    modal(o, &[(1120.0, 0.18, 0.007)], 1.0, 0.001);
    click(o, 1700.0, 0.0018, 0.3, r);
    b
}

fn ui_tab(seed: u64) -> B {
    let mut b = B::new(0.16, seed);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.13, 700.0, 3600.0, 1.3, 0.62, 1.0, r);
    let (o, r) = b.s(0.098);
    pop(o, 1250.0, 1050.0, 0.006, 0.011, 0.32);
    click(o, 3000.0, 0.0012, 0.22, r);
    b
}

fn ui_toggle(seed: u64) -> B {
    let mut b = B::new(0.1, seed);
    let (o, r) = b.s(0.0);
    woodblock(o, 1850.0, 0.7, 0.006, r);
    let (o, r) = b.s(0.034);
    woodblock(o, 1420.0, 0.8, 0.008, r);
    pop(o, 900.0, 760.0, 0.006, 0.014, 0.55);
    b
}

fn ui_error(seed: u64) -> B {
    let mut b = B::new(0.34, seed);
    glide_tone(b.o(0.0), 250.0, 205.0, 0.03, 0.004, 0.05, 1600.0, 700.0, 1.0, 0.15);
    glide_tone(b.o(0.125), 215.0, 172.0, 0.035, 0.004, 0.06, 1400.0, 600.0, 0.95, 0.2);
    // tiny felt thump under each for body
    pop(b.o(0.0), 150.0, 110.0, 0.01, 0.03, 0.35);
    pop(b.o(0.125), 130.0, 95.0, 0.01, 0.035, 0.35);
    b
}

// ---------------------------------------------------------------------------
// Cards

fn card_deal(seed: u64) -> B {
    let mut b = B::new(0.14, seed);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.1, 1500.0, 4200.0, 0.55, 0.6, 0.9, r);
    let (o, r) = b.s(0.082);
    pop(o, 200.0, 128.0, 0.01, 0.02, 0.4);
    noise_hit(o, &NoiseHit { attack: 0.0008, tau: 0.01, hp: 250.0, lp: 1600.0, bp: None, len: 0.05 }, 0.6, r);
    click(o, 2200.0, 0.0015, 0.15, r);
    b
}

fn card_flip(seed: u64) -> B {
    let mut b = B::new(0.1, seed);
    let (o, r) = b.s(0.0);
    noise_hit(o, &NoiseHit { attack: 0.0006, tau: 0.0045, hp: 1400.0, lp: 7500.0, bp: Some((3600.0, 1.3)), len: 0.035 }, 1.0, r);
    modal(o, &[(1250.0, 0.25, 0.007)], 1.0, 0.0006);
    let (o, r) = b.s(0.024);
    noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.008, hp: 900.0, lp: 6000.0, bp: Some((2500.0, 1.0)), len: 0.05 }, 0.6, r);
    pop(o, 380.0, 240.0, 0.008, 0.01, 0.12);
    b
}

fn card_place(seed: u64) -> B {
    let mut b = B::new(0.14, seed);
    let (o, r) = b.s(0.0);
    noise_hit(o, &NoiseHit { attack: 0.0007, tau: 0.016, hp: 260.0, lp: 3200.0, bp: None, len: 0.1 }, 1.1, r);
    noise_hit(o, &NoiseHit { attack: 0.0007, tau: 0.01, hp: 0.0, lp: 0.0, bp: Some((950.0, 1.6)), len: 0.06 }, 0.8, r);
    pop(o, 220.0, 135.0, 0.012, 0.028, 0.55);
    b
}

fn card_select(seed: u64) -> B {
    let mut b = B::new(0.22, seed);
    let (o, r) = b.s(0.0);
    woodblock(o, 2050.0, 0.35, 0.005, r);
    let o = b.o(0.004);
    glass(o, hz(88.0), 0.55, 0.075); // E6
    modal(o, &[(hz(100.0), 0.08, 0.04)], 1.0, 0.001);
    b
}

fn card_deselect(seed: u64) -> B {
    let mut b = B::new(0.16, seed);
    let (o, r) = b.s(0.0);
    woodblock(o, 1500.0, 0.3, 0.005, r);
    let o = b.o(0.004);
    glass(o, hz(83.0), 0.32, 0.05); // B5
    b
}

fn capture(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.24, 450.0, 3200.0, 0.9, 0.82, 0.85, r);
    for (k, t) in [0.05f32, 0.1, 0.145].iter().enumerate() {
        let (o, r) = b.s(*t);
        noise_hit(o, &NoiseHit { attack: 0.0008, tau: 0.004, hp: 1200.0, lp: 6000.0, bp: Some((3000.0 - k as f32 * 300.0, 1.2)), len: 0.03 }, 0.25, r);
    }
    chime(b.o(0.19), hz(79.0), 0.75, 0.32); // G5
    chime(b.o(0.29), hz(84.0), 0.85, 0.45); // C6
    modal(b.o(0.29), &[(hz(72.0), 0.25, 0.3)], 1.0, 0.003); // warm C5 under the resolve
    b.reverb(0.8, 0.9, 6500.0, 0.008, 0.28, 0.6);
    cap(&mut b.buf, 0.95, 0.2);
    b
}

/// The big moment. `light` renders the dealer's initial escova.
fn escova(seed: u64, light: bool) -> B {
    let mut b = B::new(if light { 1.2 } else { 1.6 }, seed);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.34, 280.0, 4200.0, 0.8, 0.86, 0.6, r);
    if light {
        // "ta-DAA" in G
        brass_chord(&mut b, 0.2, &[67.0], 0.07, 0.42, 0.75, 0.01);
        brass_chord(&mut b, 0.3, &[62.0, 67.0, 71.0, 74.0], 0.32, 0.3, 0.75, 0.014);
        let (o, r) = b.s(0.3);
        timpani(o, hz(43.0), 0.45, 0.3, r);
        let (o, r) = b.s(0.33);
        sparkle(o, r, 0.6, 9, &[79.0, 83.0, 86.0, 91.0, 95.0, 98.0], 0.22, 0.25);
        b.reverb(1.0, 1.1, 6000.0, 0.012, 0.3, 0.8);
        cap(&mut b.buf, 1.45, 0.35);
    } else {
        // "ta-ta-DAAA" in C
        brass_chord(&mut b, 0.17, &[67.0, 55.0], 0.06, 0.4, 0.8, 0.008);
        brass_chord(&mut b, 0.27, &[67.0, 55.0], 0.06, 0.45, 0.85, 0.008);
        brass_chord(&mut b, 0.37, &[48.0, 60.0, 64.0, 67.0, 72.0], 0.46, 0.34, 0.95, 0.012);
        let (o, r) = b.s(0.37);
        timpani(o, hz(48.0), 0.45, 0.35, r);
        kick(o, 105.0, 46.0, 0.045, 0.2, 0.5, 0.15);
        noise_hit(o, &NoiseHit { attack: 0.002, tau: 0.32, hp: 5000.0, lp: 11000.0, bp: None, len: 1.4 }, 0.09, r);
        let (o, r) = b.s(0.4);
        sparkle(o, r, 1.0, 20, &PENTA_HI, 0.26, 0.28);
        let (o, r) = b.s(0.42);
        shimmer_bed(o, &[96.0, 100.0, 103.0], 1.0, 0.15, 0.035, r);
        b.reverb(1.25, 1.3, 6500.0, 0.015, 0.34, 1.0);
        cap(&mut b.buf, 1.85, 0.45);
    }
    b
}

fn sette_bello(seed: u64) -> B {
    let mut b = B::new(1.05, seed);
    let notes = [79.0, 84.0, 88.0, 91.0, 96.0]; // G5 C6 E6 G6 C7
    for (k, &m) in notes.iter().enumerate() {
        let t = k as f32 * 0.068;
        bell(b.o(t), hz(m), 0.55 + 0.08 * k as f32, 0.5, 0.65);
    }
    let (o, r) = b.s(0.05);
    shimmer_bed(o, &[100.0, 103.0, 108.0], 0.85, 0.3, 0.03, r);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.45, 1800.0, 7500.0, 1.6, 0.8, 0.12, r);
    let (o, r) = b.s(0.32);
    sparkle(o, r, 0.6, 12, &PENTA_HI, 0.2, 0.25);
    modal(b.o(0.27), &[(hz(60.0), 0.35, 0.45), (hz(67.0), 0.2, 0.4)], 1.0, 0.01); // warm root
    b.reverb(1.0, 1.25, 7000.0, 0.01, 0.32, 0.8);
    cap(&mut b.buf, 1.3, 0.35);
    b
}

fn your_turn(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    for (t, m, a) in [(0.0f32, 76.0f32, 0.85f32), (0.17, 81.0, 1.0)] {
        let o = b.o(t);
        fm(o, &Fm { f: hz(m), ratio: 1.0, index: 1.1, index_tau: 0.12, attack: 0.004, tau: 0.34, len: samples(1.2) }, a);
        modal(o, &[(hz(m + 12.0), 0.12, 0.15), (hz(m) * 2.76, 0.05, 0.06)], a, 0.003);
    }
    b.reverb(0.9, 1.0, 6000.0, 0.01, 0.22, 0.5);
    cap(&mut b.buf, 1.1, 0.25);
    b
}

fn timer_tick(seed: u64) -> B {
    let mut b = B::new(0.09, seed);
    let (o, r) = b.s(0.0);
    woodblock(o, 960.0, 1.0, 0.018, r);
    pop(o, 420.0, 330.0, 0.008, 0.012, 0.22);
    b
}

fn timer_warn(seed: u64) -> B {
    let mut b = B::new(0.22, seed);
    for (t, f, a) in [(0.0f32, 1240.0f32, 0.85f32), (0.085, 1310.0, 1.0)] {
        let (o, r) = b.s(t);
        woodblock(o, f, a, 0.016, r);
        pop(o, 190.0, 150.0, 0.01, 0.03, 0.3 * a);
    }
    b
}

fn round_end(seed: u64) -> B {
    let mut b = B::new(1.0, seed);
    let seq = [(0.0f32, 72.0f32), (0.075, 76.0), (0.15, 79.0), (0.235, 84.0)];
    for &(t, m) in &seq {
        mallet(b.o(t), hz(m), 0.7, 0.16);
    }
    mallet(b.o(0.235), hz(88.0), 0.4, 0.3);
    pad_chord(&mut b, 0.2, &[60.0, 64.0, 67.0], 0.25, 0.04, 0.8, 2200.0, 0.12);
    b.reverb(0.9, 1.0, 6500.0, 0.01, 0.25, 0.6);
    cap(&mut b.buf, 1.0, 0.25);
    b
}

fn score_tick(seed: u64) -> B {
    let mut b = B::new(0.045, seed);
    modal(b.o(0.0), &[(1660.0, 1.0, 0.0085), (3320.0, 0.1, 0.004)], 1.0, 0.0012);
    b
}

fn point_won(seed: u64) -> B {
    let mut b = B::new(0.7, seed);
    let (o, r) = b.s(0.0);
    let f = hz(88.0); // E6
    modal(o, &[(f, 1.0, 0.28), (f * 2.0, 0.35, 0.16), (f * 2.76, 0.22, 0.1), (f * 4.1, 0.08, 0.05)], 0.7, 0.0008);
    click(o, 4500.0, 0.001, 0.15, r);
    glass(b.o(0.06), hz(95.0), 0.22, 0.18); // B6 sparkle
    b.reverb(0.8, 0.8, 7000.0, 0.008, 0.18, 0.4);
    cap(&mut b.buf, 0.8, 0.2);
    b
}

// ---------------------------------------------------------------------------
// Match result

fn victory(seed: u64) -> B {
    let mut b = B::new(3.7, seed);
    // melody (brass lead + octave-down double)
    let mel = [
        (0.0f32, 67.0f32, 0.11f32),
        (0.15, 72.0, 0.11),
        (0.30, 76.0, 0.11),
        (0.45, 79.0, 0.46),
        (0.98, 76.0, 0.11),
        (1.13, 79.0, 0.11),
        (1.28, 81.0, 0.38),
        (1.73, 83.0, 0.11),
        (1.88, 84.0, 1.15),
    ];
    for (k, &(t, m, d)) in mel.iter().enumerate() {
        let rel = if k == mel.len() - 1 { 0.8 } else { 0.3 };
        let (o, r) = b.s(t);
        brass(o, &[(hz(m), 1.0), (hz(m - 12.0), 0.55)], &Brass { freq: hz(m), hold: samples(d), attack: 0.012, release: rel, bright: 0.8, vib: 10.0 }, 0.42, r);
    }
    // harmony: brass section + strings
    let chords: [(f32, f32, &[f32]); 4] = [
        (0.45, 0.48, &[55.0, 60.0, 64.0]),
        (1.28, 0.4, &[57.0, 60.0, 65.0]),
        (1.73, 0.13, &[55.0, 59.0, 62.0]),
        (1.88, 1.15, &[48.0, 60.0, 64.0, 67.0]),
    ];
    for (k, &(t, d, notes)) in chords.iter().enumerate() {
        let last = k == chords.len() - 1;
        brass_chord_r(&mut b, t, notes, d, 0.18, 0.6, 0.015, if last { 0.7 } else { 0.3 });
        pad_chord(&mut b, t, notes, d + 0.05, 0.08, if last { 1.1 } else { 0.45 }, 3200.0, 0.12);
    }
    pad_chord(&mut b, 0.0, &[48.0, 55.0, 64.0], 0.42, 0.12, 0.5, 2500.0, 0.09);
    // timpani: opening hit, roll into the final chord, final hit
    let (o, r) = b.s(0.0);
    timpani(o, hz(48.0), 0.55, 0.4, r);
    let (o, r) = b.s(1.28);
    timpani(o, hz(41.0), 0.35, 0.3, r);
    for k in 0..7 {
        let t = 1.53 + k as f32 * 0.048;
        let (o, r) = b.s(t);
        timpani(o, hz(43.0), 0.09 + 0.04 * k as f32, 0.14, r);
    }
    let (o, r) = b.s(1.88);
    timpani(o, hz(48.0), 0.75, 0.55, r);
    kick(o, 95.0, 44.0, 0.05, 0.3, 0.6, 0.1);
    noise_hit(o, &NoiseHit { attack: 0.003, tau: 0.55, hp: 4500.0, lp: 11000.0, bp: None, len: 2.0 }, 0.08, r);
    // shimmer on the final chord
    let (o, r) = b.s(1.92);
    sparkle(o, r, 1.3, 18, &PENTA_HI, 0.2, 0.25);
    let (o, r) = b.s(1.95);
    shimmer_bed(o, &[96.0, 100.0, 103.0, 108.0], 1.4, 0.25, 0.025, r);
    b.reverb(1.35, 1.7, 6500.0, 0.018, 0.3, 1.0);
    cap(&mut b.buf, 4.0, 0.6);
    b
}

fn defeat(seed: u64) -> B {
    let mut b = B::new(2.8, seed);
    let mel = [(0.0f32, 79.0f32, 0.32f32), (0.38, 76.0, 0.32), (0.76, 74.0, 0.4), (1.22, 72.0, 1.0)];
    for &(t, m, d) in &mel {
        let (o, r) = b.s(t);
        epiano(o, hz(m), 0.42, samples(d), r);
    }
    // gentle chords: Am7 -> Fmaj7 -> C(add9): soft strings + vibraphone-like
    // mallet chord (cheap modal voices)
    let ch: [(f32, f32, &[f32]); 3] = [
        (0.0, 0.76, &[57.0, 60.0, 64.0, 67.0]),
        (0.76, 0.46, &[53.0, 57.0, 60.0, 64.0]),
        (1.22, 1.1, &[48.0, 55.0, 62.0, 64.0]),
    ];
    for (c, &(t, d, notes)) in ch.iter().enumerate() {
        let last = c == ch.len() - 1;
        pad_chord(&mut b, t, notes, d, 0.18, if last { 1.6 } else { 0.6 }, 1700.0, 0.1);
        for (k, &m) in notes.iter().enumerate() {
            let f = hz(m);
            let tau = if last { 0.9 } else { 0.45 };
            modal(b.o(t + 0.014 * k as f32), &[(f, 1.0, tau), (f * 2.0, 0.18, tau * 0.4), (f * 3.0, 0.05, tau * 0.2)], 0.13, 0.004);
        }
    }
    b.reverb(1.2, 1.6, 5000.0, 0.015, 0.3, 1.0);
    cap(&mut b.buf, 3.0, 0.6);
    b
}

// ---------------------------------------------------------------------------
// Economy / progression

fn coins(seed: u64) -> B {
    let mut b = B::new(0.55, seed);
    for (t, f, a) in [(0.0f32, 1880.0f32, 1.0f32), (0.072, 2230.0, 0.8), (0.138, 2010.0, 0.65)] {
        let (o, r) = b.s(t);
        coin(o, f, a, r);
    }
    b.reverb(0.6, 0.5, 8000.0, 0.005, 0.12, 0.3);
    cap(&mut b.buf, 0.6, 0.15);
    b
}

fn gem(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    for (k, m) in [79.0f32, 84.0, 88.0, 91.0].iter().enumerate() {
        glass(b.o(k as f32 * 0.045), hz(*m), 0.55 + 0.1 * k as f32, 0.22);
    }
    let (o, r) = b.s(0.15);
    sparkle(o, r, 0.45, 9, &[96.0, 98.0, 100.0, 103.0], 0.16, 0.16);
    let (o, r) = b.s(0.0);
    noise_hit(o, &NoiseHit { attack: 0.05, tau: 0.15, hp: 7000.0, lp: 12000.0, bp: None, len: 0.6 }, 0.04, r);
    b.reverb(0.9, 1.0, 8000.0, 0.01, 0.28, 0.6);
    cap(&mut b.buf, 0.95, 0.25);
    b
}

fn xp_gain(seed: u64) -> B {
    let mut b = B::new(0.55, seed);
    let n = samples(0.45);
    {
        let o = b.o(0.0);
        let mut ph = Phasor::default();
        let mut ph2 = Phasor::default();
        for (i, x) in o[..n].iter_mut().enumerate() {
            let t = i as f32 / n as f32;
            let f = 480.0 * (2.2f32).powf(t);
            let e = if t < 0.72 { smooth(t / 0.72) } else { smooth((1.0 - t) / 0.28) };
            *x += (ph.sine(f / SR) + 0.3 * ph2.sine(2.0 * f / SR)) * e * 0.5;
        }
    }
    let (o, r) = b.s(0.0);
    whoosh(o, 0.45, 900.0, 4200.0, 1.2, 0.75, 0.25, r);
    glass(b.o(0.32), hz(84.0), 0.2, 0.12);
    b
}

fn level_up(seed: u64) -> B {
    let mut b = B::new(1.5, seed);
    let arp = [72.0f32, 76.0, 79.0, 84.0, 88.0, 91.0];
    for (k, &m) in arp.iter().enumerate() {
        let t = k as f32 * 0.055;
        let mut s = core::mem::take(&mut b.ks);
        let (o, r) = b.s(t);
        ks(o, &Pluck { freq: hz(m), t60: 0.6, bright: 0.75, damp: 0.15, pick: 0.2, hold: usize::MAX, mute_t60: 0.1 }, &[(0, 0.4)], r, &mut s);
        b.ks = s;
        glass(b.o(t), hz(m + 12.0), 0.18, 0.12);
    }
    brass_chord(&mut b, 0.36, &[60.0, 64.0, 67.0, 72.0], 0.42, 0.25, 0.8, 0.012);
    for &m in &[84.0f32, 88.0, 91.0] {
        bell(b.o(0.36), hz(m), 0.3, 0.5, 0.5);
    }
    let (o, r) = b.s(0.36);
    kick(o, 110.0, 50.0, 0.04, 0.14, 0.4, 0.1);
    sparkle(o, r, 0.8, 14, &PENTA_HI, 0.18, 0.25);
    b.reverb(1.1, 1.3, 6500.0, 0.012, 0.3, 0.9);
    cap(&mut b.buf, 1.65, 0.4);
    b
}

fn trophy_up(seed: u64) -> B {
    let mut b = B::new(0.75, seed);
    brass_chord(&mut b, 0.0, &[67.0, 55.0], 0.07, 0.4, 0.75, 0.008);
    brass_chord(&mut b, 0.11, &[60.0, 64.0, 67.0, 72.0], 0.3, 0.3, 0.85, 0.012);
    let (o, r) = b.s(0.12);
    sparkle(o, r, 0.4, 7, &PENTA_HI, 0.16, 0.2);
    b.reverb(0.9, 0.9, 6500.0, 0.01, 0.24, 0.5);
    cap(&mut b.buf, 0.9, 0.25);
    b
}

fn trophy_down(seed: u64) -> B {
    let mut b = B::new(0.55, seed);
    glide_tone(b.o(0.0), 300.0, 205.0, 0.16, 0.02, 0.2, 1900.0, 380.0, 1.0, 0.5);
    glide_tone(b.o(0.0), 150.0, 102.0, 0.16, 0.03, 0.18, 800.0, 300.0, 0.35, 0.5);
    b.reverb(0.8, 0.7, 4000.0, 0.008, 0.15, 0.3);
    cap(&mut b.buf, 0.65, 0.15);
    b
}

// ---------------------------------------------------------------------------
// Chests

fn wood_body(o: &mut [f32], amp: f32, scale: f32) {
    modal(o, &[(170.0 * scale, 0.6, 0.06), (262.0 * scale, 0.42, 0.045), (409.0 * scale, 0.3, 0.03), (655.0 * scale, 0.14, 0.02)], amp, 0.001);
}

fn rattle(o: &mut [f32], rng: &mut Rng, dur: f32, count: usize, amp: f32) {
    for k in 0..count {
        let u = (k as f32 + rng.uni()) / count as f32;
        let i = samples(dur * u).min(o.len());
        let a = amp * (1.0 - 0.75 * u) * rng.range(0.5, 1.0);
        let f = rng.range(800.0, 1900.0);
        let mut sub = Rng::new(rng.next_u64());
        woodblock(&mut o[i..], f, a, 0.007, &mut sub);
    }
}

fn chest_land(seed: u64) -> B {
    let mut b = B::new(0.7, seed);
    let (o, r) = b.s(0.0);
    kick(o, 96.0, 47.0, 0.03, 0.15, 1.0, 0.25);
    wood_body(o, 0.85, 1.0);
    noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.028, hp: 60.0, lp: 1300.0, bp: None, len: 0.2 }, 0.65, r);
    let (o, r) = b.s(0.03);
    rattle(o, r, 0.33, 11, 0.16);
    for k in 0..3 {
        let (o, r) = b.s(0.05 + 0.06 * k as f32);
        coin(o, r.range(2400.0, 3300.0), 0.05, r);
    }
    let o = b.o(0.13);
    kick(o, 80.0, 50.0, 0.02, 0.07, 0.32, 0.05);
    wood_body(o, 0.3, 1.1);
    b.reverb(0.7, 0.6, 3500.0, 0.006, 0.14, 0.4);
    cap(&mut b.buf, 0.8, 0.2);
    b
}

/// Wooden creak: irregular stick-slip impulses through wood resonances.
fn creak(o: &mut [f32], dur: f32, rate0: f32, rate1: f32, amp: f32, rng: &mut Rng) {
    let n = samples(dur).min(o.len());
    let mut r1 = Svf::new(620.0, 6.0);
    let mut r2 = Svf::new(1350.0, 7.0);
    let mut r3 = Svf::new(2300.0, 6.0);
    let mut ph = 0.0f32;
    for (i, x) in o[..n].iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        let rate = rate0 + (rate1 - rate0) * t;
        ph += rate * (1.0 + 0.35 * rng.bi()) / SR;
        let imp = if ph >= 1.0 {
            ph -= 1.0;
            rng.range(0.5, 1.0)
        } else {
            0.0
        };
        let e = (t * 8.0).min(1.0) * smooth((1.0 - t) * 3.0);
        *x += (r1.bp(imp) * 1.0 + r2.bp(imp) * 0.6 + r3.bp(imp) * 0.25) * e * amp;
    }
}

fn chest_shake(seed: u64) -> B {
    let mut b = B::new(0.85, seed);
    for (k, t) in [0.0f32, 0.21, 0.42].iter().enumerate() {
        let a = 1.0 - 0.12 * k as f32;
        let (o, r) = b.s(*t);
        wood_body(o, 0.55 * a, 1.25 + 0.06 * k as f32);
        kick(o, 120.0, 70.0, 0.015, 0.04, 0.35 * a, 0.1);
        let mut sub = Rng::new(r.next_u64());
        rattle(o, &mut sub, 0.09, 5, 0.2 * a);
        creak(o, 0.17, 55.0 + 10.0 * k as f32, 95.0, 0.9 * a, r);
    }
    b.reverb(0.6, 0.5, 4000.0, 0.005, 0.12, 0.3);
    cap(&mut b.buf, 0.9, 0.15);
    b
}

fn chest_open(seed: u64) -> B {
    let mut b = B::new(1.6, seed);
    let (o, r) = b.s(0.0);
    wood_body(o, 0.8, 1.15);
    kick(o, 120.0, 52.0, 0.03, 0.12, 0.75, 0.3);
    noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.035, hp: 100.0, lp: 2200.0, bp: None, len: 0.25 }, 0.55, r);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.5, 380.0, 5200.0, 0.9, 0.7, 0.55, r);
    pad_chord(&mut b, 0.06, &[72.0, 76.0, 79.0, 83.0], 0.55, 0.35, 1.6, 4200.0, 0.11);
    bell(b.o(0.34), hz(84.0), 0.35, 0.55, 0.55);
    bell(b.o(0.42), hz(91.0), 0.22, 0.5, 0.5);
    let (o, r) = b.s(0.12);
    sparkle(o, r, 0.9, 16, &PENTA_HI, 0.2, 0.25);
    let (o, r) = b.s(0.2);
    shimmer_bed(o, &[96.0, 100.0, 103.0], 0.9, 0.3, 0.025, r);
    b.reverb(1.1, 1.3, 6500.0, 0.012, 0.3, 0.9);
    cap(&mut b.buf, 1.8, 0.45);
    b
}

fn reveal(seed: u64, tier: u8) -> B {
    match tier {
        0 => {
            let mut b = B::new(0.3, seed);
            let (o, r) = b.s(0.0);
            pop(o, 360.0, 980.0, 0.012, 0.045, 1.0);
            click(o, 2400.0, 0.0015, 0.25, r);
            glass(b.o(0.05), hz(91.0), 0.12, 0.1);
            b.reverb(0.7, 0.5, 6000.0, 0.005, 0.12, 0.25);
            cap(&mut b.buf, 0.35, 0.1);
            b
        }
        1 => {
            let mut b = B::new(0.8, seed);
            let (o, r) = b.s(0.0);
            pop(o, 330.0, 900.0, 0.012, 0.05, 1.0);
            click(o, 2400.0, 0.0015, 0.25, r);
            chime(b.o(0.06), hz(88.0), 0.6, 0.38);
            chime(b.o(0.13), hz(95.0), 0.5, 0.42);
            let (o, r) = b.s(0.15);
            sparkle(o, r, 0.4, 6, &PENTA_HI, 0.14, 0.2);
            b.reverb(0.9, 1.0, 7000.0, 0.01, 0.25, 0.5);
            cap(&mut b.buf, 0.95, 0.25);
            b
        }
        2 => {
            let mut b = B::new(1.3, seed);
            let (o, r) = b.s(0.0);
            pop(o, 260.0, 760.0, 0.015, 0.06, 1.0);
            kick(o, 110.0, 50.0, 0.03, 0.12, 0.6, 0.15);
            click(o, 2000.0, 0.002, 0.25, r);
            let arp = [72.0f32, 76.0, 79.0, 83.0, 86.0];
            for (k, &m) in arp.iter().enumerate() {
                bell(b.o(0.05 + k as f32 * 0.035), hz(m), 0.3, 0.6, 0.55);
            }
            pad_chord(&mut b, 0.04, &[60.0, 64.0, 67.0, 71.0, 74.0], 0.45, 0.12, 1.5, 3800.0, 0.1);
            let (o, r) = b.s(0.18);
            sparkle(o, r, 0.8, 14, &PENTA_HI, 0.17, 0.25);
            b.reverb(1.15, 1.4, 6500.0, 0.012, 0.32, 0.9);
            cap(&mut b.buf, 1.55, 0.4);
            b
        }
        _ => {
            let mut b = B::new(2.3, seed);
            // swell up to the reveal at 0.5 s
            let (o, r) = b.s(0.0);
            whoosh(o, 0.52, 250.0, 4000.0, 1.0, 0.92, 0.45, r);
            let (o, r) = b.s(0.0);
            choir(o, &[hz(48.0), hz(55.0), hz(64.0), hz(67.0), hz(72.0)], samples(1.35), 0.5, 1.2, 0.4, r);
            pad_chord(&mut b, 0.0, &[60.0, 64.0, 67.0, 76.0], 1.3, 0.45, 1.2, 3000.0, 0.06);
            let (o, r) = b.s(0.5);
            kick(o, 78.0, 38.0, 0.06, 0.38, 0.55, 0.2);
            timpani(o, hz(36.0), 0.45, 0.5, r);
            noise_hit(o, &NoiseHit { attack: 0.002, tau: 0.6, hp: 4500.0, lp: 10000.0, bp: None, len: 2.0 }, 0.07, r);
            for (k, &m) in [84.0f32, 91.0, 88.0, 96.0].iter().enumerate() {
                bell(b.o(0.52 + 0.13 * k as f32), hz(m), 0.32, 0.8, 0.6);
            }
            let (o, r) = b.s(0.55);
            sparkle(o, r, 1.4, 26, &PENTA_HI, 0.18, 0.3);
            let (o, r) = b.s(0.6);
            shimmer_bed(o, &[96.0, 100.0, 103.0, 108.0], 1.4, 0.3, 0.02, r);
            b.reverb(1.45, 2.0, 6000.0, 0.02, 0.34, 1.2);
            cap(&mut b.buf, 2.6, 0.6);
            b
        }
    }
}

// ---------------------------------------------------------------------------
// Misc UI rewards

fn unlock(seed: u64) -> B {
    let mut b = B::new(0.75, seed);
    let o = b.o(0.0);
    modal(o, &[(2750.0, 0.8, 0.012), (4100.0, 0.45, 0.008), (6050.0, 0.2, 0.005)], 0.8, 0.0005);
    let (o, r) = b.s(0.052);
    modal(o, &[(2150.0, 0.8, 0.014), (3300.0, 0.4, 0.009)], 0.85, 0.0005);
    modal(o, &[(420.0, 0.6, 0.02), (980.0, 0.3, 0.012)], 0.8, 0.001);
    click(o, 1800.0, 0.002, 0.3, r);
    chime(b.o(0.13), hz(79.0), 0.55, 0.32);
    chime(b.o(0.215), hz(84.0), 0.65, 0.42);
    b.reverb(0.85, 0.9, 7000.0, 0.008, 0.22, 0.5);
    cap(&mut b.buf, 0.95, 0.25);
    b
}

fn purchase(seed: u64) -> B {
    let mut b = B::new(0.75, seed);
    let (o, r) = b.s(0.0);
    pop(o, 380.0, 880.0, 0.012, 0.035, 0.8);
    click(o, 2400.0, 0.0015, 0.2, r);
    let (o, r) = b.s(0.06);
    coin(o, 2150.0, 0.55, r);
    let (o, r) = b.s(0.105);
    coin(o, 2480.0, 0.45, r);
    bell(b.o(0.075), hz(91.0), 0.55, 0.42, 0.85); // G6 "ching"
    bell(b.o(0.075), hz(84.0), 0.25, 0.35, 0.5);
    b.reverb(0.85, 0.85, 7500.0, 0.008, 0.2, 0.5);
    cap(&mut b.buf, 0.95, 0.25);
    b
}

fn claim(seed: u64) -> B {
    let mut b = B::new(0.85, seed);
    let arp = [72.0f32, 74.0, 76.0, 79.0, 81.0, 84.0, 88.0];
    for (k, &m) in arp.iter().enumerate() {
        glass(b.o(k as f32 * 0.036), hz(m), 0.38 + 0.04 * k as f32, 0.16);
    }
    let (o, r) = b.s(0.0);
    whoosh(o, 0.3, 800.0, 6000.0, 1.1, 0.8, 0.3, r);
    bell(b.o(0.25), hz(96.0), 0.25, 0.45, 0.4);
    let (o, r) = b.s(0.25);
    sparkle(o, r, 0.45, 9, &PENTA_HI, 0.16, 0.2);
    b.reverb(0.95, 1.0, 7000.0, 0.01, 0.26, 0.6);
    cap(&mut b.buf, 1.0, 0.25);
    b
}

fn notify(seed: u64) -> B {
    let mut b = B::new(0.7, seed);
    let o = b.o(0.0);
    fm(o, &Fm { f: hz(81.0), ratio: 1.0, index: 0.9, index_tau: 0.1, attack: 0.004, tau: 0.3, len: samples(1.0) }, 0.9);
    modal(o, &[(hz(93.0), 0.1, 0.15), (hz(81.0) * 2.76, 0.04, 0.06)], 1.0, 0.003);
    b.reverb(0.85, 0.9, 6000.0, 0.01, 0.2, 0.45);
    cap(&mut b.buf, 0.85, 0.2);
    b
}

fn match_found(seed: u64) -> B {
    let mut b = B::new(1.35, seed);
    // hit: low power-chord stab + boom + crash
    brass_chord(&mut b, 0.0, &[36.0, 43.0, 48.0, 55.0], 0.16, 0.32, 0.7, 0.008);
    let (o, r) = b.s(0.0);
    kick(o, 85.0, 40.0, 0.05, 0.3, 1.0, 0.25);
    timpani(o, hz(36.0), 0.55, 0.4, r);
    noise_hit(o, &NoiseHit { attack: 0.002, tau: 0.35, hp: 3500.0, lp: 10000.0, bp: None, len: 1.2 }, 0.09, r);
    // rising whoosh + rising tone
    let (o, r) = b.s(0.18);
    whoosh(o, 1.05, 300.0, 6000.0, 1.4, 0.93, 0.6, r);
    let n = samples(1.05);
    let o = b.o(0.18);
    let mut ph = Phasor::default();
    let mut sv = Svf::default();
    let n = n.min(o.len());
    for (i, x) in o[..n].iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        let f = 110.0 * (4.0f32).powf(t);
        sv.set_g(svf_g(f * 3.0 + 400.0), 0.9);
        let e = smooth(t / 0.9) * smooth((1.0 - t) * 12.0);
        *x += sv.lp(ph.saw(f / SR)) * e * 0.12;
    }
    b.reverb(1.1, 1.2, 6000.0, 0.012, 0.25, 0.7);
    cap(&mut b.buf, 1.5, 0.3);
    b
}

fn countdown(seed: u64) -> B {
    let mut b = B::new(0.5, seed);
    let (o, r) = b.s(0.0);
    kick(o, 165.0, 78.0, 0.03, 0.13, 1.0, 0.3);
    modal(o, &[(118.0, 0.4, 0.12), (188.0, 0.3, 0.08), (262.0, 0.15, 0.05)], 0.8, 0.002);
    noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.014, hp: 200.0, lp: 2600.0, bp: None, len: 0.08 }, 0.5, r);
    b.reverb(0.9, 0.8, 4000.0, 0.008, 0.2, 0.4);
    cap(&mut b.buf, 0.65, 0.2);
    b
}

fn emote_pop(seed: u64) -> B {
    let mut b = B::new(0.25, seed);
    let (o, r) = b.s(0.0);
    pop(o, 280.0, 1250.0, 0.014, 0.03, 1.0);
    click(o, 1800.0, 0.0015, 0.2, r);
    pop(b.o(0.062), 480.0, 1550.0, 0.012, 0.022, 0.5);
    b
}

fn whoosh_sfx(seed: u64) -> B {
    let mut b = B::new(0.36, seed);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.34, 330.0, 2400.0, 0.9, 0.48, 1.0, r);
    whoosh(o, 0.3, 1400.0, 5200.0, 0.6, 0.5, 0.28, r);
    b
}

fn star(seed: u64) -> B {
    let mut b = B::new(0.7, seed);
    glass(b.o(0.0), hz(96.0), 0.55, 0.3);
    bell(b.o(0.0), hz(84.0), 0.4, 0.4, 0.5);
    let (o, r) = b.s(0.04);
    sparkle(o, r, 0.4, 6, &PENTA_MID, 0.18, 0.2);
    b.reverb(0.9, 1.0, 7500.0, 0.008, 0.25, 0.5);
    cap(&mut b.buf, 0.85, 0.2);
    b
}
