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
    /// 0 a single match, 1 the Cup, 2 the Arena, 3 the local network.
    tab: usize,
    tabs: super::tour::TourTabs,
    /// The local network tab: the tables found (while it is shown), and the table to open.
    scan: Option<crate::lan::Scan>,
    lan_players: usize,
    lan_hand: usize,
    lan_address: String,
}

impl PracticeSetup {
    pub fn new() -> PracticeSetup {
        PracticeSetup::at(0)
    }

    /// Opens on a tab: 0 a single match, 1 the Cup, 2 the Arena, 3 the local network.
    pub fn at(tab: usize) -> PracticeSetup {
        let mut tabs = super::tour::TourTabs::default();
        tabs.arena_level = 1;
        PracticeSetup { t: 0.0, tab: tab.min(3), tabs, scan: None, lan_players: 2, lan_hand: 3, lan_address: String::new() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        // a phone's wide, short screen: wider and lower
        let (w, h) = if c.g.compact() { ((c.g.w - 80.0).clamp(1000.0, 1180.0), 592.0) } else { (1060.0, 730.0) };
        let (r, close) = widgets::modal(c, "practice", w, h, tr("play_offline"), self.t);
        widgets::modal_begin(c, self.t);
        // tabs
        let labels = [tr("tab_match"), tr("cup"), tr("arena"), tr("tab_lan")];
        let tw = r.w / labels.len() as f32;
        for (i, l) in labels.iter().enumerate() {
            let busy = match i {
                1 => c.save.tour.cup.as_ref().is_some_and(|cup| cup.playing() || cup.unseen),
                2 => c.save.tour.arena.as_ref().is_some_and(|a| !a.over || !a.shown),
                _ => false,
            };
            let icon = [Icon::Cards, Icon::Trophy, Icon::Swords, Icon::Wifi][i];
            if widgets::icon_tab(c, ("practice-tab", i), Rect::new(r.x + i as f32 * tw, r.y - 16.0, tw, 50.0), l, icon, self.tab == i, u32::from(busy)) && self.tab != i {
                self.tab = i;
                c.ui.sound(crate::ui::UiSound::Tab);
            }
        }
        let body = Rect::new(r.x, r.y + 46.0, r.w, r.h - 46.0);
        // tables are looked for only while their list is shown
        if self.tab != 3 {
            self.scan = None;
        }
        let go = match self.tab {
            0 => self.single(c, body),
            1 => self.tabs.cup(c, body, self.t),
            3 => {
                if self.lan(c, body) {
                    widgets::modal_end(c);
                    return false;
                }
                None
            }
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
        let short = c.g.compact();
        // tile height, avatar (centre, size), name, pips; the options; the button's height
        // (a phone's short screen: everything a little tighter, so what a win pays stays
        // clear of the Play button)
        let (th, av, ay, ny, py) = if short { (168.0, 86.0, 62.0, 127.0, 151.0) } else { (220.0, 112.0, 82.0, 166.0, 198.0) };
        let (oy, note_y, bh) = if short { (r.y + 228.0, 104.0, 58.0) } else { (r.y + 292.0, 124.0, 72.0) };
        c.g.text(tr("practice_hint"), r.x + r.w * 0.5, r.y + 6.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        // opponents by strength
        let gap = 18.0;
        let tw = (r.w - 3.0 * gap) / 4.0;
        for (i, l) in Level::ALL.iter().enumerate() {
            let tile = Rect::new(r.x + i as f32 * (tw + gap), r.y + if short { 34.0 } else { 36.0 }, tw, th);
            let sel = p.level as usize == i;
            let resp = widgets::pressable_begin(c, hid(&("lvl", i)), tile, true);
            let s = c.ui.smooth(hid(&("lvl-sel", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            widgets::tile(&mut c.g, tile, mix(alpha(BRASS, 0.35), BRASS_HI, s), resp.hover_t.max(s * 0.6));
            let look = Look { avatar: LEVEL_AVATARS[i], frame: i as u16 * 2, card_back: 0, level: 0 };
            widgets::avatar(c, tile.x + tile.w * 0.5, tile.y + ay, av, &look, false);
            c.g.text(level_name(*l), tile.x + tile.w * 0.5, tile.y + ny, TextOpts::title(26.0).color(mix(TEXT, BRASS_HI, s)));
            pips(&mut c.g, tile.x + tile.w * 0.5, tile.y + py, i + 1, 4);
            widgets::pressable_end(c);
            if resp.clicked {
                c.save.practice.level = i as u8;
                c.mark();
            }
        }
        // table options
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
        // what the match is played for: nothing but the usual coins, or a stake
        stake_choice(c, r, oy + note_y - if short { 18.0 } else { 26.0 }, short);
        let play = tr("play");
        let go = widgets::button(c, "pr-go", Rect::new(r.x + r.w * 0.5 - 170.0, r.y + r.h - bh, 340.0, bh), Btn::new(play).felt().icon(Icon::Play).size(24.0));
        if go {
            let p = &c.save.practice;
            let level = Level::ALL[(p.level as usize).min(3)];
            let cfg = MatchConfig { players: p.players, target: escova_core::engine::TARGET, sevens: false, hand_size: p.hand }.sanitized();
            return Some(Go::Practice(level, cfg));
        }
        None
    }
}

/// The stake of a quick match: a row of choices, from playing for nothing to the highest
/// stake, the ones not open yet locked, and what a win returns and a loss costs below.
fn stake_choice(c: &mut Ctx, r: Rect, y: f32, short: bool) {
    let level = Level::ALL[(c.save.practice.level as usize).min(3)];
    let players = c.save.practice.players.clamp(2, 4);
    let cur = c.save.practice.stake;
    let n = data::STAKES.len() + 1;
    let mut labels = vec![tr("stake_none").to_string()];
    labels.extend(data::STAKES.iter().map(|(s, _)| widgets::fmt_num(*s)));
    let refs: Vec<&str> = labels.iter().map(|l| l.as_str()).collect();
    let sel = data::STAKES.iter().position(|(s, _)| *s == cur).map_or(0, |i| i + 1);
    let lw = c.g.measure(&up(tr("stake")), 14.0, Style::Black) + 24.0;
    let rw = (r.w * 0.78).min(760.0);
    let x = r.x + r.w * 0.5 - (rw + lw) * 0.5;
    let rh = if short { 42.0 } else { 46.0 };
    c.g.text(&up(tr("stake")), x, y + rh * 0.5, TextOpts::caps(14.0, TEXT_DIM).left().track(0.14));
    let row = Rect::new(x + lw, y, rw, rh);
    if let Some(i) = widgets::segmented(c, "pr-stake", row, &refs, sel) {
        let pick = if i == 0 { 0 } else { data::STAKES[i - 1].0 };
        match data::STAKES.iter().find(|(s, _)| *s == pick) {
            Some(&(_, lv)) if c.save.level < lv => c.toast(crate::i18n::trf("stake_level", &[&lv]), crate::ui::ToastKind::Info),
            Some(_) if c.save.coins < pick => c.toast(tr("stake_coins"), crate::ui::ToastKind::Info),
            _ => {
                c.save.practice.stake = pick;
                c.mark();
            }
        }
    }
    // the stakes not open yet: dimmed, a lock beside the number (as the hands' choice has)
    let cw = row.w / n as f32;
    let o = TextOpts::caps((row.h * 0.36).min(19.0), TEXT_DIM).track(0.06);
    for (i, (stake, lv)) in data::STAKES.iter().enumerate() {
        if c.save.level < *lv || c.save.coins < *stake {
            let cx = row.x + cw * (i as f32 + 1.5);
            c.g.rrect(cx - cw * 0.5 + 3.0, row.y + 3.0, cw - 6.0, row.h - 6.0, 6.0, hexa(0x000000, 0.45));
            let half = c.g.measure_o(&labels[i + 1], &o) * 0.5;
            let lx = (cx + half + 14.0).min(cx + cw * 0.5 - 12.0);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), lx, row.y + row.h * 0.5, 14.0, alpha(TEXT_FAINT, 0.9));
        }
    }
    // what it pays
    let ny = y + rh + if short { 18.0 } else { 30.0 };
    let note = if cur > 0 {
        let win = data::stake_payout(cur, level, players);
        crate::i18n::trf("stake_note", &[&widgets::fmt_num(win), &widgets::fmt_num(cur)])
    } else {
        // what a win pays at this level (the escovas, a run of wins and the day's first win
        // add to it)
        let i = level.index();
        crate::i18n::trf("win_pays", &[&crate::progress::WIN_COINS[i], &crate::progress::WIN_XP[i]])
    };
    let fs = c.g.fit(&note, 18.0, Style::Regular, r.w - 60.0);
    let nw = c.g.measure(&note, fs, Style::Regular) + 36.0;
    let nx = r.x + r.w * 0.5 - nw * 0.5;
    c.art.draw_fit(&mut c.g, Art::Coin, nx + 12.0, ny, 24.0, WHITE);
    c.g.text(&note, nx + 36.0, ny, TextOpts::body(fs, if cur > 0 { BRASS_HI } else { TEXT_DIM }).style(Style::Regular));
}

impl PracticeSetup {
    /// The local network: open a table here, or sit down at one found on the network (or
    /// typed by its address). Returns true once at a table (the room shows it).
    fn lan(&mut self, c: &mut Ctx, r: Rect) -> bool {
        let scan = self.scan.get_or_insert_with(crate::lan::Scan::new);
        scan.update(c.g.dt);
        let found = scan.found.clone();
        let works = scan.works();
        let hint = tr("lan_hint");
        let fs = c.g.fit(hint, 19.0, Style::Italic, r.w - 20.0);
        c.g.text(hint, r.x + r.w * 0.5, r.y + 6.0, TextOpts::body(fs, TEXT_DIM).style(Style::Italic).center());
        let gap = 28.0;
        let half = (r.w - gap) * 0.5;
        let a = Rect::new(r.x, r.y + 36.0, half, r.h - 36.0);
        let b = Rect::new(r.x + half + gap, r.y + 36.0, half, r.h - 36.0);
        widgets::well(&mut c.g, a, 12.0);
        widgets::well(&mut c.g, b, 12.0);

        // open a table
        let cx = a.x + a.w * 0.5;
        c.g.text(tr("lan_host_title"), cx, a.y + 38.0, TextOpts::title(28.0));
        let lines = c.g.wrap(tr("lan_host_hint"), 18.0, Style::Regular, a.w - 60.0);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, cx, a.y + 78.0 + i as f32 * 24.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).center());
        }
        let ix = a.x + 28.0;
        let iw = a.w - 56.0;
        let oy = a.y + 140.0;
        widgets::section(c, ix, oy, tr("players"), iw);
        let pl = [tr("mode_1v1"), tr("mode_1v1v1"), tr("mode_2v2")];
        if let Some(i) = widgets::segmented(c, "lan-players", Rect::new(ix, oy + 20.0, iw, 50.0), &pl, self.lan_players.clamp(2, 4) - 2) {
            self.lan_players = [2, 3, 4][i];
            if self.lan_players != 4 {
                self.lan_hand = 3;
            }
        }
        widgets::section(c, ix, oy + 92.0, tr("cards_each"), iw);
        if let Some(h) = hand_choice(c, "lan-hand", Rect::new(ix, oy + 112.0, iw, 50.0), self.lan_players, self.lan_hand) {
            self.lan_hand = h;
        }
        if widgets::button(c, "lan-host", Rect::new(cx - 140.0, a.y + a.h - 84.0, 280.0, 64.0), Btn::new(tr("lan_open")).brass().icon(Icon::Plus).size(20.0)) {
            let cfg = MatchConfig { players: self.lan_players, target: escova_core::engine::TARGET, sevens: false, hand_size: self.lan_hand }.sanitized();
            match crate::lan::host(c, cfg) {
                Ok(()) => {
                    let v = super::RoomView::lan(c);
                    c.push(super::Overlay::Room(Box::new(v)));
                    return true;
                }
                Err(e) => {
                    eprintln!("local network table: {e}");
                    c.toast(tr("lan_failed"), crate::ui::ToastKind::Bad);
                }
            }
        }

        // tables on the network
        let cx = b.x + b.w * 0.5;
        c.g.text(tr("lan_found"), cx, b.y + 38.0, TextOpts::title(28.0));
        let list = Rect::new(b.x + 20.0, b.y + 70.0, b.w - 40.0, b.h - 230.0);
        let row_h = 74.0;
        let fit = ((list.h + 8.0) / (row_h + 8.0)).floor().max(1.0) as usize;
        let mut join: Option<(std::net::Ipv4Addr, u16)> = None;
        if found.is_empty() {
            let my = list.y + list.h * 0.42;
            if works && crate::lan::local_ip().is_some() {
                // a radar sweeping for tables
                let t = self.t;
                for k in 0..3 {
                    let p = ((t * 0.55 + k as f32 / 3.0) % 1.0).max(0.0);
                    c.g.ring(cx, my - 20.0, 16.0 + p * 46.0, 1.4, alpha(BRASS, 0.5 * (1.0 - p)));
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Wifi), cx, my - 20.0, 30.0, BRASS);
                c.g.text(tr("lan_searching"), cx, my + 52.0, TextOpts::body(20.0, TEXT).style(Style::Bold).center());
                let lines = c.g.wrap(tr("lan_none_hint"), 17.0, Style::Regular, list.w - 30.0);
                for (i, l) in lines.iter().enumerate() {
                    c.g.text(l, cx, my + 82.0 + i as f32 * 23.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).center());
                }
            } else {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::WifiOff), cx, my - 10.0, 44.0, TEXT_DIM);
                c.g.text(tr("lan_no_network"), cx, my + 44.0, TextOpts::body(19.0, TEXT_DIM).center());
            }
        }
        for (i, f) in found.iter().take(fit).enumerate() {
            let row = Rect::new(list.x, list.y + i as f32 * (row_h + 8.0), list.w, row_h);
            c.g.rrect(row.x, row.y, row.w, row.h, 10.0, hexa(0x000000, 0.24));
            c.g.stroke(row.x, row.y, row.w, row.h, 10.0, 1.0, alpha(BRASS, 0.22));
            let mid = row.y + row.h * 0.5;
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Users), row.x + 34.0, mid, 30.0, BRASS);
            let bw = 128.0;
            let tx = row.x + 64.0;
            let tw = row.w - 64.0 - bw - 24.0;
            let fs = c.g.fit(&f.beacon.name, 21.0, Style::Bold, tw);
            c.g.text(&f.beacon.name, tx, mid - 12.0, TextOpts::body(fs, TEXT).style(Style::Bold));
            let seats = f.beacon.seats as usize;
            let mut sub = format!("{}  ·  {}/{}", crate::data::players_label(seats), f.beacon.taken, f.beacon.seats);
            if f.beacon.hand != 3 {
                sub = format!("{sub}  ·  {}", trf("cards_each_n", &[&f.beacon.hand]));
            }
            let fs = c.g.fit(&sub, 16.0, Style::Regular, tw);
            c.g.text(&sub, tx, mid + 14.0, TextOpts::body(fs, TEXT_DIM).style(Style::Regular));
            let br = Rect::new(row.x + row.w - bw - 12.0, mid - 23.0, bw, 46.0);
            if f.joinable() {
                if widgets::button(c, ("lan-join", i), br, Btn::new(tr("join")).felt().size(17.0)) {
                    join = Some((f.ip, f.beacon.port));
                }
            } else {
                let why = if f.beacon.v != escova_core::protocol::PROTOCOL_VERSION {
                    tr("lan_other_version")
                } else if f.beacon.playing {
                    tr("lan_playing")
                } else {
                    tr("lan_full")
                };
                widgets::tag(&mut c.g, br.x + br.w * 0.5, mid, why, hex(0x4a4238), 0.0);
            }
        }
        // or by the address the host's room shows
        let fy = b.y + b.h - 150.0;
        widgets::section(c, b.x + 28.0, fy, tr("lan_by_address"), b.w - 56.0);
        let fr = Rect::new(b.x + 28.0, fy + 22.0, b.w - 56.0 - 84.0, 64.0);
        let submit = widgets::text_field(c, "lan-address", fr, &mut self.lan_address, 21, "192.168.0.12", widgets::Accept::Address);
        let parsed = crate::lan::parse_address(&self.lan_address);
        let go = widgets::button(c, "lan-address-go", Rect::new(fr.x + fr.w + 12.0, fr.y, 72.0, 64.0), Btn::new("").felt().icon(Icon::ArrowRight).enabled(parsed.is_some()));
        if (go || submit) && parsed.is_some() {
            join = parsed;
        }
        if let Some((ip, port)) = join {
            crate::lan::join(c, ip, port);
            let v = super::RoomView::lan(c);
            c.push(super::Overlay::Room(Box::new(v)));
            return true;
        }
        false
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
    // the same control, with 3 chosen and the pairs' hands dimmed: a tap on them says why
    if widgets::segmented(c, id, r, &["3", "9", "10"], 0).is_some_and(|i| i > 0) {
        c.toast(tr("hands_pairs_only"), crate::ui::ToastKind::Info);
    }
    let third = r.w / 3.0;
    let rad = (r.h * 0.18).min(10.0);
    c.g.rrect(r.x + third + 2.0, r.y + 2.0, r.w - third - 4.0, r.h - 4.0, rad, hexa(0x0b0806, 0.55));
    // the lock just past each number ("10" is wider than "9"), as the stakes have it
    let o = TextOpts::caps((r.h * 0.36).min(19.0), TEXT_DIM).track(0.06);
    for (k, l) in [(1, "9"), (2, "10")] {
        let cx = r.x + third * (k as f32 + 0.5);
        let lx = cx + c.g.measure_o(l, &o) * 0.5 + 14.0;
        c.art.draw_fit(&mut c.g, crate::assets::Art::Icon(Icon::Lock), lx, r.y + r.h * 0.5, 14.0, alpha(TEXT_FAINT, 0.9));
    }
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
        // a phone's short screen: the slimmer title bar keeps the same room inside, and the
        // card runs down to the bottom (where the guest also fits)
        let short = c.g.compact();
        let tall = match (st.guest.is_empty(), short) {
            (true, _) => 0.0,
            (false, true) => 40.0,
            (false, false) => 80.0,
        };
        let (r, close) = widgets::modal(c, "stage", 900.0, if short { 592.0 } else { 620.0 } + tall, &title, self.t);
        widgets::modal_begin(c, self.t);
        let unlocked = self.i <= c.save.journey.next_stage();
        let stars = c.save.journey.stars[self.i];
        let cleared = c.save.journey.cleared[self.i];
        // opponent on a paper card
        let card = Rect::new(r.x, r.y + 6.0, 300.0, r.h - if short { 12.0 } else { 100.0 });
        widgets::sheet(&mut c.g, card, 12.0);
        let cx = card.x + card.w * 0.5;
        c.art.draw(&mut c.g, Art::Venue(venue), cx, card.y + card.h * 0.5, card.w * 0.86, alpha(WHITE, 0.08));
        let stage_label = trf("stage_n", &[&(self.i % STAGES_PER_VENUE + 1), &STAGES_PER_VENUE]);
        c.g.text(&stage_label, cx, card.y + 32.0, TextOpts::caps(14.0, TEXT_MUTED));
        let look = Look { avatar: data::stage_portrait(self.i), frame: st.frame, card_back: 0, level: (venue as u16 * 3 + 2).min(60) };
        widgets::avatar(c, cx, card.y + 150.0, 170.0, &look, true);
        let name = data::stage_name(self.i);
        let fs = c.g.fit(name, 32.0, Style::Display, card.w - 30.0);
        c.g.text(name, cx, card.y + 266.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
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
        // rewards (the hint under them clear of the Play button)
        let ry = r.y + 290.0;
        widgets::section(c, ox, ry, if cleared { tr("replay_rewards") } else { tr("first_win_rewards") }, ow);
        let coins = crate::progress::journey_win_coins(self.i) + if cleared { 0 } else { st.coins };
        c.art.draw_fit(&mut c.g, Art::Coin, ox + 26.0, ry + 48.0, 38.0, WHITE);
        c.g.text(&widgets::fmt_num(coins), ox + 54.0, ry + 48.0, TextOpts::label(28.0).left().color(BRASS_HI));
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
            c.g.text(tr("stars_bonus_hint"), ox, ry + 92.0, TextOpts::body(fs, TEXT_DIM).left());
        }
        let label = if unlocked { tr("play") } else { tr("locked") };
        let go = widgets::button(
            c,
            "stage-go",
            Rect::new(ox + ow * 0.5 - 150.0, r.y + r.h - widgets::on_phone(c, 76.0, 66.0), 300.0, widgets::on_phone(c, 76.0, 66.0)),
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

// ───────────────────────── visitors and secret masters ─────────────────────────

/// Who waits on the Journey's map besides its forty: the day's visitor or a secret master.
#[derive(Clone, Copy, Debug)]
pub enum Guest {
    Visitor(crate::progress::Visitor),
    Hidden(data::Hidden),
}

/// The card of a visitor or a secret master: who they are, what the match asks and pays.
pub struct Encounter {
    t: f32,
    who: Guest,
}

impl Encounter {
    pub fn new(who: Guest) -> Encounter {
        Encounter { t: 0.0, who }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let short = c.g.compact();
        let (venue, look, name, level, quote) = match self.who {
            Guest::Visitor(v) => {
                let i = v.stage.min(JOURNEY.len() - 1);
                let venue = (i / STAGES_PER_VENUE) as u8;
                let look = Look { avatar: data::stage_portrait(i), frame: JOURNEY[i].frame, card_back: 0, level: (venue as u16 * 3 + 2).min(60) };
                (venue, look, data::stage_name(i), JOURNEY[i].level, data::character_quote(i))
            }
            Guest::Hidden(h) => {
                let look = Look { avatar: h.portrait(), frame: h.frame(), card_back: 0, level: 60 };
                (h.venue(), look, h.name(), h.level(), h.quote())
            }
        };
        let title = match self.who {
            Guest::Visitor(_) => tr("res_visit"),
            Guest::Hidden(_) => tr("hidden_badge"),
        };
        // (on a computer, taller with the larger text sizes: the story keeps its size)
        let h = if short { 560.0 } else { 600.0 + (c.g.text_scale - 1.0) * 200.0 };
        let (r, close) = widgets::modal(c, "encounter", 900.0, h, title, self.t);
        widgets::modal_begin(c, self.t);

        // the character on a paper card, their words at its foot
        let card = Rect::new(r.x, r.y + 6.0, 300.0, r.h - 12.0);
        widgets::sheet(&mut c.g, card, 12.0);
        let cx = card.x + card.w * 0.5;
        c.art.draw(&mut c.g, Art::Venue(venue), cx, card.y + card.h * 0.5, card.w * 0.86, alpha(WHITE, 0.08));
        c.g.text(&up(&data::venue_name(venue)), cx, card.y + 32.0, TextOpts::caps(14.0, TEXT_MUTED).track(0.12));
        widgets::avatar(c, cx, card.y + 150.0, 170.0, &look, true);
        let fs = c.g.fit(name, 32.0, Style::Display, card.w - 30.0);
        c.g.text(name, cx, card.y + 266.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        c.g.text(level_name(level), cx, card.y + 302.0, TextOpts::body(19.0, BRASS_LO).style(Style::Italic).center());
        pips(&mut c.g, cx, card.y + 330.0, level.index() + 1, 4);
        let quote = format!("“{quote}”");
        let (qs, lines) = c.g.fit_lines(&quote, 18.0, Style::Italic, card.w - 44.0, 4);
        let step = crate::gfx::text::scaled(&c.g, qs) * 1.3;
        let qy = card.y + card.h - 40.0 - (lines.len() as f32 - 1.0) * step;
        widgets::ornament(&mut c.g, cx, qy - 30.0, 120.0, alpha(BRASS_LO, 0.6));
        for (k, l) in lines.iter().enumerate() {
            c.g.text(l, cx, qy + k as f32 * step, TextOpts::body(qs, BRASS_LO).style(Style::Italic).center());
        }

        let ox = r.x + 330.0;
        let ow = r.w - 330.0;
        let bh = widgets::on_phone(c, 76.0, 66.0);
        let (enabled, label, go) = match self.who {
            Guest::Visitor(v) => {
                self.visitor(c, v, ox, ow, r, bh);
                (true, tr("play"), Go::Visitor(v.stage))
            }
            Guest::Hidden(h) => {
                let here = h.present(&c.save.journey, &crate::clock::now());
                self.hidden(c, h, here, ox, ow, Rect::new(r.x, r.y, r.w, r.h - bh));
                (here, if here { tr("play") } else { tr("locked") }, Go::Hidden(h))
            }
        };
        let play = widgets::button(
            c,
            "encounter-go",
            Rect::new(ox + ow * 0.5 - 150.0, r.y + r.h - bh, 300.0, bh),
            Btn::new(label).felt().icon(if enabled { Icon::Play } else { Icon::Lock }).enabled(enabled).pulse(enabled).size(26.0),
        );
        widgets::modal_end(c);
        if play && enabled {
            c.go(go);
            return false;
        }
        !close
    }

    /// Text wrapped to `w` in at most `max` lines from `at` (left-aligned, shrunk to fit if
    /// need be); returns where the next line would go.
    fn para(c: &mut Ctx, text: &str, at: Vec2, w: f32, o: TextOpts, max: usize) -> f32 {
        let (fs, lines) = c.g.fit_lines(text, o.size, o.style, w, max);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.32;
        for (k, l) in lines.iter().enumerate() {
            c.g.text(l, at.x, at.y + k as f32 * step, TextOpts { size: fs, ..o }.left());
        }
        at.y + lines.len() as f32 * step
    }

    /// The day's visitor: what brings them, the challenge, and what it pays.
    fn visitor(&self, c: &mut Ctx, v: crate::progress::Visitor, ox: f32, ow: f32, r: Rect, bh: f32) {
        let now = crate::progress::now();
        let open = c.save.visitor_open(now);
        Self::para(c, tr("visit_intro"), vec2(ox, r.y + 22.0), ow, TextOpts::body(18.0, TEXT_DIM).style(Style::Italic), 3);
        // the challenge, in a well, with a check once met today
        let sy = r.y + 128.0;
        widgets::section(c, ox, sy, tr("visit_challenge"), ow);
        let row = Rect::new(ox, sy + 26.0, ow, 72.0);
        widgets::well(&mut c.g, row, 10.0);
        let pop = out_cubic((self.t - 0.12) / 0.3).clamp(0.0, 1.0);
        c.g.push_alpha(pop);
        let icon = if open { Icon::Target } else { Icon::Check };
        c.art.draw_fit(&mut c.g, Art::Icon(icon), ox + 38.0, row.y + row.h * 0.5, 34.0, if open { BRASS_HI } else { hex(0x7fe0a8) });
        let task = v.task.text();
        let fs = c.g.fit(&task, 22.0, Style::Bold, ow - 90.0);
        c.g.text(&task, ox + 72.0, row.y + row.h * 0.5, TextOpts::body(fs, TEXT).style(Style::Bold));
        c.g.pop();
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Hourglass), ox + 12.0, row.y + row.h + 30.0, 18.0, TEXT_DIM);
        let short = trf("visit_short", &[&crate::progress::Visitor::TARGET]);
        let fs = c.g.fit(&short, 17.0, Style::Regular, ow - 40.0);
        c.g.text(&short, ox + 30.0, row.y + row.h + 30.0, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
        // the prize, or that it was taken today (clear of the Play button below it)
        let py = (r.y + r.h - bh - 100.0).min(r.y + 318.0);
        widgets::section(c, ox, py, tr("visit_prize"), ow);
        if open {
            let (coins, xp) = v.reward();
            c.art.draw_fit(&mut c.g, Art::Coin, ox + 26.0, py + 52.0, 38.0, WHITE);
            let n = widgets::fmt_num(coins);
            c.g.text(&n, ox + 54.0, py + 52.0, TextOpts::label(28.0).left().color(BRASS_HI));
            let nw = c.g.measure(&n, 28.0, Style::Black);
            let xp = trf("res_xp_gain", &[&xp]);
            c.g.text(&xp, ox + 54.0 + nw + 28.0, py + 52.0, TextOpts::label(24.0).left().color(TEXT));
        } else {
            Self::para(c, tr("visit_done"), vec2(ox, py + 40.0), ow, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular), 3);
        }
    }

    /// A secret master: their story, the prize of the first win, how long they stay. `r` is
    /// the room above the Play button.
    fn hidden(&self, c: &mut Ctx, h: data::Hidden, here: bool, ox: f32, ow: f32, r: Rect) {
        let short = c.g.compact();
        let beaten = c.save.journey.hidden_beaten.contains(&(h.index() as u8));
        // what is left to know, just above the Play button: already won, how long they stay,
        // or that they are gone (each part a line of its own, never shrunk small)
        let note: Vec<String> = if !here {
            c.g.fit_lines(tr("hidden_gone"), 17.0, Style::Regular, ow - 40.0, 2).1
        } else {
            let until = match h {
                data::Hidden::Ghost => Some(tr("hidden_until_one")),
                data::Hidden::Lady => Some(tr("hidden_until_midnight")),
                data::Hidden::Stranger => None,
            };
            let first = if beaten { tr("hidden_won").to_string() } else { trf("hidden_full_match", &[&15]) };
            std::iter::once(first).chain(until.map(str::to_string)).collect()
        };
        let nstep = crate::gfx::text::scaled(&c.g, 17.0) * 1.35;
        let ny = r.y + r.h - 26.0 - (note.len() as f32 - 1.0) * nstep;
        // the prize sits on the note; the story gets the lines left above it
        let py_max = ny - 128.0;
        let sstep = crate::gfx::text::scaled(&c.g, 18.0) * 1.32;
        let lines = (((py_max - 12.0 - (r.y + 22.0)) / sstep) as usize).clamp(3, if short { 6 } else { 7 });
        let end = Self::para(c, h.story(), vec2(ox, r.y + 22.0), ow, TextOpts::body(18.0, TEXT).style(Style::Regular), lines);
        let py = (end + 22.0).max(py_max);
        widgets::section(c, ox, py, tr("hidden_prize"), ow);
        let prize = h.prize();
        let iy = py + 62.0;
        c.g.push_alpha(if beaten { 0.55 } else { 1.0 });
        c.art.draw_fit(&mut c.g, Art::Coin, ox + 26.0, iy, 38.0, WHITE);
        let n = widgets::fmt_num(h.coins());
        c.g.text(&n, ox + 54.0, iy, TextOpts::label(28.0).left().color(BRASS_HI));
        let bx = ox + 54.0 + c.g.measure(&n, 28.0, Style::Black) + 70.0;
        if !beaten {
            c.g.glow(bx, iy, 70.0, hexa(0xffe0a0, 0.06 + 0.04 * (self.t * 2.2).sin()));
        }
        super::draw_item(c, prize, bx, iy, 76.0);
        let tw = ox + ow - (bx + 50.0);
        let pname = prize.name();
        let fs = c.g.fit(&pname, 19.0, Style::Bold, tw);
        c.g.text(&pname, bx + 50.0, iy - 12.0, TextOpts::body(fs, BRASS_HI).style(Style::Bold).left());
        let rarity = prize.rarity();
        let fs = c.g.fit(rarity.name(), 15.0, Style::Italic, tw);
        c.g.text(rarity.name(), bx + 50.0, iy + 14.0, TextOpts::body(fs, rarity.color()).style(Style::Italic).left());
        c.g.pop();
        let ny = ny.max(iy + 58.0);
        let icon = if !here { Icon::Lock } else if beaten { Icon::Check } else { Icon::Clock };
        c.art.draw_fit(&mut c.g, Art::Icon(icon), ox + 12.0, ny, 18.0, TEXT_DIM);
        for (k, l) in note.iter().enumerate() {
            let fs = c.g.fit(l, 17.0, Style::Regular, ow - 40.0);
            c.g.text(l, ox + 30.0, ny + k as f32 * nstep, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
        }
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
        // a phone's short screen: a lower felt, so the name, the blurb and the button fit
        let short = c.g.compact();
        let (fk, my) = if short { (0.40, 0.35) } else { (0.44, 0.37) };
        let fw = w * 0.62;
        let fh = h * fk;
        let fx = w * 0.5 - fw * 0.5;
        let fy = h * my - fh * 0.5;
        c.g.soft_rect(fx, fy + 16.0, fw, fh, 40.0, 40.0, hexa(0x000000, 0.55));
        c.g.rrect(fx - 14.0, fy - 14.0, fw + 28.0, fh + 28.0, 54.0, Fill::v(lighten(def.rail, 0.08), darken(def.rail, 0.25)));
        c.g.stroke(fx - 4.0, fy - 4.0, fw + 8.0, fh + 8.0, 44.0, 1.5, alpha(BRASS, 0.7));
        c.g.felt_round(fx, fy, fw, fh, 40.0, &def.felt);
        c.g.pop();
        if self.t - dt < 0.55 && self.t >= 0.55 {
            c.sfx(Sfx::LevelUp);
            c.fx.motes(w * 0.5, h * (my - 0.01), 420.0, 26, hexa(0xffe7a0, 0.5));
        }
        let k = out_cubic((self.t - 0.25) / 0.7);
        if k > 0.0 {
            c.g.push_alpha(k);
            c.g.glow(w * 0.5, h * (my - 0.01), 300.0, hexa(0xffe7a0, 0.22));
            let size = if short { 236.0 } else { 300.0 };
            c.art.draw(&mut c.g, Art::Venue(self.venue), w * 0.5, h * my + (1.0 - k) * 30.0, size * (0.94 + 0.06 * k), WHITE);
            c.g.pop();
        }
        let ta = out_cubic((self.t - 0.7) / 0.5);
        if ta > 0.0 {
            c.g.push_alpha(ta);
            let (ly, oy, ny, ns, by) = if short { (38.0, 60.0, 56.0, 50.0, 100.0) } else { (72.0, 100.0, 74.0, 58.0, 128.0) };
            c.g.text(&up(tr("new_venue")), w * 0.5, ly, TextOpts::caps(18.0, BRASS).track(0.3));
            widgets::ornament(&mut c.g, w * 0.5, oy, 260.0, alpha(BRASS, 0.8));
            let name = data::venue_name(self.venue);
            c.g.text(&name, w * 0.5, fy + fh + ny, TextOpts::title(ns));
            let blurb = data::venue_blurb(self.venue);
            let lines = c.g.wrap(blurb, 22.0, Style::Italic, if short { 900.0 } else { 760.0 });
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, w * 0.5, fy + fh + by + i as f32 * 30.0, TextOpts::body(22.0, TEXT_DIM).style(Style::Italic).center());
            }
            c.g.pop();
        }
        if self.t > 1.2 {
            let ok = tr("continue");
            if widgets::button(c, "venue-ok", if short { Rect::new(w * 0.5 - 140.0, h - 80.0, 280.0, 62.0) } else { Rect::new(w * 0.5 - 140.0, h - 112.0, 280.0, 70.0) }, Btn::new(ok).brass().size(24.0)) || c.ui.back_pressed() {
                return false;
            }
        }
        true
    }
}
