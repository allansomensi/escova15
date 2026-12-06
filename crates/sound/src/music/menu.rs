//! Menu theme: warm Neapolitan / Brazilian flavoured tune in G major,
//! 108 BPM, 28 bars (~62 s): A (8) – B (8) – A' (8) – turnaround (4).
//!
//! Mandolin (tremolo on long notes, thirds in B), nylon guitar comping,
//! walking upright bass, accordion pad/stabs/counter-line, shaker, brushes,
//! soft cajón, and a quiet glockenspiel doubling in A'.

use super::score::*;
use super::*;

const QPM: f32 = 108.0;
const BAR: f32 = 4.0;
const BARS: f32 = 28.0;

// instrument ids
const MANDO: usize = 0;
const GUITAR: usize = 1;
const BASS: usize = 2;
const ACCORD: usize = 3;
const SHAKER: usize = 4;
const BRUSH: usize = 5;
const CAJON: usize = 6;
const GLOCK: usize = 7;

pub const STEMS: &[(&str, usize)] = &[
    ("mandolin", MANDO),
    ("guitar", GUITAR),
    ("bass", BASS),
    ("accordion", ACCORD),
    ("shaker", SHAKER),
    ("brush", BRUSH),
    ("cajon", CAJON),
    ("glock", GLOCK),
];

const CH_A: &str = "G | D/F# | Em | C | G/B | C | Am7 D7 | G |";
const CH_B: &str = "C | G/B | Am | E7 | Am | D7 | G Em | Am7 D7 |";
const CH_T: &str = "Em | C | Am7 | D7 |";

const MEL_A: &str = "
    B4:q D5:q G5:h~ |
    F#5:q. E5:e D5:q A4:q |
    B4:q E5:q G5:q. F#5:e |
    E5:h~ D5:q C5:q |
    B4:q D5:q G5:q. A5:e |
    G5:q E5:q C5:h~ |
    A4:q C5:q F#5:q E5:e F#5:e |
    G5:h~ r:q C5:e D5:e |";

const MEL_B: &str = "
    E5+C5:h~ G5+E5:q E5+C5:q |
    D5+B4:h~ B4+G4:q D5+B4:q |
    C5+A4:q. B4+G4:e A4+E4:q C5+A4:q |
    B4+G#4:h~ G#4+E4:q B4+G#4:q |
    A4:q C5:q E5:q A5:q |
    F#5+D5:h~ E5+C5:q D5+A4:q |
    D5+B4:q. B4+G4:e G4+E4:q B4+G4:q |
    C5+A4:h~ A4+F#4:q C5+A4:q |";

const MEL_A2: &str = "
    B4:q D5:q G5:h~ |
    F#5:q. E5:e D5:q A4:q |
    B4:q E5:q G5:q. F#5:e |
    E5:h~ D5:q C5:q |
    B4:q D5:q G5:q. B5:e |
    A5:q G5:q E5:q C5:q |
    C5:q. E5:e F#5:q A5:q |
    G5:h~ r:h |";

const MEL_T: &str = "
    r:w |
    r:w |
    r:q A4:e B4:e C5:e D5:e E5:e G5:e |
    F#5:q. E5:e D5:q C5:q |";

const ACC_T: &str = "B4:q. A4:e G4:q E4:q | G4:h E4:h |";

pub fn chart() -> Vec<Chord> {
    let src = format!("{CH_A}{CH_B}{CH_A}{CH_T}");
    let ch = chords(&src, BAR, 0.0);
    debug_assert!((ch.last().map(|c| c.t + c.d).unwrap_or(0.0) - BAR * BARS).abs() < 1e-3);
    ch
}

pub fn melody_events() -> Vec<Ev> {
    let mut v = melody(MEL_A, BAR, 0.0);
    v.extend(melody(MEL_B, BAR, 32.0));
    v.extend(melody(MEL_A2, BAR, 64.0));
    v.extend(melody(MEL_T, BAR, 96.0));
    v
}

pub fn render() -> Vec<f32> {
    render_mask(u32::MAX)
}

pub fn render_mask(mask: u32) -> Vec<f32> {
    let mut mx = Mix::new(QPM, BAR * BARS, 4.0, 0x3E15_0001, mask);
    let ch = chart();
    let mel = melody_events();

    // ---- mandolin melody
    for e in &mel {
        let g = if e.t >= 32.0 && e.t < 64.0 { 0.62 } else { 0.8 };
        mandolin(&mut mx, MANDO, e.t, e.d, e.m, e.trem, e.acc, g, -0.1, 0.26, 6.0);
    }

    // ---- glockenspiel doubling long notes in A' (sparkle)
    for e in mel.iter().filter(|e| e.t >= 64.0 && e.t < 96.0 && e.d >= 1.5) {
        let start = mx.at(e.t, 2.0);
        let f = midi_hz((e.m + 12) as f32);
        mx.note(GLOCK, start, samples(1.6), 0.15, 0.25, 0.45, |o, _, _| {
            glass(o, f, 1.0, 0.45);
            o.len()
        });
    }

    // ---- guitar
    for bar in 0..BARS as usize {
        let b0 = bar as f32 * BAR;
        let section = section_of(b0);
        if section == 3 && bar < 26 {
            // turnaround bars 25-26: fingerpicked arpeggio
            fingerpick(&mut mx, &ch, b0);
            continue;
        }
        // (beat, down, velocity)
        let pat: &[(f32, bool, f32)] = match section {
            1 => &[(0.0, true, 0.95), (1.0, false, 0.45), (1.5, true, 0.75), (2.5, true, 0.6), (3.0, false, 0.45), (3.5, true, 0.65)],
            _ => &[(0.0, true, 0.95), (1.5, true, 0.72), (2.5, false, 0.45), (3.0, true, 0.75)],
        };
        for (k, &(bt, down, v)) in pat.iter().enumerate() {
            let t = b0 + bt;
            let next = if k + 1 < pat.len() { b0 + pat[k + 1].0 } else { b0 + BAR };
            let c = *chord_at(&ch, t);
            let mut notes = c.voicing(3, 60);
            notes.insert(0, Chord::at_or_above(c.bass, 47));
            let v = mx.vel(v, 0.08);
            guitar_strum(&mut mx, GUITAR, t, next - t, &notes, down, v, 0.2, 0.38, 0.18);
        }
    }

    // ---- walking bass
    let line = walking_bass(&ch);
    for &(t, m, d, v) in &line {
        let v = mx.vel(v, 0.06);
        upright_bass(&mut mx, BASS, t, d, m, v, 0.32, 0.0, 0.04);
    }

    // ---- accordion
    for c in &ch {
        let s = section_of(c.t);
        let notes = c.voicing(3, 64);
        match s {
            0 => accordion_chord(&mut mx, ACCORD, c.t, c.d, &notes, 0.3, 0.09, -0.4, 0.3),
            1 => accordion_chord(&mut mx, ACCORD, c.t, c.d, &notes, 0.45, 0.13, -0.4, 0.32),
            2 => {
                // musette off-beat stabs on 2 and 4
                let mut b = c.t.ceil();
                while b < c.t + c.d - 1e-3 {
                    if (b as i32) % 2 == 1 {
                        accordion_chord(&mut mx, ACCORD, b, 0.42, &notes, 0.5, 0.11, -0.4, 0.25);
                    }
                    b += 1.0;
                }
            }
            _ => {
                if c.t >= 104.0 {
                    accordion_chord(&mut mx, ACCORD, c.t, c.d, &notes, 0.35, 0.09, -0.4, 0.3);
                }
            }
        }
    }
    for e in melody(ACC_T, BAR, 96.0) {
        accordion_chord(&mut mx, ACCORD, e.t, e.d, &[e.m], 0.55, 0.2, -0.35, 0.35);
    }

    // ---- percussion (pre-rendered variations)
    let shakers = mx.pool(SHAKER, 8, 0.12, |o, r| shaker(o, 1.0, r));
    let brushes = mx.pool(BRUSH, 6, 0.45, |o, r| brush(o, 1.0, r));
    let cajons = mx.pool(CAJON, 4, 0.5, |o, r| {
        kick(o, 120.0, 62.0, 0.025, 0.09, 1.0, 0.2);
        noise_hit(o, &NoiseHit { attack: 0.001, tau: 0.012, hp: 300.0, lp: 2200.0, bp: None, len: 0.06 }, 0.18, r);
    });
    for bar in 0..BARS as usize {
        let b0 = bar as f32 * BAR;
        let s = section_of(b0);
        let last = bar == BARS as usize - 1;
        // shaker
        let shake = |mx: &mut Mix, t: f32, v: f32| {
            let start = mx.at(t, 3.0);
            let v = mx.vel(v, 0.15);
            mx.hit(SHAKER, start, &shakers, 0.45 * v, 0.45, 0.15);
        };
        if s == 3 && !last {
            for k in 0..8 {
                shake(&mut mx, b0 + k as f32 * 0.5, if k % 2 == 1 { 0.75 } else { 0.45 });
            }
        } else {
            for k in 0..16 {
                let mut v = [0.55, 0.28, 0.8, 0.34][k % 4];
                if last {
                    v *= 0.6 + 0.6 * k as f32 / 16.0;
                }
                shake(&mut mx, b0 + k as f32 * 0.25, v);
            }
        }
        // brushes on 2 and 4
        for bt in [1.0, 3.0] {
            let v = mx.vel(if s == 3 { 0.6 } else { 0.8 }, 0.1);
            let start = mx.at(b0 + bt, 4.0);
            mx.hit(BRUSH, start, &brushes, 0.5 * v, -0.18, 0.22);
        }
        if s == 1 {
            let start = mx.at(b0 + 3.5, 4.0);
            mx.hit(BRUSH, start, &brushes, 0.18, -0.18, 0.2);
        }
        // cajón
        let kicks: &[(f32, f32)] = match s {
            1 => &[(0.0, 1.0), (1.5, 0.55), (2.5, 0.75)],
            3 if last => &[(0.0, 1.0), (2.0, 0.6), (3.0, 0.7), (3.5, 0.8)],
            3 => &[(0.0, 0.9)],
            _ => &[(0.0, 1.0), (2.5, 0.7)],
        };
        for &(bt, v) in kicks {
            let start = mx.at(b0 + bt, 3.0);
            let v = mx.vel(v, 0.08);
            mx.hit(CAJON, start, &cajons, 0.5 * v, 0.0, 0.05);
        }
    }
    // brush swirl into the loop point
    {
        let start = mx.at(BAR * BARS - 2.0, 0.0);
        let n = mx.q(2.0);
        mx.note(BRUSH, start, n, 0.25, -0.1, 0.3, |o, r, _| {
            let mut bp = Svf::new(3000.0, 0.8);
            let len = o.len() as f32;
            for (i, x) in o.iter_mut().enumerate() {
                let u = i as f32 / len;
                let e = smooth(u) * smooth((1.0 - u) * 8.0);
                *x += bp.bp(r.bi()) * e;
            }
            o.len()
        });
    }

    mx.finish(&Master {
        rev_size: 1.15,
        rev_rt60: 1.7,
        rev_damp: 5200.0,
        rev_pre: 0.02,
        rev_gain: 0.55,
        chorus_rate: 0.45,
        chorus_gain: 1.0,
        chorus_send: 0.3,
        high_shelf_db: -1.5,
        drive: 0.62,
    })
}

/// 0 = A, 1 = B, 2 = A', 3 = turnaround.
fn section_of(t: f32) -> u8 {
    match t {
        t if t < 32.0 => 0,
        t if t < 64.0 => 1,
        t if t < 96.0 => 2,
        _ => 3,
    }
}

fn fingerpick(mx: &mut Mix, ch: &[Chord], b0: f32) {
    let c = *chord_at(ch, b0);
    let bass = Chord::at_or_above(c.bass, 40);
    let mut v = c.voicing(3, 62);
    v.insert(0, bass);
    // p i m a m i m i  (8ths)
    let order = [0usize, 1, 2, 3, 2, 1, 2, 1];
    for (k, &ix) in order.iter().enumerate() {
        let t = b0 + k as f32 * 0.5;
        let m = v[ix.min(v.len() - 1)];
        let vel = if k == 0 { 0.95 } else if k % 2 == 0 { 0.7 } else { 0.55 };
        let hold = if ix == 0 { 4.0 } else { 1.0 };
        let vel = mx.vel(vel, 0.08);
        guitar_pluck(mx, GUITAR, t, hold, m, vel, 0.24, 0.3, 0.22);
    }
}

/// Walking bass: root on the chord's first beat, chord tones moving toward
/// the next root, chromatic or diatonic approach on the last beat.
/// Returns (quarter, midi, duration, velocity).
fn walking_bass(ch: &[Chord]) -> Vec<(f32, i32, f32, f32)> {
    let scale = [0, 2, 4, 6, 7, 9, 11]; // G major pcs: G A B C D E F# -> as pcs
    let in_scale = |m: i32| [7, 9, 11, 0, 2, 4, 6].contains(&m.rem_euclid(12));
    let _ = scale;
    let (lo, hi) = (35, 52);
    let mut out = Vec::new();
    let mut prev = 43; // G2
    let total = (BAR * BARS) as i32;
    let near = |pc: i32, prev: i32| {
        let a = Chord::at_or_above(pc, prev - 6);
        let a = if a < lo { a + 12 } else { a };
        if a > hi { a - 12 } else { a }
    };
    for q in 0..total {
        let t = q as f32;
        let c = *chord_at(ch, t);
        let pos = t - c.t;
        let sec = section_of(t);
        // turnaround bars 25-26: two-feel (half notes)
        if sec == 3 && t < 104.0 {
            if q % 2 == 1 {
                continue;
            }
            let m = if q % 4 == 0 { near(c.bass, prev) } else { near((c.root + 7).rem_euclid(12), prev) };
            out.push((t, m, 1.85, 0.95));
            prev = m;
            continue;
        }
        let next_t = c.t + c.d;
        let nc = *chord_at(ch, if next_t >= total as f32 { 0.0 } else { next_t });
        let m = if pos.abs() < 1e-3 {
            near(c.bass, prev)
        } else if (next_t - t - 1.0).abs() < 1e-3 {
            // approach the next bass note
            let target = near(nc.bass, prev);
            let up = target >= prev;
            let chrom = (q / 2) % 2 == 0;
            let a = if chrom { if up { target - 1 } else { target + 1 } } else {
                // diatonic neighbour
                let mut s = if up { target - 1 } else { target + 1 };
                while !in_scale(s) {
                    s += if up { -1 } else { 1 };
                }
                s
            };
            if a == prev { if up { target - 2 } else { target + 2 } } else { a }
        } else {
            // chord tone stepping toward the next target
            let target = near(nc.bass, prev);
            let cands: Vec<i32> = c.tones(lo, hi).into_iter().filter(|&m| m != prev).collect();
            let want = if target > prev { prev + 4 } else { prev - 3 };
            *cands.iter().min_by_key(|&&m| (m - want).abs()).unwrap_or(&prev)
        };
        let v = if pos.abs() < 1e-3 { 1.0 } else { 0.8 };
        out.push((t, m, 0.9, v));
        prev = m;
    }
    out
}
