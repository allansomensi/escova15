//! Síntese de efeitos sonoros e da trilha musical (sem arquivos externos).
//!
//! Tudo é gerado em 44,1 kHz: ruído filtrado para os sons de carta, cordas
//! dedilhadas (Karplus-Strong com atraso fracionário, afinado) para o violão,
//! sinos/marimba para avisos e um reverb de Schroeder para dar ambiente.

use std::f32::consts::PI;

use crate::card::Rng;

pub const SR: f32 = 44100.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Deal,
    Place,
    Flip,
    Slide,
    Capture,
    Escova,
    Click,
    Hover,
    Tick,
    Coin,
    Win,
    Lose,
    Error,
    Achievement,
    Message,
    Shuffle,
    Pop,
    Select,
    Turn,
    Pick,
}

impl Sfx {
    pub const ALL: [Sfx; 20] = [
        Sfx::Deal,
        Sfx::Place,
        Sfx::Flip,
        Sfx::Slide,
        Sfx::Capture,
        Sfx::Escova,
        Sfx::Click,
        Sfx::Hover,
        Sfx::Tick,
        Sfx::Coin,
        Sfx::Win,
        Sfx::Lose,
        Sfx::Error,
        Sfx::Achievement,
        Sfx::Message,
        Sfx::Shuffle,
        Sfx::Pop,
        Sfx::Select,
        Sfx::Turn,
        Sfx::Pick,
    ];
}

/// WAV PCM 16 bits. `right` = None gera mono.
pub fn wav(left: &[f32], right: Option<&[f32]>) -> Vec<u8> {
    let ch = if right.is_some() { 2u16 } else { 1 };
    let data_len = left.len() * 2 * ch as usize;
    let mut v = Vec::with_capacity(44 + data_len);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&ch.to_le_bytes());
    v.extend_from_slice(&(SR as u32).to_le_bytes());
    v.extend_from_slice(&((SR as u32) * 2 * ch as u32).to_le_bytes());
    v.extend_from_slice(&(2 * ch).to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data_len as u32).to_le_bytes());
    let q = |s: f32| ((s.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes();
    for i in 0..left.len() {
        v.extend_from_slice(&q(left[i]));
        if let Some(r) = right {
            v.extend_from_slice(&q(r[i]));
        }
    }
    v
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR) as usize]
}

pub fn note(n: i32) -> f32 {
    440.0 * 2f32.powf((n - 69) as f32 / 12.0)
}

fn rnd(rng: &mut Rng) -> f32 {
    rng.below(20_001) as f32 / 10_000.0 - 1.0
}

/// Soma de parciais senoidais com decaimento exponencial.
fn tone(b: &mut [f32], start: f32, freq: f32, dur: f32, amp: f32, decay: f32, partials: &[(f32, f32)]) {
    let s0 = (start * SR) as usize;
    let n = (dur * SR) as usize;
    for i in 0..n {
        let idx = s0 + i;
        if idx >= b.len() {
            break;
        }
        let t = i as f32 / SR;
        let env = (-t * decay).exp() * (t * 600.0).min(1.0) * ((dur - t) * 200.0).clamp(0.0, 1.0);
        let mut v = 0.0;
        for (k, a) in partials {
            // parciais agudas decaem mais rápido
            v += a * (2.0 * PI * freq * k * t).sin() * (-t * decay * (k - 1.0) * 0.6).exp();
        }
        b[idx] += v * env * amp;
    }
}

fn marimba(b: &mut [f32], start: f32, freq: f32, amp: f32, decay: f32) {
    tone(b, start, freq, 0.9, amp, decay, &[(1.0, 1.0), (4.0, 0.28), (10.0, 0.08)]);
}

fn bell(b: &mut [f32], start: f32, freq: f32, amp: f32, decay: f32, dur: f32) {
    tone(b, start, freq, dur, amp, decay, &[(1.0, 1.0), (2.76, 0.42), (5.4, 0.2), (8.93, 0.08)]);
}

/// Ruído passa-banda com varredura de `f0` a `f1`: dois biquads em cascata
/// (passa-banda RBJ), para o som ficar "de papel" e não um chiado.
#[allow(clippy::too_many_arguments)]
fn noise_bp(b: &mut [f32], start: f32, dur: f32, amp: f32, f0: f32, f1: f32, q: f32, attack: f32, decay: f32, rng: &mut Rng) {
    let s0 = (start * SR) as usize;
    let n = (dur * SR) as usize;
    // estados: [x1, x2, y1, y2] de cada estágio
    let mut st = [[0.0f32; 4]; 2];
    for i in 0..n {
        let idx = s0 + i;
        if idx >= b.len() {
            break;
        }
        let t = i as f32 / SR;
        let u = i as f32 / n.max(1) as f32;
        let fc = (f0 * (f1 / f0).powf(u)).clamp(60.0, 12000.0);
        let w0 = 2.0 * PI * fc / SR;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let (b0, b2, a1, a2) = (alpha / a0, -alpha / a0, -2.0 * w0.cos() / a0, (1.0 - alpha) / a0);
        let mut x = rnd(rng);
        for s in st.iter_mut() {
            let y = b0 * x + b2 * s[1] - a1 * s[2] - a2 * s[3];
            s[1] = s[0];
            s[0] = x;
            s[3] = s[2];
            s[2] = y;
            x = y;
        }
        let env = (t / attack).min(1.0) * (-t * decay).exp() * ((dur - t) / 0.006).clamp(0.0, 1.0);
        b[idx] += x * env * amp;
    }
}

/// Corda dedilhada (Karplus-Strong) com atraso fracionário para afinar.
/// `bright` ∈ [0,1] controla o ataque; `sustain` perto de 1 = nota longa.
fn pluck_mono(freq: f32, dur: f32, bright: f32, sustain: f32, rng: &mut Rng) -> Vec<f32> {
    let total = SR / freq - 0.5;
    let n = total.floor().max(2.0) as usize;
    let frac = total - n as f32;
    let size = n + 2;
    let mut line = vec![0.0f32; size];
    // excitação: ruído suavizado, sem componente contínua
    let a = 0.12 + 0.8 * bright.clamp(0.0, 1.0);
    let mut y = 0.0f32;
    let mut ex: Vec<f32> = (0..n)
        .map(|_| {
            y += a * (rnd(rng) - y);
            y
        })
        .collect();
    let mean = ex.iter().sum::<f32>() / n as f32;
    let pick = (n / 5).max(1);
    let src = ex.clone();
    for i in 0..n {
        // "posição do dedo": filtro pente que dá o timbre de náilon
        ex[i] = (src[i] - mean) - 0.55 * (src[(i + pick) % n] - mean);
    }
    line[..n].copy_from_slice(&ex);
    let mut w = n % size;
    let len = (dur * SR) as usize;
    let mut out = Vec::with_capacity(len);
    let mut prev = 0.0f32;
    let rel = (0.04 * SR) as usize;
    for i in 0..len {
        let i0 = (w + size - n) % size;
        let i1 = (w + size - n - 1) % size;
        let d = line[i0] * (1.0 - frac) + line[i1] * frac;
        line[w] = sustain * 0.5 * (d + prev);
        prev = d;
        w = (w + 1) % size;
        let env = (i as f32 / (0.002 * SR)).min(1.0) * ((len - i) as f32 / rel as f32).min(1.0);
        out.push(d * env);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn pluck(b: &mut [f32], start: f32, freq: f32, dur: f32, amp: f32, bright: f32, sustain: f32, rng: &mut Rng) {
    let p = pluck_mono(freq, dur, bright, sustain, rng);
    let s0 = (start * SR) as usize;
    for (i, x) in p.iter().enumerate() {
        if s0 + i < b.len() {
            b[s0 + i] += x * amp;
        }
    }
}

/// Reverb de Schroeder (4 pentes + 2 passa-tudo). `circular` faz a cauda
/// dar a volta no fim do buffer (para trilhas em loop).
fn reverb(ch: &mut [f32], wet: f32, offset: usize, circular: bool) {
    let n = ch.len();
    if n == 0 {
        return;
    }
    let dry = ch.to_vec();
    let mut wetb = vec![0.0f32; n];
    for (ms, fb) in [(29.7f32, 0.80f32), (37.1, 0.78), (41.1, 0.76), (43.7, 0.74)] {
        let d = (ms * SR / 1000.0) as usize + offset;
        let mut line = vec![0.0f32; d];
        let mut idx = 0;
        let mut lp = 0.0f32;
        let passes = if circular { 2 } else { 1 };
        for pass in 0..passes {
            for i in 0..n {
                let o = line[idx];
                lp += 0.35 * (o - lp);
                line[idx] = dry[i] + lp * fb;
                idx = (idx + 1) % d;
                if pass == passes - 1 {
                    wetb[i] += o * 0.25;
                }
            }
        }
    }
    for (ms, g) in [(5.0f32, 0.7f32), (1.7, 0.7)] {
        let d = (ms * SR / 1000.0) as usize + offset / 4;
        let mut line = vec![0.0f32; d.max(1)];
        let mut idx = 0;
        for x in wetb.iter_mut() {
            let o = line[idx];
            let y = -g * *x + o;
            line[idx] = *x + g * y;
            idx = (idx + 1) % line.len();
            *x = y;
        }
    }
    for i in 0..n {
        ch[i] = dry[i] + wet * wetb[i];
    }
}

fn normalize(b: &mut [f32], peak: f32) {
    let m = b.iter().fold(0.0f32, |a, x| a.max(x.abs())).max(1e-6);
    for x in b.iter_mut() {
        *x *= peak / m;
    }
}

/// Efeito sonoro (mono).
pub fn sfx(s: Sfx) -> Vec<f32> {
    let mut rng = Rng::new(s as u64 * 977 + 3);
    let r = &mut rng;
    let mut b;
    let peak: f32;
    match s {
        Sfx::Deal => {
            b = buf(0.14);
            noise_bp(&mut b, 0.0, 0.12, 1.0, 1500.0, 3400.0, 1.6, 0.012, 26.0, r);
            noise_bp(&mut b, 0.085, 0.04, 0.7, 700.0, 500.0, 1.2, 0.003, 70.0, r);
            peak = 0.55;
        }
        Sfx::Flip => {
            b = buf(0.09);
            noise_bp(&mut b, 0.0, 0.08, 1.0, 2800.0, 1400.0, 1.5, 0.004, 48.0, r);
            peak = 0.5;
        }
        Sfx::Place => {
            b = buf(0.2);
            tone(&mut b, 0.0, 105.0, 0.16, 0.9, 38.0, &[(1.0, 1.0), (2.0, 0.25)]);
            noise_bp(&mut b, 0.0, 0.05, 0.9, 1300.0, 900.0, 1.2, 0.002, 85.0, r);
            peak = 0.7;
        }
        Sfx::Slide => {
            b = buf(0.3);
            noise_bp(&mut b, 0.0, 0.28, 1.0, 900.0, 2600.0, 1.5, 0.11, 9.0, r);
            peak = 0.4;
        }
        Sfx::Pick => {
            b = buf(0.06);
            noise_bp(&mut b, 0.0, 0.035, 1.0, 2600.0, 2000.0, 1.6, 0.002, 90.0, r);
            tone(&mut b, 0.0, 620.0, 0.04, 0.35, 80.0, &[(1.0, 1.0)]);
            peak = 0.4;
        }
        Sfx::Select => {
            b = buf(0.25);
            marimba(&mut b, 0.0, note(81), 0.8, 22.0);
            noise_bp(&mut b, 0.0, 0.02, 0.5, 2600.0, 2200.0, 1.4, 0.002, 120.0, r);
            peak = 0.4;
        }
        Sfx::Capture => {
            b = buf(0.9);
            noise_bp(&mut b, 0.0, 0.16, 0.6, 1000.0, 2600.0, 1.5, 0.05, 16.0, r);
            marimba(&mut b, 0.05, note(76), 0.6, 9.0);
            marimba(&mut b, 0.16, note(81), 0.7, 8.0);
            reverb(&mut b, 0.25, 0, false);
            peak = 0.6;
        }
        Sfx::Escova => {
            b = buf(2.6);
            // a vassoura passando
            noise_bp(&mut b, 0.0, 0.42, 1.0, 600.0, 3800.0, 1.3, 0.2, 5.0, r);
            noise_bp(&mut b, 0.05, 0.36, 0.45, 2000.0, 5200.0, 2.0, 0.18, 6.0, r);
            for (i, n) in [72, 76, 79, 84, 88].iter().enumerate() {
                let t = 0.3 + i as f32 * 0.085;
                bell(&mut b, t, note(*n), 0.42, 3.2, 1.8);
                marimba(&mut b, t, note(*n - 12), 0.3, 7.0);
            }
            for i in 0..16 {
                let n = [96, 100, 103, 108][r.below(4)];
                bell(&mut b, 0.75 + i as f32 * 0.055, note(n), 0.07, 9.0, 0.5);
            }
            reverb(&mut b, 0.35, 0, false);
            peak = 0.8;
        }
        Sfx::Click => {
            b = buf(0.08);
            tone(&mut b, 0.0, 1150.0, 0.06, 0.8, 75.0, &[(1.0, 1.0), (2.4, 0.3)]);
            noise_bp(&mut b, 0.0, 0.012, 0.6, 2400.0, 2000.0, 1.4, 0.001, 200.0, r);
            peak = 0.38;
        }
        Sfx::Hover => {
            b = buf(0.035);
            tone(&mut b, 0.0, 1900.0, 0.03, 1.0, 150.0, &[(1.0, 1.0)]);
            peak = 0.09;
        }
        Sfx::Tick => {
            b = buf(0.1);
            tone(&mut b, 0.0, 1040.0, 0.08, 1.0, 55.0, &[(1.0, 1.0), (2.4, 0.45), (5.1, 0.12)]);
            noise_bp(&mut b, 0.0, 0.01, 0.6, 3000.0, 2400.0, 1.4, 0.001, 300.0, r);
            peak = 0.5;
        }
        Sfx::Coin => {
            b = buf(0.7);
            bell(&mut b, 0.0, note(95), 0.6, 16.0, 0.2);
            bell(&mut b, 0.075, note(100), 0.7, 7.0, 0.6);
            peak = 0.45;
        }
        Sfx::Win => {
            b = buf(3.4);
            // rasgueado em Dó maior e melodia de sinos
            for (i, n) in [48, 55, 60, 64, 67, 72].iter().enumerate() {
                pluck(&mut b, i as f32 * 0.022, note(*n), 2.0, 0.5, 0.75, 0.9965, r);
            }
            for (t, n) in [(0.22, 79), (0.4, 84), (0.58, 88), (0.76, 91), (1.12, 88), (1.3, 91), (1.48, 96)] {
                bell(&mut b, t, note(n), 0.3, 4.0, 1.4);
                marimba(&mut b, t, note(n - 12), 0.28, 7.0);
            }
            for (i, n) in [48, 52, 55, 60, 64, 67, 72, 76].iter().enumerate() {
                pluck(&mut b, 1.48 + i as f32 * 0.018, note(*n), 1.8, 0.42, 0.8, 0.997, r);
            }
            reverb(&mut b, 0.35, 0, false);
            peak = 0.85;
        }
        Sfx::Lose => {
            b = buf(2.6);
            for (i, n) in [69, 67, 64, 62].iter().enumerate() {
                pluck(&mut b, i as f32 * 0.26, note(*n), 1.2, 0.6, 0.55, 0.996, r);
            }
            for (i, n) in [45, 52, 57, 60, 64].iter().enumerate() {
                pluck(&mut b, 1.08 + i as f32 * 0.03, note(*n), 1.5, 0.5, 0.45, 0.997, r);
            }
            reverb(&mut b, 0.35, 0, false);
            peak = 0.75;
        }
        Sfx::Error => {
            b = buf(0.3);
            tone(&mut b, 0.0, 196.0, 0.11, 1.0, 22.0, &[(1.0, 1.0), (2.0, 0.35), (3.0, 0.15)]);
            tone(&mut b, 0.12, 165.0, 0.16, 1.0, 18.0, &[(1.0, 1.0), (2.0, 0.35), (3.0, 0.15)]);
            peak = 0.5;
        }
        Sfx::Achievement => {
            b = buf(2.4);
            for (i, n) in [79, 83, 86, 91].iter().enumerate() {
                bell(&mut b, i as f32 * 0.11, note(*n), 0.4, 3.5, 1.6);
                marimba(&mut b, i as f32 * 0.11, note(*n - 12), 0.3, 7.0);
            }
            for i in 0..12 {
                let n = [98, 103, 107][r.below(3)];
                bell(&mut b, 0.5 + i as f32 * 0.06, note(n), 0.07, 10.0, 0.45);
            }
            reverb(&mut b, 0.35, 0, false);
            peak = 0.75;
        }
        Sfx::Message => {
            b = buf(0.6);
            marimba(&mut b, 0.0, note(79), 0.7, 12.0);
            marimba(&mut b, 0.09, note(84), 0.8, 10.0);
            peak = 0.45;
        }
        Sfx::Pop => {
            b = buf(0.14);
            let n = (0.12 * SR) as usize;
            let mut ph = 0.0f32;
            for (i, x) in b.iter_mut().enumerate().take(n) {
                let t = i as f32 / SR;
                let f = 380.0 + 700.0 * (t / 0.12);
                ph += 2.0 * PI * f / SR;
                *x += ph.sin() * (-t * 28.0).exp() * (t * 500.0).min(1.0);
            }
            peak = 0.5;
        }
        Sfx::Shuffle => {
            b = buf(1.0);
            // cartas caindo uma sobre a outra (cada vez mais rápido) e a ajeitada final
            let mut t = 0.0f32;
            let mut gap = 0.034f32;
            for i in 0..26 {
                let a = 0.5 + 0.5 * rnd(r).abs();
                noise_bp(&mut b, t, 0.018, a, 1700.0 + 40.0 * i as f32, 2400.0, 1.8, 0.001, 150.0, r);
                t += gap;
                gap = (gap * 0.95).max(0.014);
            }
            noise_bp(&mut b, t + 0.03, 0.26, 0.8, 1000.0, 2600.0, 1.5, 0.1, 10.0, r);
            peak = 0.5;
        }
        Sfx::Turn => {
            b = buf(1.2);
            bell(&mut b, 0.0, note(81), 0.5, 4.5, 1.1);
            bell(&mut b, 0.1, note(88), 0.4, 5.0, 1.0);
            reverb(&mut b, 0.25, 0, false);
            peak = 0.4;
        }
    }
    normalize(&mut b, peak);
    b
}

fn mix_pan(l: &mut [f32], r: &mut [f32], src: &[f32], start: f32, amp: f32, pan: f32) {
    let n = l.len();
    let s0 = (start.max(0.0) * SR) as usize;
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    let (gl, gr) = (a.cos() * amp, a.sin() * amp);
    for (i, x) in src.iter().enumerate() {
        let idx = (s0 + i) % n; // dá a volta: o loop fica sem emenda
        l[idx] += x * gl;
        r[idx] += x * gr;
    }
}

/// Acordes da trilha: (baixo, quinta do baixo, vozes).
struct Chord {
    bass: i32,
    fifth: i32,
    notes: [i32; 3],
}

const AM7: Chord = Chord { bass: 45, fifth: 52, notes: [55, 60, 64] };
const DM7: Chord = Chord { bass: 50, fifth: 45, notes: [57, 60, 65] };
const G7: Chord = Chord { bass: 43, fifth: 50, notes: [53, 59, 62] };
const CMAJ7: Chord = Chord { bass: 48, fifth: 43, notes: [55, 59, 64] };
const FMAJ7: Chord = Chord { bass: 41, fifth: 48, notes: [57, 60, 64] };
const BM7B5: Chord = Chord { bass: 47, fifth: 41, notes: [57, 62, 65] };
const E7: Chord = Chord { bass: 40, fifth: 47, notes: [56, 62, 65] };
const A7: Chord = Chord { bass: 45, fifth: 52, notes: [55, 61, 64] };
const AM6: Chord = Chord { bass: 45, fifth: 52, notes: [54, 60, 64] };

/// Trilha: bossa em Lá menor para violão, 32 compassos em loop (estéreo).
pub fn music() -> (Vec<f32>, Vec<f32>) {
    let bpm = 92.0;
    let beat = 60.0 / bpm;
    let a_sec: [&Chord; 8] = [&AM7, &DM7, &G7, &CMAJ7, &FMAJ7, &BM7B5, &E7, &AM7];
    let b_sec: [&Chord; 8] = [&DM7, &G7, &CMAJ7, &A7, &DM7, &BM7B5, &E7, &AM6];
    let chords: Vec<&Chord> = a_sec.iter().chain(a_sec.iter()).chain(b_sec.iter()).chain(a_sec.iter()).copied().collect();
    let bars = chords.len();
    let n = (bars as f32 * 4.0 * beat * SR) as usize;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut rng = Rng::new(4242);

    // melodia: (compasso, tempo, nota, duração em tempos)
    let mel_a: &[(usize, f32, i32, f32)] = &[
        (0, 0.0, 76, 1.5), (0, 1.5, 72, 0.5), (0, 2.0, 74, 1.0), (0, 3.0, 76, 1.0),
        (1, 0.0, 77, 2.0), (1, 2.0, 74, 1.0), (1, 3.0, 72, 1.0),
        (2, 0.0, 71, 1.5), (2, 1.5, 74, 0.5), (2, 2.0, 77, 1.5), (2, 3.5, 74, 0.5),
        (3, 0.0, 76, 3.0), (3, 3.0, 72, 1.0),
        (4, 0.0, 69, 1.5), (4, 1.5, 72, 0.5), (4, 2.0, 76, 2.0),
        (5, 0.0, 74, 2.0), (5, 2.0, 71, 1.0), (5, 3.0, 69, 1.0),
        (6, 0.0, 68, 1.5), (6, 1.5, 71, 0.5), (6, 2.0, 74, 1.0), (6, 3.0, 76, 1.0),
        (7, 0.0, 72, 3.0),
    ];
    let mel_a2: &[(usize, f32, i32, f32)] = &[
        (0, 0.5, 76, 0.5), (0, 1.0, 79, 1.0), (0, 2.0, 81, 2.0),
        (1, 0.0, 77, 1.0), (1, 1.0, 76, 1.0), (1, 2.0, 74, 2.0),
        (2, 0.5, 74, 0.5), (2, 1.0, 77, 1.0), (2, 2.0, 79, 2.0),
        (3, 0.0, 76, 2.0), (3, 2.0, 79, 1.0), (3, 3.0, 76, 1.0),
        (4, 0.0, 72, 1.5), (4, 1.5, 69, 0.5), (4, 2.0, 72, 1.0), (4, 3.0, 76, 1.0),
        (5, 0.0, 77, 2.0), (5, 2.0, 74, 2.0),
        (6, 0.0, 71, 1.0), (6, 1.0, 68, 1.0), (6, 2.0, 71, 1.0), (6, 3.0, 74, 1.0),
        (7, 0.0, 69, 3.5),
    ];
    let mel_b: &[(usize, f32, i32, f32)] = &[
        (0, 0.0, 74, 1.0), (0, 1.0, 77, 1.0), (0, 2.0, 81, 2.0),
        (1, 0.0, 79, 1.5), (1, 1.5, 77, 0.5), (1, 2.0, 74, 2.0),
        (2, 0.0, 72, 1.0), (2, 1.0, 76, 1.0), (2, 2.0, 79, 2.0),
        (3, 0.0, 76, 1.5), (3, 1.5, 73, 0.5), (3, 2.0, 69, 1.0), (3, 3.0, 73, 1.0),
        (4, 0.0, 74, 2.0), (4, 2.0, 77, 1.0), (4, 3.0, 76, 1.0),
        (5, 0.0, 74, 1.5), (5, 1.5, 71, 0.5), (5, 2.0, 69, 2.0),
        (6, 0.0, 68, 1.0), (6, 1.0, 71, 1.0), (6, 2.0, 76, 2.0),
        (7, 0.0, 72, 2.0), (7, 2.0, 69, 2.0),
    ];
    let mel_a3: Vec<(usize, f32, i32, f32)> = mel_a.iter().map(|&(b, t, nn, d)| if b == 7 { (7, 0.0, 69, 3.5) } else { (b, t, nn, d) }).collect();
    let sections: [&[(usize, f32, i32, f32)]; 4] = [mel_a, mel_a2, mel_b, &mel_a3];

    for (bar, ch) in chords.iter().enumerate() {
        let t0 = bar as f32 * 4.0 * beat;
        let jit = |rng: &mut Rng| rnd(rng) * 0.006;
        // baixo: tônica no 1, quinta no 3
        let p = pluck_mono(note(ch.bass), beat * 2.2, 0.25, 0.9985, &mut rng);
        mix_pan(&mut l, &mut r, &p, t0 + jit(&mut rng).abs(), 0.62, 0.0);
        let p = pluck_mono(note(ch.fifth), beat * 2.0, 0.22, 0.998, &mut rng);
        mix_pan(&mut l, &mut r, &p, t0 + 2.0 * beat + jit(&mut rng).abs(), 0.48, 0.0);
        // levada de bossa (clave de 2 compassos)
        let hits: &[f32] = if bar % 2 == 0 { &[0.0, 1.5, 3.0] } else { &[1.0, 2.5] };
        for h in hits {
            let vel = 0.15 + 0.03 * rnd(&mut rng);
            let tj = jit(&mut rng);
            for (k, nn) in ch.notes.iter().enumerate() {
                let p = pluck_mono(note(*nn), beat * 1.3, 0.36, 0.995, &mut rng);
                mix_pan(&mut l, &mut r, &p, t0 + h * beat + k as f32 * 0.013 + tj + 0.004, vel, -0.35);
            }
        }
        // chocalho em colcheias, bem suave
        for e in 0..8 {
            let mut s = buf(0.06);
            let acc = if e % 2 == 1 { 1.0 } else { 0.55 };
            noise_bp(&mut s, 0.0, 0.05, acc, 5200.0, 6200.0, 2.5, 0.006, 55.0, &mut rng);
            mix_pan(&mut l, &mut r, &s, t0 + e as f32 * beat / 2.0 + jit(&mut rng).abs(), 0.03, if e % 2 == 0 { 0.5 } else { -0.5 });
        }
        // aro nos tempos 2 e 4
        for bt in [1.0f32, 3.0] {
            let mut s = buf(0.06);
            tone(&mut s, 0.0, 1650.0, 0.04, 1.0, 90.0, &[(1.0, 1.0), (2.3, 0.4)]);
            mix_pan(&mut l, &mut r, &s, t0 + bt * beat, 0.035, 0.25);
        }
    }
    for (si, sec) in sections.iter().enumerate() {
        for &(bar, bt, nn, d) in sec.iter() {
            let t = ((si * 8 + bar) as f32 * 4.0 + bt) * beat + rnd(&mut rng).abs() * 0.008 + 0.006;
            let p = pluck_mono(note(nn), d * beat + 0.5, 0.5, 0.9975, &mut rng);
            mix_pan(&mut l, &mut r, &p, t, 0.27 + 0.03 * rnd(&mut rng), 0.3);
            // dobra uma oitava abaixo, bem leve, para dar corpo
            let p = pluck_mono(note(nn - 12), d * beat + 0.3, 0.4, 0.996, &mut rng);
            mix_pan(&mut l, &mut r, &p, t + 0.004, 0.08, 0.2);
        }
    }
    reverb(&mut l, 0.3, 0, true);
    reverb(&mut r, 0.3, 37, true);
    let m = l.iter().chain(r.iter()).fold(0.0f32, |a, x| a.max(x.abs())).max(1e-6);
    for x in l.iter_mut().chain(r.iter_mut()) {
        *x *= 0.72 / m;
    }
    (l, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corda dedilhada deve soar afinada mesmo nas notas agudas.
    #[test]
    fn pluck_is_in_tune() {
        for &n in &[45, 57, 69, 76, 81, 88] {
            let f = note(n);
            let p = pluck_mono(f, 1.0, 0.6, 0.999, &mut Rng::new(n as u64));
            // procura o pico do espectro (DTFT com janela de Hann) perto da nota
            let seg = &p[1000..1000 + 16384];
            let mut best = (0.0f32, f);
            let mut c = -60.0f32;
            while c <= 60.0 {
                let g = f * 2f32.powf(c / 1200.0);
                let (mut re, mut im) = (0.0f32, 0.0f32);
                for (i, x) in seg.iter().enumerate() {
                    let w = 0.5 - 0.5 * (2.0 * PI * i as f32 / seg.len() as f32).cos();
                    let ph = 2.0 * PI * g * i as f32 / SR;
                    re += x * w * ph.cos();
                    im -= x * w * ph.sin();
                }
                let m = re * re + im * im;
                if m > best.0 {
                    best = (m, g);
                }
                c += 1.0;
            }
            let cents = 1200.0 * (best.1 / f).log2();
            assert!(cents.abs() < 6.0, "nota {} desafinada em {:.1} cents", n, cents);
        }
    }

    #[test]
    fn sounds_are_sane() {
        for s in Sfx::ALL {
            let b = sfx(s);
            assert!(!b.is_empty());
            let peak = b.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(peak > 0.05 && peak <= 0.9, "{:?} pico {}", s, peak);
            assert!(b.iter().all(|x| x.is_finite()));
            // termina em silêncio (sem estalo no corte)
            assert!(b[b.len() - 1].abs() < 0.02, "{:?} corta com estalo", s);
        }
    }
}
