//! Who is online: the players connected right now, what each is doing, their league and
//! rating. A row opens the player's profile.

use escova_art::Icon;
use escova_core::protocol::{OnlinePlayer, Presence};
use escova_core::ranking::League;
use macroquad::prelude::*;

use super::{connection_status, InviteView, Overlay, ProfileView};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf, trn};
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, Scroll, UiSound};

/// How often the list is asked for again while it is open, in seconds.
const REFRESH: f64 = 12.0;
const ROW_H: f32 = 72.0;

pub struct PlayersView {
    t: f32,
    scroll: Scroll,
    /// The player whose "invite" was pressed.
    invite: Option<OnlinePlayer>,
}

impl PlayersView {
    pub fn new() -> PlayersView {
        PlayersView { t: 0.0, scroll: Scroll::new(), invite: None }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        c.online.watch_players(&c.save, REFRESH);
        let (r, close) = widgets::modal(c, "players", 940.0, widgets::on_phone(c, 740.0, 592.0), tr("who_online"), self.t);
        widgets::modal_begin(c, self.t);

        // the count, live, and a button to look again now
        let head_y = r.y + 18.0;
        widgets::online_pill(c, r.x, head_y, Align::Left);
        let fresh = c.online.players.as_ref().map(|(_, at)| c.online.clock() - at);
        if let Some(age) = fresh
            && c.online.is_online()
        {
            let s = if age < 20.0 { tr("updated_now").to_string() } else { trf("updated_ago", &[&widgets::fmt_dur(age as i64)]) };
            c.g.text(&s, r.x + r.w - 56.0, head_y, TextOpts::body(15.0, TEXT_FAINT).style(Style::Bold).right());
            if widgets::icon_button(c, "players-refresh", r.x + r.w - 20.0, head_y, 40.0, Icon::Refresh, BtnStyle::Ghost) {
                c.online.players = None;
                c.online.watch_players(&c.save, 0.0);
            }
        }

        let list = Rect::new(r.x, r.y + 50.0, r.w, r.h - 50.0);
        widgets::well(&mut c.g, list, 12.0);
        let players = c.online.players.as_ref().map(|(p, _)| p.clone());
        let open = match players {
            _ if !c.online.is_online() => {
                connection_status(c, list.x + list.w * 0.5, list.y + list.h * 0.36);
                None
            }
            None => {
                spinner(&mut c.g, list.x + list.w * 0.5, list.y + list.h * 0.42, 24.0, BRASS);
                None
            }
            Some(p) => self.list(c, list, &p),
        };
        widgets::modal_end(c);

        if let Some(who) = self.invite.take() {
            c.push(Overlay::Invite(Box::new(InviteView::ask(who))));
        }
        if let Some(name) = open {
            let v = if name == c.save.profile.name { ProfileView::mine() } else { ProfileView::other(c, &name) };
            c.push(Overlay::Profile(Box::new(v)));
        }
        !close
    }

    /// The rows, me among them, and a line for those beyond the list. Returns the name of
    /// the player whose row was pressed.
    fn list(&mut self, c: &mut Ctx, list: Rect, players: &[OnlinePlayer]) -> Option<String> {
        let me = c.save.profile.name.clone();
        let total = c.online.players_online.max(players.len() as u32);
        let others = players.iter().filter(|p| p.name != me).count();
        let cx = list.x + list.w * 0.5;
        if others == 0 {
            // nobody else yet: say so, and what can be done about it
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Users), cx, list.y + list.h * 0.34, 64.0, alpha(BRASS, 0.7));
            c.g.text(tr("online_alone"), cx, list.y + list.h * 0.34 + 64.0, TextOpts::title(26.0));
            let lines = c.g.wrap(tr("online_alone_hint"), 18.0, Style::Regular, list.w - 160.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, cx, list.y + list.h * 0.34 + 104.0 + i as f32 * 25.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).center());
            }
            return None;
        }
        let beyond = total.saturating_sub(players.len() as u32);
        let foot = if beyond > 0 { 40.0 } else { 0.0 };
        let view = Rect::new(list.x + 6.0, list.y + 6.0, list.w - 12.0, list.h - 12.0 - foot);
        self.scroll.update(&mut c.ui, view, players.len() as f32 * ROW_H + 8.0, true);
        c.g.push_clip(view.x, view.y, view.w, view.h);
        let mut open = None;
        for (i, p) in players.iter().enumerate() {
            let y = view.y + 4.0 + i as f32 * ROW_H - self.scroll.off;
            if y + ROW_H < view.y || y > view.y + view.h {
                continue;
            }
            let rr = Rect::new(view.x + 4.0, y, view.w - 8.0, ROW_H - 6.0);
            match row(c, rr, p, p.name == me, i) {
                Some(Press::Open) => open = Some(p.name.clone()),
                Some(Press::Invite) => self.invite = Some(p.clone()),
                None => {}
            }
        }
        c.g.pop_clip();
        if beyond > 0 {
            let s = trn("online_more", u64::from(beyond), &[&widgets::fmt_num(i64::from(beyond))]);
            c.g.text(&s, cx, list.y + list.h - 26.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).center());
        }
        open
    }
}

/// What a presence is called, and its color.
pub fn presence(p: Presence) -> (&'static str, Color) {
    match p {
        Presence::Menu => (tr("presence_menu"), GOOD),
        Presence::Searching => (tr("presence_searching"), GOLD),
        Presence::Room => (tr("presence_room"), TEAM_US),
        Presence::Playing => (tr("presence_playing"), BAD),
    }
}

/// What was pressed on a row.
enum Press {
    Open,
    Invite,
}

/// One player: avatar and level, name and flag, what they are doing, league and rating, and
/// a button to invite those in the menus to a match.
fn row(c: &mut Ctx, r: Rect, p: &OnlinePlayer, mine: bool, i: usize) -> Option<Press> {
    let free = !mine && p.presence == Presence::Menu;
    let inv_w = if free { 150.0 } else { 0.0 };
    let resp = c.ui.interact(hid(&("online-row", i, &p.name)), r, true);
    let base = if mine { hexa(0xf3dfa2, 0.12) } else if i.is_multiple_of(2) { hexa(0xffffff, 0.035) } else { hexa(0xffffff, 0.015) };
    c.g.rrect(r.x, r.y, r.w, r.h, 8.0, base);
    c.g.rrect(r.x, r.y, r.w, r.h, 8.0, hexa(0xf3dfa2, resp.hover_t * 0.05));
    if mine {
        c.g.stroke(r.x, r.y, r.w, r.h, 8.0, 1.0, alpha(BRASS, 0.7));
    }
    let cy = r.y + r.h * 0.5;
    widgets::avatar(c, r.x + 42.0, cy, 54.0, &p.look, true);
    // the name (and "you"), then what they are doing under it
    let nx = r.x + 86.0;
    let name_w = r.w - 86.0 - 250.0 - inv_w;
    let fs = c.g.fit(&p.name, 20.0, Style::Bold, name_w - 90.0);
    c.g.text(&p.name, nx, cy - 12.0, TextOpts::body(fs, if mine { BRASS_HI } else { TEXT }).style(Style::Bold).left());
    let mut after = nx + c.g.measure(&p.name, fs, Style::Bold) + 12.0;
    if !p.country.is_empty() {
        widgets::flag(c, &p.country, after + 12.0, cy - 12.0, 16.0);
        after += 36.0;
    }
    if mine {
        let o = TextOpts::caps(11.0, BRASS_HI).track(0.08);
        let tw = c.g.measure_o(tr("you"), &o) + 14.0;
        c.g.rrect(after, cy - 23.0, tw, 22.0, 11.0, hexa(0xf3dfa2, 0.14));
        c.g.text(tr("you"), after + tw * 0.5, cy - 12.0, o.center());
    }
    let (label, col) = presence(p.presence);
    c.g.circle(nx + 5.0, cy + 15.0, 4.5, col);
    c.g.text(label, nx + 18.0, cy + 15.0, TextOpts::body(15.0, TEXT_DIM).style(Style::Bold).left());
    // league and rating
    let league = League::of(p.trophies);
    c.art.draw(&mut c.g, Art::League(league.tier.index() as u8), r.x + r.w - 170.0, cy, 46.0, WHITE);
    widgets::rating(c, r.x + r.w - 18.0, cy, p.trophies, 20.0, true);
    // drawn after the row, so the button takes its own presses
    if free && widgets::button(c, ("online-invite", i, &p.name), Rect::new(r.x + r.w - 206.0 - inv_w, cy - 24.0, inv_w - 10.0, 48.0), Btn::new(tr("invite")).felt().size(16.0)) {
        return Some(Press::Invite);
    }
    if resp.clicked {
        c.ui.sound(UiSound::Tap);
    }
    resp.clicked.then_some(Press::Open)
}
