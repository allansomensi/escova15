//! First launch, at the table: language, how the game is easiest to see, name and country,
//! avatar; then the tutorial.

use escova_art::Icon;
use escova_core::protocol::{sanitize_name, Look, NAME_MAX};
use escova_sound::Sfx;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, Item, Kind, TABLES};
use crate::gfx::*;
use crate::i18n::{set_lang, tr, Lang};
use crate::overlays::{Overlay, ProfileView};
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, ToastKind};


const NAME_FIELD: &str = "ob-name";

/// The steps after the language (0); the avatar is the last.
const COMFORT: usize = 1;
const PROFILE: usize = 2;
const STEPS: usize = 4;

pub struct Onboard {
    step: usize,
    st: f32,
    t: f32,
    name: String,
    /// Seconds until the language step moves on by itself (after a language is picked).
    advance: Option<f32>,
}

impl Onboard {
    pub fn new(c: &mut Ctx) -> Onboard {
        if c.save.settings.lang.is_none() {
            let l = Lang::from_system();
            set_lang(l);
        }
        if c.save.profile.country.is_empty() {
            c.save.profile.country = Lang::system_country();
        }
        let name = c.save.profile.name.clone();
        Onboard { step: crate::debug::step().min(STEPS - 1), st: 0.0, t: 0.0, name, advance: None }
    }

    fn next(&mut self, c: &mut Ctx) {
        self.step += 1;
        self.st = 0.0;
        c.sfx(Sfx::Whoosh);
        if self.step == PROFILE {
            // ready to type the name
            c.ui.focus(hid(&("field", NAME_FIELD)));
        }
    }

    pub fn update(&mut self, c: &mut Ctx) {
        let dt = c.g.dt;
        self.t += dt;
        self.st += dt;
        if let Some(left) = self.advance.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.advance = None;
                self.next(c);
            }
        }
        let (w, h) = (c.g.w, c.g.h);
        c.g.backdrop(hex(0x3a281c), hex(0x100b08), hexa(0xffffff, 0.06));
        // the table
        let def = &TABLES[0];
        // a phone's short screen: the logo, the table and every step tighter, so the step's
        // button stays on the screen
        let short = c.g.compact();
        let tr_ = if short {
            let tw = (w - 40.0).min(1200.0);
            Rect::new(w * 0.5 - tw * 0.5, 86.0, tw, h - 100.0)
        } else {
            Rect::new(w * 0.5 - 600.0, 170.0, 1200.0, h - 230.0)
        };
        c.g.soft_rect(tr_.x - 4.0, tr_.y + 14.0, tr_.w + 8.0, tr_.h, 80.0, 36.0, hexa(0x000000, 0.6));
        c.g.rrect(tr_.x, tr_.y, tr_.w, tr_.h, 80.0, Fill::v(lighten(def.rail, 0.14), darken(def.rail, 0.25)));
        c.g.stroke(tr_.x + 12.0, tr_.y + 12.0, tr_.w - 24.0, tr_.h - 24.0, 70.0, 1.2, alpha(BRASS, 0.65));
        c.g.felt_round(tr_.x + 24.0, tr_.y + 24.0, tr_.w - 48.0, tr_.h - 48.0, 58.0, &def.felt);
        if short {
            c.art.draw(&mut c.g, Art::Logo, w * 0.5, 44.0, 70.0, WHITE);
        } else {
            c.art.draw(&mut c.g, Art::Logo, w * 0.5, 88.0, 96.0, WHITE);
        }
        // the step's question
        let (title, sub) = match self.step {
            0 => (tr("onboard_hi"), tr("onboard_hi_sub")),
            COMFORT => (tr("onboard_comfort"), tr("onboard_comfort_sub")),
            PROFILE => (tr("onboard_name"), tr("onboard_name_sub")),
            _ => (tr("onboard_avatar"), tr("onboard_avatar_sub")),
        };
        let enter = out_cubic(self.st / 0.35);
        c.g.push_alpha(enter);
        c.g.push_offset(0.0, (1.0 - enter) * 12.0);
        let (ty, ts, oy, sy, py, pb) = if short { (62.0, 36.0, 94.0, 120.0, 150.0, 190.0) } else { (86.0, 40.0, 122.0, 152.0, 210.0, 260.0) };
        c.g.text(title, w * 0.5, tr_.y + ty, TextOpts::title(ts));
        widgets::ornament(&mut c.g, w * 0.5, tr_.y + oy, 220.0, alpha(BRASS, 0.7));
        c.g.text(sub, w * 0.5, tr_.y + sy, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        let pw = (tr_.w - 60.0).min(1000.0);
        let panel = Rect::new(w * 0.5 - pw * 0.5, tr_.y + py, pw, tr_.h - pb);
        match self.step {
            0 => self.language(c, panel),
            COMFORT => self.comfort(c, panel),
            PROFILE => self.profile(c, panel),
            _ => self.avatar(c, panel),
        }
        c.g.pop();
        c.g.pop();
        // step marks
        for i in 0..STEPS {
            let x = w * 0.5 + (i as f32 - (STEPS - 1) as f32 * 0.5) * 26.0;
            let y = tr_.y + tr_.h - if short { 28.0 } else { 46.0 };
            if i == self.step {
                c.g.rrect_rot(x, y, 10.0, 10.0, 1.0, std::f32::consts::FRAC_PI_4, BRASS_HI);
            } else {
                c.g.stroke_rot(x, y, 8.0, 8.0, 1.0, std::f32::consts::FRAC_PI_4, 1.0, alpha(BRASS, 0.6));
            }
        }
    }

    fn language(&mut self, c: &mut Ctx, r: Rect) {
        let cur = crate::i18n::lang();
        let n = Lang::ALL.len() as f32;
        let gap = 22.0;
        let bw = ((r.w - gap * (n - 1.0)) / n).min(220.0);
        let x0 = r.x + r.w * 0.5 - (n * bw + (n - 1.0) * gap) * 0.5;
        // the tiles and a word that the choice is not for good, together a little above the
        // middle of the felt left under the question (no button below them)
        let short = c.g.compact();
        let (th, fy, fsz, ny, note) = if short { (150.0, 58.0, 48.0, 116.0, 34.0) } else { (170.0, 66.0, 52.0, 132.0, 44.0) };
        let later = tr("onboard_lang_later");
        let (ls, lines) = c.g.fit_lines(later, 18.0, Style::Italic, r.w - 80.0, 2);
        let lstep = crate::gfx::text::scaled(&c.g, ls) * 1.3;
        let block = th + note + lstep * lines.len() as f32;
        let top = (r.h - block).max(0.0) * 0.42;
        let ly = r.y + top + th + note;
        for (k, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + r.w * 0.5, ly + k as f32 * lstep, TextOpts::body(ls, TEXT_DIM).style(Style::Italic).center());
        }
        for (i, l) in Lang::ALL.iter().enumerate() {
            let br = Rect::new(x0 + i as f32 * (bw + gap), r.y + top, bw, th);
            let sel = *l == cur;
            let resp = widgets::pressable_begin(c, hid(&("ob-lang", i)), br, true);
            let s = c.ui.smooth(hid(&("ob-lang-s", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, br, mix(alpha(BRASS, 0.4), BRASS_HI, s), resp.hover_t.max(s * 0.5));
            widgets::flag(c, l.flag(), br.x + br.w * 0.5, br.y + fy, fsz);
            let fs = c.g.fit(l.native_name(), 28.0, Style::Display, br.w - 20.0);
            c.g.text(l.native_name(), br.x + br.w * 0.5, br.y + ny, TextOpts::title(fs).color(mix(TEXT, BRASS_HI, s)));
            widgets::pressable_end(c);
            // picking a language moves on, after a moment to show the choice
            if resp.clicked && self.advance.is_none() {
                set_lang(*l);
                c.save.settings.lang = Some(*l);
                c.mark();
                self.advance = Some(0.25);
            }
        }
    }

    /// Text size, high contrast and calmer movement, tried on the spot: whoever needs them
    /// needs them for everything that comes next.
    fn comfort(&mut self, c: &mut Ctx, r: Rect) {
        let short = c.g.compact();
        let (rh, bh) = if short { (66.0, 62.0) } else { (82.0, 70.0) };
        let w = r.w.min(820.0);
        let x = r.x + r.w * 0.5 - w * 0.5;
        let well = Rect::new(x, r.y - 4.0, w, rh * 3.0 + 8.0);
        c.g.rrect(well.x, well.y, well.w, well.h, 14.0, hexa(0x0a1c14, 0.42));
        c.g.stroke(well.x, well.y, well.w, well.h, 14.0, 1.0, alpha(BRASS, 0.35));
        let ix = x + 26.0;
        let iw = w - 52.0;
        // text size: the whole screen follows the choice at once
        let y = r.y + rh * 0.5;
        let seg = 400.0;
        let label = tr("text_size");
        let fs = c.g.fit(label, 21.0, Style::Bold, iw - seg - 20.0);
        c.g.text(label, ix, y, TextOpts::body(fs, TEXT).style(Style::Bold).left());
        let labels = [tr("text_normal"), tr("text_large"), tr("text_larger")];
        let cur = c.save.settings.text_size.min(2) as usize;
        if let Some(i) = widgets::segmented(c, "ob-text-size", Rect::new(ix + iw - seg, y - 23.0, seg, 46.0), &labels, cur) {
            c.save.settings.text_size = i as u8;
            c.g.text_scale = crate::save::text_scale(i as u8);
            c.mark();
        }
        for (k, (name, hint)) in [("high_contrast", "high_contrast_hint"), ("reduce_motion", "reduce_motion_hint")].into_iter().enumerate() {
            let y = y + rh * (k + 1) as f32;
            widgets::separator(&mut c.g, ix, y - rh * 0.5, iw);
            let st = &c.save.settings;
            let mut on = if k == 0 { st.high_contrast } else { st.reduce_motion };
            let tw = iw - 100.0;
            let fs = c.g.fit(tr(name), 21.0, Style::Bold, tw);
            c.g.text(tr(name), ix, y - 12.0, TextOpts::body(fs, TEXT).style(Style::Bold).left());
            let fs = c.g.fit(tr(hint), 17.0, Style::Regular, tw);
            c.g.text(tr(hint), ix, y + 14.0, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
            if widgets::toggle(c, ("ob-comfort", k), ix + iw - 34.0, y, &mut on) {
                if k == 0 {
                    c.save.settings.high_contrast = on;
                    c.g.contrast = on;
                    c.cards.set_print(crate::assets::Print::from_settings(c.save.settings.value_badges, on));
                } else {
                    c.save.settings.reduce_motion = on;
                    c.fx.reduce_motion = on;
                }
                c.mark();
            }
        }
        let by = well.y + well.h + if short { 16.0 } else { 32.0 };
        if widgets::button(c, "ob-next-comfort", Rect::new(r.x + r.w * 0.5 - 140.0, by, 280.0, bh), Btn::new(tr("onboard_next")).brass().icon(Icon::ArrowRight).size(22.0)) {
            self.next(c);
        }
    }

    fn profile(&mut self, c: &mut Ctx, r: Rect) {
        let short = c.g.compact();
        // the field's height, the country's line, the button (top, height), the link
        let (fh, cyo, bo, bh, lo_) = if short { (70.0, 112.0, 170.0, 64.0, 262.0) } else { (76.0, 130.0, 220.0, 70.0, 330.0) };
        let fr = Rect::new(r.x + r.w * 0.5 - 260.0, r.y, 520.0, fh);
        let submit = widgets::text_field(c, NAME_FIELD, fr, &mut self.name, NAME_MAX, tr("your_name"), widgets::Accept::Name);
        // country
        let cy = r.y + cyo;
        let code = c.save.profile.country.clone();
        c.g.text(tr("country"), r.x + r.w * 0.5 - 130.0, cy, TextOpts::body(20.0, TEXT_DIM).right());
        if code.is_empty() {
            // none found on this device: say so, rather than leave a gap
            let s = tr("no_country");
            let fs = c.g.fit(s, 20.0, Style::Italic, 140.0);
            c.g.text(s, r.x + r.w * 0.5 - 104.0, cy, TextOpts::body(fs, TEXT).style(Style::Italic).left());
        } else {
            widgets::flag(c, &code, r.x + r.w * 0.5 - 80.0, cy, 30.0);
            c.g.text(&code, r.x + r.w * 0.5 - 40.0, cy, TextOpts::label(22.0).left());
        }
        if widgets::button(c, "ob-country", Rect::new(r.x + r.w * 0.5 + 30.0, cy - 26.0, 190.0, 52.0), Btn::new(tr("change")).icon(Icon::Globe).size(16.0)) {
            c.push(Overlay::Profile(Box::new(ProfileView::country_only())));
        }
        let valid = sanitize_name(&self.name);
        let go = widgets::button(c, "ob-next1", Rect::new(r.x + r.w * 0.5 - 140.0, r.y + bo, 280.0, bh), Btn::new(tr("onboard_next")).brass().icon(Icon::ArrowRight).enabled(valid.is_some()).size(22.0));
        if go || submit {
            match valid {
                Some(n) => {
                    c.save.profile.name = n;
                    c.mark();
                    self.next(c);
                }
                None => c.toast(tr("bad_name"), ToastKind::Bad),
            }
        }
        // a player coming back on another device signs in instead, and takes their progress
        let q = tr("have_account_q");
        let link = tr("login_in_btn");
        let o = TextOpts::body(19.0, TEXT_DIM).style(Style::Regular);
        let lo = TextOpts::body(19.0, BRASS_HI).style(Style::Bold);
        let (qw, lw) = (c.g.measure_o(q, &o), c.g.measure_o(link, &lo));
        let x0 = r.x + r.w * 0.5 - (qw + 8.0 + lw) * 0.5;
        let ly = r.y + lo_;
        let hit = Rect::new(x0 + qw - 4.0, ly - 22.0, lw + 20.0, 44.0);
        let resp = c.ui.interact(hid("ob-have-account"), hit, true);
        c.g.text(q, x0, ly, o.left());
        c.g.text(link, x0 + qw + 8.0, ly, lo.color(mix(BRASS_HI, TEXT, resp.hover_t)).left());
        c.g.rrect(x0 + qw + 8.0, ly + 13.0, lw, 1.5, 0.75, alpha(BRASS_HI, 0.4 + 0.5 * resp.hover_t));
        if resp.clicked {
            c.ui.sound(crate::ui::UiSound::Tap);
            c.push(Overlay::sign_in());
        }
    }

    fn avatar(&mut self, c: &mut Ctx, r: Rect) {
        let owned: Vec<u16> = (0..data::AVATAR_COUNT).filter(|&id| c.save.owns(Item::new(Kind::Avatar, id))).collect();
        // as large as the row allows, up to the usual size
        let gap = 34.0;
        let size = ((r.w + gap) / owned.len().max(1) as f32 - gap).min(124.0);
        let x0 = r.x + r.w * 0.5 - (owned.len() as f32 * (size + gap) - gap) * 0.5;
        for (i, id) in owned.iter().enumerate() {
            let cx = x0 + i as f32 * (size + gap) + size * 0.5;
            let cy = r.y + 64.0;
            let sel = c.save.profile.avatar == *id;
            let rr = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size);
            let resp = widgets::pressable_begin(c, hid(&("ob-av", i)), rr, true);
            crate::a11y::name(&Item::new(Kind::Avatar, *id).name());
            crate::a11y::role(crate::a11y::Role::Choice(sel));
            let s = c.ui.smooth(hid(&("ob-av-l", i)), if sel { 1.0 } else { 0.0 }, 12.0);
            c.g.ring(cx, cy, size * 0.56, 1.5, alpha(BRASS_HI, s));
            let look = Look { avatar: *id, frame: 0, card_back: 0, level: 1 };
            c.g.push_offset(0.0, -6.0 * s);
            widgets::avatar(c, cx, cy, size, &look, false);
            c.g.pop();
            widgets::pressable_end(c);
            if resp.clicked {
                c.save.profile.avatar = *id;
                c.mark();
            }
        }
        let short = c.g.compact();
        let (my, bo, bh) = if short { (150.0, 190.0, 70.0) } else { (160.0, 216.0, 76.0) };
        c.g.text(tr("more_avatars"), r.x + r.w * 0.5, r.y + my, TextOpts::body(17.0, TEXT_DIM).style(Style::Italic).center());
        if widgets::button(c, "ob-play", Rect::new(r.x + r.w * 0.5 - 160.0, r.y + bo, 320.0, bh), Btn::new(tr("take_a_seat")).felt().icon(Icon::Play).size(22.0).pulse(true)) {
            c.save.onboarded = true;
            if c.save.profile.created == 0 {
                c.save.profile.created = c.now;
            }
            c.save_now();
            c.sfx(Sfx::Claim);
            // (a player who signed out of an account already knows the game)
            c.go(if c.save.tutorial_done { Go::Home } else { Go::Tutorial });
        }
    }
}
