//! Measurement helpers used by the unit tests and the `render_all` example.
//! Not part of the stable API.

pub use crate::meter::{loudness, true_peak, true_peak_db};

/// Basic level / spectrum statistics of a buffer.
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub seconds: f32,
    pub peak: f32,
    pub peak_db: f32,
    pub rms_db: f32,
    pub crest_db: f32,
    pub dc: f32,
    /// Magnitude-weighted spectral centroid (Hz), energy-weighted over frames.
    pub centroid: f32,
    /// Max |x| within the first / last 5 ms.
    pub head5: f32,
    pub tail5: f32,
    /// |x| of the very first / last sample.
    pub first: f32,
    pub last: f32,
    pub nan: bool,
    /// Momentary loudness proxy: max RMS (dB) over 300 ms windows.
    pub loud_db: f32,
}

pub fn to_db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Mix interleaved channels down to mono.
pub fn mono(x: &[f32], channels: usize) -> Vec<f32> {
    if channels == 1 {
        return x.to_vec();
    }
    x.chunks_exact(channels).map(|f| f.iter().sum::<f32>() / channels as f32).collect()
}

pub fn stats(x: &[f32], channels: usize, sr: f32) -> Stats {
    let nan = x.iter().any(|v| !v.is_finite());
    let peak = x.iter().fold(0f32, |a, &v| a.max(v.abs()));
    let n = x.len().max(1);
    let rms = (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / n as f64).sqrt() as f32;
    let dc = (x.iter().map(|&v| v as f64).sum::<f64>() / n as f64) as f32;
    let frames = x.len() / channels;
    let w5 = ((0.005 * sr) as usize * channels).min(x.len());
    let head5 = x[..w5].iter().fold(0f32, |a, &v| a.max(v.abs()));
    let tail5 = x[x.len() - w5..].iter().fold(0f32, |a, &v| a.max(v.abs()));
    let m = mono(x, channels);
    Stats {
        seconds: frames as f32 / sr,
        peak,
        peak_db: to_db(peak),
        rms_db: to_db(rms),
        crest_db: to_db(peak) - to_db(rms),
        dc,
        centroid: centroid(&m, sr),
        head5,
        tail5,
        first: x.first().map(|v| v.abs()).unwrap_or(0.0),
        last: x.last().map(|v| v.abs()).unwrap_or(0.0),
        nan,
        loud_db: max_window_rms_db(&m, sr, 0.3),
    }
}

/// In-place radix-2 complex FFT. `re.len()` must be a power of two.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (ws, wc) = ang.sin_cos();
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in 0..len / 2 {
                let a = start + k;
                let b = a + len / 2;
                let tr = re[b] as f64 * cr - im[b] as f64 * ci;
                let ti = re[b] as f64 * ci + im[b] as f64 * cr;
                re[b] = (re[a] as f64 - tr) as f32;
                im[b] = (im[a] as f64 - ti) as f32;
                re[a] = (re[a] as f64 + tr) as f32;
                im[a] = (im[a] as f64 + ti) as f32;
                let ncr = cr * wc - ci * ws;
                ci = cr * ws + ci * wc;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

/// Magnitude spectrum of a Hann-windowed frame starting at `start`.
pub fn frame_mag(x: &[f32], start: usize, n: usize, out: &mut Vec<f32>) {
    let mut re = vec![0f32; n];
    let mut im = vec![0f32; n];
    for i in 0..n {
        let v = x.get(start + i).copied().unwrap_or(0.0);
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
        re[i] = v * w;
    }
    fft(&mut re, &mut im);
    out.clear();
    out.extend((0..n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()));
}

/// Energy-weighted spectral centroid (Hz).
pub fn centroid(x: &[f32], sr: f32) -> f32 {
    let n = 2048;
    let hop = if x.len() > 400_000 { x.len() / 200 } else { 512 };
    let mut mag = Vec::new();
    let (mut num, mut den) = (0f64, 0f64);
    let mut s = 0;
    while s < x.len() {
        frame_mag(x, s, n, &mut mag);
        let e: f64 = mag.iter().map(|&m| (m as f64) * (m as f64)).sum();
        let msum: f64 = mag.iter().map(|&m| m as f64).sum();
        if msum > 1e-9 {
            let c: f64 = mag.iter().enumerate().map(|(k, &m)| k as f64 * sr as f64 / n as f64 * m as f64).sum::<f64>() / msum;
            num += c * e;
            den += e;
        }
        s += hop;
    }
    if den > 0.0 { (num / den) as f32 } else { 0.0 }
}

/// Energy share (0..1) in octave-ish bands:
/// <150, 150-400, 400-1k, 1k-2.5k, 2.5k-6k, >6k Hz.
pub fn bands(x: &[f32], sr: f32) -> [f32; 6] {
    let edges = [150.0, 400.0, 1000.0, 2500.0, 6000.0];
    let n = 2048;
    let hop = if x.len() > 400_000 { x.len() / 200 } else { 1024 };
    let mut mag = Vec::new();
    let mut acc = [0f64; 6];
    let mut s = 0;
    while s < x.len() {
        frame_mag(x, s, n, &mut mag);
        for (k, &m) in mag.iter().enumerate() {
            let f = k as f32 * sr / n as f32;
            let b = edges.iter().position(|&e| f < e).unwrap_or(5);
            acc[b] += (m as f64) * (m as f64);
        }
        s += hop;
    }
    let tot: f64 = acc.iter().sum::<f64>().max(1e-12);
    core::array::from_fn(|i| (acc[i] / tot) as f32)
}

/// Share (0..1) of a mono buffer's energy above `f` Hz.
pub fn energy_above(x: &[f32], sr: f32, f: f32) -> f32 {
    let n = 2048;
    let mut mag = Vec::new();
    let (mut hi, mut tot) = (0f64, 0f64);
    let mut s = 0;
    while s < x.len() {
        frame_mag(x, s, n, &mut mag);
        for (k, &m) in mag.iter().enumerate() {
            let e = (m as f64) * (m as f64);
            tot += e;
            if k as f32 * sr / n as f32 >= f {
                hi += e;
            }
        }
        s += n / 2;
    }
    if tot > 0.0 { (hi / tot) as f32 } else { 0.0 }
}

/// Mixes mono `events` (start in seconds, samples, gain) into one buffer, as the
/// game's mixer would.
pub fn mix_events(events: &[(f32, &[f32], f32)], sr: f32) -> Vec<f32> {
    let len = events.iter().map(|(t, x, _)| (t * sr) as usize + x.len()).max().unwrap_or(0);
    let mut out = vec![0f32; len];
    for &(t, x, g) in events {
        let at = (t * sr) as usize;
        for (o, &v) in out[at..].iter_mut().zip(x) {
            *o += v * g;
        }
    }
    out
}

/// Seam continuity of a stereo loop: the largest second difference across
/// the loop point divided by the 99.9th percentile of second differences in
/// the body. Values around or below 1 mean the seam is unremarkable.
pub fn seam_ratio(stereo: &[f32]) -> f32 {
    let n = stereo.len() / 2;
    let mut worst = 0f32;
    let mut all: Vec<f32> = Vec::with_capacity(n * 2);
    for c in 0..2 {
        let at = |i: usize| stereo[2 * (i % n) + c];
        for i in 1..n - 1 {
            all.push((at(i + 1) - 2.0 * at(i) + at(i - 1)).abs());
        }
        for i in [n - 2, n - 1, n, n + 1] {
            let d = (at(i + 1) - 2.0 * at(i) + at(i + n - 1)).abs();
            worst = worst.max(d);
        }
    }
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p = all[(all.len() as f64 * 0.999) as usize].max(1e-9);
    worst / p
}

/// RMS (dB) of a window of a stereo buffer, in seconds.
pub fn window_rms_db(stereo: &[f32], sr: f32, from: f32, to: f32) -> f32 {
    let a = ((from * sr) as usize * 2).min(stereo.len());
    let b = ((to * sr) as usize * 2).min(stereo.len());
    let s = &stereo[a..b];
    let r = (s.iter().map(|&v| (v * v) as f64).sum::<f64>() / s.len().max(1) as f64).sqrt();
    to_db(r as f32)
}

/// Fundamental frequency estimate (normalised autocorrelation with parabolic
/// interpolation) of a mono frame, searching `fmin..fmax`. Returns 0 when no
/// clear periodicity is found.
pub fn pitch(x: &[f32], sr: f32, fmin: f32, fmax: f32) -> f32 {
    let lag_min = (sr / fmax) as usize;
    let lag_max = ((sr / fmin) as usize).min(x.len() / 2);
    if lag_max <= lag_min + 2 {
        return 0.0;
    }
    let w = x.len() - lag_max;
    let r = |lag: usize| -> f32 {
        let (mut num, mut e0, mut e1) = (0f64, 0f64, 0f64);
        for i in 0..w {
            let a = x[i] as f64;
            let b = x[i + lag] as f64;
            num += a * b;
            e0 += a * a;
            e1 += b * b;
        }
        (num / (e0 * e1).sqrt().max(1e-12)) as f32
    };
    let rs: Vec<f32> = (lag_min..=lag_max).map(r).collect();
    // first strong peak (avoids octave errors)
    let best = rs.iter().cloned().fold(0f32, f32::max);
    if best < 0.5 {
        return 0.0;
    }
    for k in 1..rs.len() - 1 {
        if rs[k] > 0.85 * best && rs[k] >= rs[k - 1] && rs[k] >= rs[k + 1] {
            let (a, b, c) = (rs[k - 1], rs[k], rs[k + 1]);
            let d = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
            return sr / ((lag_min + k) as f32 + d);
        }
    }
    0.0
}

/// Frequency to fractional MIDI note.
pub fn hz_to_midi(f: f32) -> f32 {
    69.0 + 12.0 * (f / 440.0).log2()
}

/// Maximum RMS (dB) over sliding windows of `win` seconds (hop win/4) of a
/// mono buffer. Buffers shorter than the window count as zero-padded.
pub fn max_window_rms_db(x: &[f32], sr: f32, win: f32) -> f32 {
    let w = ((win * sr) as usize).max(1);
    let hop = (w / 4).max(1);
    let mut best = 0f64;
    let mut s = 0;
    loop {
        let e = (s + w).min(x.len());
        let sum: f64 = x[s.min(x.len())..e].iter().map(|&v| (v as f64) * (v as f64)).sum();
        best = best.max(sum / w as f64);
        if e >= x.len() {
            break;
        }
        s += hop;
    }
    to_db(best.sqrt() as f32)
}
