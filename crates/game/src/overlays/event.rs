//! The event of the week: its theme, the three goals to claim, the seals won so far and what
//! comes next week.

use escova_art::Icon;
use macroquad::prelude::*;

use super::claim_feedback;
use crate::app::Ctx;
use crate::assets::Art;
use crate::event::{secs_left, theme_of, GOAL_REWARD, SEAL_REWARD, THEMES};
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::ui::widgets::{self, Btn};

pub struct EventView {
    t: f32,
}

impl EventView {
    pub fn new() -> EventView {
        EventView { t: 0.0 }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let short = c.g.compact();
        let theme = c.save.event.theme();
        let (w, h) = if short { (1000.0, 584.0) } else { (1000.0, 640.0) };
        let (r, close) = widgets::modal(c, "event", w, h, theme.name(), self.t);
        widgets::modal_begin(c, self.t);
        let foot = 104.0;
        let top_h = r.h - foot - 14.0;
        let left_w = 320.0;
        self.poster(c, Rect::new(r.x, r.y, left_w, top_h));
        self.goals(c, Rect::new(r.x + left_w + 22.0, r.y, r.w - left_w - 22.0, top_h));
        self.seals(c, Rect::new(r.x, r.y + r.h - foot, r.w, foot));
        widgets::modal_end(c);
        !close
    }

    /// The theme on a sheet of paper: its emblem, what it is about and the time it has left.
    fn poster(&self, c: &mut Ctx, r: Rect) {
        let theme = c.save.event.theme();
        widgets::sheet(&mut c.g, r, 10.0);
        let ink = hex(0x6a2430);
        let cx = r.x + r.w * 0.5;
        c.g.text(tr("event_week"), cx, r.y + 30.0, TextOpts::caps(14.0, ink));
        let (fs, lines) = c.g.fit_lines(theme.text(), 19.0, Style::Italic, r.w - 48.0, 5);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.32;
        let foot = 48.0;
        let text_h = lines.len() as f32 * step;
        let room = r.h - 48.0 - foot - text_h - 26.0;
        let er = (room * 0.5).clamp(26.0, 74.0);
        let ey = r.y + 48.0 + room * 0.5 + 4.0;
        seal(c, cx, ey, er, theme.icon, true);
        let y0 = r.y + r.h - foot - text_h + step * 0.5 - 6.0;
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, cx, y0 + i as f32 * step, TextOpts::body(fs, TEXT_DARK).style(Style::Italic).center());
        }
        let left = trf("event_ends", &[&widgets::fmt_dur(secs_left(c.now))]);
        let fs = c.g.fit(&left, 16.0, Style::Bold, r.w - 70.0);
        let tw = c.g.measure(&left, fs, Style::Bold);
        let y = r.y + r.h - 28.0;
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Clock), cx - tw * 0.5 - 4.0, y, 18.0, ink);
        c.g.text(&left, cx + 10.0, y, TextOpts::body(fs, ink).style(Style::Bold).center());
    }

    fn goals(&mut self, c: &mut Ctx, r: Rect) {
        let sealed = c.save.event.sealed;
        let goals = c.save.event.goals.clone();
        let note_h = 58.0;
        let gap = 10.0;
        let rh = (r.h - note_h - gap * 3.0) / 3.0;
        let mut claim = None;
        for (i, q) in goals.iter().enumerate() {
            let Some(kind) = q.kind else { continue };
            let row = Rect::new(r.x, r.y + i as f32 * (rh + gap), r.w, rh);
            let done = q.progress >= q.target;
            widgets::tile(&mut c.g, row, if done && !q.claimed { BRASS_HI } else { alpha(BRASS, 0.5) }, 0.0);
            let cy = row.y + row.h * 0.5;
            let ink = if q.claimed { alpha(BRASS, 0.5) } else { BRASS_HI };
            c.art.draw_fit(&mut c.g, Art::Icon(kind.icon()), row.x + 42.0, cy, 40.0, ink);
            let right_w = 142.0;
            let tx = row.x + 80.0;
            let tw = row.w - 80.0 - right_w - 38.0;
            let text = kind.text(q.target);
            let fs = c.g.fit(&text, 21.0, Style::Bold, tw);
            c.g.text(&text, tx, cy - 14.0, TextOpts::body(fs, if q.claimed { TEXT_DIM } else { TEXT }).style(Style::Bold).left());
            let count = format!("{} / {}", q.progress, q.target);
            let cw = c.g.measure(&count, 16.0, Style::Bold);
            widgets::bar_brass(&mut c.g, Rect::new(tx, cy + 11.0, tw - cw - 14.0, 9.0), q.progress as f32 / q.target.max(1) as f32);
            c.g.text(&count, tx + tw, cy + 15.0, TextOpts::body(16.0, TEXT_DIM).right());
            let rx = row.x + row.w - 16.0 - right_w * 0.5;
            if q.claimed {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), rx, cy, 32.0, GOOD);
            } else if done {
                if widgets::button(c, ("event-claim", i), Rect::new(rx - right_w * 0.5, cy - 26.0, right_w, 52.0), Btn::new(tr("claim")).brass().size(17.0).pulse(true)) {
                    claim = Some((i, vec2(rx, cy)));
                }
            } else {
                let amount = widgets::fmt_num(GOAL_REWARD.0);
                let aw = c.g.measure(&amount, 20.0, Style::Black);
                c.art.draw_fit(&mut c.g, Art::Coin, rx - aw * 0.5 - 4.0, cy, 26.0, WHITE);
                c.g.text(&amount, rx - aw * 0.5 + 14.0, cy, TextOpts::body(20.0, BRASS_HI).style(Style::Black).left());
            }
        }
        // what all three give: the seal and its coins
        let y = r.y + r.h - note_h * 0.5;
        let theme = c.save.event.theme();
        seal(c, r.x + 34.0, y, 25.0, theme.icon, sealed);
        let text = if sealed { tr("event_sealed") } else { tr("event_seal") };
        let pay = format!("+{}", widgets::fmt_num(SEAL_REWARD.0));
        let pw = if sealed { 0.0 } else { c.g.measure(&pay, 20.0, Style::Black) + 40.0 };
        let (fs, lines) = c.g.fit_lines(text, 18.0, Style::Regular, r.w - 76.0 - pw, 2);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.25;
        for (i, l) in lines.iter().enumerate() {
            let ly = y + (i as f32 - (lines.len() - 1) as f32 * 0.5) * step;
            c.g.text(l, r.x + 74.0, ly, TextOpts::body(fs, if sealed { BRASS_HI } else { TEXT_DIM }).style(Style::Regular).left());
        }
        if !sealed {
            c.art.draw_fit(&mut c.g, Art::Coin, r.x + r.w - pw + 14.0, y, 26.0, WHITE);
            c.g.text(&pay, r.x + r.w, y, TextOpts::body(20.0, BRASS_HI).style(Style::Black).right());
        }
        if let Some((i, at)) = claim {
            let list = c.save.claim_goal(i);
            if c.save.event.sealed {
                c.sfx(escova_sound::Sfx::LevelUp);
                c.fx.confetti(c.g.w * 0.5, c.g.h * 0.35, 70, &theme.palette, 0.9);
            }
            claim_feedback(c, theme.name(), at, list);
        }
    }

    /// Every event's seal, the ones won in brass, and the name of the next event.
    fn seals(&self, c: &mut Ctx, r: Rect) {
        widgets::well(&mut c.g, r, 10.0);
        let won = c.save.event.seals.len().min(THEMES.len());
        let next = trf("event_next", &[&theme_of(c.save.event.week + 1).name()]);
        let head = trf("event_seals", &[&won, &THEMES.len()]);
        let half = r.w * 0.5 - 30.0;
        let y = r.y + 24.0;
        let fs = c.g.fit(&head, 16.0, Style::Bold, half);
        c.g.text(&head, r.x + 20.0, y, TextOpts::body(fs, BRASS).style(Style::Bold).left());
        let fs = c.g.fit(&next, 16.0, Style::Italic, half);
        c.g.text(&next, r.x + r.w - 20.0, y, TextOpts::body(fs, TEXT_DIM).style(Style::Italic).right());
        let step = (r.w - 40.0) / THEMES.len() as f32;
        for (i, t) in THEMES.iter().enumerate() {
            seal(c, r.x + 20.0 + (i as f32 + 0.5) * step, r.y + r.h - 34.0, 22.0, t.icon, c.save.event.seals.contains(t.key));
        }
    }
}

/// A wax seal with an event's emblem: deep wine and brass once won, an empty outline before.
pub fn seal(c: &mut Ctx, cx: f32, cy: f32, r: f32, icon: Icon, won: bool) {
    if won {
        c.g.circle(cx, cy + r * 0.06, r * 1.03, hexa(0x000000, 0.35));
        c.g.circle(cx, cy, r, Fill::v(hex(0x9c3440), hex(0x641a24)));
        c.g.ring(cx, cy, r - 1.0, (r * 0.05).max(1.4), BRASS);
        c.g.ring(cx, cy, r * 0.82, 1.0, alpha(BRASS_HI, 0.4));
        c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy, r * 1.05, BRASS_HI);
    } else {
        c.g.circle(cx, cy, r, hexa(0x000000, 0.25));
        c.g.ring(cx, cy, r - 1.0, 1.2, alpha(BRASS, 0.35));
        c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy, r, alpha(TEXT_DIM, 0.4));
    }
}
