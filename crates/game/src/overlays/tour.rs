//! The offline tournaments as tabs of the offline play dialog: the Cup (choose a cup, then
//! follow the bracket round by round) and the Arena (choose a difficulty, then meet every
//! other player once and climb the standings).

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
    /// Seconds left to confirm giving up the Arena.
    giving_up: f32,
    /// Seconds left during which a button just put where another one was pressed takes no
    /// click: the second click of a double click on "New Cup" must not enter (and pay for)
    /// a Cup, nor the one on "Give up" confirm it.
    calm: f32,
}

/// How long [`TourTabs::calm`] lasts: longer than a double click.
const CALM: f32 = 0.5;

/// The metal of a Cup's trophy: bronze, silver, gold, and gold again for the Masters.
fn cup_metal(tier: u8) -> usize {
    (tier as usize).min(2)
}

fn cup_icon(tier: u8) -> Icon {
    if tier >= 3 { Icon::Crown } else { Icon::Trophy }
}

/// Mode of the paused match, if any.
fn paused_mode() -> Option<Mode> {
    crate::suspend::paused_mode()
}

fn look_of(e: &Entrant) -> Look {
    Look { avatar: e.avatar, frame: e.frame, card_back: 0, level: e.level }
}

/// A big "Play" style button at the bottom centre of `body`.
fn main_button(c: &mut Ctx, id: &str, body: Rect, label: &str, icon: Icon, enabled: bool) -> bool {
    let h = widgets::on_phone(c, 72.0, 62.0);
    let r = Rect::new(body.x + body.w * 0.5 - 170.0, body.y + body.h - h, 340.0, h);
    widgets::button(c, id, r, Btn::new(label).felt().icon(icon).size(24.0).enabled(enabled))
}

/// How much closer together the lines of a panel `h` high go, for content laid out for
/// `laid_for`: a phone's shorter panel packs them so the last one stays inside it.
fn packed(h: f32, laid_for: f32) -> f32 {
    (h / laid_for).clamp(0.8, 1.0)
}

/// What entering costs, centred on `y`: free, or the coins it takes (in red when the player
/// has fewer).
fn entry_fee(c: &mut Ctx, body: Rect, y: f32, fee: i64) {
    let short = c.save.coins < fee;
    let text = if fee == 0 { tr("entry_free").to_string() } else { trf("entry_fee", &[&widgets::fmt_num(fee)]) };
    let w = c.g.measure(&text, 18.0, Style::Bold) + 30.0;
    let x = body.x + body.w * 0.5 - w * 0.5;
    c.art.draw_fit(&mut c.g, Art::Coin, x + 10.0, y, 20.0, WHITE);
    let col = if short { hex(0xe0806a) } else if fee == 0 { TEXT_DIM } else { BRASS_HI };
    c.g.text(&text, x + 30.0, y, TextOpts::body(18.0, col).style(Style::Bold).left());
}

/// The table of the next Cup or Arena: alone or in pairs, and the cards each (nine or ten
/// only in pairs), centred on `y` above the main button.
fn table_row(c: &mut Ctx, id: &str, body: Rect, y: f32) {
    let o = TextOpts::caps(14.0, TEXT_DIM).left().track(0.12);
    let (pl, cl) = (up(tr("players")), up(tr("cards_each")));
    let (pw, cw) = (c.g.measure_o(&pl, &o), c.g.measure_o(&cl, &o));
    let (sw, hw, gap) = (230.0, 240.0, 44.0);
    let total = pw + 16.0 + sw + gap + cw + 16.0 + hw;
    let mut x = body.x + body.w * 0.5 - total * 0.5;
    let team = c.save.tour.team;
    c.g.text(&pl, x, y, o);
    x += pw + 16.0;
    if let Some(i) = widgets::segmented(c, &format!("tour-players-{id}"), Rect::new(x, y - 22.0, sw, 44.0), &[tr("mode_1v1"), tr("mode_2v2")], team as usize) {
        c.save.tour.team = i == 1;
        c.mark();
    }
    x += sw + gap;
    c.g.text(&cl, x, y, o);
    x += cw + 16.0;
    let (players, hand) = crate::tour::table_of(team, c.save.tour.hand);
    if let Some(h) = super::hand_choice(c, &format!("tour-hand-{id}"), Rect::new(x, y - 22.0, hw, 44.0), players, hand) {
        c.save.tour.hand = h as u8;
        c.mark();
    }
}

/// "2 vs 2 · 10 cards each" for a Cup or Arena played in pairs (empty alone).
fn table_note(team: bool, hand: u8) -> String {
    let (players, hand) = crate::tour::table_of(team, hand);
    if players != 4 {
        return String::new();
    }
    let mut s = tr("mode_2v2").to_string();
    if hand != 3 {
        s = format!("{s}  ·  {}", trf("cards_each_n", &[&hand]));
    }
    s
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
        self.calm = (self.calm - c.g.dt).max(0.0);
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
        // a phone's short screen: the same tile, tighter
        let short = c.g.compact();
        let (th, my, ms, ny, ly, sy, py, wy) =
            if short { (238.0, 62.0, 84.0, 124.0, 150.0, 168.0, 190.0, 218.0) } else { (300.0, 80.0, 104.0, 160.0, 190.0, 214.0, 242.0, 276.0) };
        for tier in 0..4u8 {
            let tile = Rect::new(body.x + tier as f32 * (tw + gap), body.y + 30.0, tw, th);
            let open = tour.cup_open(tier);
            let sel = self.cup_tier == tier && open;
            let resp = widgets::pressable_begin(c, hid(&("cup-tier", tier)), tile, open);
            let s = c.ui.smooth(hid(&("cup-tier-sel", tier)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let cx = tile.x + tile.w * 0.5;
            c.g.push_alpha(if open { 1.0 } else { 0.45 });
            if sel {
                c.g.glow(cx, tile.y + my, 90.0, hexa(0xffe7a0, 0.10));
            }
            super::profile::medal(c, cx, tile.y + my, ms, cup_icon(tier), open.then_some(cup_metal(tier)));
            let name = cup_name(tier);
            let fs = c.g.fit(name, 24.0, Style::Display, tile.w - 24.0);
            c.g.text(name, cx, tile.y + ny, TextOpts::title(fs).color(mix(TEXT, BRASS_HI, s)));
            let lv = level_name(Level::ALL[tier as usize]);
            c.g.text(lv, cx, tile.y + ly, TextOpts::body(17.0, TEXT_DIM).center());
            c.g.pop();
            widgets::separator(&mut c.g, tile.x + 16.0, tile.y + sy, tile.w - 32.0);
            if open {
                // the title's prize and the titles won
                let prize = CUP_COINS[tier as usize].iter().sum::<i64>();
                let txt = widgets::fmt_num(prize);
                let w = c.g.measure(&txt, 20.0, Style::Black) + 30.0;
                c.art.draw_fit(&mut c.g, Art::Coin, cx - w * 0.5 + 11.0, tile.y + py, 22.0, WHITE);
                c.g.text(&txt, cx - w * 0.5 + 30.0, tile.y + py, TextOpts::label(20.0).left().color(BRASS_HI));
                let won = tour.cups_won[tier as usize];
                let line = if won > 0 { trf("cup_titles", &[&won]) } else { tr("cup_no_title").to_string() };
                c.g.text(&line, cx, tile.y + wy, TextOpts::body(16.0, if won > 0 { BRASS } else { TEXT_FAINT }).center());
            } else {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx, tile.y + py, 20.0, TEXT_DIM);
                let need = trf("cup_locked", &[&cup_name(tier - 1)]);
                let lines = c.g.wrap(&need, 15.0, Style::Bold, tile.w - 24.0);
                for (k, l) in lines.iter().take(2).enumerate() {
                    c.g.text(l, cx, tile.y + wy - 8.0 + k as f32 * 19.0, TextOpts::body(15.0, TEXT_DIM).center());
                }
            }
            widgets::pressable_end(c);
            if resp.clicked && open {
                self.cup_tier = tier;
            }
        }
        // the rules
        let ry = body.y + if short { 292.0 } else { 372.0 };
        let rules = trf("cup_rules", &[&CUP_TARGET]);
        let w = c.g.measure(&rules, 19.0, Style::Regular) + 34.0;
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Swords), body.x + body.w * 0.5 - w * 0.5 + 11.0, ry, 22.0, BRASS);
        c.g.text(&rules, body.x + body.w * 0.5 - w * 0.5 + 34.0, ry, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).left());
        let fee = CUP_FEE[self.cup_tier.min(3) as usize];
        entry_fee(c, body, ry + if short { 28.0 } else { 34.0 }, fee);
        table_row(c, "cup", body, body.y + body.h - widgets::on_phone(c, 120.0, 104.0));
        if main_button(c, "cup-enter", body, tr("cup_enter"), Icon::Play, c.save.coins >= fee) && c.save.coins >= fee && self.calm <= 0.0 {
            self.calm = CALM;
            c.save.coins -= fee;
            let me = Entrant { name: c.save.profile.name.clone(), avatar: c.save.profile.avatar, frame: c.save.profile.frame, level: c.save.level as u16, power: 0 };
            let seed = crate::debug::seed().unwrap_or_else(|| c.fx.rng.next_u64() ^ c.now);
            let mut cup = Cup::new(self.cup_tier, c.save.journey.venue(), me, seed, c.now);
            (cup.team, cup.hand) = (c.save.tour.team, crate::tour::table_of(c.save.tour.team, c.save.tour.hand).1 as u8);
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
            let (x, y) = if c.g.compact() { (body.x + body.w * 0.5, body.y + body.h * 0.62) } else { (body.x + body.w - 110.0, body.y + 170.0) };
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
            round_name(cup.stage()).to_string()
        } else {
            tr(["cup_out_r16", "cup_out_0", "cup_out_1", "cup_out_2", "cup_champion"][(cup.finish() as usize).min(4)]).to_string()
        };
        let note = table_note(cup.team, cup.hand);
        let status = if note.is_empty() { status } else { format!("{status}  ·  {note}") };
        let nw = c.g.measure(cup_name(cup.tier), 24.0, Style::Display);
        c.g.text(&format!("·  {status}"), body.x + 64.0 + nw, hy + 7.0, TextOpts::body(19.0, if cup.won() { BRASS_HI } else { TEXT_DIM }).left());
        let won = widgets::fmt_num(cup.coins);
        let ww = c.g.measure(&won, 20.0, Style::Black);
        c.g.text(&won, body.x + body.w, hy + 6.0, TextOpts::label(20.0).right().color(BRASS_HI));
        c.art.draw_fit(&mut c.g, Art::Coin, body.x + body.w - ww - 16.0, hy + 6.0, 22.0, WHITE);
        let lab = up(tr("cup_prize_money"));
        c.g.text(&lab, body.x + body.w - ww - 34.0, hy + 7.0, TextOpts::caps(13.0, TEXT_DIM).right().track(0.12));
        widgets::separator(&mut c.g, body.x, body.y + 36.0, body.w);
        // the bracket
        let br = if c.g.compact() { Rect::new(body.x, body.y + 46.0, body.w, body.h - 116.0) } else { Rect::new(body.x, body.y + 50.0, body.w, body.h - 140.0) };
        self.draw_bracket(c, &cup, br);
        // what next
        let paused = paused_mode().is_some_and(|m| matches!(m, Mode::Cup(_)));
        if cup.playing() {
            let label = if paused { tr("resume") } else { round_name(cup.stage()) };
            if main_button(c, "cup-play", body, label, Icon::Play, true) && self.calm <= 0.0 {
                return Some(if paused { Go::Resume } else { Go::Cup });
            }
        } else if main_button(c, "cup-new", body, tr("cup_new"), Icon::Refresh, true) && self.calm <= 0.0 {
            self.choosing_cup = true;
            self.calm = CALM;
            self.cup_tier = cup.tier.min(3);
            // offer the next cup up once this one is won
            if cup.won() && c.save.tour.cup_open(cup.tier + 1) && cup.tier < 3 {
                self.cup_tier = cup.tier + 1;
            }
        }
        None
    }

    /// The rounds and the champion, left to right.
    fn draw_bracket(&mut self, c: &mut Ctx, cup: &Cup, r: Rect) {
        let rounds = cup.rounds();
        let first_ties = (1usize << rounds) / 2;
        // a phone's short screen: the halves meet in the middle at the final, so each side
        // stacks half the ties
        let mirror = c.g.compact() && rounds >= 2;
        let cols = if mirror { 2 * rounds - 1 } else { rounds + 1 };
        let gap = if mirror { 16.0 } else if rounds > 3 { 20.0 } else { 26.0 };
        let cw = (r.w - gap * (cols as f32 - 1.0)) / cols as f32;
        // the column of a tie, and whether it reads from the right
        let col_of = |round: usize, k: usize| -> (usize, bool) {
            let half = (first_ties >> round) / 2;
            // the final, and the left half, read from the left
            if !mirror || round + 1 == rounds || k < half {
                (round, false)
            } else {
                (cols - 1 - round, true)
            }
        };
        // sixteen players need slimmer rows (unless split in halves)
        let slim = first_ties > if mirror { 8 } else { 4 };
        let row_h = if slim { 25.0 } else { 34.0 };
        let (av, fs_name, fs_score) = if slim { (20.0, 14.5, 15.0) } else { (26.0, 16.0, 17.0) };
        let box_h = row_h * 2.0;
        // centres of the ties of each round
        let mut centres: Vec<Vec<f32>> = vec![];
        let per_side = if mirror { first_ties / 2 } else { first_ties };
        let first: Vec<f32> = (0..first_ties).map(|k| r.y + 22.0 + ((k % per_side) as f32 + 0.5) * (r.h - 22.0) / per_side as f32).collect();
        centres.push(first);
        for round in 1..rounds {
            let prev = &centres[round - 1];
            let next: Vec<f32> = prev.chunks(2).map(|p| (p[0] + p[1]) * 0.5).collect();
            centres.push(next);
        }
        let current = cup.round();
        let col_x = |col: usize| r.x + col as f32 * (cw + gap);
        for round in 0..rounds {
            let title = up(round_name(cup.stage_of(round)));
            let col = if round == current && cup.playing() { BRASS_HI } else { TEXT_DIM };
            let tfs = c.g.fit(&title, 13.0, Style::Bold, cw / 1.12);
            let heads = if mirror && round + 1 < rounds { vec![round, cols - 1 - round] } else { vec![round] };
            for h in heads {
                c.g.text(&title, col_x(h) + cw * 0.5, r.y + 4.0, TextOpts::caps(tfs, col).track(0.12));
            }
            let names = cup.alive.get(round);
            for (k, &cy) in centres[round].iter().enumerate() {
                let (cl, rtl) = col_of(round, k);
                let x = col_x(cl);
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
                        c.g.text("—", bx.x + 18.0, ry, TextOpts::body(fs_name, TEXT_FAINT).left());
                        continue;
                    };
                    let Some(ent) = cup.entrants.get(e as usize) else { continue };
                    let score = tie.map(|t| t.score[slot]);
                    let lost = tie.is_some_and(|t| t.winner() != e);
                    let me = e == 0;
                    let look = if me { c.save.look() } else { look_of(ent) };
                    c.g.push_alpha(if lost { 0.5 } else { 1.0 });
                    widgets::avatar(c, bx.x + 8.0 + av * 0.5, ry, av, &look, false);
                    let sw = if score.is_some() { 30.0 } else { 0.0 };
                    let name = if me { c.save.profile.name.clone() } else { ent.name.clone() };
                    let nx = bx.x + 14.0 + av;
                    let fs = c.g.fit(&name, fs_name, Style::Bold, bx.x + bx.w - nx - sw - 8.0);
                    let tc = if me { BRASS_HI } else { TEXT };
                    c.g.text(&name, nx, ry, TextOpts::body(fs, tc).left());
                    if let Some(s) = score {
                        c.g.text(&s.to_string(), bx.x + bx.w - 10.0, ry, TextOpts::label(fs_score).right().color(if lost { TEXT_DIM } else { BRASS_HI }));
                    }
                    c.g.pop();
                }
                // the line to the next round (leftwards from the right half)
                let nx = if rtl { x - gap } else { x + cw };
                let line = if tie.is_some() { alpha(BRASS, 0.6) } else { alpha(BRASS, 0.2) };
                if round + 1 < rounds {
                    let ncy = centres[round + 1][k / 2];
                    let (near, far) = if rtl { (nx + gap * 0.5, nx) } else { (nx, nx + gap * 0.5) };
                    c.g.rrect(near, cy - 0.6, gap * 0.5, 1.2, 0.6, line);
                    let (y0, y1) = if cy < ncy { (cy, ncy) } else { (ncy, cy) };
                    c.g.rrect(nx + gap * 0.5 - 0.6, y0, 1.2, y1 - y0, 0.6, line);
                    c.g.rrect(far, ncy - 0.6, gap * 0.5, 1.2, 0.6, line);
                } else if !mirror {
                    c.g.rrect(nx, cy - 0.6, gap, 1.2, 0.6, line);
                }
            }
        }
        // the champion: a column of its own, or under the final in the middle
        let final_y = centres[rounds - 1][0];
        if mirror {
            let cx = col_x(rounds - 1) + cw * 0.5;
            let top = final_y + box_h * 0.5;
            c.g.text(&up(tr("champion")), cx, top + 22.0, TextOpts::caps(13.0, TEXT_DIM).track(0.12));
            let k = self.reveal.map(|t| out_back(t / 0.6)).unwrap_or(1.0);
            let my = top + 66.0;
            let Some(w) = cup.champion() else {
                super::profile::medal(c, cx, my, 60.0, cup_icon(cup.tier), None);
                return;
            };
            let me = w == 0;
            if me {
                c.g.glow(cx, my, 90.0 * k, hexa(0xffe7a0, 0.14));
            }
            super::profile::medal(c, cx, my, 60.0 * k.max(0.01), cup_icon(cup.tier), Some(cup_metal(cup.tier)));
            let ent = cup.entrants.get(w as usize).cloned().unwrap_or_default();
            let name = if me { c.save.profile.name.clone() } else { ent.name.clone() };
            let fs = c.g.fit(&name, 17.0, Style::Bold, cw + gap * 2.0);
            c.g.text(&name, cx, my + 46.0, TextOpts::body(fs, if me { BRASS_HI } else { TEXT }).center());
            return;
        }
        let x = r.x + rounds as f32 * (cw + gap);
        let cy = final_y;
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
                let ent = cup.entrants.get(w as usize).cloned().unwrap_or_default();
                let look = if me { c.save.look() } else { look_of(&ent) };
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
        self.calm = (self.calm - c.g.dt).max(0.0);
        let paused = paused_mode().is_some_and(|m| matches!(m, Mode::Arena(_)));
        match c.save.tour.arena.clone().filter(|a| a.valid()) {
            Some(a) if a.over => self.arena_summary(c, body, &a, t),
            Some(a) => self.arena_live(c, body, &a, paused),
            None => self.arena_choice(c, body),
        }
    }

    fn arena_choice(&mut self, c: &mut Ctx, body: Rect) -> Option<Go> {
        let short = c.g.compact();
        // tile height, avatar (centre, size), name, separator, coins per win
        let (th, ay, av, ny, sy, py) = if short { (184.0, 62.0, 80.0, 122.0, 144.0, 164.0) } else { (240.0, 76.0, 100.0, 152.0, 180.0, 210.0) };
        let gap = 18.0;
        let tw = (body.w - 3.0 * gap) / 4.0;
        for (i, l) in Level::ALL.iter().enumerate() {
            let tile = Rect::new(body.x + i as f32 * (tw + gap), body.y + 30.0, tw, th);
            let sel = self.arena_level as usize == i;
            let resp = widgets::pressable_begin(c, hid(&("arena-lvl", i)), tile, true);
            let s = c.ui.smooth(hid(&("arena-lvl-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let cx = tile.x + tile.w * 0.5;
            let look = Look { avatar: super::play::LEVEL_AVATARS[i], frame: i as u16 * 2, card_back: 0, level: 0 };
            widgets::avatar(c, cx, tile.y + ay, av, &look, false);
            c.g.text(level_name(*l), cx, tile.y + ny, TextOpts::title(26.0).color(mix(TEXT, BRASS_HI, s)));
            widgets::separator(&mut c.g, tile.x + 16.0, tile.y + sy, tile.w - 32.0);
            // coins for each win
            let per = trf("arena_per_win", &[&ARENA_WIN_COINS[i]]);
            let fs = c.g.fit(&per, 18.0, Style::Bold, tile.w - 60.0);
            let w = c.g.measure(&per, fs, Style::Bold) + 28.0;
            c.art.draw_fit(&mut c.g, Art::Coin, cx - w * 0.5 + 10.0, tile.y + py, 20.0, WHITE);
            c.g.text(&per, cx - w * 0.5 + 28.0, tile.y + py, TextOpts::body(fs, BRASS_HI).left());
            widgets::pressable_end(c);
            if resp.clicked {
                self.arena_level = i as u8;
            }
        }
        // the rules, one line each
        let lines = [
            (Icon::Swords, trf("arena_rules_all", &[&ARENA_ROUNDS, &ARENA_TARGET])),
            (Icon::Star, trf("arena_rules_points", &[&ARENA_WIN])),
            (Icon::Medal, tr("arena_rules_podium").to_string()),
        ];
        let mut y = body.y + if short { 234.0 } else { 306.0 };
        for (icon, l) in &lines {
            let fs = c.g.fit(l, 18.0, Style::Regular, body.w - 60.0);
            let w = c.g.measure(l, fs, Style::Regular) + 32.0;
            let x = body.x + body.w * 0.5 - w * 0.5;
            c.art.draw_fit(&mut c.g, Art::Icon(*icon), x + 10.0, y, 20.0, BRASS);
            c.g.text(l, x + 32.0, y, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
            y += if short { 26.0 } else { 30.0 };
        }
        let best = c.save.tour.arena_best_place;
        if best > 0 {
            let best = trf("arena_best_finish", &[&trf("arena_place", &[&best])]);
            c.g.text(&best, body.x + body.w * 0.5, y + 4.0, TextOpts::body(16.0, TEXT_FAINT).style(Style::Italic).center());
        }
        let fee = ARENA_FEE[self.arena_level.min(3) as usize];
        entry_fee(c, body, y + if best > 0 { 34.0 } else { 6.0 }, fee);
        table_row(c, "arena", body, body.y + body.h - widgets::on_phone(c, 120.0, 104.0));
        if main_button(c, "arena-start", body, tr("arena_start"), Icon::Play, c.save.coins >= fee) && c.save.coins >= fee && self.calm <= 0.0 {
            self.calm = CALM;
            c.save.coins -= fee;
            let me = Entrant { name: c.save.profile.name.clone(), avatar: c.save.profile.avatar, frame: c.save.profile.frame, level: c.save.level as u16, power: 0 };
            let seed = crate::debug::seed().unwrap_or_else(|| c.fx.rng.next_u64() ^ c.now);
            let mut arena = Arena::new(self.arena_level, c.save.journey.venue(), me, seed, c.now);
            (arena.team, arena.hand) = (c.save.tour.team, crate::tour::table_of(c.save.tour.team, c.save.tour.hand).1 as u8);
            c.save.tour.arena = Some(arena);
            self.reveal = None;
            self.giving_up = 0.0;
            c.mark();
            c.sfx(Sfx::CardDeal);
        }
        None
    }

    /// The standings, first to last, with the medal places marked.
    fn standings(&mut self, c: &mut Ctx, r: Rect, a: &Arena) {
        let order = a.standings();
        let head = 26.0;
        let row_h = ((r.h - head) / order.len().max(1) as f32).min(56.0);
        // columns from the right: points, difference, wins, played
        let cols = [
            (tr("arena_col_points"), 58.0),
            (tr("arena_col_diff"), 70.0),
            (tr("arena_col_wins"), 44.0),
            (tr("arena_col_played"), 44.0),
        ];
        let mut x = r.x + r.w - 10.0;
        let mut xs = [0.0f32; 4];
        for (k, (label, w)) in cols.iter().enumerate() {
            xs[k] = x - w * 0.5;
            let fs = c.g.fit(&up(label), 12.0, Style::Bold, w / 1.1);
            c.g.text(&up(label), xs[k], r.y + head * 0.5, TextOpts::caps(fs, TEXT_DIM).track(0.08));
            x -= w;
        }
        let names_end = x - 6.0;
        let next = a.opponent();
        let started = a.round() > 0;
        for (pos, &e) in order.iter().enumerate() {
            let Some(ent) = a.entrants.get(e as usize) else { continue };
            let row = a.rows[e as usize];
            let me = e == 0;
            let rr = Rect::new(r.x, r.y + head + pos as f32 * row_h, r.w, row_h - 4.0);
            let cy = rr.y + rr.h * 0.5;
            c.g.rrect(rr.x, rr.y, rr.w, rr.h, 8.0, Fill::v(alpha(SURFACE_TOP, if me { 1.0 } else { 0.6 }), alpha(SURFACE_BOTTOM, if me { 1.0 } else { 0.6 })));
            if me {
                c.g.stroke(rr.x, rr.y, rr.w, rr.h, 8.0, 1.2, alpha(BRASS_HI, 0.8));
            } else if next == Some(e) {
                c.g.stroke(rr.x, rr.y, rr.w, rr.h, 8.0, 1.0, alpha(BRASS, 0.45 + 0.25 * (c.g.t * 3.0).sin()));
            }
            // the place: a medal on the podium once there is something to rank
            let px = rr.x + 24.0;
            match arena_medal(pos + 1).filter(|_| started) {
                Some(m) => super::profile::medal(c, px, cy, rr.h * 0.72, Icon::Medal, Some(m as usize)),
                None => {
                    c.g.text(&(pos + 1).to_string(), px, cy, TextOpts::label(17.0).color(TEXT_DIM));
                }
            }
            let look = if me { c.save.look() } else { look_of(ent) };
            let av = (rr.h - 8.0).min(34.0);
            widgets::avatar(c, rr.x + 50.0 + av * 0.5, cy, av, &look, false);
            let name = if me { c.save.profile.name.clone() } else { ent.name.clone() };
            let nx = rr.x + 60.0 + av;
            let fs = c.g.fit(&name, 17.0, Style::Bold, names_end - nx);
            c.g.text(&name, nx, cy, TextOpts::body(fs, if me { BRASS_HI } else { TEXT }).left());
            let diff = row.diff();
            let diff_s = if diff > 0 { format!("+{diff}") } else { diff.to_string().replace('-', "−") };
            c.g.text(&row.points().to_string(), xs[0], cy, TextOpts::label(19.0).color(if me { BRASS_HI } else { TEXT }));
            c.g.text(&diff_s, xs[1], cy, TextOpts::body(16.0, TEXT_DIM).center());
            c.g.text(&row.wins.to_string(), xs[2], cy, TextOpts::body(16.0, TEXT_DIM).center());
            c.g.text(&row.played.to_string(), xs[3], cy, TextOpts::body(16.0, TEXT_DIM).center());
        }
    }

    /// The player's matches so far as a row of marks: won, lost, the next one, to come.
    fn run_marks(&mut self, c: &mut Ctx, cx: f32, y: f32, a: &Arena) {
        let n = ARENA_ROUNDS;
        let (d, gap) = (26.0, 10.0);
        let x0 = cx - (n as f32 * d + (n as f32 - 1.0) * gap) * 0.5 + d * 0.5;
        for k in 0..n {
            let x = x0 + k as f32 * (d + gap);
            let res = a.results.get(k).and_then(|v| v.first()).map(|t| t.score[0] > t.score[1]);
            match res {
                Some(true) => {
                    c.g.circle(x, y, d * 0.5, Fill::v(BRASS_HI, BRASS));
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), x, y, d * 0.6, hex(0x2a1c10));
                }
                Some(false) => {
                    c.g.circle(x, y, d * 0.5, alpha(BAD, 0.55));
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Close), x, y, d * 0.5, alpha(TEXT, 0.9));
                }
                None => {
                    let now = k == a.round() && !a.over;
                    let p = if now { 0.5 + 0.5 * (c.g.t * 3.0).sin() } else { 0.0 };
                    c.g.circle(x, y, d * 0.5, alpha(SURFACE_BOTTOM, 0.9));
                    c.g.ring(x, y, d * 0.5, if now { 1.6 } else { 1.0 }, if now { mix(BRASS, BRASS_HI, p) } else { alpha(BRASS, 0.3) });
                    c.g.text(&(k + 1).to_string(), x, y, TextOpts::body(13.0, if now { BRASS_HI } else { TEXT_FAINT }).center().no_shadow());
                }
            }
        }
    }

    fn arena_live(&mut self, c: &mut Ctx, body: Rect, a: &Arena, paused: bool) -> Option<Go> {
        self.giving_up = (self.giving_up - c.g.dt).max(0.0);
        let split = (body.w * 0.6).floor();
        // the standings on the left
        let left = Rect::new(body.x, body.y + 6.0, split - 20.0, body.h - 96.0);
        self.standings(c, left, a);
        // the next match on the right
        let right = Rect::new(body.x + split, body.y + 6.0, body.w - split, body.h - 96.0);
        let cx = right.x + right.w * 0.5;
        let v = packed(right.h, 372.0);
        widgets::well(&mut c.g, right, 12.0);
        let round = trf("arena_round", &[&(a.round() + 1).min(ARENA_ROUNDS), &ARENA_ROUNDS]);
        c.g.text(&up(&round), cx, right.y + 30.0 * v, TextOpts::caps(15.0, BRASS_HI).track(0.14));
        let mut level = trf("arena_level", &[&level_name(a.level())]);
        let note = table_note(a.team, a.hand);
        if !note.is_empty() {
            level = format!("{level}  ·  {note}");
        }
        c.g.text(&level, cx, right.y + 56.0 * v, TextOpts::body(15.0, TEXT_DIM).style(Style::Regular).center());
        self.run_marks(c, cx, right.y + 96.0 * v, a);
        widgets::separator(&mut c.g, right.x + 24.0, right.y + 130.0 * v, right.w - 48.0);
        if let Some(foe) = a.opponent().and_then(|o| a.entrants.get(o as usize).map(|e| (o, e.clone()))) {
            let (o, ent) = foe;
            c.g.text(&up(tr("arena_next_foe")), cx, right.y + 158.0 * v, TextOpts::caps(13.0, TEXT_DIM).track(0.14));
            let bob = (c.g.t * 1.6).sin() * 2.0;
            c.g.glow(cx, right.y + 236.0 * v, 100.0 * v, hexa(0xffe7a0, 0.07));
            widgets::avatar(c, cx, right.y + 236.0 * v + bob, 112.0 * v, &look_of(&ent), false);
            let fs = c.g.fit(&ent.name, 26.0, Style::Display, right.w - 40.0);
            c.g.text(&ent.name, cx, right.y + 318.0 * v, TextOpts::title(fs));
            let place = a.standings().iter().position(|&i| i == o).map_or(0, |p| p + 1);
            let row = a.rows[o as usize];
            let line = if a.round() > 0 { format!("{} · {}", trf("arena_place", &[&place]), trf("arena_pts", &[&row.points()])) } else { trf("level_n", &[&ent.level]) };
            c.g.text(&line, cx, right.y + 350.0 * v, TextOpts::body(17.0, TEXT_DIM).center());
        }
        // give up: asks once more before every match left is counted as lost
        let er = Rect::new(body.x, body.y + body.h - 60.0, 200.0, 52.0);
        let armed = self.giving_up > 0.0;
        let label = if armed { tr("confirm") } else { tr("arena_give_up") };
        if widgets::button(c, "arena-end", er, Btn::new(label).wine().size(17.0)) && self.calm <= 0.0 {
            if armed {
                if paused {
                    c.drop_suspended();
                }
                let coins = c.save.arena_abandon();
                if coins > 0 {
                    c.fx.fly(vec2(cx, body.y + 160.0), c.coins_pos, 8, Art::Coin, 40.0);
                }
                self.giving_up = 0.0;
                c.mark();
            } else {
                self.giving_up = 4.0;
                self.calm = CALM;
            }
        }
        if armed {
            let q = tr("arena_give_up_q");
            let lines = c.g.wrap(q, 14.0, Style::Regular, body.w * 0.5 - 170.0 - 220.0);
            for (k, l) in lines.iter().take(3).enumerate() {
                let y = er.y + er.h * 0.5 + (k as f32 - (lines.len().min(3) as f32 - 1.0) * 0.5) * 17.0;
                c.g.text(l, er.x + er.w + 12.0, y, TextOpts::body(14.0, TEXT_DIM).style(Style::Regular).left());
            }
        }
        let label = if paused { tr("resume") } else { tr("arena_next") };
        if main_button(c, "arena-next", body, label, Icon::Play, true) && self.calm <= 0.0 {
            return Some(if paused { Go::Resume } else { Go::Arena });
        }
        None
    }

    fn arena_summary(&mut self, c: &mut Ctx, body: Rect, a: &Arena, t: f32) -> Option<Go> {
        let place = a.place();
        let medal = arena_medal(place);
        let split = (body.w * 0.6).floor();
        let right = Rect::new(body.x + split, body.y + 6.0, body.w - split, body.h - 96.0);
        let cx = right.x + right.w * 0.5;
        let v = packed(right.h, 410.0);
        if self.reveal.is_none() && t > 0.3 {
            self.reveal = Some(0.0);
            if medal.is_some() {
                celebrate(c, cx, right.y + 130.0 * v, medal == Some(2));
            }
        }
        if let Some(r) = &mut self.reveal {
            *r += c.g.dt;
        }
        let k = self.reveal.map(|t| out_back(t / 0.6)).unwrap_or(0.0);
        let left = Rect::new(body.x, body.y + 6.0, split - 20.0, body.h - 96.0);
        self.standings(c, left, a);
        widgets::well(&mut c.g, right, 12.0);
        c.g.text(&up(tr("arena_over")), cx, right.y + 30.0 * v, TextOpts::caps(15.0, TEXT_DIM).track(0.14));
        if medal == Some(2) {
            c.g.glow(cx, right.y + 130.0 * v, 130.0 * v * k, hexa(0xffe7a0, 0.14));
        }
        super::profile::medal(c, cx, right.y + 130.0 * v, 128.0 * v * k.max(0.01), Icon::Medal, medal.map(|m| m as usize));
        let place_s = trf("arena_place", &[&place]);
        c.g.text(&place_s, cx, right.y + 226.0 * v, TextOpts::title(32.0).color(if medal.is_some() { BRASS_HI } else { TEXT }));
        let line = match medal {
            Some(m) => medal_name(m).to_string(),
            None => tr("no_medal").to_string(),
        };
        c.g.text(&line, cx, right.y + 262.0 * v, TextOpts::body(18.0, if medal.is_some() { BRASS } else { TEXT_DIM }).center());
        self.run_marks(c, cx, right.y + 306.0 * v, a);
        let me = a.me();
        let rec = trf("arena_summary", &[&me.wins, &me.played, &a.best_streak]);
        let fs = c.g.fit(&rec, 16.0, Style::Regular, right.w - 28.0);
        c.g.text(&rec, cx, right.y + 342.0 * v, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).center());
        let coins = a.coins();
        if coins > 0 {
            let txt = format!("+{}", widgets::fmt_num(coins));
            let w = c.g.measure(&txt, 24.0, Style::Black) + 34.0;
            c.art.draw_fit(&mut c.g, Art::Coin, cx - w * 0.5 + 13.0, right.y + 384.0 * v, 26.0, WHITE);
            c.g.text(&txt, cx - w * 0.5 + 34.0, right.y + 384.0 * v, TextOpts::label(24.0).left().color(BRASS_HI));
        }
        if main_button(c, "arena-new", body, tr("arena_new"), Icon::Refresh, true) && self.calm <= 0.0 {
            self.calm = CALM;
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
            let text = format!("{} · {}", cup_name(cup.tier), round_name(cup.stage()));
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
            let text = trf("arena_round", &[&(a.round() + 1).min(ARENA_ROUNDS), &ARENA_ROUNDS]);
            let right = trf("arena_pts", &[&a.me().points()]);
            tag(c, r, Icon::Swords, &text, Some((right, a.streak, false)));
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
            let mut x = r.x + r.w - 16.0;
            let fs = c.g.fit(text, 17.0, Style::Black, r.w - 54.0 - c.g.measure(&pts, 15.0, Style::Bold) - if streak >= 2 { 46.0 } else { 10.0 });
            c.g.text(text, r.x + 38.0, cy, TextOpts::label(fs).left().color(col));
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
