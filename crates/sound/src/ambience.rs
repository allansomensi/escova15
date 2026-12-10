//! Venue ambiences: quiet, seamlessly looping backgrounds that put the table somewhere.
//! A café murmurs and its cups clink, the harbour has waves and gulls, the vineyard
//! crickets, the lodge a fire and the wind, the night express its rails.
//!
//! Every ambience is two layers:
//!
//! * continuous textures (filtered noise, voices, waves, wind), rendered a little longer
//!   than the loop and folded over with an equal-power crossfade, so the seam is
//!   inaudible;
//! * events (clinks, calls, chirps, crackles, clacks, ticks), placed on a circular buffer
//!   exactly one loop long, so a sound that starts near the end finishes at the start.
//!
//! The result is levelled to the same loudness for every venue; the game sets the volume.

use crate::dsp::*;
/// Loop length, seconds.
const LEN: f32 = 20.0;
/// Crossfade folded over the seam, seconds.
const XF: f32 = 3.0;
/// Loudness every ambience is levelled to (RMS, dBFS): a bed under the music.
const TARGET_DB: f32 = -24.0;

/// The ambience of each Journey venue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ambience {
    /// Corner Café: chatter, cups on saucers.
    Cafe,
    /// Harbour Tavern: waves on the quay, gulls, a few voices.
    Harbor,
    /// Vineyard Terrace: crickets in the warm evening, a breeze.
    Vineyard,
    /// Carnival Hall: a crowded, lively hall.
    Carnival,
    /// Grand Hotel: a hushed lobby and a clock.
    Hotel,
    /// Riviera Club: a calm sea, a breeze, distant gulls.
    Riviera,
    /// Mountain Lodge: a crackling fire, wind outside.
    Lodge,
    /// Night Express: the rumble and the beat of the rails.
    Train,
    /// Opera House: a large hall, the audience waiting.
    Opera,
    /// Hall of Masters: a quiet room, the fire, the clock.
    Masters,
}

impl Ambience {
    pub const ALL: &'static [Ambience] = &[
        Ambience::Cafe,
        Ambience::Harbor,
        Ambience::Vineyard,
        Ambience::Carnival,
        Ambience::Hotel,
        Ambience::Riviera,
        Ambience::Lodge,
        Ambience::Train,
        Ambience::Opera,
        Ambience::Masters,
    ];

    /// The ambience of Journey venue `n` (0–9).
    pub fn of_venue(n: u8) -> Option<Ambience> {
        Self::ALL.get(n as usize).copied()
    }
}

/// Stereo buffers being built.
struct Bed {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl Bed {
    fn new(n: usize) -> Bed {
        Bed { l: vec![0.0; n], r: vec![0.0; n] }
    }

    /// Adds `x` at `i` (wrapped round the buffer), panned.
    #[inline]
    fn put(&mut self, i: usize, x: f32, (gl, gr): (f32, f32)) {
        let n = self.l.len();
        self.l[i % n] += x * gl;
        self.r[i % n] += x * gr;
    }
}

/// Renders `a`: interleaved stereo, `LEN` seconds, looping seamlessly.
pub fn render(a: Ambience) -> Vec<f32> {
    let n = samples(LEN);
    let mut cont = Bed::new(n + samples(XF));
    let mut ev = Bed::new(n);
    let mut rng = Rng::new(0xA4B1_0000 + a as u64);
    use Ambience::*;
    match a {
        Cafe => {
            room(&mut cont, &mut rng, 0.5, 500.0);
            murmur(&mut cont, &mut rng, 7, 1.0, 1.0, 2600.0);
            clinks(&mut ev, &mut rng, 11.0, 0.45);
        }
        Harbor => {
            waves(&mut cont, &mut rng, 1.0, (5.5, 8.5));
            murmur(&mut cont, &mut rng, 3, 0.45, 0.9, 1800.0);
            gulls(&mut ev, &mut rng, 3, 0.35);
            clinks(&mut ev, &mut rng, 3.0, 0.25);
        }
        Vineyard => {
            wind(&mut cont, &mut rng, 0.22, false);
            crickets(&mut ev, &mut rng, 6, 0.9);
            murmur(&mut cont, &mut rng, 2, 0.25, 0.9, 1500.0);
        }
        Carnival => {
            room(&mut cont, &mut rng, 0.6, 700.0);
            murmur(&mut cont, &mut rng, 14, 1.3, 1.1, 3200.0);
            clinks(&mut ev, &mut rng, 16.0, 0.4);
        }
        Hotel => {
            room(&mut cont, &mut rng, 0.6, 400.0);
            murmur(&mut cont, &mut rng, 4, 0.55, 0.95, 1900.0);
            clock(&mut ev, 0.45, 0.55);
            clinks(&mut ev, &mut rng, 3.0, 0.25);
        }
        Riviera => {
            waves(&mut cont, &mut rng, 0.7, (7.0, 10.0));
            wind(&mut cont, &mut rng, 0.22, false);
            gulls(&mut ev, &mut rng, 2, 0.25);
        }
        Lodge => {
            fire(&mut cont, &mut ev, &mut rng, 1.0);
            wind(&mut cont, &mut rng, 0.3, true);
        }
        Train => train(&mut cont, &mut ev, &mut rng, 1.0),
        Opera => {
            room(&mut cont, &mut rng, 0.7, 350.0);
            murmur(&mut cont, &mut rng, 16, 1.0, 0.9, 1400.0);
        }
        Masters => {
            room(&mut cont, &mut rng, 0.8, 300.0);
            fire(&mut cont, &mut ev, &mut rng, 0.45);
            clock(&mut ev, -0.5, 0.5);
        }
    }
    mixdown(cont, ev, n)
}

/// Folds the continuous layer over the seam, adds the events and levels the result.
fn mixdown(cont: Bed, ev: Bed, n: usize) -> Vec<f32> {
    let xf = cont.l.len() - n;
    let mut out = vec![0.0f32; n * 2];
    for i in 0..n {
        let (mut l, mut r) = (cont.l[i], cont.r[i]);
        if i < xf {
            // the head fades in under the tail's continuation (what follows the loop's end)
            let a = (i as f32 + 0.5) / xf as f32 * (PI / 2.0);
            let (head, tail) = (a.sin(), a.cos());
            l = l * head + cont.l[n + i] * tail;
            r = r * head + cont.r[n + i] * tail;
        }
        out[2 * i] = l + ev.l[i];
        out[2 * i + 1] = r + ev.r[i];
    }
    // no DC, then the same loudness for every venue, peaks kept soft
    let mean = [0, 1].map(|c| out.iter().skip(c).step_by(2).map(|&x| x as f64).sum::<f64>() / n as f64);
    for (i, x) in out.iter_mut().enumerate() {
        *x -= mean[i % 2] as f32;
    }
    let rms = (out.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / out.len() as f64).sqrt() as f32;
    let gain = if rms > 1e-9 { db(TARGET_DB) / rms } else { 0.0 };
    for x in &mut out {
        *x = soft_clip(*x * gain * 1.6) / 1.6;
    }
    out
}

/// Room tone: soft, dark noise, a little different in each ear.
fn room(b: &mut Bed, rng: &mut Rng, level: f32, fc: f32) {
    let (mut fl, mut fr) = (Svf::new(fc, 0.6), Svf::new(fc * 1.1, 0.6));
    let g = level * 0.6;
    for i in 0..b.l.len() {
        b.l[i] += fl.lp(rng.bi()) * g;
        b.r[i] += fr.lp(rng.bi()) * g;
    }
}

/// People talking at the other tables: each voice is breath noise through two moving
/// formants, shaped into syllables and phrases with pauses, kept at a distance by a
/// low-pass. `bright` scales the formants, `dist_hz` is the distance filter.
fn murmur(b: &mut Bed, rng: &mut Rng, voices: usize, level: f32, bright: f32, dist_hz: f32) {
    let len = b.l.len();
    let mut mono = vec![0.0f32; len];
    for _ in 0..voices {
        mono.iter_mut().for_each(|x| *x = 0.0);
        let low = rng.uni() < 0.5;
        let base = if low { rng.range(380.0, 560.0) } else { rng.range(520.0, 760.0) } * bright;
        let (mut f1, mut f2) = (Svf::new(base, 5.0), Svf::new(base * 2.6, 6.0));
        let mut i = (rng.uni() * SR * 3.0) as usize;
        while i < len {
            // a phrase of syllables, then a pause
            let phrase = samples(rng.range(1.2, 4.5));
            let rate = rng.range(3.6, 6.2);
            let syl = (SR / rate) as usize;
            let end = (i + phrase).min(len);
            while i < end {
                let amp = rng.range(0.35, 1.0);
                let shift = rng.range(0.85, 1.2);
                f1.set(base * shift, 5.0);
                f2.set(base * 2.6 * rng.range(0.9, 1.15), 6.0);
                let s_len = (syl as f32 * rng.range(0.7, 1.3)) as usize;
                for k in 0..s_len.min(len - i) {
                    let ph = k as f32 / s_len as f32;
                    let env = (PI * ph).sin().powf(1.5) * amp;
                    let x = rng.bi();
                    mono[i + k] += (f1.bp(x) + 0.55 * f2.bp(x)) * env;
                }
                i += s_len;
            }
            i += samples(rng.range(0.4, 2.6));
        }
        let pan = pan_gains(rng.range(-0.85, 0.85));
        let g = level * rng.range(0.6, 1.0) * 0.5;
        for (k, x) in mono.iter().enumerate() {
            b.l[k] += x * g * pan.0;
            b.r[k] += x * g * pan.1;
        }
    }
    // distance: the room swallows the highs
    let (mut dl, mut dr) = (Svf::new(dist_hz, 0.7), Svf::new(dist_hz, 0.7));
    for i in 0..len {
        b.l[i] = dl.lp(b.l[i]);
        b.r[i] = dr.lp(b.r[i]);
    }
}

/// Cups on saucers and glasses touching, `per_min` a minute.
fn clinks(b: &mut Bed, rng: &mut Rng, per_min: f32, level: f32) {
    let len = b.l.len();
    let count = (per_min * LEN / 60.0).round().max(1.0) as usize;
    for _ in 0..count {
        let at = rng.below(len);
        let base = rng.range(2100.0, 3600.0);
        let amp = level * rng.range(0.25, 1.0) * 0.12;
        let pan = pan_gains(rng.range(-0.9, 0.9));
        // a second touch now and then
        let hits = if rng.uni() < 0.35 { 2 } else { 1 };
        for h in 0..hits {
            let start = at + h * samples(rng.range(0.07, 0.16));
            let a = amp * if h == 0 { 1.0 } else { 0.6 };
            let partials = [(1.0, 0.22, 1.0), (2.76, 0.11, 0.5), (5.4, 0.05, 0.3)];
            for k in 0..samples(0.5) {
                let t = k as f32 / SR;
                let mut x = 0.0;
                for (m, tau, g) in partials {
                    x += sin_t(wrap01(base * m * t)) * (-t / tau).exp() * g;
                }
                b.put(start + k, x * a, pan);
            }
        }
    }
}

/// Waves on a shore: swells whose wash opens up as they break, then draw back.
fn waves(b: &mut Bed, rng: &mut Rng, level: f32, period: (f32, f32)) {
    let len = b.l.len();
    // the envelope of the swells
    let mut env = vec![0.0f32; len];
    let mut t = -rng.range(0.0, period.1) * SR;
    while (t as usize) < len || t < 0.0 {
        let p = rng.range(period.0, period.1) * SR;
        let peak = rng.range(0.6, 1.0);
        for k in 0..(p * 1.4) as usize {
            let i = t + k as f32;
            if i < 0.0 || i as usize >= len {
                continue;
            }
            let ph = k as f32 / p;
            // a slow rise, the break, a long withdrawal
            let e = if ph < 0.38 { smooth(ph / 0.38) } else { (-(ph - 0.38) * 3.2).exp() };
            env[i as usize] = env[i as usize].max(e * peak);
        }
        t += p;
    }
    let (mut fl, mut fr) = (Svf::new(600.0, 0.7), Svf::new(600.0, 0.7));
    let mut lag = 0.0f32;
    let g = level * 0.9;
    for i in 0..len {
        let e = env[i];
        lag += (env[i] - lag) * 0.00005;
        if i % 32 == 0 {
            fl.set(250.0 + 2400.0 * e * e, 0.6);
            fr.set(230.0 + 2200.0 * lag.max(e * 0.85).powi(2), 0.6);
        }
        let floor = 0.18;
        b.l[i] += fl.lp(rng.bi()) * (floor + e) * g;
        b.r[i] += fr.lp(rng.bi()) * (floor + e * 0.9) * g;
    }
}

/// Wind: noise through a band that wanders, in gusts. `howl` narrows the band.
fn wind(b: &mut Bed, rng: &mut Rng, level: f32, howl: bool) {
    let len = b.l.len();
    // a soft howl: a narrower band whistles, and the whistle tires the ear
    let q = if howl { 2.0 } else { 0.9 };
    let (mut fl, mut fr) = (Svf::new(400.0, q), Svf::new(420.0, q));
    let (mut gust, mut target, mut fc, mut fc_t) = (0.5f32, 0.5f32, 400.0f32, 400.0f32);
    let slew = onepole_coef(0.35);
    for i in 0..len {
        if i % samples(0.9) == 0 {
            target = rng.range(0.25, 1.0);
            fc_t = if howl { rng.range(260.0, 620.0) } else { rng.range(300.0, 900.0) };
        }
        gust += (target - gust) * slew;
        fc += (fc_t - fc) * slew;
        if i % 32 == 0 {
            fl.set(fc, q);
            fr.set(fc * 1.07, q);
        }
        let g = level * gust * if howl { 0.55 } else { 0.7 };
        b.l[i] += fl.bp(rng.bi()) * g;
        b.r[i] += fr.bp(rng.bi()) * g;
    }
}

/// Gulls far off: a few calls of two to four cries, gliding down.
fn gulls(b: &mut Bed, rng: &mut Rng, calls: usize, level: f32) {
    let len = b.l.len();
    for _ in 0..calls {
        let mut at = rng.below(len);
        let pan = pan_gains(rng.range(-0.9, 0.9));
        let base = rng.range(1150.0, 1500.0);
        let amp = level * rng.range(0.5, 1.0) * 0.08;
        for _ in 0..2 + rng.below(3) {
            let dur = rng.range(0.16, 0.3);
            let mut ph = 0.0f32;
            let mut f = Svf::new(2400.0, 0.7);
            for k in 0..samples(dur) {
                let u = k as f32 / samples(dur) as f32;
                let hz = base * (1.0 - 0.3 * u) * (1.0 + 0.02 * sin_t(wrap01(k as f32 * 28.0 / SR)));
                ph = wrap01(ph + hz / SR);
                let x = sin_t(ph) + 0.5 * sin_t(wrap01(ph * 2.0)) + 0.25 * sin_t(wrap01(ph * 3.0));
                let env = (PI * u).sin() * (1.0 - u * 0.4);
                b.put(at + k, f.lp(x) * env * amp, pan);
            }
            at += samples(dur + rng.range(0.08, 0.2));
        }
    }
}

/// Crickets: each one chirps three or four quick pulses at its own pitch and pace.
fn crickets(b: &mut Bed, rng: &mut Rng, count: usize, level: f32) {
    let len = b.l.len();
    for _ in 0..count {
        let hz = rng.range(4300.0, 5400.0);
        let every = rng.range(0.55, 1.05);
        let pulses = 3 + rng.below(2);
        let pan = pan_gains(rng.range(-0.95, 0.95));
        let amp = level * rng.range(0.4, 1.0) * 0.05;
        // a whole number of chirps per loop, so the rhythm runs on across the seam
        let chirps = (LEN / every).round() as usize;
        let step = len / chirps;
        let offset = rng.below(step);
        for c in 0..chirps {
            let start = offset + c * step + samples(rng.range(0.0, 0.03));
            let soft = rng.range(0.6, 1.0);
            for p in 0..pulses {
                let s = start + p * samples(0.032);
                let plen = samples(0.018);
                for k in 0..plen {
                    let u = k as f32 / plen as f32;
                    let x = sin_t(wrap01(hz * k as f32 / SR)) * (PI * u).sin();
                    b.put(s + k, x * amp * soft, pan);
                }
            }
        }
    }
}

/// A fire: the low breath of the flames and their crackle.
fn fire(cont: &mut Bed, ev: &mut Bed, rng: &mut Rng, level: f32) {
    let len = cont.l.len();
    // the breath sits above 150 Hz, or small speakers would only play the crackle
    let (mut fl, mut fr) = (Svf::new(380.0, 0.6), Svf::new(400.0, 0.6));
    let (mut flick, mut target) = (0.6f32, 0.6f32);
    let slew = onepole_coef(1.5);
    for i in 0..len {
        if i % samples(0.25) == 0 {
            target = rng.range(0.35, 1.0);
        }
        flick += (target - flick) * slew;
        let g = level * flick * 1.1;
        cont.l[i] += fl.lp(rng.bi()) * g;
        cont.r[i] += fr.lp(rng.bi()) * g;
    }
    // crackles: many small, some loud pops
    let elen = ev.l.len();
    let count = (9.0 * LEN) as usize;
    let mut hp = Svf::new(1400.0, 0.8);
    for _ in 0..count {
        let at = rng.below(elen);
        let big = rng.uni() < 0.07;
        let amp = level * if big { rng.range(0.12, 0.24) } else { rng.range(0.01, 0.06) };
        let tau = if big { rng.range(0.008, 0.02) } else { rng.range(0.002, 0.008) };
        let pan = pan_gains(rng.range(-0.35, 0.35));
        for k in 0..samples(tau * 6.0) {
            let t = k as f32 / SR;
            b_put_hp(ev, &mut hp, at + k, rng.bi() * (-t / tau).exp() * amp, pan);
        }
    }
}

#[inline]
fn b_put_hp(b: &mut Bed, hp: &mut Svf, i: usize, x: f32, pan: (f32, f32)) {
    let y = hp.hp(x);
    b.put(i, y, pan);
}

/// A night train: the rumble of the carriage, its sway, and the wheels on the rail
/// joints (two bogies, two axles each).
fn train(cont: &mut Bed, ev: &mut Bed, rng: &mut Rng, level: f32) {
    let len = cont.l.len();
    let (mut lo_l, mut lo_r) = (Svf::new(95.0, 0.7), Svf::new(100.0, 0.7));
    let (mut mid_l, mut mid_r) = (Svf::new(420.0, 0.8), Svf::new(450.0, 0.8));
    // the steel singing on the rails
    let (mut hiss_l, mut hiss_r) = (Svf::new(1900.0, 1.2), Svf::new(2100.0, 1.2));
    for i in 0..len {
        let t = i as f32 / SR;
        // a slow sway, kept periodic in the loop
        let sway = 0.8 + 0.2 * sin_t(wrap01(t * 3.0 / LEN));
        let g = level * sway;
        cont.l[i] += (lo_l.lp(rng.bi()) * 1.2 + mid_l.lp(rng.bi()) * 0.7 + hiss_l.bp(rng.bi()) * 0.05) * g;
        cont.r[i] += (lo_r.lp(rng.bi()) * 1.2 + mid_r.lp(rng.bi()) * 0.7 + hiss_r.bp(rng.bi()) * 0.05) * g;
    }
    // 16 rail lengths per loop (1.25 s each): ta-tak ... ta-tak
    let elen = ev.l.len();
    let per = elen / 16;
    for j in 0..16 {
        for (off, axle_gap) in [(0.0, 0.11), (0.46, 0.11)] {
            for a in 0..2 {
                let at = j * per + samples(off + a as f32 * axle_gap + rng.range(0.0, 0.006));
                let amp = level * rng.range(0.8, 1.0) * if a == 0 { 0.5 } else { 0.42 };
                clack(ev, rng, at, amp);
            }
        }
    }
}

/// One wheel on a rail joint: a thump with a metallic click on top.
fn clack(b: &mut Bed, rng: &mut Rng, at: usize, amp: f32) {
    let mut bp = Svf::new(1700.0, 2.5);
    let mut ph = 0.0f32;
    for k in 0..samples(0.12) {
        let t = k as f32 / SR;
        let hz = 140.0 - 50.0 * (t / 0.12);
        ph = wrap01(ph + hz / SR);
        let thump = sin_t(ph) * (-t / 0.035).exp();
        let click = bp.bp(rng.bi()) * (-t / 0.008).exp() * 0.5;
        b.put(at + k, (thump + click) * amp, (0.72, 0.69));
    }
}

/// A wall clock: tick and tock, once a second (twenty in a loop).
fn clock(b: &mut Bed, pan: f32, level: f32) {
    let len = b.l.len();
    let pan = pan_gains(pan);
    let mut rng = Rng::new(0xC10C);
    for s in 0..LEN as usize {
        let hz = if s % 2 == 0 { 3100.0 } else { 2500.0 };
        let mut bp = Svf::new(hz, 9.0);
        let at = (s * len) / LEN as usize;
        for k in 0..samples(0.05) {
            let t = k as f32 / SR;
            let x = bp.bp(rng.bi() * (-t / 0.002).exp()) + sin_t(wrap01(hz * 0.5 * t)) * (-t / 0.012).exp() * 0.15;
            b.put(at + k, x * level * 0.22, pan);
        }
    }
}
