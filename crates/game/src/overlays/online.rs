//! Online play: the mode chooser, matchmaking (with the "waking the server" state of the
//! free host), the versus intro and private rooms.

use escova_art::Icon;
use escova_core::engine::MatchConfig;
use escova_core::protocol::{clean_room_code, ErrorCode, QueueMode, SeatInfo, ROOM_CODE_LEN};
use escova_core::ranking::League;
use escova_sound::Sfx;
use macroquad::prelude::*;

use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::data;
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::online::{error_text, MatchMsg, Status};
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, ToastKind};

use super::Overlay;

/// Connection status shared by the online screens. Returns true while not connected.
pub fn connection_status(c: &mut Ctx, cx: f32, y: f32) -> bool {
    match c.online.status {
        Status::Connecting | Status::LoggingIn => {
            spinner(&mut c.g, cx, y, 22.0, BRASS);
            if c.online.waking() {
                let secs = c.online.connecting_for as u32;
                c.g.text(tr("waking_server"), cx, y + 54.0, TextOpts::title(28.0));
                let lines = c.g.wrap(tr("waking_server_hint"), 19.0, Style::Regular, 560.0);
                for (i, l) in lines.iter().enumerate() {
                    c.g.text(l, cx, y + 92.0 + i as f32 * 26.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).center());
                }
                // the free host takes up to about a minute to wake up
                let t = (secs as f32 / 60.0).min(0.95);
                widgets::bar_brass(&mut c.g, Rect::new(cx - 200.0, y + 108.0 + lines.len() as f32 * 26.0, 400.0, 12.0), t);
            } else {
                c.g.text(tr("connecting"), cx, y + 54.0, TextOpts::title(28.0));
            }
            true
        }
        Status::Failed | Status::Offline if c.online.version_mismatch => {
            // the server no longer takes this version: say so, and where to update
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Refresh), cx, y, 52.0, BRASS);
            c.g.text(tr("err_version"), cx, y + 54.0, TextOpts::title(26.0));
            let lines = c.g.wrap(tr("err_version_hint"), 19.0, Style::Regular, 560.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, cx, y + 90.0 + i as f32 * 26.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).center());
            }
            let by = y + 120.0 + lines.len() as f32 * 26.0;
            if widgets::button(c, "update-game", Rect::new(cx - 130.0, by, 260.0, 56.0), Btn::new(tr("update_game")).brass().icon(Icon::Refresh)) {
                crate::update::open_update_page();
            }
            true
        }
        Status::Failed | Status::Offline => {
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::WifiOff), cx, y, 56.0, TEXT_DIM);
            c.g.text(tr("offline_error"), cx, y + 54.0, TextOpts::title(26.0));
            c.g.text(tr("retrying"), cx, y + 88.0, TextOpts::body(19.0, TEXT_DIM).center());
            true
        }
        Status::Online => false,
    }
}

fn show_errors(c: &mut Ctx) {
    while let Some(e) = c.online.take_error() {
        c.toast(error_text(e), ToastKind::Bad);
    }
}

pub(super) fn match_waiting(c: &Ctx) -> Option<(usize, Vec<SeatInfo>)> {
    c.online.inbox.iter().find_map(|m| match m {
        MatchMsg::Start { seat, seats, .. } | MatchMsg::Resume { seat, seats, .. } => Some((*seat, seats.clone())),
        _ => None,
    })
}

/// One side of the versus intro.
fn vs_player(c: &mut Ctx, s: &SeatInfo, cx: f32, cy: f32, size: f32) {
    widgets::avatar(c, cx, cy, size, &s.look, true);
    let fs = c.g.fit(&s.name, 30.0, Style::Black, 340.0);
    c.g.text(&s.name, cx, cy + size * 0.64, TextOpts::label(fs).center());
    let y = cy + size * 0.64 + 40.0;
    // flag, league emblem and rating in one centred line
    let rw = c.g.measure(&widgets::fmt_num(s.trophies as i64), 22.0, Style::Black) + 22.0 * 1.4;
    let fw = if s.country.is_empty() { 0.0 } else { 46.0 };
    let lw = 44.0;
    let x0 = cx - (rw + fw + lw) * 0.5;
    if !s.country.is_empty() {
        widgets::flag(c, &s.country, x0 + 16.0, y, 20.0);
    }
    c.art.draw(&mut c.g, Art::League(League::of(s.trophies).tier.index() as u8), x0 + fw + 18.0, y, 38.0, WHITE);
    widgets::rating(c, x0 + fw + lw, y, s.trophies, 22.0, false);
}

/// The versus intro shown when a match is found. Returns true when finished.
pub(super) fn draw_vs(c: &mut Ctx, t: f32, me: usize, seats: &[SeatInfo]) -> bool {
    let (w, h) = (c.g.w, c.g.h);
    let a = out_cubic(t / 0.3);
    c.g.push_alpha(a);
    c.g.backdrop(hex(0x2a2019), hex(0x0d0a08), hexa(0xffffff, 0.05));
    c.g.pop();
    let n = seats.len();
    let side = |i: usize| escova_core::rules::side_of(i, n);
    let my_team = side(me);
    let mut ours: Vec<&SeatInfo> = vec![&seats[me]];
    ours.extend((0..n).filter(|&i| i != me && side(i) == my_team).map(|i| &seats[i]));
    let theirs: Vec<&SeatInfo> = (0..n).filter(|&i| side(i) != my_team).map(|i| &seats[i]).collect();
    let slide = out_cubic((t - 0.1) / 0.6);
    let size = if n >= 3 { 160.0 } else { 220.0 };
    c.g.push_alpha(slide.clamp(0.0, 1.0));
    for (i, s) in ours.iter().enumerate() {
        let cy = if ours.len() == 1 { h * 0.44 } else { h * 0.25 + i as f32 * h * 0.4 };
        vs_player(c, s, w * 0.26 - (1.0 - slide) * 80.0, cy, size);
    }
    for (i, s) in theirs.iter().enumerate() {
        let cy = if theirs.len() == 1 { h * 0.44 } else { h * 0.25 + i as f32 * h * 0.4 };
        vs_player(c, s, w * 0.74 + (1.0 - slide) * 80.0, cy, size);
    }
    c.g.pop();
    let vk = out_cubic((t - 0.45) / 0.4);
    if vk > 0.0 {
        c.g.push_alpha(vk);
        c.g.rrect(w * 0.5 - 0.5, h * 0.18, 1.0, h * 0.22, 0.5, Fill::v(alpha(BRASS, 0.0), alpha(BRASS, 0.6)));
        c.g.rrect(w * 0.5 - 0.5, h * 0.6, 1.0, h * 0.22, 0.5, Fill::v(alpha(BRASS, 0.6), alpha(BRASS, 0.0)));
        c.g.text("vs", w * 0.5, h * 0.49, TextOpts::title(84.0).style(Style::Italic).color(BRASS_HI));
        c.g.pop();
    }
    t > 2.2
}

// ───────────────────────── mode chooser ─────────────────────────

pub struct OnlineMenu {
    t: f32,
}

impl OnlineMenu {
    pub fn new(c: &mut Ctx) -> OnlineMenu {
        c.online.ensure(&c.save);
        OnlineMenu { t: 0.0 }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        show_errors(c);
        // a phone's short screen: as wide as it allows, lower, the tiles tighter
        let short = c.g.compact();
        let (w, h) = if short { ((c.g.w - 60.0).clamp(1000.0, 1440.0), 592.0) } else { (1440.0, 690.0) };
        let (r, close) = widgets::modal(c, "online", w, h, tr("play_online"), self.t);
        widgets::modal_begin(c, self.t);
        // my standing
        let rating = c.save.online.trophies;
        let league = League::of(rating);
        let lx = r.x + 60.0;
        let label = data::league_label(league);
        let lw = c.g.measure(&label, 24.0, Style::Display).max(140.0);
        let badge = Rect::new(r.x + 6.0, r.y - 4.0, 52.0 + 52.0 + lw + 50.0, 76.0);
        let resp = widgets::pressable_begin(c, hid("online-leagues"), badge, true);
        c.g.rrect(badge.x, badge.y, badge.w, badge.h, 12.0, hexa(0xf3dfa2, resp.hover_t * 0.06));
        c.g.stroke(badge.x, badge.y, badge.w, badge.h, 12.0, 1.0, alpha(BRASS, resp.hover_t * 0.5));
        c.art.draw(&mut c.g, Art::League(league.tier.index() as u8), lx, r.y + 34.0, 76.0, WHITE);
        c.g.text(&label, lx + 52.0, r.y + 20.0, TextOpts::title(24.0).left());
        widgets::rating(c, lx + 52.0, r.y + 52.0, rating, 20.0, false);
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), badge.x + badge.w - 22.0, r.y + 34.0, 16.0, alpha(BRASS_HI, 0.5 + resp.hover_t * 0.5));
        widgets::pressable_end(c);
        if resp.clicked {
            c.push(Overlay::leagues());
        }
        if widgets::online_pill_button(c, "online-menu", r.x + r.w, r.y + 34.0, Align::Right) {
            c.push(Overlay::players());
        }
        // the three ways to play
        let modes: [(&str, &str, Icon); 5] = [
            ("ranked", "ranked_desc", Icon::Laurel),
            ("online_arena", "arena_desc", Icon::Hourglass),
            ("duo", "duo_desc", Icon::Users),
            ("trio", "trio_desc", Icon::Handshake),
            ("private_room", "private_room_desc", Icon::Key),
        ];
        let gap = if short { 14.0 } else { 20.0 };
        let cw = (r.w - gap * 4.0) / 5.0;
        // card top, icon, name, ornament, description (top, size, step), button height
        let (top, iy, ir, ny, oy, dy, ds, dstep, bh) =
            if short { (84.0, 66.0, 42.0, 140.0, 166.0, 194.0, 17.0, 22.0, 52.0) } else { (96.0, 90.0, 52.0, 182.0, 212.0, 246.0, 18.0, 25.0, 58.0) };
        // the Arena tile tells whether an event is on
        let now = c.online.arena_now();
        let (start, end) = escova_core::protocol::arena_event(now);
        let arena_open = now < end;
        let mut pick = None;
        for (i, (name, desc, icon)) in modes.iter().enumerate() {
            let card = Rect::new(r.x + i as f32 * (cw + gap), r.y + top, cw, r.h - top - 14.0);
            let resp = widgets::pressable_begin(c, hid(&("online-mode", i)), card, true);
            widgets::tile(&mut c.g, card, BRASS, resp.hover_t);
            let cx = card.x + card.w * 0.5;
            c.g.circle(cx, card.y + iy, ir, hexa(0x000000, 0.25));
            c.g.ring(cx, card.y + iy, ir, 1.2, alpha(BRASS, 0.6));
            c.g.ring(cx, card.y + iy, ir - 6.0, 0.8, alpha(BRASS, 0.25));
            c.art.draw_fit(&mut c.g, Art::Icon(*icon), cx, card.y + iy, ir - 2.0, BRASS_HI);
            let fs = if short { c.g.fit(tr(name), 26.0, Style::Display, card.w - 20.0) } else { 28.0 };
            c.g.text(tr(name), cx, card.y + ny, TextOpts::title(fs));
            widgets::ornament(&mut c.g, cx, card.y + oy, 120.0, alpha(BRASS, 0.6));
            let lines = c.g.wrap(tr(desc), ds, Style::Regular, card.w - if short { 28.0 } else { 44.0 });
            for (k, l) in lines.iter().enumerate() {
                c.g.text(l, cx, card.y + dy + k as f32 * dstep, TextOpts::body(ds, TEXT_DIM).style(Style::Regular).center());
            }
            if i == 1 {
                let (txt, col) = if arena_open {
                    (trf("arena_ends_short", &[&widgets::fmt_dur((end - now) as i64)]), BRASS_HI)
                } else {
                    (trf("arena_next_short", &[&widgets::fmt_dur((start + escova_core::protocol::ARENA_EVERY - now) as i64)]), TEXT_DIM)
                };
                let fs = c.g.fit(&txt, 16.0, Style::Bold, card.w - 30.0);
                c.g.text(&txt, cx, card.y + card.h - bh - if short { 40.0 } else { 46.0 }, TextOpts::body(fs, col).center());
            }
            let label = if i == 4 { tr("open_room") } else if i == 1 { tr("arena_enter") } else { tr("find_match") };
            let inset = if short { 16.0 } else { 26.0 };
            let br = Rect::new(card.x + inset, card.y + card.h - bh - 22.0 + if short { 6.0 } else { 0.0 }, card.w - inset * 2.0, bh);
            widgets::draw_button_body(&mut c.g, br, if i == 0 { BtnStyle::Brass } else { BtnStyle::Dark }, resp.press_t, resp.hover_t);
            let tc = if i == 0 { BtnStyle::Brass.text_color() } else { TEXT };
            // a narrow tile (a phone's 16:9 screen) shrinks its label to fit
            let o = TextOpts::caps(17.0, tc);
            let fs = if short { c.g.fit_o(label, &o, br.w - 20.0) } else { 17.0 };
            c.g.text(label, br.x + br.w * 0.5, br.y + br.h * 0.5, TextOpts { size: fs, ..o });
            widgets::pressable_end(c);
            if resp.clicked {
                pick = Some(i);
            }
        }
        widgets::modal_end(c);
        match pick {
            Some(0) => {
                let s = Search::new(c, QueueMode::Ranked);
                c.push(Overlay::Search(Box::new(s)));
                false
            }
            Some(1) => {
                let v = super::ArenaView::new(c);
                c.push(Overlay::Arena(Box::new(v)));
                false
            }
            Some(i @ (2 | 3)) => {
                let s = Search::new(c, if i == 2 { QueueMode::Duo } else { QueueMode::Trio });
                c.push(Overlay::Search(Box::new(s)));
                false
            }
            Some(_) => {
                let v = RoomView::new(c);
                c.push(Overlay::Room(Box::new(v)));
                false
            }
            None => !close,
        }
    }
}

// ───────────────────────── matchmaking ─────────────────────────

pub struct Search {
    t: f32,
    mode: QueueMode,
    found: Option<(f32, usize, Vec<SeatInfo>)>,
}

impl Search {
    pub fn new(c: &mut Ctx, mode: QueueMode) -> Search {
        c.online.queue(&c.save, mode);
        Search { t: 0.0, mode, found: None }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        let dt = c.g.dt;
        self.t += dt;
        let mut shut = false;
        while let Some(e) = c.online.take_error() {
            // the Arena closed before a match was found
            shut |= e == ErrorCode::ArenaClosed;
            c.toast(error_text(e), ToastKind::Bad);
        }
        if shut && self.found.is_none() {
            c.online.cancel_pending();
            return false;
        }
        if let Some((ft, me, seats)) = &mut self.found {
            *ft += dt;
            let (t, me, seats) = (*ft, *me, seats.clone());
            if draw_vs(c, t, me, &seats) {
                c.go(Go::Online);
                return false;
            }
            return true;
        }
        if let Some((me, seats)) = match_waiting(c) {
            c.sfx(Sfx::MatchFound);
            self.found = Some((0.0, me, seats));
            return true;
        }
        let title = match self.mode {
            QueueMode::Ranked => tr("ranked"),
            QueueMode::Duo => tr("duo"),
            QueueMode::Trio => tr("trio"),
            QueueMode::Arena => tr("online_arena"),
        };
        let (r, close) = widgets::modal(c, "search", 820.0, 560.0, title, self.t);
        widgets::modal_begin(c, self.t);
        let cx = r.x + r.w * 0.5;
        let cy = r.y + 150.0;
        if !connection_status(c, cx, cy - 30.0) {
            // my portrait facing an empty seat that slowly turns
            let look = c.save.look();
            widgets::avatar(c, cx - 160.0, cy, 150.0, &look, true);
            c.g.text("vs", cx, cy, TextOpts::title(48.0).style(Style::Italic).color(BRASS_HI));
            let spin = self.t * 2.2;
            c.g.circle(cx + 160.0, cy, 58.0, Fill::v(hex(0x2e2620), hex(0x18130f)));
            c.g.ring(cx + 160.0, cy, 58.0, 1.2, alpha(BRASS, 0.5));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::User), cx + 160.0, cy, 56.0, alpha(TEXT_DIM, 0.6));
            c.g.arc(cx + 160.0, cy, 68.0, 2.0, spin, spin + 1.4, BRASS);
            c.g.arc(cx + 160.0, cy, 68.0, 2.0, spin + std::f32::consts::PI, spin + std::f32::consts::PI + 1.4, alpha(BRASS, 0.5));
            let secs = c.online.queued_for as i64;
            c.g.text(tr("searching"), cx, cy + 128.0, TextOpts::title(30.0));
            c.g.text(&format!("{}:{:02}", secs / 60, secs % 60), cx, cy + 166.0, TextOpts::label(22.0).color(TEXT_DIM));
        }
        widgets::online_pill(c, cx, r.y + r.h - 106.0, Align::Center);
        let stop = widgets::button(c, "search-cancel", Rect::new(cx - 120.0, r.y + r.h - 64.0, 240.0, 64.0), Btn::new(tr("cancel")).wine().size(20.0));
        widgets::modal_end(c);
        if close || stop {
            c.online.cancel_queue();
            c.online.cancel_pending();
            return false;
        }
        true
    }
}

// ───────────────────────── private rooms ─────────────────────────

pub struct RoomView {
    t: f32,
    code: String,
    players: usize,
    /// Cards per player (2 vs 2 only): 3, 9 or 10.
    hand: usize,
    /// Waiting for the server to create / join.
    waiting: bool,
    found: Option<(f32, usize, Vec<SeatInfo>)>,
    /// A table on the local network: closing the room ends the session with it.
    lan: bool,
}


impl RoomView {
    pub fn new(c: &mut Ctx) -> RoomView {
        c.online.ensure(&c.save);
        let lan = c.online.is_lan();
        RoomView { t: 0.0, code: String::new(), players: 2, hand: 3, waiting: false, found: None, lan }
    }

    /// The room of a table on the local network, just asked for (opened or joined).
    pub fn lan(c: &mut Ctx) -> RoomView {
        RoomView { waiting: true, ..RoomView::new(c) }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        let dt = c.g.dt;
        self.t += dt;
        while let Some(e) = c.online.take_error() {
            self.waiting = false;
            c.toast(error_text(e), ToastKind::Bad);
        }
        if let Some((ft, me, seats)) = &mut self.found {
            *ft += dt;
            let (t, me, seats) = (*ft, *me, seats.clone());
            if draw_vs(c, t, me, &seats) {
                c.go(Go::Online);
                return false;
            }
            return true;
        }
        if let Some((me, seats)) = match_waiting(c) {
            c.sfx(Sfx::MatchFound);
            self.found = Some((0.0, me, seats));
            return true;
        }
        if c.online.room.is_some() {
            self.waiting = false;
        }
        // the table on the local network was left (or lost): nothing more to show
        if self.lan && (!c.online.is_lan() || (c.online.room.is_none() && !self.waiting && !c.online.has_pending() && c.online.is_online())) {
            crate::lan::leave(c);
            return false;
        }
        let title = if self.lan { tr("lan_table") } else { tr("private_room") };
        let (r, close) = widgets::modal(c, "room", 1060.0, widgets::on_phone(c, 660.0, 600.0), title, self.t);
        widgets::modal_begin(c, self.t);
        let mut leave = close;
        if c.online.room.is_some() {
            if self.room(c, r) {
                c.online.leave_room();
                leave = self.lan;
            }
        } else if self.waiting || c.online.has_pending() || c.online.status != Status::Online {
            if !connection_status(c, r.x + r.w * 0.5, r.y + r.h * 0.34) {
                spinner(&mut c.g, r.x + r.w * 0.5, r.y + r.h * 0.4, 24.0, BRASS);
            }
            if widgets::button(c, "room-cancel", Rect::new(r.x + r.w * 0.5 - 120.0, r.y + r.h - 64.0, 240.0, 64.0), Btn::new(tr("cancel")).wine().size(20.0)) {
                c.online.cancel_pending();
                self.waiting = false;
                leave = true;
            }
        } else {
            self.lobby(c, r);
        }
        widgets::modal_end(c);
        if leave {
            c.online.leave_room();
            c.online.cancel_pending();
            if self.lan {
                crate::lan::leave(c);
            }
            return false;
        }
        true
    }

    fn lobby(&mut self, c: &mut Ctx, r: Rect) {
        let gap = 28.0;
        let half = (r.w - gap) * 0.5;
        let a = Rect::new(r.x, r.y + 10.0, half, r.h - 10.0);
        let b = Rect::new(r.x + half + gap, r.y + 10.0, half, r.h - 10.0);
        widgets::well(&mut c.g, a, 12.0);
        widgets::well(&mut c.g, b, 12.0);
        // create
        let cx = a.x + a.w * 0.5;
        c.g.text(tr("create_room"), cx, a.y + 38.0, TextOpts::title(28.0));
        let ix = a.x + 28.0;
        let iw = a.w - 56.0;
        widgets::section(c, ix, a.y + 92.0, tr("players"), iw);
        let pl = [tr("mode_1v1"), tr("mode_1v1v1"), tr("mode_2v2")];
        let pi = self.players.clamp(2, 4) - 2;
        if let Some(i) = widgets::segmented(c, "room-players", Rect::new(ix, a.y + 112.0, iw, 50.0), &pl, pi) {
            self.players = [2, 3, 4][i];
        }
        widgets::section(c, ix, a.y + 184.0, tr("cards_each"), iw);
        if let Some(h) = crate::overlays::hand_choice(c, "room-hand", Rect::new(ix, a.y + 204.0, iw, 50.0), self.players, self.hand) {
            self.hand = h;
        }
        let goal = crate::i18n::trn("to_points", escova_core::engine::TARGET as u64, &[&escova_core::engine::TARGET]);
        c.g.text(&goal, cx, a.y + 282.0, TextOpts::body(15.0, TEXT_FAINT).style(Style::Italic).center());
        if widgets::button(c, "room-create", Rect::new(cx - 130.0, a.y + a.h - 84.0, 260.0, 64.0), Btn::new(tr("create")).brass().icon(Icon::Plus).size(20.0)) {
            let cfg = MatchConfig { players: self.players, target: escova_core::engine::TARGET, sevens: false, hand_size: self.hand }.sanitized();
            c.online.create_room(&c.save, cfg);
            self.waiting = true;
        }
        // join
        let cx = b.x + b.w * 0.5;
        c.g.text(tr("join_room"), cx, b.y + 38.0, TextOpts::title(28.0));
        let lines = c.g.wrap(tr("join_hint"), 19.0, Style::Regular, b.w - 70.0);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, cx, b.y + 92.0 + i as f32 * 26.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).center());
        }
        let fr = Rect::new(b.x + 60.0, b.y + 190.0, b.w - 120.0, 76.0);
        let submit = widgets::text_field(c, "room-code", fr, &mut self.code, ROOM_CODE_LEN, "ABCDE", widgets::Accept::Code);
        self.code = self.code.to_uppercase();
        let valid = clean_room_code(&self.code);
        let go = widgets::button(c, "room-join", Rect::new(cx - 130.0, b.y + b.h - 84.0, 260.0, 64.0), Btn::new(tr("join")).felt().icon(Icon::ArrowRight).enabled(valid.is_some()).size(20.0));
        if (go || (submit && valid.is_some()))
            && let Some(code) = valid {
                c.online.join_room(&c.save, code);
                self.waiting = true;
            }
    }

    /// Inside a room. Returns true to leave it.
    fn room(&mut self, c: &mut Ctx, r: Rect) -> bool {
        let Some(room) = c.online.room.clone() else { return false };
        let cx = r.x + r.w * 0.5;
        let host = room.host == room.you;
        // what the others need to sit down: the code, or on the local network the address
        // of the table (found on its own by the games on the same network)
        let (label, share) = if self.lan {
            (tr("lan_address"), c.lan.as_ref().and_then(|l| l.address()).unwrap_or_else(|| "—".into()))
        } else {
            (tr("room_code"), room.code.chars().map(|ch| format!("{ch} ")).collect::<String>().trim_end().to_string())
        };
        c.g.text(&up(label), cx, r.y + 14.0, TextOpts::caps(14.0, BRASS));
        let cw = 340.0;
        widgets::sheet(&mut c.g, Rect::new(cx - cw * 0.5, r.y + 32.0, cw, 76.0), 8.0);
        let fs = c.g.fit(&share, 42.0, Style::Display, cw - 110.0);
        c.g.text(&share, cx - 22.0, r.y + 70.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        if widgets::icon_button(c, "room-copy", cx + cw * 0.5 - 36.0, r.y + 70.0, 46.0, Icon::Copy, BtnStyle::Dark) {
            crate::clipboard::set(if self.lan { share.as_str() } else { room.code.as_str() });
            c.toast(tr("copied"), ToastKind::Good);
        }
        let cfg = room.cfg;
        let line = if cfg.hand_size == 3 { crate::data::players_label(cfg.players).to_string() } else { format!("{}  ·  {}", crate::data::players_label(cfg.players), trf("cards_each_n", &[&cfg.hand_size])) };
        c.g.text(&line, cx, r.y + 136.0, TextOpts::body(19.0, TEXT_DIM).center());
        // seats, two teams facing each other
        let n = room.seats.len();
        let sw = 210.0;
        for (i, s) in room.seats.iter().enumerate() {
            let team = escova_core::rules::side_of(i, n);
            let x = if n == 3 {
                cx - sw * 1.5 + sw * i as f32
            } else {
                let k = i / 2;
                let per = n / 2;
                if team == 0 { cx - 60.0 - sw * (per - k) as f32 } else { cx + 60.0 + sw * k as f32 }
            };
            let tile = Rect::new(x + 8.0, r.y + 170.0, sw - 16.0, 250.0);
            let accent = if team == escova_core::rules::side_of(room.you, n) { TEAM_US } else { TEAM_THEM };
            widgets::tile(&mut c.g, tile, accent, 0.0);
            let tcx = tile.x + tile.w * 0.5;
            match s {
                Some(si) => {
                    widgets::avatar(c, tcx, tile.y + 88.0, 124.0, &si.look, true);
                    // no leagues on the local network
                    if !si.bot && !self.lan {
                        c.art.draw(&mut c.g, Art::League(League::of(si.trophies).tier.index() as u8), tile.x + tile.w - 30.0, tile.y + 32.0, 44.0, WHITE);
                    }
                    let fs = c.g.fit(&si.name, 22.0, Style::Bold, tile.w - 20.0);
                    c.g.text(&si.name, tcx, tile.y + 176.0, TextOpts::body(fs, TEXT).style(Style::Bold).center());
                    if si.bot {
                        widgets::tag(&mut c.g, tcx, tile.y + 214.0, tr("computer"), hex(0x4a4238), 0.0);
                    } else if i == room.host {
                        widgets::tag(&mut c.g, tcx, tile.y + 214.0, tr("host"), BRASS_LO, 0.0);
                    } else if !si.country.is_empty() {
                        widgets::flag(c, &si.country, tcx, tile.y + 214.0, 20.0);
                    }
                }
                None => {
                    let pulse = 0.5 + 0.5 * (self.t * 2.4 + i as f32).sin();
                    c.g.circle(tcx, tile.y + 88.0, 50.0, hexa(0x000000, 0.25));
                    c.g.ring(tcx, tile.y + 88.0, 50.0, 1.0, alpha(BRASS, 0.2 + 0.25 * pulse));
                    c.art.draw_fit(&mut c.g, Art::Icon(Icon::User), tcx, tile.y + 88.0, 48.0, alpha(TEXT_DIM, 0.5));
                    c.g.text(tr("waiting"), tcx, tile.y + 176.0, TextOpts::body(19.0, alpha(TEXT_DIM, 0.6 + 0.4 * pulse)).style(Style::Italic).center());
                }
            }
        }
        c.g.text("vs", cx, r.y + 295.0, TextOpts::title(44.0).style(Style::Italic).color(BRASS_HI));
        // actions
        let by = r.y + r.h - 64.0;
        let leave = widgets::button(c, "room-leave", Rect::new(r.x, by, 210.0, 64.0), Btn::new(tr("leave")).wine().icon(Icon::Exit).size(19.0));
        let filled = room.seats.iter().filter(|s| s.is_some()).count();
        if host {
            let empty = filled < n;
            if widgets::button(c, "room-bot", Rect::new(cx - 125.0, by, 250.0, 64.0), Btn::new(tr("add_bot")).icon(Icon::Robot).enabled(empty).size(19.0)) {
                c.online.send(escova_core::protocol::ClientMsg::RoomAddBot);
            }
            if widgets::button(c, "room-start", Rect::new(r.x + r.w - 230.0, by, 230.0, 64.0), Btn::new(tr("start")).brass().icon(Icon::Play).enabled(filled >= 2).pulse(filled >= 2).size(20.0)) {
                c.online.send(escova_core::protocol::ClientMsg::RoomStart);
            }
        } else {
            c.g.text(tr("waiting_host"), r.x + r.w - 150.0, by + 32.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        }
        leave
    }
}
