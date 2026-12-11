//! Settings: language, volumes, display and gameplay options, rules and credits.

use escova_art::Icon;
use macroquad::prelude::*;

use super::Overlay;
use crate::app::{version, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{set_lang, tr, trf, Lang};
use crate::scenes::Go;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn};

pub struct SettingsView {
    t: f32,
    /// Opened from the menus (offers the tutorial replay).
    home: bool,
    /// The volume each sound row had before its icon muted it (music, sounds, ambience).
    unmute: [f32; 3],
}

impl SettingsView {
    pub fn new() -> SettingsView {
        SettingsView { t: 0.0, home: false, unmute: [0.0; 3] }
    }

    pub fn home() -> SettingsView {
        SettingsView { t: 0.0, home: true, unmute: [0.0; 3] }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        // a phone's short screen: wider, lower and tighter
        let short = c.g.compact();
        let (w, h) = if short { ((c.g.w - 80.0).clamp(1000.0, 1180.0), 592.0) } else { (1000.0, 820.0) };
        let (r, close) = widgets::modal(c, "settings", w, h, tr("settings"), self.t);
        widgets::modal_begin(c, self.t);
        let gap = 28.0;
        let col_w = (r.w - gap) * 0.5;
        let (foot, bh) = if short { (78.0, 58.0) } else { (100.0, 62.0) };
        let left_h = r.h - foot;
        let left = Rect::new(r.x, r.y, col_w, left_h);
        let right = Rect::new(r.x + col_w + gap, r.y, col_w, r.h - foot);
        // section, language buttons (top, height), sound, first slider, slider step, text size
        let (sec, ly, lh, sy, vy, vstep, ty) =
            if short { (26.0, 44.0, 72.0, 142.0, 180.0, 58.0, 344.0) } else { (30.0, 52.0, 88.0, 176.0, 226.0, 84.0, left_h - 100.0) };
        widgets::well(&mut c.g, left, 12.0);
        widgets::well(&mut c.g, right, 12.0);

        // ── language
        let ix = left.x + 26.0;
        let iw = left.w - 52.0;
        widgets::section(c, ix, left.y + sec, tr("language"), iw);
        let cur = crate::i18n::lang();
        let n = Lang::ALL.len() as f32;
        let bw = (iw - 8.0 * (n - 1.0)) / n;
        // one size for every name, so the row reads evenly
        let fs = Lang::ALL.iter().map(|l| c.g.fit(l.native_name(), 17.0, Style::Bold, bw - 10.0)).fold(17.0, f32::min);
        for (i, l) in Lang::ALL.iter().enumerate() {
            let br = Rect::new(ix + i as f32 * (bw + 8.0), left.y + ly, bw, lh);
            let sel = *l == cur;
            let resp = widgets::pressable_begin(c, hid(&("lang", i)), br, true);
            let s = c.ui.smooth(hid(&("lang-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            c.g.rrect(br.x, br.y, br.w, br.h, 8.0, hexa(0x000000, 0.18 + 0.12 * s + resp.hover_t * 0.06));
            c.g.stroke(br.x, br.y, br.w, br.h, 8.0, if sel { 1.5 } else { 1.0 }, mix(alpha(BRASS, 0.2 + resp.hover_t * 0.3), BRASS, s));
            widgets::flag(c, l.flag(), br.x + br.w * 0.5, br.y + if short { 26.0 } else { 32.0 }, 24.0);
            let name = l.native_name();
            c.g.text(name, br.x + br.w * 0.5, br.y + if short { 54.0 } else { 66.0 }, TextOpts::body(fs, mix(TEXT_DIM, BRASS_HI, s)).style(Style::Bold).center());
            widgets::pressable_end(c);
            if resp.clicked && !sel {
                set_lang(*l);
                c.save.settings.lang = Some(*l);
                c.mark();
            }
        }

        // ── volumes: a slider each, and the icon mutes the row (a second press brings its
        // volume back)
        widgets::section(c, ix, left.y + sy, tr("sound"), iw);
        let mut y = left.y + vy;
        let rows = [("music", Icon::MusicOn, Icon::MusicOff), ("sounds", Icon::SoundOn, Icon::SoundOff), ("ambience", Icon::Globe, Icon::Globe)];
        for (i, (key, icon_on, icon_off)) in rows.iter().enumerate() {
            let st = &c.save.settings;
            let v = [st.music, st.sfx, st.ambience][i];
            let on = v > 0.01;
            let ir = Rect::new(ix - 2.0, y - 20.0, 40.0, 40.0);
            let resp = widgets::pressable_begin(c, hid(&("vol-mute", i)), ir, true);
            let icon = if on { *icon_on } else { *icon_off };
            c.g.rrect(ir.x, ir.y, ir.w, ir.h, 8.0, hexa(0x000000, resp.hover_t * 0.18));
            c.art.draw_fit(&mut c.g, Art::Icon(icon), ix + 18.0, y, 30.0, alpha(BRASS, if on { 1.0 } else { 0.4 }));
            if !on && i == 2 {
                // the globe has no muted drawing of its own: a stroke across it
                c.g.rrect_rot(ix + 18.0, y, 38.0, 3.0, 1.5, -0.8, BRASS);
            }
            widgets::pressable_end(c);
            c.g.text(tr(key), ix + 48.0, y - 16.0, TextOpts::body(19.0, TEXT).style(Style::Bold).left());
            c.g.text(&if on { format!("{}%", (v * 100.0).round()) } else { tr("off").to_string() }, ix + iw, y - 16.0, TextOpts::body(17.0, TEXT_DIM).right());
            let mut val = v;
            let mut changed = widgets::slider(c, ("vol", i), Rect::new(ix + 48.0, y + 10.0, iw - 52.0, 10.0), &mut val);
            if resp.clicked {
                c.ui.sound(crate::ui::UiSound::Tap);
                if on {
                    self.unmute[i] = v;
                    val = 0.0;
                } else {
                    val = if self.unmute[i] > 0.01 { self.unmute[i] } else { 0.6 };
                }
                changed = true;
            }
            if changed {
                let st = &mut c.save.settings;
                *[&mut st.music, &mut st.sfx, &mut st.ambience][i] = val;
                c.mark();
            }
            y += vstep;
        }

        // ── text size
        let y = left.y + ty;
        widgets::section(c, ix, y, tr("text_size"), iw);
        let labels = [tr("text_normal"), tr("text_large"), tr("text_larger")];
        let cur = c.save.settings.text_size.min(2) as usize;
        if let Some(i) = widgets::segmented(c, "text-size", Rect::new(ix, y + if short { 20.0 } else { 30.0 }, iw, if short { 42.0 } else { 50.0 }), &labels, cur) {
            c.save.settings.text_size = i as u8;
            c.g.text_scale = crate::save::text_scale(i as u8);
            c.mark();
        }

        // ── graphics: how finely things are drawn and how many frames a second (see
        // `save::graphics`)
        let jx = right.x + 26.0;
        let jw = right.w - 52.0;
        widgets::section(c, jx, right.y + sec, tr("graphics"), jw);
        let labels = [tr("gfx_low"), tr("gfx_medium"), tr("gfx_high"), tr("gfx_ultra")];
        let cur = crate::save::graphics(&c.save.settings) as usize;
        let gr = if short { Rect::new(jx, right.y + 46.0, jw, 42.0) } else { Rect::new(jx, right.y + 58.0, jw, 48.0) };
        if let Some(i) = widgets::segmented(c, "graphics", gr, &labels, cur) {
            c.save.settings.graphics = Some(i as u8);
            c.mark();
        }

        // ── toggles (a phone's short screen leaves out their heading)
        if !short {
            widgets::section(c, jx, right.y + 140.0, tr("options"), jw);
        }
        // a phone is always in full screen
        let first = usize::from(crate::touch::on());
        let (y0, step) = if short { (130.0, 60.0) } else { (196.0, 72.0) };
        // (a phone's short screen has no room to spare above them)
        let mut y = right.y + y0 + if short { 0.0 } else { first as f32 * step * 0.5 };
        let toggles: [(&str, &str); 6] = [
            ("fullscreen", "fullscreen_hint"),
            ("antialias", "antialias_hint"),
            ("value_badges", "value_badges_hint"),
            ("high_contrast", "high_contrast_hint"),
            ("reduce_motion", "reduce_motion_hint"),
            ("offline_timer", "offline_timer_hint"),
        ];
        let print = |s: &crate::save::Settings| crate::assets::Print::from_settings(s.value_badges, s.high_contrast);
        for (i, (key, hint)) in toggles.iter().enumerate().skip(first) {
            let mut v = match i {
                0 => c.save.settings.fullscreen,
                1 => c.save.settings.antialias,
                2 => c.save.settings.value_badges || c.save.settings.high_contrast,
                3 => c.save.settings.high_contrast,
                4 => c.save.settings.reduce_motion,
                _ => c.save.settings.offline_timer,
            };
            c.g.text(tr(key), jx, y - 12.0, TextOpts::body(19.0, TEXT).style(Style::Bold).left());
            let hs = c.g.fit(tr(hint), 16.0, Style::Regular, jw - 90.0);
            c.g.text(tr(hint), jx, y + 14.0, TextOpts::body(hs, TEXT_DIM).style(Style::Regular).left());
            if widgets::toggle(c, ("toggle", i), jx + jw - 32.0, y, &mut v) {
                match i {
                    0 => {
                        c.save.settings.fullscreen = v;
                        crate::screen::set_fullscreen(v);
                    }
                    // the window's multisampling is chosen when it opens: the next start
                    1 => c.save.settings.antialias = v,
                    2 => {
                        c.save.settings.value_badges = v;
                        // high contrast keeps the numbers
                        c.save.settings.high_contrast &= v;
                        c.g.contrast = c.save.settings.high_contrast;
                        c.cards.set_print(print(&c.save.settings));
                    }
                    3 => {
                        c.save.settings.high_contrast = v;
                        c.g.contrast = v;
                        c.cards.set_print(print(&c.save.settings));
                    }
                    4 => {
                        c.save.settings.reduce_motion = v;
                        c.fx.reduce_motion = v;
                    }
                    _ => c.save.settings.offline_timer = v,
                }
                c.mark();
            }
            if i < toggles.len() - 1 {
                widgets::separator(&mut c.g, jx, y + if short { 30.0 } else { 36.0 }, jw);
            }
            y += step;
        }

        // ── bottom row
        let by = r.y + r.h - bh - 4.0;
        let n = if self.home { 4 } else { 3 };
        let gap = 16.0;
        let bw = ((r.w - (n - 1) as f32 * gap) / n as f32).min(250.0);
        let x0 = r.x + r.w * 0.5 - (n as f32 * bw + (n - 1) as f32 * gap) * 0.5;
        let at = |i: usize| Rect::new(x0 + i as f32 * (bw + gap), by, bw, bh);
        if widgets::button(c, "set-how", at(0), Btn::new(tr("how_to_play")).icon(Icon::Book).size(17.0)) {
            c.push(Overlay::info(tr("how_to_play"), &crate::i18n::rules_text()));
        }
        if widgets::button(c, "set-cloud", at(1), Btn::new(tr("account")).icon(Icon::User).size(17.0)) {
            c.push(Overlay::cloud());
        }
        if widgets::button(c, "set-credits", at(2), Btn::new(tr("credits")).icon(Icon::Info).size(17.0)) {
            let text = format!("{}\n\n{} {}", tr("credits_text"), tr("version"), version());
            c.push(Overlay::info(tr("credits"), &text));
        }
        let mut leave = false;
        if self.home && widgets::button(c, "set-tut", at(3), Btn::new(tr("replay_tutorial")).icon(Icon::Hand).size(17.0)) {
            c.go(Go::Tutorial);
            leave = true;
        }
        c.g.text(&format!("v{}", version()), r.x + r.w + 18.0, r.y + r.h + 12.0, TextOpts::body(14.0, TEXT_FAINT).right());
        // a newer release (builds outside the Store): a link to its page under the version
        if let Some((v, url)) = c.save.updates.newer().map(|(v, u)| (v.to_string(), u.to_string())) {
            let label = trf("update_available", &[&format!("v{v}")]);
            let tw = c.g.measure(&label, 14.0, Style::Bold);
            let vw = c.g.measure(&format!("v{}", version()), 14.0, Style::Bold);
            let lr = Rect::new(r.x + r.w + 18.0 - vw - 18.0 - tw, r.y + r.h + 1.0, tw, 22.0);
            let resp = widgets::pressable_begin(c, crate::ui::hid(&"set-update"), lr, true);
            let col = mix(BRASS, BRASS_HI, resp.hover_t);
            c.g.text(&label, lr.x + lr.w, lr.y + 11.0, TextOpts::body(14.0, col).right());
            c.g.rrect(lr.x, lr.y + 20.0, lr.w, 1.0, 0.0, alpha(col, 0.6));
            widgets::pressable_end(c);
            if resp.clicked {
                crate::update::open_url(&url);
            }
        }
        widgets::modal_end(c);
        !(close || leave)
    }
}
