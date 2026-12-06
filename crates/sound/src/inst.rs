//! Instrument voices shared by the sound effects and the music.
//!
//! Every voice *adds* into the `out` slice it is given (index 0 = note start)
//! and never renders past `out.len()`.

use crate::dsp::*;

// ---------------------------------------------------------------------------
// Karplus–Strong plucked string

/// Reusable buffers for [`ks`].
#[derive(Default)]
pub struct KsScratch {
    line: Vec<f32>,
    exc: Vec<f32>,
    tmp: Vec<f32>,
}

#[derive(Clone, Copy)]
pub struct Pluck {
    pub freq: f32,
    /// Decay time of the fundamental (s).
    pub t60: f32,
    /// Excitation brightness 0..1.
    pub bright: f32,
    /// Loss-filter weight 0 (bright sustain) .. 0.5 (dark, classic KS).
    pub damp: f32,
    /// Pluck position as a fraction of the string (comb notch).
    pub pick: f32,
    /// Samples before the string is muted.
    pub hold: usize,
    /// Decay time once muted (s).
    pub mute_t60: f32,
}


fn make_exc(s: &mut KsScratch, n: usize, bright: f32, pick: f32, rng: &mut Rng) {
    let a = (0.03 + 0.97 * bright * bright).min(1.0);
    s.tmp.clear();
    let mut z = 0.0;
    for _ in 0..32 {
        z += a * (rng.bi() - z);
    }
    for _ in 0..n {
        z += a * (rng.bi() - z);
        s.tmp.push(z);
    }
    // second smoothing pass backwards: zero-phase-ish, rounder pluck
    let mut z = s.tmp[n - 1];
    for v in s.tmp.iter_mut().rev() {
        z += a * (*v - z);
        *v = z;
    }
    let m = ((pick * n as f32) as usize).clamp(1, n.saturating_sub(1).max(1));
    s.exc.clear();
    let mut mean = 0.0;
    for i in 0..n {
        let v = s.tmp[i] - s.tmp[(i + n - m) % n];
        mean += v;
        s.exc.push(v);
    }
    mean /= n as f32;
    let mut e2 = 0.0;
    for v in s.exc.iter_mut() {
        *v -= mean;
        e2 += *v * *v;
    }
    let rms = (e2 / n as f32).sqrt().max(1e-9);
    let k = 1.0 / rms;
    for v in s.exc.iter_mut() {
        *v *= k;
    }
}

/// Karplus–Strong string with an allpass fractional tuning stage.
/// `picks`: (sample offset, amplitude), sorted; re-picks re-excite the same
/// vibrating string (mandolin tremolo). Returns the number of samples
/// rendered (the string stops early once it has decayed).
pub fn ks(out: &mut [f32], p: &Pluck, picks: &[(usize, f32)], rng: &mut Rng, s: &mut KsScratch) -> usize {
    if picks.is_empty() || out.is_empty() {
        return 0;
    }
    let period = SR / p.freq.max(20.0);
    let sd = p.damp.clamp(0.0, 0.5);
    let target = period - sd;
    let mut n = target as usize;
    let mut frac = target - n as f32;
    if frac < 0.15 {
        n -= 1;
        frac += 1.0;
    }
    let n = n.max(2);
    let c = (1.0 - frac) / (1.0 + frac);
    let g = 0.001f32.powf(1.0 / (p.freq * p.t60.max(0.01)));
    let gm = 0.001f32.powf(1.0 / (p.freq * p.mute_t60.max(0.005)));
    let mut line = core::mem::take(&mut s.line);
    line.clear();
    line.resize(n, 0.0);
    let (mut idx, mut xprev, mut apx, mut apy) = (0usize, 0.0f32, 0.0f32, 0.0f32);
    let mut next = 0;
    let mut peak_amp: f32 = 0.0;
    let len = out.len();
    let mut i = 0;
    let mut last_check = 0;
    while i < len {
        // block up to the next pick or a 1024-sample check point
        let mut end = (i + 1024).min(len);
        if next < picks.len() {
            if picks[next].0 <= i {
                let amp = picks[next].1;
                make_exc(s, n, p.bright * (0.55 + 0.45 * amp.min(1.0)), p.pick, rng);
                let keep = if next == 0 { 0.0 } else { 0.55 };
                for k in 0..n {
                    let j = (idx + k) % n;
                    line[j] = line[j] * keep + s.exc[k] * amp;
                }
                peak_amp = peak_amp.max(amp);
                next += 1;
                continue;
            }
            end = end.min(picks[next].0);
        }
        let gc = if i < p.hold { g } else { gm };
        let end = if i < p.hold { end.min(p.hold.max(i + 1)) } else { end };
        for o in out[i..end].iter_mut() {
            let x0 = line[idx];
            let lp = gc * ((1.0 - sd) * x0 + sd * xprev);
            xprev = x0;
            let ap = c * lp + apx - c * apy;
            apx = lp;
            apy = ap;
            line[idx] = ap;
            idx += 1;
            if idx == n {
                idx = 0;
            }
            *o += x0;
        }
        i = end;
        if next >= picks.len() && i >= last_check + 1024 {
            last_check = i;
            let m = line.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
            if m < 2e-4 * peak_amp {
                break;
            }
        }
    }
    s.line = line;
    i.min(len)
}

// ---------------------------------------------------------------------------
// Modal resonators (bells, wood, metal, glass, drums)

/// Sum of exponentially decaying sines: `(freq, amp, tau)`, started in sine
/// phase (no click) with a linear `attack` ramp. Each group of modes rings
/// for six time constants of its longest mode (-52 dB) and is faded out over
/// the last 15 % of that, so tails end without a step. Modes are processed four at a time (independent complex
/// rotations) so the recurrences pipeline / vectorise.
pub fn modal(out: &mut [f32], modes: &[(f32, f32, f32)], amp: f32, attack: f32) {
    const MAXM: usize = 24;
    // (cos, sin, decay, amp, len)
    let mut ms = [(0f32, 0f32, 0f32, 0f32, 0usize); MAXM];
    let mut cnt = 0;
    for &(f, a, tau) in modes {
        if f <= 0.0 || f >= SR * 0.45 || a == 0.0 || cnt == MAXM {
            continue;
        }
        let w = TAU * f / SR;
        let (sn, cs) = w.sin_cos();
        let n = samples(tau * 6.0).min(out.len());
        if n == 0 {
            continue;
        }
        ms[cnt] = (cs, sn, tau_coef(tau), a * amp, n);
        cnt += 1;
    }
    let ms = &mut ms[..cnt];
    ms.sort_by_key(|m| core::cmp::Reverse(m.4));
    let na = samples(attack).max(1);
    let inv_na = 1.0 / na as f32;
    for g in ms.chunks(4) {
        // Each mode is a decaying phasor z[n+1] = z[n]·r. The recurrence is
        // latency bound, so even and odd samples run as two independent
        // chains rotated by r² (same output, twice the parallelism).
        let mut c2 = [0f32; 4];
        let mut s2 = [0f32; 4];
        // [a_re, a_im, b_re, b_im]: chain A holds even samples, B odd ones
        let mut st = [[0f32; 4]; 4];
        for (k, m) in g.iter().enumerate() {
            let (c, sn, d) = (m.0 as f64, m.1 as f64, m.2 as f64);
            let d2 = d * d;
            c2[k] = ((c * c - sn * sn) * d2) as f32;
            s2[k] = (2.0 * c * sn * d2) as f32;
            st[0][k] = m.3;
            st[2][k] = (m.3 as f64 * c * d) as f32;
            st[3][k] = (m.3 as f64 * sn * d) as f32;
        }
        // even segment boundaries keep the two chains in step
        let n = g[0].4 & !1;
        let ra = (na.min(n) + 1) & !1;
        let fs = (n - n * 15 / 100).max(ra) & !1;
        let inv_f = 1.0 / (n - fs).max(1) as f32;
        // The recurrence writes whole 4-lane vectors into a block buffer;
        // lane sums and gains are a separate pass.
        const BLK: usize = 128;
        let mut tmp = [[0f32; 4]; BLK];
        // attack ramp, body, closing fade (state stays in registers)
        for (lo, hi, g0, dg) in [(0, ra, 0.0, inv_na), (ra, fs, 1.0, 0.0), (fs, n, 1.0, -inv_f)] {
            for (bi, chunk) in out[lo..hi].chunks_mut(BLK).enumerate() {
                modal_fill(&mut tmp[..chunk.len()], &mut st, c2, s2);
                let g0 = g0 + (bi * BLK) as f32 * dg;
                for (t, (o, v)) in chunk.iter_mut().zip(tmp.iter()).enumerate() {
                    // i32 -> f32 converts in SIMD; usize -> f32 does not
                    *o += ((v[0] + v[1]) + (v[2] + v[3])) * (g0 + t as i32 as f32 * dg);
                }
            }
        }
    }
}

/// Advance two interleaved 4-mode chains (rotation by c2 + i·s2), writing
/// the imaginary parts of chain A and B to alternate entries of `tmp`.
/// SSE on x86-64 (baseline there); the scalar fallback does the same
/// operations in the same order, so output is identical across targets.
#[inline(always)]
fn modal_fill(tmp: &mut [[f32; 4]], st: &mut [[f32; 4]; 4], c2: [f32; 4], s2: [f32; 4]) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::*;
        let cv = _mm_loadu_ps(c2.as_ptr());
        let sv = _mm_loadu_ps(s2.as_ptr());
        let mut ar = _mm_loadu_ps(st[0].as_ptr());
        let mut ai = _mm_loadu_ps(st[1].as_ptr());
        let mut br = _mm_loadu_ps(st[2].as_ptr());
        let mut bi = _mm_loadu_ps(st[3].as_ptr());
        for pair in tmp.chunks_exact_mut(2) {
            _mm_storeu_ps(pair[0].as_mut_ptr(), ai);
            _mm_storeu_ps(pair[1].as_mut_ptr(), bi);
            let nr = _mm_sub_ps(_mm_mul_ps(ar, cv), _mm_mul_ps(ai, sv));
            ai = _mm_add_ps(_mm_mul_ps(ar, sv), _mm_mul_ps(ai, cv));
            ar = nr;
            let nr = _mm_sub_ps(_mm_mul_ps(br, cv), _mm_mul_ps(bi, sv));
            bi = _mm_add_ps(_mm_mul_ps(br, sv), _mm_mul_ps(bi, cv));
            br = nr;
        }
        _mm_storeu_ps(st[0].as_mut_ptr(), ar);
        _mm_storeu_ps(st[1].as_mut_ptr(), ai);
        _mm_storeu_ps(st[2].as_mut_ptr(), br);
        _mm_storeu_ps(st[3].as_mut_ptr(), bi);
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let [mut ar, mut ai, mut br, mut bi] = *st;
        for pair in tmp.chunks_exact_mut(2) {
            pair[0] = ai;
            pair[1] = bi;
            let nr: [f32; 4] = core::array::from_fn(|k| ar[k] * c2[k] - ai[k] * s2[k]);
            ai = core::array::from_fn(|k| ar[k] * s2[k] + ai[k] * c2[k]);
            ar = nr;
            let nr: [f32; 4] = core::array::from_fn(|k| br[k] * c2[k] - bi[k] * s2[k]);
            bi = core::array::from_fn(|k| br[k] * s2[k] + bi[k] * c2[k]);
            br = nr;
        }
        *st = [ar, ai, br, bi];
    }
}

/// Bell made from struck-bell partial ratios (hum, prime, tierce, quint,
/// nominal and upper partials). `bright` 0..1 scales upper partials.
pub fn bell(out: &mut [f32], f: f32, amp: f32, tau: f32, bright: f32) {
    let b = bright.clamp(0.0, 1.0);
    let modes = [
        (f * 0.5, 0.35, tau * 1.3),
        (f, 1.0, tau),
        (f * 1.19, 0.30 * b + 0.05, tau * 0.7),
        (f * 1.5, 0.22, tau * 0.6),
        (f * 2.0, 0.45 * b + 0.1, tau * 0.5),
        (f * 2.51, 0.22 * b, tau * 0.35),
        (f * 3.01, 0.16 * b, tau * 0.28),
        (f * 4.07, 0.10 * b, tau * 0.18),
    ];
    modal(out, &modes, amp * 0.55, 0.0015);
}

/// Glass / glockenspiel bar (free-bar mode ratios).
pub fn glass(out: &mut [f32], f: f32, amp: f32, tau: f32) {
    let modes = [(f, 1.0, tau), (f * 2.756, 0.32, tau * 0.45), (f * 5.404, 0.12, tau * 0.22), (f * 2.0, 0.08, tau * 0.6)];
    modal(out, &modes, amp, 0.001);
}

/// Marimba-like mallet bar (tuned bar: 1, ~4, ~10).
pub fn mallet(out: &mut [f32], f: f32, amp: f32, tau: f32) {
    let modes = [(f, 1.0, tau), (f * 3.93, 0.28, tau * 0.25), (f * 9.2, 0.06, tau * 0.1), (f * 2.0, 0.05, tau * 0.4)];
    modal(out, &modes, amp, 0.0015);
}

// ---------------------------------------------------------------------------
// FM

#[derive(Clone, Copy)]
pub struct Fm {
    pub f: f32,
    pub ratio: f32,
    pub index: f32,
    pub index_tau: f32,
    pub attack: f32,
    pub tau: f32,
    pub len: usize,
}

/// Two-operator FM tone (bells, electric piano, glassy pings).
pub fn fm(out: &mut [f32], p: &Fm, amp: f32) {
    let n = p.len.min(out.len());
    let mut env = Ping::new(p.attack, p.tau);
    let ik = tau_coef(p.index_tau);
    let mut idx = p.index / TAU;
    let ic = p.f / SR;
    let im = p.f * p.ratio / SR;
    let (mut pc, mut pm) = (Phasor::default(), Phasor::default());
    for o in out[..n].iter_mut() {
        let m = pm.sine(im) * idx;
        let v = sin_t(pc.tick(ic) + m);
        *o += v * env.next() * amp;
        idx *= ik;
    }
}

/// Electric-piano style tone (FM 1:1 with a touch of 14:1 tine).
pub fn epiano(out: &mut [f32], f: f32, amp: f32, hold: usize, rng: &mut Rng) {
    let rel = 0.9;
    let n = (hold + samples(rel)).min(out.len());
    let mut env = Adsr::new(0.003, 1.2, 0.0, rel);
    let ic = f / SR;
    let (mut pc, mut pm, mut pt) = (Phasor::at(rng.uni()), Phasor::default(), Phasor::default());
    let mut idx = 1.6 / TAU;
    let ik = tau_coef(0.5);
    let mut tine = 0.6 / TAU;
    let tk = tau_coef(0.03);
    let tine_n = samples(0.3);
    for (i, o) in out[..n].iter_mut().enumerate() {
        if i == hold {
            env.release();
        }
        let mut m = pm.sine(ic) * idx;
        if i < tine_n {
            m += pt.sine(ic * 14.0) * tine;
            tine *= tk;
        }
        *o += sin_t(pc.tick(ic) + m) * env.next() * amp;
        idx *= ik;
    }
}

// ---------------------------------------------------------------------------
// Brass

/// Control-rate block size for slow modulations.
const CR: usize = 16;

#[derive(Clone, Copy)]
pub struct Brass {
    /// Reference pitch for the filter key-tracking.
    pub freq: f32,
    pub hold: usize,
    pub attack: f32,
    /// Release time to -60 dB (s).
    pub release: f32,
    /// 0..1 filter brightness.
    pub bright: f32,
    /// Vibrato depth in cents.
    pub vib: f32,
}

/// Synth brass section: three detuned PolyBLEP saws per note (`(freq,
/// weight)` pairs), shared pitch scoop and vibrato, one filter envelope
/// "blat" for the whole section.
pub fn brass(out: &mut [f32], notes: &[(f32, f32)], p: &Brass, amp: f32, rng: &mut Rng) {
    const MAXN: usize = 6;
    let nn = notes.len().min(MAXN);
    let n = (p.hold + samples(p.release)).min(out.len());
    let mut aenv = Adsr::new(p.attack, 0.35, 0.82, p.release);
    let mut fenv = Adsr::new(p.attack * 1.4, 0.22, 0.38, p.release * 0.7);
    let mut oscs = [Phasor::default(); 3 * MAXN];
    let mut base = [0f32; 3 * MAXN];
    let mut w = [0f32; 3 * MAXN];
    let det = [cents(-6.0), 1.0, cents(6.5)];
    for k in 0..nn {
        for j in 0..3 {
            oscs[3 * k + j] = Phasor::at(rng.uni());
            base[3 * k + j] = notes[k].0 / SR * det[j];
            w[3 * k + j] = notes[k].1;
        }
    }
    let mut sv = Svf::default();
    let mut tame = OnePole::new(9000.0);
    let mut scoop = 1.0f32;
    let sk = tau_coef(0.03).powi(CR as i32);
    let mut vib = Phasor::at(rng.uni());
    let vinc = 5.3 * CR as f32 / SR;
    let vdepth = p.vib / 1731.0; // cents -> ratio (approx.)
    let vstart = samples(0.22) as f32;
    let vramp = 1.0 / samples(0.35) as f32;
    let mut incs = [0f32; 3 * MAXN];
    let mut i = 0;
    let mut fe = 0.0;
    while i < n {
        let end = (i + CR).min(n);
        let vr = ((i as f32 - vstart) * vramp).clamp(0.0, 1.0);
        let pm = (1.0 - 0.028 * scoop) * (1.0 + vdepth * vr * sin_t(vib.tick(vinc)));
        scoop *= sk;
        for k in 0..3 * nn {
            incs[k] = base[k] * pm;
        }
        let fc = p.freq * (1.1 + 9.0 * p.bright * fe) + 200.0 * fe;
        sv.set_g(svf_g(fc.min(16000.0)), 0.75);
        for o in out[i..end].iter_mut() {
            if i == p.hold {
                aenv.release();
                fenv.release();
            }
            i += 1;
            let mut v = 0.0;
            for k in 0..3 * nn {
                v += oscs[k].saw(incs[k]) * w[k];
            }
            fe = fenv.next();
            let y = tame.lp(sv.lp(v * 0.33 + rng.bi() * 0.04 * fe));
            *o += y * aenv.next() * amp;
        }
    }
}

// ---------------------------------------------------------------------------
// Pads

#[derive(Clone, Copy)]
pub struct Pad {
    pub hold: usize,
    pub attack: f32,
    /// Release time to -60 dB (s).
    pub release: f32,
    pub cutoff: f32,
    pub detune: f32,
    /// Saws per note.
    pub voices: usize,
    /// Amplitude tremolo rate (Hz, 0 = off) and depth (0..1).
    pub trem: (f32, f32),
}

/// Strings-like saw ensemble for a chord: `voices` detuned saws per note
/// with individual gentle vibrato, one shared envelope and low-pass (the
/// filter is fixed, so sharing it is identical to filtering every note).
pub fn saw_pad(out: &mut [f32], freqs: &[f32], p: &Pad, amp: f32, rng: &mut Rng) {
    const MAXO: usize = 18;
    let v = p.voices.clamp(1, 6);
    let no = (freqs.len() * v).min(MAXO);
    let mut oscs = [Phasor::default(); MAXO];
    let mut base = [0f32; MAXO];
    let mut vibs = [Phasor::default(); MAXO];
    for k in 0..no {
        let (note, j) = (k / v, k % v);
        oscs[k] = Phasor::at(rng.uni());
        vibs[k] = Phasor::at(rng.uni());
        let spread = if v == 1 { 0.0 } else { j as f32 / (v - 1) as f32 * 2.0 - 1.0 };
        base[k] = freqs[note] / SR * cents(spread * p.detune + rng.bi() * 1.5);
    }
    let n = (p.hold + samples(p.release)).min(out.len());
    let mut env = Adsr::new(p.attack, 1.0, 1.0, p.release);
    let mut sv = Svf::new(p.cutoff, 0.6);
    let mut sv2 = Svf::new(p.cutoff * 1.4, 0.6);
    let vinc = 4.8 * CR as f32 / SR;
    let vd = 0.0035;
    let mut tr = Phasor::default();
    let tinc = p.trem.0 / SR;
    let norm = 0.5 / (v as f32).sqrt();
    let mut incs = [0f32; MAXO];
    let mut i = 0;
    while i < n {
        let end = (i + CR).min(n);
        for k in 0..no {
            incs[k] = base[k] * (1.0 + vd * sin_t(vibs[k].tick(vinc)));
        }
        for o in out[i..end].iter_mut() {
            if i == p.hold {
                env.release();
            }
            i += 1;
            let mut s = 0.0;
            for k in 0..no {
                s += oscs[k].saw(incs[k]);
            }
            let mut y = sv2.lp(sv.lp(s * norm));
            if tinc > 0.0 {
                let t = 0.5 + 0.5 * sin_t(tr.tick(tinc));
                y *= 1.0 - p.trem.1 * t * t;
            }
            *o += y * env.next() * amp;
        }
    }
}

/// Choir-like "aah" section: four detuned, individually vibrating saws per
/// note, summed through one vowel formant bank. `release` is the time to
/// -60 dB.
pub fn choir(out: &mut [f32], freqs: &[f32], hold: usize, attack: f32, release: f32, amp: f32, rng: &mut Rng) {
    const MAXO: usize = 24;
    let no = (freqs.len() * 4).min(MAXO);
    let n = (hold + samples(release)).min(out.len());
    let mut oscs = [Phasor::default(); MAXO];
    let mut base = [0f32; MAXO];
    let mut vibs = [Phasor::default(); MAXO];
    let mut vrate = [0f32; MAXO];
    for k in 0..no {
        oscs[k] = Phasor::at(rng.uni());
        vibs[k] = Phasor::at(rng.uni());
        base[k] = freqs[k / 4] / SR * cents(((k % 4) as f32 - 1.5) * 7.0 + rng.bi() * 2.0);
        vrate[k] = rng.range(4.6, 5.6) * CR as f32 / SR;
    }
    // "ah" formants (between alto and soprano)
    let mut b1 = Svf::new(760.0, 6.0);
    let mut b2 = Svf::new(1130.0, 8.0);
    let mut b3 = Svf::new(2750.0, 11.0);
    let mut lp = OnePole::new(5500.0);
    let mut breath = Svf::new(2500.0, 0.8);
    let mut env = Adsr::new(attack, 1.0, 1.0, release);
    let norm = 0.25 / (freqs.len().max(1) as f32).sqrt();
    let mut incs = [0f32; MAXO];
    let mut i = 0;
    while i < n {
        let end = (i + CR).min(n);
        for k in 0..no {
            incs[k] = base[k] * (1.0 + 0.004 * sin_t(vibs[k].tick(vrate[k])));
        }
        for o in out[i..end].iter_mut() {
            if i == hold {
                env.release();
            }
            i += 1;
            let mut s = 0.0;
            for k in 0..no {
                s += oscs[k].saw(incs[k]);
            }
            let s = s * norm + breath.bp(rng.bi()) * 0.08;
            let y = b1.bp(s) + b2.bp(s) * 0.55 + b3.bp(s) * 0.22 + s * 0.05;
            *o += lp.lp(y) * env.next() * amp;
        }
    }
}

/// Accordion-ish reeds: musette-detuned pulses (three reeds per note) for
/// one or more simultaneous notes sharing one reed-chamber filter, with a
/// bellows envelope.
pub fn accordion(out: &mut [f32], freqs: &[f32], hold: usize, amp: f32, bright: f32, rng: &mut Rng) {
    const MAXN: usize = 4;
    let rel = 0.28;
    let n = (hold + samples(rel)).min(out.len());
    let nn = freqs.len().min(MAXN);
    let mut r = [Phasor::default(); 3 * MAXN];
    let mut incs = [0f32; 3 * MAXN];
    for k in 0..nn {
        let base = freqs[k] / SR;
        incs[3 * k] = base * cents(-9.0);
        incs[3 * k + 1] = base;
        incs[3 * k + 2] = base * cents(10.0);
        for j in 0..3 {
            r[3 * k + j] = Phasor::at(rng.uni());
        }
    }
    let gains = [0.8f32, 1.0, 0.7];
    let mut env = Adsr::new(0.045, 0.3, 0.85, rel);
    let mut sv = Svf::new(1400.0 + 2600.0 * bright, 0.7);
    let mut body = Svf::new(1150.0, 2.0);
    let mut sw = Phasor::at(rng.uni());
    let sinc = rng.range(0.6, 1.1) * CR as f32 / SR;
    let mut i = 0;
    while i < n {
        let end = (i + CR).min(n);
        // slow bellows swell
        let swell = 0.92 + 0.08 * sin_t(sw.tick(sinc));
        for o in out[i..end].iter_mut() {
            if i == hold {
                env.release();
            }
            i += 1;
            let mut s = 0.0;
            for k in 0..3 * nn {
                s += r[k].pulse(incs[k], 0.38) * gains[k % 3];
            }
            let y = sv.lp(s * 0.3);
            let y = y + body.bp(y) * 0.35;
            *o += y * env.next() * swell * amp;
        }
    }
}

// ---------------------------------------------------------------------------
// Percussion

/// Pitched drum / boom: sine with exponential pitch drop plus a soft click.
pub fn kick(out: &mut [f32], f_hi: f32, f_lo: f32, pitch_tau: f32, tau: f32, amp: f32, click: f32) {
    let n = samples(tau * 8.0).min(out.len());
    let pk = tau_coef(pitch_tau);
    let mut d = 1.0f32;
    let mut env = Ping::new(0.0015, tau);
    let mut ph = Phasor::default();
    let mut cenv = 1.0f32;
    let ck = tau_coef(0.0025);
    let mut cl = OnePole::new(3000.0);
    let mut rng = Rng::new(0x51ab);
    for o in out[..n].iter_mut() {
        let f = f_lo + (f_hi - f_lo) * d;
        d *= pk;
        let v = ph.sine(f / SR);
        let c = cl.lp(rng.bi()) * cenv * click;
        cenv *= ck;
        *o += (v + c) * env.next() * amp;
    }
}

/// Timpani: membrane modes (plus a short sharp "settle" partial) and a felt
/// mallet thump.
pub fn timpani(out: &mut [f32], f: f32, amp: f32, tau: f32, rng: &mut Rng) {
    let modes = [
        (f, 1.0, tau),
        (f * 1.504, 0.55, tau * 0.7),
        (f * 1.742, 0.35, tau * 0.55),
        (f * 2.0, 0.3, tau * 0.5),
        (f * 2.245, 0.18, tau * 0.4),
        (f * 2.494, 0.12, tau * 0.33),
        (f * 2.8, 0.07, tau * 0.25),
        (f * 1.045, 0.3, 0.05),
    ];
    modal(out, &modes, amp * 0.45, 0.003);
    noise_hit(out, &NoiseHit { attack: 0.001, tau: 0.03, hp: 0.0, lp: 190.0, bp: None, len: 0.22 }, amp * 1.6, rng);
}

/// Generic filtered-noise hit. `hp`/`lp` in Hz (0 = bypass), `bp` (Hz, q)
/// optional band-pass.
pub struct NoiseHit {
    pub attack: f32,
    pub tau: f32,
    pub hp: f32,
    pub lp: f32,
    pub bp: Option<(f32, f32)>,
    pub len: f32,
}

pub fn noise_hit(out: &mut [f32], p: &NoiseHit, amp: f32, rng: &mut Rng) {
    let n = samples(p.len).min(out.len());
    let mut env = Ping::new(p.attack, p.tau);
    let mut h = Svf::new(p.hp.max(10.0), 0.7);
    let mut l = Svf::new(if p.lp > 0.0 { p.lp } else { 18000.0 }, 0.7);
    let mut b = p.bp.map(|(f, q)| Svf::new(f, q));
    for o in out[..n].iter_mut() {
        let mut x = rng.bi();
        if p.hp > 0.0 {
            x = h.hp(x);
        }
        if p.lp > 0.0 {
            x = l.lp(x);
        }
        if let Some(bb) = b.as_mut() {
            x = bb.bp(x);
        }
        *o += x * env.next() * amp;
    }
}

/// Shaker grain.
pub fn shaker(out: &mut [f32], amp: f32, rng: &mut Rng) {
    noise_hit(out, &NoiseHit { attack: 0.006, tau: 0.022, hp: 5200.0, lp: 11000.0, bp: None, len: 0.12 }, amp, rng);
}

/// Brush on a snare: soft broadband slap with a swishy tail.
pub fn brush(out: &mut [f32], amp: f32, rng: &mut Rng) {
    noise_hit(out, &NoiseHit { attack: 0.003, tau: 0.05, hp: 900.0, lp: 7000.0, bp: None, len: 0.3 }, amp, rng);
    noise_hit(out, &NoiseHit { attack: 0.012, tau: 0.09, hp: 2500.0, lp: 9000.0, bp: None, len: 0.45 }, amp * 0.35, rng);
    // body
    modal(out, &[(190.0, 0.5, 0.05), (330.0, 0.25, 0.03)], amp * 0.5, 0.002);
}

/// Tambourine: jingle bursts (metal resonances) plus optional head slap.
pub fn tambourine(out: &mut [f32], amp: f32, slap: f32, rng: &mut Rng) {
    let n = samples(0.32).min(out.len());
    let mut bands = [Svf::new(5400.0, 7.0), Svf::new(7100.0, 8.0), Svf::new(8900.0, 9.0), Svf::new(10800.0, 9.0)];
    let gains = [1.0, 0.8, 0.6, 0.35];
    // several jingle pairs hitting a few ms apart
    let offs = [0usize, samples(0.004), samples(0.009), samples(0.016), samples(0.024)];
    let ek = tau_coef(0.045);
    let mut envs = [0.0f32; 5];
    let mut hp = Svf::new(3500.0, 0.7);
    for (i, o) in out[..n].iter_mut().enumerate() {
        let mut e = 0.0;
        for k in 0..5 {
            if i == offs[k] {
                envs[k] = 1.0 - k as f32 * 0.14;
            }
            e += envs[k];
            envs[k] *= ek;
        }
        let x = hp.hp(rng.bi()) * e;
        let mut y = 0.0;
        for k in 0..4 {
            y += bands[k].bp(x) * gains[k];
        }
        *o += (y * 0.9 + x * 0.12) * amp;
    }
    if slap > 0.0 {
        modal(out, &[(240.0, 1.0, 0.04), (410.0, 0.4, 0.025)], amp * slap, 0.002);
        noise_hit(out, &NoiseHit { attack: 0.001, tau: 0.012, hp: 300.0, lp: 2500.0, bp: None, len: 0.08 }, amp * slap * 0.5, rng);
    }
}

/// Woodblock / tick: wooden bar modes plus a tiny click.
pub fn woodblock(out: &mut [f32], f: f32, amp: f32, tau: f32, rng: &mut Rng) {
    modal(out, &[(f, 1.0, tau), (f * 2.57, 0.35, tau * 0.45), (f * 4.2, 0.12, tau * 0.25)], amp, 0.0008);
    noise_hit(out, &NoiseHit { attack: 0.0004, tau: 0.0015, hp: 1500.0, lp: 6000.0, bp: None, len: 0.01 }, amp * 0.25, rng);
}

/// Frame drum (tamburello) low thump.
pub fn frame_drum(out: &mut [f32], amp: f32, rng: &mut Rng) {
    kick(out, 160.0, 92.0, 0.02, 0.09, amp, 0.25);
    modal(out, &[(185.0, 0.4, 0.07), (298.0, 0.2, 0.045)], amp * 0.6, 0.002);
    noise_hit(out, &NoiseHit { attack: 0.001, tau: 0.01, hp: 200.0, lp: 1800.0, bp: None, len: 0.05 }, amp * 0.3, rng);
}

/// Band-passed noise sweep (whoosh). Centre goes f0 -> f1 (exponential);
/// envelope is a smooth swell peaking at `peak` (0..1 of `dur`).
pub fn whoosh(out: &mut [f32], dur: f32, f0: f32, f1: f32, q: f32, peak: f32, amp: f32, rng: &mut Rng) {
    let n = samples(dur).min(out.len());
    if n < 2 {
        return;
    }
    let mut a = Svf::default();
    let mut b = Svf::default();
    let ratio = f1 / f0;
    let mut pink = OnePole::new(2500.0);
    for (i, o) in out[..n].iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        let fc = f0 * ratio.powf(t);
        let g = svf_g(fc);
        a.set_g(g, q);
        b.set_g(g, q * 0.7);
        let e = if t < peak { smooth(t / peak) } else { let u = 1.0 - (t - peak) / (1.0 - peak); u * u * smooth(u) };
        let x = rng.bi() * 0.7 + pink.lp(rng.bi()) * 0.9;
        *o += b.bp(a.bp(x)) * e * amp;
    }
}
