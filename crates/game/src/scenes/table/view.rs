//! Table layout, card sprites (tweening, drawing) and hand/table interaction.

use escova_core::card::Card;
use macroquad::prelude::*;

use super::*;
use crate::data::TABLES;
use crate::i18n::trf;
use crate::ui::{hid, UiSound};

const PI: f32 = std::f32::consts::PI;

/// Inset of the rail's outer edge from the screen border.
pub(super) const RAIL_OUT: f32 = 10.0;
/// Inset of the felt (inner edge of the rail).
pub(super) const FELT_IN: f32 = 36.0;
/// Corner radius of the felt.
pub(super) const FELT_R: f32 = 40.0;

impl Table {
    // ───────────── layout ─────────────

    /// Four players, or three: a seat on each side of the felt.
    fn four(&self) -> bool {
        self.n() >= 3
    }

    /// A phone's short screen: the table is laid out for it, with larger cards in the hand,
    /// the rivals' hands reaching in from the edges and the counters closer together.
    pub(super) fn compact(&self) -> bool {
        self.screen_h < 800.0
    }

    /// Inset of the rail's outer edge, of the felt and the felt's corner radius.
    pub(super) fn felt_insets(&self) -> (f32, f32, f32) {
        if self.compact() { (6.0, 22.0, 30.0) } else { (RAIL_OUT, FELT_IN, FELT_R) }
    }

    /// Width of the deck's cards and of the capture piles'.
    fn stack_w(&self) -> (f32, f32) {
        if self.compact() { (84.0, 76.0) } else { (100.0, 90.0) }
    }

    pub(super) fn deck_pos(&self, _w: f32) -> Vec2 {
        let h = self.screen_h;
        match (self.compact(), self.four()) {
            (true, true) => vec2(190.0, h * 0.5),
            (true, false) => vec2(120.0, h * 0.48),
            (false, true) => vec2(340.0, 206.0),
            (false, false) => vec2(156.0, 412.0),
        }
    }

    pub(super) fn deck_pose(&self, w: f32, i: usize) -> Pose {
        let base = self.deck_pos(w);
        let k = i.min(39) as f32 * 0.32;
        Pose { pos: base + vec2(-k * 0.6, -k), rot: -0.04 + (i % 3) as f32 * 0.004, w: self.stack_w().0 }
    }

    pub(super) fn hand_anchor(&self, w: f32, rel: usize) -> Vec2 {
        let h = self.screen_h;
        if self.compact() {
            // the rivals' hands reach in from the edges, as if held across the table
            return match rel {
                0 => vec2(w * 0.5, h - 86.0),
                1 => vec2(w - 34.0, h * 0.55),
                2 => vec2(w * 0.5, 22.0),
                _ => vec2(34.0, h * 0.55),
            };
        }
        match rel {
            0 => vec2(w * 0.5, 772.0),
            1 => vec2(w - 92.0, 440.0),
            2 => vec2(w * 0.5, 104.0),
            _ => vec2(92.0, 440.0),
        }
    }

    fn hand_pose(&self, w: f32, seat: usize, k: usize, count: usize) -> Pose {
        let rel = self.rel(seat);
        let a = self.hand_anchor(w, rel);
        let mid = (count as f32 - 1.0) * 0.5;
        let d = k as f32 - mid;
        let long = count > 5;
        let compact = self.compact();
        match rel {
            0 => {
                let (cw, spread) = if compact {
                    // long hands (4 players) stay clear of the seat plaque and the action button
                    if long { (100.0, ((w - 700.0) / (count as f32 - 1.0)).clamp(36.0, 80.0)) } else { (124.0, 136.0) }
                } else if long {
                    (118.0, (820.0 / count as f32).min(96.0).min(((w - 760.0) / (count as f32 - 1.0)).max(48.0)))
                } else {
                    (HAND_W, 152.0)
                };
                Pose { pos: a + vec2(d * spread, d * d * if long { 2.0 } else { 6.0 }), rot: d * if long { 0.035 } else { 0.055 }, w: cw }
            }
            2 => {
                let spread = match (compact, long) {
                    (true, true) => 34.0,
                    (true, false) => 54.0,
                    (false, true) => 40.0,
                    (false, false) => 62.0,
                };
                Pose { pos: a + vec2(-d * spread, -d * d * 3.0), rot: PI - d * 0.06, w: if compact { 78.0 } else { 84.0 } }
            }
            1 => {
                let spread = match (compact, long) {
                    (true, true) => 24.0,
                    (true, false) => 44.0,
                    (false, true) => 30.0,
                    (false, false) => 50.0,
                };
                Pose { pos: a + vec2(d * d * 3.0, -d * spread), rot: -PI * 0.5 - d * 0.06, w: if compact { 70.0 } else { 74.0 } }
            }
            _ => {
                let spread = match (compact, long) {
                    (true, true) => 24.0,
                    (true, false) => 44.0,
                    (false, true) => 30.0,
                    (false, false) => 50.0,
                };
                Pose { pos: a + vec2(-d * d * 3.0, d * spread), rot: PI * 0.5 - d * 0.06, w: if compact { 70.0 } else { 74.0 } }
            }
        }
    }

    pub(super) fn table_center(&self, w: f32) -> Vec2 {
        if self.compact() {
            return vec2(w * 0.5, self.screen_h * if self.four() { 0.45 } else { 0.43 });
        }
        vec2(w * 0.5, if self.four() { 432.0 } else { 414.0 })
    }

    fn table_pose(&self, w: f32, k: usize, count: usize, card: Option<Card>) -> Pose {
        let c = self.table_center(w);
        let compact = self.compact();
        let max_w = match (compact, self.four()) {
            (true, true) => w - 520.0,
            (true, false) => w - 420.0,
            (false, true) => w - 560.0,
            (false, false) => w - 640.0,
        };
        let per_row = ((max_w / if compact { 112.0 } else { 136.0 }).floor() as usize).clamp(4, 7);
        let rows = count.div_ceil(per_row).max(1);
        let row = k / per_row;
        let in_row = if row + 1 == rows { count - row * per_row } else { per_row };
        let col = k % per_row;
        // (card width, spacing across, spacing down)
        let (cw, sx, sy) = match (compact, rows) {
            (true, 1) => (100.0, 112.0, 0.0),
            (true, 2) => (88.0, 100.0, 144.0),
            (true, _) => (72.0, 84.0, 118.0),
            (false, r) if r >= 3 => (100.0, 112.0, 150.0),
            (false, _) => (TABLE_W, 138.0, 196.0),
        };
        let x = c.x + (col as f32 - (in_row as f32 - 1.0) * 0.5) * sx;
        let y = c.y + (row as f32 - (rows as f32 - 1.0) * 0.5) * sy;
        let j = card.map(|c| hash01(c.id() as u64 * 7919) - 0.5).unwrap_or(0.0);
        Pose { pos: vec2(x + j * 8.0, y + j * 6.0), rot: j * 0.09, w: cw }
    }

    fn play_pose(&self, w: f32, seat: usize) -> Pose {
        let c = self.table_center(w);
        let (dy, dx, cw) = if self.compact() { (118.0, 220.0, 100.0) } else { (150.0, 260.0, TABLE_W) };
        let p = match self.rel(seat) {
            0 => c + vec2(0.0, dy),
            2 => c + vec2(0.0, -dy),
            1 => c + vec2(dx, 0.0),
            _ => c + vec2(-dx, 0.0),
        };
        Pose { pos: p, rot: 0.0, w: cw * 1.08 }
    }

    pub(super) fn pile_pos(&self, w: f32, team: usize) -> Vec2 {
        let mine = team == self.my_team();
        let h = self.screen_h;
        if self.compact() {
            return if self.n() == 3 && !mine {
                if self.rel(team) == 1 { vec2(w * 0.5 + 220.0, 70.0) } else { vec2(w * 0.5 - 160.0, 70.0) }
            } else if self.four() {
                if mine { vec2(w - 150.0, h * 0.63) } else { vec2(w * 0.5 + 230.0, 70.0) }
            } else if mine {
                vec2(w - 150.0, h * 0.62)
            } else {
                vec2(w - 150.0, 222.0)
            };
        }
        if self.n() == 3 && !mine {
            // the top edge is free: one pile for each rival, on their side
            let right = self.rel(team) == 1;
            if right { vec2(w * 0.5 + 250.0, 122.0) } else { vec2(w * 0.5 - 170.0, 122.0) }
        } else if self.four() {
            if mine { vec2(w - 150.0, 660.0) } else { vec2((w - 470.0).max(w * 0.5 + 290.0), 122.0) }
        } else if mine {
            vec2(w - 150.0, 650.0)
        } else {
            vec2(w - 150.0, 252.0)
        }
    }

    fn pile_pose(&self, w: f32, team: usize, k: usize) -> Pose {
        let p = self.pile_pos(w, team);
        let kk = k.min(30) as f32;
        let j = hash01(k as u64 * 31 + team as u64) - 0.5;
        Pose { pos: p + vec2(-kk * 0.3 + j * 3.0, -kk * 0.45), rot: j * 0.12, w: self.stack_w().1 }
    }

    fn mark_pose(&self, w: f32, team: usize, k: usize) -> Pose {
        let p = self.pile_pos(w, team);
        let j = hash01(k as u64 * 17 + 3) - 0.5;
        let pw = self.stack_w().1;
        let (x0, step) = if self.compact() { (60.0, 18.0) } else { (70.0, 20.0) };
        Pose { pos: p + vec2(-x0 - k as f32 * step, 10.0 + k as f32 * 4.0 + j * 6.0), rot: PI * 0.5 + j * 0.1, w: pw }
    }

    /// Recomputes every sprite's target pose; sprites whose target moved start a tween.
    pub(super) fn relayout(&mut self, w: f32) {
        let mut targets: Vec<(usize, Pose, f32, f32)> = vec![];
        for (k, &i) in self.deck.iter().enumerate() {
            targets.push((i, self.deck_pose(w, k), 0.0, k as f32 * 0.001));
        }
        for (p, h) in self.hands.iter().enumerate() {
            for (k, &i) in h.iter().enumerate() {
                let face = if p == self.me && self.spr[i].card.is_some() { 1.0 } else { 0.0 };
                let z = if p == self.me { 6.0 } else { 3.0 };
                let mut pose = self.hand_pose(w, p, k, h.len());
                // played online, the answer on its way: already part of the way out
                if p == self.me && self.waiting_server > 0.0 && self.sent == Some(i) {
                    pose = lerp_pose(pose, self.play_pose(w, self.me), 0.4);
                }
                targets.push((i, pose, face, z + k as f32 * 0.01));
            }
        }
        let tc = self.table.len();
        for (k, &i) in self.table.iter().enumerate() {
            targets.push((i, self.table_pose(w, k, tc, self.spr[i].card), 1.0, 2.0 + k as f32 * 0.01));
        }
        if let Some(i) = self.playing {
            targets.push((i, self.play_pose(w, self.play_seat()), 1.0, 8.0));
        }
        for team in 0..self.sides() {
            for (k, &i) in self.marks[team].iter().enumerate() {
                targets.push((i, self.mark_pose(w, team, k), 1.0, 0.5 + k as f32 * 0.01));
            }
            for (k, &i) in self.piles[team].iter().enumerate() {
                targets.push((i, self.pile_pose(w, team, k), 0.0, 1.0 + k as f32 * 0.001));
            }
        }
        for (i, pose, face, z) in targets {
            let s = &mut self.spr[i];
            s.face_to = face;
            s.z = z;
            let d = (s.to.pos - pose.pos).length() + (s.to.rot - pose.rot).abs() * 100.0 + (s.to.w - pose.w).abs();
            if d > 0.5 {
                s.from = s.cur;
                s.to = pose;
                s.t = 0.0;
                let dist = (s.cur.pos - pose.pos).length();
                s.dur = (0.24 + dist / 2600.0).min(0.55);
            }
        }
    }

    /// Seat whose card sits on the play spot.
    fn play_seat(&self) -> usize {
        self.play_from.min(self.n() - 1)
    }

    pub(super) fn step_sprites(&mut self, c: &mut Ctx, dt: f32) {
        self.relayout(c.g.w);
        for s in &mut self.spr {
            s.glow = approach(s.glow, s.glow_to, 12.0, dt);
            s.shake = (s.shake - dt * 2.2).max(0.0);
            if s.delay > 0.0 {
                s.delay -= dt;
                continue;
            }
            if s.t < 1.0 {
                s.t = (s.t + dt / s.dur).min(1.0);
                let e = out_cubic(s.t);
                let mut p = lerp_pose(s.from, s.to, e);
                p.pos.y -= bump(s.t) * s.arc;
                p.w *= 1.0 + bump(s.t) * s.arc * 0.0025;
                s.cur = p;
            } else {
                s.cur = s.to;
            }
            if (s.face - s.face_to).abs() > 0.001 {
                let sp = dt / 0.28;
                s.face = if s.face < s.face_to { (s.face + sp).min(s.face_to) } else { (s.face - sp).max(s.face_to) };
            }
        }
    }

    // ───────────── drawing ─────────────

    /// The table: dark wood room, a walnut rail with a fine brass inlay and the felt.
    pub(super) fn draw_background(&mut self, c: &mut Ctx) {
        let th = &TABLES[(self.theme as usize).min(TABLES.len() - 1)];
        let (w, h) = (c.g.w, c.g.h);
        let rail = th.rail;
        let (rail_out, felt_in, felt_r) = self.felt_insets();
        // rail: rounded wooden frame resting on the room
        let o = Rect::new(rail_out, rail_out, w - rail_out * 2.0, h - rail_out * 2.0);
        let ro = felt_r + (felt_in - rail_out);
        // (the room shows only in the margin around the rail: the rest is not shaded)
        c.g.backdrop_around(mix(darken(rail, 0.35), hex(0x1a120c), 0.5), hex(0x0b0806), hexa(0xffffff, 0.05), o.x, o.y, o.w, o.h, ro);
        // (the shadow's middle lies under the rail, and the rail's under the felt: neither
        // is shaded)
        c.g.shadow(o.x - 2.0, o.y + 8.0, o.w + 4.0, o.h, ro, 26.0, ro * 0.3 + 10.0, hexa(0x000000, 0.65));
        c.g.rrect_band(o.x, o.y, o.w, o.h, ro, ro - felt_r * std::f32::consts::FRAC_1_SQRT_2 + 2.0, Fill::v(lighten(rail, 0.10), darken(rail, 0.25)));
        // grain: long faint streaks along the four sides
        let band = felt_in - rail_out;
        for k in 0..22 {
            let j = hash01(k as u64 * 7 + 1);
            let j2 = hash01(k as u64 * 13 + 5);
            let col = if k % 3 == 0 { hexa(0xffe0b0, 0.05) } else { hexa(0x000000, 0.16) };
            let off = 3.0 + j * (band - 6.0);
            let len = 160.0 + j2 * (w * 0.45);
            let x0 = ro + j2 * (w - ro * 2.0 - len).max(0.0);
            match k % 4 {
                0 => c.g.rrect(x0, o.y + off, len, 0.8, 0.4, col),
                1 => c.g.rrect(x0, o.y + o.h - off, len, 0.8, 0.4, col),
                2 => {
                    let l = (len * 0.5).min(h - ro * 2.0);
                    let y0 = ro + j * (h - ro * 2.0 - l).max(0.0);
                    c.g.rrect(o.x + off, y0, 0.8, l, 0.4, col)
                }
                _ => {
                    let l = (len * 0.5).min(h - ro * 2.0);
                    let y0 = ro + j2 * (h - ro * 2.0 - l).max(0.0);
                    c.g.rrect(o.x + o.w - off, y0, 0.8, l, 0.4, col)
                }
            }
        }
        // bevels: light on the outer edge, dark where the rail meets the inlay
        c.g.stroke(o.x, o.y, o.w, o.h, ro, 1.2, hexa(0xffe7c0, 0.16));
        c.g.stroke(o.x + 1.2, o.y + 1.2, o.w - 2.4, o.h - 2.4, ro - 1.2, 1.0, hexa(0x000000, 0.35));
        // brass inlay
        let f = Rect::new(felt_in, felt_in, w - felt_in * 2.0, h - felt_in * 2.0);
        c.g.stroke(f.x - 6.0, f.y - 6.0, f.w + 12.0, f.h + 12.0, felt_r + 6.0, 2.0, hexa(0x000000, 0.45));
        c.g.stroke(f.x - 4.5, f.y - 4.5, f.w + 9.0, f.h + 9.0, felt_r + 4.5, 1.5, alpha(BRASS, 0.85));
        c.g.stroke(f.x - 4.0, f.y - 4.0, f.w + 8.0, f.h + 8.0, felt_r + 4.0, 0.6, alpha(BRASS_HI, 0.35));
        // felt, with the rail's shadow falling on its edge
        c.g.felt_round(f.x, f.y, f.w, f.h, felt_r, &th.felt);
        c.g.stroke(f.x, f.y, f.w, f.h, felt_r, 8.0, hexa(0x000000, 0.22));
        c.g.stroke(f.x, f.y, f.w, f.h, felt_r, 20.0, hexa(0x000000, 0.10));
        c.g.stroke(f.x, f.y, f.w, f.h, felt_r, 40.0, hexa(0x000000, 0.05));
        // a fine ring printed on the cloth around the playing area
        let tc = self.table_center(w);
        let print = alpha(mix(th.accent, BRASS_HI, 0.55), 0.10);
        let rr = if self.compact() { 230.0 } else { 300.0 };
        c.g.ring(tc.x, tc.y, rr, 1.2, print);
        c.g.ring(tc.x, tc.y, rr - 7.0, 0.7, alpha(print, 0.7));
        for k in 0..4 {
            let a = k as f32 * PI * 0.5;
            c.g.rrect_rot(tc.x + a.cos() * (rr - 3.5), tc.y + a.sin() * (rr - 3.5), 7.0, 7.0, 0.5, PI * 0.25, print);
        }
    }

    pub(super) fn draw_zones(&mut self, c: &mut Ctx) {
        let w = c.g.w;
        let p = self.deck_pos(w);
        let (dw, _) = self.stack_w();
        // (an empty capture pile shows nothing: an outline there read as cards left over)
        if self.deck.is_empty() {
            Self::empty_spot(c, p, dw);
        }
    }

    /// Faint outline where a stack of cards will be.
    fn empty_spot(c: &mut Ctx, p: Vec2, cw: f32) {
        let ch = cw / RATIO;
        c.g.stroke(p.x - cw * 0.5, p.y - ch * 0.5, cw, ch, cw * 0.1, 1.0, alpha(BRASS_HI, 0.16));
        c.g.stroke(p.x - cw * 0.5 + 5.0, p.y - ch * 0.5 + 5.0, cw - 10.0, ch - 10.0, cw * 0.08, 0.6, alpha(BRASS_HI, 0.08));
    }

    /// Small counters on the deck and on both capture piles.
    pub(super) fn draw_counters(&mut self, c: &mut Ctx) {
        let w = c.g.w;
        // the chips sit on the cards' lower right corner
        let (dw, pw) = self.stack_w();
        if !self.deck.is_empty() {
            let n = self.deck_left.min(self.deck.len());
            if n > 0 {
                let p = self.deck_pos(w);
                Self::counter_chip(c, p.x + dw * 0.42, p.y + dw * 0.66, &n.to_string(), None);
                crate::a11y::reword(|n| trf("a11y_deck", &[&n]));
            }
        }
        for team in 0..self.sides() {
            let n = self.piles[team].len() + self.marks[team].len();
            if n == 0 {
                continue;
            }
            let p = self.pile_pos(w, team);
            let col = team_color(team == self.my_team());
            Self::counter_chip(c, p.x + pw * 0.42, p.y + pw * 0.69, &n.to_string(), Some(col));
            crate::a11y::reword(|n| trf("a11y_pile", &[&self.team_name(team), &n]));
        }
    }

    /// Dark leather chip with a brass edge and a number (optional team dot).
    fn counter_chip(c: &mut Ctx, cx: f32, cy: f32, label: &str, dot: Option<Color>) {
        let fs = 16.0;
        let tw = c.g.measure(label, fs, Style::Black);
        let w = (tw + if dot.is_some() { 30.0 } else { 20.0 }).max(30.0);
        let h = 26.0;
        let x = cx - w * 0.5;
        c.g.soft_rect(x, cy - h * 0.5 + 3.0, w, h, 7.0, 6.0, hexa(0x000000, 0.45));
        c.g.rrect(x, cy - h * 0.5, w, h, 7.0, Fill::v(PANEL_TOP, PANEL_BOTTOM));
        c.g.stroke(x, cy - h * 0.5, w, h, 7.0, 1.0, alpha(BRASS, 0.7));
        match dot {
            Some(col) => {
                c.g.circle(x + 11.0, cy, 3.5, col);
                c.g.text(label, x + 19.0, cy, TextOpts::label(fs).left().no_shadow());
            }
            None => {
                c.g.text(label, cx, cy, TextOpts::label(fs).no_shadow());
            }
        }
    }

    /// Draws one card. `face` 0 = back, 1 = front (in between = flipping).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_card(c: &mut Ctx, card: Option<Card>, back: u16, p: Pose, face: f32, glow: f32, lift: f32, tint: Color) {
        let h = p.w / RATIO;
        let squeeze = (face * 2.0 - 1.0).abs().max(0.02);
        let show_face = face >= 0.5 && card.is_some();
        let tex = if show_face {
            card.and_then(|cd| c.cards.faces[cd.id() as usize].clone())
        } else {
            Self::back_tex(c, back, h)
        };
        // shadow (drawn with the card's texture when it has one: the card and its shadows
        // are then one batch)
        let shadow = |c: &mut Ctx, x: f32, y: f32, soft: f32, covered: f32, col: Color| match &tex {
            Some(t) => c.g.card_shadow(t, x, y, p.w * squeeze, h, p.w * 0.12, p.rot, soft, covered, col),
            None => c.g.shadow_rot(x, y, p.w * squeeze, h, p.w * 0.12, p.rot, soft, covered, col),
        };
        let so = 5.0 + lift * 14.0;
        shadow(c, p.pos.x + so * 0.4, p.pos.y + so, 8.0 + lift * 10.0, p.w * 0.04 + so + 2.0, hexa(0x000010, 0.38 - lift * 0.08));
        if c.g.quality >= 3 && lift < 0.9 {
            // ultra: the tight, dark shadow where the card touches the cloth (it fades as the
            // card is lifted off it)
            shadow(c, p.pos.x + 0.5, p.pos.y + 1.5, 2.5, p.w * 0.04 + 3.0, hexa(0x000008, 0.32 * (1.0 - lift)));
        }
        if glow > 0.01 {
            let pulse = 0.85 + 0.15 * (c.g.t * 3.0).sin();
            c.g.glow_rect(p.pos.x, p.pos.y, p.w * squeeze + 22.0, h + 22.0, p.w * 0.18, p.rot, 16.0, hexa(0xf3c86a, 0.55 * glow * pulse));
        }
        match tex {
            Some(t) => c.g.card_quad(&t, p.pos.x, p.pos.y, p.w, h, p.rot, squeeze, tint),
            None => {
                c.g.rrect_rot(p.pos.x, p.pos.y, p.w * squeeze, h, p.w * 0.14, p.rot, Fill::v(WINE, WINE_DEEP));
                c.g.stroke_rot(p.pos.x, p.pos.y, p.w * squeeze - 10.0, h - 10.0, p.w * 0.1, p.rot, 1.0, alpha(BRASS, 0.6));
            }
        }
        if glow > 0.01 {
            c.g.stroke_rot(p.pos.x, p.pos.y, p.w * squeeze + 5.0, h + 5.0, p.w * 0.155, p.rot, 2.0, alpha(BRASS_HI, glow));
        }
    }

    /// The back's rasterized art, or None while it isn't ready (drawn as a plain back).
    fn back_tex(c: &mut Ctx, back: u16, h: f32) -> Option<Texture2D> {
        let art = crate::data::back_art(back)?;
        let px = c.g.len(h) * c.g.dpi;
        c.art.get(art, px).cloned()
    }

    pub(super) fn draw_cards(&mut self, c: &mut Ctx) {
        let mut order: Vec<usize> = (0..self.spr.len()).collect();
        let drag_id = self.drag.filter(|d| d.active).map(|d| d.spr);
        order.sort_by(|&a, &b| {
            let za = self.spr[a].z + if self.spr[a].moving() { 20.0 } else { 0.0 };
            let zb = self.spr[b].z + if self.spr[b].moving() { 20.0 } else { 0.0 };
            za.partial_cmp(&zb).unwrap()
        });
        // shake offsets of the deck during the shuffle
        let can = self.can_play();
        for &i in &order {
            if Some(i) == drag_id {
                continue;
            }
            let s = self.spr[i].clone();
            let mut p = s.cur;
            if s.shake > 0.0 {
                p.pos.x += (self.time * 60.0 + i as f32).sin() * s.shake * 7.0;
            }
            let mut lift = 0.0;
            let mut tint = WHITE;
            if s.zone == Zone::Hand(self.me) {
                let sel = self.sel_hand == Some(i);
                let hov = self.hover_id() == Some(i);
                let target = if sel { 1.0 } else if hov && can { 0.45 } else { 0.0 };
                let l = c.ui.spring(hid(&("lift", i)), target, 260.0, 18.0);
                lift = l;
                p.pos.y -= l * 34.0;
                p.w *= 1.0 + l * 0.05;
                if !can && self.turn != self.me {
                    tint = hex(0xd9d2c4);
                }
            }
            if s.zone == Zone::Table && self.sel_table.contains(&i) {
                let l = c.ui.spring(hid(&("tsel", i)), 1.0, 260.0, 18.0);
                p.pos.y -= l * 10.0;
                lift = l * 0.6;
            } else if s.zone == Zone::Table {
                let l = c.ui.spring(hid(&("tsel", i)), 0.0, 260.0, 18.0);
                p.pos.y -= l * 10.0;
                if can && self.hover_id() == Some(i) {
                    lift = 0.25;
                }
            }
            let mut glow = s.glow;
            if self.kcur == Some(i) && can {
                // the keyboard / gamepad cursor
                glow = glow.max(0.55 + 0.2 * (self.time * 4.0).sin());
            }
            if s.zone == Zone::Table && self.sel_table.contains(&i) {
                glow = glow.max(0.9);
            }
            if s.zone == Zone::Hand(self.me) && self.sel_hand == Some(i) {
                glow = glow.max(0.75);
            }
            if can && self.sopro_hinted() && s.zone == Zone::Table && s.card.is_some() && s.card == self.sopro_offer() && !self.sel_table.contains(&i) {
                // the tutorial's forgotten 15 calls for attention (never in a real match)
                glow = glow.max(0.5 + 0.4 * (self.time * 3.4).sin().abs());
            }
            if let Some(co) = &self.coach
                && s.card.is_some_and(|cd| co.highlight().contains(&cd))
                && !(self.sel_hand == Some(i) || self.sel_table.contains(&i))
            {
                glow = glow.max(0.45 + 0.4 * (self.time * 3.0).sin().abs());
            }
            Self::draw_card(c, s.card, s.back, p, s.face, glow, lift, tint);
        }
        self.draw_counters(c);
        if let Some(d) = self.drag.filter(|d| d.active) {
            let s = self.spr[d.spr].clone();
            let vx = c.ui.inp.mouse.x - c.ui.inp.prev_mouse.x;
            let tilt = c.ui.smooth(hid("dragtilt"), (vx * 0.01).clamp(-0.25, 0.25), 14.0);
            let p = Pose { pos: d.pos - d.grab, rot: tilt, w: s.cur.w * 1.1 };
            Self::draw_card(c, s.card, s.back, p, 1.0, 0.8, 1.2, WHITE);
        }
    }

    /// Card under the pointer or the keyboard cursor (my hand or table), top-most first.
    pub(super) fn hover_id(&self) -> Option<usize> {
        self.kcur.or_else(|| self.pick(self.mouse_cache))
    }

    /// Keys and gamepad: the arrows move a cursor over my hand and the table, Enter / Space /
    /// A picks the card under it (a second time on a hand card plays it). Returns true when
    /// the keys were used.
    fn key_cursor(&mut self, c: &mut Ctx) -> bool {
        // the table takes the arrows and Enter from the widget focus while cards can be played
        c.ui.nav_hold();
        if !c.ui.nav.on {
            self.kcur = None;
        }
        let hand = self.hands[self.me].clone();
        let valid = |t: &Self, i: usize| hand.contains(&i) || t.table.contains(&i);
        if self.kcur.is_some_and(|i| !valid(self, i)) {
            self.kcur = None;
        }
        let dir = [(KeyCode::Left, vec2(-1.0, 0.0)), (KeyCode::Right, vec2(1.0, 0.0)), (KeyCode::Up, vec2(0.0, -1.0)), (KeyCode::Down, vec2(0.0, 1.0))]
            .into_iter()
            .find(|(k, _)| c.ui.key(*k))
            .map(|(_, d)| d);
        if let Some(d) = dir {
            c.ui.nav.on = true;
            let rect = |i: usize| {
                let (p, w, h, _) = rect_of(self.spr[i].cur);
                Rect::new(p.x - w * 0.5, p.y - h * 0.5, w, h)
            };
            match self.kcur {
                None => {
                    // the first key shows the cursor on the selected card, or mid-hand
                    self.kcur = self.sel_hand.or_else(|| hand.get(hand.len() / 2).copied());
                }
                Some(from) => {
                    let cands: Vec<(u64, Rect)> = hand.iter().chain(self.table.iter()).map(|&i| (i as u64, rect(i))).collect();
                    if let Some(to) = crate::ui::nav::toward(&cands, rect(from), d) {
                        self.kcur = Some(to as usize);
                        c.ui.sound(UiSound::Tab);
                    }
                }
            }
            return true;
        }
        let press = c.ui.key(KeyCode::Enter) || c.ui.key(KeyCode::KpEnter) || c.ui.key(KeyCode::Space);
        let Some(i) = self.kcur.filter(|_| press && c.ui.nav.on) else { return false };
        self.press_card(c, i);
        true
    }

    /// The cards for a screen reader, each a thing it can stop at and press as the keyboard's
    /// cursor does. Returns true when one was pressed.
    fn spoken_cards(&mut self, c: &mut Ctx) -> bool {
        if !crate::a11y::on() {
            return false;
        }
        let mut press = None;
        for i in self.table.iter().chain(&self.hands[self.me]).copied().collect::<Vec<_>>() {
            let Some(card) = self.spr[i].card else { continue };
            let mine = self.spr[i].zone == Zone::Hand(self.me);
            let label = trf(if mine { "a11y_in_hand" } else { "a11y_on_table" }, &[&crate::a11y::card(card)]);
            let (p, w, h, _) = rect_of(self.spr[i].cur);
            let chosen = self.sel_hand == Some(i) || self.sel_table.contains(&i);
            if c.ui.spoken(hid(&("card", card.id())), Rect::new(p.x - w * 0.5, p.y - h * 0.5, w, h), &label, chosen) {
                press = Some(i);
            }
        }
        if let Some(i) = press {
            self.press_card(c, i);
        }
        press.is_some()
    }

    /// Picks the card `i` by key; again on a picked card of the hand, plays it.
    fn press_card(&mut self, c: &mut Ctx, i: usize) {
        if self.table.contains(&i) && self.sel_table.contains(&i) && self.sopro_attempt() {
            // a second press on picked table cards that add up to 15 tries the sopro (whether a
            // 15 was really left is for the player to have noticed)
            self.commit_sopro(c);
        } else if self.table.contains(&i) {
            self.toggle_table(c, i);
        } else if self.sel_hand == Some(i) {
            self.commit(c);
        } else if self.coach_keeps_hand(i) {
            self.coach_refuse(c, Some(i));
        } else {
            self.sel_hand = Some(i);
            c.sfx(Sfx::CardSelect);
        }
    }

    /// Whether the tutorial's lesson keeps this card of the hand from being picked (it is
    /// not the card the lesson plays).
    fn coach_keeps_hand(&self, i: usize) -> bool {
        self.coach.as_ref().is_some_and(|co| self.spr[i].card.is_some_and(|cd| !co.picks_hand(cd)))
    }

    fn toggle_table(&mut self, c: &mut Ctx, i: usize) {
        if let Some(k) = self.sel_table.iter().position(|&x| x == i) {
            self.sel_table.remove(k);
            c.sfx(Sfx::CardDeselect);
        } else if self.coach.as_ref().is_some_and(|co| self.spr[i].card.is_some_and(|cd| !co.picks_table(cd))) {
            // not a card of the tutorial's lesson
            self.coach_refuse(c, Some(i));
        } else {
            self.sel_table.push(i);
            c.sfx(Sfx::CardSelect);
        }
    }

    pub(super) fn pick(&self, m: Vec2) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for &i in self.hands.get(self.me).into_iter().flatten().chain(self.table.iter()) {
            let s = &self.spr[i];
            let mut p = s.cur;
            if s.zone == Zone::Hand(self.me) && self.sel_hand == Some(i) {
                p.pos.y -= 34.0;
            }
            let (c, w, h, r) = rect_of(p);
            if hit(m, c, w, h, r) && best.is_none_or(|(_, z)| s.z > z) {
                best = Some((i, s.z));
            }
        }
        best.map(|b| b.0)
    }

    // ───────────── input ─────────────

    pub(super) fn handle_input(&mut self, c: &mut Ctx, can: bool) {
        self.mouse_cache = c.ui.inp.mouse;
        if !can || !c.ui.input_here() || c.ui.modal_open() {
            self.drag = None;
            if !can && self.turn != self.me {
                self.sel_hand = None;
                self.sel_table.clear();
            }
            return;
        }
        let m = c.ui.inp.mouse;
        if self.spoken_cards(c) {
            return;
        }
        if self.key_cursor(c) {
            return;
        }
        let hand = self.hands[self.me].clone();
        // keyboard shortcuts
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9, KeyCode::Key0];
        for (k, key) in keys.iter().enumerate() {
            if c.ui.key(*key)
                && let Some(&i) = hand.get(k)
            {
                self.toggle_hand(c, i);
            }
        }
        if (c.ui.key(KeyCode::Enter) || c.ui.key(KeyCode::KpEnter) || c.ui.key(KeyCode::Space)) && self.sel_hand.is_some() {
            self.commit(c);
            return;
        }
        if (c.ui.key(KeyCode::Enter) || c.ui.key(KeyCode::KpEnter) || c.ui.key(KeyCode::Space)) && self.sopro_attempt() {
            self.commit_sopro(c);
            return;
        }
        if c.ui.key(KeyCode::Escape) && (self.sel_hand.is_some() || !self.sel_table.is_empty()) {
            self.sel_hand = None;
            self.sel_table.clear();
            c.sfx(Sfx::CardDeselect);
        }
        // the right button takes back the card held or picked, and the table cards with it
        if c.ui.inp.right_pressed && (self.drag.is_some_and(|d| !d.off) || self.sel_hand.is_some() || !self.sel_table.is_empty()) {
            c.ui.inp.right_pressed = false;
            if let Some(d) = &mut self.drag {
                d.active = false;
                d.off = true;
            }
            self.sel_hand = None;
            self.sel_table.clear();
            c.sfx(Sfx::CardDeselect);
            return;
        }
        let over = self.pick(m);
        if c.ui.inp.pressed
            && let Some(i) = over
            && hand.contains(&i)
        {
            let p = self.spr[i].cur.pos;
            self.drag = Some(Drag { spr: i, grab: m - p, pos: m, active: false, off: false });
            c.ui.claim(hid("card-drag"));
        }
        if let Some(d) = &mut self.drag {
            d.pos = m;
            if !d.active && !d.off && c.ui.inp.down && c.ui.inp.press_travel > 14.0 {
                d.active = true;
                c.sfx(Sfx::CardSelect);
            }
        }
        if c.ui.inp.released {
            if let Some(d) = self.drag.take() {
                if d.off {
                    return;
                }
                if d.active {
                    // dropped above the hand → play it with the current table selection (a
                    // card let go over the hand, after a finger slid a little on it, stays)
                    let at = self.spr[d.spr].cur;
                    if m.y < at.pos.y - at.w / RATIO * 0.5 - 18.0 {
                        if self.coach_keeps_hand(d.spr) {
                            self.coach_refuse(c, Some(d.spr));
                        } else {
                            self.sel_hand = Some(d.spr);
                            self.commit(c);
                        }
                    } else if !self.coach_keeps_hand(d.spr) {
                        // let go over the hand: a tap that slid, and the card is picked
                        self.sel_hand = Some(d.spr);
                    }
                    return;
                }
                if over == Some(d.spr) {
                    self.toggle_hand(c, d.spr);
                }
                return;
            }
            if let Some(i) = over
                && self.table.contains(&i)
                && !c.ui.drag_cancel
            {
                self.toggle_table(c, i);
            }
        }
    }

    fn toggle_hand(&mut self, c: &mut Ctx, i: usize) {
        if self.sel_hand == Some(i) {
            // second tap on the selected card plays it
            let now = self.time;
            if now - self.last_click.1 < 0.4 && self.last_click.0 == i {
                self.commit(c);
                return;
            }
            self.sel_hand = None;
            c.sfx(Sfx::CardDeselect);
        } else if self.coach_keeps_hand(i) {
            self.coach_refuse(c, Some(i));
            return;
        } else {
            self.sel_hand = Some(i);
            c.sfx(Sfx::CardSelect);
        }
        self.last_click = (i, self.time);
        c.ui.sound(UiSound::Tap);
        c.ui.sounds.retain(|s| *s != UiSound::Tap);
    }
}
