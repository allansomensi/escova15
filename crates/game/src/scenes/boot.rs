//! Boot screen: the logo fades in on the dark wood while cards, art and sounds load.

use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::tr;
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::widgets;

const TIPS: [&str; 7] = ["tip_0", "tip_1", "tip_2", "tip_3", "tip_4", "tip_5", "tip_6"];

pub struct Boot {
    t: f32,
    tip: usize,
    done: bool,
}

impl Boot {
    pub fn new(c: &mut Ctx) -> Boot {
        let tip = (c.now as usize / 7) % TIPS.len();
        // warm the art the menu shows first
        let s = c.g.s * c.g.dpi;
        c.art.want(Art::Logo, 420.0 * s);
        c.art.want(Art::Venue(c.save.journey.venue()), 180.0 * s);
        Boot { t: 0.0, tip, done: false }
    }

    pub fn update(&mut self, c: &mut Ctx) {
        self.t += c.g.dt;
        let (w, h) = (c.g.w, c.g.h);
        c.g.backdrop(hex(0x3a281c), hex(0x100b08), hexa(0xffffff, 0.06));
        // logo
        let k = out_cubic((self.t - 0.1) / 0.9);
        if k > 0.0 {
            c.g.push_alpha(k);
            c.g.glow(w * 0.5, h * 0.42, 380.0, hexa(0xffe7a0, 0.08 * k));
            c.art.draw(&mut c.g, Art::Logo, w * 0.5, h * 0.42 + (1.0 - k) * 14.0, 200.0, WHITE);
            c.g.pop();
        }
        // progress: a hairline of brass
        let cards = c.cards.loaded as f32 / 40.0;
        let sound = if c.audio.loaded { 1.0 } else { (self.t / 2.5).min(0.9) };
        let p = (cards * 0.6 + sound * 0.4).min(1.0);
        let shown = c.ui.smooth(crate::ui::hid("boot-progress"), p, 6.0);
        let a = out_cubic((self.t - 0.4) / 0.5);
        c.g.push_alpha(a);
        let bw = 360.0;
        let by = h * 0.72;
        c.g.rrect(w * 0.5 - bw * 0.5, by, bw, 1.0, 0.5, alpha(BRASS, 0.2));
        c.g.rrect(w * 0.5 - bw * 0.5, by - 0.5, bw * shown, 2.0, 1.0, BRASS_HI);
        c.g.text(tr("loading"), w * 0.5, by - 26.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Italic).center());
        let tip = tr(TIPS[self.tip]);
        let lines = c.g.wrap(tip, 19.0, Style::Regular, 820.0);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, w * 0.5, by + 46.0 + i as f32 * 27.0, TextOpts::body(19.0, TEXT_FAINT).style(Style::Regular).center());
        }
        widgets::ornament(&mut c.g, w * 0.5, by + 30.0 + lines.len() as f32 * 27.0 + 30.0, 140.0, alpha(BRASS, 0.4));
        c.g.pop();
        c.g.text(&format!("v{}", crate::app::version()), w - 20.0, h - 22.0, TextOpts::body(14.0, TEXT_FAINT).right());
        // at least the logo's entrance (1 s), so a fast machine does not flash the screen
        let ready = c.cards.done() && (c.audio.loaded || self.t > 6.0) && self.t > 1.0;
        if ready && !self.done {
            self.done = true;
            c.go(if c.save.onboarded { Go::Home } else { Go::Onboard });
        }
    }
}
