//! Seat plaques, turn rings and timers, the score plaque and the action button.

use escova_art::Icon;
use escova_core::ranking::League;
use macroquad::prelude::*;

use super::*;
use crate::assets::Art;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn, BtnStyle};

const TAU: f32 = std::f32::consts::TAU;
const TOP: f32 = -std::f32::consts::FRAC_PI_2;
/// Height of the league emblem beside a ranked player's rating.
const LEAGUE_BADGE: f32 = 24.0;

/// Timer color as the turn runs out: brass, then amber, then wine.
fn timer_color(f: f32) -> Color {
    let amber = hex(0xe39a3b);
    let wine = mix(WINE, BAD, 0.45);
    if f > 0.5 {
        BRASS_HI
    } else if f > 0.25 {
        mix(amber, BRASS_HI, (f - 0.25) / 0.25)
    } else {
        mix(wine, amber, f / 0.25)
    }
}

impl Table {
    /// Where a seat's portrait is drawn.
    pub(super) fn avatar_pos(&self, w: f32, seat: usize) -> Vec2 {
        if self.compact() {
            let h = self.screen_h;
            // the side rivals sit above their hands, clear of the score panel
            return match self.rel(seat) {
                0 => vec2(74.0, h - 60.0),
                2 => vec2(128.0, 52.0),
                1 => vec2(w - 62.0, h * 0.55 - 134.0),
                _ => vec2(62.0, h * 0.55 - 134.0),
            };
        }
        match self.rel(seat) {
            0 => vec2(100.0, 796.0),
            2 => vec2(150.0, 84.0),
            1 => vec2(w - 100.0, 236.0),
            // the left rival sits by their own hand, as the right one does (not in the
            // corner of the local player)
            _ => vec2(100.0, 300.0),
        }
    }

    /// Portrait diameter of a seat.
    pub(super) fn avatar_size(&self, seat: usize) -> f32 {
        match (self.compact(), seat == self.me) {
            (true, true) => 80.0,
            (true, false) => 68.0,
            (false, true) => 96.0,
            (false, false) => 84.0,
        }
    }

    /// The quick chat button, above the local player's portrait.
    pub(super) fn chat_button_pos(&self, w: f32) -> Vec2 {
        self.avatar_pos(w, self.me) + vec2(0.0, if self.compact() { -76.0 } else { -82.0 })
    }

    pub(super) fn draw_hud(&mut self, c: &mut Ctx) {
        let w = c.g.w;
        for seat in 0..self.n() {
            self.draw_seat(c, seat);
        }
        if self.counts_online(c) {
            self.draw_online_count(c, w);
        }
        self.draw_score(c, w);
        // a thumb's size on a phone
        let k = if crate::touch::on() { 1.25 } else { 1.0 };
        let gear = if self.compact() { vec2(54.0, 50.0) } else { vec2(70.0, 68.0) };
        if widgets::icon_button(c, "table-menu", gear.x, gear.y, 46.0 * k, Icon::Gear, BtnStyle::Dark) && self.menu_open.is_none() {
            self.menu_open = Some(0.0);
        }
        if c.ui.back_pressed() && self.menu_open.is_none() && self.result.is_none() && self.summary.is_none() && self.sel_hand.is_none() && self.sel_table.is_empty() && self.chat_open <= 0.0 {
            self.menu_open = Some(0.0);
            c.ui.take_back();
        }
        // quick chat
        if self.result.is_none() && self.mode != Mode::Tutorial {
            let p = self.chat_button_pos(w);
            let open = self.chat_open > 0.0;
            let mut toggle = widgets::icon_button(c, "chat-btn", p.x, p.y, 42.0 * k, Icon::Chat, if open { BtnStyle::Brass } else { BtnStyle::Dark });
            // online: Enter opens the chat when no card is selected (with the keyboard cursor on
            // a card, Enter picks the card instead)
            let cursor = c.ui.nav.on && self.kcur.is_some();
            let free = self.menu_open.is_none() && self.summary.is_none() && self.sel_hand.is_none() && self.sel_table.is_empty() && !cursor && !c.ui.modal_open() && !c.ui.has_focus();
            if self.is_online() && !open && free && (c.ui.key(KeyCode::Enter) || c.ui.key(KeyCode::KpEnter)) {
                toggle = true;
            }
            if toggle {
                self.chat_open = if open { 0.0 } else { 0.001 };
            }
        }
    }

    fn draw_seat(&mut self, c: &mut Ctx, seat: usize) {
        let w = c.g.w;
        let p = self.avatar_pos(w, seat);
        let info = self.seats.get(seat).cloned().unwrap_or_default();
        let me = seat == self.me;
        let size = self.avatar_size(seat);
        let rad = size * 0.5;
        let rel = self.rel(seat);
        let active = self.turn == seat && self.summary.is_none() && self.result.is_none();
        let at = c.ui.smooth(hid(&("seat-active", seat)), if active { 1.0 } else { 0.0 }, 8.0);

        // plaque: dark leather with a brass edge, the portrait resting on its end
        let name = if me { c.save.profile.name.clone() } else { info.name.clone() };
        let country = if me { c.save.profile.country.clone() } else { info.country.clone() };
        let bot_tag = info.bot && self.is_online();
        let rating = (self.mode == Mode::Ranked && !info.bot && info.trophies > 0).then_some(info.trophies);
        let two_lines = bot_tag || rating.is_some();
        let fs = 18.0;
        let has_flag = !country.is_empty();
        let max_name = if me { 150.0 } else { 160.0 };
        let fs_name = c.g.fit(&name, fs, Style::Bold, max_name);
        let nw = c.g.measure(&name, fs_name, Style::Bold);
        let second = if bot_tag {
            c.g.measure_o(tr("bot"), &TextOpts::caps(11.0, TEXT_FAINT).track(0.16)) + 24.0
        } else if let Some(r) = rating {
            c.g.measure(&widgets::fmt_num(r as i64), 13.0, Style::Black) + 13.0 * 1.4 + 6.0 + LEAGUE_BADGE + 4.0
        } else {
            0.0
        };
        let inner = (nw + if has_flag { 28.0 } else { 0.0 }).max(second);
        let pw = rad + 14.0 + inner + 18.0;
        let ph = if two_lines { 48.0 } else { 36.0 };
        let leftward = rel == 1;
        let px = if leftward { p.x - pw } else { p.x };
        let py = p.y - ph * 0.5;
        c.g.soft_rect(px, py + 4.0, pw, ph, 8.0, 8.0, hexa(0x000000, 0.45));
        c.g.rrect(px, py, pw, ph, 8.0, Fill::v(alpha(PANEL_TOP, 0.94), alpha(PANEL_BOTTOM, 0.94)));
        c.g.stroke(px, py, pw, ph, 8.0, 1.0, alpha(BRASS, 0.55 + 0.35 * at));
        c.g.rrect(px + 8.0, py + 1.5, pw - 16.0, 1.0, 0.5, hexa(0xffe8b8, 0.08));
        let line1 = if two_lines { p.y - 9.0 } else { p.y };
        let line2 = p.y + 12.0;
        let mut tx = if leftward { p.x - rad - 14.0 } else { p.x + rad + 14.0 };
        if has_flag {
            let fx = if leftward { tx - 10.0 } else { tx + 10.0 };
            widgets::flag(c, &country, fx, line1, 13.0);
            tx += if leftward { -28.0 } else { 28.0 };
        }
        let name_o = TextOpts::body(fs_name, TEXT).no_shadow();
        c.g.text(&name, tx, line1, if leftward { name_o.right() } else { name_o.left() });
        let dx = if leftward { p.x - rad - 14.0 } else { p.x + rad + 14.0 };
        if bot_tag {
            let o = TextOpts::caps(11.0, TEXT_FAINT).track(0.16);
            let s = tr("bot");
            let sw = c.g.measure_o(s, &o);
            let ix = if leftward { dx - sw - 14.0 } else { dx + 7.0 };
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Robot), ix, line2, 14.0, TEXT_FAINT);
            c.g.text(s, if leftward { dx } else { dx + 18.0 }, line2, if leftward { o.right() } else { o.left() });
        } else if let Some(r) = rating {
            // the league's emblem, then the rating
            let tier = League::of(r).tier.index() as u8;
            if leftward {
                let rw = widgets::rating(c, dx, line2, r, 13.0, true);
                c.art.draw(&mut c.g, Art::League(tier), dx - rw - 4.0 - LEAGUE_BADGE * 0.5, line2, LEAGUE_BADGE, WHITE);
            } else {
                c.art.draw(&mut c.g, Art::League(tier), dx + LEAGUE_BADGE * 0.5, line2, LEAGUE_BADGE, WHITE);
                widgets::rating(c, dx + LEAGUE_BADGE + 4.0, line2, r, 13.0, false);
            }
        }

        // portrait, with a warm light when it is this seat's turn
        if at > 0.01 {
            c.g.glow(p.x, p.y, size * 1.6, hexa(0xffd890, 0.10 * at));
        }
        let look = if me { c.save.look() } else { info.look.clone() };
        // the level medallion goes on after the turn ring, which must not cross it
        widgets::avatar(c, p.x, p.y, size, &look, false);

        // turn ring, only where the turn has a clock (online, and offline with the timer on):
        // it empties clockwise and warms up
        if at > 0.01 {
            let r = rad + 5.0;
            let left = self.clock.filter(|(pl, _)| *pl == seat).map(|(_, l)| l).or_else(|| if me { self.driver.local_clock() } else { None });
            // no clock: the glow behind the portrait says whose turn it is
            if let Some(l) = left {
                let total = escova_core::protocol::TURN_SECONDS as f32;
                let f = (l / total).clamp(0.0, 1.0);
                let col = timer_color(f);
                c.g.ring(p.x, p.y, r + 1.5, 4.0, alpha(INK, 0.55 * at));
                c.g.arc(p.x, p.y, r, 2.5, TOP, TOP + TAU * f, alpha(col, at));
                if l <= 5.0 && l > 0.0 {
                    // small countdown in a dark medallion
                    let pulse = 0.75 + 0.25 * (1.0 - l.fract());
                    let (cx, cy) = (p.x + rad * 0.72, p.y - rad * 0.72);
                    c.g.push_alpha(at);
                    c.g.circle(cx, cy + 1.5, 15.0, hexa(0x000000, 0.4));
                    c.g.circle(cx, cy, 14.0, Fill::v(PANEL_TOP, PANEL_BOTTOM));
                    c.g.ring(cx, cy, 13.4, 1.2, alpha(col, pulse));
                    c.g.text(&format!("{}", l.ceil() as i32), cx, cy, TextOpts::label(15.0).color(col).no_shadow());
                    c.g.pop();
                }
            }
            // thinking: three small brass dots under the portrait
            if !me && self.idle() {
                c.g.push_alpha(at);
                for k in 0..3 {
                    let ph = (c.g.t * 3.0 - k as f32 * 0.8).sin() * 0.5 + 0.5;
                    c.g.circle(p.x - 10.0 + k as f32 * 10.0, p.y + rad + 13.0, 2.6, alpha(BRASS_HI, 0.3 + ph * 0.6));
                }
                c.g.pop();
            }
        }
        let r = size * 0.5;
        widgets::level_badge(c, p.x + r * 0.7, p.y + r * 0.66, size * 0.3, look.level as u32);
        if self.is_online() && !info.connected && !info.bot && !me {
            let (cx, cy) = (p.x - rad * 0.72, p.y - rad * 0.72);
            c.g.circle(cx, cy, 14.0, Fill::v(PANEL_TOP, PANEL_BOTTOM));
            c.g.ring(cx, cy, 13.4, 1.0, alpha(BAD, 0.8));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::WifiOff), cx, cy, 17.0, BAD);
        }
        if let Some((_, t)) = self.auto_play.iter().find(|(s, _)| *s == seat) {
            c.g.push_alpha((*t).min(1.0));
            widgets::tag(&mut c.g, p.x, p.y - rad - 14.0, tr("auto"), WINE, 0.0);
            c.g.pop();
        }
    }

    /// Score plaque: team names, escovas of the round and serif numerals.
    /// The score panel, top right.
    fn score_rect(&self, w: f32) -> Rect {
        let extra = (self.sides() - 2) as f32 * 34.0;
        if self.compact() {
            return Rect::new(w - 266.0, 16.0, 240.0, 114.0 + extra);
        }
        Rect::new(w - 306.0, 48.0, 262.0, 114.0 + extra)
    }

    fn draw_score(&mut self, c: &mut Ctx, w: f32) {
        let r = self.score_rect(w);
        c.g.soft_rect(r.x, r.y + 6.0, r.w, r.h, 10.0, 14.0, hexa(0x000000, 0.5));
        c.g.rrect(r.x, r.y, r.w, r.h, 10.0, Fill::v(alpha(PANEL_TOP, 0.96), alpha(PANEL_BOTTOM, 0.96)));
        c.g.stroke(r.x, r.y, r.w, r.h, 10.0, 1.2, alpha(BRASS, 0.7));
        c.g.stroke(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0, 6.0, 0.8, alpha(BRASS, 0.18));
        let mt = self.my_team();
        for (row, team) in self.side_order().into_iter().enumerate() {
            let y = r.y + 27.0 + row as f32 * 34.0;
            c.g.circle(r.x + 20.0, y, 3.5, team_color(team == mt));
            // pairs by their names, when they fit; the side's name otherwise
            let members = self.team_members(team);
            let (name, fs) = match c.g.fit(&members, 17.0, Style::Bold, 118.0) {
                fs if fs >= 13.5 => (members, fs),
                _ => {
                    let n = self.team_name(team);
                    let fs = c.g.fit(&n, 17.0, Style::Bold, 118.0);
                    (n, fs)
                }
            };
            c.g.text(&name, r.x + 32.0, y, TextOpts::body(fs, TEXT).no_shadow());
            // escovas this round
            let e = self.escovas[team];
            if e > 0 {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Broom), r.x + 170.0, y, 18.0, BRASS);
                c.g.text(&e.to_string(), r.x + 182.0, y, TextOpts::body(15.0, BRASS_HI).style(Style::Black).no_shadow());
                crate::a11y::reword(|n| trf("a11y_escovas", &[&n]));
            }
            let target = self.scores[team] as f32;
            let shown = c.ui.counter(hid(&("score", team)), target);
            let ticking = (shown - target).abs() > 0.4;
            let warm = c.ui.smooth(hid(&("scorewarm", team)), if ticking { 1.0 } else { 0.0 }, 5.0);
            let col = mix(TEXT, BRASS_HI, warm);
            c.g.text(&format!("{}", shown.round() as u32), r.x + r.w - 18.0, y + 1.0, TextOpts::label(26.0).right().color(col));
            crate::a11y::reword(|n| trf("a11y_score", &[&n]));
        }
        let fy = r.y + r.h - 17.0;
        widgets::separator(&mut c.g, r.x + 12.0, fy - 15.0, r.w - 24.0);
        let goal = crate::i18n::trn("to_points", self.cfg.target as u64, &[&self.cfg.target]);
        let round = if self.round > 0 { crate::i18n::trf("round_n", &[&self.round]) } else { String::new() };
        let rw = c.g.measure(&round, 14.0, Style::Bold);
        let fs = c.g.fit(&goal, 14.0, Style::Bold, r.w - 40.0 - rw - 12.0);
        c.g.text(&goal, r.x + 16.0, fy, TextOpts::body(fs, TEXT_DIM));
        if !round.is_empty() {
            c.g.text(&round, r.x + r.w - 16.0, fy, TextOpts::body(14.0, TEXT_DIM).right());
        }
        // the tournament this match belongs to
        if self.mode.tournament() || self.mode == Mode::ArenaOnline {
            crate::overlays::table_tag(c, self.mode, Rect::new(r.x - 262.0, r.y, 250.0, 38.0));
        }
    }

    /// Against the computer: how many people are online, on a small tab that hangs under the
    /// score panel (a person, a green dot, the number), once the server says.
    fn draw_online_count(&mut self, c: &mut Ctx, w: f32) {
        let n = c.online.players_online;
        let on = c.online.status == crate::online::Status::Online && n > 0;
        let a = c.ui.smooth(hid("online-count"), if on { 1.0 } else { 0.0 }, 3.0);
        if a < 0.02 {
            return;
        }
        let num = widgets::fmt_num(n as i64);
        let o = TextOpts::body(14.0, TEXT).style(Style::Black).left().no_shadow();
        let tw = c.g.measure_o(&num, &o);
        let p = self.score_rect(w);
        // the tab tucks under the panel's lower edge, which is drawn over it
        let (tuck, h) = (10.0, 26.0);
        let tab_w = 12.0 + 14.0 + 7.0 + 7.0 + 6.0 + tw + 13.0;
        let (x, y) = (p.x + 14.0, p.y + p.h - tuck);
        let cy = p.y + p.h + h * 0.5;
        c.g.push_alpha(a);
        c.g.soft_rect(x, y + 4.0, tab_w, tuck + h, 8.0, 8.0, hexa(0x000000, 0.4));
        c.g.rrect(x, y, tab_w, tuck + h, 8.0, alpha(PANEL_BOTTOM, 0.96));
        c.g.stroke(x, y, tab_w, tuck + h, 8.0, 1.0, alpha(BRASS, 0.55));
        let mut px = x + 12.0;
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::User), px + 7.0, cy, 14.0, TEXT_DIM);
        px += 14.0 + 7.0;
        let pulse = (c.ui.time * 0.6).fract();
        c.g.circle(px + 3.5, cy, 3.0 + pulse * 4.5, alpha(GOOD, 0.35 * (1.0 - pulse)));
        c.g.circle(px + 3.5, cy, 3.0, GOOD);
        px += 7.0 + 6.0;
        c.g.text(&num, px, cy, o);
        c.g.pop();
    }

    pub(super) fn draw_actions(&mut self, c: &mut Ctx, can: bool) {
        let w = c.g.w;
        let h = c.g.h;
        let show = c.ui.smooth(hid("act-show"), if can { 1.0 } else { 0.0 }, 10.0);
        if show > 0.02 {
            // table cards adding up to 15 and no hand card picked: the button tries the sopro. It
            // looks the same whether or not a 15 was left on the table (only the tutorial points
            // at it): noticing it is the player's part.
            let hinted = self.sopro_hinted();
            let sopro = self.sopro_attempt() || hinted;
            // (a capture being taught is never offered as a discard, whatever is picked so far)
            let capture = !self.sel_table.is_empty() || sopro || self.coach.as_ref().is_some_and(|co| co.captures());
            let label = if sopro { tr("sopro_take") } else if capture { tr("capture") } else { tr("lay_card") };
            let drop = (1.0 - out_cubic(show)) * 40.0;
            let r = if self.compact() { Rect::new(w - 290.0, h - 100.0 + drop, 250.0, 64.0) } else { Rect::new(w - 316.0, h - 132.0 + drop, 264.0, 72.0) };
            c.g.push_alpha(show);
            let btn = Btn::new(label)
                .style(if capture { BtnStyle::Brass } else { BtnStyle::Dark })
                .icon(if capture { Icon::Hand } else { Icon::Cards })
                .size(24.0)
                .enabled(if hinted { self.sopro_take().is_some() } else if sopro { true } else { self.sel_hand.is_some() })
                .pulse(if hinted { self.sopro_take().is_some() } else { self.sel_hand.is_some() && self.coach_ready() });
            if widgets::button(c, "table-action", r, btn) && can {
                if sopro {
                    self.commit_sopro(c);
                } else {
                    self.commit(c);
                }
            }
            if self.sel_hand.is_none() && self.coach.is_none() {
                let hint = if hinted { tr("sopro_hint") } else { tr("pick_a_card") };
                c.g.push_alpha(0.7 + 0.3 * (c.g.t * 1.6).sin().abs());
                // as wide as the button and a little more, inside the felt at any text size
                let fs = c.g.fit(hint, 18.0, Style::Italic, r.w + 24.0);
                c.g.text(hint, r.x + r.w * 0.5, r.y - 20.0, TextOpts::body(fs, TEXT_DIM).style(Style::Italic).center().shadow(hexa(0x000000, 0.5), 1.0));
                c.g.pop();
            }
            c.g.pop();
        }
        // whose turn
        // (not once every hand is played out: the round is ending, nobody's turn)
        if !can && self.summary.is_none() && self.result.is_none() && self.turn < self.n() && self.turn != self.me && self.round > 0 && self.hands.iter().any(|h| !h.is_empty()) {
            let name = self.name_of(self.turn);
            let s = crate::i18n::trf("turn_of", &[&name]);
            let a = c.ui.smooth(hid("turnlabel"), 1.0, 6.0);
            c.g.push_alpha(a);
            let tw = c.g.measure(&s, 18.0, Style::Bold) + 40.0;
            let (cx, cy) = self.turn_label_pos(w, h);
            c.g.rrect(cx - tw * 0.5, cy - 19.0, tw, 38.0, 8.0, hexa(0x0b0806, 0.6));
            c.g.stroke(cx - tw * 0.5, cy - 19.0, tw, 38.0, 8.0, 1.0, alpha(BRASS, 0.4));
            c.g.text(&s, cx, cy, TextOpts::body(18.0, TEXT).center());
            c.g.pop();
        } else {
            c.ui.smooth(hid("turnlabel"), 0.0, 6.0);
        }
        if self.waiting_server > 0.4 {
            let p = self.turn_label_pos(w, h);
            crate::app::spinner(&mut c.g, p.0, p.1, 16.0, BRASS_HI);
        }
    }

    /// Where "X's turn" shows, in the action button's place.
    fn turn_label_pos(&self, w: f32, h: f32) -> (f32, f32) {
        if self.compact() { (w - 165.0, h - 68.0) } else { (w - 184.0, h - 96.0) }
    }
}
