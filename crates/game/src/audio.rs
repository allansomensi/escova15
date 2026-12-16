//! Sound effects and music, synthesized by `escova-sound` on background threads at startup
//! and played through macroquad's mixer.
//!
//! The effects come mixed: each is rendered at its level in the mix (a card on the cloth
//! sits well under an escova), so they play at the effects volume as they are. The
//! frequent ones come in several takes; a play picks another take than the last (or the
//! next step of a rising run) and varies its volume a little, so a deal of forty cards
//! never sounds like one sample fired forty times.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use escova_sound::{Ambience, Music, Sfx, TakeOrder};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

enum Ready {
    /// Every take of an effect, as WAV files.
    Sfx(Sfx, Vec<Vec<u8>>),
    Music(Music, Vec<u8>),
    Ambience(Ambience, Vec<u8>),
}

/// Volume of a venue's ambience at full effects volume: a faint bed under the music, felt
/// more than heard (louder, the wind and the crowds wore on players who stay on the map).
const AMBIENCE_LEVEL: f32 = 0.2;
/// Ambiences kept rendered (each is 3.5 MB): the one playing and the one before.
const AMBIENCES_KEPT: usize = 2;
/// Repeats of one effect closer than this (seconds) are merged into one.
const MERGE: f64 = 0.035;

/// The takes of one effect and the last one played.
struct Takes {
    sounds: Vec<Sound>,
    last: Option<usize>,
}

pub struct Audio {
    sfx: HashMap<Sfx, Takes>,
    music: HashMap<Music, Sound>,
    rx: Receiver<Ready>,
    /// Requested track.
    want: Option<Music>,
    /// Current volume of each track (crossfade).
    level: HashMap<Music, f32>,
    playing: HashMap<Music, bool>,
    pub sfx_vol: f32,
    pub music_vol: f32,
    /// Volume of the venues' ambience (its own setting).
    pub amb_vol: f32,
    /// Ducking (0..1) applied to music during big moments.
    duck: f32,
    /// When each effect was last played.
    last: HashMap<Sfx, f64>,
    time: f64,
    /// Picks takes and volume spreads (xorshift; no need for more).
    rng: u64,
    /// The venue's background, rendered when first wanted.
    amb: HashMap<Ambience, Sound>,
    amb_want: Option<Ambience>,
    amb_level: HashMap<Ambience, f32>,
    amb_playing: HashMap<Ambience, bool>,
    amb_rendering: Option<Ambience>,
    amb_tx: Sender<Ready>,
    /// Effects received (loaded or not) and whether the menu music was.
    sfx_received: usize,
    menu_received: bool,
    /// The menu music and every effect are ready (the loading screen waits for this; the
    /// match music may still be rendering: music waits for its track).
    pub loaded: bool,
}

/// Music bed level per track (under the UI).
fn music_level(m: Music) -> f32 {
    match m {
        Music::Menu => 0.4,
        Music::Battle => 0.35,
    }
}

/// Effects that duck the music for a moment.
fn ducks(s: Sfx) -> bool {
    matches!(s, Sfx::Escova | Sfx::Victory | Sfx::Defeat | Sfx::LevelUp | Sfx::ChestOpen | Sfx::RevealLegendary | Sfx::SetteBello | Sfx::BelloEscovado)
}

impl Audio {
    pub fn new() -> Audio {
        let (tx, rx) = channel();
        let amb_tx = tx.clone();
        // three renders run side by side: the menu music and the effects (all the loading
        // screen waits for), and the match music, only needed once a match starts
        let battle_tx = tx.clone();
        std::thread::spawn(move || {
            let battle = escova_sound::render_music(Music::Battle);
            let _ = battle_tx.send(Ready::Music(Music::Battle, escova_sound::wav_stereo(&battle)));
        });
        let sfx_tx = tx.clone();
        std::thread::spawn(move || {
            for &s in Sfx::ALL {
                let takes = escova_sound::render_sfx_takes(s).iter().map(|t| escova_sound::wav_mono(t)).collect();
                if sfx_tx.send(Ready::Sfx(s, takes)).is_err() {
                    return;
                }
            }
        });
        std::thread::spawn(move || {
            let menu = escova_sound::render_music(Music::Menu);
            let _ = tx.send(Ready::Music(Music::Menu, escova_sound::wav_stereo(&menu)));
        });
        Audio {
            sfx: HashMap::new(),
            music: HashMap::new(),
            rx,
            want: None,
            level: HashMap::new(),
            playing: HashMap::new(),
            sfx_vol: 0.85,
            music_vol: 0.6,
            amb_vol: 0.85,
            duck: 0.0,
            last: HashMap::new(),
            time: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
            amb: HashMap::new(),
            amb_want: None,
            amb_level: HashMap::new(),
            amb_playing: HashMap::new(),
            amb_rendering: None,
            amb_tx,
            sfx_received: 0,
            menu_received: false,
            loaded: false,
        }
    }

    /// Uploads rendered sounds (call once per frame from the async main loop).
    pub async fn pump(&mut self) {
        let mut got = vec![];
        for _ in 0..6 {
            match self.rx.try_recv() {
                Ok(r) => got.push(r),
                // `amb_tx` keeps the channel open: it never disconnects
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        for r in got {
            match r {
                Ready::Sfx(s, wavs) => {
                    self.sfx_received += 1;
                    let mut sounds = Vec::with_capacity(wavs.len());
                    for bytes in &wavs {
                        if let Ok(snd) = load_sound_from_bytes(bytes).await {
                            sounds.push(snd);
                        }
                    }
                    if !sounds.is_empty() {
                        self.sfx.insert(s, Takes { sounds, last: None });
                    }
                }
                Ready::Music(m, bytes) => {
                    self.menu_received |= m == Music::Menu;
                    if let Ok(snd) = load_sound_from_bytes(&bytes).await {
                        self.music.insert(m, snd);
                    }
                }
                Ready::Ambience(a, bytes) => {
                    self.amb_rendering = None;
                    // keep the one playing (or fading) and the newest
                    while self.amb.len() >= AMBIENCES_KEPT {
                        let Some(&old) = self.amb.keys().find(|k| Some(**k) != self.amb_want && self.amb_level.get(*k).is_none_or(|l| *l <= 0.0)) else { break };
                        self.amb.remove(&old);
                        self.amb_level.remove(&old);
                        self.amb_playing.remove(&old);
                    }
                    if let Ok(snd) = load_sound_from_bytes(&bytes).await {
                        self.amb.insert(a, snd);
                    }
                }
            }
        }
        // a sound that failed to load does not hold the loading screen
        if !self.loaded && self.menu_received && self.sfx_received >= Sfx::ALL.len() {
            self.loaded = true;
        }
    }

    pub fn play(&mut self, s: Sfx) {
        self.play_vol(s, 1.0);
    }

    /// Next random number in 0..1.
    fn uni(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Plays an effect at a relative volume. Repeats of the same sound within 35 ms are
    /// merged.
    pub fn play_vol(&mut self, s: Sfx, v: f32) {
        if self.sfx_vol <= 0.001 {
            return;
        }
        if ducks(s) {
            self.duck = 1.0;
        }
        let since = self.time - self.last.get(&s).copied().unwrap_or(f64::MIN);
        if since < MERGE {
            return;
        }
        self.last.insert(s, self.time);
        let r = self.uni();
        let spread = s.volume_spread();
        let jitter = if spread > 0.0 { 10f32.powf((r * 2.0 - 1.0) * spread / 20.0) } else { 1.0 };
        let r = self.uni();
        let Some(t) = self.sfx.get_mut(&s) else { return };
        let n = t.sounds.len();
        let k = match s.order() {
            // any take but the last one
            TakeOrder::Shuffle => match t.last {
                Some(last) if n > 1 => (last + 1 + (r * (n - 1) as f32) as usize % (n - 1)) % n,
                _ => (r * n as f32) as usize % n,
            },
            // the next step while the run goes on, from the bottom after a pause
            TakeOrder::Rising { reset } => match t.last {
                Some(last) if since < reset as f64 => (last + 1).min(n - 1),
                _ => 0,
            },
        };
        t.last = Some(k);
        let vol = (v * self.sfx_vol * jitter).clamp(0.0, 1.0);
        play_sound(&t.sounds[k], PlaySoundParams { looped: false, volume: vol });
    }

    /// Selects the background track (None = silence). Crossfades.
    pub fn music(&mut self, m: Option<Music>) {
        self.want = m;
    }

    /// Selects the venue's ambience (None = quiet). It is rendered the first time it is
    /// wanted (a fifth of a second, on a background thread), then fades in.
    pub fn ambience(&mut self, a: Option<Ambience>) {
        self.amb_want = a;
        if let Some(a) = a
            && !self.amb.contains_key(&a)
            && self.amb_rendering.is_none()
        {
            self.amb_rendering = Some(a);
            let tx = self.amb_tx.clone();
            std::thread::spawn(move || {
                let pcm = escova_sound::render_ambience(a);
                let _ = tx.send(Ready::Ambience(a, escova_sound::wav_stereo(&pcm)));
            });
        }
    }

    pub fn update(&mut self, dt: f32, sfx_vol: f32, music_vol: f32, amb_vol: f32) {
        self.time += dt as f64;
        self.sfx_vol = sfx_vol;
        self.music_vol = music_vol;
        self.amb_vol = amb_vol;
        self.duck = (self.duck - dt * 0.45).max(0.0);
        for m in [Music::Menu, Music::Battle] {
            let Some(snd) = self.music.get(&m) else { continue };
            let target = if self.want == Some(m) { 1.0 } else { 0.0 };
            let cur = self.level.entry(m).or_insert(0.0);
            let speed = if target > *cur { 0.7 } else { 1.2 };
            *cur = if target > *cur { (*cur + dt * speed).min(target) } else { (*cur - dt * speed).max(target) };
            let playing = self.playing.entry(m).or_insert(false);
            let vol = *cur * music_level(m) * self.music_vol * (1.0 - self.duck * 0.45);
            if *cur > 0.0 && !*playing {
                play_sound(snd, PlaySoundParams { looped: true, volume: vol });
                *playing = true;
            } else if *cur <= 0.0 && *playing {
                stop_sound(snd);
                *playing = false;
            } else if *playing {
                set_sound_volume(snd, vol);
            }
        }
        for (&a, snd) in &self.amb {
            let target = if self.amb_want == Some(a) { 1.0 } else { 0.0 };
            let cur = self.amb_level.entry(a).or_insert(0.0);
            // in slowly, out with the scene's fade
            *cur = if target > *cur { (*cur + dt * 0.5).min(target) } else { (*cur - dt * 1.5).max(target) };
            let playing = self.amb_playing.entry(a).or_insert(false);
            let vol = *cur * AMBIENCE_LEVEL * self.amb_vol * (1.0 - self.duck * 0.3);
            if *cur > 0.0 && !*playing {
                play_sound(snd, PlaySoundParams { looped: true, volume: vol });
                *playing = true;
            } else if *cur <= 0.0 && *playing {
                stop_sound(snd);
                *playing = false;
            } else if *playing {
                set_sound_volume(snd, vol);
            }
        }
    }
}
