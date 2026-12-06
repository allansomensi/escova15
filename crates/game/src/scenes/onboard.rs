//! First launch, at the table: language, name and country, avatar; then the tutorial.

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
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, ToastKind};

const NAME_POOL: [&str; 16] = ["Ace", "Bello", "Copas", "Oros", "Bastos", "Espadas", "Lucky", "Sweeper", "Royal", "Sette", "Fifteen", "Primo", "Dealer", "Primiera", "Denari", "Rey"];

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
        let name = if c.save.profile.name.is_empty() { random_name(c) } else { c.save.profile.name.clone() };
        Onboard { step: 0, st: 0.0, t: 0.0, name, advance: None }
    }

    fn next(&mut self, c: &mut Ctx) {
        self.step += 1;
        self.st = 0.0;
        c.sfx(Sfx::Whoosh);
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
        let tr_ = Rect::new(w * 0.5 - 600.0, 170.0, 1200.0, h - 230.0);
        c.g.soft_rect(tr_.x - 4.0, tr_.y + 14.0, tr_.w + 8.0, tr_.h, 80.0, 36.0, hexa(0x000000, 0.6));
        c.g.rrect(tr_.x, tr_.y, tr_.w, tr_.h, 80.0, Fill::v(lighten(def.rail, 0.14), darken(def.rail, 0.25)));
        c.g.stroke(tr_.x + 12.0, tr_.y + 12.0, tr_.w - 24.0, tr_.h - 24.0, 70.0, 1.2, alpha(BRASS, 0.65));
        c.g.felt_round(tr_.x + 24.0, tr_.y + 24.0, tr_.w - 48.0, tr_.h - 48.0, 58.0, &def.felt);
        c.art.draw(&mut c.g, Art::Logo, w * 0.5, 88.0, 96.0, WHITE);
        // the step's question
        let (title, sub) = match self.step {
            0 => (tr("onboard_hi"), tr("onboard_hi_sub")),
            1 => (tr("onboard_name"), tr("onboard_name_sub")),
            _ => (tr("onboard_avatar"), tr("onboard_avatar_sub")),
        };
        let enter = out_cubic(self.st / 0.35);
        c.g.push_alpha(enter);
        c.g.push_offset(0.0, (1.0 - enter) * 12.0);
        c.g.text(title, w * 0.5, tr_.y + 86.0, TextOpts::title(40.0));
        widgets::ornament(&mut c.g, w * 0.5, tr_.y + 122.0, 220.0, alpha(BRASS, 0.7));
        c.g.text(sub, w * 0.5, tr_.y + 152.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        let panel = Rect::new(w * 0.5 - 500.0, tr_.y + 210.0, 1000.0, tr_.h - 260.0);
        match self.step {
            0 => self.language(c, panel),
            1 => self.profile(c, panel),
            _ => self.avatar(c, panel),
        }
        c.g.pop();
        c.g.pop();
        // step marks
        for i in 0..3 {
            let x = w * 0.5 + (i as f32 - 1.0) * 26.0;
            let y = tr_.y + tr_.h - 46.0;
            if i == self.step {
                c.g.rrect_rot(x, y, 10.0, 10.0, 1.0, std::f32::consts::FRAC_PI_4, BRASS_HI);
            } else {
                c.g.stroke_rot(x, y, 8.0, 8.0, 1.0, std::f32::consts::FRAC_PI_4, 1.0, alpha(BRASS, 0.6));
            }
        }
    }

    fn language(&mut self, c: &mut Ctx, r: Rect) {
        let cur = crate::i18n::lang();
        let bw = 270.0;
        let gap = 30.0;
        let x0 = r.x + r.w * 0.5 - (3.0 * bw + 2.0 * gap) * 0.5;
        for (i, l) in Lang::ALL.iter().enumerate() {
            // centered where the step's content sits (no button below)
            let br = Rect::new(x0 + i as f32 * (bw + gap), r.y + 45.0, bw, 170.0);
            let sel = *l == cur;
            let resp = widgets::pressable_begin(c, hid(&("ob-lang", i)), br, true);
            let s = c.ui.smooth(hid(&("ob-lang-s", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, br, mix(alpha(BRASS, 0.4), BRASS_HI, s), resp.hover_t.max(s * 0.5));
            widgets::flag(c, l.flag(), br.x + br.w * 0.5, br.y + 66.0, 52.0);
            c.g.text(l.native_name(), br.x + br.w * 0.5, br.y + 132.0, TextOpts::title(28.0).color(mix(TEXT, BRASS_HI, s)));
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

    fn profile(&mut self, c: &mut Ctx, r: Rect) {
        let fr = Rect::new(r.x + r.w * 0.5 - 290.0, r.y, 520.0, 76.0);
        let submit = widgets::text_field(c, "ob-name", fr, &mut self.name, NAME_MAX, tr("your_name"));
        if widgets::icon_button(c, "ob-dice", fr.x + fr.w + 48.0, fr.y + 38.0, 60.0, Icon::Refresh, BtnStyle::Dark) {
            self.name = random_name(c);
        }
        // country
        let cy = r.y + 130.0;
        let code = c.save.profile.country.clone();
        c.g.text(tr("country"), r.x + r.w * 0.5 - 130.0, cy, TextOpts::body(20.0, TEXT_DIM).right());
        if !code.is_empty() {
            widgets::flag(c, &code, r.x + r.w * 0.5 - 80.0, cy, 30.0);
            c.g.text(&code, r.x + r.w * 0.5 - 40.0, cy, TextOpts::label(22.0).left());
        }
        if widgets::button(c, "ob-country", Rect::new(r.x + r.w * 0.5 + 30.0, cy - 26.0, 190.0, 52.0), Btn::new(tr("change")).icon(Icon::Globe).size(16.0)) {
            c.push(Overlay::Profile(Box::new(ProfileView::country_only())));
        }
        let valid = sanitize_name(&self.name);
        let go = widgets::button(c, "ob-next1", Rect::new(r.x + r.w * 0.5 - 140.0, r.y + 220.0, 280.0, 70.0), Btn::new(tr("next")).brass().icon(Icon::ArrowRight).enabled(valid.is_some()).size(22.0));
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
    }

    fn avatar(&mut self, c: &mut Ctx, r: Rect) {
        let owned: Vec<u16> = (0..data::AVATAR_COUNT).filter(|&id| c.save.owns(Item::new(Kind::Avatar, id))).collect();
        let size = 124.0;
        let gap = 34.0;
        let x0 = r.x + r.w * 0.5 - (owned.len() as f32 * (size + gap) - gap) * 0.5;
        for (i, id) in owned.iter().enumerate() {
            let cx = x0 + i as f32 * (size + gap) + size * 0.5;
            let cy = r.y + 64.0;
            let sel = c.save.profile.avatar == *id;
            let rr = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size);
            let resp = widgets::pressable_begin(c, hid(&("ob-av", i)), rr, true);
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
        c.g.text(tr("more_avatars"), r.x + r.w * 0.5, r.y + 160.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Italic).center());
        if widgets::button(c, "ob-play", Rect::new(r.x + r.w * 0.5 - 160.0, r.y + 216.0, 320.0, 76.0), Btn::new(tr("take_a_seat")).felt().icon(Icon::Play).size(22.0).pulse(true)) {
            c.save.onboarded = true;
            if c.save.profile.created == 0 {
                c.save.profile.created = c.now;
            }
            c.save_now();
            c.sfx(Sfx::Claim);
            c.go(Go::Tutorial);
        }
    }
}

fn random_name(c: &mut Ctx) -> String {
    let base = NAME_POOL[c.fx.rng.below(NAME_POOL.len())];
    format!("{}{}", base, 10 + c.fx.rng.below(990))
}
