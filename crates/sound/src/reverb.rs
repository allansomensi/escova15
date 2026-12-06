//! Stereo feedback-delay-network reverb and a stereo chorus.

use crate::dsp::*;

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
    g: f32,
}

impl Allpass {
    fn new(len: usize, g: f32) -> Self {
        Allpass { buf: vec![0.0; len.max(1)], idx: 0, g }
    }
    #[inline(always)]
    fn tick(&mut self, x: f32) -> f32 {
        let wd = self.buf[self.idx];
        let w = x + self.g * wd;
        let y = wd - self.g * w;
        self.buf[self.idx] = w;
        self.idx += 1;
        if self.idx == self.buf.len() {
            self.idx = 0;
        }
        y
    }
}

const BASE: [usize; 8] = [1153, 1307, 1499, 1693, 1873, 2063, 2251, 2437];
const INSIGN: [f32; 8] = [1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0];

/// 8-line FDN reverb with Hadamard feedback, input diffusion, pre-delay and
/// per-line high-frequency damping. Mono in, stereo out (wet only).
pub struct Reverb {
    pre: Delay,
    pre_d: usize,
    diff: [Allpass; 4],
    lines: [Vec<f32>; 8],
    pos: [usize; 8],
    gain: [f32; 8],
    lp: [f32; 8],
    damp: f32,
    hp: [OnePole; 2],
}

impl Reverb {
    /// `size` scales the delay lengths (0.5 small room .. 1.6 hall), `rt60` in
    /// seconds, `damp_hz` the loop low-pass cutoff, `predelay` seconds.
    pub fn new(size: f32, rt60: f32, damp_hz: f32, predelay: f32) -> Self {
        let lens: [usize; 8] = core::array::from_fn(|i| ((BASE[i] as f32 * size) as usize).max(64));
        let gain: [f32; 8] = core::array::from_fn(|i| 10f32.powf(-3.0 * lens[i] as f32 / (SR * rt60.max(0.05))));
        let ds = size.clamp(0.4, 2.0);
        let pre_d = samples(predelay).max(1);
        Reverb {
            pre: Delay::new(pre_d + 1),
            pre_d,
            diff: [
                Allpass::new((142.0 * ds) as usize, 0.62),
                Allpass::new((107.0 * ds) as usize, 0.62),
                Allpass::new((379.0 * ds) as usize, 0.55),
                Allpass::new((277.0 * ds) as usize, 0.55),
            ],
            lines: core::array::from_fn(|i| vec![0.0; lens[i]]),
            pos: [0; 8],
            gain,
            lp: [0.0; 8],
            damp: onepole_coef(damp_hz),
            hp: [OnePole::new(120.0), OnePole::new(120.0)],
        }
    }

    /// Process `buf` block-wise. For every sample `f(index, &mut sample,
    /// wet_l, wet_r)` is called after the input sample has been consumed, so
    /// the callback may overwrite it (in-place mono mixing).
    ///
    /// Blocks are shorter than the shortest delay line, so all reads of a
    /// block precede its writes and the result equals per-sample processing,
    /// while the Hadamard mixing vectorises across the block.
    pub fn run(&mut self, buf: &mut [f32], mut f: impl FnMut(usize, &mut f32, f32, f32)) {
        const BLK: usize = 128;
        debug_assert!(self.lines.iter().all(|l| l.len() > BLK));
        let mut d = [0f32; BLK];
        let mut ys = [[0f32; BLK]; 8];
        let mut wl = [0f32; BLK];
        let mut wr = [0f32; BLK];
        const N: f32 = 0.353_553_4;
        for (bi, chunk) in buf.chunks_mut(BLK).enumerate() {
            let b = chunk.len();
            for t in 0..b {
                self.pre.write(chunk[t]);
                let mut x = self.pre.tap(self.pre_d);
                for ap in self.diff.iter_mut() {
                    x = ap.tick(x);
                }
                d[t] = x;
            }
            // gather the delayed samples (a block wraps at most once)
            for i in 0..8 {
                let line = &self.lines[i];
                let p = self.pos[i];
                let first = (line.len() - p).min(b);
                ys[i][..first].copy_from_slice(&line[p..p + first]);
                if first < b {
                    ys[i][first..b].copy_from_slice(&line[..b - first]);
                }
            }
            // damping: eight independent one-pole recurrences, interleaved
            let a = self.damp;
            let gain = self.gain;
            let mut z = self.lp;
            for t in 0..b {
                for i in 0..8 {
                    z[i] += a * (ys[i][t] - z[i]);
                    ys[i][t] = z[i] * gain[i];
                }
            }
            self.lp = z;
            for t in 0..b {
                wl[t] = ys[0][t] - ys[2][t] + ys[4][t] - ys[6][t];
                wr[t] = ys[1][t] - ys[3][t] + ys[5][t] - ys[7][t];
            }
            let mut h = 1;
            while h < 8 {
                let mut i = 0;
                while i < 8 {
                    for j in i..i + h {
                        let (lo, hi) = ys.split_at_mut(j + h);
                        let (ya, yb) = (&mut lo[j], &mut hi[0]);
                        for t in 0..b {
                            let x = ya[t];
                            let y = yb[t];
                            ya[t] = x + y;
                            yb[t] = x - y;
                        }
                    }
                    i += 2 * h;
                }
                h *= 2;
            }
            for i in 0..8 {
                let line = &mut self.lines[i];
                let len = line.len();
                let p = self.pos[i];
                let sgn = INSIGN[i] * 0.5;
                let y = &ys[i];
                let first = (len - p).min(b);
                for (t, v) in line[p..p + first].iter_mut().enumerate() {
                    *v = y[t] * N + d[t] * sgn;
                }
                for (t, v) in line[..b - first].iter_mut().enumerate() {
                    *v = y[first + t] * N + d[first + t] * sgn;
                }
                self.pos[i] = (p + b) % len;
            }
            for t in 0..b {
                // remove mud below ~120 Hz from the wet signal
                let l = self.hp[0].hp(wl[t]) * 0.6;
                let r = self.hp[1].hp(wr[t]) * 0.6;
                f(bi * BLK + t, &mut chunk[t], l, r);
            }
        }
    }
}

/// Apply reverb to a mono buffer in place, extending it by `tail` seconds.
pub fn reverb_mono(buf: &mut Vec<f32>, rev: &mut Reverb, wet: f32, tail: f32) {
    let n = buf.len();
    buf.resize(n + samples(tail), 0.0);
    rev.run(buf, |_, x, l, r| *x += wet * 0.5 * (l + r));
}

/// Stereo chorus: two modulated taps with quadrature LFOs.
pub struct Chorus {
    line: Delay,
    ph: Phasor,
    inc: f32,
    base: f32,
    depth: f32,
}

impl Chorus {
    /// `rate` Hz, `base` and `depth` in seconds.
    pub fn new(rate: f32, base: f32, depth: f32) -> Self {
        let max = samples(base + depth) + 4;
        Chorus { line: Delay::new(max), ph: Phasor::default(), inc: rate / SR, base: base * SR, depth: depth * SR }
    }
    /// Advance through `n` samples of silence (valid once the line is empty).
    pub fn skip(&mut self, n: usize) {
        self.ph.p = wrap01(self.ph.p + self.inc * n as f32);
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> (f32, f32) {
        self.line.write(x);
        let p = self.ph.tick(self.inc);
        let dl = self.base + self.depth * sin_t(p);
        let dr = self.base + self.depth * sin_t(p + 0.25);
        (self.line.tap_frac(dl.max(1.0)), self.line.tap_frac(dr.max(1.0)))
    }
}
