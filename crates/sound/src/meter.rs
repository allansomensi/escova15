//! Level meters used to master the effects: K-weighted momentary loudness
//! (ITU-R BS.1770 weighting, 400 ms windows) and true peak (inter-sample
//! peaks found by 4x band-limited interpolation).

use crate::dsp::*;

/// Momentary loudness window, seconds (BS.1770).
const WINDOW: f32 = 0.4;

/// Loudness of a silent buffer.
pub const SILENT_LUFS: f32 = -120.0;

/// Maximum K-weighted momentary loudness of a mono buffer, in LUFS (mono
/// channel weight 1; a sound shorter than the window counts as padded with
/// silence, so a short tick reads lower than a sustained tone of the same
/// level, as it sounds).
pub fn loudness(x: &[f32]) -> f32 {
    if x.is_empty() {
        return SILENT_LUFS;
    }
    // K-weighting: head shelf (+4 dB above ~1.7 kHz) and the RLB high-pass
    let mut shelf = Biquad::high_shelf(1681.97, 4.0);
    let mut hp = Biquad::highpass(38.13, 0.5003);
    let w = samples(WINDOW).max(1);
    let hop = (w / 8).max(1);
    // energy of each hop-sized block, then a running sum over a window
    let blocks: Vec<f64> = x
        .chunks(hop)
        .map(|c| {
            c.iter()
                .map(|&v| {
                    let y = hp.tick(shelf.tick(v)) as f64;
                    y * y
                })
                .sum()
        })
        .collect();
    let per = w / hop;
    let mut best = 0f64;
    let mut acc = 0f64;
    for (i, &e) in blocks.iter().enumerate() {
        acc += e;
        if i >= per {
            acc -= blocks[i - per];
        }
        best = best.max(acc);
    }
    let ms = best.max(0.0) / w as f64;
    if ms <= 1e-14 {
        return SILENT_LUFS;
    }
    (-0.691 + 10.0 * ms.log10()) as f32
}

/// Half-length (taps each side) of the interpolation kernel.
const TAPS: usize = 12;
/// Kernel length: the taps of one read point between samples `i` and `i + 1`.
const KLEN: usize = 2 * TAPS + 2;
/// Read points between two samples.
const FRACS: [f32; 3] = [0.25, 0.5, 0.75];

/// Windowed-sinc weights of the samples around each read point, the read
/// point being `frac` past sample `TAPS` of the kernel.
fn kernels() -> [[f32; KLEN]; 3] {
    let span = TAPS as f32 + 1.0;
    core::array::from_fn(|f| {
        core::array::from_fn(|j| {
            let d = TAPS as f32 + FRACS[f] - j as f32;
            let s = (PI * d).sin() / (PI * d);
            // Hann window over ±span
            s * (0.5 + 0.5 * (PI * d / span).cos())
        })
    })
}

/// Linear true peak of a mono buffer: the largest of the sample peak and the
/// values read at a quarter, a half and three quarters between samples, near
/// every sample within 4.4 dB of the peak (inter-sample overs only happen
/// around the loudest samples).
pub fn true_peak(x: &[f32]) -> f32 {
    let peak = x.iter().fold(0f32, |a, &v| a.max(v.abs()));
    if peak <= 0.0 || !peak.is_finite() {
        return peak;
    }
    let ks = kernels();
    let near = peak * 0.6;
    let mut tp = peak;
    for i in 0..x.len().saturating_sub(1) {
        if x[i].abs().max(x[i + 1].abs()) < near {
            continue;
        }
        // samples i - TAPS ..= i + TAPS + 1 (zero outside the buffer)
        let lo = i as isize - TAPS as isize;
        for k in &ks {
            let mut v = 0.0f32;
            for (j, &w) in k.iter().enumerate() {
                let idx = lo + j as isize;
                if idx >= 0 && (idx as usize) < x.len() {
                    v += x[idx as usize] * w;
                }
            }
            tp = tp.max(v.abs());
        }
    }
    tp
}

/// [`true_peak`] in dBTP.
pub fn true_peak_db(x: &[f32]) -> f32 {
    20.0 * true_peak(x).max(1e-9).log10()
}
