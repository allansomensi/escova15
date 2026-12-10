//! Match setup dialogs: quick match options, Journey stage details and the new venue reveal.

use escova_art::Icon;
use escova_core::ai::Level;
use escova_core::engine::MatchConfig;
use escova_core::protocol::Look;
use escova_sound::Sfx;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, JOURNEY, STAGES_PER_VENUE, TABLES};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn};

pub fn level_name(l: Level) -> &'static str {
    tr(["level_easy", "level_medium", "level_hard", "level_master"][l.index()])
}

/// Avatar shown for each difficulty: gold coin, pocket watch, sword, crown.
pub(super) const LEVEL_AVATARS: [u16; 4] = [3, 11, 5, 7];

/// Small brass diamonds showing a strength from 1 to `of`.
fn pips(g: &mut Gfx, cx: f32, cy: f32, n: usize, of: usize) {
    for k in 0..of {
        let x = cx + (k as f32 - (of as f32 - 1.0) * 0.5) * 18.0;
        if k < n {
            g.rrect_rot(x, cy, 9.0, 9.0, 1.0, std::f32::consts::FRAC_PI_4, BRASS);
        } else {
            g.stroke_rot(x, cy, 8.0, 8.0, 1.0, std::f32::consts::FRAC_PI_4, 1.0, alpha(BRASS, 0.5));
        }
    }
}

// ───────────────────────── quick match ─────────────────────────

pub struct PracticeSetup {
    t: f32,
    /// 0 a single match, 1 the Cup, 2 the Arena.
    tab: usize,
    tabs: super::tour::TourTabs,
}

impl PracticeSetup {
    pub fn new() -> PracticeSetup {
        PracticeSetup::at(0)
    }

    /// Opens on a tab: 0 a single match, 1 the Cup, 2 the Arena.
    pub fn at(tab: usize) -> PracticeSetup {
        let mut tabs = super::tour::TourTabs::default();
        tabs.arena_level = 1;
        PracticeSetup { t: 0.0, tab: tab.min(2), tabs }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let (r, close) = widgets::modal(c, "practice", 1060.0, 730.0, tr("play_offline"), self.t);
        widgets::modal_begin(c, self.t);
        // tabs
        let labels = [tr("tab_match"), tr("cup"), tr("arena")];
        let tw = r.w / labels.len() as f32;
        for (i, l) in labels.iter().enumerate() {
            let busy = match i {
                1 => c.save.tour.cup.as_ref().is_some_and(|cup| cup.playing() || cup.unseen),
                2 => c.save.tour.arena.as_ref().is_some_and(|a| !a.over || !a.shown),
                _ => false,
            };
            let icon = [Icon::Cards, Icon::Trophy, Icon::Swords][i];
            if widgets::icon_tab(c, ("practice-tab", i), Rect::new(r.x + i as f32 * tw, r.y - 16.0, tw, 50.0), l, icon, self.tab == i, u32::from(busy)) && self.tab != i {
                self.tab = i;
                c.ui.sound(crate::ui::UiSound::Tab);
            }
        }
        let body = Rect::new(r.x, r.y + 46.0, r.w, r.h - 46.0);
        let go = match self.tab {
            0 => self.single(c, body),
            1 => self.tabs.cup(c, body, self.t),
            _ => {
                if let Some(a) = c.save.tour.arena.as_mut()
                    && a.over
                    && !a.shown
                {
                    a.shown = true;
                    c.mark();
                }
                self.tabs.arena(c, body, self.t)
            }
        };
        widgets::modal_end(c);
        if let Some(go) = go {
            c.go(go);
            return false;
        }
        !close
    }

    /// A single match: opponents, table and points.
    fn single(&mut self, c: &mut Ctx, r: Rect) -> Option<Go> {
        let p = c.save.practice.clone();
        c.g.text(tr("practice_hint"), r.x + r.w * 0.5, r.y + 6.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        // opponents by strength
        let gap = 18.0;
        let tw = (r.w - 3.0 * gap) / 4.0;
        for (i, l) in Level::ALL.iter().enumerate() {
            let tile = Rect::new(r.x + i as f32 * (tw + gap), r.y + 36.0, tw, 220.0);
            let sel = p.level as usize == i;
            let resp = widgets::pressable_begin(c, hid(&("lvl", i)), tile, true);
            let s = c.ui.smooth(hid(&("lvl-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let look = Look { avatar: LEVEL_AVATARS[i], frame: i as u16 * 2, card_back: 0, level: 0 };
            widgets::avatar(c, tile.x + tile.w * 0.5, tile.y + 82.0, 112.0, &look, false);
            c.g.text(level_name(*l), tile.x + tile.w * 0.5, tile.y + 166.0, TextOpts::title(26.0).color(mix(TEXT, BRASS_HI, s)));
            pips(&mut c.g, tile.x + tile.w * 0.5, tile.y + 198.0, i + 1, 4);
            widgets::pressable_end(c);
            if resp.clicked {
                c.save.practice.level = i as u8;
                c.mark();
            }
        }
        // table options
        let oy = r.y + 292.0;
        let col = (r.w - 28.0) / 2.0;
        widgets::section(c, r.x, oy, tr("players"), col);
        let pl = [tr("mode_1v1"), tr("mode_1v1v1"), tr("mode_2v2")];
        let pi = p.players.clamp(2, 4) - 2;
        if let Some(i) = widgets::segmented(c, "pr-players", Rect::new(r.x, oy + 22.0, col, 52.0), &pl, pi) {
            c.save.practice.players = [2, 3, 4][i];
            c.mark();
        }
        // 2 vs 2 may deal the whole deck at once
        let x3 = r.x + col + 28.0;
        widgets::section(c, x3, oy, tr("cards_each"), col);
        if let Some(h) = hand_choice(c, "pr-hand", Rect::new(x3, oy + 22.0, col, 52.0), p.players, p.hand) {
            c.save.practice.hand = h;
            c.mark();
        }
        // rewards note
        let note = tr("practice_rewards");
        let nw = c.g.measure(note, 19.0, Style::Regular) + 36.0;
        let nx = r.x + r.w * 0.5 - nw * 0.5;
        c.art.draw_fit(&mut c.g, Art::Coin, nx + 12.0, oy + 124.0, 26.0, WHITE);
        c.g.text(note, nx + 36.0, oy + 124.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular));
        let play = tr("play");
        let go = widgets::button(c, "pr-go", Rect::new(r.x + r.w * 0.5 - 170.0, r.y + r.h - 72.0, 340.0, 72.0), Btn::new(play).felt().icon(Icon::Play).size(24.0));
        if go {
            let p = &c.save.practice;
            let level = Level::ALL[(p.level as usize).min(3)];
            let cfg = MatchConfig { players: p.players, target: escova_core::engine::TARGET, sevens: false, hand_size: p.hand }.sanitized();
            return Some(Go::Practice(level, cfg));
        }
        None
    }
}

/// Cards per player a 2 vs 2 match may deal.
pub const HANDS: [usize; 3] = [3, 9, 10];

/// The cards-per-player choice of a match setup: 3, 9 or 10 in 2 vs 2, and a plain "3"
/// (with what 2 vs 2 offers) for the other tables. Returns the new hand size when changed.
pub fn hand_choice(c: &mut Ctx, id: &str, r: Rect, players: usize, hand: usize) -> Option<usize> {
    if players == 4 {
        let hi = HANDS.iter().position(|&h| h == hand).unwrap_or(0);
        return widgets::segmented(c, id, r, &["3", "9", "10"], hi).map(|i| HANDS[i]);
    }
    let rad = (r.h * 0.18).min(10.0);
    c.g.rrect(r.x, r.y, r.w, r.h, rad, hexa(0x000000, 0.22));
    c.g.stroke(r.x, r.y, r.w, r.h, rad, 1.0, alpha(BRASS, 0.16));
    let note = tr("cards_each_fixed");
    let fs = c.g.fit(note, 16.0, Style::Regular, r.w - 24.0);
    c.g.text(note, r.x + r.w * 0.5, r.y + r.h * 0.5, TextOpts::body(fs, TEXT_FAINT).style(Style::Regular).center());
    None
}

// ───────────────────────── Journey stage ─────────────────────────

pub struct StageInfo {
    t: f32,
    i: usize,
}

impl StageInfo {
    pub fn new(i: usize) -> StageInfo {
        StageInfo { t: 0.0, i: i.min(JOURNEY.len() - 1) }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let st = &JOURNEY[self.i];
        let venue = (self.i / STAGES_PER_VENUE) as u8;
        let title = data::venue_name(venue);
        let tall = if st.guest.is_empty() { 0.0 } else { 80.0 };
        let (r, close) = widgets::modal(c, "stage", 900.0, 620.0 + tall, &title, self.t);
        widgets::modal_begin(c, self.t);
        let unlocked = self.i <= c.save.journey.next_stage();
        let stars = c.save.journey.stars[self.i];
        let cleared = c.save.journey.cleared[self.i];
        // opponent on a paper card
        let card = Rect::new(r.x, r.y + 6.0, 300.0, r.h - 100.0);
        widgets::sheet(&mut c.g, card, 12.0);
        let cx = card.x + card.w * 0.5;
        c.art.draw(&mut c.g, Art::Venue(venue), cx, card.y + card.h * 0.5, card.w * 0.86, alpha(WHITE, 0.08));
        let stage_label = trf("stage_n", &[&(self.i % STAGES_PER_VENUE + 1), &STAGES_PER_VENUE]);
        c.g.text(&stage_label, cx, card.y + 32.0, TextOpts::caps(14.0, TEXT_MUTED));
        let look = Look { avatar: data::stage_portrait(self.i), frame: st.frame, card_back: 0, level: (venue as u16 * 3 + 2).min(60) };
        widgets::avatar(c, cx, card.y + 150.0, 170.0, &look, true);
        let fs = c.g.fit(st.name, 32.0, Style::Display, card.w - 30.0);
        c.g.text(st.name, cx, card.y + 266.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        c.g.text(level_name(st.level), cx, card.y + 302.0, TextOpts::body(19.0, BRASS_LO).style(Style::Italic).center());
        pips(&mut c.g, cx, card.y + 330.0, st.level.index() + 1, 4);
        if !st.guest.is_empty() {
            let gy = card.y + card.h - 92.0;
            let look = Look { avatar: data::guest_portrait(self.i), frame: 1, card_back: 0, level: 0 };
            widgets::avatar(c, card.x + 50.0, gy, 58.0, &look, false);
            let lines = c.g.wrap(tr(st.guest_line), 15.0, Style::Italic, card.w - 106.0);
            let top = gy - (lines.len() as f32 - 1.0) * 9.5;
            for (k, l) in lines.iter().enumerate() {
                c.g.text(l, card.x + 88.0, top + k as f32 * 19.0, TextOpts::body(15.0, TEXT_MUTED).style(Style::Italic).left());
            }
        }
        c.g.text(crate::data::players_label(st.players), cx, card.y + card.h - 40.0, TextOpts::body(18.0, TEXT_MUTED).center());
        // objectives
        let ox = r.x + 330.0;
        let ow = r.w - 330.0;
        widgets::section(c, ox, r.y + 18.0, tr("objectives"), ow);
        let goals = [tr("goal_win").to_string(), trf("goal_escovas", &[&st.escovas]), trf("goal_margin", &[&st.margin])];
        for (k, g) in goals.iter().enumerate() {
            let y = r.y + 46.0 + k as f32 * 76.0;
            let row = Rect::new(ox, y, ow, 64.0);
            widgets::well(&mut c.g, row, 10.0);
            let pop = out_cubic((self.t - 0.12 - k as f32 * 0.08) / 0.3);
            c.g.push_alpha(pop.clamp(0.0, 1.0));
            widgets::star(c, ox + 36.0, y + 32.0, 34.0, (k as u8) < stars);
            let fs = c.g.fit(g, 21.0, Style::Bold, ow - 80.0);
            c.g.text(g, ox + 66.0, y + 32.0, TextOpts::body(fs, TEXT).style(Style::Bold));
            c.g.pop();
        }
        // rewards
        let ry = r.y + 300.0;
        widgets::section(c, ox, ry, if cleared { tr("replay_rewards") } else { tr("first_win_rewards") }, ow);
        let coins = crate::progress::journey_win_coins(self.i) + if cleared { 0 } else { st.coins };
        c.art.draw_fit(&mut c.g, Art::Coin, ox + 26.0, ry + 50.0, 38.0, WHITE);
        c.g.text(&widgets::fmt_num(coins), ox + 54.0, ry + 50.0, TextOpts::label(28.0).left().color(BRASS_HI));
        let last = self.i == JOURNEY.len() - 1;
        if last {
            // the prize only this stage gives, next to the coins
            let back = data::Item::new(data::Kind::Back, data::LEGEND_BACK);
            let owned = c.save.owns(back);
            let bx = ox + 250.0;
            super::draw_item(c, back, bx, ry + 58.0, 92.0);
            let pulse = 0.5 + 0.5 * (self.t * 2.2).sin();
            if !owned {
                c.g.glow(bx, ry + 58.0, 80.0, hexa(0xffe0a0, 0.05 + 0.05 * pulse));
            }
            let tw = ox + ow - (bx + 46.0);
            let fs = c.g.fit(tr("legend_prize"), 19.0, Style::Bold, tw);
            c.g.text(tr("legend_prize"), bx + 46.0, ry + 44.0, TextOpts::body(fs, BRASS_HI).style(Style::Bold).left());
            let hint = if owned { tr("owned") } else { tr("legend_prize_hint") };
            let fs = c.g.fit(hint, 16.0, Style::Italic, tw);
            c.g.text(hint, bx + 46.0, ry + 70.0, TextOpts::body(fs, TEXT_DIM).style(Style::Italic).left());
        } else {
            let fs = c.g.fit(tr("stars_bonus_hint"), 18.0, Style::Bold, ow);
            c.g.text(tr("stars_bonus_hint"), ox, ry + 100.0, TextOpts::body(fs, TEXT_DIM).left());
        }
        let label = if unlocked { tr("play") } else { tr("locked") };
        let go = widgets::button(
            c,
            "stage-go",
            Rect::new(ox + ow * 0.5 - 150.0, r.y + r.h - 76.0, 300.0, 76.0),
            Btn::new(label).felt().icon(if unlocked { Icon::Play } else { Icon::Lock }).enabled(unlocked).pulse(unlocked && !cleared).size(26.0),
        );
        widgets::modal_end(c);
        if go {
            c.go(Go::Journey(self.i));
            return false;
        }
        !close
    }
}

// ───────────────────────── new venue ─────────────────────────

pub struct VenueUnlock {
    t: f32,
    venue: u8,
}

impl VenueUnlock {
    pub fn new(venue: u8) -> VenueUnlock {
        VenueUnlock { t: 0.0, venue }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        let dt = c.g.dt;
        let first = self.t == 0.0;
        self.t += dt;
        if first {
            c.sfx(Sfx::Unlock);
        }
        let (w, h) = (c.g.w, c.g.h);
        let a = out_cubic(self.t / 0.35);
        let def = &TABLES.iter().find(|t| t.venue == Some(self.venue)).unwrap_or(&TABLES[0]);
        c.g.push_alpha(a);
        c.g.backdrop(mix(def.rail, hex(0x2a1d14), 0.4), hex(0x0e0a08), hexa(0xffffff, 0.04));
        // a slice of the venue's felt behind the emblem
        let fw = w * 0.62;
        let fh = h * 0.44;
        let fx = w * 0.5 - fw * 0.5;
        let fy = h * 0.37 - fh * 0.5;
        c.g.soft_rect(fx, fy + 16.0, fw, fh, 40.0, 40.0, hexa(0x000000, 0.55));
        c.g.rrect(fx - 14.0, fy - 14.0, fw + 28.0, fh + 28.0, 54.0, Fill::v(lighten(def.rail, 0.08), darken(def.rail, 0.25)));
        c.g.stroke(fx - 4.0, fy - 4.0, fw + 8.0, fh + 8.0, 44.0, 1.5, alpha(BRASS, 0.7));
        c.g.felt_round(fx, fy, fw, fh, 40.0, &def.felt);
        c.g.pop();
        if self.t - dt < 0.55 && self.t >= 0.55 {
            c.sfx(Sfx::LevelUp);
            c.fx.motes(w * 0.5, h * 0.36, 420.0, 26, hexa(0xffe7a0, 0.5));
        }
        let k = out_cubic((self.t - 0.25) / 0.7);
        if k > 0.0 {
            c.g.push_alpha(k);
            c.g.glow(w * 0.5, h * 0.36, 300.0, hexa(0xffe7a0, 0.22));
            c.art.draw(&mut c.g, Art::Venue(self.venue), w * 0.5, h * 0.37 + (1.0 - k) * 30.0, 300.0 * (0.94 + 0.06 * k), WHITE);
            c.g.pop();
        }
        let ta = out_cubic((self.t - 0.7) / 0.5);
        if ta > 0.0 {
            c.g.push_alpha(ta);
            c.g.text(&up(tr("new_venue")), w * 0.5, 72.0, TextOpts::caps(18.0, BRASS).track(0.3));
            widgets::ornament(&mut c.g, w * 0.5, 100.0, 260.0, alpha(BRASS, 0.8));
            let name = data::venue_name(self.venue);
            c.g.text(&name, w * 0.5, fy + fh + 74.0, TextOpts::title(58.0));
            let blurb = data::venue_blurb(self.venue);
            let lines = c.g.wrap(blurb, 22.0, Style::Italic, 760.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, w * 0.5, fy + fh + 128.0 + i as f32 * 30.0, TextOpts::body(22.0, TEXT_DIM).style(Style::Italic).center());
            }
            c.g.pop();
        }
        if self.t > 1.2 {
            let ok = tr("continue");
            if widgets::button(c, "venue-ok", Rect::new(w * 0.5 - 140.0, h - 112.0, 280.0, 70.0), Btn::new(ok).brass().size(24.0)) || c.ui.back_pressed() {
                return false;
            }
        }
        true
    }
}
