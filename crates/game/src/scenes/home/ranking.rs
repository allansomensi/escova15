//! Ranking: my league and rating, the seven leagues with their one-time rewards, and the
//! global and country leaderboards.

use escova_art::Icon;
use escova_core::protocol::{QueueMode, RankRow, Scope};
use escova_core::ranking::{League, LADDER};
use macroquad::prelude::*;

use super::{page_bar, Page, TOP};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::data;
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::online::Status;
use crate::overlays::{connection_status, Overlay, ProfileView, Search};
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, Scroll};

pub struct RankingPage {
    country: bool,
    scroll: Scroll,
    t: f32,
}

impl RankingPage {
    pub fn new() -> RankingPage {
        RankingPage { country: false, scroll: Scroll::new(), t: 0.0 }
    }

    fn scope(&self, c: &Ctx) -> Scope {
        if self.country && !c.save.profile.country.is_empty() {
            Scope::Country(c.save.profile.country.clone())
        } else {
            Scope::Global
        }
    }

    pub fn opened(&mut self, c: &mut Ctx) {
        let s = self.scope(c);
        c.online.request_board(&c.save, s);
    }

    pub fn update(&mut self, c: &mut Ctx, a: f32) -> Option<Page> {
        self.t += c.g.dt;
        let (w, h) = (c.g.w, c.g.h);
        c.g.backdrop(hex(0x2e2430), hex(0x0f0b0e), hexa(0xffffff, 0.05));
        if c.online.is_online() {
            // keeps the board fresh (the request is throttled)
            let s = self.scope(c);
            c.online.request_board(&c.save, s);
        }
        c.g.push_alpha(a);
        let left = Rect::new(36.0, TOP + 26.0, 440.0, h - TOP - 56.0);
        self.league_panel(c, left);
        let right = Rect::new(left.x + left.w + 30.0, TOP + 26.0, w - (left.x + left.w + 30.0) - 36.0, h - TOP - 56.0);
        self.board(c, right);
        c.g.pop();
        let back = page_bar(c, tr("ranking"));
        if back {
            return Some(Page::Table);
        }
        None
    }

    fn league_panel(&mut self, c: &mut Ctx, r: Rect) {
        widgets::well(&mut c.g, r, 12.0);
        let cx = r.x + r.w * 0.5;
        let rating = c.save.online.trophies;
        let league = League::of(rating);
        let tier = league.tier.index() as u8;
        let float = (self.t * 1.2).sin() * 3.0;
        // a phone's short screen: the emblem beside the league's name, the record left out
        let short = c.g.compact();
        let top = if short {
            let (ex, ey) = (r.x + 78.0, r.y + 74.0);
            c.g.glow(ex, ey, 120.0, hexa(0xffe7a0, 0.1));
            c.art.draw(&mut c.g, Art::League(tier), ex, ey + float, 112.0, WHITE);
            let name = data::league_label(league);
            let tx = r.x + 150.0;
            let fs = c.g.fit(&name, 30.0, Style::Bold, r.x + r.w - 20.0 - tx);
            c.g.text(&name, tx, ey - 16.0, TextOpts::title(fs).left());
            widgets::rating(c, tx, ey + 22.0, rating, 24.0, false);
            // (the leagues' strip a little higher, to leave room for the button below it)
            r.y - 152.0
        } else {
            c.g.glow(cx, r.y + 112.0, 170.0, hexa(0xffe7a0, 0.1));
            c.art.draw(&mut c.g, Art::League(tier), cx, r.y + 110.0 + float, 170.0, WHITE);
            c.g.text(&data::league_label(league), cx, r.y + 216.0, TextOpts::title(30.0));
            let rw = c.g.measure(&widgets::fmt_num(rating as i64), 24.0, Style::Black) + 24.0 * 1.4;
            widgets::rating(c, cx - rw * 0.5, r.y + 252.0, rating, 24.0, false);
            r.y
        };
        // progress to the next step
        let bar = Rect::new(r.x + 50.0, top + 286.0, r.w - 100.0, 8.0);
        match league.next_trophies() {
            Some(next) => {
                let min = league.min_trophies();
                widgets::bar_brass(&mut c.g, bar, (rating - min) as f32 / (next - min).max(1) as f32);
                c.g.text(&trf("to_next_step", &[&(next - rating).max(0)]), cx, top + 312.0, TextOpts::body(16.0, TEXT_DIM).center());
            }
            None => {
                widgets::bar_brass(&mut c.g, bar, 1.0);
                c.g.text(tr("top_league"), cx, top + 312.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).center());
            }
        }
        // the seven leagues and their rewards: the whole strip opens the league road
        let ly = top + 374.0;
        widgets::section(c, r.x + 24.0, ly - 22.0, tr("leagues"), r.w - 48.0);
        let strip = Rect::new(r.x + 12.0, ly - 8.0, r.w - 24.0, 160.0);
        let resp = c.ui.interact(hid("rank-leagues"), strip, true);
        c.g.rrect(strip.x, strip.y, strip.w, strip.h, 10.0, hexa(0xf3dfa2, 0.03 + resp.hover_t * 0.05));
        c.g.stroke(strip.x, strip.y, strip.w, strip.h, 10.0, 1.0, alpha(BRASS, 0.12 + resp.hover_t * 0.4));
        if resp.clicked {
            c.ui.sound(crate::ui::UiSound::Tap);
            c.push(Overlay::leagues());
        }
        let n = escova_art::LEAGUE_COUNT as usize;
        let cell = (r.w - 32.0) / n as f32;
        let best = c.save.best_tier().map(|t| t as usize);
        // under each emblem the rating it starts at, then its reward (a coin and the amount,
        // a check once paid): at least 14 units, as wide as the cell allows
        let fs = 14.0;
        for t in 0..n {
            let x = r.x + 16.0 + cell * (t as f32 + 0.5);
            let reached = best.is_some_and(|b| t <= b);
            let here = t == tier as usize;
            if here {
                c.g.circle(x, ly + 28.0, cell * 0.5, hexa(0xf3dfa2, 0.08));
                c.g.ring(x, ly + 28.0, cell * 0.5, 1.0, alpha(BRASS, 0.6));
            }
            c.art.draw(&mut c.g, Art::League(t as u8), x, ly + 28.0, cell * 0.86, if reached || here { WHITE } else { alpha(WHITE, 0.3) });
            let min = LADDER.iter().find(|s| s.0.index() == t).map(|s| s.2).unwrap_or(0);
            let s = widgets::fmt_num(min as i64);
            let o = TextOpts::body(fs, TEXT_DIM).style(Style::Black).center();
            c.g.text(&s, x, ly + 72.0, o.size(c.g.fit_o(&s, &o, cell - 4.0)));
            let reward = data::league_reward(t as u8);
            if reward > 0 {
                let paid = c.save.online.leagues_rewarded.contains(&(t as u8));
                let s = compact(reward);
                let o = TextOpts::body(fs, if paid { TEXT_FAINT } else { BRASS }).style(Style::Black).left();
                let o = o.size(c.g.fit_o(&s, &o, cell - 22.0));
                let iw = 14.0;
                let x0 = x - (iw + 3.0 + c.g.measure_o(&s, &o)) * 0.5;
                if paid {
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), x0 + iw * 0.5, ly + 100.0, iw, BRASS);
                } else {
                    c.art.draw_fit(&mut c.g, Art::Coin, x0 + iw * 0.5, ly + 100.0, iw, WHITE);
                }
                c.g.text(&s, x0 + iw + 3.0, ly + 100.0, o);
            }
        }
        let more = tr("see_all_leagues");
        let o = TextOpts::caps(14.0, alpha(BRASS_HI, 0.75 + resp.hover_t * 0.25));
        let o = o.size(c.g.fit_o(more, &o, strip.w - 60.0));
        let mw = c.g.measure_o(more, &o);
        c.g.text(more, cx - 10.0, ly + 132.0, o);
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), cx + mw * 0.5 + 4.0 + resp.hover_t * 4.0, ly + 132.0, 14.0, BRASS_HI);
        // the player's online record
        let rows = [
            (Icon::Crown, tr("stat_best_rating"), widgets::fmt_num(c.save.online.best_trophies.max(rating) as i64)),
            (Icon::Swords, tr("stat_online_wins"), widgets::fmt_num(c.save.stats.online_wins as i64)),
        ];
        let sy = (ly + 160.0).max(r.y + r.h - 84.0 - 20.0 - rows.len() as f32 * 54.0);
        if !short {
            for (i, (icon, label, value)) in rows.iter().enumerate() {
                widgets::stat_row(c, Rect::new(r.x + 24.0, sy + i as f32 * 54.0, r.w - 48.0, 46.0), *icon, label, value);
            }
        }
        let play = if short { Rect::new(r.x + 30.0, r.y + r.h - 68.0, r.w - 60.0, 56.0) } else { Rect::new(r.x + 40.0, r.y + r.h - 84.0, r.w - 80.0, 66.0) };
        if widgets::button(c, "rank-play", play, Btn::new(tr("play_ranked")).brass().icon(Icon::Laurel).size(20.0)) {
            let s = Search::new(c, QueueMode::Ranked);
            c.push(Overlay::Search(Box::new(s)));
        }
    }

    fn board(&mut self, c: &mut Ctx, r: Rect) {
        let has_country = !c.save.profile.country.is_empty();
        let cname = if has_country { c.save.profile.country.clone() } else { "–".into() };
        let labels = [tr("global").to_string(), format!("{} {}", tr("country"), cname)];
        for (i, l) in labels.iter().enumerate() {
            if widgets::text_tab(c, ("rank-scope", i), Rect::new(r.x + i as f32 * 200.0, r.y, 200.0, 44.0), l, self.country as usize == i, 0) {
                if i == 1 && !has_country {
                    c.toast(tr("set_country_first"), crate::ui::ToastKind::Info);
                } else {
                    self.country = i == 1;
                    self.scroll = Scroll::new();
                    let s = self.scope(c);
                    c.online.request_board(&c.save, s);
                }
            }
        }
        if widgets::online_pill_button(c, "ranking", r.x + r.w, r.y + 22.0, Align::Right) {
            c.push(Overlay::players());
        }
        widgets::separator(&mut c.g, r.x, r.y + 46.0, r.w);
        let mut list = Rect::new(r.x, r.y + 60.0, r.w, r.h - 60.0);
        widgets::well(&mut c.g, list, 12.0);
        let scope = self.scope(c);
        let board = c.online.boards.get(&scope).cloned();
        let rows = board.as_ref().map(|b| b.0.clone()).unwrap_or_default();
        let cx = list.x + list.w * 0.5;
        if rows.is_empty() {
            if connection_status(c, cx, list.y + list.h * 0.34) {
                // nothing fetched yet this session: say the board comes with the connection
                if matches!(c.online.status, Status::Failed | Status::Offline) && !c.online.version_mismatch {
                    let lines = c.g.wrap(tr("board_offline_hint"), 17.0, Style::Regular, (list.w - 80.0).min(560.0));
                    let step = crate::gfx::text::scaled(&c.g, 17.0) * 1.35;
                    for (i, l) in lines.iter().enumerate() {
                        c.g.text(l, cx, list.y + list.h * 0.34 + 136.0 + i as f32 * step, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).center());
                    }
                }
            } else if board.as_ref().is_some_and(|b| b.2 == 0 && b.3 > 0.0) {
                c.g.text(tr("board_empty"), cx, list.y + list.h * 0.4, TextOpts::body(20.0, TEXT_DIM).style(Style::Italic).center());
            } else {
                spinner(&mut c.g, cx, list.y + list.h * 0.4, 24.0, BRASS);
            }
            return;
        }
        if !c.online.is_online() {
            // the connection dropped: the last board fetched stays, marked with its age
            let age = board.as_ref().map_or(0.0, |b| (c.online.clock() - b.3).max(0.0));
            let when = if age < 20.0 { tr("updated_now").to_string() } else { trf("updated_ago", &[&widgets::fmt_dur(age as i64)]) };
            let s = format!("{}  ·  {}", tr("status_offline"), when);
            let bh = 44.0;
            let o = TextOpts::body(16.0, TEXT_DIM).style(Style::Bold).left();
            let o = o.size(c.g.fit_o(&s, &o, list.w - 90.0));
            let tw = c.g.measure_o(&s, &o) + 30.0;
            let by = list.y + 10.0 + bh * 0.5;
            c.g.rrect(list.x + 10.0, list.y + 10.0, list.w - 20.0, bh, 8.0, hexa(0x000000, 0.25));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::WifiOff), cx - tw * 0.5 + 10.0, by, 20.0, BAD);
            c.g.text(&s, cx - tw * 0.5 + 30.0, by, o);
            list.y += bh + 8.0;
            list.h -= bh + 8.0;
        }
        let me_row = board.as_ref().and_then(|b| b.1.clone());
        let rh = 66.0;
        let pinned = me_row.as_ref().is_some_and(|m| !rows.iter().any(|x| x.name == m.name));
        let view = Rect::new(list.x + 6.0, list.y + 6.0, list.w - 12.0, list.h - 12.0 - if pinned { rh + 10.0 } else { 0.0 });
        let content = rows.len() as f32 * rh + 10.0;
        self.scroll.update(&mut c.ui, view, content, true);
        c.g.push_clip(view.x, view.y, view.w, view.h);
        let mut open = None;
        for (i, row) in rows.iter().enumerate() {
            let y = view.y + 4.0 + i as f32 * rh - self.scroll.off;
            if y + rh < view.y || y > view.y + view.h {
                continue;
            }
            let rr = Rect::new(view.x + 4.0, y, view.w - 8.0, rh - 6.0);
            let mine = me_row.as_ref().is_some_and(|m| m.name == row.name);
            if self.row(c, rr, row, mine, i) {
                open = Some(row.name.clone());
            }
        }
        c.g.pop_clip();
        if let (true, Some(m)) = (pinned, me_row.as_ref()) {
            let rr = Rect::new(list.x + 10.0, list.y + list.h - rh - 6.0, list.w - 20.0, rh - 6.0);
            if self.row(c, rr, m, true, 9999) {
                open = Some(m.name.clone());
            }
        }
        if let Some(name) = open {
            if name == c.save.profile.name {
                c.push(Overlay::Profile(Box::new(ProfileView::mine())));
            } else {
                let v = ProfileView::other(c, &name);
                c.push(Overlay::Profile(Box::new(v)));
            }
        }
    }

    fn row(&mut self, c: &mut Ctx, r: Rect, row: &RankRow, mine: bool, i: usize) -> bool {
        let resp = c.ui.interact(hid(&("rank-row", i, row.pos)), r, true);
        let base = if mine { hexa(0xf3dfa2, 0.12) } else if i.is_multiple_of(2) { hexa(0xffffff, 0.035) } else { hexa(0xffffff, 0.015) };
        c.g.rrect(r.x, r.y, r.w, r.h, 8.0, base);
        c.g.rrect(r.x, r.y, r.w, r.h, 8.0, hexa(0xf3dfa2, resp.hover_t * 0.05));
        if mine {
            c.g.stroke(r.x, r.y, r.w, r.h, 8.0, 1.0, alpha(BRASS, 0.7));
        }
        let cy = r.y + r.h * 0.5;
        // position: metal discs for the podium
        let px = r.x + 40.0;
        if row.pos <= 3 {
            let (light, dark) = data::tier_metal(3 - row.pos as usize);
            c.g.circle(px, cy, 18.0, Fill::v(light, dark));
            c.g.ring(px, cy, 15.0, 0.8, alpha(darken(dark, 0.3), 0.7));
            c.g.text(&row.pos.to_string(), px, cy, TextOpts::body(17.0, darken(dark, 0.5)).style(Style::Display).center());
        } else {
            c.g.text(&row.pos.to_string(), px, cy, TextOpts::body(if row.pos > 999 { 15.0 } else { 18.0 }, TEXT_DIM).style(Style::Black).center());
        }
        widgets::avatar(c, r.x + 104.0, cy, 52.0, &row.look, false);
        let fs = c.g.fit(&row.name, 20.0, Style::Bold, r.w - 420.0);
        c.g.text(&row.name, r.x + 142.0, cy, TextOpts::body(fs, if mine { BRASS_HI } else { TEXT }).style(Style::Bold).left());
        if !row.country.is_empty() {
            let nw = c.g.measure(&row.name, fs, Style::Bold);
            widgets::flag(c, &row.country, r.x + 142.0 + nw + 24.0, cy, 18.0);
        }
        let league = League::of(row.trophies);
        c.art.draw(&mut c.g, Art::League(league.tier.index() as u8), r.x + r.w - 176.0, cy, 46.0, WHITE);
        widgets::rating(c, r.x + r.w - 18.0, cy, row.trophies, 20.0, true);
        if resp.clicked {
            c.ui.sound(crate::ui::UiSound::Tap);
        }
        resp.clicked
    }
}

/// 2500 → "2.5k" for tight spaces.
fn compact(n: i64) -> String {
    if n >= 1000 {
        let k = n as f32 / 1000.0;
        if (k - k.round()).abs() < 0.05 { format!("{}k", k.round() as i64) } else { format!("{k:.1}k") }
    } else {
        n.to_string()
    }
}
