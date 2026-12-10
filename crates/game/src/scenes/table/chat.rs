//! Online chat (message log, quick phrases, typed messages with emoji, per-player mute) and
//! the instant rematch offer shown with the results.

use macroquad::prelude::*;

use escova_core::protocol::{CHAT_MAX, RematchOffer};

use super::Table;
use crate::app::Ctx;
use crate::data::CHAT;
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::ui::widgets::{self, BtnStyle};
use crate::ui::anim::out_cubic;
use crate::ui::hid;
use crate::assets::Art;
use escova_art::Icon;

/// Messages kept in the log.
const LOG_MAX: usize = 60;
/// Seconds between two messages sent (the server allows one every 1.5 s).
const SEND_COOL: f32 = 1.6;
const FIELD: &str = "chat-in";

/// A line of the chat log.
#[derive(Clone, Debug)]
pub(crate) struct ChatLine {
    pub seat: usize,
    pub text: String,
}

/// Chat state of an online table.
#[derive(Default)]
pub(crate) struct ChatState {
    pub log: Vec<ChatLine>,
    /// Messages from others received while the panel was closed.
    pub unread: u32,
    /// Seats whose messages are hidden.
    pub muted: Vec<usize>,
    pub draft: String,
    /// The emoji grid replaces the quick phrases.
    pub emoji: bool,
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
    // ───────────── chat log ─────────────

    /// Adds a message to the online log (ignores muted seats and offline tables).
    pub(super) fn log_chat(&mut self, seat: usize, text: String) {
        if !self.is_online() || self.chat.muted.contains(&seat) || (self.mute_chat && seat != self.me) {
            return;
        }
        if seat != self.me && self.chat_open <= 0.0 {
            self.chat.unread += 1;
        }
        self.chat.log.push(ChatLine { seat, text });
        if self.chat.log.len() > LOG_MAX {
            self.chat.log.remove(0);
        }
    }

    /// A seat's messages are hidden (pause-menu mute or muted from the panel).
    pub(super) fn is_muted(&self, seat: usize) -> bool {
        seat != self.me && (self.mute_chat || self.chat.muted.contains(&seat))
    }

    /// Sends a quick phrase: bubble, log and server.
    pub(super) fn send_phrase(&mut self, c: &mut Ctx, id: u16) {
        self.chat_cool = 2.5;
        self.show_chat(c, self.me, id);
        self.log_chat(self.me, tr(CHAT[id as usize % CHAT.len()]).to_string());
        self.driver.chat(c, id);
    }

    /// Sends the typed message. Returns false when it must wait (rate limit).
    fn send_draft(&mut self, c: &mut Ctx) -> bool {
        if self.chat_cool > 0.0 {
            return false;
        }
        let draft = std::mem::take(&mut self.chat.draft);
        if let Some(text) = self.driver.say(c, &draft) {
            self.chat_cool = SEND_COOL;
            self.say(c, self.me, text.clone());
            self.log_chat(self.me, text);
        }
        true
    }

    // ───────────── online chat panel ─────────────

    /// The full chat of an online table, above the chat button.
    pub(super) fn draw_chat_panel(&mut self, c: &mut Ctx) {
        let first = self.chat_open <= 0.01;
        self.chat_open += c.g.dt;
        self.chat.unread = 0;
        let t = self.chat_open;
        let w = c.g.w;
        let b = self.chat_button_pos(w);
        let pad = 14.0;
        let pw = 452.0;
        let inner = pw - pad * 2.0;
        let (head_h, log_h, pick_h, in_h, gap) = (34.0, 156.0, 146.0, 46.0, 10.0);
        let ph = pad + head_h + log_h + gap + pick_h + gap + in_h + pad;
        let x0 = (b.x - 40.0).max(super::view::FELT_IN + 10.0);
        let y0 = (b.y - 32.0 - ph).max(8.0);
        let area = Rect::new(x0, y0, pw, ph);
        if first {
            widgets::refocus_field(c, FIELD);
        }

        c.ui.push_layer();
        c.g.push_alpha(out_cubic(t / 0.2));
        c.g.push_offset(0.0, (1.0 - out_cubic(t / 0.25)) * 10.0);
        widgets::panel(&mut c.g, area);

        // header: title and a mute toggle per player
        let hy = y0 + pad + head_h * 0.5 - 2.0;
        c.g.text(&upper(tr("chat_title")), x0 + pad + 2.0, hy, TextOpts::label(17.0).left().color(BRASS_HI));
        let others: Vec<usize> = (0..self.n()).filter(|&s| s != self.me).collect();
        let chip_gap = 6.0;
        let room = inner - 76.0;
        let chip_w = ((room - chip_gap * (others.len().max(1) - 1) as f32) / others.len().max(1) as f32).min(132.0);
        let mut cx = x0 + pw - pad - (chip_w + chip_gap) * others.len() as f32 + chip_gap;
        let mut toggled = None;
        for &s in &others {
            let r = Rect::new(cx, hy - 14.0, chip_w, 28.0);
            let muted = self.chat.muted.contains(&s);
            let resp = widgets::pressable_begin(c, hid(&("chat-mute", s)), r, true);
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

        // the log, newest at the bottom
        let ly = y0 + pad + head_h;
        let log = Rect::new(x0 + pad, ly, inner, log_h);
        c.g.rrect(log.x, log.y, log.w, log.h, 6.0, hexa(0x000000, 0.3));
        c.g.stroke(log.x, log.y, log.w, log.h, 6.0, 1.0, alpha(BRASS, 0.25));
        let fs = 16.0;
        let lh = 21.0;
        if self.chat.log.is_empty() {
            c.g.text(tr("chat_empty"), log.x + log.w * 0.5, log.y + log.h * 0.5, TextOpts::body(15.0, TEXT_DIM).style(Style::Italic).center());
        } else {
            let mut y = log.y + log.h - 10.0 - lh * 0.5;
            let top = log.y + 8.0 + lh * 0.5;
            'lines: for l in self.chat.log.iter().rev() {
                let name = if l.seat == self.me { tr("you").to_string() } else { self.seats.get(l.seat).map(|x| x.name.clone()).unwrap_or_default() };
                let name = format!("{name}: ");
                let nw = c.g.measure(&name, fs, Style::Black).min(150.0);
                let wrapped = c.g.wrap(&l.text, fs, Style::Bold, log.w - 20.0 - nw);
                for (k, line) in wrapped.iter().enumerate().rev() {
                    if y < top {
                        break 'lines;
                    }
                    c.g.text(line, log.x + 10.0 + nw, y, TextOpts::body(fs, TEXT).left());
                    if k == 0 {
                        let col = if l.seat == self.me { BRASS_HI } else { super::team_color(self.side(l.seat) == self.my_team()) };
                        let nfs = c.g.fit(&name, fs, Style::Black, 150.0);
                        c.g.text(&name, log.x + 10.0, y, TextOpts::body(nfs, lighten(col, 0.25)).style(Style::Black).left());
                    }
                    y -= lh;
                }
                y -= 4.0;
            }
        }

        // quick phrases, or the emoji grid
        let py = ly + log_h + gap;
        let can_send = self.chat_cool <= 0.0;
        let mut phrase = None;
        let mut emoji = None;
        if self.chat.emoji {
            let cols = 8usize;
            let rows = crate::emoji::EMOJI.len().div_ceil(cols);
            let (cw, ch) = (inner / cols as f32, pick_h / rows as f32);
            for (i, (e, _)) in crate::emoji::EMOJI.iter().enumerate() {
                let r = Rect::new(x0 + pad + (i % cols) as f32 * cw, py + (i / cols) as f32 * ch, cw, ch);
                let resp = widgets::pressable_begin(c, hid(&("chat-emoji", i)), Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0), true);
                if resp.hover_t > 0.01 {
                    c.g.rrect(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0, 6.0, hexa(0xf3dfa2, resp.hover_t * 0.12));
                }
                let s = e.to_string();
                c.g.text(&s, r.x + r.w * 0.5, r.y + r.h * 0.5, TextOpts::body(26.0 + resp.hover_t * 3.0, WHITE).center().no_shadow());
                widgets::pressable_end(c);
                if resp.clicked {
                    emoji = Some(*e);
                }
            }
        } else {
            let cols = 2usize;
            let rows = CHAT.len().div_ceil(cols);
            let sg = 6.0;
            let (sw, sh) = ((inner - sg) / cols as f32, (pick_h - sg * (rows - 1) as f32) / rows as f32);
            for (i, key) in CHAT.iter().enumerate() {
                let r = Rect::new(x0 + pad + (i % cols) as f32 * (sw + sg), py + (i / cols) as f32 * (sh + sg), sw, sh);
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
        }

        // the input row: field, emoji toggle, send
        let iy = py + pick_h + gap;
        let bs = 40.0;
        let fw = inner - (bs + 8.0) * 2.0;
        let mut draft = std::mem::take(&mut self.chat.draft);
        let submit = widgets::text_field(c, FIELD, Rect::new(x0 + pad, iy, fw, in_h), &mut draft, CHAT_MAX, tr("chat_placeholder"), widgets::Accept::Chat);
        self.chat.draft = draft;
        let ex = x0 + pad + fw + 8.0 + bs * 0.5;
        let face = if self.chat.emoji { BtnStyle::Brass } else { BtnStyle::Dark };
        let emoji_toggle = widgets::icon_button(c, "chat-emoji-btn", ex, iy + in_h * 0.5, bs, Icon::Star, face);
        // the face drawn over the button's star
        let r = bs * 0.5 - 2.0;
        c.g.circle(ex, iy + in_h * 0.5, r, if self.chat.emoji { hex(0xc79a3e) } else { hex(0x2a2320) });
        c.g.text("\u{1f600}", ex, iy + in_h * 0.5, TextOpts::body(22.0, WHITE).center().no_shadow());
        let has_text = !self.chat.draft.trim().is_empty();
        let sx = ex + bs + 8.0;
        let send_style = if has_text && can_send { BtnStyle::Brass } else { BtnStyle::Dark };
        let send = widgets::icon_button(c, "chat-send", sx, iy + in_h * 0.5, bs, Icon::ArrowRight, send_style);
        if !can_send && has_text {
            // a ring that fills while the rate limit runs out
            let k = 1.0 - self.chat_cool / SEND_COOL;
            let a0 = -std::f32::consts::FRAC_PI_2;
            c.g.arc(sx, iy + in_h * 0.5, bs * 0.5 + 3.0, 2.0, a0, a0 + k * std::f32::consts::TAU, alpha(BRASS_HI, 0.8));
        }

        c.g.pop();
        c.g.pop();
        let outside = c.ui.inp.pressed && !area.contains(c.ui.inp.mouse) && !self.chat_button_rect(w).contains(c.ui.inp.mouse);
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
        if emoji_toggle {
            self.chat.emoji = !self.chat.emoji;
            widgets::refocus_field(c, FIELD);
        }
        if let Some(e) = emoji {
            if self.chat.draft.chars().count() < CHAT_MAX {
                self.chat.draft.push(e);
            }
            widgets::refocus_field(c, FIELD);
        }
        if let Some(id) = phrase {
            self.chat_open = 0.0;
            self.send_phrase(c, id);
        } else if (submit || send) && has_text {
            self.send_draft(c);
            widgets::refocus_field(c, FIELD);
        } else if submit && t > 0.15 {
            // Enter on an empty field closes the chat
            self.chat_open = 0.0;
        } else if outside || back {
            self.chat_open = 0.0;
        }
        if self.chat_open <= 0.0 {
            self.chat.emoji = false;
            c.ui.focus(0);
        }
    }

    /// The chat button's hit area (clicks there toggle the panel, not close it as outside).
    fn chat_button_rect(&self, w: f32) -> Rect {
        let p = self.chat_button_pos(w);
        Rect::new(p.x - 22.0, p.y - 22.0, 44.0, 44.0)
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
                self.log_chat(rival, "Ciao! Buona fortuna \u{1f340}".into());
                self.log_chat(self.me, tr("chat_luck").into());
                self.log_chat(rival, "Che escova! \u{1f62e}\u{1f525}".into());
                self.log_chat(self.me, tr("chat_thanks").into());
                self.log_chat(rival, "Rivincita dopo? \u{1f609}".into());
                self.say(c, rival, "Rivincita dopo? \u{1f609}".into());
                self.chat.draft = "Claro! \u{1f44d}".into();
                self.chat.unread = 0;
                self.chat_open = 0.001;
            }
            "rematch" => {
                self.finish(c, true, [16, 9], false);
                self.rematch_offer(RematchOffer { accepted: vec![(self.me + 1) % self.n()], ms: 24_000 });
            }
            _ => {}
        }
    }
}

fn upper(s: &str) -> String {
    crate::i18n::up(s)
}
