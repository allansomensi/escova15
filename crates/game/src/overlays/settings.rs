//! Settings: language, volumes, display and gameplay options, rules and credits.

use escova_art::Icon;
use macroquad::prelude::*;

use super::Overlay;
use crate::app::{version, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{set_lang, tr, trf, Lang};
use crate::scenes::Go;
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, Scroll};

pub struct SettingsView {
    t: f32,
    /// Opened from the menus (offers the tutorial replay).
    home: bool,
    /// The volume each sound row had before its icon muted it (music, sounds, ambience).
    unmute: [f32; 3],
    /// The options, when they are taller than their column (larger text sizes).
    scroll: Scroll,
}

impl SettingsView {
    pub fn new() -> SettingsView {
        SettingsView { t: 0.0, home: false, unmute: [0.0; 3], scroll: Scroll::new() }
    }

    pub fn home() -> SettingsView {
        SettingsView { home: true, ..SettingsView::new() }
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
        // section, language buttons (top, height), sound, first slider, slider step
        let (sec, ly, lh, sy, vy, vstep) = if short { (26.0, 44.0, 72.0, 142.0, 180.0, 58.0) } else { (30.0, 52.0, 88.0, 180.0, 232.0, 90.0) };
        // the text size as far below the last slider (its track ends 20 under its row) as
        // the sound is below the languages
        let ty = vy + 2.0 * vstep + 20.0 + (sy - ly - lh);
        widgets::well(&mut c.g, left, 12.0);
        widgets::well(&mut c.g, right, 12.0);

        // ── language
        let ix = left.x + 26.0;
        let iw = left.w - 52.0;
        let cur = crate::i18n::lang();
        let n = Lang::ALL.len() as f32;
        let bw = (iw - 8.0 * (n - 1.0)) / n;
        // one size for every name, so the row reads evenly; where the names would have to
        // shrink much (narrow screens, larger text) the buttons keep only their flags, and
        // the name of the language under the pointer, or of the chosen one, goes by the title
        let need = Lang::ALL.iter().map(|l| c.g.measure(l.native_name(), 17.0, Style::Bold)).fold(0.0, f32::max);
        let names = need * 0.8 <= bw - 10.0;
        let fs = if need > bw - 10.0 { 17.0 * (bw - 10.0) / need } else { 17.0 };
        let mut shown = cur;
        for (i, l) in Lang::ALL.iter().enumerate() {
            let br = Rect::new(ix + i as f32 * (bw + 8.0), left.y + ly, bw, lh);
            let sel = *l == cur;
            let resp = widgets::pressable_begin(c, hid(&("lang", i)), br, true);
            crate::a11y::name(l.native_name());
            crate::a11y::role(crate::a11y::Role::Choice(sel));
            let s = c.ui.smooth(hid(&("lang-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            c.g.rrect(br.x, br.y, br.w, br.h, 8.0, hexa(0x000000, 0.18 + 0.12 * s + resp.hover_t * 0.06));
            c.g.stroke(br.x, br.y, br.w, br.h, 8.0, if sel { 1.5 } else { 1.0 }, mix(alpha(BRASS, 0.2 + resp.hover_t * 0.3), BRASS, s));
            if names {
                widgets::flag(c, l.flag(), br.x + br.w * 0.5, br.y + if short { 26.0 } else { 32.0 }, 24.0);
                let o = TextOpts::body(fs, mix(TEXT_DIM, BRASS_HI, s)).style(Style::Bold).center();
                c.g.text(l.native_name(), br.x + br.w * 0.5, br.y + if short { 54.0 } else { 66.0 }, o);
            } else {
                widgets::flag(c, l.flag(), br.x + br.w * 0.5, br.y + br.h * 0.5, ((bw - 16.0) / 1.5).min(32.0));
            }
            if resp.hovered {
                shown = *l;
            }
            widgets::pressable_end(c);
            if resp.clicked && !sel {
                set_lang(*l);
                c.save.settings.lang = Some(*l);
                c.mark();
            }
        }
        if names {
            widgets::section(c, ix, left.y + sec, tr("language"), iw);
        } else {
            let o = TextOpts::body(17.0, BRASS_HI).style(Style::Bold).right();
            let name_w = c.g.measure_o(shown.native_name(), &o);
            c.g.text(shown.native_name(), ix + iw, left.y + sec, o);
            widgets::section(c, ix, left.y + sec, tr("language"), iw - name_w - 16.0);
        }

        // ── volumes: a slider each, and the icon mutes the row (a second press brings its
        // volume back)
        widgets::section(c, ix, left.y + sy, tr("sound"), iw);
        let mut y = left.y + vy;
        let rows = [("music", Icon::MusicOn, Icon::MusicOff), ("sounds", Icon::SoundOn, Icon::SoundOff), ("ambience", Icon::Cloud, Icon::Cloud)];
        for (i, (key, icon_on, icon_off)) in rows.iter().enumerate() {
            let st = &c.save.settings;
            let v = [st.music, st.sfx, st.ambience][i];
            let on = v > 0.01;
            let ir = Rect::new(ix - 2.0, y - 20.0, 40.0, 40.0);
            let resp = widgets::pressable_begin(c, hid(&("vol-mute", i)), ir, true);
            if crate::a11y::on() {
                crate::a11y::name(&trf("a11y_sound_on", &[&tr(key)]));
                crate::a11y::role(crate::a11y::Role::Switch(on));
            }
            let icon = if on { *icon_on } else { *icon_off };
            c.g.rrect(ir.x, ir.y, ir.w, ir.h, 8.0, hexa(0x000000, resp.hover_t * 0.18));
            c.art.draw_fit(&mut c.g, Art::Icon(icon), ix + 18.0, y, 30.0, alpha(BRASS, if on { 1.0 } else { 0.4 }));
            if !on && i == 2 {
                // the weather of the venues has no muted drawing of its own: a stroke across it
                c.g.rrect_rot(ix + 18.0, y, 38.0, 3.0, 1.5, -0.8, BRASS);
            }
            widgets::pressable_end(c);
            let value = if on { format!("{}%", (v * 100.0).round()) } else { tr("off").to_string() };
            let vw = c.g.measure(&value, 17.0, Style::Bold);
            let fs = c.g.fit(tr(key), 19.0, Style::Bold, iw - 48.0 - vw - 12.0);
            c.g.text(tr(key), ix + 48.0, y - 16.0, TextOpts::body(fs, TEXT).style(Style::Bold).left());
            c.g.text(&value, ix + iw, y - 16.0, TextOpts::body(17.0, TEXT_DIM).right());
            let mut val = v;
            let mut changed = widgets::slider(c, ("vol", i), Rect::new(ix + 48.0, y + 10.0, iw - 52.0, 10.0), &mut val);
            crate::a11y::name(tr(key));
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
        let gr = if short { Rect::new(jx, right.y + 46.0, jw, 42.0) } else { Rect::new(jx, right.y + 52.0, jw, 48.0) };
        if let Some(i) = widgets::segmented(c, "graphics", gr, &labels, cur) {
            c.save.settings.graphics = Some(i as u8);
            c.mark();
        }
        // what the chosen level does
        let desc = tr(["gfx_low_desc", "gfx_medium_desc", "gfx_high_desc", "gfx_ultra_desc"][cur.min(3)]);
        // (a phone's short screen sets every line a little tighter)
        let lead = if short { 1.2 } else { 1.3 };
        let (ds, lines) = c.g.fit_lines(desc, 15.0, Style::Regular, jw, 3);
        let dstep = crate::gfx::text::scaled(&c.g, ds) * lead;
        let dy = gr.y + gr.h + if short { 6.0 } else { 8.0 } + dstep * 0.5;
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, jx, dy + i as f32 * dstep, TextOpts::body(ds, TEXT_DIM).style(Style::Regular).left());
        }
        let below = dy + (lines.len() as f32 - 0.5) * dstep;

        // ── toggles (a phone's short screen leaves out their heading)
        let top = if short {
            below + 8.0
        } else {
            widgets::section(c, jx, below + 24.0, tr("options"), jw);
            below + 38.0
        };
        // a phone is always in full screen
        let first = usize::from(crate::touch::on());
        // each row as tall as its name and its hint need: a hint too long for one line takes
        // two rather than shrinking, the space between the rows gives way first, and the
        // rows scroll when they no longer fit the column (the larger text sizes)
        let name_h = crate::gfx::text::scaled(&c.g, 19.0) * (lead - 0.05);
        let toggles: [(&str, &str); 7] = [
            ("fullscreen", "fullscreen_hint"),
            ("antialias", "antialias_hint"),
            ("value_badges", "value_badges_hint"),
            ("high_contrast", "high_contrast_hint"),
            ("reduce_motion", "reduce_motion_hint"),
            ("offline_timer", "offline_timer_hint"),
            ("confirm_exit", "confirm_exit_hint"),
        ];
        let view = Rect::new(jx - 8.0, top, jw + 16.0, right.y + right.h - 8.0 - top);
        let mut rows: Vec<(usize, f32, f32, Vec<String>)> = toggles
            .iter()
            .enumerate()
            .skip(first)
            .map(|(i, (_, hint))| {
                let (hs, lines) = c.g.fit_lines(tr(hint), 16.0, Style::Regular, jw - 90.0, 2);
                let h = name_h + lines.len() as f32 * crate::gfx::text::scaled(&c.g, hs) * lead;
                (i, h, hs, lines)
            })
            .collect();
        let text_h: f32 = rows.iter().map(|r| r.1).sum();
        let (lo, hi) = if short { (4.0, 8.0) } else { (3.0, 12.0) };
        let pad = ((view.h - text_h) / (2.0 * rows.len().max(1) as f32)).clamp(lo, hi);
        for r in &mut rows {
            r.1 += pad * 2.0;
        }
        let content: f32 = rows.iter().map(|r| r.1).sum();
        self.scroll.update(&mut c.ui, view, content, true);
        c.g.push_clip(view.x, view.y, view.w, view.h);
        let mut y = view.y - self.scroll.off;
        let print = |s: &crate::save::Settings| crate::assets::Print::from_settings(s.value_badges, s.high_contrast);
        for (n, (i, rh, hs, lines)) in rows.iter().enumerate() {
            let (i, row_y) = (*i, y);
            y += rh;
            let mid = row_y + rh * 0.5;
            // (a row out of view is neither drawn nor pressed)
            if row_y + rh < view.y || row_y > view.y + view.h {
                continue;
            }
            let mut v = match i {
                0 => c.save.settings.fullscreen,
                1 => c.save.settings.antialias,
                2 => c.save.settings.value_badges || c.save.settings.high_contrast,
                3 => c.save.settings.high_contrast,
                4 => c.save.settings.reduce_motion,
                5 => c.save.settings.offline_timer,
                _ => c.save.settings.confirm_exit,
            };
            let key = toggles[i].0;
            let fs = c.g.fit(tr(key), 19.0, Style::Bold, jw - 90.0);
            c.g.text(tr(key), jx, row_y + pad + name_h * 0.5, TextOpts::body(fs, TEXT).style(Style::Bold).left());
            let step = crate::gfx::text::scaled(&c.g, *hs) * lead;
            for (k, l) in lines.iter().enumerate() {
                c.g.text(l, jx, row_y + pad + name_h + (k as f32 + 0.5) * step, TextOpts::body(*hs, TEXT_DIM).style(Style::Regular).left());
            }
            let pressable = (view.y..view.y + view.h).contains(&mid);
            let flipped = pressable && widgets::toggle(c, ("toggle", i), jx + jw - 32.0, mid, &mut v);
            if pressable {
                crate::a11y::name(tr(key));
            }
            if flipped {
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
                    5 => c.save.settings.offline_timer = v,
                    _ => c.save.settings.confirm_exit = v,
                }
                c.mark();
            }
            if n + 1 < rows.len() {
                widgets::separator(&mut c.g, jx, row_y + rh, jw);
            }
        }
        c.g.pop_clip();
        self.scroll.hints(&mut c.g, view, [hexa(0x1b1713, 0.95), hexa(0x17130f, 0.95)], -2.0);

        // ── bottom row
        let by = r.y + r.h - bh - 4.0;
        let n = if self.home { 5 } else { 4 };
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
        if widgets::button(c, "set-feedback", at(2), Btn::new(tr("feedback_btn")).icon(Icon::Chat).size(17.0)) {
            c.push(Overlay::feedback());
        }
        if widgets::button(c, "set-credits", at(3), Btn::new(tr("credits")).icon(Icon::Info).size(17.0)) {
            let text = format!("{}\n\n{} {}", tr("credits_text"), tr("version"), version());
            c.push(Overlay::info(tr("credits"), &text));
        }
        let mut leave = false;
        if self.home && widgets::button(c, "set-tut", at(4), Btn::new(tr("replay_tutorial")).icon(Icon::Hand).size(17.0)) {
            c.guide = true;
            c.go(Go::Tutorial);
            leave = true;
        }
        // (a phone's small screen: a size up, to stay readable)
        let vs = if short { 15.0 } else { 14.0 };
        c.g.text(&format!("v{}", version()), r.x + r.w + 18.0, r.y + r.h + 12.0, TextOpts::body(vs, TEXT_FAINT).right());
        // a newer release (builds outside the Store): a link to its page under the version
        if let Some((v, url)) = c.save.updates.newer().map(|(v, u)| (v.to_string(), u.to_string())) {
            let label = trf("update_available", &[&format!("v{v}")]);
            let tw = c.g.measure(&label, vs, Style::Bold);
            let vw = c.g.measure(&format!("v{}", version()), vs, Style::Bold);
            let lr = Rect::new(r.x + r.w + 18.0 - vw - 18.0 - tw, r.y + r.h + 1.0, tw, 22.0);
            let resp = widgets::pressable_begin(c, crate::ui::hid(&"set-update"), lr, true);
            let col = mix(BRASS, BRASS_HI, resp.hover_t);
            c.g.text(&label, lr.x + lr.w, lr.y + 11.0, TextOpts::body(vs, col).right());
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
