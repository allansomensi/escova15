//! Other players, on three tabs: who is online right now, the player's friends, and the
//! humans they met in online matches lately. Each row shows what the player is doing (or
//! that they are offline), their league and rating; it opens their profile, its star puts
//! them on the list of friends or takes them off, and those in the menus can be invited to
//! a match in one tap.

use escova_art::Icon;
use escova_core::protocol::{FriendRefusal, FriendRow, Look, MatchKind, OnlinePlayer, Presence, RecentRow, FRIENDS_MAX, NAME_MAX};
use escova_core::ranking::League;
use macroquad::prelude::*;

use super::{connection_status, InviteView, Overlay, ProfileView};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf, trn};
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, Scroll, ToastKind, UiSound};

/// How often the list of who is online is asked for again while it is open, in seconds.
const REFRESH: f64 = 12.0;
/// How often the lists of friends and of players met are asked for again while open.
const FRIENDS_REFRESH: f64 = 10.0;
/// How long an added friend waits for the server's word before the field takes new names.
const ADD_WAIT: f32 = 8.0;
const ROW_H: f32 = 72.0;

/// The lists the dialog shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Online,
    Friends,
    Recent,
}

pub struct PlayersView {
    t: f32,
    tab: Tab,
    scroll: Scroll,
    /// The player whose "invite" was pressed.
    invite: Option<OnlinePlayer>,
    /// The name typed to add a friend.
    name: String,
    /// The name sent to be added, until the server's answer (and how long it has waited).
    adding: Option<(String, f32)>,
    /// Friends taken off on this tab, kept where they were (their star empty, to put them
    /// back) until the tab is left.
    removed: Vec<(usize, FriendRow)>,
    /// The field for a friend's name was made ready to type in (once each time the tab
    /// opens).
    focused: bool,
}

/// One row as it is drawn, whichever list it comes from.
struct Line<'a> {
    name: &'a str,
    country: &'a str,
    look: &'a Look,
    trophies: i32,
    /// What they are doing; `None`: offline.
    online: Option<Presence>,
    /// Said under the name instead of what they are doing (how a match went), in parts of
    /// their own colors.
    note: Option<Vec<(String, Color)>>,
    mine: bool,
}

impl Line<'_> {
    fn of(f: &FriendRow) -> Line<'_> {
        Line { name: &f.name, country: &f.country, look: &f.look, trophies: f.trophies, online: f.online, note: None, mine: false }
    }

    /// The player as an invitation shows them.
    fn player(&self) -> OnlinePlayer {
        OnlinePlayer { name: self.name.to_string(), country: self.country.to_string(), look: self.look.clone(), trophies: self.trophies, presence: self.online.unwrap_or_default() }
    }
}

/// What was pressed on a row.
enum Press {
    Open,
    Invite,
    /// The star: on the list of friends, or off it.
    Friend(bool),
}

impl PlayersView {
    pub fn new() -> PlayersView {
        PlayersView::at(Tab::Online)
    }

    /// The dialog open on `tab`.
    pub fn at(tab: Tab) -> PlayersView {
        PlayersView { t: 0.0, tab, scroll: Scroll::new(), invite: None, name: String::new(), adding: None, removed: Vec::new(), focused: false }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        if self.t == 0.0 {
            // refusals of an earlier visit are no news now
            c.online.friend_refusals.clear();
        }
        self.t += c.g.dt;
        c.online.watch_players(&c.save, REFRESH);
        c.online.watch_friends(&c.save, FRIENDS_REFRESH);
        self.answers(c);
        // a phone's wide, short screen: wider and lower
        let (w, h) = if c.g.compact() { ((c.g.w - 80.0).clamp(1000.0, 1180.0), 592.0) } else { (1000.0, 740.0) };
        let (r, close) = widgets::modal(c, "players", w, h, tr("players"), self.t);
        widgets::modal_begin(c, self.t);

        // the tabs, then how many are online and a button to look again now
        let tabs = [(Tab::Online, "tab_online", Icon::Wifi), (Tab::Friends, "tab_friends", Icon::Star), (Tab::Recent, "tab_recent", Icon::Clock)];
        let tw = ((r.w - 300.0) / 3.0).min(210.0);
        for (i, (tab, key, icon)) in tabs.into_iter().enumerate() {
            if widgets::icon_tab(c, ("players-tab", i), Rect::new(r.x - 5.0 + i as f32 * tw, r.y - 14.0, tw, 50.0), tr(key), icon, self.tab == tab, 0) && self.tab != tab {
                self.tab = tab;
                self.scroll = Scroll::new();
                self.removed.clear();
                self.focused = false;
            }
        }
        let head_y = r.y + 11.0;
        if c.online.is_online() {
            if widgets::icon_button(c, "players-refresh", r.x + r.w - 20.0, head_y, 40.0, Icon::Refresh, BtnStyle::Ghost) {
                c.online.players = None;
                c.online.friends = None;
                c.online.watch_players(&c.save, 0.0);
                c.online.watch_friends(&c.save, 0.0);
            }
            widgets::online_pill(c, r.x + r.w - 52.0, head_y, Align::Right);
        } else {
            widgets::online_pill(c, r.x + r.w, head_y, Align::Right);
        }

        let body = Rect::new(r.x, r.y + 50.0, r.w, r.h - 50.0);
        let open = if !c.online.is_online() {
            widgets::well(&mut c.g, body, 12.0);
            connection_status(c, body.x + body.w * 0.5, body.y + body.h * 0.36);
            None
        } else {
            match self.tab {
                Tab::Online => self.online_tab(c, body),
                Tab::Friends => self.friends_tab(c, body),
                Tab::Recent => self.recent_tab(c, body),
            }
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

    /// What the server said of friends added: a refusal, or the friend on the list.
    fn answers(&mut self, c: &mut Ctx) {
        while let Some(e) = c.online.take_error() {
            c.toast(crate::online::error_text(e), ToastKind::Bad);
        }
        while let Some((name, why)) = c.online.friend_refusals.pop_front() {
            if self.adding.as_ref().is_some_and(|(n, _)| same_name(n, &name)) {
                self.adding = None;
            }
            c.toast(refusal_text(&name, why), ToastKind::Bad);
        }
        let Some((name, waited)) = &mut self.adding else { return };
        *waited += c.g.dt;
        let found = c.online.friends.as_ref().and_then(|f| f.friends.iter().find(|r| same_name(&r.name, name))).map(|r| r.name.clone());
        if let Some(name) = found {
            c.toast(trf("friend_added", &[&name]), ToastKind::Good);
            c.ui.sound(UiSound::Toggle);
            self.adding = None;
            self.name.clear();
        } else if *waited > ADD_WAIT {
            self.adding = None;
        }
    }

    /// Who is online now: me among them, and a line for those beyond the list.
    fn online_tab(&mut self, c: &mut Ctx, list: Rect) -> Option<String> {
        widgets::well(&mut c.g, list, 12.0);
        let Some(players) = c.online.players.as_ref().map(|(p, _)| p.clone()) else {
            spinner(&mut c.g, list.x + list.w * 0.5, list.y + list.h * 0.42, 24.0, BRASS);
            return None;
        };
        let me = c.save.profile.name.clone();
        if players.iter().all(|p| p.name == me) {
            // nobody else yet: say so, and what can be done about it
            empty(c, list, Icon::Users, tr("online_alone"), tr("online_alone_hint"));
            return None;
        }
        let total = c.online.players_online.max(players.len() as u32);
        let beyond = total.saturating_sub(players.len() as u32);
        let foot = if beyond > 0 { 40.0 } else { 0.0 };
        let lines: Vec<Line> = players
            .iter()
            .map(|p| Line { name: &p.name, country: &p.country, look: &p.look, trophies: p.trophies, online: Some(p.presence), note: None, mine: p.name == me })
            .collect();
        let view = Rect::new(list.x + 6.0, list.y + 6.0, list.w - 12.0, list.h - 12.0 - foot);
        let open = self.rows(c, view, &lines, "online");
        if beyond > 0 {
            let s = trn("online_more", u64::from(beyond), &[&widgets::fmt_num(i64::from(beyond))]);
            c.g.text(&s, list.x + list.w * 0.5, list.y + list.h - 26.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).center());
        }
        open
    }

    /// The friends: a field to add one by name, then the list, those online first.
    fn friends_tab(&mut self, c: &mut Ctx, body: Rect) -> Option<String> {
        let (fh, bw) = (54.0, 200.0);
        let field = Rect::new(body.x, body.y, body.w - bw - 14.0, fh);
        // ready to type a name (with a keyboard: on a touch screen, the on-screen keyboard
        // waits for a tap on the field)
        if !self.focused {
            self.focused = true;
            if !crate::touch::on() {
                widgets::focus_field(c, "friend-name");
            }
        }
        let submit = widgets::text_field(c, "friend-name", field, &mut self.name, NAME_MAX, tr("friend_name_hint"), widgets::Accept::Name);
        let typed = self.name.trim().to_string();
        let ready = !typed.is_empty() && self.adding.is_none();
        let add = widgets::button(c, "friend-add", Rect::new(body.x + body.w - bw, body.y, bw, fh), Btn::new(tr("friend_add")).brass().icon(Icon::Plus).size(19.0).enabled(ready));
        if (add || submit) && ready {
            if same_name(&typed, &c.save.profile.name) {
                c.toast(refusal_text(&typed, FriendRefusal::Yourself), ToastKind::Bad);
            } else {
                c.online.set_friend(&typed, true);
                self.adding = Some((typed, 0.0));
            }
        }
        if self.adding.is_some() {
            spinner(&mut c.g, field.x + field.w - 26.0, field.y + fh * 0.5, 11.0, BRASS);
        }

        let list = Rect::new(body.x, body.y + fh + 16.0, body.w, body.h - fh - 16.0);
        widgets::well(&mut c.g, list, 12.0);
        let Some(friends) = c.online.friends.as_ref().map(|f| f.friends.clone()) else {
            spinner(&mut c.g, list.x + list.w * 0.5, list.y + list.h * 0.42, 24.0, BRASS);
            return None;
        };
        // those taken off here stay in their place, to be put back
        let mut rows = friends;
        self.removed.retain(|(_, f)| !rows.iter().any(|r| r.name == f.name));
        for (i, f) in &self.removed {
            rows.insert((*i).min(rows.len()), FriendRow { friend: false, ..f.clone() });
        }
        if rows.is_empty() {
            empty(c, list, Icon::Star, tr("friends_empty"), tr("friends_empty_hint"));
            return None;
        }
        let n = rows.iter().filter(|f| f.friend).count();
        if n * 10 >= FRIENDS_MAX * 9 {
            // nearly full: say how many it holds
            let s = trf("friends_count", &[&n, &FRIENDS_MAX]);
            c.g.text(&s, list.x + list.w - 12.0, list.y - 8.0, TextOpts::body(14.0, TEXT_FAINT).style(Style::Bold).right());
        }
        let lines: Vec<Line> = rows.iter().map(Line::of).collect();
        let view = Rect::new(list.x + 6.0, list.y + 6.0, list.w - 12.0, list.h - 12.0);
        let before: Vec<bool> = rows.iter().map(|f| c.online.is_friend(&f.name)).collect();
        let open = self.rows(c, view, &lines, "friend");
        // a star emptied here keeps its row
        for (i, f) in rows.iter().enumerate() {
            if before[i] && !c.online.is_friend(&f.name) && !self.removed.iter().any(|(_, r)| r.name == f.name) {
                self.removed.push((i, f.clone()));
            }
        }
        open
    }

    /// The humans met in online matches lately, the latest first, and how each match went.
    fn recent_tab(&mut self, c: &mut Ctx, list: Rect) -> Option<String> {
        widgets::well(&mut c.g, list, 12.0);
        let Some(recent) = c.online.friends.as_ref().map(|f| f.recent.clone()) else {
            spinner(&mut c.g, list.x + list.w * 0.5, list.y + list.h * 0.42, 24.0, BRASS);
            return None;
        };
        if recent.is_empty() {
            empty(c, list, Icon::Clock, tr("recent_empty"), tr("recent_empty_hint"));
            return None;
        }
        let now = escova_core::protocol::now_secs();
        let lines: Vec<Line> = recent.iter().map(|r| Line { note: Some(how_it_went(r, now)), ..Line::of(&r.player) }).collect();
        let view = Rect::new(list.x + 6.0, list.y + 6.0, list.w - 12.0, list.h - 12.0);
        self.rows(c, view, &lines, "recent")
    }

    /// A scrolling list of rows. Returns the name of the player whose row was pressed.
    fn rows(&mut self, c: &mut Ctx, view: Rect, lines: &[Line], id: &str) -> Option<String> {
        self.scroll.update(&mut c.ui, view, lines.len() as f32 * ROW_H + 8.0, true);
        c.g.push_clip(view.x, view.y, view.w, view.h);
        let mut open = None;
        for (i, l) in lines.iter().enumerate() {
            let y = view.y + 4.0 + i as f32 * ROW_H - self.scroll.off;
            if y + ROW_H < view.y || y > view.y + view.h {
                continue;
            }
            let rr = Rect::new(view.x + 4.0, y, view.w - 8.0, ROW_H - 6.0);
            match row(c, rr, l, (id, i)) {
                Some(Press::Open) => open = Some(l.name.to_string()),
                Some(Press::Invite) => self.invite = Some(l.player()),
                Some(Press::Friend(on)) => c.online.set_friend(l.name, on),
                None => {}
            }
        }
        c.g.pop_clip();
        self.scroll.hints(&mut c.g, view, [hexa(0x1b1713, 0.95), hexa(0x17130f, 0.95)], -4.0);
        open
    }
}

/// Whether two names are the same player's (the server keeps names unique whatever their
/// case and spacing).
fn same_name(a: &str, b: &str) -> bool {
    let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    key(a) == key(b)
}

/// Why a player could not be added, said for the player called `name`.
fn refusal_text(name: &str, why: FriendRefusal) -> String {
    match why {
        FriendRefusal::Unknown => trf("friend_unknown", &[&name]),
        FriendRefusal::Bot => trf("friend_bot", &[&name]),
        FriendRefusal::Yourself => tr("friend_yourself").to_string(),
        FriendRefusal::Full => trf("friend_full", &[&FRIENDS_MAX]),
    }
}

/// How a match against a player went, and when: "Ranked · You won · 2 h ago", the result
/// in color.
fn how_it_went(r: &RecentRow, now: u64) -> Vec<(String, Color)> {
    let kind = match r.kind {
        MatchKind::Ranked => tr("ranked"),
        MatchKind::Duo => tr("duo"),
        MatchKind::Trio => tr("trio"),
        MatchKind::Friendly => tr("invite_friendly"),
        MatchKind::Arena => tr("online_arena"),
    };
    let ago = now.saturating_sub(r.at);
    let when = match ago {
        0..60 => tr("just_now").to_string(),
        60..3600 => trf("met_ago", &[&format!("{} min", ago / 60)]),
        3600..86_400 => trf("met_ago", &[&format!("{} h", ago / 3600)]),
        _ => trf("met_ago", &[&format!("{}{}", ago / 86_400, tr("unit_day"))]),
    };
    let head = if r.partner { format!("{kind} · {} · ", tr("met_partner")) } else { format!("{kind} · ") };
    let result = if r.won { (tr("met_won"), GOOD) } else { (tr("met_lost"), mix(BAD, TEXT_DIM, 0.3)) };
    vec![(head, TEXT_DIM), (result.0.to_string(), result.1), (format!(" · {when}"), TEXT_DIM)]
}

/// A list with nothing in it: an icon, what that means and what can be done about it.
fn empty(c: &mut Ctx, list: Rect, icon: Icon, title: &str, hint: &str) {
    let (cx, y) = (list.x + list.w * 0.5, list.y + list.h * 0.32);
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, y, 64.0, alpha(BRASS, 0.7));
    c.g.text(title, cx, y + 64.0, TextOpts::title(26.0));
    let lines = c.g.wrap(hint, 18.0, Style::Regular, (list.w - 160.0).min(640.0));
    for (i, l) in lines.iter().enumerate() {
        c.g.text(l, cx, y + 104.0 + i as f32 * 25.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).center());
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

/// The star of a row: filled in gold for a friend, an outline otherwise. Returns whether
/// it was pressed.
fn star_toggle(c: &mut Ctx, id: impl std::hash::Hash, cx: f32, cy: f32, on: bool) -> bool {
    let size = 46.0;
    let id = hid(&("friend-star", hid(&id)));
    let resp = c.ui.interact(id, Rect::new(cx - size * 0.5, cy - size * 0.5, size, size), true);
    crate::a11y::name(tr("a11y_friend"));
    crate::a11y::role(crate::a11y::Role::Switch(on));
    // a little pop when it changes
    let k = c.ui.spring(id ^ 7, if on { 1.0 } else { 0.0 }, 260.0, 14.0);
    c.g.circle(cx, cy, size * 0.5, hexa(0xf3dfa2, resp.hover_t * 0.08));
    let s = 26.0 * (1.0 + (k - if on { 1.0 } else { 0.0 }).abs() * 0.5) - resp.press_t * 2.0;
    if on {
        c.g.glow(cx, cy, 20.0, alpha(GOLD, 0.25));
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Star), cx, cy, s, GOLD);
    } else {
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::StarOutline), cx, cy, s, mix(alpha(TEXT_DIM, 0.7), BRASS_HI, resp.hover_t));
    }
    if resp.clicked {
        c.ui.sound(UiSound::Toggle);
    }
    resp.clicked
}

/// One player: avatar and level, name and flag, what they are doing (or how the match with
/// them went), league and rating, a button to invite those in the menus to a match, and the
/// star that makes them a friend. Offline players are drawn faint.
fn row(c: &mut Ctx, r: Rect, p: &Line, id: (&str, usize)) -> Option<Press> {
    let free = !p.mine && p.online == Some(Presence::Menu);
    let inv_w = if free { 150.0 } else { 0.0 };
    // (the star's column stays on the player's own row, so the ratings line up)
    let star_w = 52.0;
    let resp = c.ui.interact(hid(&("players-row", id, p.name)), r, true);
    let base = if p.mine { hexa(0xf3dfa2, 0.12) } else if id.1.is_multiple_of(2) { hexa(0xffffff, 0.035) } else { hexa(0xffffff, 0.015) };
    c.g.rrect(r.x, r.y, r.w, r.h, 8.0, base);
    c.g.rrect(r.x, r.y, r.w, r.h, 8.0, hexa(0xf3dfa2, resp.hover_t * 0.05));
    if p.mine {
        c.g.stroke(r.x, r.y, r.w, r.h, 8.0, 1.0, alpha(BRASS, 0.7));
    }
    let away = p.online.is_none();
    if away {
        c.g.push_alpha(0.5);
    }
    let cy = r.y + r.h * 0.5;
    widgets::avatar(c, r.x + 42.0, cy, 54.0, p.look, true);
    // online, beside a list that also has those who are not: a dot on the portrait
    if let (Some(pr), Some(_)) = (p.online, &p.note) {
        let (dx, dy) = (r.x + 42.0 + 19.0, cy - 19.0);
        c.g.circle(dx, dy, 7.5, hex(0x15110e));
        c.g.circle(dx, dy, 5.5, presence(pr).1);
    }
    // the name (and "you"), then what they are doing under it
    let nx = r.x + 86.0;
    let name_w = r.w - 86.0 - 230.0 - star_w - inv_w;
    let fs = c.g.fit(p.name, 20.0, Style::Bold, name_w - 50.0);
    c.g.text(p.name, nx, cy - 12.0, TextOpts::body(fs, if p.mine { BRASS_HI } else { TEXT }).style(Style::Bold).left());
    let mut after = nx + c.g.measure(p.name, fs, Style::Bold) + 12.0;
    if !p.country.is_empty() {
        widgets::flag(c, p.country, after + 12.0, cy - 12.0, 16.0);
        after += 36.0;
    }
    if p.mine {
        let o = TextOpts::caps(11.0, BRASS_HI).track(0.08);
        let tw = c.g.measure_o(tr("you"), &o) + 14.0;
        c.g.rrect(after, cy - 23.0, tw, 22.0, 11.0, hexa(0xf3dfa2, 0.14));
        c.g.text(tr("you"), after + tw * 0.5, cy - 12.0, o.center());
    }
    match (&p.note, p.online) {
        (Some(parts), _) => {
            let whole: String = parts.iter().map(|(s, _)| s.as_str()).collect();
            let fs = c.g.fit(&whole, 15.0, Style::Bold, name_w);
            let mut x = nx;
            for (s, col) in parts {
                c.g.text(s, x, cy + 15.0, TextOpts::body(fs, *col).style(Style::Bold).left());
                x += c.g.measure(s, fs, Style::Bold);
            }
        }
        (None, Some(pr)) => {
            let (label, col) = presence(pr);
            c.g.circle(nx + 5.0, cy + 15.0, 4.5, col);
            let fs = c.g.fit(label, 15.0, Style::Bold, name_w - 18.0);
            c.g.text(label, nx + 18.0, cy + 15.0, TextOpts::body(fs, TEXT_DIM).style(Style::Bold).left());
        }
        (None, None) => {
            c.g.ring(nx + 5.0, cy + 15.0, 4.0, 1.2, TEXT_DIM);
            c.g.text(tr("friend_offline"), nx + 18.0, cy + 15.0, TextOpts::body(15.0, TEXT_DIM).style(Style::Bold).left());
        }
    }
    // league and rating
    let right = r.x + r.w - star_w;
    let league = League::of(p.trophies);
    c.art.draw(&mut c.g, Art::League(league.tier.index() as u8), right - 168.0, cy, 46.0, WHITE);
    widgets::rating(c, right - 16.0, cy, p.trophies, 20.0, true);
    if away {
        c.g.pop();
    }
    // drawn after the row, so the buttons take their own presses
    if free && widgets::button(c, ("players-invite", id, p.name), Rect::new(right - 204.0 - inv_w, cy - 24.0, inv_w - 10.0, 48.0), Btn::new(tr("invite")).felt().size(16.0)) {
        return Some(Press::Invite);
    }
    if !p.mine {
        let on = c.online.is_friend(p.name);
        if star_toggle(c, (id, p.name), r.x + r.w - 30.0, cy, on) {
            return Some(Press::Friend(!on));
        }
    }
    if resp.clicked {
        c.ui.sound(UiSound::Tap);
    }
    resp.clicked.then_some(Press::Open)
}

/// The way to the friends from the online menu, beside the count of who is online: a pill
/// with a star and how many friends are online now. Drawn right-aligned at `x`; returns
/// whether it was pressed (the caller opens the friends).
pub fn friends_pill(c: &mut Ctx, x: f32, cy: f32) -> bool {
    // (the count stays fresh while the menu shows it, without asking often)
    c.online.watch_friends(&c.save, 30.0);
    let on = c.online.friends.as_ref().map_or(0, |f| f.friends.iter().filter(|r| r.online.is_some()).count());
    let label = tr("tab_friends");
    let h = 40.0;
    let lw = c.g.measure(label, 17.0, Style::Bold);
    let count = (on > 0).then(|| on.to_string());
    let cw = count.as_ref().map_or(0.0, |s| 12.0 + 10.0 + 5.0 + c.g.measure(s, 18.0, Style::Black));
    // (an arrow at its end, as on the count of who is online, says it opens a list)
    let w = 18.0 + 20.0 + 10.0 + lw + cw + 18.0 + 26.0;
    let r = Rect::new(x - w, cy - h * 0.5, w, h);
    let resp = c.ui.interact(hid("friends-pill"), r, true);
    let hover = resp.hover_t;
    c.g.soft_rect(r.x, r.y + 3.0, w, h, h * 0.5, 8.0, hexa(0x000000, 0.35));
    c.g.rrect(r.x, r.y + resp.press_t, w, h, h * 0.5, Fill::v(mix(hex(0x1c1713), hex(0x2c241c), hover), hex(0x14100d)));
    c.g.stroke(r.x, r.y + resp.press_t, w, h, h * 0.5, 1.0, alpha(BRASS, 0.45 + 0.4 * hover));
    let cy = cy + resp.press_t;
    let sx = r.x + 18.0 + 10.0;
    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Star), sx, cy, 20.0, GOLD);
    c.g.text(label, sx + 20.0, cy, TextOpts::body(17.0, mix(TEXT_DIM, TEXT, hover)).style(Style::Bold).left());
    if let Some(s) = &count {
        let dx = sx + 20.0 + lw + 12.0 + 5.0;
        c.g.circle(dx, cy, 5.0, GOOD);
        c.g.text(s, dx + 10.0, cy, TextOpts::body(18.0, TEXT).style(Style::Black).left());
    }
    c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), r.x + w - 26.0 + hover * 3.0, cy, 15.0, alpha(BRASS_HI, 0.7 + 0.3 * hover));
    if resp.clicked {
        c.ui.sound(UiSound::Tap);
    }
    resp.clicked
}
