//! Table talk: the reactions panel (emoji that pop over the portrait, and quick phrases
//! in a speech bubble), muting a player online, and the instant rematch offer shown with the
//! results. There is no typed chat.

use macroquad::prelude::*;

use escova_core::protocol::{RematchOffer, REACTIONS};

use super::Table;
use crate::app::Ctx;
use crate::data::CHAT;
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::ui::anim::out_cubic;
use crate::ui::hid;
use crate::ui::widgets;
use crate::assets::Art;
use escova_art::Icon;

/// Seconds between two things said (the server allows one every 1.5 s).
const SEND_COOL: f32 = 1.8;

/// What the players of an online table chose not to see.
#[derive(Default)]
pub(crate) struct ChatState {
    /// Seats whose phrases and reactions are hidden.
    pub muted: Vec<usize>,
}

/// The rematch offer as the results screen shows it.
#[derive(Clone, Debug)]
pub(crate) struct RematchView {
    /// Seats that agreed (computer players always do).
    pub accepted: Vec<usize>,
    /// Seconds until the offer lapses.
    pub left: f32,
    /// The local player agreed (sent before the server confirms it).
    pub mine: bool,
    /// Called off: declined, someone left or time ran out.
    pub off: bool,
}

impl RematchView {
    /// Every seat agreed: the new match is about to start.
    pub fn all_in(&self, n: usize) -> bool {
        self.accepted.len() >= n
    }

    pub fn open(&self) -> bool {
        !self.off && self.left > 0.0
    }
}

impl Table {
    /// A seat's phrases and reactions are hidden (pause-menu mute or muted from the panel).
    pub(super) fn is_muted(&self, seat: usize) -> bool {
        seat != self.me && (self.mute_chat || self.chat.muted.contains(&seat))
    }

    /// Says a quick phrase: bubble here, and to the others online.
    pub(super) fn send_phrase(&mut self, c: &mut Ctx, id: u16) {
        self.chat_cool = SEND_COOL;
        self.show_chat(c, self.me, id);
        self.driver.chat(c, id);
    }

    /// Sends a reaction: over my portrait here, and over it on the others' tables online.
    fn send_reaction(&mut self, c: &mut Ctx, r: char) {
        self.chat_cool = SEND_COOL;
        self.say(c, self.me, r.to_string());
        self.driver.react(c, r);
    }

    // ───────────── the reactions panel ─────────────

    /// The panel above the chat button: reactions on top, quick phrases below and, online,
    /// a mute switch per player. A choice is said at once and closes the panel.
    pub(super) fn draw_reactions(&mut self, c: &mut Ctx) {
        // the tap that opened the panel this frame is not also the one that closes it
        let opened_now = self.chat_open <= 0.001;
        self.chat_open += c.g.dt;
        let t = self.chat_open;
        let w = c.g.w;
        let b = self.chat_button_pos(w);
        let online = self.is_online();
        let pad = 14.0;
        let cols = 8usize;
        let cell = 54.0;
        let pw = cols as f32 * cell + pad * 2.0;
        let inner = pw - pad * 2.0;
        let rows = REACTIONS.len().div_ceil(cols);
        let (head_h, label_h, sh, sg) = (36.0, 26.0, 38.0, 6.0);
        let prow = CHAT.len().div_ceil(2);
        let phr_h = prow as f32 * sh + (prow - 1) as f32 * sg;
        let ph = pad + head_h + rows as f32 * cell + 10.0 + label_h + phr_h + pad;
        let x0 = (b.x - 40.0).max(super::view::FELT_IN + 10.0);
        let y0 = (b.y - 32.0 - ph).max(8.0);
        let area = Rect::new(x0, y0, pw, ph);
        let can_send = self.chat_cool <= 0.0;

        c.ui.push_layer();
        c.g.push_alpha(out_cubic(t / 0.2));
        c.g.push_offset(0.0, (1.0 - out_cubic(t / 0.25)) * 10.0);
        widgets::panel(&mut c.g, area);

        // header: the title and, online, a mute switch per player
        let hy = y0 + pad + head_h * 0.5 - 4.0;
        c.g.text(&crate::i18n::up(tr("reactions")), x0 + pad + 2.0, hy, TextOpts::label(17.0).left().color(BRASS_HI));
        let mut toggled = None;
        if online {
            let others: Vec<usize> = (0..self.n()).filter(|&s| s != self.me).collect();
            let chip_gap = 6.0;
            let room = inner - 130.0;
            let chip_w = ((room - chip_gap * (others.len().max(1) - 1) as f32) / others.len().max(1) as f32).min(120.0);
            let mut cx = x0 + pw - pad - (chip_w + chip_gap) * others.len() as f32 + chip_gap;
            for &s in &others {
                let r = Rect::new(cx, hy - 14.0, chip_w, 28.0);
                let muted = self.chat.muted.contains(&s);
                let resp = widgets::pressable_begin(c, hid(&("chat-mute", s)), r, true);
                crate::a11y::role(crate::a11y::Role::Switch(!muted));
                let side = self.side(s) == self.my_team();
                c.g.rrect(r.x, r.y, r.w, r.h, 14.0, hexa(0x000000, 0.28 + resp.hover_t * 0.12));
                c.g.stroke(r.x, r.y, r.w, r.h, 14.0, 1.0, alpha(super::team_color(side), if muted { 0.35 } else { 0.8 }));
                let icon = if muted { Icon::SoundOff } else { Icon::SoundOn };
                c.art.draw_fit(&mut c.g, Art::Icon(icon), r.x + 16.0, r.y + r.h * 0.5, 14.0, if muted { TEXT_DIM } else { BRASS_HI });
                let name = self.seats.get(s).map(|x| x.name.clone()).unwrap_or_default();
                let fs = c.g.fit(&name, 14.0, Style::Bold, r.w - 36.0);
                let col = if muted { TEXT_DIM } else { TEXT };
                c.g.text(&name, r.x + 28.0, r.y + r.h * 0.5, TextOpts::body(fs, col).left());
                if muted {
                    let nw = c.g.measure(&name, fs, Style::Bold);
                    c.g.rrect(r.x + 28.0, r.y + r.h * 0.5, nw, 1.2, 0.0, alpha(TEXT_DIM, 0.8));
                }
                widgets::pressable_end(c);
                if resp.clicked {
                    toggled = Some(s);
                }
                cx += chip_w + chip_gap;
            }
        }

        // the reactions: large emoji on dark discs
        let ey = y0 + pad + head_h;
        let mut react = None;
        c.g.push_alpha(if can_send { 1.0 } else { 0.5 });
        for (i, &e) in REACTIONS.iter().enumerate() {
            let r = Rect::new(x0 + pad + (i % cols) as f32 * cell, ey + (i / cols) as f32 * cell, cell, cell);
            let resp = widgets::pressable_begin(c, hid(&("react", i)), Rect::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 6.0), can_send);
            let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
            c.g.circle(cx, cy, r.w * 0.44, hexa(0x000000, 0.22 + 0.14 * resp.hover_t));
            if resp.hover_t > 0.01 {
                c.g.ring(cx, cy, r.w * 0.44, 1.2, alpha(BRASS_HI, 0.7 * resp.hover_t));
            }
            let size = 30.0 + resp.hover_t * 4.0 - resp.press_t * 3.0;
            c.g.text(&e.to_string(), cx, cy, TextOpts::body(size, WHITE).center().no_shadow());
            widgets::pressable_end(c);
            if resp.clicked {
                react = Some(e);
            }
        }
        c.g.pop();

        // the quick phrases, on paper slips
        let ly = ey + rows as f32 * cell + 10.0;
        c.g.rrect(x0 + pad, ly - 4.0, inner, 1.0, 0.0, alpha(BRASS, 0.22));
        c.g.text(&crate::i18n::up(tr("quick_phrases")), x0 + pad + 2.0, ly + label_h * 0.5 - 2.0, TextOpts::caps(13.0, BRASS).left());
        let py = ly + label_h;
        let sw = (inner - sg) / 2.0;
        let mut phrase = None;
        for (i, key) in CHAT.iter().enumerate() {
            let r = Rect::new(x0 + pad + (i % 2) as f32 * (sw + sg), py + (i / 2) as f32 * (sh + sg), sw, sh);
            let resp = widgets::pressable_begin(c, hid(&("chat-pick", i)), r, can_send);
            c.g.push_alpha(if can_send { 1.0 } else { 0.55 });
            c.g.soft_rect(r.x, r.y + 2.0, r.w, r.h, 5.0, 4.0, hexa(0x000000, 0.35));
            c.g.rrect(r.x, r.y, r.w, r.h, 5.0, Fill::v(lighten(PAPER_TOP, resp.hover_t * 0.4), mix(PAPER_BOTTOM, PAPER_TOP, resp.hover_t * 0.4)));
            c.g.stroke(r.x, r.y, r.w, r.h, 5.0, 1.0, mix(PAPER_LINE, BRASS, resp.hover_t));
            let s = tr(key);
            let fs = c.g.fit(s, 16.0, Style::Bold, r.w - 20.0);
            c.g.text(s, r.x + r.w * 0.5, r.y + r.h * 0.5, TextOpts::body(fs, TEXT_DARK).center());
            c.g.pop();
            widgets::pressable_end(c);
            if resp.clicked {
                phrase = Some(i as u16);
            }
        }
        if !can_send {
            // a thin bar that fills while the pause between two runs out
            let k = 1.0 - self.chat_cool / SEND_COOL;
            c.g.rrect(x0 + pad, y0 + ph - 8.0, inner * k, 2.0, 1.0, alpha(BRASS_HI, 0.7));
        }

        c.g.pop();
        c.g.pop();
        let on_button = self.chat_button_rect(w).contains(c.ui.inp.mouse);
        let outside = c.ui.inp.pressed && !area.contains(c.ui.inp.mouse) && !on_button;
        // the panel's layer keeps input from the button under it: a tap on it closes the panel
        let button = c.ui.inp.pressed && on_button && !opened_now;
        let back = c.ui.back_pressed();
        c.ui.pop_layer();

        if let Some(s) = toggled {
            let name = self.seats.get(s).map(|x| x.name.clone()).unwrap_or_default();
            if let Some(k) = self.chat.muted.iter().position(|&m| m == s) {
                self.chat.muted.remove(k);
                c.toast(trf("player_unmuted", &[&name]), crate::ui::ToastKind::Info);
            } else {
                self.chat.muted.push(s);
                self.chats.retain(|b| b.seat != s);
                c.toast(trf("player_muted", &[&name]), crate::ui::ToastKind::Info);
            }
        }
        if let Some(r) = react {
            self.chat_open = 0.0;
            self.send_reaction(c, r);
        } else if let Some(id) = phrase {
            self.chat_open = 0.0;
            self.send_phrase(c, id);
        } else if outside || back || button {
            self.chat_open = 0.0;
        }
    }

    /// The chat button's hit area (clicks there toggle the panel, not close it as outside),
    /// as big as the button drawn in the HUD.
    fn chat_button_rect(&self, w: f32) -> Rect {
        let p = self.chat_button_pos(w);
        let r = if crate::touch::on() { 1.25 } else { 1.0 } * 21.0 + 2.0;
        Rect::new(p.x - r, p.y - r, r * 2.0, r * 2.0)
    }

    // ───────────── rematch ─────────────

    /// A rematch offer arrived or changed.
    pub(super) fn rematch_offer(&mut self, o: RematchOffer) {
        let mine = o.accepted.contains(&self.me) || self.rematch.as_ref().is_some_and(|r| r.mine && !r.off);
        self.rematch = Some(RematchView { accepted: o.accepted, left: o.ms as f32 / 1000.0, mine, off: false });
    }

    /// The status line over the result buttons.
    pub(super) fn rematch_status(&self) -> Option<(String, Color, bool)> {
        let r = self.rematch.as_ref()?;
        if !r.open() {
            return Some((tr("rematch_off").to_string(), TEXT_DIM, false));
        }
        let n = self.n();
        let s = r.left.ceil().max(0.0) as u32;
        if r.all_in(n) {
            return Some((tr("rematch_starting").to_string(), BRASS_HI, false));
        }
        if r.mine {
            return Some((trf("rematch_waiting", &[&r.accepted.len(), &n, &s]), TEXT, false));
        }
        let keen = r.accepted.iter().copied().find(|&a| a != self.me && !self.seats.get(a).is_some_and(|x| x.bot));
        if let Some(a) = keen {
            let name = self.seats.get(a).map(|x| x.name.clone()).unwrap_or_default();
            return Some((trf("rematch_wants", &[&name, &s]), BRASS_HI, true));
        }
        Some((trf("rematch_open", &[&s]), TEXT_DIM, false))
    }
}

impl Table {
    /// Screenshots: an open chat with a few messages, or the results with a rematch offer.
    pub fn debug_show(&mut self, c: &mut Ctx, what: &str) {
        match what {
            "chat" => {
                let rival = (self.me + 1) % self.n();
                self.say(c, rival, '\u{1f525}'.to_string());
                self.show_chat(c, self.me, 1);
                self.chat_open = 0.001;
            }
            "react" => {
                let rival = (self.me + 1) % self.n();
                self.say(c, rival, '\u{1f602}'.to_string());
                self.show_chat(c, self.me, 8);
            }
            "result" => {
                // a rich win: as many lines as the results take
                self.out.escovas = 5;
                self.out.best_round_escovas = 3;
                self.out.settebello = 2;
                self.out.sevens = 5;
                self.out.cards = 48;
                self.out.coins = 12;
                self.out.primiera = 2;
                self.finish(c, true, [17, 4], false);
            }
            "rematch" => {
                self.finish(c, true, [16, 9], false);
                self.rematch_offer(RematchOffer { accepted: vec![(self.me + 1) % self.n()], ms: 24_000 });
            }
            _ => {}
        }
    }
}
