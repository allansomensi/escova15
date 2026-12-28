//! The league road: the seven leagues as a staircase climbing to the Settebello. Each step
//! shows its league's emblem, where it starts, the coins it pays once and the prizes it
//! unlocks; the gilding of the steps spreads up to the player's rating, and the player
//! stands on their step.

use escova_art::{Icon, LEAGUE_COUNT};
use escova_core::ranking::{League, LADDER};
use macroquad::prelude::*;

use super::{draw_item, ItemView, Overlay};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, Item, Source};
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets;

const N: usize = LEAGUE_COUNT as usize;
/// Height of the first step's face: room for the name, where it starts, its reward and its
/// divisions.
const FACE: f32 = 198.0;

/// Stone of each league's step and the metal of its trim, matching its emblem: bronze,
/// copper, silver and gold for the suits, then gold on navy, burgundy and emerald.
struct Stone {
    top: u32,
    bottom: u32,
    trim_hi: u32,
    trim_lo: u32,
}

const STONES: [Stone; N] = [
    Stone { top: 0x4a3626, bottom: 0x261a10, trim_hi: 0xd3bd8e, trim_lo: 0x6e5a32 },
    Stone { top: 0x5a3024, bottom: 0x2c140c, trim_hi: 0xeab088, trim_lo: 0x8a4a24 },
    Stone { top: 0x3c434c, bottom: 0x1c2026, trim_hi: 0xeceef2, trim_lo: 0x7d838e },
    Stone { top: 0x4e3c1c, bottom: 0x261a08, trim_hi: 0xf6e3a6, trim_lo: 0x9a7426 },
    Stone { top: 0x26385c, bottom: 0x101a2e, trim_hi: 0xf6e3a6, trim_lo: 0x9a7426 },
    Stone { top: 0x76202e, bottom: 0x360a12, trim_hi: 0xf6e3a6, trim_lo: 0x9a7426 },
    Stone { top: 0x1f6c52, bottom: 0x0a2e22, trim_hi: 0xfff0c0, trim_lo: 0xb48a3c },
];

/// Rating where league `t` starts.
fn start(t: usize) -> i32 {
    LADDER.iter().find(|s| s.0.index() == t).map(|s| s.2).unwrap_or(0)
}

/// Where each step of league `t` starts, as a fraction of the league's span (its divisions).
fn divisions(t: usize) -> Vec<f32> {
    if t + 1 >= N {
        return vec![];
    }
    let (a, b) = (start(t), start(t + 1));
    LADDER.iter().filter(|s| s.0.index() == t && s.2 > a).map(|s| (s.2 - a) as f32 / (b - a) as f32).collect()
}

/// The prizes reaching league `t` unlocks.
fn prizes(t: usize) -> Vec<Item> {
    Item::all().into_iter().filter(|i| i.source() == Source::League(t as u8)).collect()
}

/// How far up the road a rating is: the league's index plus the fraction of its span.
fn progress(rating: i32) -> f32 {
    let t = League::of(rating).tier.index();
    if t + 1 >= N {
        return N as f32;
    }
    let (a, b) = (start(t), start(t + 1));
    t as f32 + ((rating - a) as f32 / (b - a) as f32).clamp(0.0, 1.0)
}

/// The divisions of league `t` (I, II, III) and where each starts, with the player's own lit.
impl LeagueRoad {
    fn divisions(&self, c: &mut Ctx, t: usize, cx: f32, col: f32, floor: f32, locked: bool) {
        let steps: Vec<(u8, i32)> = LADDER.iter().filter(|s| s.0.index() == t && s.1 > 0).map(|s| (s.1, s.2)).collect();
        if steps.is_empty() {
            return;
        }
        let rating = c.save.online.trophies;
        let mine = League::of(rating);
        let cell = (col - 24.0) / steps.len() as f32;
        for (i, (div, at)) in steps.iter().enumerate() {
            let x = cx + (i as f32 - (steps.len() as f32 - 1.0) * 0.5) * cell;
            let current = mine.tier.index() == t && mine.division == *div;
            let passed = rating >= *at;
            let ink = if current {
                BRASS_HI
            } else if passed && !locked {
                TEXT_DIM
            } else {
                alpha(TEXT_FAINT, 0.8)
            };
            if current {
                c.g.rrect(x - cell * 0.5 + 3.0, floor - 62.0, cell - 6.0, 46.0, 8.0, hexa(0xf3dfa2, 0.1));
                c.g.stroke(x - cell * 0.5 + 3.0, floor - 62.0, cell - 6.0, 46.0, 8.0, 1.0, alpha(BRASS, 0.6));
            }
            let roman = ["", "I", "II", "III"][(*div).min(3) as usize];
            c.g.text(roman, x, floor - 48.0, TextOpts::body(16.0, ink).style(Style::Display).center());
            c.g.text(&widgets::fmt_num(*at as i64), x, floor - 28.0, TextOpts::body(12.0, ink).style(Style::Black).center());
        }
    }
}

/// Soft beams turning around a point.
fn rays(g: &mut Gfx, cx: f32, cy: f32, len: f32, n: usize, turn: f32, col: Color) {
    let half = std::f32::consts::PI / n as f32 * 0.42;
    for i in 0..n {
        let a = turn + i as f32 * std::f32::consts::TAU / n as f32;
        let p = |a: f32| (cx + a.cos() * len, cy + a.sin() * len);
        let clear = alpha(col, 0.0);
        g.quad([(cx, cy), (cx, cy), p(a + half), p(a - half)], [col, col, clear, clear]);
    }
}

pub struct LeagueRoad {
    t: f32,
}

/// Measures of the staircase shared by its steps.
#[derive(Clone, Copy)]
struct Layout {
    /// Width of a step.
    col: f32,
    /// Height of an emblem.
    emblem: f32,
    /// Where the steps stand.
    floor: f32,
    /// How much higher each step is than the one before.
    rise: f32,
    /// The player's league and the best one they have reached.
    here: usize,
    reached: usize,
    /// How far up the gilding has spread (see [`progress`]).
    lit: f32,
}

impl LeagueRoad {
    pub fn new() -> LeagueRoad {
        LeagueRoad { t: 0.0 }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let w = (c.g.w - 60.0).min(1760.0);
        let h = (c.g.h - 40.0).min(980.0);
        let (r, close) = widgets::modal(c, "league-road", w, h, tr("leagues"), self.t);
        widgets::modal_begin(c, self.t);
        let open = self.draw(c, r);
        widgets::modal_end(c);
        if let Some(item) = open {
            let v = ItemView::new(c, item);
            c.push(Overlay::Item(Box::new(v)));
        }
        !close
    }

    /// Draws the road; returns a prize to look at.
    fn draw(&mut self, c: &mut Ctx, r: Rect) -> Option<Item> {
        let mut open = None;
        let t_now = self.t;
        c.g.text(tr("league_road_sub"), r.x + r.w * 0.5, r.y - 2.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Italic).center());
        let area = Rect::new(r.x, r.y + 24.0, r.w, r.h - 64.0);
        widgets::well(&mut c.g, area, 12.0);
        c.g.push_clip(area.x, area.y, area.w, area.h);
        // the hall warms up toward the top of the road
        c.g.rrect(area.x, area.y, area.w, area.h, 12.0, Fill::h(hexa(0x000000, 0.0), hexa(0x6a4a18, 0.22)));

        let rating = c.save.online.trophies;
        let here = League::of(rating).tier.index();
        let pad = 20.0;
        let col = (area.w - pad * 2.0) / N as f32;
        // a phone's short hall: smaller emblems, so the pin over the player's league shows
        let emblem = if c.g.compact() { (col * 0.42).min(92.0) } else { (col * 0.68).min(140.0) };
        let floor = area.y + area.h - 30.0;
        let rise = ((floor - FACE - (area.y + 70.0 + emblem + 10.0)) / (N - 1) as f32).clamp(16.0, 70.0);
        // how far the gilding has spread: it runs up to the player when the road opens
        let lit = progress(rating) * out_cubic((t_now - 0.55) / 1.4).clamp(0.0, 1.0);
        let lay = Layout { col, emblem, floor, rise, here, reached: c.save.best_tier().map(|t| t as usize).unwrap_or(0).max(here), lit };
        let top = |t: usize| floor - FACE - t as f32 * rise;
        let cx = |t: usize| area.x + pad + col * (t as f32 + 0.5);

        // a phone's short hall has no room over the first steps: the pin above the player's
        // league tells the rating there
        if !c.g.compact() {
            self.standing(c, Rect::new(area.x + 34.0, area.y + 30.0, (col * 2.0 - 30.0).min(420.0), 150.0), rating);
        }

        // light from the summit
        let (sx, sy) = (cx(N - 1), top(N - 1) - emblem * 0.5);
        let summit = if lay.reached + 1 >= N { 1.0 } else { 0.45 };
        c.g.glow(sx, sy, emblem * 3.4, hexa(0xffe2a0, 0.10 * summit));
        rays(&mut c.g, sx, sy, emblem * 2.6, 14, t_now * 0.06, hexa(0xffe7b0, 0.07 * summit));

        // the floor of the hall
        c.g.rrect(area.x, floor, area.w, area.y + area.h - floor, 0.0, Fill::v(hex(0x2c231b), hex(0x120d0a)));
        c.g.rrect(area.x, floor, area.w, 1.0, 0.0, alpha(BRASS, 0.35));

        for t in 0..N {
            let k = out_cubic((t_now - 0.08 - t as f32 * 0.07) / 0.5).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            c.g.push_alpha(k);
            c.g.push_offset(0.0, (1.0 - k) * 46.0);
            if let Some(it) = self.step(c, t, cx(t), top(t), &lay) {
                open = Some(it);
            }
            c.g.pop();
            c.g.pop();
        }

        // where the player stands: a glowing point on the gilding and their portrait above
        // their league
        let mk = out_cubic((t_now - 1.7) / 0.4) + bump((t_now - 1.7) / 0.5) * 0.12;
        if mk > 0.0 {
            let f = progress(rating) - here as f32;
            let px = cx(here) - col * 0.5 + col * f.min(1.0);
            let py = top(here) + 3.0;
            let pulse = 0.5 + 0.5 * (t_now * 3.0).sin();
            c.g.glow(px, py, 34.0 * mk, hexa(0xfff0c0, 0.35 + 0.2 * pulse));
            c.g.circle(px, py, 4.5 * mk, hex(0xfff6dc));
            let bob = (t_now * 1.6).sin() * 3.0;
            // (kept inside the hall: on a phone's short one it may sit over the emblem's rim)
            let my = (top(here) - emblem - 40.0).max(area.y + 28.0) + bob;
            self.marker(c, cx(here), my, rating, mk.min(1.0));
        }
        c.g.pop_clip();

        // the rules of the road
        let hy = r.y + r.h - 18.0;
        let line = format!("{}  ·  {}", tr("league_rewards_hint"), tr("league_floor_hint"));
        let fs = c.g.fit(&line, 16.0, Style::Italic, r.w - 40.0);
        c.g.text(&line, r.x + r.w * 0.5, hy, TextOpts::body(fs, TEXT_FAINT).style(Style::Italic).center());
        open
    }

    /// One league's step, its top at `top`. Returns a prize that was clicked.
    fn step(&mut self, c: &mut Ctx, t: usize, cx: f32, top: f32, lay: &Layout) -> Option<Item> {
        let Layout { col, emblem, floor, rise, here, reached, lit } = *lay;
        let st = &STONES[t];
        let (x0, x1) = (cx - col * 0.5, cx + col * 0.5);
        let locked = t > reached;
        let face_h = floor - top;
        // the step: a stone block with a carved panel, a molding at its foot and a tread
        c.g.soft_rect(x0 - 6.0, top - 4.0, 14.0, face_h + 4.0, 0.0, 10.0, hexa(0x000000, 0.35));
        c.g.rrect(x0, top, col, face_h, 0.0, Fill::v(hex(st.top), hex(st.bottom)));
        c.g.rrect(x0, top, col * 0.5, face_h, 0.0, Fill::h(hexa(0xffffff, 0.05), hexa(0xffffff, 0.0)));
        c.g.rrect(x1 - 10.0, top, 10.0, face_h, 0.0, Fill::h(hexa(0x000000, 0.0), hexa(0x000000, 0.3)));
        c.g.stroke(x0 + 12.0, top + 18.0, col - 24.0, face_h - 40.0, 6.0, 1.0, alpha(hex(st.trim_hi), 0.22));
        c.g.rrect(x0, floor - 10.0, col, 10.0, 0.0, Fill::v(hex(st.trim_lo), darken(hex(st.trim_lo), 0.5)));
        let tread = lighten(hex(st.top), 0.12);
        c.g.quad([(x0, top), (x1, top), (x1 - 8.0, top - 12.0), (x0 + 8.0, top - 12.0)], [tread, tread, darken(tread, 0.25), darken(tread, 0.25)]);
        // the gilded trim: dull metal, bright gold where the player's rating has reached
        c.g.rrect(x0, top, col, 6.0, 0.0, Fill::v(darken(hex(st.trim_lo), 0.2), darken(hex(st.trim_lo), 0.5)));
        for f in divisions(t) {
            c.g.rrect(x0 + col * f - 1.0, top - 2.0, 2.0, 10.0, 1.0, hexa(0x000000, 0.55));
        }
        let on = (lit - t as f32).clamp(0.0, 1.0);
        if on > 0.0 {
            c.g.rrect(x0, top, col * on, 6.0, 0.0, Fill::v(hex(st.trim_hi), hex(st.trim_lo)));
            c.g.glow_rect(x0 + col * on * 0.5, top + 3.0, col * on, 6.0, 3.0, 0.0, 8.0, hexa(0xffe7a0, 0.25));
        }
        // the riser up from the step below
        if t > 0 && lit >= t as f32 {
            c.g.rrect(x0 - 1.0, top, 2.0, rise, 1.0, alpha(hex(st.trim_hi), 0.8));
        }
        if locked {
            c.g.rrect(x0, top - 12.0, col, face_h + 12.0, 0.0, hexa(0x0a0806, 0.5));
        }

        // the emblem standing on the step
        let current = t == here;
        let float = if current { (self.t * 1.3).sin() * 4.0 } else { 0.0 };
        let ey = top - emblem * 0.5 - 6.0 + float;
        if current {
            c.g.glow(cx, ey, emblem * 1.9, hexa(0xffe7a0, 0.16));
            rays(&mut c.g, cx, ey, emblem * 1.05, 12, -self.t * 0.25, hexa(0xfff0c8, 0.10));
        }
        c.g.soft_rect(cx - emblem * 0.32, top - 10.0, emblem * 0.64, 10.0, 5.0, 8.0, hexa(0x000000, 0.4));
        c.art.draw(&mut c.g, Art::League(t as u8), cx, ey, emblem, if locked { alpha(hex(0x8a8278), 0.55) } else { WHITE });
        if locked {
            c.g.circle(cx + emblem * 0.3, ey + emblem * 0.3, 15.0, Fill::v(hex(0x3a3129), hex(0x1e1915)));
            c.g.ring(cx + emblem * 0.3, ey + emblem * 0.3, 15.0, 1.0, alpha(BRASS, 0.5));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx + emblem * 0.3, ey + emblem * 0.3, 16.0, TEXT_DIM);
        }
        if t + 1 == N {
            // the Settebello sparkles
            for i in 0..6 {
                let a = i as f32 * 1.047 + self.t * 0.4;
                let tw = (self.t * 2.2 + i as f32 * 1.7).sin().max(0.0);
                let (px, py) = (cx + a.cos() * emblem * 0.62, ey + a.sin() * emblem * 0.55);
                c.g.glow(px, py, 16.0 * tw, hexa(0xfff6d8, if locked { 0.25 } else { 0.6 }));
            }
        }

        // name, where it starts, and its rewards, carved on the face
        let name = data::league_name(t as u8);
        let fs = c.g.fit(&name, 23.0, Style::Display, col - 20.0);
        let ink = if locked { TEXT_DIM } else { hex(st.trim_hi) };
        c.g.text(&name, cx, top + 36.0, TextOpts::title(fs).color(ink));
        let rw = c.g.measure(&widgets::fmt_num(start(t) as i64), 17.0, Style::Black) + 17.0 * 1.4;
        widgets::rating(c, cx - rw * 0.5, top + 66.0, start(t), 17.0, false);
        widgets::ornament(&mut c.g, cx, top + 90.0, col * 0.62, alpha(hex(st.trim_hi), 0.5));
        let ry = top + 116.0;
        let reward = data::league_reward(t as u8);
        if reward == 0 {
            let l = tr("league_start");
            let fs = c.g.fit(l, 15.0, Style::Italic, col - 20.0);
            c.g.text(l, cx, ry, TextOpts::body(fs, TEXT_FAINT).style(Style::Italic).center());
        } else if c.save.online.leagues_rewarded.contains(&(t as u8)) {
            let l = tr("league_paid");
            let o = TextOpts::caps(13.0, TEXT_FAINT).left();
            let lw = c.g.measure_o(l, &o) + 22.0;
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), cx - lw * 0.5 + 8.0, ry, 16.0, BRASS);
            c.g.text(l, cx - lw * 0.5 + 22.0, ry, o);
        } else {
            let l = format!("+{}", widgets::fmt_num(reward));
            let lw = c.g.measure(&l, 19.0, Style::Black) + 28.0;
            c.g.rrect(cx - lw * 0.5 - 10.0, ry - 16.0, lw + 20.0, 32.0, 16.0, hexa(0x000000, 0.3));
            c.g.stroke(cx - lw * 0.5 - 10.0, ry - 16.0, lw + 20.0, 32.0, 16.0, 1.0, alpha(BRASS, 0.35));
            c.art.draw_fit(&mut c.g, Art::Coin, cx - lw * 0.5 + 10.0, ry, 22.0, WHITE);
            c.g.text(&l, cx - lw * 0.5 + 26.0, ry, TextOpts::label(19.0).left().color(if locked { TEXT_DIM } else { BRASS_HI }));
        }
        self.divisions(c, t, cx, col, floor, locked);
        let list = prizes(t);
        let size = ((col - 24.0) / list.len().max(1) as f32 - 8.0).min(60.0);
        let mut open = None;
        for (i, it) in list.iter().enumerate() {
            let px = cx + (i as f32 - (list.len() as f32 - 1.0) * 0.5) * (size + 8.0);
            let py = top + 168.0;
            let rect = Rect::new(px - size * 0.5, py - size * 0.5, size, size);
            let resp = c.ui.interact(hid(&("league-prize", t, i)), rect, true);
            crate::a11y::name(&it.name());
            let rar = it.rarity().color();
            c.g.rrect(rect.x, rect.y, rect.w, rect.h, 8.0, Fill::v(hexa(0x000000, 0.25), hexa(0x000000, 0.45)));
            c.g.rrect(rect.x, rect.y, rect.w, rect.h, 8.0, hexa(0xf3dfa2, resp.hover_t * 0.12));
            c.g.stroke(rect.x, rect.y, rect.w, rect.h, 8.0, 1.0, alpha(rar, 0.6 + resp.hover_t * 0.4));
            if locked {
                c.g.push_alpha(0.6);
            }
            draw_item(c, *it, px, py, size * 0.9);
            if locked {
                c.g.pop();
            }
            if c.save.owns(*it) {
                c.g.circle(rect.x + rect.w - 4.0, rect.y + 4.0, 9.0, BRASS);
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), rect.x + rect.w - 4.0, rect.y + 4.0, 11.0, hex(0x2a1d0e));
            }
            if resp.clicked {
                c.ui.sound(crate::ui::UiSound::Tap);
                open = Some(*it);
            }
        }
        open
    }

    /// The player's league, rating and what is left to the next step, at the foot of the road.
    fn standing(&self, c: &mut Ctx, r: Rect, rating: i32) {
        let league = League::of(rating);
        c.g.text(tr("you"), r.x, r.y + 8.0, TextOpts::caps(14.0, BRASS).left());
        let label = data::league_label(league);
        let fs = c.g.fit(&label, 32.0, Style::Display, r.w);
        c.g.text(&label, r.x, r.y + 44.0, TextOpts::title(fs).left());
        widgets::rating(c, r.x, r.y + 80.0, rating, 20.0, false);
        let bar = Rect::new(r.x, r.y + 102.0, r.w, 8.0);
        match league.next_trophies() {
            Some(next) => {
                let min = league.min_trophies();
                widgets::bar_brass(&mut c.g, bar, (rating - min) as f32 / (next - min).max(1) as f32);
                let l = trf("to_next_step", &[&(next - rating).max(0)]);
                let fs = c.g.fit(&l, 16.0, Style::Regular, r.w);
                c.g.text(&l, r.x, r.y + 128.0, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
            }
            None => {
                widgets::bar_brass(&mut c.g, bar, 1.0);
                c.g.text(tr("top_league"), r.x, r.y + 128.0, TextOpts::body(16.0, BRASS_HI).style(Style::Italic).left());
            }
        }
    }

    /// The player's portrait and rating in a pin above their league.
    fn marker(&self, c: &mut Ctx, cx: f32, cy: f32, rating: i32, k: f32) {
        let s = widgets::fmt_num(rating as i64);
        let rw = c.g.measure(&s, 18.0, Style::Black) + 18.0 * 1.4;
        let w = 46.0 + 10.0 + rw + 16.0;
        let x = cx - w * 0.5;
        c.g.push_scale(k, cx, cy + 30.0);
        c.g.soft_rect(x, cy - 22.0 + 5.0, w, 44.0, 22.0, 10.0, hexa(0x000000, 0.5));
        let pin = hex(0x2a221b);
        c.g.quad([(cx - 9.0, cy + 20.0), (cx + 9.0, cy + 20.0), (cx, cy + 31.0), (cx, cy + 31.0)], [pin, pin, pin, pin]);
        c.g.rrect(x, cy - 22.0, w, 44.0, 22.0, Fill::v(hex(0x3a3129), pin));
        c.g.stroke(x, cy - 22.0, w, 44.0, 22.0, 1.2, alpha(BRASS_HI, 0.8));
        let look = c.save.look();
        widgets::avatar(c, x + 24.0, cy, 40.0, &look, false);
        widgets::rating(c, x + 52.0, cy, rating, 18.0, false);
        c.g.pop();
    }
}
