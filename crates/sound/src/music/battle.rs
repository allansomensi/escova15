//! Battle theme: tarantella in A minor, 6/8, dotted quarter = 126 BPM
//! (quarter = 189), 56 bars (~53 s).
//!
//! A1 (pizz lead) – A2 (accordion) – B (rising sequence through the
//! Neapolitan Bb, then a dominant-pedal build with tremolo strings, timpani
//! roll and riser) – A3 (full) – A4 (harmonised) – breakdown that re-builds
//! into the loop point.

use super::score::*;
use super::*;

const QPM: f32 = 189.0;
const BAR: f32 = 3.0;
const BARS: f32 = 56.0;

const PIZZM: usize = 0;
const PIZZC: usize = 1;
const BASS: usize = 2;
const ACC: usize = 3;
const TAMB: usize = 4;
const DRUM: usize = 5;
const STR: usize = 6;
const TIMP: usize = 7;
const PIZZH: usize = 8;

pub const STEMS: &[(&str, usize)] = &[
    ("pizz-lead", PIZZM),
    ("pizz-chords", PIZZC),
    ("bass", BASS),
    ("accordion", ACC),
    ("tambourine", TAMB),
    ("frame-drum", DRUM),
    ("strings", STR),
    ("timpani-riser", TIMP),
    ("pizz-harmony", PIZZH),
];

const CH_A1: &str = "Am | E7 | E7 | Am | Am | Dm | E7 | Am |";
const CH_A2: &str = "Am | E7 | E7 | Am | Dm | Am | E7 | Am |";
const CH_B: &str = "F | F | G | G | Am | Am | Bb | Bb | Dm | Dm | E7 | E7 | E7 | E7 | E7 | E7 |";
const CH_BR: &str = "Am | Am | Dm | Dm | Am | Am | E7 | E7 |";

const MEL_A: &str = "
    A4:e A4:e B4:e C5:e B4:e A4:e |
    G#4:e B4:e E5:e E5:q. |
    E5:e D5:e C5:e B4:e C5:e D5:e |
    C5:q B4:e A4:q. |
    A4:e C5:e E5:e A5:q G5:e |
    F5:e E5:e D5:e F5:q. |
    E5:e D5:e C5:e B4:e G#4:e B4:e |
    A4:q. r:q. |";

const MEL_A2: &str = "
    E5:q. A5:e G5:e E5:e |
    D5:e E5:e F5:e E5:q. |
    G#4:e B4:e D5:e F5:e E5:e D5:e |
    E5:q. C5:q. |
    D5:e F5:e A5:e A5:q G5:e |
    E5:e A5:e G5:e E5:q. |
    D5:e C5:e B4:e G#4:e A4:e B4:e |
    A4:q. r:q. |";

const MEL_B: &str = "
    F4:e A4:e C5:e F5:q. |
    E5:e D5:e C5:e A4:q. |
    G4:e B4:e D5:e G5:q. |
    F5:e E5:e D5:e B4:q. |
    A4:e C5:e E5:e A5:q. |
    G5:e F5:e E5:e C5:q. |
    Bb4:e D5:e F5:e Bb5:q. |
    A5:e G5:e F5:e D5:q. |
    D5:q. F5:q. |
    A5:q. F5:q. |
    E5:q. G#5:q. |
    B5:q. G#5:q. |
    E5:e E5:e E5:e E5:e E5:e E5:e |
    E5:e E5:e E5:e E5:e E5:e E5:e |
    F5:e F5:e F5:e F5:e F5:e F5:e |
    G#5:q. r:q. |";

const MEL_BR: &str = "
    r:q. r:q. | r:q. r:q. | r:q. r:q. | r:q. r:q. |
    A4:e B4:e C5:e B4:q. |
    C5:e D5:e E5:e D5:q. |
    E5:e F5:e E5:e D5:e C5:e B4:e |
    G#4:q. B4:q. |";

/// A harmonic minor pitch classes.
const SCALE: [i32; 7] = [9, 11, 0, 2, 4, 5, 8];

pub fn chart() -> Vec<Chord> {
    let src = format!("{CH_A1}{CH_A2}{CH_B}{CH_A1}{CH_A2}{CH_BR}");
    let ch = chords(&src, BAR, 0.0);
    debug_assert!((ch.last().map(|c| c.t + c.d).unwrap_or(0.0) - BAR * BARS).abs() < 1e-3);
    ch
}

pub fn melodies() -> [Vec<Ev>; 6] {
    [
        melody(MEL_A, BAR, 0.0),
        melody(MEL_A2, BAR, 24.0),
        melody(MEL_B, BAR, 48.0),
        melody(MEL_A, BAR, 96.0),
        melody(MEL_A2, BAR, 120.0),
        melody(MEL_BR, BAR, 144.0),
    ]
}

pub fn render() -> Vec<f32> {
    render_mask(u32::MAX)
}

pub fn render_mask(mask: u32) -> Vec<f32> {
    let mut mx = Mix::new(QPM, BAR * BARS, 3.5, 0xBA77_1E00, mask);
    let ch = chart();
    let [a1, a2, b, a3, a4, br] = melodies();

    // ---- melodies
    for e in &a1 {
        let v = mx.vel(if e.t % 1.5 < 1e-3 { 1.0 } else { 0.8 }, 0.06);
        pizz(&mut mx, PIZZM, e.t, e.m, v, 0.55, 0.55, 0.12, 0.2);
    }
    let lead = |mx: &mut Mix, evs: &[Ev], g: f32| {
        for e in evs {
            // detached tarantella articulation
            let d = if e.d <= 0.5 { e.d * 0.8 } else { e.d * 0.92 };
            accordion_chord(mx, ACC, e.t, d, &[e.m], 0.65, g, 0.22, 0.22);
        }
    };
    lead(&mut mx, &a2, 0.29);
    lead(&mut mx, &b, 0.3);
    lead(&mut mx, &a3, 0.31);
    lead(&mut mx, &a4, 0.31);
    lead(&mut mx, &br, 0.26);
    // pizz doubling in B1 (octave below) and A3 (unison)
    for e in b.iter().filter(|e| e.t < 72.0) {
        let v = mx.vel(0.85, 0.06);
        pizz(&mut mx, PIZZM, e.t, e.m - 12, v, 0.5, 0.45, -0.15, 0.2);
    }
    for e in &a3 {
        let v = mx.vel(0.8, 0.06);
        pizz(&mut mx, PIZZM, e.t, e.m, v, 0.5, 0.35, -0.12, 0.2);
    }
    // A4: pizz a diatonic third below
    for e in &a4 {
        let v = mx.vel(0.8, 0.06);
        let m = diatonic(e.m, -2, &sorted_scale());
        pizz(&mut mx, PIZZH, e.t, m, v, 0.5, 0.55, -0.3, 0.2);
    }

    // ---- ostinato: bass on 1 & 4, pizz chords on the other eighths
    for bar in 0..BARS as usize {
        let b0 = bar as f32 * BAR;
        let c = *chord_at(&ch, b0);
        let build = (84.0..96.0).contains(&b0); // bars 29-32: dominant pedal
        let br1 = (144.0..156.0).contains(&b0);
        // bass
        let root = Chord::at_or_above(c.bass, 40);
        let fifth = Chord::at_or_above((c.root + 7).rem_euclid(12), 40);
        let fifth = if fifth > root + 7 { fifth - 12 } else { fifth };
        if build {
            for k in 0..6 {
                let m = if k % 2 == 0 { 40 } else { 52 };
                let v = mx.vel(0.75 + 0.05 * (b0 - 84.0) / 3.0, 0.05);
                upright_bass(&mut mx, BASS, b0 + k as f32 * 0.5, 0.4, m, v, 0.26, 0.0, 0.03);
            }
        } else {
            let alt = if bar % 2 == 1 { fifth } else { root };
            let v1 = mx.vel(1.0, 0.05);
            let v2 = mx.vel(0.85, 0.05);
            upright_bass(&mut mx, BASS, b0, 1.3, root, v1, 0.3, 0.0, 0.03);
            upright_bass(&mut mx, BASS, b0 + 1.5, 1.3, if alt == root { fifth } else { root + 12 }, v2, 0.3, 0.0, 0.03);
        }
        // pizz chords
        if !build {
            let notes = c.voicing(3, 62);
            let pat: &[(f32, f32)] = if br1 { &[(0.5, 0.6), (2.0, 0.6)] } else { &[(0.5, 0.65), (1.0, 0.5), (2.0, 0.68), (2.5, 0.5)] };
            for &(bt, v) in pat {
                pizz_chord(&mut mx, PIZZC, b0 + bt, &notes, v, 0.26, 0.28, -0.25, 0.18);
            }
        }
    }

    // ---- strings (chorus bus)
    for c in ch.iter().filter(|c| (48.0..120.0).contains(&c.t)) {
        let start = mx.at(c.t, 0.0);
        let hold = mx.q(c.d);
        let b0 = c.t;
        let build = (84.0..96.0).contains(&b0);
        let a3 = b0 >= 96.0;
        // rising inversions through the build
        let center = if build { 52 + ((b0 - 84.0) / 3.0) as i32 * 3 } else { 57 };
        let notes = c.voicing(4, center);
        let (trem, gain, attack) = if build {
            let k = (b0 - 84.0) / 12.0;
            ((QPM / 60.0 * 4.0, 0.75), 0.12 + 0.16 * k, 0.05)
        } else if a3 {
            ((0.0, 0.0), 0.07, 0.5)
        } else {
            ((0.0, 0.0), 0.11, 0.35)
        };
        let fs: Vec<f32> = notes.iter().map(|&m| midi_hz(m as f32)).collect();
        mx.bus_note(STR, start, hold + samples(1.0), gain, |o, r| {
            let p = Pad { hold, attack, release: 0.9, cutoff: if build { 3200.0 } else { 2400.0 }, detune: 10.0, voices: 3, trem };
            saw_pad(o, &fs, &p, 1.0, r);
        });
    }

    // ---- percussion (pre-rendered variations)
    let tamb0 = mx.pool(TAMB, 8, 0.33, |o, r| tambourine(o, 1.0, 0.0, r));
    let tamb_l = mx.pool(TAMB, 4, 0.33, |o, r| tambourine(o, 1.0, 0.28, r));
    let tamb_h = mx.pool(TAMB, 4, 0.33, |o, r| tambourine(o, 1.0, 0.55, r));
    let drums = mx.pool(DRUM, 5, 0.5, |o, r| frame_drum(o, 1.0, r));
    let tamb = |mx: &mut Mix, t: f32, v: f32, slap: f32| {
        let start = mx.at(t, 3.0);
        let v = mx.vel(v, 0.12);
        let pool = if slap <= 0.0 { &tamb0 } else if slap < 0.4 { &tamb_l } else { &tamb_h };
        mx.hit(TAMB, start, pool, 0.28 * v, 0.38, 0.16);
    };
    for bar in 0..BARS as usize {
        let b0 = bar as f32 * BAR;
        let a1 = b0 < 24.0;
        let br1 = (144.0..156.0).contains(&b0);
        let roll = (90.0..96.0).contains(&b0); // bars 31-32
        let last = bar == BARS as usize - 1;
        // tambourine
        if roll {
            for k in 0..12 {
                let t = b0 + k as f32 * 0.25;
                let u = (b0 - 90.0 + k as f32 * 0.25) / 6.0;
                tamb(&mut mx, t, 0.35 + 0.6 * u, 0.0);
            }
        } else if br1 {
            tamb(&mut mx, b0, 0.7, 0.6);
            tamb(&mut mx, b0 + 1.5, 0.55, 0.3);
        } else {
            let vs: [f32; 6] = if a1 { [0.8, 0.28, 0.42, 0.68, 0.28, 0.42] } else { [1.0, 0.38, 0.58, 0.85, 0.38, 0.58] };
            for (k, &v) in vs.iter().enumerate() {
                let slap = if k == 0 { 0.5 } else if k == 3 { 0.25 } else { 0.0 };
                tamb(&mut mx, b0 + k as f32 * 0.5, v, slap);
            }
        }
        // frame drum
        let hits: &[(f32, f32)] = if br1 {
            &[(0.0, 0.7)]
        } else if last || (93.0..96.0).contains(&b0) {
            &[(0.0, 1.0), (1.0, 0.55), (1.5, 0.8), (2.0, 0.65), (2.5, 0.85)]
        } else if a1 {
            &[(0.0, 0.85), (1.5, 0.55)]
        } else {
            &[(0.0, 1.0), (1.5, 0.7), (2.5, 0.35)]
        };
        for &(bt, v) in hits {
            let start = mx.at(b0 + bt, 2.0);
            let v = mx.vel(v, 0.06);
            mx.hit(DRUM, start, &drums, 0.45 * v, 0.0, 0.06);
        }
    }

    // ---- timpani roll + riser into A3, timpani hit on its downbeat
    for k in 0..24 {
        let t = 90.0 + k as f32 * 0.25;
        let u = k as f32 / 24.0;
        let start = mx.at(t, 4.0);
        let v = 0.15 + 0.55 * u * u;
        mx.note(TIMP, start, samples(1.2), v * 0.5, 0.05, 0.25, |o, r, _| {
            timpani(o, midi_hz(40.0), 1.0, 0.35, r);
            o.len()
        });
    }
    {
        let start = mx.at(96.0, 0.0);
        mx.note(TIMP, start, samples(2.5), 0.5, 0.05, 0.3, |o, r, _| {
            timpani(o, midi_hz(45.0), 1.0, 0.6, r);
            kick(o, 90.0, 45.0, 0.04, 0.25, 0.6, 0.1);
            o.len()
        });
        let start = mx.at(90.0, 0.0);
        let len = mx.q(6.0);
        mx.note(TIMP, start, len, 0.14, 0.0, 0.35, |o, r, _| {
            let d = o.len() as f32 / SR;
            whoosh(o, d, 300.0, 5000.0, 1.4, 0.97, 1.0, r);
            o.len()
        });
    }
    // gentle build into the loop point (bars 55-56): soft riser
    {
        let start = mx.at(162.0, 0.0);
        let len = mx.q(6.0);
        mx.note(TIMP, start, len, 0.07, 0.0, 0.3, |o, r, _| {
            let d = o.len() as f32 / SR;
            whoosh(o, d, 400.0, 3500.0, 1.2, 0.97, 1.0, r);
            o.len()
        });
    }

    mx.finish(&Master {
        rev_size: 0.95,
        rev_rt60: 1.25,
        rev_damp: 6000.0,
        rev_pre: 0.012,
        rev_gain: 0.5,
        chorus_rate: 0.5,
        chorus_gain: 1.0,
        chorus_send: 0.3,
        high_shelf_db: -1.0,
        drive: 0.62,
    })
}

fn sorted_scale() -> [i32; 7] {
    let mut s = SCALE;
    s.sort();
    s
}

