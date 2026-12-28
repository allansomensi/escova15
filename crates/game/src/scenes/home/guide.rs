//! The guided tour of the menu: after the tutorial, a light moves over the table from one
//! part to the next, with a note on what each is for. Shown once to a new player, and again
//! with the tutorial's replay; it can be skipped at any point.

use macroquad::prelude::*;

use super::table::Spots;
use super::TOP;
use crate::app::Ctx;
use crate::gfx::*;
use crate::i18n::tr;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, UiSound};

/// The hint that remembers the tour was given.
const SEEN: &str = "home_guide";
/// Someone with this many matches knows the menu already.
const NEWCOMER: u32 = 3;

/// What the tour points at, in order: the title and the note of each stop.
const STOPS: [(&str, &str); 8] = [
    ("journey", "guide_journey"),
    ("play_offline", "guide_offline"),
    ("play_online", "guide_online"),
    ("collection", "guide_collection"),
    ("ranking", "guide_ranking"),
    ("daily_challenges", "guide_challenges"),
    ("event_week", "guide_event"),
    ("settings", "guide_settings"),
];

pub struct Guide {
    step: usize,
    t: f32,
    /// Seconds at the current stop.
    st: f32,
}

impl Guide {
    /// The tour, when it is due: asked for with the tutorial's replay, or a new player's
    /// first look at the menu.
    pub fn due(c: &mut Ctx) -> Option<Guide> {
        let new = c.save.tutorial_done && c.save.stats.matches < NEWCOMER && !c.save.hints.contains(SEEN);
        (std::mem::take(&mut c.guide) || new).then_some(Guide { step: crate::debug::step().min(STOPS.len() - 1), t: 0.0, st: 0.0 })
    }

    /// The part of the menu a stop points at.
    fn spot(&self, c: &Ctx, s: &Spots) -> Rect {
        let grow = |r: Rect, k: f32| Rect::new(r.x - k, r.y - k, r.w + k * 2.0, r.h + k * 2.0);
        // (the cards at the ends of the fan lean out of their upright rect)
        match self.step {
            0 => grow(s.cards[2], 8.0),
            1 => grow(s.cards[1], 12.0),
            2 => grow(s.cards[3], 12.0),
            3 => grow(s.cards[0], 18.0),
            4 => grow(s.cards[4], 18.0),
            5 => s.challenges,
            6 => grow(s.event, 6.0),
            _ => Rect::new(c.g.w - 106.0 - 34.0, TOP * 0.5 - 34.0, 68.0, 68.0),
        }
    }

    /// Draws the stop over the menu. Returns false once the tour is over.
    pub fn update(&mut self, c: &mut Ctx, spots: &Spots) -> bool {
        self.t += c.g.dt;
        self.st += c.g.dt;
        c.ui.push_layer();
        let (w, h) = (c.g.w, c.g.h);
        let a = out_cubic(self.t / 0.3);
        let to = self.spot(c, spots);
        // the light glides from stop to stop
        let mut v = [to.x, to.y, to.w, to.h];
        for (k, x) in v.iter_mut().enumerate() {
            *x = if self.t < 0.05 || c.fx.reduce_motion {
                c.ui.reset(hid(&("guide", k)));
                c.ui.smooth(hid(&("guide", k)), *x, 14.0)
            } else {
                c.ui.smooth(hid(&("guide", k)), *x, 11.0)
            };
        }
        let [x, y, sw, sh] = v;
        let rad = (sh * 0.5).min(22.0);
        // the dark around it, one frame as wide as the screen
        let far = w.max(h);
        c.g.stroke(x - far, y - far, sw + far * 2.0, sh + far * 2.0, rad + far, far, hexa(0x070504, 0.72 * a));
        c.g.stroke(x, y, sw, sh, rad, 2.0, alpha(BRASS_HI, a * (0.75 + 0.25 * (self.t * 3.0).sin())));

        // the note, where there is room for it: under the light, over it or beside it
        let (title, text) = STOPS[self.step];
        let nw = 600.0f32.min(w - 40.0);
        let (fs, lines) = c.g.fit_lines(tr(text), 19.0, Style::Regular, nw - 56.0, 5);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.34;
        let head = 54.0;
        let foot = 70.0;
        let nh = head + lines.len() as f32 * step + foot;
        let gap = 16.0;
        let nx = (to.x + to.w * 0.5 - nw * 0.5).clamp(20.0, w - nw - 20.0);
        let ny = (to.y + to.h * 0.5 - nh * 0.5).clamp(14.0, (h - nh - 14.0).max(14.0));
        let note = if to.y + to.h + gap + nh <= h - 8.0 {
            vec2(nx, to.y + to.h + gap)
        } else if to.y - gap - nh >= 8.0 {
            vec2(nx, to.y - gap - nh)
        } else if to.x + to.w + gap + nw <= w - 8.0 {
            vec2(to.x + to.w + gap, ny)
        } else if to.x - gap - nw >= 8.0 {
            vec2(to.x - gap - nw, ny)
        } else {
            vec2(nx, h - nh - 10.0)
        };
        let k = out_cubic(self.st / 0.28);
        let r = Rect::new(note.x, note.y, nw, nh);
        c.g.push_alpha(k * a);
        c.g.push_offset(0.0, (1.0 - k) * 10.0);
        widgets::sheet(&mut c.g, r, 10.0);
        c.g.text(tr(title), r.x + 28.0, r.y + 34.0, TextOpts::body(26.0, hex(0x5a3a14)).style(Style::Display).left());
        let n = format!("{} / {}", self.step + 1, STOPS.len());
        c.g.text(&n, r.x + r.w - 28.0, r.y + 32.0, TextOpts::body(16.0, TEXT_MUTED).style(Style::Bold).right());
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + 28.0, r.y + head + (i as f32 + 0.5) * step, TextOpts::body(fs, TEXT_DARK).style(Style::Regular).left());
        }
        let last = self.step + 1 == STOPS.len();
        let by = r.y + r.h - 60.0;
        let label = if last { tr("guide_done") } else { tr("guide_next") };
        let next = widgets::button(c, "guide-next", Rect::new(r.x + r.w - 222.0, by, 200.0, 48.0), Btn::new(label).brass().size(17.0)) || c.ui.key(KeyCode::Enter);
        let skip = !last && widgets::button(c, "guide-skip", Rect::new(r.x + 22.0, by, 150.0, 48.0), Btn::new(tr("guide_skip")).style(BtnStyle::Paper).size(16.0));
        c.g.pop();
        c.g.pop();
        let back = c.ui.back_pressed();
        c.ui.pop_layer();
        if next && !last {
            self.step += 1;
            self.st = 0.0;
            c.ui.sound(UiSound::Tab);
            return true;
        }
        if next || skip || back {
            c.ui.take_back();
            c.save.hints.insert(SEEN.into());
            c.mark();
            return false;
        }
        true
    }
}
