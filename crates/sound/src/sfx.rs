//! Sound-effect designs. Every effect is built from layered voices in
//! `inst`, optionally run through a small reverb, then mastered (DC removal,
//! silence trim, click-free fades, a loudness target under a true-peak
//! ceiling).
//!
//! The table and card foley is modelled on card stock and baize: the air a
//! card pushes out as it lands, the crisp edge of the paper, friction grain
//! as it slides, the damped table under the cloth. The frequent sounds come
//! in several *takes* (a little different in pitch, timing, brightness and
//! balance), so a deal or a run of captures never repeats the same sample.
//!
//! The musical feedback uses the instruments of the music: mandolin,
//! nylon-string guitar, accordion, soft brass, bells. It shares a "house key"
//! of C major, so consecutive rewards (capture → escova → point won …) sound
//! like one family.

use crate::dsp::*;
use crate::inst::*;
use crate::meter::{loudness, true_peak_db};
use crate::reverb::*;
use crate::{Sfx, TakeOrder};

/// Peak target of the music masters: -1 dBFS.
pub const PEAK: f32 = 0.891_250_9;

/// True-peak ceiling of every effect, dBTP.
pub const CEILING_DB: f32 = -1.0;

/// Most gain reduction the mastering limiter may apply to reach a loudness
/// target (dB); a louder target leaves the sound quieter instead.
const MAX_LIMIT_DB: f32 = 8.0;

/// Loudness of each effect (LUFS, momentary, mono): the mix between them.
/// Foley and interface sounds sit low, since they come by the hundred;
/// musical feedback sits in the middle and the big moments on top.
pub(crate) fn target(s: Sfx) -> f32 {
    use Sfx::*;
    match s {
        UiTap => -28.5,
        UiBack => -29.0,
        UiToggle => -28.0,
        UiTab => -25.5,
        UiError => -22.0,
        CardDeal => -25.0,
        CardPlace => -25.5,
        CardFlip => -25.5,
        CardSelect => -24.5,
        CardDeselect => -26.5,
        Shuffle => -21.5,
        Sweep => -21.0,
        ScoreTick => -28.0,
        TimerTick => -26.5,
        TimerWarn => -23.5,
        ChatPop => -21.0,
        Whoosh => -22.0,
        Capture => -16.5,
        PointWon => -16.0,
        Star => -13.5,
        Coin => -16.5,
        Gem => -16.5,
        XpGain => -17.5,
        Notify => -16.0,
        YourTurn => -15.0,
        RoundEnd => -14.5,
        Unlock => -14.5,
        Purchase => -13.5,
        Claim => -13.5,
        ChestShake => -21.0,
        ChestLand => -18.0,
        Countdown => -18.0,
        MatchFound => -15.0,
        TrophyUp => -12.5,
        TrophyDown => -15.5,
        RevealCommon => -19.5,
        RevealRare => -13.5,
        RevealEpic => -12.0,
        RevealLegendary => -10.5,
        ChestOpen => -11.5,
        InitialEscova => -11.5,
        SetteBello => -11.5,
        Escova => -10.0,
        // (a long ring-out: as loud as the escova where it counts)
        BelloEscovado => -11.0,
        Victory => -10.5,
        Defeat => -14.0,
        LevelUp => -11.0,
    }
}

/// True-peak ceiling of each effect (dBTP) and whether the limiter may be used
/// to reach the loudness target under it. The foley and the interface sounds
/// keep their transients (never limited) and leave headroom, since they pile
/// up: a deal is forty of them in two seconds. So do the cues that come with
/// others (a point won with its score tick, a capture under an escova); only
/// the big moments, which play alone, go up to -1 dBTP.
pub(crate) fn ceiling(s: Sfx) -> (f32, bool) {
    use Sfx::*;
    match s {
        // a card laid on the table is heard alone
        CardPlace => (-2.0, false),
        UiTap | UiBack | UiToggle | UiTab | UiError | CardDeal | CardFlip | CardSelect | CardDeselect | Shuffle | Sweep | ScoreTick | TimerTick
        | TimerWarn | ChatPop | Whoosh => (-3.0, false),
        Capture | PointWon | Star | Coin | Gem | XpGain | Notify | YourTurn | Purchase | Claim | Unlock | TrophyDown | RevealCommon | ChestShake | ChestLand
        | Countdown | RoundEnd | SetteBello | InitialEscova => (-3.0, true),
        _ => (CEILING_DB, true),
    }
}

/// Number of takes of each effect.
pub fn takes(s: Sfx) -> usize {
    use Sfx::*;
    match s {
        CardDeal => 5,
        CardPlace | PointWon => 4,
        CardFlip | CardSelect | ScoreTick | UiTap | Capture | Star => 3,
        Sweep => 2,
        CardDeselect | Coin | Whoosh | UiBack | UiToggle | UiTab | TimerTick | ChatPop => 2,
        _ => 1,
    }
}

/// How the takes of an effect are meant to be played.
pub fn order(s: Sfx) -> TakeOrder {
    match s {
        // a rising run: each point won, each star a step higher
        Sfx::PointWon | Sfx::Star => TakeOrder::Rising { reset: 1.5 },
        _ => TakeOrder::Shuffle,
    }
}

/// Per-play volume spread (± dB) for the sounds a hand makes; musical cues
/// play at their level.
pub fn volume_spread(s: Sfx) -> f32 {
    use Sfx::*;
    match s {
        CardDeal | CardPlace | CardFlip | Shuffle | Capture | Sweep | Coin => 1.0,
        CardSelect | CardDeselect | UiTap | UiBack | UiToggle | UiTab | ScoreTick | TimerTick | ChatPop | Whoosh | ChestShake => 0.6,
        _ => 0.0,
    }
}

struct B {
    buf: Vec<f32>,
    rng: Rng,
    ks: KsScratch,
}

impl B {
    fn new(len: f32, seed: u64) -> Self {
        B { buf: vec![0.0; samples(len)], rng: Rng::new(seed), ks: KsScratch::default() }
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
    /// Mixes `src` in at time `t`.
    fn add(&mut self, t: f32, src: &[f32], gain: f32) {
        for (d, &v) in self.o(t).iter_mut().zip(src) {
            *d += v * gain;
        }
    }
    fn reverb(&mut self, size: f32, rt60: f32, damp: f32, pre: f32, wet: f32, tail: f32) {
        let mut r = Reverb::new(size, rt60, damp, pre);
        reverb_mono(&mut self.buf, &mut r, wet, tail);
    }
    /// The card room: a small, soft room around the table foley.
    fn room(&mut self, wet: f32) {
        self.reverb(0.5, 0.32, 4200.0, 0.004, wet, 0.12);
    }
}

/// Deterministic per-take variation: each take of a sound draws its small
/// differences (pitch, timing, brightness, balance) from its own seed.
struct Vary {
    /// Take index, of `n` takes.
    k: usize,
    n: usize,
    rng: Rng,
}

impl Vary {
    fn new(seed: u64, k: usize, n: usize) -> Self {
        Vary { k, n: n.max(1), rng: Rng::new(seed ^ 0x7A6E_5EED) }
    }
    /// This take's place in an even spread of the takes over ±`a` (0 for a
    /// single take), so that no two takes land close together.
    fn spread(&self, a: f32) -> f32 {
        if self.n < 2 {
            return 0.0;
        }
        (self.k as f32 / (self.n - 1) as f32 * 2.0 - 1.0) * a
    }
    /// Uniform in ±`a`.
    fn pm(&mut self, a: f32) -> f32 {
        self.rng.bi() * a
    }
    /// Frequency ratio within ±`c` cents.
    fn cents(&mut self, c: f32) -> f32 {
        cents(self.pm(c))
    }
    /// Gain within ±`d` dB.
    fn db(&mut self, d: f32) -> f32 {
        db(self.pm(d))
    }
    /// 1 ± `r`.
    fn scale(&mut self, r: f32) -> f32 {
        1.0 + self.pm(r)
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        self.rng.range(lo, hi)
    }
    fn chance(&mut self, p: f32) -> bool {
        self.rng.uni() < p
    }
}

#[inline]
fn hz(m: f32) -> f32 {
    midi_hz(m)
}

// ---------------------------------------------------------------------------
// table foley

/// The crisp edge of card stock: a very short band of noise around `fc`.
fn paper_tick(o: &mut [f32], fc: f32, amp: f32, rng: &mut Rng) {
    noise_hit(o, &NoiseHit { attack: 0.0003, tau: 0.0016, hp: fc * 0.45, lp: 6500.0, bp: Some((fc, 0.9)), len: 0.014 }, amp, rng);
}

/// A card meeting the baize: the air pushed out from under it (a soft low
/// puff), the cloth (a short dull rustle) and the table under the cloth (a
/// heavily damped knock at `body` Hz). `bright` 0..1 opens the puff.
fn felt_land(o: &mut [f32], amp: f32, body: f32, bright: f32, rng: &mut Rng) {
    noise_hit(o, &NoiseHit { attack: 0.0016, tau: 0.015, hp: 90.0, lp: 650.0 + 800.0 * bright, bp: None, len: 0.11 }, amp * 2.2, rng);
    noise_hit(o, &NoiseHit { attack: 0.0005, tau: 0.005, hp: 650.0, lp: 2400.0 + 1600.0 * bright, bp: None, len: 0.035 }, amp * 0.5, rng);
    modal(o, &[(body, 0.16, 0.02), (body * 1.71, 0.08, 0.012), (body * 2.63, 0.04, 0.007)], amp, 0.002);
}

/// Card stock sliding over cloth or over other cards: band-passed noise whose
/// centre moves from `f0` to `f1`, roughened by stick-slip grain (0..1),
/// swelling in and out over `dur` with its peak at `peak` (0..1).
fn paper_slide(o: &mut [f32], dur: f32, f0: f32, f1: f32, peak: f32, grain: f32, amp: f32, rng: &mut Rng) {
    let n = samples(dur).min(o.len());
    if n < 2 {
        return;
    }
    let mut hp = Svf::new(280.0, 0.7);
    let mut bp = Svf::default();
    let mut lp = Svf::new(5600.0, 0.6);
    let mut gs = OnePole::new(420.0);
    let mut g_target = 1.0f32;
    let ratio = f1 / f0;
    let peak = peak.clamp(0.05, 0.95);
    for i in 0..n {
        let t = i as f32 / n as f32;
        if i % 16 == 0 {
            bp.set_g(svf_g(f0 * ratio.powf(t)), 0.85);
        }
        // stick-slip: the friction lets go in little uneven steps
        if rng.uni() < 0.004 {
            g_target = rng.range(0.15, 1.0);
        }
        let g = 1.0 - grain + grain * gs.lp(g_target) * 1.4;
        let e = if t < peak { smooth(t / peak) } else { let u = (1.0 - t) / (1.0 - peak); u * smooth(u) };
        o[i] += lp.lp(bp.bp(hp.hp(rng.bi()))) * e * g * amp;
    }
}

/// A card through the air: noise over its faces around `fc`, fluttering at
/// `rate` Hz as it turns, swelling to its peak at `peak` (0..1) of `dur`.
fn card_air(o: &mut [f32], dur: f32, fc: f32, rate: f32, depth: f32, peak: f32, amp: f32, rng: &mut Rng) {
    let n = samples(dur).min(o.len());
    if n < 2 {
        return;
    }
    let mut bp = Svf::new(fc, 0.9);
    let mut lp = Svf::new(6200.0, 0.6);
    let mut fl = Phasor::at(rng.uni());
    let inc = rate / SR;
    let peak = peak.clamp(0.05, 0.95);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let e = if t < peak { smooth(t / peak) } else { smooth((1.0 - t) / (1.0 - peak)) };
        let f = 1.0 - depth * (0.5 + 0.5 * fl.sine(inc));
        o[i] += lp.lp(bp.bp(rng.bi())) * e * f * amp;
    }
}

// ---------------------------------------------------------------------------
// the band (voiced like the instruments of the music)

/// Post filter of a plucked voice: low-pass plus a body resonance.
fn body_post(x: &mut [f32], lp_hz: f32, body_hz: f32, body_q: f32, body_amt: f32) {
    let mut lp = Svf::new(lp_hz, 0.6);
    let mut body = Svf::new(body_hz, body_q);
    for v in x.iter_mut() {
        let y = lp.lp(*v);
        *v = y + body.bp(y) * body_amt;
    }
}

/// A mandolin course: two strings a few cents apart, struck ~1.6 ms apart.
/// `picks` are (seconds from the start, amplitude); re-picks are a tremolo
/// on the same strings, which ring for `hold` seconds and are then damped.
fn mandolin(b: &mut B, t: f32, m: f32, picks: &[(f32, f32)], hold: f32, amp: f32) {
    let f = hz(m);
    let hold_n = samples(hold).max(2);
    let mut tmp = vec![0.0f32; hold_n + samples(0.35)];
    let mut ps: Vec<(usize, f32)> = picks.iter().map(|&(pt, a)| (samples(pt).min(hold_n - 1), a)).collect();
    ps.dedup_by_key(|p| p.0);
    let off = samples(0.0016);
    let t60 = 1.5 * (440.0 / f).powf(0.3);
    let mut used = 0;
    for (start, det) in [(0usize, -2.2f32), (off, 2.4)] {
        let p = Pluck { freq: f * cents(det), t60, bright: 0.82, damp: 0.1, pick: 0.13, hold: hold_n.saturating_sub(start), mute_t60: 0.1 };
        let n = ks(&mut tmp[start..], &p, &ps, &mut b.rng, &mut b.ks);
        used = used.max(start + n);
    }
    let used = (used + samples(0.01)).min(tmp.len());
    body_post(&mut tmp[..used], 5200.0, 820.0, 1.4, 0.25);
    b.add(t, &tmp[..used], amp * 0.5);
}

/// One mandolin note, plucked once.
fn mando(b: &mut B, t: f32, m: f32, amp: f32) {
    mandolin(b, t, m, &[(0.0, 1.0)], 1.2, amp);
}

/// A mandolin tremolo: `rate` picks a second for `dur` seconds, alternating
/// down and up strokes, fading by `fade` (0..1) towards the end; the strings
/// then ring `ring` seconds before they are damped.
fn mandolin_trem(b: &mut B, t: f32, m: f32, dur: f32, rate: f32, fade: f32, amp: f32, ring: f32, v: &mut Vary) {
    let count = ((dur * rate) as usize).max(1);
    let picks: Vec<(f32, f32)> = (0..count)
        .map(|k| {
            let u = k as f32 / count as f32;
            let stroke = if k == 0 { 1.0 } else if k % 2 == 0 { 0.66 } else { 0.52 };
            let j = if k == 0 { 0.0 } else { v.pm(0.0025) };
            ((k as f32 / rate + j).max(0.0), stroke * (1.0 - fade * u) * v.scale(0.08))
        })
        .collect();
    mandolin(b, t, m, &picks, dur + ring, amp);
}

/// Nylon-string guitar: `notes` (MIDI, low to high) struck `gap` seconds
/// apart (a strum), ringing `hold` seconds.
fn guitar(b: &mut B, t: f32, notes: &[f32], gap: f32, vel: f32, hold: f32, amp: f32) {
    let hold_n = samples(hold);
    let mut tmp = vec![0.0f32; hold_n + samples(gap * notes.len() as f32 + 0.3)];
    let mut used = 0;
    for (k, &m) in notes.iter().enumerate() {
        let f = hz(m);
        let off = samples(gap * k as f32);
        if off >= tmp.len() {
            continue;
        }
        let v = vel * (1.0 - 0.05 * k as f32).max(0.4);
        let p = Pluck { freq: f, t60: 2.4 * (196.0 / f).powf(0.5), bright: 0.32 + 0.3 * v, damp: 0.36, pick: 0.21, hold: hold_n, mute_t60: 0.07 };
        let n = ks(&mut tmp[off..], &p, &[(0, v)], &mut b.rng, &mut b.ks);
        used = used.max(off + n);
    }
    let used = (used + samples(0.01)).min(tmp.len());
    body_post(&mut tmp[..used], 3300.0, 240.0, 1.2, 0.35);
    b.add(t, &tmp[..used], amp);
}

/// A harp-like plucked string (bright, light body) for glissandi.
fn harp(b: &mut B, t: f32, m: f32, amp: f32) {
    let f = hz(m);
    let mut tmp = vec![0.0f32; samples(1.1)];
    let p = Pluck { freq: f, t60: 1.6 * (330.0 / f).powf(0.3), bright: 0.55, damp: 0.16, pick: 0.31, hold: usize::MAX, mute_t60: 0.1 };
    let n = (ks(&mut tmp, &p, &[(0, 1.0)], &mut b.rng, &mut b.ks) + samples(0.01)).min(tmp.len());
    body_post(&mut tmp[..n], 5200.0, 420.0, 1.0, 0.2);
    b.add(t, &tmp[..n], amp);
}

/// Celesta / music-box bar: a warm, nearly pure struck tone.
fn celesta(o: &mut [f32], f: f32, amp: f32, tau: f32) {
    modal(o, &[(f, 1.0, tau), (f * 2.0, 0.1, tau * 0.45), (f * 3.98, 0.05, tau * 0.22)], amp, 0.0012);
}

/// Accordion chord (musette reeds, bellows swell).
fn squeezebox(b: &mut B, t: f32, notes: &[f32], hold: f32, bright: f32, amp: f32) {
    let mut fs = [0f32; 4];
    let k = notes.len().min(4);
    for (d, &m) in fs.iter_mut().zip(notes) {
        *d = hz(m);
    }
    let hold = samples(hold);
    let (o, r) = b.s(t);
    accordion(o, &fs[..k], hold, amp, bright, r);
}

/// Soft brass section chord (round, not blaring).
fn brass_chord(b: &mut B, t: f32, notes: &[f32], hold: f32, amp: f32, bright: f32, attack: f32, release: f32) {
    let mut ns = [(0f32, 1f32); 6];
    let k = notes.len().min(6);
    for (d, &m) in ns.iter_mut().zip(notes.iter()) {
        d.0 = hz(m);
    }
    let fref = hz(notes.iter().cloned().fold(0.0, f32::max) - 7.0);
    let (o, r) = b.s(t);
    let p = Brass { freq: fref, hold: samples(hold), attack, release, bright, vib: 6.0 };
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

/// Coin clink: inharmonic disc modes, the upper ones kept soft.
fn coin(o: &mut [f32], f: f32, amp: f32, rng: &mut Rng) {
    let modes = [(f, 1.0, 0.16), (f * 1.583, 0.5, 0.11), (f * 2.31, 0.3, 0.075), (f * 2.93, 0.14, 0.05), (f * 3.61, 0.06, 0.035)];
    modal(o, &modes, amp * 0.6, 0.0006);
    click(o, 4200.0, 0.0012, amp * 0.22, rng);
}

/// Soft celebratory sparkle: celesta notes drawn from `notes` (MIDI), denser
/// at the start.
fn sparkle(o: &mut [f32], rng: &mut Rng, dur: f32, count: usize, notes: &[f32], amp: f32, tau: f32) {
    for k in 0..count {
        let u = (k as f32 + rng.uni()) / count as f32;
        let t = dur * u.powf(1.4);
        let m = notes[rng.below(notes.len())];
        let a = amp * (1.0 - 0.8 * u) * rng.range(0.55, 1.0);
        let i = samples(t).min(o.len());
        celesta(&mut o[i..], hz(m) * cents(rng.bi() * 4.0), a, tau * rng.range(0.7, 1.2));
    }
}

/// G5..C7 pentatonic: the sparkles.
const PENTA_HI: [f32; 8] = [79.0, 81.0, 84.0, 86.0, 88.0, 91.0, 93.0, 96.0];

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
/// 4 ms linear look-ahead ramp and an 80 ms exponential release.
fn limit(buf: &mut [f32], red_db: f32) {
    let peak = buf.iter().fold(0f32, |a, &v| a.max(v.abs()));
    if peak <= 0.0 || red_db <= 0.0 {
        return;
    }
    let ceil = peak * db(-red_db);
    let ramp = samples(0.004).max(1);
    let step = 1.0 / ramp as f32;
    // the gain each sample needs, approached by a linear ramp: g never falls
    // faster than `step` per sample, so a ramp can stop where it meets one
    // already lower
    let mut g = vec![1.0f32; buf.len()];
    for (i, &x) in buf.iter().enumerate() {
        let a = x.abs();
        if a <= ceil {
            continue;
        }
        let need = ceil / a;
        for j in (i.saturating_sub(ramp)..=i).rev() {
            let v = need + (i - j) as f32 * step;
            if v >= g[j] {
                break;
            }
            g[j] = v;
        }
    }
    let rel = 1.0 - tau_coef(0.08);
    let mut e = 1.0f32;
    for (x, &h) in buf.iter_mut().zip(g.iter()) {
        e = (e + (1.0 - e) * rel).min(h);
        *x *= e;
    }
}

/// Masters a rendered effect: removes DC, trims the silence after it, fades
/// both ends (no clicks) and sets it to `target_lufs`, under the true-peak
/// ceiling `(dBTP, may limit)`: a sound too peaky for its target is limited
/// (when allowed, by [`MAX_LIMIT_DB`] at most), or else left quieter.
pub fn finish(mut buf: Vec<f32>, target_lufs: f32, (ceiling_db, may_limit): (f32, bool)) -> Vec<f32> {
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
    let (mut l, mut tp) = (loudness(&buf), true_peak_db(&buf));
    if may_limit && tp + target_lufs - l > ceiling_db {
        // too peaky for its loudness: limit just enough. Limiting lowers the
        // loudness too, so each dB of reduction gains less than a dB; the
        // reduction is found by the secant method in a few passes.
        let dry = buf.clone();
        // loudness reachable under the ceiling before any limiting
        let reach0 = l - tp + ceiling_db;
        let (mut red, mut slope) = (0.0f32, 0.8f32);
        for _ in 0..4 {
            let short = target_lufs - (l - tp + ceiling_db);
            if short < 0.1 || red >= MAX_LIMIT_DB {
                break;
            }
            red = (red + short / slope + 0.05).min(MAX_LIMIT_DB);
            buf.copy_from_slice(&dry);
            limit(&mut buf, red);
            (l, tp) = (loudness(&buf), true_peak_db(&buf));
            slope = ((l - tp + ceiling_db - reach0) / red).clamp(0.2, 1.0);
        }
    }
    let g = db((target_lufs - l).min(ceiling_db - tp));
    for x in buf.iter_mut() {
        *x *= g;
    }
    buf
}

// ---------------------------------------------------------------------------

/// Renders take `take` (wrapped to the number of takes) of `s`.
pub fn render(s: Sfx, take: usize) -> Vec<f32> {
    let (ceil, may_limit) = ceiling(s);
    let raw = if may_limit {
        render_raw(s, take, 0)
    } else {
        // Sounds that are never limited take the noise draw (of a few) with
        // the lowest peaks for their loudness, so that one stray noise peak
        // does not hold every take of the sound down under the ceiling.
        (0..FOLEY_DRAWS)
            .map(|salt| render_raw(s, take, salt))
            .min_by(|a, b| plr(a).total_cmp(&plr(b)))
            .unwrap_or_default()
    };
    finish(raw, target(s), (ceil, may_limit))
}

/// Noise draws tried for each take of a never-limited sound.
const FOLEY_DRAWS: u64 = 4;

/// Peak-to-loudness ratio (dB).
fn plr(x: &[f32]) -> f32 {
    true_peak_db(x) - loudness(x)
}

/// Take `take` of `s` before mastering; `salt` picks another draw of its noise
/// (the take's own variations stay the same).
pub fn render_raw(s: Sfx, take: usize, salt: u64) -> Vec<f32> {
    let take = take % takes(s);
    let seed = 0xE5C0_0A15 ^ (s as u64).wrapping_mul(0x9E37_79B9) ^ (take as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut v = Vary::new(seed, take, takes(s));
    let seed = seed ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D);
    let v = &mut v;
    let b = match s {
        Sfx::UiTap => ui_tap(seed, v),
        Sfx::UiBack => ui_back(seed, v),
        Sfx::UiTab => ui_tab(seed, v),
        Sfx::UiToggle => ui_toggle(seed, v),
        Sfx::UiError => ui_error(seed),
        Sfx::CardDeal => card_deal(seed, v),
        Sfx::CardFlip => card_flip(seed, v),
        Sfx::CardPlace => card_place(seed, v),
        Sfx::CardSelect => card_select(seed, v),
        Sfx::CardDeselect => card_deselect(seed, v),
        Sfx::Shuffle => shuffle(seed, v),
        Sfx::Capture => capture(seed, true, v),
        Sfx::Sweep => capture(seed, false, v),
        Sfx::Escova => escova(seed, false, v),
        Sfx::SetteBello => sette_bello(seed, v),
        Sfx::BelloEscovado => bello_escovado(seed, v),
        Sfx::InitialEscova => escova(seed, true, v),
        Sfx::YourTurn => your_turn(seed),
        Sfx::TimerTick => timer_tick(seed, v),
        Sfx::TimerWarn => timer_warn(seed),
        Sfx::RoundEnd => round_end(seed),
        Sfx::ScoreTick => score_tick(seed, v),
        Sfx::PointWon => point_won(seed, v),
        Sfx::Victory => victory(seed, v),
        Sfx::Defeat => defeat(seed),
        Sfx::Coin => coins(seed, v),
        Sfx::Gem => gem(seed),
        Sfx::XpGain => xp_gain(seed),
        Sfx::LevelUp => level_up(seed, v),
        Sfx::TrophyUp => trophy_up(seed),
        Sfx::TrophyDown => trophy_down(seed),
        Sfx::ChestLand => chest_land(seed),
        Sfx::ChestShake => chest_shake(seed),
        Sfx::ChestOpen => chest_open(seed, v),
        Sfx::RevealCommon => reveal(seed, 0, v),
        Sfx::RevealRare => reveal(seed, 1, v),
        Sfx::RevealEpic => reveal(seed, 2, v),
        Sfx::RevealLegendary => reveal(seed, 3, v),
        Sfx::Unlock => unlock(seed),
        Sfx::Purchase => purchase(seed, v),
        Sfx::Claim => claim(seed),
        Sfx::Notify => notify(seed),
        Sfx::MatchFound => match_found(seed),
        Sfx::Countdown => countdown(seed),
        Sfx::ChatPop => chat_pop(seed, v),
        Sfx::Whoosh => whoosh_sfx(seed, v),
        Sfx::Star => star(seed, v),
    };
    b.buf
}

/// Every take of `s`, levelled to the same loudness (the quietest take's, so
/// none goes over the ceiling).
pub fn render_takes(s: Sfx) -> Vec<Vec<f32>> {
    let mut all: Vec<Vec<f32>> = (0..takes(s)).map(|k| render(s, k)).collect();
    if all.len() > 1 {
        let l: Vec<f32> = all.iter().map(|x| loudness(x)).collect();
        let quietest = l.iter().copied().fold(f32::MAX, f32::min);
        for (x, li) in all.iter_mut().zip(l) {
            if li - quietest > 0.01 {
                let g = db(quietest - li);
                x.iter_mut().for_each(|v| *v *= g);
            }
        }
    }
    all
}

// ---------------------------------------------------------------------------
// UI

/// Soft ivory button: a short, damped tap with a felt thump under it.
fn button(b: &mut B, f: f32, thump: f32, dull: f32, v: &mut Vary) {
    let (o, r) = b.s(0.0);
    modal(o, &[(f, 1.0, 0.0085), (f * 2.31, 0.32 * dull, 0.0048), (f * 3.93, 0.1 * dull, 0.0028)], 0.9, 0.0007);
    pop(o, thump * v.cents(40.0), thump * 0.72, 0.007, 0.012, 0.32 * v.db(1.0));
    click(o, 2400.0 * v.scale(0.1), 0.0013, 0.28 * dull * v.db(1.5), r);
}

fn ui_tap(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.07, seed);
    let f = 1020.0 * cents(v.spread(45.0) + v.pm(6.0));
    button(&mut b, f, 340.0, 1.0, v);
    b
}

fn ui_back(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.08, seed);
    let f = 720.0 * cents(v.spread(40.0) + v.pm(6.0));
    button(&mut b, f, 260.0, 0.7, v);
    b
}

/// A page turned: a quick flick of paper and its edge settling.
fn ui_tab(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.18, seed);
    let len = 0.1 * v.scale(0.12);
    let (o, r) = b.s(0.0);
    paper_slide(o, len, 1500.0 * v.scale(0.1), 3200.0 * v.scale(0.1), 0.7, 0.4, 1.0, r);
    card_air(o, len, 1300.0, 0.0, 0.0, 0.8, 0.35, r);
    let (o, r) = b.s(len * 0.92);
    paper_tick(o, 2600.0 * v.scale(0.1), 0.55, r);
    felt_land(o, 0.25, 190.0, 0.5, r);
    b
}

fn ui_toggle(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.1, seed);
    let p = cents(v.spread(35.0));
    let (o, r) = b.s(0.0);
    woodblock(o, 1850.0 * p, 0.7, 0.006, r);
    let (o, r) = b.s(0.034 * v.scale(0.08));
    woodblock(o, 1420.0 * p, 0.8, 0.008, r);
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

/// Dealt: the card slips off the deck under the thumb, flies a few tenths of
/// a metre turning in the air and lands flat on the baize.
fn card_deal(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.3, seed);
    let flight = 0.075 * v.scale(0.2);
    let (o, r) = b.s(0.0);
    // off the deck
    paper_slide(o, 0.022, 2600.0, 3400.0, 0.4, 0.3, 0.5 * v.db(1.5), r);
    paper_tick(o, 3000.0 * v.scale(0.12), 0.26 * v.db(1.0), r);
    // the flight
    card_air(o, flight, 2300.0 * v.scale(0.15), v.range(22.0, 38.0), 0.45, 0.65, 0.42 * v.db(1.5), r);
    // landing
    let land = flight * 0.92;
    let (o, r) = b.s(land);
    felt_land(o, 0.75 * v.db(1.0), 135.0 * v.scale(0.1), v.range(0.3, 0.7), r);
    paper_tick(o, 2300.0 * v.scale(0.15), 0.2 * v.db(1.0), r);
    // and slides a centimetre
    let (o, r) = b.s(land + 0.004);
    paper_slide(o, 0.03 * v.scale(0.3), 1700.0, 1100.0, 0.2, 0.5, 0.25, r);
    b.room(0.1);
    cap(&mut b.buf, 0.21, 0.06);
    b
}

/// Turned face up: the card bends, snaps over and slaps back on the cloth.
fn card_flip(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.22, seed);
    let turn = 0.03 * v.scale(0.2);
    let (o, r) = b.s(0.0);
    // the edge lifted
    paper_tick(o, 2900.0 * v.scale(0.1), 0.35 * v.db(1.0), r);
    // the turn: one flap of air
    card_air(o, turn, 1500.0 * v.scale(0.15), 0.0, 0.0, 0.55, 0.5, r);
    // the snap as it straightens
    let (o, r) = b.s(turn * 0.6);
    paper_tick(o, 3400.0 * v.scale(0.1), 0.45 * v.db(1.0), r);
    // back on the baize
    let (o, r) = b.s(turn);
    felt_land(o, 0.6 * v.db(1.0), 150.0 * v.scale(0.1), v.range(0.4, 0.8), r);
    b.room(0.1);
    cap(&mut b.buf, 0.16, 0.05);
    b
}

/// Played to the table: a short slide over the cloth, then laid down.
fn card_place(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.26, seed);
    let slide = if v.chance(0.7) { 0.028 * v.scale(0.35) } else { 0.0 };
    if slide > 0.0 {
        let (o, r) = b.s(0.0);
        paper_slide(o, slide + 0.006, 1300.0 * v.scale(0.15), 2100.0 * v.scale(0.15), 0.75, 0.45, 0.3 * v.db(2.0), r);
    }
    let (o, r) = b.s(slide);
    felt_land(o, 1.0, 128.0 * v.scale(0.12), v.range(0.55, 0.9), r);
    paper_tick(o, 2500.0 * v.scale(0.15), 0.25 * v.db(1.0), r);
    b.room(0.12);
    cap(&mut b.buf, 0.18, 0.05);
    b
}

/// Picked up in the hand: the card lifts off the others, with a soft wooden
/// note to say it is chosen.
fn card_select(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.26, seed);
    let (o, r) = b.s(0.0);
    paper_tick(o, 3000.0 * v.scale(0.12), 0.4 * v.db(2.0), r);
    paper_slide(o, 0.035, 2200.0, 3000.0, 0.3, 0.4, 0.18, r);
    // the same note each time, a few cents apart, so the beating differs
    let p = cents(v.spread(12.0) + v.pm(3.0));
    let o = b.o(0.006);
    mallet(o, hz(76.0) * p, 0.3, 0.1); // E5
    celesta(o, hz(88.0) * p, 0.05, 0.06);
    b
}

fn card_deselect(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.2, seed);
    let (o, r) = b.s(0.0);
    paper_tick(o, 2400.0 * v.scale(0.12), 0.32 * v.db(2.0), r);
    felt_land(o, 0.25, 170.0 * v.scale(0.1), 0.4, r);
    let p = cents(v.spread(12.0) + v.pm(3.0));
    mallet(b.o(0.006), hz(71.0) * p, 0.22, 0.07); // B4
    b
}

/// The deck shuffled: a riffle (two halves let go card by card), the bridge
/// as they cascade together, and the deck squared on the cloth.
fn shuffle(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(1.1, seed);
    let riffle = 0.46;
    let cards = 40;
    // the flaps: faster in the middle of the riffle
    let mut t = 0.03;
    for k in 0..cards {
        let u = k as f32 / cards as f32;
        let swell = (PI * u).sin().max(0.0).sqrt();
        let (o, r) = b.s(t);
        let fc = r.range(2000.0, 3400.0);
        let a = (0.25 + 0.6 * swell) * r.range(0.55, 1.0);
        noise_hit(o, &NoiseHit { attack: 0.0003, tau: r.range(0.0018, 0.0034), hp: 700.0, lp: 6200.0, bp: Some((fc, 0.8)), len: 0.02 }, a, r);
        if k % 3 == 0 {
            noise_hit(o, &NoiseHit { attack: 0.0006, tau: 0.005, hp: 120.0, lp: 1300.0, bp: None, len: 0.03 }, a * 0.9, r);
        }
        t += riffle / cards as f32 * (1.45 - 0.9 * swell) * v.scale(0.1);
    }
    let (o, r) = b.s(0.02);
    paper_slide(o, t, 2400.0, 1900.0, 0.5, 0.7, 0.3, r);
    // the bridge: the halves bent up and let fall together
    let tb = t + 0.06;
    let bridge = 0.2;
    let (o, r) = b.s(tb);
    paper_slide(o, bridge, 3000.0, 1500.0, 0.25, 0.8, 0.55, r);
    let mut t = tb;
    let flaps = 26;
    for k in 0..flaps {
        let u = k as f32 / flaps as f32;
        let (o, r) = b.s(t);
        let fc = 3200.0 - 1500.0 * u + r.range(-300.0, 300.0);
        noise_hit(o, &NoiseHit { attack: 0.0003, tau: 0.002, hp: 800.0, lp: 6000.0, bp: Some((fc, 0.9)), len: 0.015 }, (1.0 - 0.6 * u) * r.range(0.4, 0.8), r);
        t += bridge / flaps as f32 * r.range(0.7, 1.3);
    }
    // squared: tapped twice on the felt
    let ts = tb + bridge + 0.09;
    let (o, r) = b.s(ts);
    felt_land(o, 0.45, 120.0, 0.5, r);
    let (o, r) = b.s(ts + 0.075);
    felt_land(o, 0.3, 128.0, 0.4, r);
    paper_tick(o, 2200.0, 0.25, r);
    b.room(0.12);
    cap(&mut b.buf, ts + 0.2, 0.06);
    b
}

/// Two mandolin notes for each take of the capture (each ends on a tone of
/// the C major chord the escova lands on).
const CAPTURE_TAGS: [(f32, f32); 3] = [(67.0, 72.0), (64.0, 67.0), (72.0, 76.0)];

/// Cards gathered across the cloth into a little pile, with a two-note
/// mandolin tag when `tag`.
fn capture(seed: u64, tag: bool, v: &mut Vary) -> B {
    let mut b = B::new(if tag { 0.95 } else { 0.4 }, seed);
    let sweep = 0.17 * v.scale(0.15);
    let (o, r) = b.s(0.0);
    paper_slide(o, sweep, 1400.0 * v.scale(0.1), 2600.0 * v.scale(0.1), 0.55, 0.6, 0.9, r);
    // cards brushing over each other
    for k in 0..3 {
        let t = 0.03 + k as f32 * 0.045 + v.pm(0.01);
        let (o, r) = b.s(t);
        paper_tick(o, 2600.0 * v.scale(0.15), 0.3 * v.db(2.0), r);
    }
    // squared into the pile
    let (o, r) = b.s(sweep);
    felt_land(o, 0.7, 140.0 * v.scale(0.1), 0.5, r);
    let (o, r) = b.s(sweep + 0.05 * v.scale(0.2));
    felt_land(o, 0.4, 150.0, 0.4, r);
    if !tag {
        b.room(0.12);
        cap(&mut b.buf, 0.36, 0.08);
        return b;
    }
    let (a, z) = CAPTURE_TAGS[v.k % CAPTURE_TAGS.len()];
    mando(&mut b, 0.16, a, 0.55);
    mando(&mut b, 0.25, z, 0.7);
    b.reverb(0.8, 0.8, 5500.0, 0.008, 0.18, 0.5);
    cap(&mut b.buf, 0.76, 0.22);
    b
}

/// The big moment: the table swept clean. A broom of cards, a mandolin
/// pickup and a strummed, tremolo'd C major with accordion, soft brass,
/// timpani and bells. `light` renders the dealer's initial escova (G major).
fn escova(seed: u64, light: bool, v: &mut Vary) -> B {
    let mut b = B::new(if light { 1.5 } else { 1.9 }, seed);
    let (o, r) = b.s(0.0);
    paper_slide(o, 0.32, 900.0, 3000.0, 0.8, 0.6, 1.0, r);
    whoosh(o, 0.34, 280.0, 3600.0, 0.8, 0.86, 0.35, r);
    if light {
        // "ta-DAA" in G
        mando(&mut b, 0.2, 74.0, 0.9);
        let hit = 0.3;
        guitar(&mut b, hit, &[43.0, 50.0, 55.0, 59.0, 62.0, 67.0], 0.011, 0.95, 2.0, 1.0);
        mandolin_trem(&mut b, hit, 74.0, 0.6, 13.0, 0.6, 0.6, 0.5, v);
        mandolin_trem(&mut b, hit + 0.004, 79.0, 0.6, 13.0, 0.6, 0.5, 0.5, v);
        squeezebox(&mut b, hit, &[55.0, 59.0, 62.0, 67.0], 0.42, 0.55, 0.3);
        let (o, r) = b.s(hit);
        timpani(o, hz(43.0), 0.4, 0.3, r);
        bell(b.o(hit + 0.02), hz(91.0), 0.18, 0.5, 0.45);
        b.reverb(1.0, 1.1, 6000.0, 0.012, 0.28, 0.8);
        cap(&mut b.buf, 1.45, 0.35);
    } else {
        // "ta-ta-DAAA" in C
        mando(&mut b, 0.16, 67.0, 0.85);
        mando(&mut b, 0.26, 67.0, 0.95);
        brass_chord(&mut b, 0.16, &[55.0], 0.06, 0.16, 0.45, 0.012, 0.25);
        brass_chord(&mut b, 0.26, &[55.0], 0.06, 0.18, 0.5, 0.012, 0.25);
        let hit = 0.36;
        guitar(&mut b, hit, &[48.0, 55.0, 60.0, 64.0, 67.0, 72.0], 0.01, 1.0, 2.5, 1.1);
        mandolin_trem(&mut b, hit, 76.0, 0.95, 13.5, 0.55, 0.62, 0.5, v);
        mandolin_trem(&mut b, hit + 0.005, 79.0, 0.95, 13.5, 0.55, 0.52, 0.5, v);
        squeezebox(&mut b, hit, &[60.0, 64.0, 67.0, 72.0], 0.6, 0.6, 0.32);
        brass_chord(&mut b, hit, &[48.0, 55.0, 60.0, 64.0], 0.5, 0.2, 0.55, 0.02, 0.5);
        let (o, r) = b.s(hit);
        timpani(o, hz(36.0), 0.5, 0.35, r);
        kick(o, 100.0, 46.0, 0.045, 0.18, 0.4, 0.1);
        bell(b.o(hit + 0.02), hz(84.0), 0.22, 0.6, 0.45);
        bell(b.o(hit + 0.16), hz(91.0), 0.16, 0.5, 0.4);
        let (o, r) = b.s(hit + 0.1);
        sparkle(o, r, 0.7, 8, &PENTA_HI, 0.07, 0.22);
        b.reverb(1.2, 1.25, 6000.0, 0.015, 0.3, 1.0);
        cap(&mut b.buf, 1.85, 0.45);
    }
    b
}

/// The seven of coins: a gold coin rings, a peal of bells climbs over a harp
/// run, a warm chord under it.
fn sette_bello(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(1.3, seed);
    let (o, r) = b.s(0.0);
    coin(o, 2350.0, 0.7, r);
    let notes = [79.0, 84.0, 88.0, 91.0, 96.0]; // G5 C6 E6 G6 C7
    for (k, &m) in notes.iter().enumerate() {
        let t = 0.04 + k as f32 * 0.07;
        bell(b.o(t), hz(m), 0.42 + 0.06 * k as f32, 0.36, 0.5);
    }
    for (k, &m) in [60.0f32, 64.0, 67.0, 72.0, 76.0, 79.0, 84.0].iter().enumerate() {
        harp(&mut b, 0.03 + k as f32 * 0.035, m, 0.35);
    }
    squeezebox(&mut b, 0.3, &[48.0, 55.0, 64.0], 0.35, 0.35, 0.16);
    mandolin_trem(&mut b, 0.34, 84.0, 0.5, 13.0, 0.7, 0.32, 0.3, v);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.4, 1500.0, 5000.0, 1.4, 0.8, 0.08, r);
    b.reverb(1.0, 1.1, 6500.0, 0.01, 0.28, 0.7);
    cap(&mut b.buf, 1.15, 0.35);
    b
}

/// The settebello taken in an escova, the finest moment of the table: the gold coin rings
/// and bells climb, the cards are swept, then a fanfare a step above the escova's (D major),
/// "ta-ta-ta-DAAA" on mandolins and brass, a timpani roll into the chord, and the bells
/// cascading down over it.
fn bello_escovado(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(2.7, seed);
    let (o, r) = b.s(0.0);
    coin(o, 2350.0, 0.7, r);
    for (k, &m) in [81.0f32, 86.0, 90.0, 93.0].iter().enumerate() {
        bell(b.o(0.03 + k as f32 * 0.06), hz(m), 0.36 + 0.05 * k as f32, 0.34, 0.5);
    }
    // the broom of cards
    let (o, r) = b.s(0.24);
    paper_slide(o, 0.32, 900.0, 3000.0, 0.8, 0.6, 1.0, r);
    whoosh(o, 0.34, 280.0, 3600.0, 0.8, 0.86, 0.35, r);
    // the pickup
    for (k, &(t, m)) in [(0.44f32, 69.0f32), (0.54, 69.0), (0.64, 71.0)].iter().enumerate() {
        mando(&mut b, t, m, 0.82 + 0.06 * k as f32);
        brass_chord(&mut b, t, &[m - 12.0], 0.06, 0.16, 0.45, 0.012, 0.25);
    }
    // a timpani roll into the chord
    for k in 0..6 {
        let (o, r) = b.s(0.46 + k as f32 * 0.05);
        timpani(o, hz(38.0), 0.1 + 0.03 * k as f32, 0.12, r);
    }
    let hit = 0.76;
    guitar(&mut b, hit, &[50.0, 57.0, 62.0, 66.0, 69.0, 74.0], 0.01, 1.0, 2.8, 1.1);
    mandolin_trem(&mut b, hit, 78.0, 1.3, 13.5, 0.55, 0.62, 0.5, v);
    mandolin_trem(&mut b, hit + 0.005, 81.0, 1.3, 13.5, 0.55, 0.52, 0.5, v);
    squeezebox(&mut b, hit, &[62.0, 66.0, 69.0, 74.0], 0.9, 0.6, 0.32);
    brass_chord(&mut b, hit, &[50.0, 57.0, 62.0, 66.0], 0.85, 0.2, 0.6, 0.02, 0.6);
    let (o, r) = b.s(hit);
    timpani(o, hz(38.0), 0.55, 0.4, r);
    kick(o, 100.0, 46.0, 0.045, 0.2, 0.45, 0.1);
    // the bells come down
    for (k, &m) in [98.0f32, 93.0, 90.0, 86.0, 81.0].iter().enumerate() {
        bell(b.o(hit + 0.12 + k as f32 * 0.09), hz(m), 0.2, 0.5, 0.45);
    }
    let (o, r) = b.s(hit + 0.1);
    sparkle(o, r, 0.9, 10, &PENTA_HI, 0.07, 0.25);
    b.reverb(1.3, 1.3, 6000.0, 0.015, 0.3, 1.1);
    cap(&mut b.buf, 2.6, 0.5);
    b
}

fn your_turn(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    for (t, m, a) in [(0.0f32, 76.0f32, 0.85f32), (0.17, 81.0, 1.0)] {
        let o = b.o(t);
        fm(o, &Fm { f: hz(m), ratio: 1.0, index: 1.0, index_tau: 0.12, attack: 0.004, tau: 0.34, len: samples(1.2) }, a);
        modal(o, &[(hz(m + 12.0), 0.1, 0.15), (hz(m) * 2.76, 0.04, 0.06)], a, 0.003);
    }
    b.reverb(0.9, 1.0, 6000.0, 0.01, 0.22, 0.5);
    cap(&mut b.buf, 1.1, 0.25);
    b
}

/// A clock: take 0 ticks, take 1 tocks (they alternate).
fn timer_tick(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.09, seed);
    let f = if v.k == 0 { 980.0 } else { 860.0 };
    let (o, r) = b.s(0.0);
    woodblock(o, f, 1.0, 0.016, r);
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

/// The hand is over: a fingerpicked guitar arpeggio over an accordion chord.
fn round_end(seed: u64) -> B {
    let mut b = B::new(1.2, seed);
    for (k, &m) in [60.0f32, 64.0, 67.0, 72.0].iter().enumerate() {
        guitar(&mut b, k as f32 * 0.085, &[m], 0.0, 0.85, 1.5, 0.95);
    }
    mando(&mut b, 0.255, 76.0, 0.5);
    squeezebox(&mut b, 0.1, &[48.0, 55.0, 64.0], 0.5, 0.35, 0.2);
    bell(b.o(0.255), hz(84.0), 0.1, 0.45, 0.35);
    b.reverb(0.9, 1.0, 6000.0, 0.01, 0.25, 0.6);
    cap(&mut b.buf, 1.0, 0.3);
    b
}

/// A counter's wooden tick.
fn score_tick(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.05, seed);
    let (o, r) = b.s(0.0);
    woodblock(o, 1450.0 * cents(v.spread(50.0) + v.pm(8.0)), 0.9, 0.0095, r);
    b
}

/// Notes of the rising run of points won (C major, from E5).
const POINT_RUN: [f32; 4] = [76.0, 79.0, 84.0, 88.0];

/// A point won: a mandolin note (a short tremolo) and a small bell, a step
/// higher each time.
fn point_won(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.82, seed);
    let m = POINT_RUN[v.k % POINT_RUN.len()];
    // it comes with the row's score tick: the string speaks just after it
    let t = 0.022;
    // a short tremolo: three strokes on the course, then it rings
    mandolin_trem(&mut b, t, m, 0.2, 15.0, 0.4, 1.0, 0.6, v);
    bell(b.o(t + 0.004), hz(m + 12.0), 0.2, 0.32, 0.35);
    b.reverb(0.8, 0.8, 6500.0, 0.008, 0.18, 0.4);
    cap(&mut b.buf, 0.58, 0.2);
    b
}

// ---------------------------------------------------------------------------
// Match result

/// Match won: a tarantella flourish on mandolin over soft brass, accordion
/// and guitar, a timpani roll into the final chord.
fn victory(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(3.9, seed);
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
    for &(t, m, d) in &mel {
        if d > 0.3 {
            mandolin_trem(&mut b, t, m, d + 0.05, 13.5, 0.3, 0.85, 0.03, v);
        } else {
            mandolin(&mut b, t, m, &[(0.0, 1.0)], d + 0.04, 0.85);
        }
        let last = d > 1.0;
        let (o, r) = b.s(t);
        brass(o, &[(hz(m - 12.0), 1.0)], &Brass { freq: hz(m - 12.0), hold: samples(d), attack: 0.02, release: if last { 0.7 } else { 0.25 }, bright: 0.5, vib: 8.0 }, 0.2, r);
    }
    let chords: [(f32, f32, &[f32]); 4] = [
        (0.45, 0.48, &[55.0, 60.0, 64.0]),
        (1.28, 0.4, &[57.0, 60.0, 65.0]),
        (1.73, 0.13, &[55.0, 59.0, 62.0]),
        (1.88, 1.15, &[48.0, 55.0, 60.0, 64.0]),
    ];
    for &(t, d, notes) in &chords {
        squeezebox(&mut b, t, notes, d, 0.5, 0.22);
        let mut strum: Vec<f32> = vec![notes[0] - 12.0];
        strum.extend(notes.iter().copied());
        // the last chord rings out
        let hold = if d > 1.0 { 2.4 } else { d + 0.02 };
        guitar(&mut b, t, &strum, 0.011, 0.9, hold, 0.8);
    }
    guitar(&mut b, 0.0, &[48.0, 55.0, 60.0, 64.0], 0.012, 0.8, 0.42, 0.65);
    // timpani: opening hit, roll into the final chord, final hit
    let (o, r) = b.s(0.0);
    timpani(o, hz(48.0), 0.5, 0.4, r);
    let (o, r) = b.s(1.28);
    timpani(o, hz(41.0), 0.32, 0.3, r);
    for k in 0..7 {
        let t = 1.53 + k as f32 * 0.048;
        let (o, r) = b.s(t);
        timpani(o, hz(43.0), 0.08 + 0.035 * k as f32, 0.14, r);
    }
    let (o, r) = b.s(1.88);
    timpani(o, hz(48.0), 0.65, 0.55, r);
    kick(o, 95.0, 44.0, 0.05, 0.28, 0.45, 0.1);
    // the last chord rings: bells and a held mandolin on top
    bell(b.o(1.9), hz(84.0), 0.2, 0.7, 0.45);
    bell(b.o(2.05), hz(91.0), 0.14, 0.6, 0.4);
    mandolin_trem(&mut b, 1.9, 88.0, 1.0, 13.5, 0.7, 0.4, 0.5, v);
    let (o, r) = b.s(1.95);
    sparkle(o, r, 1.0, 8, &PENTA_HI, 0.06, 0.25);
    b.reverb(1.35, 1.7, 6000.0, 0.018, 0.3, 1.0);
    cap(&mut b.buf, 4.0, 0.6);
    b
}

/// Match lost: a gentle descending guitar line over soft accordion chords.
fn defeat(seed: u64) -> B {
    let mut b = B::new(2.9, seed);
    let mel = [(0.0f32, 79.0f32, 0.36f32), (0.38, 76.0, 0.36), (0.76, 74.0, 0.44), (1.22, 72.0, 1.2)];
    for &(t, m, d) in &mel {
        guitar(&mut b, t, &[m - 12.0], 0.0, 0.8, if d > 1.0 { 2.0 } else { d }, 0.9);
        mallet(b.o(t), hz(m), 0.12, 0.35);
    }
    // Am7 -> Fmaj7 -> C(add9), soft and dark
    let ch: [(f32, f32, &[f32]); 3] = [
        (0.0, 0.76, &[57.0, 60.0, 64.0, 67.0]),
        (0.76, 0.46, &[53.0, 57.0, 60.0, 64.0]),
        (1.22, 1.2, &[48.0, 55.0, 62.0, 64.0]),
    ];
    for &(t, d, notes) in &ch {
        squeezebox(&mut b, t, notes, d, 0.15, 0.22);
        guitar(&mut b, t + 0.02, &[notes[0] - 12.0], 0.0, 0.6, if d > 1.0 { 2.0 } else { d }, 0.55);
    }
    b.reverb(1.2, 1.6, 5000.0, 0.015, 0.3, 1.0);
    cap(&mut b.buf, 3.0, 0.6);
    b
}

// ---------------------------------------------------------------------------
// Economy / progression

/// A handful of coins landing on a pile: clinks of different sizes, the first
/// the strongest.
fn coins(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.75, seed);
    let mut t = 0.0;
    let count = 5;
    for k in 0..count {
        let f = v.range(1700.0, 2700.0);
        let a = (1.0 - 0.14 * k as f32) * v.range(0.65, 1.0);
        let (o, r) = b.s(t);
        coin(o, f, a, r);
        // settling on the pile
        noise_hit(o, &NoiseHit { attack: 0.0004, tau: 0.003, hp: 2500.0, lp: 7000.0, bp: None, len: 0.02 }, 0.12 * a, r);
        t += v.range(0.04, 0.085);
    }
    b.reverb(0.6, 0.5, 7000.0, 0.005, 0.12, 0.3);
    cap(&mut b.buf, 0.62, 0.15);
    b
}

fn gem(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    for (k, m) in [79.0f32, 84.0, 88.0, 91.0].iter().enumerate() {
        glass(b.o(k as f32 * 0.045), hz(*m), 0.55 + 0.1 * k as f32, 0.22);
    }
    let (o, r) = b.s(0.15);
    sparkle(o, r, 0.45, 7, &PENTA_HI, 0.14, 0.16);
    b.reverb(0.9, 1.0, 7500.0, 0.01, 0.28, 0.6);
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
    whoosh(o, 0.45, 900.0, 4000.0, 1.2, 0.75, 0.22, r);
    celesta(b.o(0.32), hz(84.0), 0.2, 0.12);
    b
}

/// Account level up: a mandolin arpeggio climbs into a full chord.
fn level_up(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(1.6, seed);
    let arp = [72.0f32, 76.0, 79.0, 84.0, 88.0];
    for (k, &m) in arp.iter().enumerate() {
        mando(&mut b, k as f32 * 0.06, m, 0.8);
        harp(&mut b, k as f32 * 0.06 + 0.003, m - 12.0, 0.25);
    }
    let hit = 0.36;
    guitar(&mut b, hit, &[48.0, 55.0, 60.0, 64.0, 67.0, 72.0], 0.01, 0.95, 1.8, 0.9);
    mandolin_trem(&mut b, hit, 91.0, 0.8, 13.5, 0.6, 0.45, 0.5, v);
    squeezebox(&mut b, hit, &[60.0, 64.0, 67.0, 72.0], 0.5, 0.55, 0.26);
    brass_chord(&mut b, hit, &[48.0, 60.0, 64.0, 67.0], 0.42, 0.16, 0.55, 0.02, 0.45);
    for (k, &m) in [84.0f32, 88.0, 91.0].iter().enumerate() {
        bell(b.o(hit + 0.03 * k as f32), hz(m), 0.2, 0.5, 0.45);
    }
    let (o, r) = b.s(hit);
    timpani(o, hz(36.0), 0.35, 0.3, r);
    b.reverb(1.1, 1.3, 6000.0, 0.012, 0.3, 0.9);
    cap(&mut b.buf, 1.65, 0.4);
    b
}

fn trophy_up(seed: u64) -> B {
    let mut b = B::new(0.9, seed);
    brass_chord(&mut b, 0.0, &[67.0, 55.0], 0.07, 0.35, 0.6, 0.012, 0.25);
    mando(&mut b, 0.0, 67.0, 0.6);
    brass_chord(&mut b, 0.11, &[60.0, 64.0, 67.0, 72.0], 0.3, 0.28, 0.65, 0.016, 0.45);
    guitar(&mut b, 0.11, &[48.0, 55.0, 60.0, 64.0, 67.0], 0.009, 0.9, 1.0, 0.7);
    bell(b.o(0.12), hz(84.0), 0.18, 0.5, 0.45);
    b.reverb(0.9, 0.9, 6500.0, 0.01, 0.24, 0.5);
    cap(&mut b.buf, 0.95, 0.25);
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

fn chest_open(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(1.6, seed);
    let (o, r) = b.s(0.0);
    wood_body(o, 0.8, 1.15);
    kick(o, 120.0, 52.0, 0.03, 0.12, 0.75, 0.3);
    noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.035, hp: 100.0, lp: 2200.0, bp: None, len: 0.25 }, 0.55, r);
    let (o, r) = b.s(0.0);
    whoosh(o, 0.5, 380.0, 4500.0, 0.9, 0.7, 0.45, r);
    for (k, &m) in [72.0f32, 76.0, 79.0, 84.0, 88.0, 91.0].iter().enumerate() {
        harp(&mut b, 0.08 + k as f32 * 0.04, m, 0.4);
    }
    squeezebox(&mut b, 0.1, &[60.0, 64.0, 67.0, 72.0], 0.6, 0.45, 0.2);
    bell(b.o(0.34), hz(84.0), 0.3, 0.55, 0.5);
    bell(b.o(0.42), hz(91.0), 0.2, 0.5, 0.45);
    mandolin_trem(&mut b, 0.34, 88.0, 0.7, 13.0, 0.7, 0.3, 0.5, v);
    let (o, r) = b.s(0.2);
    sparkle(o, r, 0.8, 8, &PENTA_HI, 0.08, 0.22);
    b.reverb(1.1, 1.3, 6500.0, 0.012, 0.3, 0.9);
    cap(&mut b.buf, 1.8, 0.45);
    b
}

fn reveal(seed: u64, tier: u8, v: &mut Vary) -> B {
    match tier {
        0 => {
            let mut b = B::new(0.3, seed);
            let (o, r) = b.s(0.0);
            pop(o, 360.0, 980.0, 0.012, 0.045, 1.0);
            click(o, 2400.0, 0.0015, 0.25, r);
            celesta(b.o(0.05), hz(91.0), 0.14, 0.1);
            b.reverb(0.7, 0.5, 6000.0, 0.005, 0.12, 0.25);
            cap(&mut b.buf, 0.35, 0.1);
            b
        }
        1 => {
            let mut b = B::new(0.85, seed);
            let (o, r) = b.s(0.0);
            pop(o, 330.0, 900.0, 0.012, 0.05, 1.0);
            click(o, 2400.0, 0.0015, 0.25, r);
            bell(b.o(0.06), hz(88.0), 0.5, 0.42, 0.5);
            bell(b.o(0.13), hz(91.0), 0.42, 0.45, 0.45);
            mando(&mut b, 0.13, 79.0, 0.45);
            let (o, r) = b.s(0.15);
            sparkle(o, r, 0.4, 5, &PENTA_HI, 0.08, 0.2);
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
                bell(b.o(0.05 + k as f32 * 0.035), hz(m), 0.3, 0.6, 0.5);
                harp(&mut b, 0.05 + k as f32 * 0.035, m - 12.0, 0.3);
            }
            pad_chord(&mut b, 0.04, &[60.0, 64.0, 67.0, 71.0, 74.0], 0.45, 0.12, 1.5, 3600.0, 0.08);
            mandolin_trem(&mut b, 0.2, 86.0, 0.6, 13.0, 0.7, 0.3, 0.5, v);
            let (o, r) = b.s(0.18);
            sparkle(o, r, 0.8, 8, &PENTA_HI, 0.09, 0.25);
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
            noise_hit(o, &NoiseHit { attack: 0.002, tau: 0.5, hp: 4000.0, lp: 8000.0, bp: None, len: 1.6 }, 0.05, r);
            for (k, &m) in [84.0f32, 91.0, 88.0, 96.0].iter().enumerate() {
                bell(b.o(0.52 + 0.13 * k as f32), hz(m), 0.32, 0.8, 0.55);
            }
            guitar(&mut b, 0.5, &[48.0, 55.0, 60.0, 64.0, 67.0, 72.0], 0.012, 0.9, 2.2, 0.6);
            mandolin_trem(&mut b, 0.52, 88.0, 1.1, 13.5, 0.6, 0.35, 0.5, v);
            let (o, r) = b.s(0.55);
            sparkle(o, r, 1.2, 12, &PENTA_HI, 0.09, 0.3);
            b.reverb(1.45, 2.0, 6000.0, 0.02, 0.34, 1.2);
            cap(&mut b.buf, 2.6, 0.6);
            b
        }
    }
}

// ---------------------------------------------------------------------------
// Misc UI rewards

/// A padlock opens: two metal clicks, then two bells.
fn unlock(seed: u64) -> B {
    let mut b = B::new(0.8, seed);
    let o = b.o(0.0);
    modal(o, &[(2750.0, 0.8, 0.012), (4100.0, 0.4, 0.008), (6050.0, 0.12, 0.005)], 0.8, 0.0005);
    let (o, r) = b.s(0.052);
    modal(o, &[(2150.0, 0.8, 0.014), (3300.0, 0.4, 0.009)], 0.85, 0.0005);
    modal(o, &[(420.0, 0.6, 0.02), (980.0, 0.3, 0.012)], 0.8, 0.001);
    click(o, 1800.0, 0.002, 0.3, r);
    bell(b.o(0.13), hz(79.0), 0.5, 0.4, 0.45);
    bell(b.o(0.215), hz(84.0), 0.6, 0.5, 0.45);
    mando(&mut b, 0.215, 72.0, 0.35);
    b.reverb(0.85, 0.9, 7000.0, 0.008, 0.22, 0.5);
    cap(&mut b.buf, 0.95, 0.25);
    b
}

/// Bought: coins counted onto the counter and the shop bell.
fn purchase(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.9, seed);
    for (k, t) in [0.0f32, 0.055, 0.1].iter().enumerate() {
        let (o, r) = b.s(*t);
        coin(o, v.range(1900.0, 2500.0), 0.6 - 0.1 * k as f32, r);
        felt_land(o, 0.25, 260.0, 0.6, r);
    }
    // the shop bell over the door: struck twice
    bell(b.o(0.16), hz(91.0), 0.5, 0.45, 0.55);
    bell(b.o(0.16), hz(84.0), 0.22, 0.4, 0.4);
    bell(b.o(0.29), hz(91.0), 0.28, 0.4, 0.5);
    mando(&mut b, 0.16, 79.0, 0.35);
    b.reverb(0.85, 0.85, 7000.0, 0.008, 0.2, 0.5);
    cap(&mut b.buf, 1.0, 0.25);
    b
}

/// A reward collected: a harp run up the scale into a bell.
fn claim(seed: u64) -> B {
    let mut b = B::new(0.95, seed);
    let arp = [72.0f32, 74.0, 76.0, 79.0, 81.0, 84.0, 88.0];
    for (k, &m) in arp.iter().enumerate() {
        harp(&mut b, k as f32 * 0.034, m, 0.5 + 0.05 * k as f32);
    }
    let (o, r) = b.s(0.0);
    whoosh(o, 0.28, 800.0, 4500.0, 1.1, 0.8, 0.12, r);
    bell(b.o(0.24), hz(96.0), 0.22, 0.45, 0.35);
    mando(&mut b, 0.24, 84.0, 0.4);
    b.reverb(0.95, 1.0, 7000.0, 0.01, 0.26, 0.6);
    cap(&mut b.buf, 1.0, 0.25);
    b
}

fn notify(seed: u64) -> B {
    let mut b = B::new(0.7, seed);
    let o = b.o(0.0);
    fm(o, &Fm { f: hz(81.0), ratio: 1.0, index: 0.8, index_tau: 0.1, attack: 0.004, tau: 0.3, len: samples(1.0) }, 0.9);
    modal(o, &[(hz(93.0), 0.08, 0.15), (hz(81.0) * 2.76, 0.03, 0.06)], 1.0, 0.003);
    b.reverb(0.85, 0.9, 6000.0, 0.01, 0.2, 0.45);
    cap(&mut b.buf, 0.85, 0.2);
    b
}

fn match_found(seed: u64) -> B {
    let mut b = B::new(1.35, seed);
    // hit: low power-chord stab + boom + crash
    brass_chord(&mut b, 0.0, &[36.0, 43.0, 48.0, 55.0], 0.16, 0.32, 0.7, 0.008, 0.45);
    let (o, r) = b.s(0.0);
    kick(o, 85.0, 40.0, 0.05, 0.3, 1.0, 0.25);
    timpani(o, hz(36.0), 0.55, 0.4, r);
    noise_hit(o, &NoiseHit { attack: 0.002, tau: 0.35, hp: 3500.0, lp: 9000.0, bp: None, len: 1.2 }, 0.08, r);
    // rising whoosh + rising tone
    let (o, r) = b.s(0.18);
    whoosh(o, 1.05, 300.0, 5500.0, 1.4, 0.93, 0.6, r);
    let o = b.o(0.18);
    let n = samples(1.05).min(o.len());
    let mut ph = Phasor::default();
    let mut sv = Svf::default();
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

fn chat_pop(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.25, seed);
    let p = cents(v.spread(60.0));
    let (o, r) = b.s(0.0);
    pop(o, 280.0 * p, 1250.0 * p, 0.014, 0.03, 1.0);
    click(o, 1800.0, 0.0015, 0.2, r);
    pop(b.o(0.062 * v.scale(0.1)), 480.0 * p, 1550.0 * p, 0.012, 0.022, 0.5);
    b
}

fn whoosh_sfx(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.38, seed);
    let len = 0.34 * v.scale(0.08);
    let (o, r) = b.s(0.0);
    whoosh(o, len, 330.0 * v.scale(0.12), 2400.0 * v.scale(0.12), 0.9, 0.48 + v.pm(0.06), 1.0, r);
    whoosh(o, len * 0.9, 1400.0 * v.scale(0.1), 4800.0, 0.6, 0.5, 0.24, r);
    b
}

/// Notes of the rising run of stars.
const STAR_RUN: [f32; 3] = [84.0, 88.0, 91.0];

/// A star earned: a bell over a mandolin note, a step higher for each star.
fn star(seed: u64, v: &mut Vary) -> B {
    let mut b = B::new(0.8, seed);
    let m = STAR_RUN[v.k % STAR_RUN.len()];
    bell(b.o(0.0), hz(m), 0.5, 0.45, 0.5);
    celesta(b.o(0.0), hz(m + 12.0), 0.18, 0.2);
    mando(&mut b, 0.0, m - 12.0, 0.5);
    let (o, r) = b.s(0.05);
    sparkle(o, r, 0.35, 4, &PENTA_HI, 0.08, 0.2);
    b.reverb(0.9, 1.0, 7000.0, 0.008, 0.25, 0.5);
    cap(&mut b.buf, 0.66, 0.2);
    b
}

