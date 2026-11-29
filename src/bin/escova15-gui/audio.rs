//! Reprodução dos efeitos e da música (sintetizados em `escova15::synth`).

use std::collections::HashMap;

pub use escova15::synth::Sfx;
use escova15::synth::{music, sfx, wav};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    music: Option<Sound>,
    music_playing: bool,
    pub master: f32,
    pub sfx: f32,
    pub music_vol: f32,
    last: HashMap<Sfx, f64>,
    /// Volume atual da música (suavizado, para abaixar durante a partida).
    cur: f32,
    pub duck: bool,
}

impl Audio {
    pub async fn load(enabled: bool) -> Audio {
        let mut sounds = HashMap::new();
        let mut music_snd = None;
        if enabled {
            for s in Sfx::ALL {
                if let Ok(snd) = load_sound_from_bytes(&wav(&sfx(s), None)).await {
                    sounds.insert(s, snd);
                }
            }
            let (l, r) = music();
            music_snd = load_sound_from_bytes(&wav(&l, Some(&r))).await.ok();
        }
        Audio { sounds, music: music_snd, music_playing: false, master: 0.8, sfx: 0.9, music_vol: 0.35, last: HashMap::new(), cur: 0.0, duck: false }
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

    /// Mantém a música tocando no volume certo (mais baixa durante a partida).
    pub fn update_music(&mut self, dt: f32) {
        let target = (self.master * self.music_vol * if self.duck { 0.6 } else { 1.0 }).clamp(0.0, 1.0);
        self.cur += (target - self.cur) * (dt * 3.0).min(1.0);
        if (target - self.cur).abs() < 0.002 {
            self.cur = target;
        }
        if let Some(m) = &self.music {
            if target > 0.001 && !self.music_playing {
                play_sound(m, PlaySoundParams { looped: true, volume: self.cur.max(0.01) });
                self.music_playing = true;
            } else if target <= 0.001 && self.cur <= 0.002 && self.music_playing {
                stop_sound(m);
                self.music_playing = false;
            } else if self.music_playing {
                set_sound_volume(m, self.cur);
            }
        }
    }
}
