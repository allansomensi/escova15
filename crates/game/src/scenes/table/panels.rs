//! Announcements, quick chat, round summary, results, pause menu, the reconnecting screen
//! and the tutorial notes.

use escova_art::Icon;
use escova_core::rules::ScoreKind;
use macroquad::prelude::*;

use super::*;
use crate::assets::Art;
use crate::data::JOURNEY;
use crate::gfx::color::GOLD;
use crate::i18n::{trf, trn};
use crate::overlays::Overlay;
use crate::scenes::Go;
use crate::ui::hid;
use crate::ui::widgets::{self, Btn};

const PI: f32 = std::f32::consts::PI;

pub(super) fn score_label(k: ScoreKind) -> (&'static str, Icon) {
    match k {
        ScoreKind::Escovas => (tr("sc_escovas"), Icon::Broom),
        ScoreKind::Cards => (tr("sc_cards"), Icon::Cards),
        ScoreKind::Coins => (tr("sc_coins"), Icon::SuitCoins),
        ScoreKind::SetteBello => (tr("sc_settebello"), Icon::SetteBello),
        ScoreKind::Sevens => (tr("sc_sevens"), Icon::Sevens),
        ScoreKind::Primiera => (tr("sc_primiera"), Icon::Primiera),
    }
}

/// Dark translucent band across the table, fading out at both ends, with brass hairlines.
fn band(g: &mut Gfx, cx: f32, cy: f32, w: f32, h: f32, a: f32) {
    // pixel-aligned segments so the solid middle and the fading ends meet without seams
    let left = (cx - w * 0.5).round();
    let top = (cy - h * 0.5).round();
    let (w, h) = (w.round(), h.round());
    let fade = (w * 0.24).round();
    let dark = hexa(0x0b0806, 0.84 * a);
    let clear = hexa(0x0b0806, 0.0);
    g.rrect(left, top, fade, h, 0.0, Fill::h(clear, dark));
    g.rrect(left + fade, top, w - fade * 2.0, h, 0.0, dark);
    g.rrect(left + w - fade, top, fade, h, 0.0, Fill::h(dark, clear));
    let line = alpha(BRASS, 0.6 * a);
    let half = (w * 0.5).round();
    for y in [top, top + h - 1.0] {
        g.rrect(left, y, half, 1.0, 0.0, Fill::h(alpha(line, 0.0), line));
        g.rrect(left + half, y, w - half, 1.0, 0.0, Fill::h(line, alpha(line, 0.0)));
    }
}

/// A serif title whose digits are set in the sans face, centered on `cx` (Playfair's
/// old-style figures read as letters: "0" as "o", "15" as "1s"). Returns the width.
fn title_digits(g: &mut Gfx, s: &str, cx: f32, cy: f32, o: TextOpts) -> f32 {
    let num = o.style(Style::Black).size(o.size * 0.86).track(0.0);
    let mut runs: Vec<(String, bool)> = vec![];
    for ch in s.chars() {
        let digit = ch.is_ascii_digit();
        match runs.last_mut() {
            Some((run, d)) if *d == digit => run.push(ch),
            _ => runs.push((ch.to_string(), digit)),
        }
    }
    let widths: Vec<f32> = runs.iter().map(|(run, d)| g.measure_o(run, if *d { &num } else { &o })).collect();
    let total: f32 = widths.iter().sum();
    let mut x = cx - total * 0.5;
    for ((run, d), rw) in runs.iter().zip(widths) {
        g.text(run, x, cy, if *d { num } else { o }.left());
        x += rw;
    }
    total
}

/// Serif heading with an ornament under it (like `widgets::heading`), digits in sans.
fn heading_digits(g: &mut Gfx, cx: f32, cy: f32, title: &str, size: f32, max_w: f32) {
    let fs = g.fit(title, size, Style::Display, max_w);
    let tw = title_digits(g, title, cx, cy, TextOpts::title(fs));
    widgets::ornament(g, cx, cy + fs * 0.62, (tw + 80.0).min(max_w), alpha(BRASS, 0.8));
}

/// Paper speech-bubble tail: a small diamond half hidden under the paper. Call before
/// drawing the paper body, then [`tail_joint`] after it.
fn tail(g: &mut Gfx, x: f32, y: f32, s: f32, fill: Color, line: Color) {
    g.rrect_rot(x, y, s, s, 1.5, PI * 0.25, fill);
    g.stroke_rot(x, y, s, s, 1.5, PI * 0.25, 1.1, line);
}

/// Covers the paper's outline where the tail joins it (`below` = tail under the paper).
fn tail_joint(g: &mut Gfx, x: f32, y: f32, s: f32, below: bool, fill: Color) {
    let half = s * 0.6;
    g.rrect(x - half, if below { y - 2.2 } else { y - 0.4 }, half * 2.0, 2.6, 0.0, fill);
}

/// A line of the results ledger.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    Coins,
    Stake,
    Xp,
    Journey(usize),
    Cup,
    Arena,
    OnlineArena,
    Rating,
    Unlocked,
    Challenges,
    Records,
    /// The next piece of the shop and how far the coins are from it.
    Goal,
    /// The day's visitor's challenge, met or not.
    Visit,
    /// A secret master beaten for the first time.
    Hidden(crate::data::Hidden),
}

impl Table {
    // ───────────── announcements ─────────────

    pub(super) fn draw_banners(&mut self, c: &mut Ctx) {
        let (w, h) = (c.g.w, c.g.h);
        let banners = self.banners.clone();
        for b in banners {
            let p = b.t / b.dur;
            let fin = out_cubic(b.t / 0.35);
            let fout = 1.0 - smooth((b.t - (b.dur - 0.4)) / 0.4);
            let a = (fin * fout).max(0.0);
            match b.kind {
                BannerKind::Round(n) => {
                    let cx = w * 0.5;
                    let cy = h * 0.45;
                    band(&mut c.g, cx, cy, 760.0, 136.0, a);
                    c.g.push_alpha(a);
                    let dy = (1.0 - fin) * 10.0;
                    let label = trf("round_n", &[&n]);
                    // the letters settle in as it appears
                    let track = 0.03 + (1.0 - fin) * 0.08;
                    title_digits(&mut c.g, &label, cx, cy - 18.0 + dy, TextOpts::title(50.0).track(track));
                    widgets::ornament(&mut c.g, cx, cy + 20.0 + dy, 240.0, alpha(BRASS, 0.85));
                    let goal = crate::i18n::up(&trn("to_points", self.cfg.target as u64, &[&self.cfg.target]));
                    c.g.text(&goal, cx, cy + 44.0 + dy, TextOpts::caps(13.0, mix(TEXT, BRASS_HI, 0.35)).track(0.2));
                    c.g.pop();
                }
                BannerKind::Escova(team) | BannerKind::InitialEscova(team) => {
                    let mine = team == self.my_team();
                    let cx = w * 0.5;
                    let cy = h * 0.42;
                    band(&mut c.g, cx, cy, 1000.0, 210.0, a);
                    if mine {
                        c.g.glow(cx, cy, 560.0, hexa(0xffd890, 0.10 * a));
                    }
                    c.g.push_alpha(a);
                    let k = 0.965 + 0.035 * fin + p * 0.02;
                    c.g.push_scale(k, cx, cy);
                    let text = if matches!(b.kind, BannerKind::InitialEscova(_)) { tr("initial_escova") } else { tr("escova_shout") };
                    let col = if mine { GOLD } else { mix(TEXT, TEAM_THEM, 0.35) };
                    let o = TextOpts::title(92.0).color(col).track(0.06).shadow(hexa(0x000000, 0.55), 3.0);
                    let tw = c.g.measure_o(text, &o);
                    let o = if tw > 900.0 { o.size(92.0 * 900.0 / tw) } else { o };
                    c.g.text(text, cx, cy - 18.0, o);
                    widgets::ornament(&mut c.g, cx, cy + 40.0, 420.0, alpha(if mine { BRASS_HI } else { BRASS }, 0.85));
                    let who = if mine && self.n() == 2 { tr("you").to_string() } else { self.team_name(team) };
                    c.g.text(&who, cx, cy + 72.0, TextOpts::body(26.0, alpha(TEXT, 0.9)).style(Style::Italic).center());
                    c.g.pop();
                    c.g.pop();
                }
                BannerKind::BelloEscovado(team) => self.draw_bello(c, team, b.t, a),
                BannerKind::SetteBello => {
                    let cx = w * 0.5;
                    let cy = h * 0.27;
                    band(&mut c.g, cx, cy, 720.0, 96.0, a);
                    c.g.push_alpha(a);
                    c.g.push_offset(0.0, (1.0 - fin) * 8.0);
                    let label = tr("settebello_shout");
                    let o = TextOpts::title(46.0).color(GOLD).track(0.05);
                    let tw = c.g.measure_o(label, &o);
                    let isz = 50.0;
                    let x0 = cx - (tw + isz + 16.0) * 0.5;
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::SetteBello), x0 + isz * 0.5, cy, isz, GOLD);
                    c.g.text(label, x0 + isz + 16.0, cy, o.left());
                    c.g.pop();
                    c.g.pop();
                }
                BannerKind::Leftovers(player) => {
                    let s = if player == self.me { tr("leftovers_to_you").to_string() } else { trf("leftovers_to", &[&self.name_of(player)]) };
                    let cy = self.table_center(w).y - 150.0;
                    let tw = c.g.measure(&s, 20.0, Style::Italic) + 160.0;
                    band(&mut c.g, w * 0.5, cy, tw.max(440.0), 50.0, a);
                    c.g.push_alpha(a);
                    c.g.text(&s, w * 0.5, cy, TextOpts::body(20.0, TEXT).style(Style::Italic).center());
                    c.g.pop();
                }
                BannerKind::Sopro(player) => {
                    let s = if player == self.me { tr("sopro_by_you").to_string() } else { trf("sopro_by", &[&self.name_of(player)]) };
                    let cy = self.table_center(w).y - 150.0;
                    let tw = c.g.measure(&s, 20.0, Style::Italic) + 160.0;
                    band(&mut c.g, w * 0.5, cy, tw.max(440.0), 50.0, a);
                    c.g.push_alpha(a);
                    c.g.text(&s, w * 0.5, cy, TextOpts::body(20.0, BRASS_HI).style(Style::Italic).center());
                    c.g.pop();
                }
                BannerKind::YourTurn => {
                    let cy = 600.0 - fin * 6.0;
                    c.g.push_alpha(a);
                    c.g.text(tr("your_turn"), w * 0.5, cy, TextOpts::title(34.0).style(Style::Italic).color(BRASS_HI));
                    widgets::ornament(&mut c.g, w * 0.5, cy + 26.0, 200.0, alpha(BRASS, 0.8));
                    c.g.pop();
                }
            }
        }
    }

    /// The "belo escovado": an escova that took the settebello. The table dims, the card
    /// turns over in a burst of golden rays and the words come in one letter at a time with
    /// the fanfare's chord (0.76 s in, see `Sfx::BelloEscovado`). Quieter when it is the
    /// other side's.
    fn draw_bello(&mut self, c: &mut Ctx, team: usize, t: f32, a: f32) {
        use std::f32::consts::{PI, TAU};
        const HIT: f32 = 0.76;
        let (w, h) = (c.g.w, c.g.h);
        let mine = team == self.my_team();
        let calm = c.fx.reduce_motion;
        let low = c.g.quality == 0;
        let k = (h / 900.0).clamp(0.7, 1.0);
        let cx = w * 0.5;
        let cw = if mine { 200.0 } else { 160.0 } * k;
        let ch = cw / RATIO;
        let cy = h * 0.33;
        let hit = smooth((t - HIT) / 0.12);
        // the table dims
        c.g.rrect(0.0, 0.0, w, h, 0.0, hexa(0x070504, if mine { 0.58 } else { 0.4 } * a));
        // golden rays turning behind the card
        let rays_in = smooth((t - 0.12) / 0.5);
        if rays_in > 0.0 {
            let n = if low { 10 } else { 18 };
            let turn = if calm { 0.0 } else { t * 0.22 };
            let reach = (if mine { 620.0 } else { 440.0 }) * k * (0.55 + 0.45 * rays_in) * (1.0 + 0.08 * hit);
            let base = (if mine { 0.34 } else { 0.18 }) * a * rays_in;
            for i in 0..n {
                let ang = turn + i as f32 * TAU / n as f32;
                let long = if i % 2 == 0 { 1.0 } else { 0.72 };
                let half = PI / n as f32 * if i % 2 == 0 { 0.42 } else { 0.3 };
                let (r0, r1) = (ch * 0.22, reach * long);
                let pt = |r: f32, d: f32| (cx + (ang + d).cos() * r, cy + (ang + d).sin() * r);
                let inner = hexa(0xffe2a0, base);
                let outer = hexa(0xffc860, 0.0);
                c.g.quad([pt(r0, -half * 0.35), pt(r1, -half), pt(r1, half), pt(r0, half * 0.35)], [inner, outer, outer, inner]);
            }
            c.g.glow(cx, cy, ch * 1.9, hexa(0xffd890, (if mine { 0.22 } else { 0.12 }) * a * rays_in));
        }
        // the chord: a ring of light runs out from the card
        if (HIT..HIT + 0.7).contains(&t) {
            let p = (t - HIT) / 0.7;
            c.g.ring(cx, cy, ch * (0.5 + 1.6 * out_cubic(p)), 6.0 * (1.0 - p) + 1.0, hexa(0xfff0c8, 0.7 * (1.0 - p) * a));
        }
        // the card comes up turning over, punches on the chord and sways
        let rise = out_back((t / 0.62).min(1.0));
        let punch = if calm { 0.0 } else { (1.0 - smooth((t - HIT) / 0.35)) * hit * 0.12 };
        let sway = if calm { 0.0 } else { (t * 2.1).sin() * 0.035 * smooth((t - 0.6) / 0.4) };
        let rot = (1.0 - rise) * -0.45 + sway;
        let back = self.spr.iter().find(|s| s.card.is_some_and(|x| x.is_settebello())).map_or(0, |s| s.back);
        let face = smooth((t - 0.08) / 0.4);
        let pos = vec2(cx, cy + (1.0 - rise) * 120.0 * k);
        c.g.push_alpha(a);
        c.g.push_scale((0.35 + 0.65 * rise) * (1.0 + punch), pos.x, pos.y);
        Self::draw_card(c, Some(Card::new(7, Suit::Coins)), back, Pose { pos, rot, w: cw }, face, 0.6 + 0.4 * hit, 1.0, WHITE);
        // a gleam crosses the face after the chord
        let gp = (t - HIT - 0.1) / 0.55;
        if (0.0..1.0).contains(&gp) && !low {
            let gx = pos.x - cw * 0.7 + cw * 1.4 * gp;
            c.g.glow_rect(gx, pos.y, cw * 0.16, ch * 1.05, cw * 0.08, rot + 0.35, 10.0, hexa(0xfff6dc, 0.32 * (1.0 - (gp * 2.0 - 1.0).abs())));
        }
        c.g.pop();
        // the words, one letter at a time
        let ty = cy + ch * 0.5 + 66.0 * k;
        band(&mut c.g, cx, ty + 22.0 * k, 1180.0, 170.0 * k, a * smooth((t - HIT + 0.15) / 0.3));
        let text = tr("bello_shout");
        let col = if mine { GOLD } else { mix(TEXT, TEAM_THEM, 0.3) };
        let o = TextOpts::title(84.0 * k).color(col).track(0.05).shadow(hexa(0x000000, 0.6), 3.0);
        let full = c.g.measure_o(text, &o);
        let fit = (w - 80.0).min(1100.0);
        let o = if full > fit { o.size(84.0 * k * fit / full) } else { o };
        let full = full.min(fit);
        let x0 = cx - full * 0.5;
        if mine && !low {
            c.g.glow(cx, ty, full * 0.9, hexa(0xffd890, 0.12 * a * hit));
        }
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let sweep = if calm { -1.0 } else { ((t - 1.35) / 0.8).clamp(-0.2, 1.4) };
        for (n, &(i, ch_)) in chars.iter().enumerate() {
            if ch_ == ' ' {
                continue;
            }
            let at = HIT - 0.04 + n as f32 * 0.03;
            let pop = ((t - at) / 0.32).clamp(0.0, 1.0);
            if pop <= 0.0 {
                continue;
            }
            let end = i + ch_.len_utf8();
            let lx = x0 + c.g.measure_o(&text[..i], &o);
            let lw = c.g.measure_o(&text[i..end], &o);
            let mid = lx + lw * 0.5;
            let sc = if calm { 1.0 } else { 1.0 + (1.0 - out_back(pop)) * 0.9 };
            let lift = if calm { 0.0 } else { (1.0 - out_cubic(pop)) * -26.0 * k };
            // a bright band runs along the gold once all of it is in
            let shine = (1.0 - ((mid - x0) / full.max(1.0) - sweep).abs() * 6.0).max(0.0);
            let lc = if mine { mix(col, hex(0xfff6dc), shine * 0.85) } else { col };
            c.g.push_alpha(a * smooth(pop * 1.6));
            c.g.push_scale(sc, mid, ty);
            c.g.text(&text[i..end], lx, ty + lift, o.color(lc).left());
            c.g.pop();
            c.g.pop();
        }
        // who did it
        let sub = smooth((t - HIT - 0.5) / 0.4);
        if sub > 0.0 {
            c.g.push_alpha(a * sub);
            widgets::ornament(&mut c.g, cx, ty + 50.0 * k, 360.0, alpha(if mine { BRASS_HI } else { BRASS }, 0.85));
            let who = if mine && self.n() == 2 { tr("you").to_string() } else { self.team_name(team) };
            c.g.text(&who, cx, ty + 80.0 * k, TextOpts::body(24.0, alpha(TEXT, 0.9)).style(Style::Italic).center());
            c.g.pop();
        }
        c.g.pop();
    }

    // ───────────── quick chat ─────────────

    pub(super) fn draw_chats(&mut self, c: &mut Ctx) {
        for b in self.chats.clone() {
            if b.age >= 0.0 {
                self.draw_bubble(c, &b);
            }
        }
        if self.chat_open > 0.0 {
            if self.result.is_some() || self.mode == Mode::Tutorial {
                self.chat_open = 0.0;
            } else {
                self.draw_reactions(c);
            }
        }
    }

    /// A reaction: the emoji pops out over the seat's portrait on a dark medallion (it is
    /// never mistaken for the paper of a bubble), rises a little and fades.
    fn draw_reaction(&mut self, c: &mut Ctx, b: &super::Bubble, r: char) {
        let w = c.g.w;
        let p = self.avatar_pos(w, b.seat);
        let rad = self.avatar_size(b.seat) * 0.5;
        let t = b.age;
        let pop = if t < 0.4 { out_back(t / 0.4) } else { 1.0 };
        let fout = 1.0 - smooth((t - (b.life - 0.5)) / 0.5);
        let rise = smooth((t - (b.life - 0.7)) / 0.7) * 22.0;
        let bob = (t * 3.2).sin() * 2.0 * smooth(t / 0.5);
        let (cx, cy) = (p.x, p.y - rise + bob);
        let d = rad * 0.86 * pop.max(0.0);
        c.g.push_alpha(fout.clamp(0.0, 1.0));
        c.g.glow(cx, cy, d * 2.6, hexa(0xffd890, 0.16));
        c.g.circle(cx, cy + 3.0, d + 2.0, hexa(0x000000, 0.45));
        c.g.circle(cx, cy, d, Fill::v(hex(0x2c231c), hex(0x120d0a)));
        c.g.ring(cx, cy, d, 1.6, alpha(BRASS_HI, 0.85));
        c.g.text(&r.to_string(), cx, cy, TextOpts::body(rad * 1.12 * pop.max(0.0), WHITE).center().no_shadow());
        c.g.pop();
    }

    /// Ivory speech bubble next to a seat's portrait; long texts wrap on a few lines.
    fn draw_bubble(&mut self, c: &mut Ctx, b: &super::Bubble) {
        if let Some(r) = escova_core::protocol::reaction(&b.text) {
            return self.draw_reaction(c, b, r);
        }
        let (seat, t) = (b.seat, b.age);
        let w = c.g.w;
        let p = self.avatar_pos(w, seat);
        let rad = self.avatar_size(seat) * 0.5;
        let fs = 19.0;
        let max_w = 320.0;
        let lines = c.g.wrap(&b.text, fs, Style::Bold, max_w);
        let lh = 25.0;
        let tw = lines.iter().map(|l| c.g.measure(l, fs, Style::Bold)).fold(0.0f32, f32::max);
        let bw = tw + 36.0;
        let bh = 42.0 + (lines.len().max(1) - 1) as f32 * lh;
        // (left, top, tail under the bubble, tail x)
        let (x, y, below) = match self.rel(seat) {
            // mine sits over the name plaque, clear of the chat button
            0 => (p.x + rad + 6.0, p.y - 30.0 - bh, true),
            3 => (p.x + rad * 0.5, p.y - rad - 10.0 - bh, true),
            1 => (p.x - rad * 0.5 - bw, p.y + rad + 22.0, false),
            _ => (p.x + rad * 0.5, p.y + rad + 22.0, false),
        };
        let tx = if self.rel(seat) == 1 { x + bw - 24.0 } else { x + 24.0 };
        let fin = out_cubic(t / 0.3);
        let fout = 1.0 - smooth((t - (b.life - 0.4)) / 0.4);
        // slides away from the portrait as it appears
        let dy = (1.0 - fin) * if below { 8.0 } else { -8.0 };
        c.g.push_alpha((fin * fout).max(0.0));
        c.g.push_offset(0.0, dy);
        c.g.soft_rect(x, y + 4.0, bw, bh, 8.0, 10.0, hexa(0x000000, 0.4));
        let ty = if below { y + bh } else { y };
        let fill = if below { PAPER_BOTTOM } else { PAPER_TOP };
        tail(&mut c.g, tx, ty, 13.0, fill, PAPER_LINE);
        c.g.rrect(x, y, bw, bh, 8.0, Fill::v(PAPER_TOP, PAPER_BOTTOM));
        c.g.stroke(x, y, bw, bh, 8.0, 1.0, PAPER_LINE);
        tail_joint(&mut c.g, tx, ty, 13.0, below, fill);
        for (k, l) in lines.iter().enumerate() {
            c.g.text(l, x + bw * 0.5, y + 21.0 + k as f32 * lh, TextOpts::body(fs, TEXT_DARK).center());
        }
        c.g.pop();
        c.g.pop();
    }

    // ───────────── round summary ─────────────

    pub(super) fn draw_summary(&mut self, c: &mut Ctx) {
        let Some(sum) = &self.summary else { return };
        let t = sum.t;
        let lines = sum.lines.clone();
        let prim = sum.primiera.clone();
        // the primiera's cards, under its line, side by side and large enough to read
        // (matches paused by older versions have none)
        let sides = self.side_order().len() as f32;
        let pw = 680.0;
        let seg = (pw - 56.0) / sides;
        let (pcw, pgap) = (((seg - 44.0 - 3.0 * 8.0) / 4.0).min(54.0), 8.0);
        let pch = pcw / RATIO;
        // a phone's short screen shows the panel zoomed out to fit: tighter rows and a
        // shorter foot leave it larger, and the small print grows to stay readable
        let short = self.compact();
        let small = if short { 3.0 } else { 0.0 };
        let note_fs = 14.0 + small * 0.67;
        let note_step = note_fs * 1.36;
        let note_lines = c.g.wrap(tr("primiera_note"), note_fs, Style::Regular, pw - 90.0);
        let prim_h = if prim.iter().any(|p| !p.is_empty()) { 14.0 + pch + 28.0 + note_lines.len().min(3) as f32 * note_step + 10.0 } else { 0.0 };
        let before = sum.before;
        let after = sum.after;
        let last = sum.last_round;
        let mt = self.my_team();
        let (w, h) = (c.g.w, c.g.h);
        c.ui.push_layer();
        widgets::dim(&mut c.g, out_cubic(t / 0.25));
        let row_h = if short { 44.0 } else { 50.0 };
        let foot = if short { 190.0 } else { 206.0 };
        let ph = 122.0 + lines.len() as f32 * row_h + prim_h + foot;
        let r = Rect::new(w * 0.5 - pw * 0.5, (h - ph) * 0.5 + 16.0, pw, ph);
        let cx = r.x + r.w * 0.5;
        widgets::zoom_for(c, pw, ph + 32.0);
        // how wide the panel shows, zoomed (a phone's tutorial note goes beside it)
        let shown_w = pw * c.ui.next_zoom;
        widgets::modal_begin(c, t);
        widgets::panel(&mut c.g, r);
        heading_digits(&mut c.g, cx, r.y + 44.0, &trf("round_n", &[&self.round]), 34.0, pw - 120.0);
        // column headers: the local side first, then every other side (two, or three
        // players each on their own)
        let order = self.side_order();
        let col_gap = if order.len() > 2 { 118.0 } else { 140.0 };
        let cols: Vec<(f32, usize)> = order.iter().enumerate().map(|(k, &side)| (r.x + r.w - 96.0 - (order.len() - 1 - k) as f32 * col_gap, side)).collect();
        let col_me = cols[0].0;
        let hy = r.y + 100.0;
        for &(col, team) in &cols {
            let name = self.team_name(team);
            let fs = c.g.fit(&name, 15.0 + small, Style::Bold, col_gap - 24.0);
            let tw = c.g.measure(&name, fs, Style::Bold);
            c.g.circle(col - tw * 0.5 - 10.0, hy, 3.5, team_color(team == mt));
            c.g.text(&name, col, hy, TextOpts::body(fs, TEXT_DIM).center());
        }
        let top = r.y + 122.0;
        let row_dt = 0.3;
        for (i, l) in lines.iter().enumerate() {
            let appear = t - 0.35 - i as f32 * row_dt;
            if appear < 0.0 {
                continue;
            }
            if appear < c.g.dt + 0.0001 {
                c.sfx(Sfx::ScoreTick);
                if l.points[mt] > 0 {
                    c.sfx(Sfx::PointWon);
                }
            }
            let k = out_cubic(appear / 0.3);
            let y = top + i as f32 * row_h + row_h * 0.5;
            let rr = Rect::new(r.x + 28.0, y - (row_h - 8.0) * 0.5, r.w - 56.0, row_h - 8.0);
            c.g.push_alpha(k);
            c.g.push_offset((1.0 - k) * -14.0, 0.0);
            widgets::well(&mut c.g, rr, 8.0);
            let (label, icon) = score_label(l.kind);
            c.art.draw_fit(&mut c.g, Art::Icon(icon), rr.x + 26.0, y, 26.0, BRASS);
            let fs = c.g.fit(label, 19.0, Style::Bold, col_me - 60.0 - (rr.x + 52.0));
            c.g.text(label, rr.x + 52.0, y, TextOpts::body(fs, TEXT));
            for &(col, team) in &cols {
                let v = l.values[team];
                let won = l.points[team] > 0;
                if won {
                    c.g.rrect(col - 46.0, y - 15.0, 92.0, 30.0, 6.0, alpha(BRASS, 0.14));
                    c.g.stroke(col - 46.0, y - 15.0, 92.0, 30.0, 6.0, 1.0, alpha(BRASS, 0.7));
                }
                let tc = if won { TEXT } else { TEXT_FAINT };
                let vx = if won { col - 14.0 } else { col };
                if l.kind == ScoreKind::SetteBello {
                    if v > 0 {
                        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), vx, y, 20.0, tc);
                    } else {
                        c.g.text("–", vx, y, TextOpts::label(20.0).color(tc).no_shadow());
                    }
                } else if v < 0 {
                    // no primiera: the side lacks a suit
                    c.g.text("–", vx, y, TextOpts::label(20.0).color(tc).no_shadow());
                } else {
                    c.g.text(&v.to_string(), vx, y, TextOpts::label(20.0).color(tc).no_shadow());
                }
                if won {
                    c.g.text(&format!("+{}", l.points[team]), col + 24.0, y, TextOpts::body(15.0 + small * 0.67, BRASS_HI).style(Style::Black).center());
                }
            }
            c.g.pop();
            c.g.pop();
        }
        // each side's primiera: its best card of every suit and what it is worth
        let prim_t = t - 0.35 - lines.len() as f32 * row_dt;
        if prim_h > 0.0 && prim_t > 0.0 {
            let k = out_cubic(prim_t / 0.3);
            let y0 = top + lines.len() as f32 * row_h;
            c.g.push_alpha(k);
            for (si, &(_, team)) in cols.iter().enumerate() {
                let sx = r.x + 28.0 + si as f32 * seg;
                let group = 4.0 * pcw + 3.0 * pgap;
                let x0 = sx + seg * 0.5 - group * 0.5 + pcw * 0.5;
                let y = y0 + 12.0 + pch * 0.5 + (1.0 - k) * 6.0;
                // whose cards: the side's color beside them
                c.g.circle(x0 - pcw * 0.5 - 14.0, y, 4.0, team_color(team == mt));
                let complete = prim[team].len() == 4;
                for (j, suit) in escova_core::card::Suit::ALL.into_iter().enumerate() {
                    let x = x0 + j as f32 * (pcw + pgap);
                    match prim[team].iter().find(|cd| cd.suit == suit) {
                        Some(cd) => {
                            let tint = if complete { WHITE } else { alpha(WHITE, 0.55) };
                            c.g.soft_rect(x - pcw * 0.5, y - pch * 0.5 + 3.0, pcw, pch, 4.0, 6.0, hexa(0x000000, 0.4));
                            match c.cards.faces[cd.id() as usize].clone() {
                                Some(tex) => c.g.card_quad(&tex, x, y, pcw, pch, 0.0, 1.0, tint),
                                None => c.g.rrect(x - pcw * 0.5, y - pch * 0.5, pcw, pch, 4.0, alpha(TEXT, 0.8)),
                            }
                            c.g.text(&cd.primiera_value().to_string(), x, y + pch * 0.5 + 14.0, TextOpts::body(15.0 + small * 0.67, if complete { TEXT_DIM } else { TEXT_FAINT }).style(Style::Bold).center());
                        }
                        None => {
                            // a missing suit: no primiera for this side
                            c.g.stroke(x - pcw * 0.5, y - pch * 0.5, pcw, pch, 4.0, 1.2, alpha(BAD, 0.7));
                            c.g.text("–", x, y, TextOpts::body(18.0, alpha(BAD, 0.9)).center());
                        }
                    }
                }
            }
            let ny = y0 + 12.0 + pch + 28.0 + 12.0;
            for (j, l) in note_lines.iter().take(3).enumerate() {
                c.g.text(l, cx, ny + j as f32 * note_step, TextOpts::body(note_fs, TEXT_DIM).style(Style::Regular).center());
            }
            c.g.pop();
        }
        // totals
        let all_t = 0.35 + lines.len() as f32 * row_dt + if prim_h > 0.0 { 0.3 } else { 0.0 };
        let ty = r.y + r.h - if short { 150.0 } else { 164.0 };
        if t > all_t {
            let k = out_cubic((t - all_t) / 0.35);
            c.g.push_alpha(k);
            // the totals count up, side by side with a dash between them
            let step = 144.0;
            let x0 = cx - (order.len() - 1) as f32 * step * 0.5;
            for (k, &side) in order.iter().enumerate() {
                let x = x0 + k as f32 * step;
                let v = c.ui.counter(hid(&("sum-total", k)), after[side] as f32).round() as u32;
                c.g.text(&v.to_string(), x, ty, TextOpts::label(48.0));
                c.g.circle(x, ty + 34.0, 3.0, team_color(side == mt));
                // what this round added, beside the total
                let gained = after[side].saturating_sub(before[side]);
                if gained > 0 {
                    let gx = x + c.g.measure(&v.to_string(), 48.0, Style::Bold) * 0.5 + 22.0;
                    c.g.text(&format!("+{gained}"), gx, ty - 10.0, TextOpts::body(17.0, BRASS_HI).style(Style::Black).center());
                }
                if k > 0 {
                    c.g.text("–", x - step * 0.5, ty, TextOpts::label(30.0).color(TEXT_DIM));
                }
            }
            // the target, and how far the player still is from it
            let mut goal = trn("to_points", self.cfg.target as u64, &[&self.cfg.target]);
            let left = self.cfg.target.saturating_sub(after[mt]);
            if !last && left > 0 {
                goal = format!("{goal}  ·  {}", trf("to_go_you", &[&left]));
            }
            let fs = c.g.fit(&goal, 16.0 + small * 0.67, Style::Regular, pw - 60.0);
            c.g.text(&goal, cx, ty + if short { 50.0 } else { 56.0 }, TextOpts::body(fs, TEXT_DIM).center());
            c.g.pop();
        } else {
            for (k, &side) in order.iter().enumerate() {
                c.ui.reset(hid(&("sum-total", k)));
                c.ui.counter(hid(&("sum-total", k)), before[side] as f32);
            }
        }
        // continue
        let label = if last { tr("see_results") } else { tr("next_round") };
        let br = if short { Rect::new(cx - 130.0, r.y + r.h - 76.0, 260.0, 54.0) } else { Rect::new(cx - 130.0, r.y + r.h - 84.0, 260.0, 58.0) };
        // the computer playing for the player (QA) moves on by itself too
        // online the next round starts by itself after a while (the others are waiting);
        // against the computer it waits for the player
        let auto = (!last && self.is_online() && t > 14.0) || (crate::debug::autoplay() && t > all_t + 1.0);
        let clicked = widgets::button(c, "sum-next", br, Btn::new(label).brass().size(22.0).enabled(t > all_t * 0.5).pulse(t > all_t + 1.0));
        widgets::modal_end(c);
        if self.mode == Mode::Tutorial && t > all_t {
            if self.compact() {
                // the panel takes the short screen's height: the note goes on its right
                let bw = ((w - shown_w) * 0.5 - 28.0).clamp(240.0, 380.0);
                self.draw_tip_w(c, tr("tut_scoring"), vec2(w - 14.0 - bw * 0.5, 150.0), None, bw);
            } else {
                self.draw_tip(c, tr("tut_scoring"), vec2(w * 0.5, 16.0), None);
            }
        }
        c.ui.pop_layer();
        if (clicked || auto || (c.ui.key(KeyCode::Enter) && t > all_t)) && self.summary.is_some() {
            let s = self.summary.take().unwrap();
            if !s.last_round && !s.ready_sent {
                self.driver.ready(c);
            }
            for k in 0..order.len() {
                c.ui.reset(hid(&("sum-total", k)));
            }
            if s.last_round && let Some((winner, scores)) = self.game_over {
                let won = winner == mt;
                let sc = self.duel(&scores);
                self.finish(c, won, sc, false);
            }
        }
    }

    // ───────────── results ─────────────

    pub(super) fn draw_result(&mut self, c: &mut Ctx) {
        // an online result can arrive after the screen opened: update the rating
        if let (Some(r), Some(sr)) = (&mut self.result, &self.server_result)
            && r.rating_delta == 0
            && sr.trophy_delta != 0
        {
            r.rating_delta = sr.trophy_delta;
            r.rating = sr.trophies;
            c.save.online.trophies = sr.trophies;
            c.mark();
            // the rating line is already on screen: it changes with its sound
            if r.t > 1.0 {
                c.sfx(if sr.trophy_delta > 0 { Sfx::TrophyUp } else { Sfx::TrophyDown });
            }
        }
        let rating_pending = self.mode.account() && self.server_result.is_none() && self.result.as_ref().is_some_and(|r| r.rating_delta == 0);
        let Some(res) = &self.result else { return };
        let t = res.t;
        let won = res.won;
        let scores = res.scores;
        let forfeit = res.forfeit;
        let rw = res.rewards.clone();
        let delta = res.rating_delta;
        let rating = res.rating;
        let (w, h) = (c.g.w, c.g.h);

        // the ledger
        let mut lines = vec![];
        if rw.coins - rw.stake_won > 0 {
            lines.push(Line::Coins);
        }
        if rw.stake > 0 {
            lines.push(Line::Stake);
        }
        if rw.xp > 0 || !rw.levels.is_empty() {
            lines.push(Line::Xp);
        }
        if let Mode::Journey(i) = self.mode {
            lines.push(Line::Journey(i.min(JOURNEY.len() - 1)));
        }
        if rw.visit.is_some() {
            lines.push(Line::Visit);
        }
        if let Some(h) = rw.hidden_first {
            lines.push(Line::Hidden(h));
        }
        if rw.cup.is_some() {
            lines.push(Line::Cup);
        }
        if rw.arena.is_some() {
            lines.push(Line::Arena);
        }
        let online_arena = self.server_result.as_ref().and_then(|r| r.arena);
        if self.mode == Mode::ArenaOnline && online_arena.is_some() {
            lines.push(Line::OnlineArena);
        }
        if self.mode == Mode::Ranked || (matches!(self.mode, Mode::Duo | Mode::Trio) && delta != 0) {
            lines.push(Line::Rating);
        }
        // (a secret master's prize has a line of its own)
        let prize = rw.hidden_first.map(|h| h.prize());
        if rw.unlocked.iter().any(|&it| Some(it) != prize) || rw.venue_unlocked.is_some() {
            lines.push(Line::Unlocked);
        }
        if !rw.quests_done.is_empty() {
            lines.push(Line::Challenges);
        }
        if !rw.records.is_empty() {
            lines.push(Line::Records);
        }
        // what the coins are for: the next piece in reach (not after the tutorial, whose
        // ledger stays short)
        if self.mode != Mode::Tutorial && c.save.next_goal(c.now).is_some() {
            lines.push(Line::Goal);
        }
        let bonus = rw.streak_coins > 0 || rw.first_win_coins > 0;
        let line_h = |l: &Line| match l {
            Line::Coins if bonus => 74.0,
            Line::Goal | Line::Visit => 70.0,
            Line::Hidden(_) => 74.0,
            Line::Journey(_) => 3.0 * 34.0 + 14.0 + if rw.first_clear { 28.0 } else { 0.0 },
            Line::Xp => {
                if rw.levels.is_empty() {
                    66.0
                } else {
                    96.0
                }
            }
            _ => 52.0,
        };
        let line_dt = |l: &Line| match l {
            Line::Journey(_) => 1.4,
            Line::Hidden(_) => 1.2,
            Line::Xp => 0.9,
            _ => 0.5,
        };
        let body: f32 = lines.iter().map(line_h).sum();
        let parting = self.parting;
        let say_h = if parting.is_some() { 78.0 } else { 0.0 };
        // online: room for the rematch status over the buttons
        let can_rematch = matches!(self.mode, Mode::Ranked | Mode::Duo | Mode::Trio) && !forfeit;
        let rm_h = if can_rematch { 34.0 } else { 0.0 };
        let pw = 620.0;
        let ph = 232.0 + say_h + body + rm_h + 104.0;
        // in the middle of the screen, where the dialog's zoom keeps it: a ledger taller than
        // a phone's screen is drawn smaller around that middle, and a panel set anywhere else
        // would be pushed off the bottom, its buttons with it
        let r = Rect::new(w * 0.5 - pw * 0.5, (h - ph) * 0.5, pw, ph);
        let cx = r.x + r.w * 0.5;

        c.ui.push_layer();
        widgets::dim(&mut c.g, out_cubic(t / 0.4));
        widgets::zoom_for(c, pw, ph + 24.0);
        // (on any screen: never taller than it)
        c.ui.next_zoom = c.ui.next_zoom.min((h - 16.0) / (ph + 24.0));
        widgets::modal_begin(c, t);
        widgets::panel(&mut c.g, r);
        // title
        let ta = out_cubic((t - 0.1) / 0.5);
        c.g.push_alpha(ta);
        let title = if won { tr("victory") } else { tr("defeat") };
        let fs = c.g.fit(title, 52.0, Style::Display, pw - 120.0);
        c.g.text(title, cx, r.y + 60.0 + (1.0 - ta) * 8.0, TextOpts::title(fs).color(if won { BRASS_HI } else { TEXT }));
        widgets::ornament(&mut c.g, cx, r.y + 98.0, 320.0 * (0.6 + 0.4 * ta), alpha(BRASS, 0.8));
        c.g.pop();
        // final score
        let sy = r.y + 150.0;
        if t > 0.35 {
            let a = out_cubic((t - 0.35) / 0.35);
            c.g.push_alpha(a);
            let me_name = self.team_members(self.my_team());
            let them = self.team_members(self.rival());
            let f1 = c.g.fit(&me_name, 17.0, Style::Bold, 170.0);
            let f2 = c.g.fit(&them, 17.0, Style::Bold, 170.0);
            c.g.text(&me_name, cx - 100.0, sy, TextOpts::body(f1, TEXT_DIM).right());
            c.g.text(&them, cx + 100.0, sy, TextOpts::body(f2, TEXT_DIM).left());
            c.g.text(&scores[0].to_string(), cx - 50.0, sy, TextOpts::label(42.0));
            c.g.text("–", cx, sy, TextOpts::label(28.0).color(TEXT_DIM));
            c.g.text(&scores[1].to_string(), cx + 50.0, sy, TextOpts::label(42.0));
            c.g.circle(cx - 50.0, sy + 32.0, 3.0, TEAM_US);
            c.g.circle(cx + 50.0, sy + 32.0, 3.0, TEAM_THEM);
            if forfeit {
                c.g.text(tr("by_forfeit"), cx, sy + 54.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Italic).center());
            }
            c.g.pop();
        }
        widgets::separator(&mut c.g, r.x + 40.0, r.y + 214.0, r.w - 80.0);
        // the Journey character's parting words
        let mut y = r.y + 228.0;
        let mut at = 0.9;
        if let Some((seat, line)) = parting {
            let k = out_cubic((t - 0.6) / 0.4);
            if k > 0.0 {
                c.g.push_alpha(k);
                let look = self.seats.get(seat).map(|s| s.look.clone()).unwrap_or_default();
                let (px, py) = (r.x + 78.0, y + 32.0);
                widgets::avatar(c, px, py, 52.0, &look, false);
                let tx = px + 44.0;
                let o = TextOpts::body(17.0, TEXT).style(Style::Italic).left();
                let text = format!("“{line}”");
                let wrapped = c.g.wrap(&text, 17.0, Style::Italic, r.x + r.w - 48.0 - tx);
                let lh = 22.0;
                let top = py - (wrapped.len() as f32 - 1.0) * lh * 0.5;
                for (i, l) in wrapped.iter().take(3).enumerate() {
                    c.g.text(l, tx, top + i as f32 * lh, o);
                }
                c.g.pop();
            }
            y += say_h;
            at += 0.3;
        }
        // reward lines, one after the other
        for l in &lines {
            let lh = line_h(l);
            let appear = t - at;
            let row = Rect::new(r.x + 40.0, y, r.w - 80.0, lh);
            if appear >= 0.0 {
                let k = out_cubic(appear / 0.35);
                c.g.push_alpha(k);
                c.g.push_offset(0.0, (1.0 - k) * 8.0);
                Self::result_line(c, *l, row, appear, &rw, delta, rating, online_arena, rating_pending);
                c.g.pop();
                c.g.pop();
            } else {
                Self::result_line_reset(c, *l, delta, rating);
            }
            y += lh;
            at += line_dt(l);
        }
        // buttons
        let ready = t > at + 0.1;
        let by = r.y + r.h - 82.0;
        let mut go_home = false;
        let mut again = false;
        let mut next = false;
        let mut rematch = false;
        let mut tour_go = None;
        if ready {
            let a = out_cubic((t - at - 0.1) / 0.3);
            c.g.push_alpha(a);
            let offer = self.rematch.clone().filter(|r| r.open());
            if let Some((text, col, keen)) = self.rematch_status() {
                let k = if keen { 0.75 + 0.25 * (c.g.t * 4.0).sin() } else { 1.0 };
                c.g.push_alpha(k);
                let fs = c.g.fit(&text, 18.0, Style::Bold, pw - 80.0);
                c.g.text(&text, cx, by - 22.0, TextOpts::body(fs, col).center());
                c.g.pop();
            }
            // the tournament goes on
            let tour_next = match self.mode {
                Mode::Cup(_) if let Some(cup) = c.save.tour.cup.as_ref().filter(|x| x.playing()) => Some((crate::tour::round_name(cup.stage()), Go::Cup)),
                Mode::Arena(_) if c.save.tour.arena.as_ref().is_some_and(|a| a.opponent().is_some()) => Some((tr("arena_next"), Go::Arena)),
                Mode::ArenaOnline if {
                    let now = c.online.arena_now();
                    now < escova_core::protocol::arena_event(now).1
                } =>
                {
                    Some((tr("arena_next"), Go::Search(escova_core::protocol::QueueMode::Arena)))
                }
                _ => None,
            };
            let has_next = matches!(self.mode, Mode::Journey(i) if won && i + 1 < JOURNEY.len());
            // a secret master stays only while their moment lasts
            let has_again = match self.mode {
                Mode::Practice(_) | Mode::Journey(_) | Mode::Team(_) | Mode::Visitor(_) => true,
                Mode::Hidden(h) => h.present(&c.save.journey, &crate::clock::now()),
                _ => false,
            };
            let ok = tr("continue");
            if let Some(o) = offer {
                if widgets::button(c, "res-ok", Rect::new(cx - 250.0, by, 236.0, 58.0), Btn::new(ok).brass().size(22.0)) {
                    go_home = true;
                }
                let waiting = o.mine || o.all_in(self.n());
                let keen = o.accepted.iter().any(|&s| s != self.me && !self.seats.get(s).is_some_and(|x| x.bot));
                let label = if waiting { tr("rematch_wait_btn") } else { tr("rematch") };
                let b = Btn::new(label).felt().icon(Icon::Refresh).size(22.0).enabled(!waiting).pulse(keen && !waiting);
                if widgets::button(c, "res-rematch", Rect::new(cx + 14.0, by, 236.0, 58.0), b) {
                    rematch = true;
                }
            } else if let Some((label, to)) = tour_next {
                if widgets::button(c, "res-ok", Rect::new(cx - 250.0, by, 236.0, 58.0), Btn::new(ok).size(22.0)) {
                    go_home = true;
                }
                if widgets::button(c, "res-again", Rect::new(cx + 14.0, by, 236.0, 58.0), Btn::new(label).felt().icon(Icon::ArrowRight).size(22.0).pulse(t > at + 1.5)) {
                    tour_go = Some(to);
                }
            } else if has_next || has_again {
                // one loud button: playing on; going back to the menu is the quiet one
                if widgets::button(c, "res-ok", Rect::new(cx - 250.0, by, 236.0, 58.0), Btn::new(ok).size(22.0)) {
                    go_home = true;
                }
                let l2 = if has_next { tr("next_stage") } else { tr("play_again") };
                let icon = if has_next { Icon::ArrowRight } else { Icon::Refresh };
                if widgets::button(c, "res-again", Rect::new(cx + 14.0, by, 236.0, 58.0), Btn::new(l2).felt().icon(icon).size(22.0).pulse(t > at + 1.5)) {
                    if has_next {
                        next = true;
                    } else {
                        again = true;
                    }
                }
            } else if widgets::button(c, "res-ok", Rect::new(cx - 130.0, by, 260.0, 58.0), Btn::new(ok).brass().size(22.0).pulse(t > at + 2.0)) {
                go_home = true;
            }
            c.g.pop();
            if c.ui.key(KeyCode::Enter) || c.ui.key(KeyCode::Escape) {
                go_home = true;
            }
        }
        widgets::modal_end(c);
        c.ui.pop_layer();
        if rematch && let Some(r) = &mut self.rematch {
            r.mine = true;
            self.driver.rematch(c, true);
        }
        if go_home {
            // leaving calls the rematch off for the others at once
            if self.rematch.as_ref().is_some_and(|r| r.open()) {
                self.driver.rematch(c, false);
            }
            c.go(Go::Home);
        } else if let Some(to) = tour_go {
            c.go(to);
        } else if again {
            c.go(Go::Again(self.mode, self.cfg));
        } else if next && let Mode::Journey(i) = self.mode {
            c.go(Go::Journey(i + 1));
        }
    }

    /// Keeps the counters of a result line at their starting value until it appears.
    fn result_line_reset(c: &mut Ctx, l: Line, delta: i32, rating: i32) {
        match l {
            Line::Coins => {
                c.ui.reset(hid("res-coins"));
                c.ui.counter(hid("res-coins"), 0.0);
            }
            Line::Rating => {
                c.ui.reset(hid("res-rating"));
                c.ui.counter(hid("res-rating"), (rating - delta) as f32);
            }
            Line::Xp => {
                c.ui.reset(hid("res-xp"));
                c.ui.reset(hid("res-xp-after"));
            }
            _ => {}
        }
    }

    /// Draws one line of the results ledger. `appear` = seconds since it appeared.
    #[allow(clippy::too_many_arguments)]
    fn result_line(c: &mut Ctx, l: Line, r: Rect, appear: f32, rw: &MatchRewards, delta: i32, rating: i32, online_arena: Option<escova_core::protocol::ArenaGain>, rating_pending: bool) {
        let first = appear < c.g.dt + 0.0001;
        // the ledger's small caps labels, a little larger on a phone (its panel is zoomed out)
        let cap = if c.g.compact() { 14.5 } else { 13.0 };
        let cy = r.y + 26.0;
        let lx = r.x + 40.0;
        let right = r.x + r.w;
        let label = |c: &mut Ctx, s: &str, y: f32| {
            c.g.text(&crate::i18n::up(s), lx, y, TextOpts::caps(cap, TEXT_DIM).left().track(0.14));
        };
        match l {
            Line::Coins => {
                if first {
                    c.sfx(Sfx::Coin);
                }
                c.art.draw_fit(&mut c.g, Art::Coin, r.x + 14.0, cy, 26.0, WHITE);
                label(c, tr("res_coins"), cy);
                let shown = c.ui.counter(hid("res-coins"), (rw.coins - rw.stake_won) as f32).round() as i64;
                c.g.text(&format!("+{}", widgets::fmt_num(shown)), right, cy, TextOpts::label(22.0).right().color(BRASS_HI));
                // what the run of wins and the day's first win added
                let mut parts = vec![];
                if rw.streak_coins > 0 {
                    parts.push(format!("{} +{}", trf("res_streak", &[&c.save.stats.streak]), widgets::fmt_num(rw.streak_coins)));
                }
                if rw.first_win_coins > 0 {
                    parts.push(format!("{} +{}", tr("res_first_win"), widgets::fmt_num(rw.first_win_coins)));
                }
                if !parts.is_empty() {
                    let ka = out_cubic((appear - 0.3) / 0.35);
                    if ka > 0.0 {
                        let line = parts.join("  ·  ");
                        let fs = c.g.fit(&line, 16.0, Style::Bold, right - lx);
                        c.g.push_alpha(ka);
                        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Flame), lx + 8.0, cy + 30.0, 18.0, BRASS);
                        c.g.text(&line, lx + 24.0, cy + 30.0, TextOpts::body(fs, BRASS).style(Style::Bold).left());
                        c.g.pop();
                    }
                }
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Stake => {
                let won = rw.stake_won > 0;
                if first {
                    c.sfx(if won { Sfx::Coin } else { Sfx::TrophyDown });
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::SuitCoins), r.x + 14.0, cy, 26.0, if won { BRASS_HI } else { TEXT_DIM });
                label(c, tr(if won { "res_stake_won" } else { "res_stake_lost" }), cy);
                let (text, col) = if won { (format!("+{}", widgets::fmt_num(rw.stake_won)), BRASS_HI) } else { (format!("−{}", widgets::fmt_num(rw.stake)), hex(0xe0806a)) };
                c.g.text(&text, right, cy, TextOpts::label(22.0).right().color(col));
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Xp => {
                if first {
                    c.sfx(Sfx::XpGain);
                }
                let leveled = !rw.levels.is_empty();
                let reached = leveled && appear > 0.75;
                let lvl = if reached { c.save.level } else { rw.level_before.max(1) };
                widgets::level_badge(c, r.x + 14.0, cy, 30.0, lvl);
                label(c, tr("res_xp"), cy);
                c.g.text(&trf("res_xp_gain", &[&rw.xp]), right, cy, TextOpts::label(20.0).right().color(BRASS_HI));
                let (xp, need) = c.save.xp_progress();
                let from = rw.xp_before.0 as f32 / rw.xp_before.1.max(1) as f32;
                let to = if leveled && !reached { 1.0 } else { xp as f32 / need.max(1) as f32 };
                let id = if reached { hid("res-xp-after") } else { hid("res-xp") };
                let init = if reached { 0.0 } else { from };
                let p = c.ui.smooth_from(id, init, to, 4.0);
                widgets::bar_brass(&mut c.g, Rect::new(lx, cy + 18.0, right - lx, 9.0), p);
                if leveled {
                    let ly = cy + 50.0;
                    let ka = out_cubic((appear - 0.75) / 0.4);
                    if reached && appear - c.g.dt < 0.75 {
                        c.sfx(Sfx::LevelUp);
                        c.fx.motes(r.x + 14.0, cy, 120.0, 12, alpha(BRASS_HI, 0.55));
                    }
                    if ka > 0.0 {
                        c.g.push_alpha(ka);
                        let last = *rw.levels.last().unwrap_or(&c.save.level);
                        c.g.text(&trf("level_n", &[&last]), lx, ly, TextOpts::body(19.0, BRASS_HI).style(Style::Black).left());
                        if rw.level_coins > 0 {
                            let s = format!("+{}", widgets::fmt_num(rw.level_coins));
                            let sw = c.g.measure(&s, 18.0, Style::Black);
                            c.g.text(&s, right, ly, TextOpts::label(18.0).right().color(TEXT));
                            c.art.draw_fit(&mut c.g, Art::Coin, right - sw - 16.0, ly, 22.0, WHITE);
                        }
                        c.g.pop();
                    }
                }
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Journey(i) => {
                let st = &JOURNEY[i];
                let goals = [tr("goal_win").to_string(), trf("goal_escovas", &[&st.escovas]), trf("goal_margin", &[&st.margin])];
                for (k, goal) in goals.iter().enumerate() {
                    let at = k as f32 * 0.35;
                    let gy = r.y + 20.0 + k as f32 * 34.0;
                    let got = rw.objectives[k];
                    let ka = out_cubic((appear - at) / 0.3);
                    if ka <= 0.0 {
                        continue;
                    }
                    if got && appear - c.g.dt < at {
                        c.sfx(Sfx::Star);
                        c.fx.motes(r.x + 14.0, gy, 60.0, 8, alpha(BRASS_HI, 0.5));
                    }
                    c.g.push_alpha(ka);
                    widgets::star(c, r.x + 14.0, gy, 24.0 + (1.0 - ka) * 4.0, got);
                    let fs = c.g.fit(goal, 18.0, Style::Bold, r.w - 50.0);
                    c.g.text(goal, lx, gy, TextOpts::body(fs, if got { TEXT } else { TEXT_FAINT }));
                    c.g.pop();
                }
                if rw.first_clear {
                    let ka = out_cubic((appear - 1.05) / 0.35);
                    if ka > 0.0 {
                        c.g.push_alpha(ka);
                        c.g.text(tr("first_clear"), lx, r.y + 20.0 + 3.0 * 34.0, TextOpts::body(17.0, BRASS_HI).style(Style::Italic));
                        c.g.pop();
                    }
                }
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Rating => {
                if first && delta != 0 {
                    c.sfx(if delta > 0 { Sfx::TrophyUp } else { Sfx::TrophyDown });
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Laurel), r.x + 14.0, cy, 26.0, BRASS);
                label(c, tr("res_rating"), cy);
                // the server's answer may still be on its way: no "+0" meanwhile
                let ds = if rating_pending { "…".to_string() } else if delta >= 0 { format!("+{delta}") } else { format!("{delta}") };
                let dw = c.g.measure(&ds, 19.0, Style::Black);
                c.g.text(&ds, right, cy, TextOpts::label(19.0).right().color(if delta > 0 { GOOD } else if delta < 0 { BAD } else { TEXT_DIM }));
                let shown = if appear > 0.3 { c.ui.counter(hid("res-rating"), rating as f32) } else { c.ui.counter(hid("res-rating"), (rating - delta) as f32) };
                widgets::rating(c, right - dw - 18.0, cy, shown.round() as i32, 20.0, true);
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Unlocked => {
                if first {
                    c.sfx(Sfx::Unlock);
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Key), r.x + 14.0, cy, 24.0, BRASS);
                label(c, tr("res_unlocked"), cy);
                let mut names: Vec<String> = vec![];
                if let Some(v) = rw.venue_unlocked {
                    names.push(crate::data::venue_name(v));
                }
                let prize = rw.hidden_first.map(|h| h.prize());
                names.extend(rw.unlocked.iter().filter(|&&it| Some(it) != prize).map(|it| it.name()));
                let more = names.len() > 3;
                names.truncate(3);
                let mut s = names.join(", ");
                if more {
                    s.push_str(", …");
                }
                let lw = c.g.measure_o(&crate::i18n::up(tr("res_unlocked")), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let fs = c.g.fit(&s, 18.0, Style::Bold, right - lx - lw - 24.0);
                c.g.text(&s, right, cy, TextOpts::body(fs, TEXT).right());
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Challenges => {
                if first {
                    c.sfx(Sfx::Claim);
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Scroll), r.x + 14.0, cy, 24.0, BRASS);
                label(c, tr("res_challenges"), cy);
                // the challenge done by name (and how many more, if several)
                let named = rw.quests_done.first().and_then(|&i| c.save.daily.quests.get(i)).and_then(|q| q.kind.map(|k| k.text(q.target)));
                let s = match named {
                    // ("and 1 more", as the records say it: a bare "+1" reads as a reward)
                    Some(n) if rw.quests_done.len() > 1 => trf("res_record_more", &[&n, &(rw.quests_done.len() - 1)]),
                    Some(n) => n,
                    None => rw.quests_done.len().to_string(),
                };
                let lw = c.g.measure_o(&crate::i18n::up(tr("res_challenges")), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let fs = c.g.fit(&s, 17.0, Style::Bold, right - lx - lw - 56.0);
                let sw = c.g.measure(&s, fs, Style::Bold);
                c.g.text(&s, right, cy, TextOpts::body(fs, TEXT).style(Style::Bold).right());
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), right - sw - 16.0, cy, 20.0, GOOD);
                if !rw.records.is_empty() {
                    widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
                }
            }
            Line::Cup => {
                let Some(step) = rw.cup else { return };
                if first && step.won {
                    c.sfx(if step.champion { Sfx::LevelUp } else { Sfx::Star });
                    c.fx.motes(r.x + 14.0, cy, 90.0, if step.champion { 18 } else { 8 }, alpha(BRASS_HI, 0.55));
                }
                let icon = if step.tier >= 3 { Icon::Crown } else { Icon::Trophy };
                crate::overlays::medal(c, r.x + 14.0, cy, 30.0, icon, Some((step.tier as usize).min(2)));
                let what = format!("{} · {}", crate::tour::cup_name(step.tier), crate::tour::round_name(step.stage));
                label(c, &what, cy);
                let lw = c.g.measure_o(&crate::i18n::up(&what), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let s = if step.champion {
                    tr("cup_champion").to_string()
                } else if step.won {
                    tr("cup_through").to_string()
                } else {
                    tr("cup_eliminated").to_string()
                };
                let fs = c.g.fit(&s, 18.0, Style::Bold, right - lx - lw - 24.0);
                c.g.text(&s, right, cy, TextOpts::body(fs, if step.won { BRASS_HI } else { TEXT_DIM }).right());
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Arena => {
                let Some(step) = rw.arena else { return };
                if first && step.gained > 0 {
                    c.sfx(Sfx::Star);
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Swords), r.x + 14.0, cy, 24.0, BRASS_HI);
                let what = format!("{} · {}", tr("arena"), trf("arena_round", &[&step.round, &crate::tour::ARENA_ROUNDS]));
                label(c, &what, cy);
                let lw = c.g.measure_o(&crate::i18n::up(&what), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let place = trf("arena_place", &[&step.place]);
                let total = trf("arena_pts", &[&step.total]);
                let s = if step.gained > 0 { format!("+{} · {} · {}", step.gained, total, place) } else { format!("{total} · {place}") };
                let fs = c.g.fit(&s, 18.0, Style::Bold, right - lx - lw - 24.0);
                c.g.text(&s, right, cy, TextOpts::body(fs, if step.gained > 0 { BRASS_HI } else { TEXT_DIM }).right());
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::OnlineArena => {
                let Some(g) = online_arena else { return };
                if first && g.gained > 0 {
                    c.sfx(Sfx::Star);
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Hourglass), r.x + 14.0, cy, 24.0, BRASS_HI);
                label(c, tr("online_arena"), cy);
                let total = trf("arena_pts", &[&g.points]);
                let place = trf("arena_place", &[&g.rank]);
                let s = if g.gained > 0 { format!("+{} · {} · {}", g.gained, total, place) } else { format!("{total} · {place}") };
                let mut x = right;
                c.g.text(&s, x, cy, TextOpts::body(18.0, if g.gained > 0 { BRASS_HI } else { TEXT_DIM }).right());
                x -= c.g.measure(&s, 18.0, Style::Bold) + 14.0;
                if g.gained > escova_core::protocol::ARENA_WIN_POINTS {
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Flame), x, cy, 18.0, hex(0xe39a3b));
                }
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Goal => {
                let Some((it, price)) = c.save.next_goal(c.now) else { return };
                let coins = c.save.coins;
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Gift), r.x + 14.0, cy, 24.0, BRASS);
                label(c, tr("res_goal"), cy);
                let name = it.name();
                let lw = c.g.measure_o(&crate::i18n::up(tr("res_goal")), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let fs = c.g.fit(&name, 17.0, Style::Bold, right - lx - lw - 24.0);
                c.g.text(&name, right, cy, TextOpts::body(fs, TEXT).right());
                // the bar fills as the line appears, up to the coins the player has now
                let k = out_cubic(appear / 0.6);
                let by = cy + 26.0;
                let bw = right - lx - 150.0;
                widgets::bar_brass(&mut c.g, Rect::new(lx, by - 5.0, bw, 10.0), k * (coins as f32 / price.max(1) as f32));
                let (s, col) = if coins >= price {
                    (tr("goal_ready").to_string(), GOOD)
                } else {
                    (trf("goal_left", &[&widgets::fmt_num(price - coins)]), TEXT_DIM)
                };
                let fs = c.g.fit(&s, 15.0, Style::Bold, 140.0);
                c.g.text(&s, right, by, TextOpts::body(fs, col).right());
            }
            Line::Visit => {
                let Some((task, paid)) = rw.visit else { return };
                if first {
                    c.sfx(if paid.is_some() { Sfx::Star } else { Sfx::TrophyDown });
                    if paid.is_some() {
                        c.fx.motes(r.x + 14.0, cy, 70.0, 10, alpha(BRASS_HI, 0.55));
                    }
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Calendar), r.x + 14.0, cy, 24.0, if paid.is_some() { BRASS_HI } else { TEXT_DIM });
                label(c, tr("res_visit"), cy);
                match paid {
                    Some((coins, xp)) => {
                        let s = format!("+{}  ·  {}", widgets::fmt_num(coins), trf("res_xp_gain", &[&xp]));
                        c.g.text(&s, right, cy, TextOpts::label(20.0).right().color(BRASS_HI));
                    }
                    None => {
                        c.g.text(tr("visit_not_met"), right, cy, TextOpts::body(16.0, TEXT_DIM).right().style(Style::Italic));
                    }
                }
                let text = task.text();
                let fs = c.g.fit(&text, 16.0, Style::Bold, right - lx - 26.0);
                let mark = if paid.is_some() { Icon::Check } else { Icon::Target };
                c.art.draw_fit(&mut c.g, Art::Icon(mark), lx + 8.0, cy + 30.0, 16.0, if paid.is_some() { BRASS_HI } else { TEXT_DIM });
                c.g.text(&text, lx + 24.0, cy + 30.0, TextOpts::body(fs, if paid.is_some() { TEXT } else { TEXT_DIM }).style(Style::Bold).left());
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Hidden(h) => {
                if first {
                    c.sfx(Sfx::Unlock);
                    c.fx.motes(r.x + 14.0, cy + 10.0, 90.0, 16, alpha(BRASS_HI, 0.6));
                }
                crate::data::draw_avatar(c, h.portrait(), r.x + 16.0, cy + 12.0, 34.0);
                label(c, tr("res_hidden"), cy);
                let name = h.name();
                let fs = c.g.fit(name, 20.0, Style::Display, right - lx - 20.0);
                c.g.text(name, lx, cy + 26.0, TextOpts::body(fs, BRASS_HI).style(Style::Display).left());
                let prize = h.prize().name();
                c.g.text(&format!("+{}", widgets::fmt_num(h.coins())), right, cy, TextOpts::label(20.0).right().color(BRASS_HI));
                let pw = c.g.measure(&prize, 16.0, Style::Bold);
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Sparkle), right - pw - 14.0, cy + 26.0, 16.0, BRASS);
                c.g.text(&prize, right, cy + 26.0, TextOpts::body(16.0, TEXT).style(Style::Bold).right());
                widgets::separator(&mut c.g, r.x, r.y + r.h - 1.0, r.w);
            }
            Line::Records => {
                if first {
                    c.sfx(Sfx::Star);
                    c.fx.motes(r.x + 14.0, cy, 70.0, 10, alpha(BRASS_HI, 0.55));
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Medal), r.x + 14.0, cy, 26.0, BRASS_HI);
                label(c, tr("res_record"), cy);
                let first_label = rw.records[0].label();
                let s = if rw.records.len() > 1 { trf("res_record_more", &[&first_label, &(rw.records.len() - 1)]) } else { first_label };
                let lw = c.g.measure_o(&crate::i18n::up(tr("res_record")), &TextOpts::caps(cap, TEXT_DIM).track(0.14));
                let fs = c.g.fit(&s, 17.0, Style::Bold, right - lx - lw - 24.0);
                c.g.text(&s, right, cy, TextOpts::body(fs, BRASS_HI).right());
            }
        }
    }

    // ───────────── pause menu ─────────────

    pub(super) fn draw_menu(&mut self, c: &mut Ctx) {
        let Some(t) = self.menu_open else { return };
        self.menu_open = Some(t + c.g.dt);
        let chat = self.mode != Mode::Tutorial;
        let later = self.pausable();
        let mh = if chat { 486.0 } else { 422.0 } + if later { 64.0 } else { 0.0 };
        c.ui.push_layer();
        let (r, close) = widgets::modal(c, "pause", 440.0, mh, tr("menu"), t);
        widgets::modal_begin(c, t);
        let x = r.x;
        let bw = r.w;
        let mut y = r.y;
        if widgets::button(c, "pm-resume", Rect::new(x, y, bw, 58.0), Btn::new(tr("resume")).brass().icon(Icon::Play).size(21.0)) {
            self.menu_open = None;
        }
        y += 70.0;
        // the settings, and the rules to read in the middle of a match
        let hw = (bw - 12.0) * 0.5;
        if widgets::button(c, "pm-settings", Rect::new(x, y, hw, 52.0), Btn::new(tr("settings")).icon(Icon::Gear).size(18.0)) {
            c.push(Overlay::settings());
        }
        if widgets::button(c, "pm-rules", Rect::new(x + hw + 12.0, y, hw, 52.0), Btn::new(tr("how_to_play")).icon(Icon::Book).size(18.0)) {
            c.push(Overlay::info(tr("how_to_play"), &crate::i18n::rules_text()));
        }
        y += 64.0;
        // sound switches
        widgets::well(&mut c.g, Rect::new(x, y, bw, 100.0), 8.0);
        for (k, label) in [tr("music"), tr("sounds")].into_iter().enumerate() {
            let ry = y + 25.0 + k as f32 * 50.0;
            let vol = if k == 0 { c.save.settings.music } else { c.save.settings.sfx };
            let mut on = vol > 0.001;
            let icon = match (k, on) {
                (0, true) => Icon::MusicOn,
                (0, false) => Icon::MusicOff,
                (_, true) => Icon::SoundOn,
                _ => Icon::SoundOff,
            };
            c.art.draw_fit(&mut c.g, Art::Icon(icon), x + 26.0, ry, 22.0, BRASS);
            c.g.text(label, x + 50.0, ry, TextOpts::body(18.0, TEXT));
            if widgets::toggle(c, ("pm-sound", k), x + bw - 48.0, ry, &mut on) {
                let slot = if k == 0 { &mut c.save.settings.music } else { &mut c.save.settings.sfx };
                if on {
                    *slot = self.vol_restore[k].max(0.2);
                } else {
                    self.vol_restore[k] = *slot;
                    *slot = 0.0;
                }
                c.mark();
            }
            if k == 0 {
                c.g.rrect(x + 16.0, y + 50.0, bw - 32.0, 1.0, 0.5, hexa(0xffe8b8, 0.06));
            }
        }
        y += 112.0;
        if chat {
            let mute_label = if self.mute_chat { tr("unmute_chat") } else { tr("mute_chat") };
            if widgets::button(c, "pm-mute", Rect::new(x, y, bw, 52.0), Btn::new(mute_label).icon(Icon::Chat).size(18.0)) {
                self.mute_chat = !self.mute_chat;
                if self.mute_chat {
                    let me = self.me;
                    self.chats.retain(|e| e.seat == me);
                }
            }
            y += 64.0;
        }
        if later {
            if widgets::button(c, "pm-later", Rect::new(x, y, bw, 52.0), Btn::new(tr("continue_later")).icon(Icon::Hourglass).size(18.0)) {
                self.menu_open = None;
                self.continue_later(c);
            }
            y += 64.0;
        }
        let leave = self.leave_label();
        if widgets::button(c, "pm-leave", Rect::new(x, y, bw, 52.0), Btn::new(leave).wine().icon(Icon::Exit).size(18.0)) {
            self.confirm_quit = Some(0.0);
        }
        widgets::modal_end(c);
        if close {
            self.menu_open = None;
        }
        c.ui.pop_layer();
        if let Some(ct) = self.confirm_quit {
            self.confirm_quit = Some(ct + c.g.dt);
            c.ui.push_layer();
            let text = if self.mode == Mode::Tutorial {
                tr("skip_tutorial_q").to_string()
            } else if self.is_online() {
                tr("forfeit_q").to_string()
            } else if self.mode.tournament() {
                tr("tour_leave_q").to_string()
            } else if self.out.stake > 0 {
                // a match played for coins: say what leaving costs
                crate::i18n::trf("leave_stake_q", &[&widgets::fmt_num(self.out.stake)])
            } else if c.save.stats.streak > 1 && self.driver.as_local().is_some_and(|l| l.m.begun()) {
                // (leaving ends a run of wins, as a loss would)
                crate::i18n::trf("leave_streak_q", &[&c.save.stats.streak.to_string()])
            } else {
                tr("leave_q").to_string()
            };
            let (r, close) = widgets::modal(c, "confirm-quit", 500.0, 300.0, leave, ct);
            widgets::modal_begin(c, ct);
            let lines = c.g.wrap(&text, 20.0, Style::Bold, r.w - 20.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, r.x + r.w * 0.5, r.y + 18.0 + i as f32 * 28.0, TextOpts::body(20.0, TEXT_DIM).center());
            }
            let by = r.y + r.h - 56.0;
            let half = r.w * 0.5 - 8.0;
            let no = widgets::button(c, "cq-no", Rect::new(r.x, by, half, 56.0), Btn::new(tr("cancel")).size(19.0));
            let yes = widgets::button(c, "cq-yes", Rect::new(r.x + r.w - half, by, half, 56.0), Btn::new(tr("confirm")).wine().size(19.0));
            widgets::modal_end(c);
            c.ui.pop_layer();
            if no || close {
                self.confirm_quit = None;
            }
            if yes {
                self.confirm_quit = None;
                self.menu_open = None;
                self.quit(c);
            }
        }
    }

    /// Whether the match has ended (its result is counted or on its way).
    fn over(&self) -> bool {
        self.recorded || self.result.is_some() || self.game_over.is_some()
    }

    /// Label of the pause menu's leave action.
    fn leave_label(&self) -> &'static str {
        if self.mode == Mode::Tutorial {
            tr("skip_tutorial")
        } else if self.is_online() {
            tr("forfeit")
        } else {
            tr("leave_match")
        }
    }

    fn quit(&mut self, c: &mut Ctx) {
        // the match is over and already counted: leaving is only going back
        if self.over() {
            c.go(Go::Home);
            return;
        }
        match self.mode {
            Mode::Tutorial => {
                c.save.tutorial_done = true;
                c.mark();
                c.go(Go::Home);
            }
            _ if self.is_online() => {
                // leaving gives the match to the others, in every mode: the server answers
                // with the loss (MatchOver{forfeit}), shown like any result
                self.driver.forfeit(c);
                self.waiting_server = 0.001;
                self.forfeited = true;
            }
            _ => {
                if self.mode.tournament() {
                    let sc = self.duel(&self.scores);
                    c.save.tour_forfeit(self.mode, sc);
                    c.mark();
                } else if self.driver.as_local().is_some_and(|l| l.m.begun()) {
                    c.save.left_match(self.mode);
                    c.mark();
                }
                c.drop_suspended();
                c.go(Go::Home);
            }
        }
    }

    /// Keeps the match for later and goes back to the menu.
    fn continue_later(&mut self, c: &mut Ctx) {
        if self.over() {
            c.go(Go::Home);
            return;
        }
        // the last quiet moment, or the match as it is if there was none yet
        let s = c.suspend.clone().or_else(|| self.suspended(c));
        if let Some(s) = s {
            crate::suspend::store_now(&s);
            c.suspend = None;
        }
        // back on the menu the match waits in the top bar, without asking again
        c.resume_offered = true;
        c.go(Go::Home);
    }

    // ───────────── reconnecting ─────────────

    pub(super) fn draw_reconnecting(&mut self, c: &mut Ctx) {
        c.ui.push_layer();
        let t = c.ui.age(hid("reconn"));
        widgets::dim(&mut c.g, out_cubic(t / 0.4));
        let (w, h) = (c.g.w, c.g.h);
        let (cx, cy) = (w * 0.5, h * 0.44);
        c.g.push_alpha(out_cubic(t / 0.5));
        c.g.ring(cx, cy, 24.0, 1.0, alpha(BRASS, 0.25));
        crate::app::spinner(&mut c.g, cx, cy, 24.0, BRASS_HI);
        c.g.text(tr("reconnecting"), cx, cy + 66.0, TextOpts::title(30.0));
        widgets::ornament(&mut c.g, cx, cy + 96.0, 220.0, alpha(BRASS, 0.7));
        c.g.pop();
        if t > 6.0 {
            c.g.push_alpha(out_cubic((t - 6.0) / 0.4));
            if widgets::button(c, "reconn-leave", Rect::new(cx - 130.0, cy + 130.0, 260.0, 56.0), Btn::new(tr("leave_match")).wine().icon(Icon::Exit).size(19.0)) {
                c.online.in_match = false;
                c.go(Go::Home);
            }
            c.g.pop();
        }
        c.ui.pop_layer();
    }

    // ───────────── tutorial notes ─────────────

    /// Ivory note with a fine brass border, centered on `at.x` with its top at `at.y`.
    /// `point` adds a small pointer on the edge facing that spot. Returns the note's rect.
    pub(super) fn draw_tip(&mut self, c: &mut Ctx, text: &str, at: Vec2, point: Option<Vec2>) -> Rect {
        // wider on a phone, so the note takes fewer lines of the short screen
        let bw = if self.compact() { (c.g.w - 300.0).min(720.0) } else { 600.0 };
        self.draw_tip_w(c, text, at, point, bw)
    }

    /// A tutorial note `bw` wide, its top centre at `at` (see [`Table::draw_tip`]).
    pub(super) fn draw_tip_w(&mut self, c: &mut Ctx, text: &str, at: Vec2, point: Option<Vec2>, bw: f32) -> Rect {
        let fs = 21.0;
        let lh = 28.0;
        let lines = c.g.wrap(text, fs, Style::Bold, bw - 72.0);
        let bh = lines.len() as f32 * lh + 42.0;
        let r = Rect::new(at.x - bw * 0.5, at.y, bw, bh);
        c.g.soft_rect(r.x, r.y + 8.0, r.w, r.h, 6.0, 16.0, hexa(0x000000, 0.45));
        let pointer = point.map(|p| {
            let below = p.y > r.y + r.h * 0.5;
            let x = p.x.clamp(r.x + 40.0, r.x + r.w - 40.0);
            (x, if below { r.y + r.h } else { r.y }, below)
        });
        if let Some((x, y, below)) = pointer {
            tail(&mut c.g, x, y, 16.0, if below { PAPER_BOTTOM } else { PAPER_TOP }, BRASS);
        }
        c.g.rrect(r.x, r.y, r.w, r.h, 6.0, Fill::v(PAPER_TOP, PAPER_BOTTOM));
        c.g.stroke(r.x, r.y, r.w, r.h, 6.0, 1.2, BRASS);
        c.g.stroke(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0, 3.0, 0.7, alpha(BRASS, 0.45));
        if let Some((x, y, below)) = pointer {
            tail_joint(&mut c.g, x, y, 16.0, below, if below { PAPER_BOTTOM } else { PAPER_TOP });
        }
        // small brass diamond on the top rule
        c.g.rrect_rot(r.x + r.w * 0.5, r.y + 5.0, 6.0, 6.0, 0.5, PI * 0.25, BRASS);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + r.w * 0.5, r.y + 21.0 + lh * 0.5 + i as f32 * lh, TextOpts::body(fs, TEXT_DARK).center());
        }
        r
    }
}
