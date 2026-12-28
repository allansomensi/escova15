//! The hub: the player's table seen from above. The logo, a fan of five menu cards and the
//! day's challenges pinned to the felt; the profile and the coins sit on the wood above.

use escova_art::Icon;
use escova_core::ranking::League;
use escova_sound::Sfx;
use macroquad::prelude::*;

use super::{top_right, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, Item, TABLES};
use crate::gfx::*;
use crate::i18n::{tr, trf, trn, up};
use crate::overlays::{Action, Overlay, OnlineMenu, PracticeSetup, ProfileView, StageInfo};
use crate::progress::secs_to_reset;
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn};

/// The menu cards, left to right.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Card {
    Collection,
    Quick,
    Journey,
    Online,
    Ranking,
}

const CARDS: [Card; 5] = [Card::Collection, Card::Quick, Card::Journey, Card::Online, Card::Ranking];

impl Card {
    fn title(self) -> &'static str {
        match self {
            Card::Collection => tr("collection"),
            Card::Quick => tr("play_offline"),
            Card::Journey => tr("journey"),
            Card::Online => tr("play_online"),
            Card::Ranking => tr("ranking"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Card::Collection => Icon::Album,
            Card::Quick => Icon::Cards,
            Card::Journey => Icon::Map,
            Card::Online => Icon::Globe,
            Card::Ranking => Icon::Podium,
        }
    }

    /// Suit shown in the corners, like a court card.
    fn suit(self) -> Icon {
        match self {
            Card::Collection => Icon::SuitCups,
            Card::Quick => Icon::SuitClubs,
            Card::Journey => Icon::SuitCoins,
            Card::Online => Icon::SuitSwords,
            Card::Ranking => Icon::SuitCoins,
        }
    }

    fn ink(self) -> Color {
        match self {
            Card::Collection => hex(0x7a2430),
            Card::Quick => hex(0x245a36),
            Card::Journey => hex(0x6a4a14),
            Card::Online => hex(0x24406a),
            Card::Ranking => hex(0x6a4a14),
        }
    }
}

pub struct TablePage {
    t: f32,
    pub(super) spots: Spots,
}

/// Where the parts of the page the guided tour points at were drawn.
#[derive(Clone, Copy, Default)]
pub(super) struct Spots {
    pub cards: [Rect; 5],
    pub challenges: Rect,
    pub event: Rect,
    pub profile: Rect,
}

/// The player's league as a small ringed medal: a rim of the league's metal around dark
/// enamel (the higher leagues' own color), the division's numeral struck in it, the
/// Settebello's seven. The league's medallion is too like the coin of the currency at this
/// size (the Coins league's is a gold coin).
fn league_medal(c: &mut Ctx, cx: f32, cy: f32, d: f32, league: League) {
    let tier = league.tier.index();
    let (hi, lo) = match tier {
        0 => (hex(0xd3bd8e), hex(0x4a3b1f)),
        t => data::tier_metal(t - 1),
    };
    let enamel = match tier {
        4 => hex(0x1d2b4e),
        5 => hex(0x4e1822),
        6 => hex(0x12422f),
        _ => hex(0x1c1713),
    };
    let r = d * 0.5;
    c.g.circle(cx, cy + d * 0.05, r + 0.5, hexa(0x000000, 0.45));
    c.g.circle(cx, cy, r, Fill::v(hi, lo));
    c.g.ring(cx, cy, r - 0.6, 1.0, alpha(lighten(hi, 0.25), 0.7));
    let er = r * 0.72;
    c.g.circle(cx, cy, er, Fill::v(lighten(enamel, 0.1), darken(enamel, 0.25)));
    c.g.ring(cx, cy, er, 1.0, alpha(darken(lo, 0.35), 0.9));
    let numeral = match league.division {
        0 => "7",
        1 => "I",
        2 => "II",
        _ => "III",
    };
    let fs = c.g.fit(numeral, d * 0.46, Style::Display, er * 1.6);
    c.g.text(numeral, cx, cy, TextOpts::body(fs, lighten(hi, 0.1)).style(Style::Display).center());
}

/// Maps a point given in a card's own coordinates to the screen.
#[derive(Clone, Copy)]
struct Frame {
    cx: f32,
    cy: f32,
    cos: f32,
    sin: f32,
    rot: f32,
}

impl Frame {
    fn new(cx: f32, cy: f32, rot: f32) -> Frame {
        Frame { cx, cy, cos: rot.cos(), sin: rot.sin(), rot }
    }
    fn p(&self, x: f32, y: f32) -> Vec2 {
        vec2(self.cx + x * self.cos - y * self.sin, self.cy + x * self.sin + y * self.cos)
    }
    /// Whether a screen point lies inside the card of size w × h.
    fn contains(&self, q: Vec2, w: f32, h: f32) -> bool {
        let d = q - vec2(self.cx, self.cy);
        let lx = d.x * self.cos + d.y * self.sin;
        let ly = -d.x * self.sin + d.y * self.cos;
        lx.abs() <= w * 0.5 && ly.abs() <= h * 0.5
    }
}

impl TablePage {
    pub fn new() -> TablePage {
        TablePage { t: 0.0, spots: Spots::default() }
    }

    pub fn update(&mut self, c: &mut Ctx, a: f32) -> Option<Page> {
        self.t += c.g.dt;
        let (w, h) = (c.g.w, c.g.h);
        // the room and the table
        let theme = self.theme(c);
        let def = &TABLES[theme];
        let tx = 22.0;
        let ty = TOP + 6.0;
        let tw = w - 44.0;
        let th = h - ty - 20.0;
        let rail = 26.0;
        // (the room is shaded only where it shows, around the table)
        c.g.backdrop_around(hex(0x3a281c), hex(0x120c09), hexa(0xffffff, 0.06), tx, ty, tw, th, 110.0);
        // (the shadow's middle lies under the table, and the rail's under the felt: neither
        // is shaded)
        c.g.shadow(tx - 4.0, ty + 14.0, tw + 8.0, th, 110.0, 40.0, 110.0 * 0.3 + 18.0, hexa(0x000000, 0.65));
        c.g.rrect_band(tx, ty, tw, th, 110.0, 110.0 - 86.0 * std::f32::consts::FRAC_1_SQRT_2 + 6.0, Fill::v(lighten(def.rail, 0.14), darken(def.rail, 0.25)));
        c.g.rrect(tx + 3.0, ty + 2.0, tw - 6.0, 2.0, 1.0, hexa(0xffe8c0, 0.12));
        c.g.stroke(tx + rail * 0.5, ty + rail * 0.5, tw - rail, th - rail, 96.0, 1.2, alpha(BRASS, 0.65));
        c.g.felt_round(tx + rail, ty + rail, tw - rail * 2.0, th - rail * 2.0, 86.0, &def.felt);
        c.g.stroke(tx + rail, ty + rail, tw - rail * 2.0, th - rail * 2.0, 86.0, 3.0, hexa(0x000000, 0.25));
        let still = c.fx.still();
        let felt = Rect::new(tx + rail, ty + rail, tw - rail * 2.0, th - rail * 2.0);
        self.lamp(c, felt, still);
        self.drift(c, felt);
        c.g.push_alpha(a);
        // logo: over the felt, or on a phone's short screen in the top bar, between the
        // profile and the coins
        let compact = c.g.compact();
        // a tablet's screen lies between a phone's and a desktop's (design height 600 to 900):
        // `spare` is what a compact screen has over a phone's, `short` what a full one lacks
        // of a desktop's. The fan comes down into the first and moves up out of the second,
        // so it stays clear of the rail above and of the challenges below.
        let spare = if compact { (h - crate::gfx::PHONE_H).clamp(0.0, 200.0) } else { 0.0 };
        let short = if compact { 0.0 } else { (crate::gfx::DESIGN_H - h).clamp(0.0, 100.0) };
        let (ly, lsize) = if compact {
            (TOP * 0.5, 70.0)
        } else {
            (TOP + 92.0 - short * 0.4 + (self.t * 0.9).sin() * 2.0, 112.0 - short * 0.2)
        };
        let lx = w * 0.5;
        c.g.glow(lx, ly, lsize * 2.3, hexa(0xffe7a0, 0.07));
        c.art.draw(&mut c.g, Art::Logo, lx, ly, lsize, WHITE);
        let nav = self.fan(c, w * 0.5, if compact { TOP + 152.0 + spare * 0.55 } else { 470.0 - short * 0.8 }, spare);
        // the slips take what the felt offers, so long challenges keep their words
        let r = if compact {
            let cw = (w - 80.0).min(1200.0);
            Rect::new(w * 0.5 - cw * 0.5, h - 110.0, cw, 84.0)
        } else {
            let cw = (w - 400.0).clamp(1080.0, 1200.0);
            Rect::new(w * 0.5 - cw * 0.5, h - 146.0, cw, 92.0)
        };
        self.spots.challenges = Rect::new(r.x - 6.0, r.y - 36.0, r.w + 12.0, r.h + 42.0);
        self.challenges(c, r);
        c.g.pop();
        self.top_bar(c);
        // Escape (Android's Back) on the main menu asks before leaving the game; with the
        // question turned off in the settings, Back steps out to the phone's home screen, the
        // game kept as it is, as other apps do
        if nav.is_none() && c.overlays.is_empty() && c.ui.key(KeyCode::Escape) {
            #[cfg(target_os = "android")]
            if !c.save.settings.confirm_exit {
                crate::android::move_to_back();
                return nav;
            }
            super::ask_quit(c);
        }
        nav
    }

    /// A warm lamp hanging over the felt, and dust turning slowly in its light.
    fn lamp(&self, c: &mut Ctx, felt: Rect, still: bool) {
        let t = self.t;
        // a slow breath in the light, never a flicker
        let breath = if still { 1.0 } else { 1.0 + (t * 0.7).sin() * 0.08 + (t * 1.9).sin() * 0.03 };
        let (cx, cy) = (felt.x + felt.w * 0.5, felt.y + felt.h * 0.38);
        c.g.glow_rect(cx, cy, felt.w * 0.62, felt.h * 0.72, felt.h * 0.36, 0.0, felt.h * 0.3, hexa(0xffd99a, 0.05 * breath));
        c.g.glow(cx, felt.y + felt.h * 0.18, felt.h * 0.55, hexa(0xffe2b0, 0.035 * breath));
        if still {
            return;
        }
        // dust: each mote follows its own slow loop and fades in and out
        const MOTES: usize = 26;
        for i in 0..MOTES {
            let k = i as f32;
            let seed = |n: f32| ((k * 12.9898 + n * 78.233).sin() * 43758.547).fract().abs();
            let life = 9.0 + seed(1.0) * 7.0;
            let age = (t + seed(2.0) * life) % life / life;
            let x = cx + (seed(3.0) - 0.5) * felt.w * 0.6 + (t * (0.15 + seed(4.0) * 0.2) + k).sin() * 22.0;
            let y = cy + (seed(5.0) - 0.4) * felt.h * 0.7 - age * 70.0 + (t * 0.31 + k * 1.7).cos() * 8.0;
            // brighter near the middle of the light
            let d = ((x - cx) / (felt.w * 0.32)).powi(2) + ((y - cy) / (felt.h * 0.4)).powi(2);
            let fade = (age * std::f32::consts::PI).sin() * (1.0 - d).clamp(0.0, 1.0);
            if fade > 0.01 {
                let r = 1.5 + seed(6.0) * 2.0;
                c.g.glow(x, y, r * 6.0, hexa(0xffe6b8, 0.16 * fade));
                c.g.circle(x, y, r * 0.55, hexa(0xfff1d6, 0.55 * fade));
            }
        }
    }

    /// Table theme shown: the equipped one or the current venue's.
    fn theme(&self, c: &Ctx) -> usize {
        let v = c.save.journey.venue();
        c.save.profile.table.map(|t| t as usize).unwrap_or_else(|| TABLES.iter().position(|t| t.venue == Some(v)).unwrap_or(0)).min(TABLES.len() - 1)
    }

    fn top_bar(&mut self, c: &mut Ctx) {
        let cy = TOP * 0.5;
        // profile chip
        let chip = Rect::new(18.0, cy - 33.0, 330.0, 66.0);
        self.spots.profile = chip;
        let resp = widgets::pressable_begin(c, hid("home-profile"), chip, true);
        c.g.rrect(chip.x, chip.y, chip.w, chip.h, 33.0, hexa(0x000000, 0.32 + resp.hover_t * 0.08));
        c.g.stroke(chip.x, chip.y, chip.w, chip.h, 33.0, 1.0, alpha(BRASS, 0.3 + resp.hover_t * 0.35));
        let look = c.save.look();
        widgets::avatar(c, chip.x + 33.0, cy, 62.0, &look, false);
        let name = c.save.profile.name.clone();
        let ranked = c.save.online.registered || c.save.online.best_trophies > 0;
        let fs = c.g.fit(&name, 21.0, Style::Bold, if ranked { 190.0 } else { 230.0 });
        c.g.text(&name, chip.x + 74.0, cy - 12.0, TextOpts::body(fs, TEXT).style(Style::Bold).left());
        if ranked {
            // the league's medal after the name
            let nw = c.g.measure(&name, fs, Style::Bold);
            league_medal(c, chip.x + 74.0 + nw + 18.0, cy - 12.0, 28.0, League::of(c.save.online.trophies));
        }
        let (have, need) = c.save.xp_progress();
        let max = c.save.level >= data::MAX_LEVEL;
        let shown = c.ui.counter(hid("home-xp"), have as f32);
        let lv = trf("level_n", &[&c.save.level]);
        c.g.text(&lv, chip.x + 74.0, cy + 14.0, TextOpts::caps(12.0, BRASS).left());
        let lw = c.g.measure_o(&lv, &TextOpts::caps(12.0, BRASS));
        let bx = chip.x + 84.0 + lw;
        widgets::bar_brass(&mut c.g, Rect::new(bx, cy + 10.0, chip.x + chip.w - 24.0 - bx, 8.0), if max { 1.0 } else { shown / need.max(1) as f32 });
        widgets::pressable_end(c);
        if resp.clicked {
            c.push(Overlay::Profile(Box::new(ProfileView::mine())));
        }
        self.event_pill(c, chip.x + chip.w + 14.0);
        if top_right(c) {
            c.goto_page = Some(Page::Collection);
        }
    }

    /// The event of the week beside the profile: its seal inside a ring that fills with the
    /// goals reached and, where the bar has room before the logo, its name and the time left.
    fn event_pill(&mut self, c: &mut Ctx, x: f32) {
        let e = &c.save.event;
        let (theme, ready, reached, sealed) = (e.theme(), e.claimable(), e.reached(), e.sealed);
        let cy = TOP * 0.5;
        let name = theme.name();
        let left = trf("event_ends", &[&widgets::fmt_dur(crate::event::secs_left(c.now))]);
        // the logo stands in the middle of a phone's bar, and so does a paused match's pill
        let middle = if crate::suspend::paused_mode().is_some() { 190.0 } else if c.g.compact() { 108.0 } else { 20.0 };
        let room = c.g.w * 0.5 - middle - x - 74.0;
        let want = c.g.measure(name, 18.0, Style::Bold).max(c.g.measure(&left, 14.0, Style::Bold)).min(250.0);
        let text_w = if room >= want * 0.8 { want.min(room) } else { 0.0 };
        let r = Rect::new(x, cy - 29.0, if text_w > 0.0 { 58.0 + text_w + 20.0 } else { 58.0 }, 58.0);
        self.spots.event = r;
        let resp = widgets::pressable_begin(c, hid("home-event"), r, true);
        c.g.rrect(r.x, r.y, r.w, r.h, 29.0, hexa(0x000000, 0.32 + resp.hover_t * 0.08));
        c.g.stroke(r.x, r.y, r.w, r.h, 29.0, 1.0, alpha(BRASS, 0.3 + resp.hover_t * 0.35));
        let ex = r.x + 29.0;
        crate::overlays::seal(c, ex, cy, 20.0, theme.icon, true);
        for k in 0..3 {
            let a0 = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 3.0 + 0.12;
            let col = if k < reached { BRASS_HI } else { alpha(BRASS, 0.25) };
            c.g.arc(ex, cy, 24.5, 2.6, a0, a0 + std::f32::consts::TAU / 3.0 - 0.24, col);
        }
        if text_w > 0.0 {
            let fs = c.g.fit(name, 18.0, Style::Bold, text_w);
            c.g.text(name, r.x + 60.0, cy - 10.0, TextOpts::body(fs, TEXT).style(Style::Bold).left());
            let fs = c.g.fit(&left, 14.0, Style::Bold, text_w);
            c.g.text(&left, r.x + 60.0, cy + 12.0, TextOpts::body(fs, if sealed { alpha(BRASS, 0.7) } else { BRASS }).style(Style::Bold).left());
        }
        widgets::pressable_end(c);
        if ready > 0 {
            widgets::dot(&mut c.g, r.x + 50.0, r.y + 8.0, ready);
        }
        if resp.clicked {
            c.push(Overlay::event());
        }
    }

    /// What the week's event lets drift over the felt: snow, petals, leaves, confetti or the
    /// sparks of a bonfire, a few at a time and never over the cards.
    fn drift(&self, c: &mut Ctx, felt: Rect) {
        use crate::event::Drift;
        let theme = c.save.event.theme();
        if theme.drift == Drift::Dust || c.fx.still() {
            return;
        }
        let n = if c.fx.detail <= 1 { 16 } else { 30 };
        let t = self.t;
        c.g.push_clip(felt.x + 12.0, felt.y + 6.0, felt.w - 24.0, felt.h - 12.0);
        for i in 0..n {
            let k = i as f32;
            let seed = |n: f32| ((k * 12.9898 + n * 78.233).sin() * 43758.547).fract().abs();
            let life = 11.0 + seed(1.0) * 9.0;
            let age = (t + seed(2.0) * life) % life / life;
            let sway = (t * (0.5 + seed(4.0) * 0.6) + k * 1.7).sin();
            let x = felt.x + seed(3.0) * felt.w + sway * 26.0;
            let y = felt.y + if theme.drift == Drift::Embers { 1.0 - age } else { age } * felt.h;
            let fade = (age * std::f32::consts::PI).sin().min(0.6) / 0.6;
            let col = alpha(hex(theme.palette[i % 3]), 0.75 * fade);
            let s = 0.7 + seed(5.0) * 0.7;
            let spin = t * (0.6 + seed(6.0)) + k;
            match theme.drift {
                Drift::Snow => c.g.circle(x, y, 2.6 * s, alpha(col, 0.6 * fade)),
                // (a turning sheet shows its edge now and then)
                Drift::Confetti => c.g.rrect_rot(x, y, 9.0 * s, (5.0 * s * (spin * 1.7).cos().abs()).max(1.0), 1.0, spin, col),
                Drift::Petals => c.g.rrect_rot(x, y, 10.0 * s, 6.0 * s, 3.0 * s, spin * 0.5 + sway, col),
                Drift::Leaves => c.g.rrect_rot(x, y, 13.0 * s, 6.5 * s, 3.2 * s, spin * 0.4 + sway, col),
                Drift::Embers => {
                    c.g.glow(x, y, 11.0 * s, alpha(col, 0.35 * fade));
                    c.g.circle(x, y, 1.7 * s, col);
                }
                Drift::Dust => {}
            }
        }
        c.g.pop_clip();
    }

    /// The five menu cards held in a fan. Returns the page to open.
    /// `spare` is the height a compact screen has over a phone's: its cards grow into it.
    fn fan(&mut self, c: &mut Ctx, cx: f32, cy: f32, spare: f32) -> Option<Page> {
        // a phone's fan is a little smaller and flatter, to leave room for the challenges
        let compact = c.g.compact();
        // spread the cards so that every title stays readable, narrower on small windows (a
        // phone's whole width holds the fan: the cards narrow down with it)
        let spacing = if compact { ((c.g.w - 100.0) / 5.0).clamp(170.0, 246.0) } else { ((c.g.w - 400.0) / 4.4).clamp(176.0, 246.0) };
        // (on a narrow screen, never wider than their spacing: each title stays in sight)
        let (cw, ch) = if compact {
            let cw = (spacing - 4.0).min(196.0 + spare * 0.09);
            (cw, cw / 0.7)
        } else {
            let cw = (spacing - 8.0).min(214.0);
            (cw, cw * 306.0 / 214.0)
        };
        let radius = if compact { 2600.0 } else { 1800.0 };
        let step = (spacing / radius).asin();
        let mouse = c.ui.inp.mouse;
        let enter = |i: usize, t: f32| out_cubic((t - 0.05 - i as f32 * 0.05) / 0.45);
        // where each card rests
        let rest: Vec<Frame> = (0..CARDS.len())
            .map(|i| {
                let th = (i as f32 - 2.0) * step;
                let k = enter(i, self.t);
                let x = cx + radius * th.sin() * k;
                let y = cy + radius * (1.0 - th.cos()) + (1.0 - k) * 60.0;
                Frame::new(x, y, th * 0.85 * k)
            })
            .collect();
        // the card under the pointer: the nearest to the pointer among those it is inside
        let hit = if c.ui.nav.on {
            (0..CARDS.len()).find(|&i| c.ui.nav.focus == hid(&("fan", i)))
        } else if c.ui.input_here() {
            (0..CARDS.len()).filter(|&i| rest[i].contains(mouse, cw, ch)).min_by(|&a, &b| (rest[a].cx - mouse.x).abs().total_cmp(&(rest[b].cx - mouse.x).abs()))
        } else {
            None
        };
        let badges = c.save.badges();
        // every card keeps room for as many lines of status as the longest needs, so their
        // titles stand at one height across the fan
        let status: Vec<(f32, Vec<String>)> = CARDS.iter().map(|&k| self.status(c, k, cw)).collect();
        let rows = status.iter().map(|s| s.1.len()).max().unwrap_or(1);
        let mut order: Vec<usize> = vec![0, 4, 1, 3, 2];
        if let Some(hi) = hit {
            order.retain(|&i| i != hi);
            order.push(hi);
        }
        let mut open = None;
        for &i in &order {
            let card = CARDS[i];
            let id = hid(&("fan", i));
            let r = Rect::new(rest[i].cx - cw * 0.5, rest[i].cy - ch * 0.5, cw, ch);
            self.spots.cards[i] = r;
            // (the cards overlap: the pointer reaches only the one `hit` chose, the keys all)
            let resp = c.ui.interact_if(id, r, hit == Some(i));
            let lift = c.ui.smooth(id ^ 9, if hit == Some(i) { 1.0 } else { 0.0 }, 12.0);
            let f0 = rest[i];
            let up_dir = vec2(f0.sin, -f0.cos);
            // at rest each card breathes on its own beat
            let bob = if c.fx.still() { 0.0 } else { (self.t * 1.1 + i as f32 * 0.9).sin() * 3.0 * (1.0 - lift) };
            let pos = vec2(f0.cx, f0.cy) + up_dir * (lift * 26.0 - resp.press_t * 6.0 + bob);
            let f = Frame::new(pos.x, pos.y, f0.rot * (1.0 - 0.35 * lift));
            let k = enter(i, self.t).clamp(0.0, 1.0);
            c.g.push_alpha(k);
            let badge = match card {
                Card::Journey => badges.journey,
                Card::Collection => badges.collection,
                _ => 0,
            };
            self.draw_card(c, card, f, (cw, ch), lift, badge, (&status[i], rows));
            c.g.pop();
            if resp.clicked {
                c.ui.sound(crate::ui::UiSound::Tap);
                c.sfx(Sfx::CardPlace);
                open = Some(card);
            }
        }
        match open {
            Some(Card::Journey) => return Some(Page::Journey),
            Some(Card::Collection) => return Some(Page::Collection),
            Some(Card::Ranking) => return Some(Page::Ranking),
            Some(Card::Quick) => c.push(Overlay::Practice(Box::new(PracticeSetup::new()))),
            Some(Card::Online) => {
                let m = OnlineMenu::new(c);
                c.push(Overlay::Online(Box::new(m)));
            }
            None => {}
        }
        // keyboard: Enter continues the Journey
        if c.overlays.is_empty() && !c.ui.has_focus() && c.ui.key(KeyCode::Enter) {
            let next = c.save.journey.next_stage();
            if !c.save.journey.finished() {
                c.push(Overlay::Stage(Box::new(StageInfo::new(next))));
            }
        }
        None
    }

    fn subtitle(&self, c: &Ctx, card: Card) -> String {
        match card {
            Card::Journey => {
                if c.save.journey.finished() {
                    tr("journey_done").to_string()
                } else {
                    let i = c.save.journey.next_stage();
                    trf("next_opponent", &[&crate::data::stage_name(i)])
                }
            }
            Card::Quick => {
                // a tournament under way comes first
                if let Some(cup) = c.save.tour.cup.as_ref().filter(|x| x.playing()) {
                    format!("{} · {}", crate::tour::cup_name(cup.tier), crate::tour::round_name(cup.stage()))
                } else if let Some(a) = c.save.tour.arena.as_ref().filter(|a| !a.over) {
                    format!("{} · {}", tr("arena"), trf("arena_round", &[&(a.round() + 1).min(crate::tour::ARENA_ROUNDS), &crate::tour::ARENA_ROUNDS]))
                } else {
                    tr("quick_match_sub").to_string()
                }
            }
            Card::Online => {
                if c.online.players_online > 0 {
                    trn("players_online", c.online.players_online as u64, &[&c.online.players_online])
                } else {
                    tr("online_sub").to_string()
                }
            }
            Card::Collection => format!("{} / {}", c.save.owned.len(), Item::all().len()),
            Card::Ranking => {
                if c.save.online.registered || c.save.online.best_trophies > 0 {
                    data::league_label(League::of(c.save.online.trophies))
                } else {
                    tr("ranking_sub").to_string()
                }
            }
        }
    }

    /// A card's status laid out for a card `w` wide: one line, a little smaller if need be,
    /// else two. (size, lines)
    fn status(&self, c: &Ctx, card: Card, w: f32) -> (f32, Vec<String>) {
        let sub = self.subtitle(c, card);
        let width = w - 44.0;
        if c.g.measure(&sub, 17.0 * 0.85, Style::Italic) <= width {
            (c.g.fit(&sub, 17.0, Style::Italic, width), vec![sub])
        } else {
            c.g.fit_lines(&sub, 17.0, Style::Italic, width, 2)
        }
    }

    /// Draws a menu card `size` (w, h): ivory stock, a fine double border, suit indices in two
    /// corners, an engraved emblem, the title and its status, laid out by `status` (size and
    /// lines) in room for `rows` lines.
    ///
    /// The card is laid out from its foot up, as tall as it is: the status sits above the
    /// lower index, clear of it and of the inner border, then the rule and the title; the
    /// emblem takes what is left above them (smaller on a phone's card).
    #[allow(clippy::too_many_arguments)]
    fn draw_card(&self, c: &mut Ctx, card: Card, f: Frame, size: (f32, f32), lift: f32, badge: u32, status: (&(f32, Vec<String>), usize)) {
        let (w, h) = size;
        let ((ss, lines), rows) = (status.0, status.1.max(1));
        let hh = h * 0.5;
        let rot = f.rot;
        let main = card == Card::Journey;
        let ink = card.ink();
        // shadow, a warm halo when raised
        let sh = f.p(6.0 + lift * 6.0, 12.0 + lift * 14.0);
        c.g.shadow_rot(sh.x, sh.y, w, h, 14.0, rot, 18.0 + lift * 10.0, 18.0 + lift * 14.0, hexa(0x000000, 0.5 - lift * 0.1));
        if lift > 0.01 {
            c.g.shadow_rot(f.cx, f.cy, w + 18.0, h + 18.0, 20.0, rot, 22.0, 17.0, hexa(0xf3dfa2, 0.16 * lift));
        }
        c.g.rrect_rot(f.cx, f.cy, w, h, 14.0, rot, Fill::v(PAPER_TOP, PAPER_BOTTOM));
        // border: gilded for the main card
        if main {
            c.g.stroke_rot(f.cx, f.cy, w - 2.0, h - 2.0, 13.0, rot, 2.5, BRASS);
        } else {
            c.g.stroke_rot(f.cx, f.cy, w - 1.0, h - 1.0, 13.5, rot, 1.0, alpha(PAPER_LINE, 0.9));
        }
        c.g.stroke_rot(f.cx, f.cy, w - 20.0, h - 20.0, 8.0, rot, 1.2, alpha(ink, 0.55));
        c.g.stroke_rot(f.cx, f.cy, w - 27.0, h - 27.0, 6.0, rot, 0.7, alpha(ink, 0.3));
        // corner indices
        let p = f.p(-w * 0.5 + 30.0, -h * 0.5 + 32.0);
        c.art.draw_rot(&mut c.g, Art::Icon(card.suit()), p.x, p.y, 24.0, rot, alpha(ink, 0.85));
        let p = f.p(w * 0.5 - 30.0, h * 0.5 - 32.0);
        c.art.draw_rot(&mut c.g, Art::Icon(card.suit()), p.x, p.y, 24.0, rot + std::f32::consts::PI, alpha(ink, 0.85));
        // the status: its lines end above the band of the lower index (32 from the foot, 24
        // tall), in the room kept for `rows` of them, the lines it has in the middle of it
        let row_h = crate::gfx::text::scaled(&c.g, 17.0) + 2.0;
        let foot = hh - 32.0 - 12.0 - 5.0;
        let top = foot - rows as f32 * row_h;
        let lh = crate::gfx::text::scaled(&c.g, *ss) + 2.0;
        let first = top + (rows as f32 * row_h - lines.len() as f32 * lh) * 0.5 + lh * 0.5;
        for (k, l) in lines.iter().enumerate() {
            let sp = f.p(0.0, first + k as f32 * lh);
            c.g.text(l, sp.x, sp.y, TextOpts::body(*ss, TEXT_MUTED).style(Style::Italic).center().rot(rot));
        }
        // small rule
        let ry = top - 9.0;
        let rp = f.p(0.0, ry);
        c.g.rrect_rot(rp.x, rp.y, 6.0, 6.0, 0.5, rot + std::f32::consts::FRAC_PI_4, alpha(ink, 0.6));
        for s in [-1.0f32, 1.0] {
            let lp = f.p(s * 26.0, ry);
            c.g.rrect_rot(lp.x, lp.y, 30.0, 1.0, 0.5, rot, alpha(ink, 0.4));
        }
        // title (its descenders clear of the rule)
        let title = card.title();
        let fs = c.g.fit(title, 27.0, Style::Display, w - 30.0);
        let tfs = crate::gfx::text::scaled(&c.g, fs);
        let ty = ry - 9.0 - tfs * 0.6;
        let tp = f.p(0.0, ty);
        c.g.text(title, tp.x, tp.y, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center().rot(rot));
        // emblem: in the room between the top index (and the main card's "continue") and the
        // title, at most its full size
        let (et, eb) = (-hh + 42.0, ty - tfs * 0.36 - 12.0);
        let er = ((eb - et) * 0.5 - 4.0).clamp(20.0, 58.0);
        let e = f.p(0.0, (et + eb) * 0.5);
        c.g.circle(e.x, e.y, er, alpha(ink, 0.06));
        c.g.ring(e.x, e.y, er, 1.2, alpha(ink, 0.5));
        c.g.ring(e.x, e.y, er - 6.0, 0.7, alpha(ink, 0.3));
        for k in 0..4 {
            let a = rot + k as f32 * std::f32::consts::FRAC_PI_2;
            let d = vec2(a.cos(), a.sin()) * er;
            c.g.rrect_rot(e.x + d.x, e.y + d.y, 6.0, 6.0, 0.5, a + std::f32::consts::FRAC_PI_4, alpha(ink, 0.6));
        }
        c.art.draw_rot(&mut c.g, Art::Icon(card.icon()), e.x, e.y, er, rot, ink);
        if main {
            let cp = f.p(0.0, -h * 0.5 + 30.0);
            c.g.text(&up(tr("continue")), cp.x, cp.y, TextOpts::body(13.0, hex(0x7a2430)).style(Style::Black).center().rot(rot));
        }
        // now and then a gleam crosses the main card, as if it caught the lamp
        if main && rot.abs() < 0.002 && !c.fx.still() {
            const EVERY: f32 = 7.0;
            const SWEEP: f32 = 1.2;
            let u = ((self.t - 2.0).rem_euclid(EVERY)) / SWEEP;
            if self.t > 2.0 && u < 1.0 {
                let e = smooth(u);
                let x = f.cx - w * 0.9 + e * w * 1.8;
                let fade = (u * std::f32::consts::PI).sin();
                c.g.push_clip(f.cx - w * 0.5 + 10.0, f.cy - h * 0.5 + 10.0, w - 20.0, h - 20.0);
                c.g.glow_rect(x, f.cy, 46.0, h * 1.5, 20.0, 0.38, 18.0, hexa(0xfff2d0, 0.16 * fade));
                c.g.glow_rect(x + 34.0, f.cy, 12.0, h * 1.5, 6.0, 0.38, 6.0, hexa(0xfff2d0, 0.12 * fade));
                c.g.pop_clip();
            }
        }
        if badge > 0 {
            let bp = f.p(w * 0.5 - 12.0, -h * 0.5 + 12.0);
            widgets::dot(&mut c.g, bp.x, bp.y, badge);
        }
    }

    /// Today's challenges: three paper slips with progress, reward and claim.
    fn challenges(&mut self, c: &mut Ctx, r: Rect) {
        let left = secs_to_reset(c.now);
        // the small print a little larger on a phone, and the replace link easier to hit
        let phone = c.g.compact();
        let small = if phone { 14.5 } else { 13.0 };
        let label = format!("{}  ·  {}", up(tr("daily_challenges")), trf("resets_in", &[&widgets::fmt_dur(left)]));
        c.g.text(&label, r.x + r.w * 0.5, r.y - 22.0, TextOpts::caps(small, alpha(BRASS_HI, 0.85)).track(0.14));
        let quests = c.save.daily.quests.clone();
        let n = quests.len().max(1);
        let gap = 18.0;
        let sw = (r.w - gap * (n - 1) as f32) / n as f32;
        let mut claim = None;
        let mut reroll = None;
        // the first replacement of the day is free, the next ones cost coins
        let replace_label = match c.save.reroll_price() {
            Some(p) if p > 0 => format!("{} · {}", tr("replace"), widgets::fmt_num(p)),
            _ => tr("replace").to_string(),
        };
        for (i, q) in quests.iter().enumerate() {
            let Some(kind) = q.kind else { continue };
            let s = Rect::new(r.x + i as f32 * (sw + gap), r.y, sw, r.h);
            let tilt = [-0.012, 0.008, -0.006][i % 3];
            c.g.soft_rect_rot(s.x + s.w * 0.5 + 2.0, s.y + s.h * 0.5 + 5.0, s.w, s.h, 6.0, tilt, 10.0, hexa(0x000000, 0.45));
            c.g.rrect_rot(s.x + s.w * 0.5, s.y + s.h * 0.5, s.w, s.h, 6.0, tilt, Fill::v(PAPER_TOP, PAPER_BOTTOM));
            c.g.stroke_rot(s.x + s.w * 0.5, s.y + s.h * 0.5, s.w - 10.0, s.h - 10.0, 4.0, tilt, 0.8, alpha(PAPER_LINE, 0.7));
            // brass pin
            c.g.circle(s.x + s.w * 0.5, s.y + 4.0, 5.0, Fill::v(BRASS_HI, BRASS_LO));
            let done = q.progress >= q.target;
            let icy = s.y + s.h * 0.5;
            c.art.draw_fit(&mut c.g, Art::Icon(kind.icon()), s.x + 34.0, icy, 30.0, if q.claimed { alpha(TEXT_MUTED, 0.5) } else { hex(0x5a3a14) });
            let text = kind.text(q.target);
            let tx = s.x + 64.0;
            // the right column is as wide as what it holds: a check, the claim button,
            // or the reward over the replace link
            let (coins, _xp) = kind.reward(q.target);
            let amount = widgets::fmt_num(coins);
            let aw = c.g.measure(&amount, 18.0, Style::Black);
            let right_w = if q.claimed {
                48.0
            } else if done {
                // the claim button as wide as its word, so the challenge keeps its line
                (c.g.measure_o(tr("claim"), &TextOpts::caps(15.0, TEXT).track(0.08)) + 30.0).clamp(92.0, 130.0)
            } else {
                let replace = if c.save.reroll_price().is_some() { c.g.measure(&replace_label, small, Style::Bold) + 36.0 } else { 0.0 };
                (aw + 40.0).max(replace).max(84.0)
            };
            let avail = s.w - 64.0 - right_w - 18.0;
            let ink = if q.claimed { TEXT_MUTED } else { TEXT_DARK };
            // a challenge a little too long for its line gives up a tenth of its size; a long
            // one takes two lines rather than shrinking more
            let (fs, lines) = if c.g.measure(&text, 17.0 * 0.9, Style::Bold) <= avail {
                (c.g.fit(&text, 17.0, Style::Bold, avail), vec![text.clone()])
            } else {
                c.g.fit_lines(&text, 17.0, Style::Bold, avail, 2)
            };
            if let [one] = lines.as_slice() {
                c.g.text(one, tx, icy - 14.0, TextOpts::body(fs, ink).style(Style::Bold).left());
            } else {
                let fs = fs.min(15.0);
                for (k, l) in lines.iter().enumerate() {
                    c.g.text(l, tx, icy - 25.0 + k as f32 * (fs + 2.0), TextOpts::body(fs, ink).style(Style::Bold).left());
                }
            }
            let bw = s.w - 64.0 - right_w - 14.0;
            let t = (q.progress as f32 / q.target.max(1) as f32).min(1.0);
            c.g.rrect(tx, icy + 10.0, bw, 6.0, 3.0, hexa(0x5a4020, 0.18));
            if t > 0.0 {
                c.g.rrect(tx, icy + 10.0, (bw * t).max(6.0), 6.0, 3.0, Fill::h(hex(0xb48a3c), hex(0xd8b45e)));
            }
            c.g.text(&format!("{}/{}", q.progress.min(q.target), q.target), tx + bw, icy + 26.0, TextOpts::body(small, TEXT_MUTED).style(Style::Bold).right());
            let rx = s.x + s.w - right_w * 0.5 - 12.0;
            if q.claimed {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), rx, icy, 28.0, hex(0x2e6a3a));
            } else if done {
                if widgets::button(c, ("quest-claim", i), Rect::new(rx - right_w * 0.5, icy - 22.0, right_w, 44.0), Btn::new(tr("claim")).brass().size(15.0).pulse(true)) {
                    claim = Some((i, vec2(rx, icy)));
                }
            } else {
                c.art.draw_fit(&mut c.g, Art::Coin, rx - aw * 0.5 - 6.0, icy - 6.0, 22.0, WHITE);
                c.g.text(&amount, rx - aw * 0.5 + 8.0, icy - 6.0, TextOpts::body(18.0, hex(0x5a3a14)).style(Style::Black).left());
                if c.save.reroll_price().is_some() {
                    let lw = c.g.measure(&replace_label, small, Style::Bold) + 18.0;
                    let th = if phone { 38.0 } else { 24.0 };
                    let resp = c.ui.interact(hid(&("quest-reroll", i)), Rect::new(rx - lw * 0.5 - 4.0, icy + 20.0 - th * 0.5, lw + 8.0, th), true);
                    let col = mix(TEXT_MUTED, hex(0x7a2430), resp.hover_t);
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Refresh), rx - lw * 0.5 + 7.0, icy + 20.0, 14.0, col);
                    c.g.text(&replace_label, rx - lw * 0.5 + 18.0, icy + 20.0, TextOpts::body(small, col).style(Style::Bold).left());
                    if resp.clicked {
                        c.ui.sound(crate::ui::UiSound::Tap);
                        reroll = Some(i);
                    }
                }
            }
        }
        if let Some((i, at)) = claim {
            let list = c.save.claim_quest(i);
            crate::overlays::claim_feedback(c, tr("daily_challenges"), at, list);
        }
        if let Some(i) = reroll {
            match c.save.reroll_price() {
                Some(p) if p > c.save.coins => c.toast(tr("replace_no_coins"), crate::ui::ToastKind::Info),
                Some(0) => c.push(Overlay::confirm(tr("replace_challenge"), tr("replace_challenge_text"), Action::RerollQuest(i))),
                Some(p) => {
                    let text = crate::i18n::trf("replace_challenge_paid", &[&widgets::fmt_num(p)]);
                    c.push(Overlay::confirm(tr("replace_challenge"), &text, Action::RerollQuest(i)));
                }
                None => {}
            }
        }
    }
}
