//! Tiny text notation for melodies and chord charts.
//!
//! Melody tokens (whitespace separated), durations in quarter notes:
//! `C#5:q.` `Bb4:e` `E5+C5:h~` `r:q` — letters `w h q e s t` (whole … 32nd),
//! `.` dotted, `3` triplet; flags `~` tremolo, `!` accent. `|` is a bar line
//! and is checked against the bar length.
//!
//! Chord charts: `G | D/F# | Am7 D7 | ...` — chords inside a bar split it
//! evenly; `%` repeats the previous chord.

#[derive(Clone, Copy, Debug)]
pub struct Ev {
    /// Start, in quarter notes from the start of the piece.
    pub t: f32,
    /// Duration in quarter notes.
    pub d: f32,
    /// MIDI pitch.
    pub m: i32,
    pub trem: bool,
    pub acc: bool,
}

fn pitch(s: &str) -> i32 {
    let b = s.as_bytes();
    let pc = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => panic!("bad pitch {s}"),
    };
    let mut i = 1;
    let mut acc = 0;
    while i < b.len() && (b[i] == b'#' || b[i] == b'b') {
        acc += if b[i] == b'#' { 1 } else { -1 };
        i += 1;
    }
    let oct: i32 = s[i..].parse().unwrap_or_else(|_| panic!("bad octave {s}"));
    12 * (oct + 1) + pc + acc
}

fn dur(s: &str) -> (f32, bool, bool) {
    let mut d = 0.0;
    let (mut trem, mut acc) = (false, false);
    for c in s.chars() {
        match c {
            'w' => d = 4.0,
            'h' => d = 2.0,
            'q' => d = 1.0,
            'e' => d = 0.5,
            's' => d = 0.25,
            't' => d = 0.125,
            '.' => d *= 1.5,
            '3' => d *= 2.0 / 3.0,
            '~' => trem = true,
            '!' => acc = true,
            _ => panic!("bad duration {s}"),
        }
    }
    (d, trem, acc)
}

/// Parse a melody starting at quarter `t0`. Bar lines are verified.
pub fn melody(src: &str, bar: f32, t0: f32) -> Vec<Ev> {
    let mut out = Vec::new();
    let mut t = t0;
    for tok in src.split_whitespace() {
        if tok == "|" {
            let rel = (t - t0) / bar;
            assert!((rel - rel.round()).abs() < 1e-3, "bar line misaligned at quarter {} (bar {:.3})", t, rel);
            continue;
        }
        let (ps, ds) = tok.split_once(':').unwrap_or_else(|| panic!("bad token {tok}"));
        let (d, trem, acc) = dur(ds);
        if ps != "r" {
            for p in ps.split('+') {
                out.push(Ev { t, d, m: pitch(p), trem, acc });
            }
        }
        t += d;
    }
    out
}


#[derive(Clone, Copy, Debug)]
pub struct Chord {
    pub t: f32,
    pub d: f32,
    /// Root pitch class.
    pub root: i32,
    /// Bass pitch class (slash chords).
    pub bass: i32,
    /// Intervals above the root.
    pub iv: [i32; 5],
    pub n: usize,
}

fn pc_of(s: &str) -> (i32, usize) {
    let b = s.as_bytes();
    let pc: i32 = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => panic!("bad chord root {s}"),
    };
    let mut i = 1;
    let mut a = 0;
    while i < b.len() && (b[i] == b'#' || b[i] == b'b') {
        a += if b[i] == b'#' { 1 } else { -1 };
        i += 1;
    }
    ((pc + a).rem_euclid(12), i)
}

fn chord_sym(sym: &str) -> (i32, i32, [i32; 5], usize) {
    let (main, slash) = match sym.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (sym, None),
    };
    let (root, i) = pc_of(main);
    let q = &main[i..];
    let iv: &[i32] = match q {
        "" => &[0, 4, 7],
        "m" => &[0, 3, 7],
        "7" => &[0, 4, 7, 10],
        "m7" => &[0, 3, 7, 10],
        "maj7" => &[0, 4, 7, 11],
        "6" => &[0, 4, 7, 9],
        "m6" => &[0, 3, 7, 9],
        "dim" => &[0, 3, 6],
        "dim7" => &[0, 3, 6, 9],
        "sus4" => &[0, 5, 7],
        "7sus4" => &[0, 5, 7, 10],
        "add9" => &[0, 4, 7, 14],
        "7b9" => &[0, 4, 7, 10, 13],
        "9" => &[0, 4, 7, 10, 14],
        "m9" => &[0, 3, 7, 10, 14],
        _ => panic!("unknown chord quality {sym}"),
    };
    let mut a = [0; 5];
    a[..iv.len()].copy_from_slice(iv);
    let bass = slash.map(|s| pc_of(s).0).unwrap_or(root);
    (root, bass, a, iv.len())
}

/// Parse a chord chart starting at quarter `t0`.
pub fn chords(src: &str, bar: f32, t0: f32) -> Vec<Chord> {
    let mut out: Vec<Chord> = Vec::new();
    let mut t = t0;
    for b in src.split('|') {
        let syms: Vec<&str> = b.split_whitespace().collect();
        if syms.is_empty() {
            continue;
        }
        let d = bar / syms.len() as f32;
        for s in syms {
            let (root, bass, iv, n) = if s == "%" {
                let p = out.last().expect("% with no previous chord");
                (p.root, p.bass, p.iv, p.n)
            } else {
                chord_sym(s)
            };
            out.push(Chord { t, d, root, bass, iv, n });
            t += d;
        }
    }
    out
}

impl Chord {
    pub fn has_pc(&self, pc: i32) -> bool {
        self.iv[..self.n].iter().any(|&i| (self.root + i).rem_euclid(12) == pc.rem_euclid(12))
    }
    /// Lowest MIDI note >= `lo` with pitch class `pc`.
    pub fn at_or_above(pc: i32, lo: i32) -> i32 {
        lo + (pc - lo).rem_euclid(12)
    }
    /// All chord tones within [lo, hi].
    pub fn tones(&self, lo: i32, hi: i32) -> Vec<i32> {
        (lo..=hi).filter(|&m| self.has_pc(m)).collect()
    }
    /// A close voicing of `n` distinct pitch classes centred near `center`.
    /// The third (and seventh, if any) are preferred over the fifth.
    pub fn voicing(&self, n: usize, center: i32) -> Vec<i32> {
        // priority: 3rd, 7th/6th, root, 5th, extensions
        let mut pcs: Vec<i32> = Vec::new();
        let ivs = &self.iv[..self.n];
        let pri = |i: i32| match i {
            3 | 4 => 0,
            9..=11 => 1,
            0 => 2,
            5 => 2,
            7 | 6 => 3,
            _ => 4,
        };
        let mut order: Vec<i32> = ivs.to_vec();
        order.sort_by_key(|&i| pri(i % 12));
        for i in order {
            let pc = (self.root + i).rem_euclid(12);
            if !pcs.contains(&pc) {
                pcs.push(pc);
            }
        }
        pcs.truncate(n);
        let mut notes: Vec<i32> = pcs
            .iter()
            .map(|&pc| {
                let a = Self::at_or_above(pc, center - 6);
                if a > center + 5 { a - 12 } else { a }
            })
            .collect();
        notes.sort();
        notes
    }
}

/// Chord sounding at quarter `t`.
pub fn chord_at(ch: &[Chord], t: f32) -> &Chord {
    for c in ch {
        if t >= c.t - 1e-4 && t < c.t + c.d - 1e-4 {
            return c;
        }
    }
    ch.last().unwrap()
}

/// Shift `m` by `steps` diatonic steps within `scale` (pitch classes, sorted).
pub fn diatonic(m: i32, steps: i32, scale: &[i32]) -> i32 {
    let pc = m.rem_euclid(12);
    let oct = m.div_euclid(12);
    let idx = scale.iter().position(|&s| s == pc).unwrap_or_else(|| {
        // nearest scale tone below
        scale.iter().rposition(|&s| s < pc).unwrap_or(0)
    }) as i32;
    let n = scale.len() as i32;
    let j = idx + steps;
    let o = oct + j.div_euclid(n);
    o * 12 + scale[j.rem_euclid(n) as usize]
}
