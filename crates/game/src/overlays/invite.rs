//! Inviting a player who is online to a match of two, friendly or rated: the question of
//! which, the wait for the answer, and, on the other side, the invitation to answer.

use escova_art::Icon;
use escova_core::protocol::{OnlinePlayer, SeatInfo};
use escova_core::ranking::League;
use escova_sound::Sfx;
use macroquad::prelude::*;

use super::online::{draw_vs, match_waiting};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::scenes::Go;
use crate::ui::widgets::{self, Btn};

enum Step {
    /// Which match to ask for.
    Ask(OnlinePlayer),
    /// Waiting for the other player's answer (`c.online.invite_out`).
    Sent,
    /// An invitation to answer (`c.online.invite_in`).
    Got,
}

pub struct InviteView {
    t: f32,
    step: Step,
    /// The match that came of it: the versus intro before the table.
    found: Option<(f32, usize, Vec<SeatInfo>)>,
}

impl InviteView {
    /// Asks which match to invite `who` to.
    pub fn ask(who: OnlinePlayer) -> InviteView {
        InviteView { t: 0.0, step: Step::Ask(who), found: None }
    }

    /// Shows the invitation the player holds.
    pub fn got() -> InviteView {
        InviteView { t: 0.0, step: Step::Got, found: None }
    }

    /// Whether this is the invitation to answer.
    pub fn is_got(&self) -> bool {
        matches!(self.step, Step::Got)
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        let dt = c.g.dt;
        self.t += dt;
        if let Some((ft, me, seats)) = &mut self.found {
            *ft += dt;
            let (t, me, seats) = (*ft, *me, seats.clone());
            if draw_vs(c, t, me, &seats) {
                c.go(Go::Online);
                return false;
            }
            return true;
        }
        if !matches!(self.step, Step::Ask(_))
            && let Some((me, seats)) = match_waiting(c)
        {
            c.sfx(Sfx::MatchFound);
            self.found = Some((0.0, me, seats));
            return true;
        }
        match &self.step {
            Step::Ask(who) => {
                let who = who.clone();
                self.ask_step(c, &who)
            }
            Step::Sent => self.sent_step(c),
            Step::Got => self.got_step(c),
        }
    }

    fn ask_step(&mut self, c: &mut Ctx, who: &OnlinePlayer) -> bool {
        let (r, close) = widgets::modal(c, "invite", 640.0, widgets::on_phone(c, 500.0, 440.0), &trf("invite_title", &[&who.name]), self.t);
        widgets::modal_begin(c, self.t);
        let cx = r.x + r.w * 0.5;
        player(c, who, cx, r.y + 62.0);
        c.g.text(tr("invite_hint"), cx, r.y + 150.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).center());
        let bw = (r.w - 20.0) * 0.5;
        let by = r.y + r.h - 124.0;
        let mut pick = None;
        for (i, (key, note, ranked)) in [("invite_friendly", "invite_friendly_note", false), ("ranked", "invite_rated_note", true)].into_iter().enumerate() {
            let x = r.x + i as f32 * (bw + 20.0);
            let b = Btn::new(tr(key)).size(20.0);
            let b = if ranked { b.brass() } else { b.felt() };
            if widgets::button(c, ("invite-kind", i), Rect::new(x, by, bw, 64.0), b) {
                pick = Some(ranked);
            }
            let fs = c.g.fit(tr(note), 15.0, Style::Bold, bw - 8.0);
            c.g.text(tr(note), x + bw * 0.5, by + 88.0, TextOpts::body(fs, TEXT_FAINT).style(Style::Bold).center());
        }
        widgets::modal_end(c);
        if let Some(ranked) = pick {
            if !c.online.is_online() {
                c.toast(tr("offline_error"), crate::ui::ToastKind::Bad);
                return false;
            }
            c.online.invite(who.clone(), ranked);
            self.step = Step::Sent;
            self.t = 0.3;
        }
        !close
    }

    fn sent_step(&mut self, c: &mut Ctx) -> bool {
        // answered with a no, run out, or the connection went: the reason comes as a notice
        let Some(inv) = c.online.invite_out.clone() else { return false };
        let (r, close) = widgets::modal(c, "invite", 640.0, widgets::on_phone(c, 460.0, 420.0), tr(if inv.ranked { "ranked" } else { "invite_friendly" }), self.t);
        widgets::modal_begin(c, self.t);
        let cx = r.x + r.w * 0.5;
        player(c, &inv.who, cx, r.y + 62.0);
        spinner(&mut c.g, cx, r.y + 158.0, 18.0, BRASS);
        let s = trf("invite_waiting", &[&inv.who.name]);
        let fs = c.g.fit(&s, 21.0, Style::Bold, r.w - 20.0);
        c.g.text(&s, cx, r.y + 204.0, TextOpts::body(fs, TEXT).style(Style::Bold).center());
        let left = (inv.until - 4.0 - c.online.clock()).max(0.0).ceil() as i64;
        c.g.text(&format!("{left}s"), cx, r.y + 236.0, TextOpts::label(18.0).color(TEXT_DIM));
        let stop = widgets::button(c, "invite-cancel", Rect::new(cx - 120.0, r.y + r.h - 64.0, 240.0, 64.0), Btn::new(tr("cancel")).wine().size(20.0));
        widgets::modal_end(c);
        if close || stop {
            c.online.invite_cancel();
            return false;
        }
        true
    }

    fn got_step(&mut self, c: &mut Ctx) -> bool {
        let Some(inv) = c.online.invite_in.clone() else { return false };
        let (r, close) = widgets::modal(c, "invite", 640.0, widgets::on_phone(c, 460.0, 420.0), tr("invite_got"), self.t);
        widgets::modal_begin(c, self.t);
        let cx = r.x + r.w * 0.5;
        player(c, &inv.who, cx, r.y + 62.0);
        let s = trf(if inv.ranked { "invite_from_rated" } else { "invite_from_friendly" }, &[&inv.who.name]);
        let lines = c.g.wrap(&s, 20.0, Style::Regular, r.w - 30.0);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, cx, r.y + 150.0 + i as f32 * 27.0, TextOpts::body(20.0, TEXT).style(Style::Regular).center());
        }
        let by = r.y + r.h - 64.0;
        let mut answer = None;
        if inv.accepted {
            spinner(&mut c.g, cx, by + 28.0, 18.0, BRASS);
        } else {
            // how long is left to answer
            let left = ((inv.until - c.online.clock()) / f64::from(escova_core::protocol::INVITE_SECONDS)).clamp(0.0, 1.0) as f32;
            c.g.rrect(r.x + 40.0, by - 26.0, r.w - 80.0, 5.0, 2.5, hexa(0xffffff, 0.08));
            c.g.rrect(r.x + 40.0, by - 26.0, (r.w - 80.0) * left, 5.0, 2.5, BRASS);
            let bw = (r.w - 20.0) * 0.5;
            if widgets::button(c, "invite-no", Rect::new(r.x, by, bw, 64.0), Btn::new(tr("invite_decline")).wine().size(20.0)) {
                answer = Some(false);
            }
            if widgets::button(c, "invite-yes", Rect::new(r.x + bw + 20.0, by, bw, 64.0), Btn::new(tr("invite_accept")).felt().icon(Icon::Check).size(20.0)) {
                answer = Some(true);
            }
        }
        widgets::modal_end(c);
        if close && !inv.accepted {
            answer = Some(false);
        }
        match answer {
            Some(yes) => {
                c.online.invite_answer(yes);
                yes
            }
            None => true,
        }
    }
}

/// The other player: avatar, name and flag, league and rating, on one line around `cx`.
fn player(c: &mut Ctx, p: &OnlinePlayer, cx: f32, cy: f32) {
    let fs = c.g.fit(&p.name, 26.0, Style::Bold, 260.0);
    let nw = c.g.measure(&p.name, fs, Style::Bold);
    let flag = if p.country.is_empty() { 0.0 } else { 34.0 };
    let w = 84.0 + nw + flag + 150.0;
    let x = cx - w * 0.5;
    widgets::avatar(c, x + 36.0, cy, 72.0, &p.look, true);
    c.g.text(&p.name, x + 84.0, cy, TextOpts::body(fs, TEXT).style(Style::Bold).left());
    if !p.country.is_empty() {
        widgets::flag(c, &p.country, x + 84.0 + nw + 22.0, cy, 16.0);
    }
    let league = League::of(p.trophies);
    c.art.draw(&mut c.g, Art::League(league.tier.index() as u8), x + w - 118.0, cy, 46.0, WHITE);
    widgets::rating(c, x + w, cy, p.trophies, 20.0, true);
}
