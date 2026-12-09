//! The offline tournaments as tabs of the offline play dialog: the Cup (choose a cup, then
//! follow the bracket round by round) and the Arena (choose a difficulty, then play against
//! the clock).

use escova_art::Icon;
use escova_core::ai::Level;
use escova_core::protocol::Look;
use escova_sound::Sfx;
use macroquad::prelude::*;

use super::play::level_name;
use crate::app::Ctx;
use crate::assets::Art;
use crate::data;
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::progress::Mode;
use crate::scenes::Go;
use crate::tour::*;
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn};

/// What the Cup and Arena tabs remember between frames.
#[derive(Default)]
pub struct TourTabs {
    pub cup_tier: u8,
    pub arena_level: u8,
    /// The finished Cup was put away to choose a new one.
    choosing_cup: bool,
    /// Seconds since the end of the Cup or Arena was first shown (celebration).
    reveal: Option<f32>,
}

/// The metal of a Cup's trophy: bronze, silver, gold, and gold again for the Masters.
fn cup_metal(tier: u8) -> usize {
    (tier as usize).min(2)
}

fn cup_icon(tier: u8) -> Icon {
    if tier >= 3 { Icon::Crown } else { Icon::Trophy }
}

/// Mode of the paused match, if any.
fn paused_mode() -> Option<Mode> {
    crate::suspend::load().map(|s| s.mode)
}

fn look_of(e: &Entrant) -> Look {
    Look { avatar: e.avatar, frame: e.frame, card_back: 0, level: e.level }
}

/// A big "Play" style button at the bottom centre of `body`.
fn main_button(c: &mut Ctx, id: &str, body: Rect, label: &str, icon: Icon, enabled: bool) -> bool {
    let r = Rect::new(body.x + body.w * 0.5 - 170.0, body.y + body.h - 72.0, 340.0, 72.0);
    widgets::button(c, id, r, Btn::new(label).felt().icon(icon).size(24.0).enabled(enabled))
}

fn celebrate(c: &mut Ctx, x: f32, y: f32, big: bool) {
    c.sfx(if big { Sfx::Victory } else { Sfx::LevelUp });
    c.fx.confetti(x, y, if big { 90 } else { 40 }, data::fx_palette(0), if big { 1.0 } else { 0.7 });
    c.fx.motes(x, y, 260.0, 16, alpha(BRASS_HI, 0.6));
}

// ───────────────────────── Cup ─────────────────────────

impl TourTabs {
    /// The Cup tab. Returns where to go when a match starts.
    pub fn cup(&mut self, c: &mut Ctx, body: Rect, t: f32) -> Option<Go> {
        let show_bracket = c.save.tour.cup.as_ref().is_some_and(|cup| cup.playing() || !self.choosing_cup);
        if show_bracket {
            self.cup_bracket(c, body, t)
        } else {
            self.cup_choice(c, body)
        }
    }

    fn cup_choice(&mut self, c: &mut Ctx, body: Rect) -> Option<Go> {
        let tour = c.save.tour.clone();
        if !tour.cup_open(self.cup_tier) {
            self.cup_tier = 0;
        }
        let gap = 18.0;
        let tw = (body.w - 3.0 * gap) / 4.0;
        for tier in 0..4u8 {
            let tile = Rect::new(body.x + tier as f32 * (tw + gap), body.y + 30.0, tw, 300.0);
            let open = tour.cup_open(tier);
            let sel = self.cup_tier == tier && open;
            let resp = widgets::pressable_begin(c, hid(&("cup-tier", tier)), tile, open);
            let s = c.ui.smooth(hid(&("cup-tier-sel", tier)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let cx = tile.x + tile.w * 0.5;
            c.g.push_alpha(if open { 1.0 } else { 0.45 });
            if sel {
                c.g.glow(cx, tile.y + 80.0, 90.0, hexa(0xffe7a0, 0.10));
            }
            super::profile::medal(c, cx, tile.y + 80.0, 104.0, cup_icon(tier), open.then_some(cup_metal(tier)));
            let name = cup_name(tier);
            let fs = c.g.fit(name, 24.0, Style::Display, tile.w - 24.0);
            c.g.text(name, cx, tile.y + 160.0, TextOpts::title(fs).color(mix(TEXT, BRASS_HI, s)));
            let lv = level_name(Level::ALL[tier as usize]);
            c.g.text(lv, cx, tile.y + 190.0, TextOpts::body(17.0, TEXT_DIM).center());
            c.g.pop();
            widgets::separator(&mut c.g, tile.x + 16.0, tile.y + 214.0, tile.w - 32.0);
            if open {
                // the title's prize and the titles won
                let prize = CUP_COINS[tier as usize].iter().sum::<i64>();
                let txt = widgets::fmt_num(prize);
                let w = c.g.measure(&txt, 20.0, Style::Black) + 30.0;
                c.art.draw_fit(&mut c.g, Art::Coin, cx - w * 0.5 + 11.0, tile.y + 242.0, 22.0, WHITE);
                c.g.text(&txt, cx - w * 0.5 + 30.0, tile.y + 242.0, TextOpts::label(20.0).left().color(BRASS_HI));
                let won = tour.cups_won[tier as usize];
                let line = if won > 0 { trf("cup_titles", &[&won]) } else { tr("cup_no_title").to_string() };
                c.g.text(&line, cx, tile.y + 276.0, TextOpts::body(16.0, if won > 0 { BRASS } else { TEXT_FAINT }).center());
            } else {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx, tile.y + 242.0, 20.0, TEXT_DIM);
                let need = trf("cup_locked", &[&cup_name(tier - 1)]);
                let lines = c.g.wrap(&need, 15.0, Style::Bold, tile.w - 24.0);
                for (k, l) in lines.iter().take(2).enumerate() {
                    c.g.text(l, cx, tile.y + 268.0 + k as f32 * 19.0, TextOpts::body(15.0, TEXT_DIM).center());
                }
            }
            widgets::pressable_end(c);
            if resp.clicked && open {
                self.cup_tier = tier;
            }
        }
        // the rules
        let ry = body.y + 372.0;
        let rules = trf("cup_rules", &[&CUP_TARGET]);
        let w = c.g.measure(&rules, 19.0, Style::Regular) + 34.0;
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Swords), body.x + body.w * 0.5 - w * 0.5 + 11.0, ry, 22.0, BRASS);
        c.g.text(&rules, body.x + body.w * 0.5 - w * 0.5 + 34.0, ry, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).left());
        if main_button(c, "cup-enter", body, tr("cup_enter"), Icon::Play, true) {
            let me = Entrant { name: c.save.profile.name.clone(), avatar: c.save.profile.avatar, frame: c.save.profile.frame, level: c.save.level as u16, power: 0 };
            let seed = crate::debug::seed().unwrap_or_else(|| c.fx.rng.next_u64() ^ c.now);
            let cup = Cup::new(self.cup_tier, c.save.journey.venue(), me, seed, c.now);
            c.save.tour.start_cup(cup);
            c.mark();
            self.choosing_cup = false;
            self.reveal = None;
            c.sfx(Sfx::CardDeal);
        }
        None
    }

    fn cup_bracket(&mut self, c: &mut Ctx, body: Rect, t: f32) -> Option<Go> {
        let cup = c.save.tour.cup.clone()?;
        // the end of the Cup, shown for the first time
        if cup.unseen && t > 0.35 {
            if let Some(cp) = c.save.tour.cup.as_mut() {
                cp.unseen = false;
            }
            c.mark();
            self.reveal = Some(0.0);
            let champion = cup.champion() == Some(0);
            let (x, y) = (body.x + body.w - 110.0, body.y + 170.0);
            if champion {
                celebrate(c, x, y, true);
            } else {
                c.sfx(Sfx::Whoosh);
            }
        }
        if let Some(r) = &mut self.reveal {
            *r += c.g.dt;
        }
        // header: the cup, the round, the prize money
        let hy = body.y + 8.0;
        super::profile::medal(c, body.x + 22.0, hy + 6.0, 40.0, cup_icon(cup.tier), Some(cup_metal(cup.tier)));
        c.g.text(cup_name(cup.tier), body.x + 52.0, hy + 6.0, TextOpts::title(24.0).left());
        let status = if cup.playing() {
            round_name(cup.round()).to_string()
        } else {
            tr(["cup_out_0", "cup_out_1", "cup_out_2", "cup_champion"][cup.finish() as usize]).to_string()
        };
        let nw = c.g.measure(cup_name(cup.tier), 24.0, Style::Display);
        c.g.text(&format!("·  {status}"), body.x + 64.0 + nw, hy + 7.0, TextOpts::body(19.0, if cup.finish() == 3 { BRASS_HI } else { TEXT_DIM }).left());
        let won = widgets::fmt_num(cup.coins);
        let ww = c.g.measure(&won, 20.0, Style::Black);
        c.g.text(&won, body.x + body.w, hy + 6.0, TextOpts::label(20.0).right().color(BRASS_HI));
        c.art.draw_fit(&mut c.g, Art::Coin, body.x + body.w - ww - 16.0, hy + 6.0, 22.0, WHITE);
        let lab = up(tr("cup_prize_money"));
        c.g.text(&lab, body.x + body.w - ww - 34.0, hy + 7.0, TextOpts::caps(13.0, TEXT_DIM).right().track(0.12));
        widgets::separator(&mut c.g, body.x, body.y + 36.0, body.w);
        // the bracket
        let br = Rect::new(body.x, body.y + 50.0, body.w, body.h - 140.0);
        self.draw_bracket(c, &cup, br);
        // what next
        let paused = paused_mode().is_some_and(|m| matches!(m, Mode::Cup(_)));
        if cup.playing() {
            let label = if paused { tr("resume") } else { round_name(cup.round()) };
            if main_button(c, "cup-play", body, label, Icon::Play, true) {
                return Some(if paused { Go::Resume } else { Go::Cup });
            }
        } else if main_button(c, "cup-new", body, tr("cup_new"), Icon::Refresh, true) {
            self.choosing_cup = true;
            self.cup_tier = cup.tier.min(3);
            // offer the next cup up once this one is won
            if cup.finish() == 3 && c.save.tour.cup_open(cup.tier + 1) && cup.tier < 3 {
                self.cup_tier = cup.tier + 1;
            }
        }
        None
    }

    /// Quarterfinals, semifinals, final and the champion, left to right.
    fn draw_bracket(&mut self, c: &mut Ctx, cup: &Cup, r: Rect) {
        let cols = CUP_ROUNDS + 1;
        let gap = 26.0;
        let cw = (r.w - gap * (cols as f32 - 1.0)) / cols as f32;
        let row_h = 34.0;
        let box_h = row_h * 2.0;
        // centres of the ties of each round
        let mut centres: Vec<Vec<f32>> = vec![];
        let first: Vec<f32> = (0..CUP_SIZE / 2).map(|k| r.y + 22.0 + (k as f32 + 0.5) * (r.h - 22.0) / (CUP_SIZE / 2) as f32).collect();
        centres.push(first);
        for round in 1..CUP_ROUNDS {
            let prev = &centres[round - 1];
            let next: Vec<f32> = prev.chunks(2).map(|p| (p[0] + p[1]) * 0.5).collect();
            centres.push(next);
        }
        let current = cup.round();
        for round in 0..CUP_ROUNDS {
            let x = r.x + round as f32 * (cw + gap);
            let title = up(round_name(round));
            let col = if round == current && cup.playing() { BRASS_HI } else { TEXT_DIM };
            c.g.text(&title, x + cw * 0.5, r.y + 4.0, TextOpts::caps(13.0, col).track(0.12));
            let names = cup.alive.get(round);
            for (k, &cy) in centres[round].iter().enumerate() {
                let bx = Rect::new(x, cy - box_h * 0.5, cw, box_h);
                let tie = cup.ties.get(round).and_then(|v| v.get(k)).copied();
                let a = names.and_then(|n| n.get(k * 2)).copied();
                let b = names.and_then(|n| n.get(k * 2 + 1)).copied();
                let mine = a == Some(0) || b == Some(0);
                let live = mine && round == current && cup.playing();
                // the box
                let pulse = if live { 0.5 + 0.5 * (c.g.t * 3.0).sin() } else { 0.0 };
                c.g.soft_rect(bx.x, bx.y + 3.0, bx.w, bx.h, 8.0, 8.0, hexa(0x000000, 0.35));
                c.g.rrect(bx.x, bx.y, bx.w, bx.h, 8.0, Fill::v(SURFACE_TOP, SURFACE_BOTTOM));
                let edge = if live { mix(BRASS, BRASS_HI, pulse) } else if mine { alpha(BRASS, 0.7) } else { alpha(BRASS, 0.25) };
                c.g.stroke(bx.x, bx.y, bx.w, bx.h, 8.0, if live { 1.6 } else { 1.0 }, edge);
                c.g.rrect(bx.x + 8.0, bx.y + row_h - 0.5, bx.w - 16.0, 1.0, 0.5, alpha(BRASS, 0.15));
                for (slot, who) in [a, b].into_iter().enumerate() {
                    let ry = bx.y + row_h * (slot as f32 + 0.5);
                    let Some(e) = who else {
                        c.g.text("—", bx.x + 18.0, ry, TextOpts::body(16.0, TEXT_FAINT).left());
                        continue;
                    };
                    let ent = &cup.entrants[e as usize];
                    let score = tie.map(|t| t.score[slot]);
                    let lost = tie.is_some_and(|t| t.winner() != e);
                    let me = e == 0;
                    let look = if me { c.save.look() } else { look_of(ent) };
                    c.g.push_alpha(if lost { 0.5 } else { 1.0 });
                    widgets::avatar(c, bx.x + 20.0, ry, 26.0, &look, false);
                    let sw = if score.is_some() { 34.0 } else { 0.0 };
                    let name = if me { c.save.profile.name.clone() } else { ent.name.clone() };
                    let fs = c.g.fit(&name, 16.0, Style::Bold, bx.w - 44.0 - sw - 10.0);
                    let tc = if me { BRASS_HI } else { TEXT };
                    c.g.text(&name, bx.x + 40.0, ry, TextOpts::body(fs, tc).left());
                    if let Some(s) = score {
                        c.g.text(&s.to_string(), bx.x + bx.w - 12.0, ry, TextOpts::label(17.0).right().color(if lost { TEXT_DIM } else { BRASS_HI }));
                    }
                    c.g.pop();
                }
                // the line to the next round
                let nx = x + cw;
                let line = if tie.is_some() { alpha(BRASS, 0.6) } else { alpha(BRASS, 0.2) };
                if round + 1 < CUP_ROUNDS {
                    let ncy = centres[round + 1][k / 2];
                    c.g.rrect(nx, cy - 0.6, gap * 0.5, 1.2, 0.6, line);
                    let (y0, y1) = if cy < ncy { (cy, ncy) } else { (ncy, cy) };
                    c.g.rrect(nx + gap * 0.5 - 0.6, y0, 1.2, y1 - y0, 0.6, line);
                    c.g.rrect(nx + gap * 0.5, ncy - 0.6, gap * 0.5, 1.2, 0.6, line);
                } else {
                    c.g.rrect(nx, cy - 0.6, gap, 1.2, 0.6, line);
                }
            }
        }
        // the champion
        let x = r.x + CUP_ROUNDS as f32 * (cw + gap);
        let cy = centres[CUP_ROUNDS - 1][0];
        let cx = x + cw * 0.5;
        c.g.text(&up(tr("champion")), cx, r.y + 4.0, TextOpts::caps(13.0, TEXT_DIM).track(0.12));
        let k = self.reveal.map(|t| out_back(t / 0.6)).unwrap_or(1.0);
        match cup.champion() {
            Some(w) => {
                let me = w == 0;
                if me {
                    c.g.glow(cx, cy - 30.0, 120.0 * k, hexa(0xffe7a0, 0.14));
                }
                super::profile::medal(c, cx, cy - 30.0, 86.0 * k.max(0.01), cup_icon(cup.tier), Some(cup_metal(cup.tier)));
                let ent = &cup.entrants[w as usize];
                let look = if me { c.save.look() } else { look_of(ent) };
                widgets::avatar(c, cx, cy + 46.0, 52.0, &look, false);
                let name = if me { c.save.profile.name.clone() } else { ent.name.clone() };
                let fs = c.g.fit(&name, 19.0, Style::Bold, cw);
                c.g.text(&name, cx, cy + 86.0, TextOpts::body(fs, if me { BRASS_HI } else { TEXT }).center());
            }
            None => {
                super::profile::medal(c, cx, cy - 10.0, 86.0, cup_icon(cup.tier), None);
                c.g.text("?", cx, cy + 56.0, TextOpts::title(26.0).color(TEXT_FAINT));
            }
        }
    }
}

// ───────────────────────── Arena ─────────────────────────

/// "12:34"
pub fn clock_text(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl TourTabs {
    /// The Arena tab. Returns where to go when a match starts.
    pub fn arena(&mut self, c: &mut Ctx, body: Rect, t: f32) -> Option<Go> {
        let paused = paused_mode().is_some_and(|m| matches!(m, Mode::Arena(_)));
        // time ran out between matches: the Arena ends here
        if !paused && let Some(step) = c.save.arena_close() {
            c.mark();
            if step.coins > 0 {
                let from = vec2(body.x + body.w * 0.5, body.y + 160.0);
                c.fx.fly(from, c.coins_pos, 10, Art::Coin, 40.0);
            }
        }
        match c.save.tour.arena.clone() {
            Some(a) if a.over => self.arena_summary(c, body, &a, t),
            Some(a) => self.arena_live(c, body, &a, paused),
            None => self.arena_choice(c, body),
        }
    }

    fn arena_choice(&mut self, c: &mut Ctx, body: Rect) -> Option<Go> {
        let gap = 18.0;
        let tw = (body.w - 3.0 * gap) / 4.0;
        for (i, l) in Level::ALL.iter().enumerate() {
            let tile = Rect::new(body.x + i as f32 * (tw + gap), body.y + 30.0, tw, 240.0);
            let sel = self.arena_level as usize == i;
            let resp = widgets::pressable_begin(c, hid(&("arena-lvl", i)), tile, true);
            let s = c.ui.smooth(hid(&("arena-lvl-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let cx = tile.x + tile.w * 0.5;
            let look = Look { avatar: super::play::LEVEL_AVATARS[i], frame: i as u16 * 2, card_back: 0, level: 0 };
            widgets::avatar(c, cx, tile.y + 76.0, 100.0, &look, false);
            c.g.text(level_name(*l), cx, tile.y + 152.0, TextOpts::title(26.0).color(mix(TEXT, BRASS_HI, s)));
            widgets::separator(&mut c.g, tile.x + 16.0, tile.y + 180.0, tile.w - 32.0);
            let per = trf("arena_per_win", &[&ARENA_WIN[i]]);
            c.g.text(&per, cx, tile.y + 210.0, TextOpts::body(18.0, BRASS_HI).center());
            widgets::pressable_end(c);
            if resp.clicked {
                self.arena_level = i as u8;
            }
        }
        // the rules, one line each
        let lines = [
            (Icon::Hourglass, trf("arena_rules_time", &[&((ARENA_SECONDS / 60.0) as u32), &ARENA_TARGET])),
            (Icon::Flame, tr("arena_rules_streak").to_string()),
            (Icon::Medal, trf("arena_rules_medals", &[&ARENA_MEDALS[0], &ARENA_MEDALS[1], &ARENA_MEDALS[2]])),
        ];
        let mut y = body.y + 306.0;
        for (icon, l) in &lines {
            let w = c.g.measure(l, 18.0, Style::Regular) + 32.0;
            let x = body.x + body.w * 0.5 - w * 0.5;
            c.art.draw_fit(&mut c.g, Art::Icon(*icon), x + 10.0, y, 20.0, BRASS);
            c.g.text(l, x + 32.0, y, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).left());
            y += 30.0;
        }
        if c.save.tour.arena_best > 0 {
            let best = trf("arena_best", &[&c.save.tour.arena_best]);
            c.g.text(&best, body.x + body.w * 0.5, y + 4.0, TextOpts::body(16.0, TEXT_FAINT).style(Style::Italic).center());
        }
        if main_button(c, "arena-start", body, tr("arena_start"), Icon::Play, true) {
            c.save.tour.arena = Some(Arena::new(self.arena_level, c.now));
            c.mark();
            return Some(Go::Arena);
        }
        None
    }

    fn arena_live(&mut self, c: &mut Ctx, body: Rect, a: &Arena, paused: bool) -> Option<Go> {
        let cx = body.x + body.w * 0.5;
        // the clock
        let top = body.y + 40.0;
        c.g.text(&up(tr("arena_time_left")), cx, top, TextOpts::caps(14.0, TEXT_DIM).track(0.14));
        let low = a.left < 60.0;
        let col = if low { mix(BAD, BRASS_HI, 0.5 + 0.5 * (c.g.t * 4.0).sin()) } else { BRASS_HI };
        let tw = c.g.measure(&clock_text(a.left), 64.0, Style::Display);
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Hourglass), cx - tw * 0.5 - 30.0, top + 50.0, 34.0, BRASS);
        c.g.text(&clock_text(a.left), cx, top + 50.0, TextOpts::title(64.0).color(col));
        c.g.text(&trf("arena_level", &[&level_name(a.level())]), cx, top + 98.0, TextOpts::body(17.0, TEXT_DIM).center());
        // three counters
        let cw = 220.0;
        let y = body.y + 186.0;
        let stats = [
            (Icon::Star, tr("arena_points"), a.points.to_string()),
            (Icon::Flame, tr("arena_streak"), a.streak.to_string()),
            (Icon::Swords, tr("arena_record"), format!("{}–{}", a.wins, a.played - a.wins)),
        ];
        for (i, (icon, label, value)) in stats.iter().enumerate() {
            let r = Rect::new(cx + (i as f32 - 1.5) * (cw + 16.0) + 8.0, y, cw, 62.0);
            widgets::stat_row(c, r, *icon, label, value);
        }
        // medals: a bar with the three marks
        let br = Rect::new(body.x + 80.0, body.y + 300.0, body.w - 160.0, 10.0);
        let max = ARENA_MEDALS[2] as f32 * 1.15;
        let p = c.ui.smooth(hid("arena-bar"), (a.points as f32 / max).min(1.0), 4.0);
        widgets::bar_brass(&mut c.g, br, p);
        for (m, &need) in ARENA_MEDALS.iter().enumerate() {
            let x = br.x + br.w * need as f32 / max;
            let got = a.points >= need;
            super::profile::medal(c, x, br.y + 5.0, 34.0, Icon::Medal, got.then_some(m));
            c.g.text(&need.to_string(), x, br.y + 38.0, TextOpts::body(14.0, if got { BRASS_HI } else { TEXT_DIM }).center());
        }
        let next = trf("arena_next_win", &[&a.next_win()]);
        c.g.text(&next, cx, body.y + 384.0, TextOpts::body(18.0, if a.next_win() > ARENA_WIN[a.level as usize] { BRASS_HI } else { TEXT_DIM }).center());
        // end early (the time only runs while playing, so an Arena can wait as long as needed)
        let er = Rect::new(body.x, body.y + body.h - 60.0, 200.0, 52.0);
        if widgets::button(c, "arena-end", er, Btn::new(tr("arena_end_now")).wine().size(17.0)) {
            if paused {
                c.save.tour_forfeit(Mode::Arena(a.level()), [0, 0]);
                c.drop_suspended();
            }
            if let Some(ar) = c.save.tour.arena.as_mut() {
                ar.left = 0.0;
            }
            c.mark();
        }
        let label = if paused { tr("resume") } else { tr("arena_next") };
        if main_button(c, "arena-next", body, label, Icon::Play, true) {
            return Some(if paused { Go::Resume } else { Go::Arena });
        }
        None
    }

    fn arena_summary(&mut self, c: &mut Ctx, body: Rect, a: &Arena, t: f32) -> Option<Go> {
        let medal = arena_medal(a.points);
        if self.reveal.is_none() && t > 0.3 {
            self.reveal = Some(0.0);
            if medal.is_some() {
                celebrate(c, body.x + body.w * 0.5, body.y + 110.0, medal == Some(2));
            }
        }
        if let Some(r) = &mut self.reveal {
            *r += c.g.dt;
        }
        let k = self.reveal.map(|t| out_back(t / 0.6)).unwrap_or(0.0);
        let cx = body.x + body.w * 0.5;
        c.g.text(tr("arena_over"), cx, body.y + 20.0, TextOpts::title(30.0));
        super::profile::medal(c, cx, body.y + 120.0, 120.0 * k.max(0.01), Icon::Medal, medal.map(|m| m as usize));
        let line = match medal {
            Some(m) => medal_name(m).to_string(),
            None => tr("no_medal").to_string(),
        };
        c.g.text(&line, cx, body.y + 210.0, TextOpts::title(26.0).color(if medal.is_some() { BRASS_HI } else { TEXT_DIM }));
        let pts = trf("arena_points_n", &[&a.points]);
        c.g.text(&pts, cx, body.y + 252.0, TextOpts::label(30.0).color(TEXT));
        let rec = trf("arena_summary", &[&a.wins, &a.played, &a.best_streak]);
        c.g.text(&rec, cx, body.y + 290.0, TextOpts::body(18.0, TEXT_DIM).center());
        let coins = a.points as i64 * ARENA_COINS_PER_POINT + medal.map(|m| ARENA_MEDAL_COINS[m as usize]).unwrap_or(0);
        if coins > 0 {
            let txt = format!("+{}", widgets::fmt_num(coins));
            let w = c.g.measure(&txt, 24.0, Style::Black) + 34.0;
            c.art.draw_fit(&mut c.g, Art::Coin, cx - w * 0.5 + 13.0, body.y + 336.0, 26.0, WHITE);
            c.g.text(&txt, cx - w * 0.5 + 34.0, body.y + 336.0, TextOpts::label(24.0).left().color(BRASS_HI));
        }
        if a.points > 0 && a.points >= c.save.tour.arena_best {
            c.g.text(tr("arena_new_best"), cx, body.y + 374.0, TextOpts::body(17.0, BRASS).style(Style::Italic).center());
        }
        if main_button(c, "arena-new", body, tr("arena_new"), Icon::Refresh, true) {
            self.arena_level = a.level;
            c.save.tour.arena = None;
            self.reveal = None;
            c.mark();
        }
        None
    }
}

/// The tournament line under the score plaque at the table.
pub fn table_tag(c: &mut Ctx, mode: Mode, r: Rect) {
    match mode {
        Mode::Cup(_) => {
            let Some(cup) = c.save.tour.cup.as_ref() else { return };
            let text = format!("{} · {}", cup_name(cup.tier), round_name(cup.round().min(CUP_ROUNDS - 1)));
            let icon = cup_icon(cup.tier);
            tag(c, r, icon, &text, None);
        }
        Mode::ArenaOnline => {
            let now = c.online.arena_now();
            let (start, end) = escova_core::protocol::arena_event(now);
            let me = c.online.arena.as_ref().filter(|(i, _)| i.start == start).and_then(|(i, _)| i.me.clone());
            let text = if now < end { clock_text((end - now) as f32) } else { tr("arena_over").to_string() };
            let right = trf("arena_pts", &[&me.as_ref().map(|m| m.points).unwrap_or(0)]);
            tag(c, r, Icon::Hourglass, &text, Some((right, me.map(|m| m.streak).unwrap_or(0), false)));
        }
        Mode::Arena(_) => {
            let Some(a) = c.save.tour.arena.as_ref() else { return };
            let text = clock_text(a.left);
            let right = trf("arena_pts", &[&a.points]);
            let streak = a.streak;
            let low = a.left < 60.0;
            tag(c, r, Icon::Hourglass, &text, Some((right, streak, low)));
        }
        _ => {}
    }
}

fn tag(c: &mut Ctx, r: Rect, icon: Icon, text: &str, arena: Option<(String, u32, bool)>) {
    c.g.soft_rect(r.x, r.y + 4.0, r.w, r.h, r.h * 0.5, 10.0, hexa(0x000000, 0.4));
    c.g.rrect(r.x, r.y, r.w, r.h, r.h * 0.5, Fill::v(alpha(PANEL_TOP, 0.94), alpha(PANEL_BOTTOM, 0.94)));
    c.g.stroke(r.x, r.y, r.w, r.h, r.h * 0.5, 1.0, alpha(BRASS, 0.55));
    let cy = r.y + r.h * 0.5;
    c.art.draw_fit(&mut c.g, Art::Icon(icon), r.x + 22.0, cy, 18.0, BRASS);
    match arena {
        None => {
            let fs = c.g.fit(text, 15.0, Style::Bold, r.w - 50.0);
            c.g.text(text, r.x + 38.0, cy, TextOpts::body(fs, TEXT).left().no_shadow());
        }
        Some((pts, streak, low)) => {
            let col = if low { mix(BAD, TEXT, 0.5 + 0.5 * (c.g.t * 4.0).sin()) } else { TEXT };
            c.g.text(text, r.x + 38.0, cy, TextOpts::label(17.0).left().color(col));
            let mut x = r.x + r.w - 16.0;
            c.g.text(&pts, x, cy, TextOpts::body(15.0, BRASS_HI).right().no_shadow());
            x -= c.g.measure(&pts, 15.0, Style::Bold) + 10.0;
            if streak >= 2 {
                let s = format!("{streak}");
                c.g.text(&s, x, cy, TextOpts::body(15.0, BRASS_HI).style(Style::Black).right().no_shadow());
                x -= c.g.measure(&s, 15.0, Style::Black) + 10.0;
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Flame), x, cy, 16.0, hex(0xe39a3b));
            }
        }
    }
}
