//! Efeitos sonoros e música sintetizados (sem arquivos externos).

use std::collections::HashMap;
use std::f32::consts::PI;

use escova15::card::Rng;
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

const SR: f32 = 44100.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sfx {
    Deal,
    Place,
    Flip,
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
}

const ALL: [Sfx; 17] = [
    Sfx::Deal, Sfx::Place, Sfx::Flip, Sfx::Capture, Sfx::Escova, Sfx::Click, Sfx::Hover, Sfx::Tick, Sfx::Coin, Sfx::Win, Sfx::Lose, Sfx::Error,
    Sfx::Achievement, Sfx::Message, Sfx::Shuffle, Sfx::Pop, Sfx::Select,
];

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    music: Option<Sound>,
    music_playing: bool,
    pub master: f32,
    pub sfx: f32,
    pub music_vol: f32,
    last: HashMap<Sfx, f64>,
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut v = Vec::with_capacity(44 + data_len);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&(SR as u32).to_le_bytes());
    v.extend_from_slice(&((SR as u32) * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        let x = (s.clamp(-1.0, 1.0) * 32000.0) as i16;
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * SR) as usize]
}

fn add_tone(b: &mut [f32], start: f32, freq: f32, dur: f32, amp: f32, decay: f32, harmonics: &[f32]) {
    let s0 = (start * SR) as usize;
    let n = (dur * SR) as usize;
    for i in 0..n {
        let idx = s0 + i;
        if idx >= b.len() {
            break;
        }
        let t = i as f32 / SR;
        let env = (-t * decay).exp() * (t * 400.0).min(1.0);
        let mut v = 0.0;
        for (k, h) in harmonics.iter().enumerate() {
            v += h * (2.0 * PI * freq * (k + 1) as f32 * t).sin();
        }
        b[idx] += v * env * amp;
    }
}

fn add_noise(b: &mut [f32], start: f32, dur: f32, amp: f32, decay: f32, lp: f32, rng: &mut Rng) {
    let s0 = (start * SR) as usize;
    let n = (dur * SR) as usize;
    let mut y = 0.0f32;
    let mut y2 = 0.0f32;
    for i in 0..n {
        let idx = s0 + i;
        if idx >= b.len() {
            break;
        }
        let t = i as f32 / SR;
        let env = (-t * decay).exp() * (t * 900.0).min(1.0);
        let x = (rng.below(2000) as f32 / 1000.0) - 1.0;
        y += lp * (x - y); // passa-baixa simples
        y2 = 0.85 * (y2 + y - y2 * 0.0); // leve suavização
        let hp = x - y; // componente aguda
        b[idx] += (hp * 0.6 + y2 * 0.2) * env * amp;
    }
}

fn note(n: i32) -> f32 {
    440.0 * 2f32.powf((n - 69) as f32 / 12.0)
}

/// Corda dedilhada (Karplus-Strong).
fn pluck(b: &mut [f32], start: f32, freq: f32, dur: f32, amp: f32, rng: &mut Rng) {
    let period = (SR / freq).round().max(2.0) as usize;
    let mut ring: Vec<f32> = (0..period).map(|_| rng.below(2000) as f32 / 1000.0 - 1.0).collect();
    // suaviza o ataque (som mais "nylon")
    for _ in 0..2 {
        for i in 1..period {
            ring[i] = 0.5 * (ring[i] + ring[i - 1]);
        }
    }
    let s0 = (start * SR) as usize;
    let n = (dur * SR) as usize;
    let mut idx = 0;
    for i in 0..n {
        let o = s0 + i;
        if o >= b.len() {
            break;
        }
        let cur = ring[idx];
        let next = ring[(idx + 1) % period];
        ring[idx] = 0.4985 * (cur + next);
        b[o] += cur * amp;
        idx = (idx + 1) % period;
    }
}

fn normalize(b: &mut [f32], peak: f32) {
    let m = b.iter().fold(0.0f32, |a, x| a.max(x.abs())).max(1e-6);
    for x in b.iter_mut() {
        *x *= peak / m;
    }
}

fn synth(s: Sfx) -> Vec<f32> {
    let mut rng = Rng::new(s as u64 * 977 + 3);
    let mut b;
    match s {
        Sfx::Deal => {
            b = buf(0.12);
            add_noise(&mut b, 0.0, 0.12, 0.9, 38.0, 0.25, &mut rng);
        }
        Sfx::Place => {
            b = buf(0.18);
            add_noise(&mut b, 0.0, 0.08, 0.7, 60.0, 0.12, &mut rng);
            add_tone(&mut b, 0.0, 140.0, 0.15, 0.6, 40.0, &[1.0, 0.3]);
        }
        Sfx::Flip => {
            b = buf(0.09);
            add_noise(&mut b, 0.0, 0.09, 0.8, 55.0, 0.4, &mut rng);
        }
        Sfx::Capture => {
            b = buf(0.6);
            add_noise(&mut b, 0.0, 0.1, 0.5, 40.0, 0.2, &mut rng);
            add_tone(&mut b, 0.02, note(76), 0.5, 0.35, 7.0, &[1.0, 0.4, 0.15]);
            add_tone(&mut b, 0.10, note(83), 0.5, 0.35, 7.0, &[1.0, 0.4, 0.15]);
        }
        Sfx::Escova => {
            b = buf(1.8);
            for (i, n) in [72, 76, 79, 84, 88].iter().enumerate() {
                add_tone(&mut b, i as f32 * 0.09, note(*n), 1.4, 0.3, 3.5, &[1.0, 0.5, 0.25, 0.1]);
            }
            for i in 0..14 {
                add_tone(&mut b, 0.45 + i as f32 * 0.05, note(96 + (i % 5) * 2), 0.3, 0.07, 14.0, &[1.0]);
            }
        }
        Sfx::Click => {
            b = buf(0.05);
            add_tone(&mut b, 0.0, 1900.0, 0.05, 0.4, 90.0, &[1.0, 0.2]);
            add_noise(&mut b, 0.0, 0.01, 0.3, 300.0, 0.5, &mut rng);
        }
        Sfx::Hover => {
            b = buf(0.03);
            add_tone(&mut b, 0.0, 2600.0, 0.03, 0.15, 140.0, &[1.0]);
        }
        Sfx::Select => {
            b = buf(0.1);
            add_tone(&mut b, 0.0, note(81), 0.1, 0.3, 35.0, &[1.0, 0.3]);
            add_noise(&mut b, 0.0, 0.04, 0.3, 80.0, 0.35, &mut rng);
        }
        Sfx::Tick => {
            b = buf(0.08);
            add_tone(&mut b, 0.0, 950.0, 0.08, 0.5, 60.0, &[1.0, 0.5, 0.2]);
            add_noise(&mut b, 0.0, 0.01, 0.4, 400.0, 0.6, &mut rng);
        }
        Sfx::Coin => {
            b = buf(0.5);
            add_tone(&mut b, 0.0, note(83), 0.12, 0.3, 12.0, &[1.0, 0.0, 0.3, 0.0, 0.15]);
            add_tone(&mut b, 0.08, note(88), 0.42, 0.3, 6.0, &[1.0, 0.0, 0.3, 0.0, 0.15]);
        }
        Sfx::Win => {
            b = buf(2.4);
            let mel = [(0.0, 72), (0.15, 76), (0.3, 79), (0.45, 84), (0.75, 83), (0.9, 84), (1.05, 88)];
            for (t, n) in mel {
                add_tone(&mut b, t, note(n), 1.0, 0.28, 3.2, &[1.0, 0.45, 0.2, 0.08]);
                add_tone(&mut b, t, note(n - 12), 0.6, 0.12, 4.0, &[1.0, 0.3]);
            }
            for n in [60, 64, 67] {
                add_tone(&mut b, 1.05, note(n), 1.3, 0.12, 1.8, &[1.0, 0.4, 0.2]);
            }
        }
        Sfx::Lose => {
            b = buf(1.6);
            for (i, n) in [69, 67, 64, 60].iter().enumerate() {
                add_tone(&mut b, i as f32 * 0.25, note(*n), 0.8, 0.28, 3.5, &[1.0, 0.3, 0.1]);
            }
        }
        Sfx::Error => {
            b = buf(0.22);
            add_tone(&mut b, 0.0, 160.0, 0.22, 0.4, 12.0, &[1.0, 0.0, 0.33, 0.0, 0.2]);
            add_tone(&mut b, 0.0, 170.0, 0.22, 0.3, 12.0, &[1.0, 0.0, 0.33]);
        }
        Sfx::Achievement => {
            b = buf(1.6);
            for (i, n) in [79, 84, 88, 91].iter().enumerate() {
                add_tone(&mut b, i as f32 * 0.11, note(*n), 1.2, 0.26, 3.0, &[1.0, 0.5, 0.2]);
            }
            for i in 0..10 {
                add_tone(&mut b, 0.5 + i as f32 * 0.06, note(98 + (i % 3) * 3), 0.25, 0.06, 16.0, &[1.0]);
            }
        }
        Sfx::Message => {
            b = buf(0.25);
            add_tone(&mut b, 0.0, note(79), 0.12, 0.3, 20.0, &[1.0, 0.3]);
            add_tone(&mut b, 0.08, note(86), 0.17, 0.3, 14.0, &[1.0, 0.3]);
        }
        Sfx::Pop => {
            b = buf(0.15);
            let n = (0.15 * SR) as usize;
            for i in 0..n {
                let t = i as f32 / SR;
                let f = 300.0 + 900.0 * (t / 0.15);
                b[i] += (2.0 * PI * f * t).sin() * (-t * 30.0).exp() * 0.5;
            }
        }
        Sfx::Shuffle => {
            b = buf(0.9);
            for i in 0..14 {
                let t = i as f32 * 0.055 + (rng.below(20) as f32 / 1000.0);
                add_noise(&mut b, t, 0.06, 0.6, 50.0, 0.3, &mut rng);
            }
        }
    }
    normalize(&mut b, 0.85);
    b
}

/// Trilha: violão em estilo bossa, Am7 – Dm7 – G7 – Cmaj7 – Fmaj7 – Bm7b5 – E7 – Am7.
fn music() -> Vec<f32> {
    let bpm = 96.0;
    let beat = 60.0 / bpm;
    let bars = 8;
    let total = bars as f32 * 4.0 * beat;
    let mut b = buf(total + 2.5);
    let mut rng = Rng::new(42);
    let chords: [(i32, [i32; 4]); 8] = [
        (45, [57, 60, 64, 67]), // Am7
        (50, [57, 60, 62, 65]), // Dm7
        (43, [55, 59, 62, 65]), // G7
        (48, [55, 59, 60, 64]), // Cmaj7
        (41, [57, 60, 64, 65]), // Fmaj7
        (47, [57, 59, 62, 65]), // Bm7b5
        (40, [56, 59, 62, 64]), // E7
        (45, [55, 57, 60, 64]), // Am7
    ];
    // padrão de bossa: baixo nos tempos 1 e 3, acordes sincopados
    let hits = [0.0, 1.5, 2.5, 3.5];
    let mel: [i32; 32] = [
        76, 0, 74, 72, 74, 0, 72, 69, 71, 0, 72, 74, 72, 0, 71, 67, 69, 0, 72, 76, 74, 0, 71, 69, 68, 0, 71, 74, 72, 0, 69, 0,
    ];
    for (bar, (bass, ch)) in chords.iter().enumerate() {
        let t0 = bar as f32 * 4.0 * beat;
        pluck(&mut b, t0, note(*bass), 2.0, 0.55, &mut rng);
        pluck(&mut b, t0 + 2.0 * beat, note(*bass + 7), 2.0, 0.42, &mut rng);
        for h in hits {
            for (k, n) in ch.iter().enumerate() {
                pluck(&mut b, t0 + h * beat + k as f32 * 0.012, note(*n), 1.2, 0.16, &mut rng);
            }
        }
        for q in 0..4 {
            let n = mel[bar * 4 + q];
            if n > 0 {
                pluck(&mut b, t0 + q as f32 * beat + 0.5 * beat, note(n + 12), 1.4, 0.2, &mut rng);
            }
        }
    }
    // dobra o fim sobre o começo para o loop não estalar
    let loop_len = (total * SR) as usize;
    let tail: Vec<f32> = b[loop_len..].to_vec();
    b.truncate(loop_len);
    for (i, x) in tail.iter().enumerate() {
        if i < b.len() {
            b[i] += x;
        }
    }
    // reverb simples (ecos)
    let d1 = (0.113 * SR) as usize;
    let d2 = (0.187 * SR) as usize;
    let orig = b.clone();
    for i in 0..b.len() {
        b[i] += orig[(i + b.len() - d1) % b.len()] * 0.22 + orig[(i + b.len() - d2) % b.len()] * 0.15;
    }
    normalize(&mut b, 0.7);
    b
}

impl Audio {
    pub async fn load(enabled: bool) -> Audio {
        let mut sounds = HashMap::new();
        let mut music_snd = None;
        if enabled {
            for s in ALL {
                if let Ok(snd) = load_sound_from_bytes(&wav(&synth(s))).await {
                    sounds.insert(s, snd);
                }
            }
            music_snd = load_sound_from_bytes(&wav(&music())).await.ok();
        }
        Audio { sounds, music: music_snd, music_playing: false, master: 0.8, sfx: 0.9, music_vol: 0.35, last: HashMap::new() }
    }

    pub fn play(&mut self, s: Sfx) {
        self.play_v(s, 1.0);
    }

    pub fn play_v(&mut self, s: Sfx, vol: f32) {
        let now = macroquad::time::get_time();
        // evita empilhar o mesmo som no mesmo instante
        if let Some(t) = self.last.get(&s) {
            if now - t < 0.03 {
                return;
            }
        }
        self.last.insert(s, now);
        if let Some(snd) = self.sounds.get(&s) {
            let v = (self.master * self.sfx * vol).clamp(0.0, 1.0);
            if v > 0.001 {
                play_sound(snd, PlaySoundParams { looped: false, volume: v });
            }
        }
    }

    pub fn update_music(&mut self) {
        let v = (self.master * self.music_vol).clamp(0.0, 1.0);
        if let Some(m) = &self.music {
            if v > 0.001 && !self.music_playing {
                play_sound(m, PlaySoundParams { looped: true, volume: v });
                self.music_playing = true;
            } else if v <= 0.001 && self.music_playing {
                stop_sound(m);
                self.music_playing = false;
            } else if self.music_playing {
                set_sound_volume(m, v);
            }
        }
    }
}
