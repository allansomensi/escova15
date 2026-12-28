//! Shared context passed to every screen, the fade between scenes, and the overlay stack
//! (dialogs drawn above any scene).

use escova_art::Icon;
use macroquad::prelude::*;

use crate::assets::{Art, ArtCache, CardTextures};
use crate::audio::Audio;
use crate::fx::Fx;
use crate::gfx::*;
use crate::online::Online;
use crate::overlays::Overlay;
use crate::progress::Reward;
use crate::save::Save;
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::{widgets, Ui, UiSound};
use escova_sound::Sfx;

pub struct Ctx {
    pub g: Gfx,
    pub ui: Ui,
    pub art: ArtCache,
    pub cards: CardTextures,
    pub audio: Audio,
    pub save: Save,
    pub online: Online,
    pub fx: Fx,
    pub overlays: Vec<Overlay>,
    /// Requested scene change.
    pub next: Option<Go>,
    /// Unix time (seconds) refreshed every frame.
    pub now: u64,
    dirty: bool,
    save_timer: f32,
    pub quit: bool,
    /// Where the coin counter is (reward flyers aim here).
    pub coins_pos: Vec2,
    /// A dialog asked the home screen to show one of its pages.
    pub goto_page: Option<crate::scenes::home::Page>,
    /// The latest quiet moment of the offline match on the table, written again on exit.
    pub suspend: Option<crate::suspend::Suspended>,
    /// The paused match was already offered when the game started.
    pub resume_offered: bool,
    /// The menu gives its guided tour when it next opens (after the tutorial's replay).
    pub guide: bool,
    /// The check for a new version.
    pub update: crate::update::Checker,
    /// A session at a table on the local network (the online session waits inside it).
    pub lan: Option<Box<crate::lan::Lan>>,
}

impl Ctx {
    pub fn new(g: Gfx, save: Save) -> Ctx {
        let update = crate::update::Checker::start(&save.updates, crate::progress::now());
        Ctx {
            g,
            ui: Ui::new(),
            art: ArtCache::new(),
            cards: CardTextures::start(crate::assets::Print::from_settings(save.settings.value_badges, save.settings.high_contrast), save.profile.deck, save.profile.spanish_decks.clone()),
            audio: Audio::new(),
            save,
            online: Online::new(),
            fx: Fx::new(),
            overlays: vec![],
            next: None,
            now: crate::progress::now(),
            dirty: false,
            save_timer: 0.0,
            quit: false,
            coins_pos: vec2(1300.0, 44.0),
            goto_page: None,
            suspend: None,
            resume_offered: false,
            guide: false,
            update,
            lan: None,
        }
    }

    /// Marks the save as changed (written within a second or two).
    pub fn mark(&mut self) {
        self.dirty = true;
    }

    pub fn flush_save(&mut self, dt: f32) {
        self.save_timer += dt;
        if self.dirty && self.save_timer > 1.5 {
            self.save_timer = 0.0;
            self.dirty = false;
            crate::save::store(&self.save);
        }
    }

    pub fn save_now(&mut self) {
        self.dirty = false;
        crate::save::store_now(&self.save);
        if let Some(s) = &self.suspend {
            crate::suspend::store_now(s);
        }
    }

    /// Forgets the paused offline match.
    pub fn drop_suspended(&mut self) {
        self.suspend = None;
        crate::suspend::clear();
    }

    pub fn go(&mut self, to: Go) {
        if self.next.is_some() {
            return;
        }
        // a paused tournament match, or one played for coins, would be given up: ask first
        if to.new_offline()
            && let Some(s) = crate::suspend::load()
        {
            use crate::i18n::{tr, trf};
            let ask = if s.mode.tournament() {
                let what = if matches!(s.mode, crate::progress::Mode::Cup(_)) { tr("cup") } else { tr("arena") };
                Some((tr("tour_paused"), trf("tour_replace_q", &[&what])))
            } else if s.out.stake > 0 {
                Some((tr("paused_match"), trf("stake_replace_q", &[&s.out.stake])))
            } else if self.save.stats.streak > 1 && s.m.begun() {
                // (giving it up ends a run of wins, as a loss would)
                Some((tr("paused_match"), trf("streak_replace_q", &[&self.save.stats.streak])))
            } else {
                None
            };
            if let Some((title, text)) = ask {
                self.push(Overlay::confirm(title, &text, crate::overlays::Action::Replace(Box::new(to))));
                return;
            }
        }
        self.next = Some(to);
    }

    pub fn push(&mut self, o: Overlay) {
        self.overlays.push(o);
    }

    pub fn sfx(&mut self, s: Sfx) {
        self.audio.play(s);
    }

    pub fn sfx_vol(&mut self, s: Sfx, v: f32) {
        self.audio.play_vol(s, v);
    }

    /// Plays the sounds requested by widgets this frame.
    pub fn flush_ui_sounds(&mut self) {
        let list = std::mem::take(&mut self.ui.sounds);
        for s in list {
            // a light tap under the finger for a button (touch feedback, if the phone has it on)
            #[cfg(target_os = "android")]
            if matches!(s, UiSound::Tap | UiSound::Toggle | UiSound::Tab) {
                crate::android::haptic();
            }
            let sfx = match s {
                UiSound::Tap => Sfx::UiTap,
                UiSound::Back => Sfx::UiBack,
                UiSound::Tab => Sfx::UiTab,
                UiSound::Toggle => Sfx::UiToggle,
            };
            self.audio.play(sfx);
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: crate::ui::ToastKind) {
        self.ui.toast(text, kind);
        if kind == crate::ui::ToastKind::Bad {
            self.audio.play(Sfx::UiError);
        } else {
            self.audio.play(Sfx::Notify);
        }
    }

    /// Shows granted rewards: coins fly to the counter, items open a popup.
    pub fn show_rewards(&mut self, title: &str, from: Vec2, rewards: Vec<Reward>) {
        for r in &rewards {
            if let Reward::Coins(n) = r {
                self.fx.fly(from, self.coins_pos, (*n as usize / 40).clamp(4, 14), Art::Coin, 40.0);
                self.audio.play(Sfx::Coin);
            }
        }
        if rewards.iter().any(|r| matches!(r, Reward::Item { .. })) {
            self.push(Overlay::rewards(title, rewards));
        }
    }

}

/// Transition between scenes: the screen dims to the table's dark wood, the scene switches,
/// then it fades back in.
pub struct Fade {
    /// 0..1 darkening, then 1..2 clearing; None = idle.
    pub t: Option<f32>,
    pub switched: bool,
}

pub const FADE_TIME: f32 = 0.24;

impl Fade {
    pub fn new() -> Fade {
        Fade { t: None, switched: false }
    }

    /// Returns true at the moment the scene should switch (screen fully dark).
    pub fn update(&mut self, dt: f32, wants: bool) -> bool {
        match self.t {
            None if wants => {
                self.t = Some(0.0);
                self.switched = false;
                false
            }
            None => false,
            Some(t) => {
                let nt = t + dt / FADE_TIME;
                if nt >= 1.0 && !self.switched {
                    self.switched = true;
                    self.t = Some(1.0);
                    return true;
                }
                self.t = if nt >= 2.0 { None } else { Some(nt) };
                false
            }
        }
    }

    pub fn draw(&self, c: &mut Ctx) {
        let Some(t) = self.t else { return };
        let k = if t < 1.0 { in_out_cubic(t) } else { 1.0 - in_out_cubic(t - 1.0) };
        if k <= 0.0 {
            return;
        }
        let (w, h) = (c.g.w, c.g.h);
        c.g.rrect(-20.0, -20.0, w + 40.0, h + 40.0, 0.0, Color::new(0.055, 0.043, 0.035, k));
    }
}

/// Draws the standard "loading" spinner.
pub fn spinner(g: &mut Gfx, cx: f32, cy: f32, r: f32, color: Color) {
    let t = g.t * 5.0;
    g.arc(cx, cy, r, r * 0.28, t, t + 4.2, alpha(color, 0.9));
}

/// Small helper to draw the version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn back_button(c: &mut Ctx, id: &str) -> bool {
    widgets::icon_button(c, id, 52.0, 50.0, 56.0, Icon::ArrowLeft, widgets::BtnStyle::Dark)
}
