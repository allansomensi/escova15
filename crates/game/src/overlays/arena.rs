//! The online Arena: the event under way (or the next one), the standings and the way in.

use escova_art::Icon;
use escova_core::protocol::{arena_event, ArenaRow, QueueMode, ARENA_EVERY, ARENA_LENGTH, ARENA_WIN_POINTS};
use macroquad::prelude::*;

use super::{Overlay, Search};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::online::error_text;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};
use crate::ui::ToastKind;

/// How often the standings are asked for again while the dialog is open.
const REFRESH: f32 = 15.0;

pub struct ArenaView {
    t: f32,
    asked: f32,
}

impl ArenaView {
    pub fn new(c: &mut Ctx) -> ArenaView {
        c.online.request_arena(&c.save);
        ArenaView { t: 0.0, asked: 0.0 }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        let dt = c.g.dt;
        self.t += dt;
        self.asked += dt;
        while let Some(e) = c.online.take_error() {
            c.toast(error_text(e), ToastKind::Bad);
        }
        // ask again now and then, and as soon as the connection is up
        let stale = c.online.arena.is_none() && self.asked > 1.0;
        if c.online.is_online() && (self.asked > REFRESH || stale) {
            self.asked = 0.0;
            c.online.request_arena(&c.save);
        }
        // a phone's short screen: lower, and tighter
        let short = c.g.compact();
        let (r, close) = widgets::modal(c, "arena", 1180.0, if short { 592.0 } else { 760.0 }, tr("online_arena"), self.t);
        // the clock's well (height, label, clock, bar, status), my line, the rules (top, size)
        let (wh, wl, wc, wb, ws, my_y, my_h, ry, rs) =
            if short { (140.0, 26.0, 66.0, 100.0, 122.0, 154.0, 54.0, 236.0, 16.0) } else { (168.0, 32.0, 80.0, 126.0, 150.0, 186.0, 62.0, 282.0, 17.0) };
        widgets::modal_begin(c, self.t);
        let now = c.online.arena_now();
        let (start, end) = arena_event(now);
        let open = now < end;
        // the event: open until …, or next one in …
        let left = Rect::new(r.x, r.y, 400.0, r.h);
        let cx = left.x + left.w * 0.5;
        let k = out_cubic(self.t / 0.4);
        c.g.push_alpha(k);
        widgets::well(&mut c.g, Rect::new(left.x, left.y, left.w, wh), 12.0);
        let (label, secs) = if open { (tr("arena_ends_in"), end - now) } else { (tr("arena_next_in"), start + ARENA_EVERY - now) };
        c.g.text(&up(label), cx, left.y + wl, TextOpts::caps(14.0, if open { BRASS } else { TEXT_DIM }).track(0.14));
        let clock = widgets::fmt_dur(secs as i64);
        let tw = c.g.measure(&clock, 46.0, Style::Display);
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Hourglass), cx - tw * 0.5 - 26.0, left.y + wc, 30.0, BRASS);
        c.g.text(&clock, cx, left.y + wc, TextOpts::title(46.0).color(if open { BRASS_HI } else { TEXT }));
        // the event's share of the cycle, as a bar
        let p = if open { (now - start) as f32 / ARENA_LENGTH as f32 } else { 1.0 - (start + ARENA_EVERY - now) as f32 / (ARENA_EVERY - ARENA_LENGTH) as f32 };
        widgets::bar_brass(&mut c.g, Rect::new(left.x + 30.0, left.y + wb, left.w - 60.0, 8.0), p.clamp(0.0, 1.0));
        let status = if open { tr("arena_open") } else { tr("arena_closed") };
        c.g.text(status, cx, left.y + ws, TextOpts::body(15.0, TEXT_DIM).center());
        // my line
        let info = c.online.arena.as_ref().map(|(i, _)| i.clone()).filter(|i| i.start == start);
        let me = info.as_ref().and_then(|i| i.me.clone());
        let my = Rect::new(left.x, left.y + my_y, left.w, my_h);
        let (place, pts) = match &me {
            Some(m) => (trf("arena_place", &[&m.rank]), trf("arena_pts", &[&m.points])),
            None => (tr("arena_not_yet").to_string(), String::new()),
        };
        widgets::stat_row(c, my, Icon::Laurel, &place, &pts);
        // the rules
        let rules = [
            (Icon::Clock, trf("arena_online_rules_time", &[&((ARENA_LENGTH / 60) as u32), &((ARENA_EVERY / 3600) as u32)])),
            (Icon::Swords, trf("arena_online_rules_win", &[&ARENA_WIN_POINTS, &escova_core::engine::TARGET])),
            (Icon::Flame, tr("arena_rules_streak").to_string()),
            (Icon::Trophy, tr("arena_online_rules_podium").to_string()),
        ];
        let (step, gap) = if short { (21.0, 12.0) } else { (22.0, 16.0) };
        let mut y = left.y + ry;
        for (icon, text) in &rules {
            c.art.draw_fit(&mut c.g, Art::Icon(*icon), left.x + 14.0, y + 10.0, 20.0, BRASS);
            let lines = c.g.wrap(text, rs, Style::Regular, left.w - 40.0);
            for (i, l) in lines.iter().take(2).enumerate() {
                c.g.text(l, left.x + 36.0, y + 10.0 + i as f32 * step, TextOpts::body(rs, TEXT_DIM).style(Style::Regular).left());
            }
            y += step * lines.len().min(2) as f32 + gap;
        }
        c.g.pop();
        // the standings
        let right = Rect::new(r.x + 432.0, r.y, r.w - 432.0, r.h - if short { 76.0 } else { 90.0 });
        widgets::section(c, right.x, right.y + 8.0, tr("arena_standings"), right.w);
        if let Some(n) = info.as_ref().map(|i| i.players).filter(|&n| n > 0) {
            let s = trf("arena_players", &[&n]);
            c.g.text(&s, right.x + right.w, right.y + 8.0, TextOpts::body(15.0, TEXT_DIM).right());
        }
        match &info {
            None => {
                if !super::connection_status(c, right.x + right.w * 0.5, right.y + right.h * 0.45) {
                    spinner(&mut c.g, right.x + right.w * 0.5, right.y + right.h * 0.45, 22.0, BRASS);
                }
            }
            Some(i) if i.top.is_empty() => {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Podium), right.x + right.w * 0.5, right.y + 180.0, 64.0, alpha(BRASS, 0.5));
                let text = if open { tr("arena_empty") } else { tr("arena_empty_closed") };
                c.g.text(text, right.x + right.w * 0.5, right.y + 250.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
            }
            Some(i) => {
                let row_h = if short { 42.0 } else { 46.0 };
                let mut y = right.y + 32.0;
                let mut shown_me = false;
                // as many as the phone's shorter list has room for, with room for mine under it
                let fit = if short { ((right.h - 32.0 - 58.0) / row_h).floor().max(1.0) as usize } else { usize::MAX };
                for (n, row) in i.top.iter().take(fit).enumerate() {
                    let mine = me.as_ref().is_some_and(|m| m.rank == row.rank);
                    shown_me |= mine;
                    let a = out_cubic((self.t - 0.1 - n as f32 * 0.03) / 0.3).clamp(0.0, 1.0);
                    c.g.push_alpha(a);
                    self.row(c, Rect::new(right.x, y, right.w, row_h - 6.0), row, mine);
                    c.g.pop();
                    y += row_h;
                }
                if let (Some(m), false) = (&me, shown_me) {
                    c.g.text("···", right.x + right.w * 0.5, y + 4.0, TextOpts::body(18.0, TEXT_FAINT).center());
                    self.row(c, Rect::new(right.x, y + 16.0, right.w, row_h - 6.0), m, true);
                }
            }
        }
        // the way in
        let bh = if short { 62.0 } else { 72.0 };
        let br = Rect::new(right.x + right.w * 0.5 - 170.0, r.y + r.h - bh, 340.0, bh);
        let go = widgets::button(c, "arena-find", br, Btn::new(tr("find_match")).brass().icon(Icon::Swords).size(22.0).enabled(open && c.online.is_online()));
        widgets::modal_end(c);
        if go && open {
            let s = Search::new(c, QueueMode::Arena);
            c.push(Overlay::Search(Box::new(s)));
            return false;
        }
        !close
    }

    fn row(&self, c: &mut Ctx, r: Rect, row: &ArenaRow, mine: bool) {
        c.g.rrect(r.x, r.y, r.w, r.h, 8.0, if mine { hexa(0xf3dfa2, 0.10) } else { hexa(0x000000, 0.22) });
        if mine {
            c.g.stroke(r.x, r.y, r.w, r.h, 8.0, 1.0, alpha(BRASS, 0.6));
        }
        let cy = r.y + r.h * 0.5;
        // place: the first three in metal
        if row.rank <= 3 {
            super::medal(c, r.x + 26.0, cy, 30.0, Icon::Laurel, Some(3 - row.rank as usize));
        } else {
            c.g.text(&row.rank.to_string(), r.x + 26.0, cy, TextOpts::label(18.0).color(TEXT_DIM));
        }
        widgets::avatar(c, r.x + 68.0, cy, 34.0, &row.look, false);
        let mut x = r.x + 94.0;
        if !row.country.is_empty() {
            widgets::flag(c, &row.country, x + 12.0, cy, 14.0);
            x += 32.0;
        }
        let rec = format!("{}–{}", row.wins, row.played - row.wins);
        let pts = trf("arena_pts", &[&row.points]);
        let fs = c.g.fit(&row.name, 18.0, Style::Bold, r.x + r.w - x - 200.0);
        c.g.text(&row.name, x, cy, TextOpts::body(fs, if mine { BRASS_HI } else { TEXT }).left());
        c.g.text(&rec, r.x + r.w - 110.0, cy, TextOpts::body(15.0, TEXT_DIM).right());
        c.g.text(&pts, r.x + r.w - 14.0, cy, TextOpts::label(18.0).right().color(BRASS_HI));
        if row.streak >= 2 {
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Flame), r.x + r.w - 160.0, cy, 15.0, hex(0xe39a3b));
        }
    }
}
