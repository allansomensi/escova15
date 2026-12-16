//! Render every sound effect and music loop to WAV and print measurements.
//!
//! ```text
//! cargo run -p escova-sound --release --example render_all -- [OUT_DIR] [--png] [--stems] [--only NAME] [--reps N]
//! ```
//!
//! Per sound: duration, peak, RMS, crest factor, DC offset, spectral
//! centroid, coarse band energies, max level in the first / last 5 ms and
//! render time (minimum over `--reps N` runs). `--png` also writes log-frequency spectrograms; `--stems`
//! prints per-instrument levels of the music mixes.

use escova_sound::analysis::*;
use escova_sound::*;
use std::time::Instant;

const SR: f32 = SAMPLE_RATE as f32;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let png = args.iter().any(|a| a == "--png");
    let stems = args.iter().any(|a| a == "--stems");
    let only = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)).cloned();
    let reps: usize = args.iter().position(|a| a == "--reps").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    let reps_s = reps.to_string();
    let dir = args
        .iter()
        .find(|a| !a.starts_with("--") && Some(*a) != only.as_ref() && **a != reps_s)
        .cloned()
        .unwrap_or_else(|| "/tmp/claude-0/s/958015415832/scratchpad/sound-out".into());
    std::fs::create_dir_all(&dir).unwrap();
    let want = |name: &str| only.as_ref().map(|o| name.eq_ignore_ascii_case(o)).unwrap_or(true);

    println!(
        "{:<16} {:>6} {:>6} {:>6} {:>6} {:>6} {:>5} {:>8} {:>6}  {:<29} {:>6} {:>6} {:>7}",
        "sound", "secs", "peak", "dBTP", "LUFS", "loud", "crest", "dc", "cent", "bands <150|400|1k|2.5k|6k|>", "head5", "tail5", "ms"
    );
    let mut total_ms = 0.0;
    let mut worst_ms: f32 = 0.0;
    let mut frames_total = 0usize;
    let mut takes_total = 0usize;
    for &s in Sfx::ALL {
        let name = format!("{s:?}");
        if !want(&name) {
            continue;
        }
        let mut ms = f32::MAX;
        let mut all = Vec::new();
        for _ in 0..reps {
            let t = Instant::now();
            all = render_sfx_takes(s);
            ms = ms.min(t.elapsed().as_secs_f32() * 1000.0);
        }
        total_ms += ms;
        worst_ms = worst_ms.max(ms);
        frames_total += all.iter().map(|t| t.len()).sum::<usize>();
        takes_total += all.len();
        let x = all[0].clone();
        let st = stats(&x, 1, SR);
        let b = bands(&x, SR);
        println!(
            "{:<16} {:>6.3} {:>6.2} {:>6.2} {:>6.1} {:>6.1} {:>5.1} {:>8.5} {:>6.0}  {:<29} {:>6.3} {:>6.4} {:>7.2}{}",
            name,
            st.seconds,
            st.peak_db,
            true_peak_db(&x),
            loudness(&x),
            st.loud_db,
            st.crest_db,
            st.dc,
            st.centroid,
            b.iter().map(|v| format!("{:>2.0}", v * 100.0)).collect::<Vec<_>>().join(" "),
            st.head5,
            st.tail5,
            ms,
            if st.nan { "  NaN!" } else { "" }
        );
        std::fs::write(format!("{dir}/{name}.wav"), wav_mono(&x)).unwrap();
        let plr: Vec<String> = (0..all.len())
            .map(|k| {
                let (l, tp) = escova_sound::debug::sfx_raw_levels(s, k);
                format!("{:.1}", tp - l)
            })
            .collect();
        println!("    raw peak-to-loudness per take: {}", plr.join(" "));
        if all.len() > 1 {
            let l: Vec<f32> = all.iter().map(|t| loudness(t)).collect();
            let tp = all.iter().map(|t| true_peak_db(t)).fold(f32::MIN, f32::max);
            let spread = l.iter().cloned().fold(f32::MIN, f32::max) - l.iter().cloned().fold(f32::MAX, f32::min);
            let cents: Vec<String> = all.iter().map(|t| format!("{:.0}", centroid(t, SR))).collect();
            let secs: Vec<String> = all.iter().map(|t| format!("{:.2}", t.len() as f32 / SR)).collect();
            println!("    {} takes: loudness spread {spread:.2} LU, max {tp:.2} dBTP, centroids {}, secs {}", all.len(), cents.join(" "), secs.join(" "));
            for (k, t) in all.iter().enumerate().skip(1) {
                std::fs::write(format!("{dir}/{name}_{k}.wav"), wav_mono(t)).unwrap();
            }
        }
        if png {
            let w = ((st.seconds * 400.0) as usize).clamp(80, 1200);
            spectrogram_png(&x, &format!("{dir}/{name}.png"), w, 240, 1024);
        }
    }
    println!("sfx total {:.1} ms, worst {:.2} ms", total_ms, worst_ms);
    println!(
        "sfx: {} takes, {:.1} s of audio, {:.1} MB in the mixer (stereo f32)",
        takes_total,
        frames_total as f32 / SR,
        frames_total as f32 * 8.0 / 1e6
    );

    for &m in Music::ALL {
        let name = format!("Music{m:?}");
        if !want(&name) {
            continue;
        }
        let mut ms = f32::MAX;
        let mut x = Vec::new();
        for _ in 0..reps {
            let t = Instant::now();
            x = render_music(m);
            ms = ms.min(t.elapsed().as_secs_f32() * 1000.0);
        }
        let st = stats(&x, 2, SR);
        let mo = mono(&x, 2);
        let b = bands(&mo, SR);
        let seam = seam_ratio(&x);
        let l: Vec<f32> = x.iter().step_by(2).copied().collect();
        let r: Vec<f32> = x.iter().skip(1).step_by(2).copied().collect();
        let corr = {
            let (mut lr, mut ll, mut rr) = (0f64, 0f64, 0f64);
            for (a, b) in l.iter().zip(r.iter()) {
                lr += (*a as f64) * (*b as f64);
                ll += (*a as f64) * (*a as f64);
                rr += (*b as f64) * (*b as f64);
            }
            lr / (ll * rr).sqrt().max(1e-12)
        };
        println!(
            "{:<16} {:>6.2} {:>6.2} {:>6.1} {:>6.1} {:>5.1} {:>8.5} {:>6.0}  {:<29} {:>6.3} {:>6.4} {:>7.1}",
            name,
            st.seconds,
            st.peak_db,
            st.rms_db,
            st.loud_db,
            st.crest_db,
            st.dc,
            st.centroid,
            b.iter().map(|v| format!("{:>2.0}", v * 100.0)).collect::<Vec<_>>().join(" "),
            st.head5,
            st.tail5,
            ms
        );
        println!("    loop seam ratio {:.2} (<1 = seamless), L/R correlation {:.2}", seam, corr);
        let secs = st.seconds;
        let mut line = String::from("    RMS per 4 s:");
        let mut t0 = 0.0;
        while t0 < secs {
            line += &format!(" {:.0}", window_rms_db(&x, SR, t0, (t0 + 4.0).min(secs)));
            t0 += 4.0;
        }
        println!("{line}");
        println!(
            "    edge RMS: last 0.5 s {:.1} dB, first 0.5 s {:.1} dB",
            window_rms_db(&x, SR, secs - 0.5, secs),
            window_rms_db(&x, SR, 0.0, 0.5)
        );
        std::fs::write(format!("{dir}/{name}.wav"), wav_stereo(&x)).unwrap();
        // two loops back to back to audition the seam
        let mut twice = x.clone();
        twice.extend_from_slice(&x);
        std::fs::write(format!("{dir}/{name}_x2.wav"), wav_stereo(&twice)).unwrap();
        if png {
            spectrogram_png(&mo, &format!("{dir}/{name}.png"), 1600, 420, 4096);
            // zoom on the first 16 s for note detail
            let z = &mo[..(16.0 * SR) as usize];
            spectrogram_png(z, &format!("{dir}/{name}_zoom.png"), 1600, 420, 4096);
        }
        if stems {
            for &(sname, id) in escova_sound::debug::stems(m) {
                let ts = Instant::now();
                let y = escova_sound::debug::render_music_mask(m, 1 << id);
                let solo_ms = ts.elapsed().as_secs_f32() * 1000.0;
                // stems are individually normalised by the master; report the
                // un-normalised contribution by rendering the full mix minus it
                let without = escova_sound::debug::render_music_mask(m, !(1 << id));
                let diff: f64 = x.iter().zip(without.iter()).map(|(a, b)| ((a - b) as f64).powi(2)).sum::<f64>() / x.len() as f64;
                let sst = stats(&y, 2, SR);
                println!(
                    "    stem {:<14} contribution {:>6.1} dB   solo centroid {:>5.0} Hz  solo crest {:>4.1}  solo render {:>6.1} ms",
                    sname,
                    to_db(diff.sqrt() as f32),
                    sst.centroid,
                    sst.crest_db,
                    solo_ms
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Spectrogram PNG (log frequency 40 Hz .. 16 kHz, dB colour map)

fn spectrogram_png(x: &[f32], path: &str, w: usize, h: usize, nfft: usize) {
    let hop = (x.len() as f32 / w as f32).max(1.0);
    let mut cols: Vec<Vec<f32>> = Vec::with_capacity(w);
    let mut mag = Vec::new();
    let (fmin, fmax) = (40.0f32, 16000.0f32);
    let mut gmax = 1e-9f32;
    for c in 0..w {
        let start = (c as f32 * hop) as usize;
        let s = start.saturating_sub(nfft / 2);
        frame_mag(x, s, nfft, &mut mag);
        let mut col = vec![0f32; h];
        for (y, v) in col.iter_mut().enumerate() {
            let f0 = fmin * (fmax / fmin).powf(y as f32 / h as f32);
            let f1 = fmin * (fmax / fmin).powf((y + 1) as f32 / h as f32);
            let k0 = (f0 * nfft as f32 / SR) as usize;
            let k1 = ((f1 * nfft as f32 / SR) as usize).max(k0 + 1).min(mag.len());
            let m = mag[k0.min(mag.len() - 1)..k1].iter().fold(0f32, |a, &b| a.max(b));
            *v = m;
            gmax = gmax.max(m);
        }
        cols.push(col);
    }
    let mut rgb = vec![0u8; w * h * 3];
    for (c, col) in cols.iter().enumerate() {
        for (y, &m) in col.iter().enumerate() {
            let db = 20.0 * (m / gmax).max(1e-6).log10();
            let u = ((db + 80.0) / 80.0).clamp(0.0, 1.0);
            let (r, g, b) = colormap(u);
            let row = h - 1 - y;
            let i = (row * w + c) * 3;
            rgb[i] = r;
            rgb[i + 1] = g;
            rgb[i + 2] = b;
        }
    }
    // octave guide lines at C notes (C2..C8)
    for oct in 2..=8 {
        let f = 16.3516 * 2f32.powi(oct);
        if f < fmin || f > fmax {
            continue;
        }
        let y = ((f / fmin).ln() / (fmax / fmin).ln() * h as f32) as usize;
        let row = h - 1 - y.min(h - 1);
        for c in (0..w).step_by(4) {
            let i = (row * w + c) * 3;
            rgb[i] = 90;
            rgb[i + 1] = 90;
            rgb[i + 2] = 90;
        }
    }
    std::fs::write(path, png_rgb(w, h, &rgb)).unwrap();
}

fn colormap(u: f32) -> (u8, u8, u8) {
    // black -> purple -> orange -> yellow -> white
    let stops = [(0.0, (0.0, 0.0, 0.0)), (0.35, (70.0, 10.0, 110.0)), (0.6, (200.0, 50.0, 60.0)), (0.82, (250.0, 170.0, 30.0)), (1.0, (255.0, 255.0, 220.0))];
    for k in 0..stops.len() - 1 {
        let (a, ca) = stops[k];
        let (b, cb) = stops[k + 1];
        if u <= b {
            let t = (u - a) / (b - a);
            return ((ca.0 + (cb.0 - ca.0) * t) as u8, (ca.1 + (cb.1 - ca.1) * t) as u8, (ca.2 + (cb.2 - ca.2) * t) as u8);
        }
    }
    (255, 255, 220)
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn png_rgb(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]);
    }
    // zlib, stored blocks
    let mut z = vec![0x78, 0x01];
    for (i, chunk) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        let len = chunk.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(chunk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |ty: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = ty.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
