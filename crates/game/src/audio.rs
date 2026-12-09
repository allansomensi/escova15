//! Sound effects and music, synthesized by `escova-sound` on a background thread at startup
//! and played through macroquad's mixer.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

use escova_sound::{Music, Sfx};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

enum Ready {
    Sfx(Sfx, Vec<u8>),
    Music(Music, Vec<u8>),
}

pub struct Audio {
    sfx: HashMap<Sfx, Sound>,
    music: HashMap<Music, Sound>,
    rx: Option<Receiver<Ready>>,
    /// Requested track.
    want: Option<Music>,
    /// Current volume of each track (crossfade).
    level: HashMap<Music, f32>,
    playing: HashMap<Music, bool>,
    pub sfx_vol: f32,
    pub music_vol: f32,
    /// Ducking (0..1) applied to music during big moments.
    duck: f32,
    last: HashMap<Sfx, f64>,
    time: f64,
    /// The menu music and every effect are ready (the loading screen waits for this; the
    /// match music may still be rendering: music waits for its track).
    pub loaded: bool,
}

/// Per-sound mix level (every effect is rendered at the same peak; this sets the balance).
fn mix(s: Sfx) -> f32 {
    use Sfx::*;
    match s {
        UiTap | UiToggle => 0.55,
        UiBack | UiTab | UiError => 0.5,
        CardDeal | CardSelect => 0.55,
        CardFlip => 0.6,
        CardPlace | Capture | PointWon => 0.75,
        CardDeselect | ScoreTick => 0.5,
        Escova | SetteBello => 1.0,
        InitialEscova => 0.95,
        YourTurn => 0.7,
        RoundEnd | Countdown => 0.8,
        TimerTick => 0.6,
        TimerWarn => 0.75,
        Victory => 1.0,
        Defeat => 0.75,
        TrophyUp => 0.8,
        TrophyDown => 0.7,
        Coin => 0.6,
        Gem => 0.65,
        XpGain => 0.55,
        LevelUp => 1.0,
        Star => 0.7,
        Purchase | Claim => 0.8,
        Unlock => 0.85,
        ChestLand => 0.8,
        ChestShake => 0.7,
        ChestOpen => 1.0,
        RevealCommon => 0.7,
        RevealRare => 0.6,
        RevealEpic => 0.9,
        RevealLegendary => 1.0,
        MatchFound => 0.85,
        Notify | Whoosh => 0.6,
        ChatPop => 0.7,
    }
}

/// Music bed level per track (under the UI).
fn music_level(m: Music) -> f32 {
    match m {
        Music::Menu => 0.4,
        Music::Battle => 0.35,
    }
}

impl Audio {
    pub fn new() -> Audio {
        let (tx, rx) = channel();
        // the match music is only needed once a match starts: it renders on its own thread
        // while the menu music and the effects (all the loading screen waits for) render
        let battle_tx = tx.clone();
        std::thread::spawn(move || {
            let battle = escova_sound::render_music(Music::Battle);
            let _ = battle_tx.send(Ready::Music(Music::Battle, escova_sound::wav_stereo(&battle)));
        });
        std::thread::spawn(move || {
            // music first for the menu, then the effects
            let menu = escova_sound::render_music(Music::Menu);
            let _ = tx.send(Ready::Music(Music::Menu, escova_sound::wav_stereo(&menu)));
            for &s in Sfx::ALL {
                let pcm = escova_sound::render_sfx(s);
                if tx.send(Ready::Sfx(s, escova_sound::wav_mono(&pcm))).is_err() {
                    return;
                }
            }
        });
        Audio {
            sfx: HashMap::new(),
            music: HashMap::new(),
            rx: Some(rx),
            want: None,
            level: HashMap::new(),
            playing: HashMap::new(),
            sfx_vol: 0.85,
            music_vol: 0.6,
            duck: 0.0,
            last: HashMap::new(),
            time: 0.0,
            loaded: false,
        }
    }

    /// Uploads rendered sounds (call once per frame from the async main loop).
    pub async fn pump(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut got = vec![];
        for _ in 0..6 {
            match rx.try_recv() {
                Ok(r) => got.push(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.loaded = true;
                    break;
                }
            }
        }
        for r in got {
            match r {
                Ready::Sfx(s, bytes) => {
                    if let Ok(snd) = load_sound_from_bytes(&bytes).await {
                        self.sfx.insert(s, snd);
                    }
                }
                Ready::Music(m, bytes) => {
                    if let Ok(snd) = load_sound_from_bytes(&bytes).await {
                        self.music.insert(m, snd);
                    }
                }
            }
        }
        if !self.loaded && self.music.contains_key(&Music::Menu) && self.sfx.len() >= Sfx::ALL.len() {
            self.loaded = true;
        }
    }

    pub fn play(&mut self, s: Sfx) {
        self.play_vol(s, 1.0);
    }

    /// Plays an effect at a relative volume. Repeats of the same sound within 35 ms are
    /// merged.
    pub fn play_vol(&mut self, s: Sfx, v: f32) {
        if self.sfx_vol <= 0.001 {
            return;
        }
        let last = self.last.get(&s).copied().unwrap_or(-1.0);
        if self.time - last < 0.035 {
            return;
        }
        self.last.insert(s, self.time);
        if let Some(snd) = self.sfx.get(&s) {
            let vol = (mix(s) * v * self.sfx_vol).clamp(0.0, 1.0);
            play_sound(snd, PlaySoundParams { looped: false, volume: vol });
        }
        if matches!(s, Sfx::Escova | Sfx::Victory | Sfx::Defeat | Sfx::LevelUp | Sfx::ChestOpen | Sfx::RevealLegendary | Sfx::SetteBello) {
            self.duck = 1.0;
        }
    }

    /// Selects the background track (None = silence). Crossfades.
    pub fn music(&mut self, m: Option<Music>) {
        self.want = m;
    }

    pub fn update(&mut self, dt: f32, sfx_vol: f32, music_vol: f32) {
        self.time += dt as f64;
        self.sfx_vol = sfx_vol;
        self.music_vol = music_vol;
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
    }
}
