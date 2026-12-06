//! Music engine: note-by-note rendering into a stereo bus with a reverb send
//! and a chorus bus, then loop folding and a soft-clip master.
//!
//! Seamless loops: the arrangement is rendered for `loop + tail` frames
//! (notes may ring past the loop end, the reverb keeps decaying). The tail is
//! then added onto the start of the buffer. Everything before the fold is
//! linear and time-invariant (chorus LFOs are made loop-periodic), so the
//! folded buffer is exactly what the track sounds like in steady-state
//! looping. The master saturator is memoryless, applied after folding.

pub mod battle;
pub mod menu;
pub mod score;

use crate::dsp::*;
use crate::inst::*;
use crate::reverb::*;

pub const MAX_INST: usize = 12;

/// Pre-rendered variations of a percussion hit.
pub struct Pool(Vec<Vec<f32>>);

pub struct Mix {
    pub out: Vec<f32>,
    pub send: Vec<f32>,
    pub bus: Vec<f32>,
    pub frames: usize,
    pub total: usize,
    pub spq: f32,
    scratch: Vec<f32>,
    pub rngs: Vec<Rng>,
    pub human: Rng,
    pub ks: KsScratch,
    pub mask: u32,
}

impl Mix {
    pub fn new(qpm: f32, quarters: f32, tail: f32, seed: u64, mask: u32) -> Self {
        let spq = SR * 60.0 / qpm;
        let frames = (quarters * spq).round() as usize;
        let total = frames + samples(tail);
        Mix {
            out: vec![0.0; total * 2],
            send: vec![0.0; total],
            bus: vec![0.0; total],
            frames,
            total,
            spq,
            scratch: Vec::with_capacity(samples(4.0)),
            rngs: (0..MAX_INST as u64).map(|i| Rng::new(seed ^ (i * 0x1234_5679 + 17))).collect(),
            human: Rng::new(seed ^ 0xABCD),
            ks: KsScratch::default(),
            mask,
        }
    }

    /// Quarter-note position to a sample index (with optional humanise in ms).
    pub fn at(&mut self, q: f32, jitter_ms: f32) -> usize {
        let j = self.human.bi() * jitter_ms * 0.001 * SR;
        (q * self.spq + j).max(0.0) as usize
    }

    pub fn q(&self, quarters: f32) -> usize {
        (quarters * self.spq).max(0.0) as usize
    }

    pub fn vel(&mut self, v: f32, spread: f32) -> f32 {
        v * (1.0 + spread * self.human.bi())
    }

    pub fn enabled(&self, id: usize) -> bool {
        self.mask & (1 << id) != 0
    }

    fn mix_in(out: &mut [f32], sendbuf: &mut [f32], start: usize, src: &[f32], gain: f32, pan: f32, send: f32) {
        let (gl, gr) = pan_gains(pan);
        let (gl, gr) = (gl * gain, gr * gain);
        let n = src.len();
        for (d, &v) in out[2 * start..2 * (start + n)].chunks_exact_mut(2).zip(src.iter()) {
            d[0] += v * gl;
            d[1] += v * gr;
        }
        if send > 0.0 {
            let sg = send * gain;
            for (d, &v) in sendbuf[start..start + n].iter_mut().zip(src.iter()) {
                *d += v * sg;
            }
        }
    }

    /// Render one mono event with `f` (which returns how many samples it
    /// actually produced) and mix it with pan and reverb send.
    #[allow(clippy::too_many_arguments)]
    pub fn note(&mut self, id: usize, start: usize, len: usize, gain: f32, pan: f32, send: f32, f: impl FnOnce(&mut [f32], &mut Rng, &mut KsScratch) -> usize) {
        if !self.enabled(id) || start >= self.total {
            return;
        }
        let len = len.min(self.total - start);
        let mut s = core::mem::take(&mut self.scratch);
        s.clear();
        s.resize(len, 0.0);
        let used = f(&mut s, &mut self.rngs[id], &mut self.ks).min(len);
        Self::mix_in(&mut self.out, &mut self.send, start, &s[..used], gain, pan, send);
        self.scratch = s;
    }

    /// Render a note into the mono chorus bus (pads).
    pub fn bus_note(&mut self, id: usize, start: usize, len: usize, gain: f32, f: impl FnOnce(&mut [f32], &mut Rng)) {
        if !self.enabled(id) || start >= self.total {
            return;
        }
        let len = len.min(self.total - start);
        let mut s = core::mem::take(&mut self.scratch);
        s.clear();
        s.resize(len, 0.0);
        f(&mut s, &mut self.rngs[id]);
        for (d, &v) in self.bus[start..start + len].iter_mut().zip(s.iter()) {
            *d += v * gain;
        }
        self.scratch = s;
    }

    /// Pre-render `count` variations of a hit.
    pub fn pool(&mut self, id: usize, count: usize, len: f32, f: impl Fn(&mut [f32], &mut Rng)) -> Pool {
        let mut v = Vec::new();
        if self.enabled(id) {
            for _ in 0..count {
                let mut b = vec![0.0; samples(len)];
                f(&mut b, &mut self.rngs[id]);
                let end = b.iter().rposition(|x| x.abs() > 1e-6).map(|e| e + 1).unwrap_or(0);
                b.truncate(end);
                v.push(b);
            }
        }
        Pool(v)
    }

    /// Mix a random variation from `pool`.
    #[allow(clippy::too_many_arguments)]
    pub fn hit(&mut self, id: usize, start: usize, pool: &Pool, gain: f32, pan: f32, send: f32) {
        let k = self.human.below(pool.0.len().max(1));
        if !self.enabled(id) || pool.0.is_empty() || start >= self.total {
            return;
        }
        let src = &pool.0[k];
        let n = src.len().min(self.total - start);
        Self::mix_in(&mut self.out, &mut self.send, start, &src[..n], gain, pan, send);
    }

    pub fn finish(mut self, m: &Master) -> Vec<f32> {
        let loop_s = self.frames as f32 / SR;
        // chorus bus -> stereo + reverb send (silent stretches are skipped)
        if self.bus.iter().any(|&v| v != 0.0) {
            let cycles = (m.chorus_rate * loop_s).round().max(1.0);
            let mut ch = Chorus::new(cycles / loop_s, 0.011, 0.0032);
            let cycles2 = (m.chorus_rate * 0.73 * loop_s).round().max(1.0);
            let mut ch2 = Chorus::new(cycles2 / loop_s, 0.017, 0.0041);
            const B: usize = 1024; // > longest chorus delay
            let mut silent_run = 2;
            let mut i0 = 0;
            while i0 < self.total {
                let i1 = (i0 + B).min(self.total);
                let silent = self.bus[i0..i1].iter().all(|&v| v == 0.0);
                silent_run = if silent { silent_run + 1 } else { 0 };
                if silent_run >= 2 {
                    ch.skip(i1 - i0);
                    ch2.skip(i1 - i0);
                } else {
                    for i in i0..i1 {
                        let x = self.bus[i];
                        let (l, r) = ch.tick(x);
                        let (l2, r2) = ch2.tick(x);
                        self.out[2 * i] += (x * 0.45 + l * 0.55 + r2 * 0.35) * m.chorus_gain;
                        self.out[2 * i + 1] += (x * 0.45 + r * 0.55 + l2 * 0.35) * m.chorus_gain;
                        self.send[i] += x * m.chorus_send;
                    }
                }
                i0 = i1;
            }
        }
        self.bus = Vec::new();
        // reverb
        let mut rev = Reverb::new(m.rev_size, m.rev_rt60, m.rev_damp, m.rev_pre);
        let mut send = core::mem::take(&mut self.send);
        let out = &mut self.out;
        let g = m.rev_gain;
        rev.run(&mut send, |i, _, l, r| {
            out[2 * i] += l * g;
            out[2 * i + 1] += r * g;
        });
        drop(send);
        // master EQ (LTI, before the fold)
        let mut eq: [[Biquad; 2]; 2] = core::array::from_fn(|_| [Biquad::highpass(32.0, 0.7), Biquad::high_shelf(6500.0, m.high_shelf_db)]);
        for fr in self.out.chunks_exact_mut(2) {
            for c in 0..2 {
                let x = eq[c][0].tick(fr[c]);
                fr[c] = eq[c][1].tick(x);
            }
        }
        // fold the tail onto the start
        let n = self.frames;
        let tail = self.total - n;
        let fade_from = tail * 6 / 10;
        for j in 0..tail {
            let g = if j < fade_from { 1.0 } else { smooth((tail - j) as f32 / (tail - fade_from) as f32) };
            self.out[2 * j] += self.out[2 * (n + j)] * g;
            self.out[2 * j + 1] += self.out[2 * (n + j) + 1] * g;
        }
        self.out.truncate(2 * n);
        self.out.shrink_to_fit();
        master(&mut self.out, m.drive);
        self.out
    }
}

pub struct Master {
    pub rev_size: f32,
    pub rev_rt60: f32,
    pub rev_damp: f32,
    pub rev_pre: f32,
    pub rev_gain: f32,
    pub chorus_rate: f32,
    pub chorus_gain: f32,
    pub chorus_send: f32,
    pub high_shelf_db: f32,
    /// Level of the 99.9th percentile before the soft clipper.
    pub drive: f32,
}

/// Soft-clip limiter: drive the 99.9th-percentile level to `drive`, saturate
/// smoothly, then normalise the peak to -1 dBFS.
pub fn master(buf: &mut [f32], drive: f32) {
    let peak = buf.iter().fold(0f32, |a, &v| a.max(v.abs()));
    if peak <= 1e-9 {
        return;
    }
    const BINS: usize = 4096;
    let mut hist = vec![0u32; BINS];
    let k = (BINS - 1) as f32 / peak;
    for &v in buf.iter() {
        hist[(v.abs() * k) as usize] += 1;
    }
    let target = (buf.len() as f64 * 0.999) as u64;
    let mut acc = 0u64;
    let mut p999 = peak;
    for (i, &h) in hist.iter().enumerate() {
        acc += h as u64;
        if acc >= target {
            p999 = (i as f32 + 1.0) / k;
            break;
        }
    }
    let g = (drive / p999).min(1.6 / peak);
    let mut np = 0f32;
    for v in buf.iter_mut() {
        *v = soft_clip(*v * g);
        np = np.max(v.abs());
    }
    let n = crate::sfx::PEAK / np.max(1e-9);
    for v in buf.iter_mut() {
        *v *= n;
    }
}

// ---------------------------------------------------------------------------
// Band instruments (shared by both tracks)

/// Mandolin: double course of Karplus–Strong strings; tremolo notes are
/// re-picked `trem_per_q` times per quarter.
#[allow(clippy::too_many_arguments)]
pub fn mandolin(mx: &mut Mix, id: usize, t: f32, d: f32, m: i32, trem: bool, acc: bool, gain: f32, pan: f32, send: f32, trem_per_q: f32) {
    let start = mx.at(t, 4.0);
    let hold = mx.q(d).saturating_sub(samples(0.01));
    let f = midi_hz(m as f32);
    let mut picks: Vec<(usize, f32)> = Vec::new();
    if trem {
        let step = mx.spq / trem_per_q;
        let count = ((d * trem_per_q).round() as usize).max(1);
        for k in 0..count {
            let j = if k == 0 { 0.0 } else { mx.human.bi() * 0.0025 * SR };
            let pos = ((k as f32 * step + j).max(0.0)) as usize;
            let a = if k == 0 { 1.0 } else if k % 2 == 0 { 0.66 } else { 0.52 };
            // gentle swell through long notes
            let sw = 1.0 + 0.12 * (k as f32 / count as f32);
            picks.push((pos.min(hold.saturating_sub(1)), a * sw * (1.0 + 0.1 * mx.human.bi())));
        }
        picks.dedup_by_key(|p| p.0);
    } else {
        picks.push((0, if acc { 1.15 } else { 1.0 }));
    }
    let len = hold + samples(0.3);
    let t60 = 1.5 * (440.0 / f).powf(0.3);
    let off = samples(0.0012 + 0.0015 * mx.human.uni());
    mx.note(id, start, len, gain * 0.5, pan, send, |o, r, ks| {
        // two strings per course, slightly detuned, picked ~2 ms apart
        let mut used = 0;
        for (course, det) in [(0usize, -2.2f32), (1, 2.4)] {
            let ol = o.len();
            let o2 = if course == 0 { &mut o[..] } else { &mut o[off.min(ol)..] };
            let p = Pluck { freq: f * cents(det), t60, bright: 0.82, damp: 0.1, pick: 0.13, hold, mute_t60: 0.1 };
            let n = crate::inst::ks(o2, &p, &picks, r, ks);
            used = used.max(n + if course == 0 { 0 } else { off });
        }
        let used = (used + samples(0.01)).min(o.len());
        let mut lp = Svf::new(5200.0, 0.6);
        let mut body = Svf::new(820.0, 1.4);
        for x in o[..used].iter_mut() {
            let y = lp.lp(*x);
            *x = y + body.bp(y) * 0.25;
        }
        used
    });
}

/// Nylon-string guitar strum. `notes` ascending; `down` strums low→high.
#[allow(clippy::too_many_arguments)]
pub fn guitar_strum(mx: &mut Mix, id: usize, t: f32, hold_q: f32, notes: &[i32], down: bool, vel: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 5.0);
    let gap = if down { 0.011 } else { 0.008 };
    let n = notes.len().min(6);
    let mut strings = [(0usize, 0f32, 0f32); 6];
    for (k, s) in strings.iter_mut().enumerate().take(n) {
        let m = if down { notes[k] } else { notes[n - 1 - k] };
        let off = samples(gap * k as f32 + 0.002 * mx.human.uni());
        let v = vel * (if down { 1.0 - 0.06 * k as f32 } else { 0.85 - 0.08 * k as f32 }).max(0.3);
        *s = (off, midi_hz(m as f32), v);
    }
    let hold = mx.q(hold_q);
    let len = hold + samples(0.2);
    mx.note(id, start, len, gain, pan, send, |o, r, ks| {
        let mut used = 0;
        for &(off, f, v) in &strings[..n] {
            if off >= o.len() {
                continue;
            }
            let p = Pluck { freq: f, t60: 2.4 * (196.0 / f).powf(0.5), bright: 0.32 + 0.3 * v, damp: 0.36, pick: 0.21, hold: hold.saturating_sub(off), mute_t60: 0.07 };
            let u = crate::inst::ks(&mut o[off..], &p, &[(0, v)], r, ks);
            used = used.max(off + u);
        }
        let used = (used + samples(0.01)).min(o.len());
        let mut lp = OnePole::new(3200.0);
        let mut body = Svf::new(240.0, 1.2);
        for x in o[..used].iter_mut() {
            let y = lp.lp(*x);
            *x = y + body.bp(y) * 0.35;
        }
        used
    });
}

/// Single guitar pluck (fingerpicking).
#[allow(clippy::too_many_arguments)]
pub fn guitar_pluck(mx: &mut Mix, id: usize, t: f32, hold_q: f32, m: i32, vel: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 4.0);
    let f = midi_hz(m as f32);
    let hold = mx.q(hold_q);
    let p = Pluck { freq: f, t60: 2.6 * (196.0 / f).powf(0.5), bright: 0.3 + 0.3 * vel, damp: 0.34, pick: 0.2, hold, mute_t60: 0.12 };
    mx.note(id, start, hold + samples(0.3), gain * vel, pan, send, |o, r, ks| {
        let used = (crate::inst::ks(o, &p, &[(0, 1.0)], r, ks) + samples(0.01)).min(o.len());
        let mut lp = OnePole::new(3400.0);
        let mut body = Svf::new(240.0, 1.2);
        for x in o[..used].iter_mut() {
            let y = lp.lp(*x);
            *x = y + body.bp(y) * 0.35;
        }
        used
    });
}

/// Upright bass pizzicato: dark KS string plus a sine fundamental.
#[allow(clippy::too_many_arguments)]
pub fn upright_bass(mx: &mut Mix, id: usize, t: f32, d: f32, m: i32, vel: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 3.0);
    let f = midi_hz(m as f32);
    let hold = mx.q(d);
    let p = Pluck { freq: f, t60: 1.6, bright: 0.22 + 0.15 * vel, damp: 0.45, pick: 0.28, hold, mute_t60: 0.07 };
    mx.note(id, start, hold + samples(0.2), gain * vel, pan, send, |o, r, ks| {
        crate::inst::ks(o, &p, &[(0, 1.0)], r, ks);
        let mut env = Adsr::new(0.004, 0.45, 0.35, 0.2);
        let mut ph = Phasor::default();
        let mut lp = Svf::new(1400.0, 0.7);
        for (i, x) in o.iter_mut().enumerate() {
            if i == hold {
                env.release();
            }
            let s = ph.sine(f / SR) * env.next() * 0.9;
            *x = lp.lp(*x * 0.8) + s;
        }
        o.len()
    });
}

fn pizz_post(o: &mut [f32], used: usize) -> usize {
    let used = (used + samples(0.012)).min(o.len());
    let mut lp = Svf::new(4200.0, 0.7);
    let mut body = Svf::new(480.0, 1.3);
    let mut body2 = Svf::new(1050.0, 2.0);
    for x in o[..used].iter_mut() {
        let y = lp.lp(*x);
        *x = y * 0.8 + body.bp(y) * 0.45 + body2.bp(y) * 0.2;
    }
    used
}

fn pizz_pluck(f: f32, vel: f32, t60: f32) -> Pluck {
    Pluck { freq: f, t60: t60 * (330.0 / f).powf(0.25), bright: 0.5 + 0.3 * vel, damp: 0.3, pick: 0.17, hold: usize::MAX, mute_t60: 0.1 }
}

/// Pizzicato string (violin/viola-ish).
#[allow(clippy::too_many_arguments)]
pub fn pizz(mx: &mut Mix, id: usize, t: f32, m: i32, vel: f32, t60: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 3.0);
    let p = pizz_pluck(midi_hz(m as f32), vel, t60);
    mx.note(id, start, samples(t60 * 1.2 + 0.05), gain * vel, pan, send, |o, r, ks| {
        let u = crate::inst::ks(o, &p, &[(0, 1.0)], r, ks);
        pizz_post(o, u)
    });
}

/// A pizzicato chord (several players, a few ms apart), one shared body.
#[allow(clippy::too_many_arguments)]
pub fn pizz_chord(mx: &mut Mix, id: usize, t: f32, notes: &[i32], vel: f32, t60: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 3.0);
    let mut ps = [(0usize, pizz_pluck(1.0, 0.0, 1.0), 0f32); 4];
    let n = notes.len().min(4);
    for (k, p) in ps.iter_mut().enumerate().take(n) {
        let v = mx.vel(vel, 0.08);
        *p = (samples(0.004 * mx.human.uni()), pizz_pluck(midi_hz(notes[k] as f32), v, t60), v);
    }
    mx.note(id, start, samples(t60 * 1.2 + 0.05), gain, pan, send, |o, r, ks| {
        let mut used = 0;
        for (off, p, v) in &ps[..n] {
            if *off >= o.len() {
                continue;
            }
            let u = crate::inst::ks(&mut o[*off..], p, &[(0, *v)], r, ks);
            used = used.max(off + u);
        }
        pizz_post(o, used)
    });
}

/// Accordion chord or single note (dry bus; the reeds already beat).
#[allow(clippy::too_many_arguments)]
pub fn accordion_chord(mx: &mut Mix, id: usize, t: f32, d: f32, notes: &[i32], bright: f32, gain: f32, pan: f32, send: f32) {
    let start = mx.at(t, 3.0);
    let hold = mx.q(d).saturating_sub(samples(0.02));
    let mut fs = [0f32; 4];
    let n = notes.len().min(4);
    for k in 0..n {
        fs[k] = midi_hz(notes[k] as f32);
    }
    mx.note(id, start, hold + samples(0.3), gain, pan, send, |o, r, _| {
        accordion(o, &fs[..n], hold, 1.0, bright, r);
        o.len()
    });
}
