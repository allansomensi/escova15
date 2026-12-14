//! The account: playing as a guest on this device, or signed in to an account that keeps
//! the progress and follows the player to any device; and the choice between this device's
//! progress and the account's when both have some and no common past (the pieces owned on
//! either side are kept whichever is chosen).

use escova_art::Icon;
use escova_core::protocol::{clean_login, valid_password, CloudSave, LOGIN_MAX, PASSWORD_MAX};
use macroquad::prelude::*;

use super::{Action, Overlay};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::cloud::{Auth, Phase, Summary};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::online::Status;
use crate::save::Save;
use crate::scenes::Go;
use crate::ui::widgets::{self, Btn};
use crate::ui::ToastKind;

pub struct CloudView {
    t: f32,
    /// As a guest: 0 creates an account, 1 signs in to one.
    tab: usize,
    /// The user name and password of the account being created.
    create: (String, String),
    /// The user name and password of the account to sign in to.
    other: (String, String),
    /// A new password for the account (signed in).
    pass: String,
    /// The form whose user name field took the keyboard when it appeared.
    focused: Option<usize>,
    /// An account is being created (its answer is "account created", not "password saved").
    creating: bool,
}

const W: f32 = 880.0;
const HEAD_H: f32 = 150.0;
const TAB_H: f32 = 50.0;
const FORM_H: f32 = 400.0;
const GAP: f32 = 18.0;

impl CloudView {
    pub fn new() -> CloudView {
        CloudView { t: 0.0, tab: 0, create: Default::default(), other: Default::default(), pass: String::new(), focused: None, creating: false }
    }

    /// Opened on "sign in" (the first launch's "I already have an account").
    pub fn sign_in() -> CloudView {
        CloudView { tab: 1, ..CloudView::new() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        if self.t == 0.0 {
            // connect and look at the account right away
            c.online.cloud_refresh(&c.save);
        }
        self.t += c.g.dt;
        let login = c.save.cloud.login.clone();
        // answers that turn the view to the account: said here, as the forms are gone by then
        if matches!(c.online.cloud.set_login, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed | Auth::Idle) {
            self.creating = false;
        }
        if login.is_some() {
            if self.creating && c.online.cloud.set_login == Auth::Done {
                self.creating = false;
                c.online.cloud.set_login = Auth::Idle;
                self.create = Default::default();
                c.toast(tr("account_created"), ToastKind::Good);
            }
            if c.online.cloud.sign_in == Auth::Done {
                c.online.cloud.sign_in = Auth::Idle;
                self.other = Default::default();
                c.toast(tr("login_done"), ToastKind::Good);
            }
        }
        // a phone's short screen: the slimmer title bar, and the guest's card beside the form
        let short = c.g.compact();
        let (head, foot) = if short { (72.0, 22.0) } else { (96.0, 28.0) };
        let (w, h) = match login {
            Some(_) => (W, head + 170.0 + GAP + 230.0 + GAP + 70.0 + foot),
            None if short => ((c.g.w - 80.0).clamp(1000.0, 1180.0), head + TAB_H + 16.0 + FORM_H + foot),
            None => (W, head + HEAD_H + GAP + TAB_H + 16.0 + FORM_H + foot),
        };
        let (r, close) = widgets::modal(c, "cloud", w, h, tr("account"), self.t);
        widgets::modal_begin(c, self.t);
        match login {
            Some(user) => self.signed_in(c, r, &user),
            None => self.guest(c, r),
        }
        widgets::modal_end(c);
        !close
    }

    // ───────────── as a guest

    fn guest(&mut self, c: &mut Ctx, r: Rect) {
        // where the progress is now: a card over the form, or beside it on a phone
        let short = c.g.compact();
        let side = 360.0;
        let r = if short {
            let card = Rect::new(r.x, r.y, side, r.h);
            widgets::well(&mut c.g, card, 12.0);
            let cx = card.x + card.w * 0.5;
            emblem(c, cx, card.y + 80.0, Icon::User);
            let title = tr("guest_title");
            let fs = c.g.fit(title, 23.0, Style::Bold, card.w - 40.0);
            c.g.text(title, cx, card.y + 162.0, TextOpts::body(fs, TEXT).style(Style::Bold).center());
            let lines = c.g.wrap(tr("guest_text"), 17.0, Style::Regular, card.w - 56.0);
            for (i, l) in lines.iter().take(9).enumerate() {
                c.g.text(l, cx, card.y + 204.0 + i as f32 * 24.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).center());
            }
            Rect::new(r.x + side + GAP + 6.0, r.y, r.w - side - GAP - 6.0, r.h)
        } else {
            let top = Rect::new(r.x, r.y, r.w, HEAD_H);
            widgets::well(&mut c.g, top, 12.0);
            let cy = top.y + top.h * 0.5;
            emblem(c, top.x + 72.0, cy, Icon::User);
            let tx = top.x + 136.0;
            let tw = top.w - 136.0 - 32.0;
            c.g.text(tr("guest_title"), tx, cy - 34.0, TextOpts::body(23.0, TEXT).style(Style::Bold).left());
            let lines = c.g.wrap(tr("guest_text"), 17.0, Style::Regular, tw);
            for (i, l) in lines.iter().take(3).enumerate() {
                c.g.text(l, tx, cy - 2.0 + i as f32 * 23.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
            }
            Rect::new(r.x, r.y + HEAD_H + GAP, r.w, r.h - HEAD_H - GAP)
        };

        // create an account, or sign in to one
        let tabs = Rect::new(r.x + (r.w - 560.0) * 0.5, r.y, 560.0, TAB_H);
        if let Some(i) = widgets::segmented(c, "account-tab", tabs, &[tr("account_create"), tr("account_have")], self.tab) {
            self.tab = i;
        }
        let b = Rect::new(r.x, tabs.y + tabs.h + 16.0, r.w, FORM_H);
        widgets::well(&mut c.g, b, 12.0);
        // ready to type the user name (with a keyboard: on a touch screen, the on-screen
        // keyboard waits for a tap on the field)
        if self.focused != Some(self.tab) {
            self.focused = Some(self.tab);
            if !crate::touch::on() {
                let id = if self.tab == 0 { "account-new-user" } else { "account-in-user" };
                c.ui.focus(crate::ui::hid(&("field", id)));
            }
        }
        if self.tab == 0 {
            self.create_form(c, b);
        } else {
            self.sign_in_form(c, b);
        }
    }

    fn create_form(&mut self, c: &mut Ctx, b: Rect) {
        let state = c.online.cloud.set_login;
        let msg = match state {
            Auth::Bad => Some((tr("login_bad"), BAD)),
            Auth::Taken => Some((tr("login_taken"), BAD)),
            Auth::Limited => Some((tr("cloud_limited"), BAD)),
            Auth::Failed => Some((tr("cloud_failed"), BAD)),
            _ => None,
        };
        let form = Form {
            ids: ["account-new-user", "account-new-pass", "account-new-go"],
            hint: tr("account_create_hint"),
            pass_hint: tr("login_pass"),
            label: tr("account_create"),
            icon: Icon::User,
            rules: true,
            foot: None,
        };
        let (edited, go) = form.show(c, b, &mut self.create, msg, state == Auth::Waiting);
        if edited && matches!(state, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed) {
            c.online.cloud.set_login = Auth::Idle;
        }
        if let Some((user, pass)) = go {
            c.online.set_login(&c.save, user, pass);
            self.creating = true;
        }
    }

    fn sign_in_form(&mut self, c: &mut Ctx, b: Rect) {
        let state = c.online.cloud.sign_in;
        let msg = match state {
            Auth::Bad | Auth::Taken => Some((tr("login_wrong"), BAD)),
            Auth::Limited => Some((tr("cloud_limited"), BAD)),
            Auth::Failed => Some((tr("cloud_failed"), BAD)),
            _ => None,
        };
        let form = Form {
            ids: ["account-in-user", "account-in-pass", "account-in-go"],
            hint: tr("account_have_hint"),
            pass_hint: tr("login_pass"),
            label: tr("login_in_btn"),
            icon: Icon::Key,
            rules: false,
            foot: Some(tr("forgot_password")),
        };
        let (edited, go) = form.show(c, b, &mut self.other, msg, state == Auth::Waiting);
        if edited && matches!(state, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed) {
            c.online.cloud.sign_in = Auth::Idle;
        }
        if let Some((user, pass)) = go {
            c.online.sign_in(&c.save, user, pass);
        }
    }

    // ───────────── signed in

    fn signed_in(&mut self, c: &mut Ctx, r: Rect, user: &str) {
        // who, and whether the progress is safe in the account
        let top = Rect::new(r.x, r.y, r.w, 170.0);
        widgets::well(&mut c.g, top, 12.0);
        let cy = top.y + top.h * 0.5;
        let look = c.save.look();
        widgets::avatar(c, top.x + 78.0, cy, 104.0, &look, true);
        let tx = top.x + 152.0;
        let name = c.save.profile.name.clone();
        let fs = c.g.fit(&name, 30.0, Style::Display, top.w - 152.0 - 260.0);
        c.g.text(&name, tx, cy - 40.0, TextOpts::title(fs).left());
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::User), tx + 9.0, cy, 18.0, BRASS);
        c.g.text(&trf("account_user", &[&user]), tx + 28.0, cy, TextOpts::body(18.0, BRASS_HI).style(Style::Bold).left());
        let (line, col, busy) = status_line(c);
        let sx = if busy {
            spinner(&mut c.g, tx + 9.0, cy + 38.0, 8.0, BRASS);
            tx + 28.0
        } else {
            let icon = if col == GOOD { Icon::Check } else { Icon::Cloud };
            c.art.draw_fit(&mut c.g, Art::Icon(icon), tx + 9.0, cy + 38.0, 18.0, col);
            tx + 28.0
        };
        let fs = c.g.fit(&line, 17.0, Style::Bold, top.w - (sx - top.x) - 260.0);
        c.g.text(&line, sx, cy + 38.0, TextOpts::body(fs, col).style(Style::Bold).left());
        let can_sync = !busy && c.online.cloud.phase != Phase::Conflict;
        let br = Rect::new(top.x + top.w - 28.0 - 220.0, cy - 30.0, 220.0, 60.0);
        if widgets::button(c, "account-sync", br, Btn::new(tr("sync_now")).icon(Icon::Refresh).enabled(can_sync).size(17.0)) {
            c.online.cloud_refresh(&c.save);
        }

        // a new password
        let pw = Rect::new(r.x, top.y + top.h + GAP, r.w, 230.0);
        widgets::well(&mut c.g, pw, 12.0);
        self.password(c, pw, user);

        // signing out
        let by = pw.y + pw.h + GAP;
        let settled = c.online.cloud.settled(&c.save);
        let note = if settled { tr("sign_out_hint") } else { tr("sign_out_wait") };
        let lines = c.g.wrap(note, 16.0, Style::Regular, r.w - 300.0);
        let ly = by + 35.0 - (lines.len().min(2) as f32 - 1.0) * 11.0;
        for (i, l) in lines.iter().take(2).enumerate() {
            c.g.text(l, r.x + 8.0, ly + i as f32 * 22.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Regular).left());
        }
        let out = Rect::new(r.x + r.w - 260.0, by + 4.0, 260.0, 62.0);
        if widgets::button(c, "account-out", out, Btn::new(tr("sign_out")).wine().icon(Icon::Exit).enabled(settled).size(18.0)) {
            let text = trf("sign_out_q", &[&user]);
            c.push(Overlay::confirm(tr("sign_out_title"), &text, Action::SignOut));
        }
    }

    fn password(&mut self, c: &mut Ctx, b: Rect, user: &str) {
        let ix = b.x + 30.0;
        let iw = b.w - 60.0;
        widgets::section(c, ix, b.y + 32.0, &up(tr("change_password")), iw);
        let lines = c.g.wrap(tr("change_password_hint"), 17.0, Style::Regular, iw);
        for (i, l) in lines.iter().take(2).enumerate() {
            c.g.text(l, ix, b.y + 68.0 + i as f32 * 23.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
        }
        let state = c.online.cloud.set_login;
        let fy = b.y + 122.0;
        let fr = Rect::new(ix, fy, iw - 220.0, 60.0);
        let before = self.pass.clone();
        let submit = widgets::password_field(c, "account-pass", fr, &mut self.pass, PASSWORD_MAX, tr("login_new_pass"));
        let ok = valid_password(&self.pass);
        let waiting = state == Auth::Waiting;
        if waiting {
            spinner(&mut c.g, fr.x + fr.w + 10.0, fy + 30.0, 9.0, BRASS);
        }
        let go = widgets::button(c, "account-pass-go", Rect::new(ix + iw - 200.0, fy, 200.0, 60.0), Btn::new(tr("save")).brass().enabled(ok && !waiting).size(18.0));
        if self.pass != before && matches!(state, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed | Auth::Done) {
            c.online.cloud.set_login = Auth::Idle;
        }
        if (go || submit) && ok && !waiting {
            c.online.set_login(&c.save, user.to_string(), self.pass.clone());
        }
        let msg = match state {
            Auth::Done => Some((tr("password_saved"), GOOD)),
            Auth::Bad | Auth::Taken => Some((tr("login_bad"), BAD)),
            Auth::Limited => Some((tr("cloud_limited"), BAD)),
            Auth::Failed => Some((tr("cloud_failed"), BAD)),
            _ if !ok && !self.pass.is_empty() => Some((tr("login_pass_rule"), TEXT_DIM)),
            _ => None,
        };
        if state == Auth::Done {
            self.pass.clear();
        }
        if let Some((m, col)) = msg {
            let fs = c.g.fit(m, 16.0, Style::Bold, iw);
            c.g.text(m, ix, fy + 60.0 + 24.0, TextOpts::body(fs, col).style(Style::Bold).left());
        }
    }
}

/// The emblem of the account's state: an icon on a dark disc with a brass ring.
fn emblem(c: &mut Ctx, cx: f32, cy: f32, icon: Icon) {
    c.g.circle(cx, cy, 44.0, Fill::v(hex(0x3a322a), hex(0x1e1915)));
    c.g.ring(cx, cy, 44.0, 1.5, alpha(BRASS, 0.7));
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy, 44.0, BRASS_HI);
}

/// Leaves the account on this device, which starts over as a new player (the progress stays
/// in the account, and comes back by signing in again). Only offered once the account holds
/// everything this device has.
pub fn sign_out(c: &mut Ctx) {
    let old = std::mem::take(&mut c.save);
    let mut fresh = Save { settings: old.settings, updates: old.updates, tutorial_done: old.tutorial_done, ..Save::default() };
    fresh.profile.country = old.profile.country;
    c.save = fresh;
    c.drop_suspended();
    c.online.sign_out();
    c.save_now();
    c.toast(tr("signed_out"), ToastKind::Info);
    c.go(Go::Onboard);
}

/// A user name, a password and a button, in the form's well.
struct Form<'a> {
    ids: [&'a str; 3],
    hint: &'a str,
    pass_hint: &'a str,
    label: &'a str,
    icon: Icon,
    /// Say what a user name and a password must look like while they do not (where they
    /// are chosen; where they are only typed again, a wrong one is just wrong).
    rules: bool,
    /// A line under the button.
    foot: Option<&'a str>,
}

impl Form<'_> {
    /// Draws the form over `value` (user name, password) with `msg` under the fields.
    /// Returns whether a field changed, and the user name and password to send when the
    /// button or Enter asked for it.
    fn show(&self, c: &mut Ctx, b: Rect, value: &mut (String, String), msg: Option<(&str, Color)>, waiting: bool) -> (bool, Option<(String, String)>) {
        let iw = 520.0f32.min(b.w - 60.0);
        let ix = b.x + (b.w - iw) * 0.5;
        let cx = b.x + b.w * 0.5;
        let lines = c.g.wrap(self.hint, 17.0, Style::Regular, b.w - 120.0);
        for (i, l) in lines.iter().take(3).enumerate() {
            c.g.text(l, cx, b.y + 36.0 + i as f32 * 23.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).center());
        }
        let before = value.clone();
        let user_r = Rect::new(ix, b.y + 112.0, iw, 60.0);
        let pass_r = Rect::new(ix, user_r.y + user_r.h + 14.0, iw, 60.0);
        let enter_user = widgets::text_field(c, self.ids[0], user_r, &mut value.0, LOGIN_MAX, tr("login_user"), widgets::Accept::Login);
        value.0 = value.0.to_lowercase();
        let enter_pass = widgets::password_field(c, self.ids[1], pass_r, &mut value.1, PASSWORD_MAX, self.pass_hint);
        let user = clean_login(&value.0);
        let pass_ok = valid_password(&value.1);
        // Enter sends the form once both are right; until then it goes to the field that
        // still needs typing
        let mut submit = false;
        if enter_user || enter_pass {
            if user.is_some() && pass_ok {
                submit = true;
            } else if user.is_none() {
                widgets::focus_field(c, self.ids[0]);
            } else {
                widgets::focus_field(c, self.ids[1]);
            }
        }
        let rule = if !self.rules {
            None
        } else if user.is_none() && !value.0.is_empty() {
            Some((tr("login_user_rule"), TEXT_DIM))
        } else if !pass_ok && !value.1.is_empty() {
            Some((tr("login_pass_rule"), TEXT_DIM))
        } else {
            None
        };
        if let Some((m, col)) = msg.or(rule) {
            let fs = c.g.fit(m, 16.0, Style::Bold, b.w - 60.0);
            c.g.text(m, cx, pass_r.y + pass_r.h + 24.0, TextOpts::body(fs, col).style(Style::Bold).center());
        }
        let foot = if self.foot.is_some() { 30.0 } else { 0.0 };
        let br = Rect::new(cx - 160.0, b.y + b.h - 88.0 - foot, 320.0, 64.0);
        let ready = user.is_some() && pass_ok && !waiting;
        let btn = Btn::new(self.label).icon(self.icon).brass().enabled(ready).size(20.0);
        let go = widgets::button(c, self.ids[2], br, btn);
        if waiting {
            spinner(&mut c.g, br.x + br.w + 30.0, br.y + br.h * 0.5, 11.0, BRASS);
        }
        if let Some(f) = self.foot {
            let fs = c.g.fit(f, 15.0, Style::Italic, b.w - 60.0);
            c.g.text(f, cx, b.y + b.h - 24.0, TextOpts::body(fs, TEXT_FAINT).style(Style::Italic).center());
        }
        let send = ((go || submit) && ready).then(|| user.map(|u| (u, value.1.clone()))).flatten();
        (*value != before, send)
    }
}

/// Where the account's progress stands, its color, and whether it is busy.
fn status_line(c: &Ctx) -> (String, Color, bool) {
    let o = &c.online;
    if matches!(o.status, Status::Connecting | Status::LoggingIn) {
        return (tr("connecting").to_string(), TEXT, true);
    }
    match o.cloud.phase {
        Phase::Checking | Phase::Uploading => (tr("cloud_syncing").to_string(), TEXT, true),
        Phase::Conflict => (tr("cloud_choose").to_string(), BRASS_HI, false),
        Phase::Failed => (tr("cloud_failed").to_string(), BAD, false),
        _ if o.status != Status::Online && c.save.cloud.at == 0 => (tr("offline_error").to_string(), TEXT_DIM, false),
        _ if c.save.cloud.at == 0 => (tr("cloud_never").to_string(), TEXT_DIM, false),
        _ => {
            let ago = c.now.saturating_sub(c.save.cloud.at);
            let s = if ago < 60 { tr("cloud_synced_now").to_string() } else { trf("cloud_synced_ago", &[&widgets::fmt_dur(ago as i64)]) };
            (s, GOOD, false)
        }
    }
}

// ───────────────────────── this device or the cloud ─────────────────────────

pub struct CloudChoice {
    t: f32,
    remote: CloudSave,
    theirs: Option<Summary>,
}

impl CloudChoice {
    pub fn new(remote: CloudSave, local: &Save) -> CloudChoice {
        let theirs = crate::cloud::merge(local, &remote.data).map(|s| Summary::of(&s));
        CloudChoice { t: 0.0, remote, theirs }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let (r, close) = widgets::modal(c, "cloud-choice", widgets::on_phone(c, 900.0, 1100.0), widgets::on_phone(c, 640.0, 596.0), tr("cloud_choose"), self.t);
        widgets::modal_begin(c, self.t);
        let lines = c.g.wrap(tr("cloud_choose_text"), 19.0, Style::Regular, r.w - 60.0);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + r.w * 0.5, r.y + 22.0 + i as f32 * 27.0, TextOpts::body(19.0, TEXT_DIM).style(Style::Regular).center());
        }
        let gap = 28.0;
        let bw = (r.w - gap) * 0.5;
        let by = r.y + 40.0 + lines.len() as f32 * 27.0;
        let bh = r.y + r.h - by;
        let mine = Summary::of(&c.save);
        let here = tr("this_device").to_string();
        let there = trf("cloud_copy", &[&widgets::fmt_date(self.remote.at)]);
        let keep_mine = side(c, "cloud-mine", Rect::new(r.x, by, bw, bh), Icon::User, &here, Some(&mine));
        let theirs = self.theirs.clone();
        let take_cloud = side(c, "cloud-theirs", Rect::new(r.x + bw + gap, by, bw, bh), Icon::Cloud, &there, theirs.as_ref());
        widgets::modal_end(c);
        if keep_mine {
            c.online.cloud_keep_local(&self.remote, &mut c.save);
            return false;
        }
        if take_cloud {
            c.online.cloud_take(self.remote.clone(), &mut c.save);
            return false;
        }
        if close {
            // decide later: asked again at the next sign-in, nothing uploaded meanwhile
            c.online.cloud.phase = Phase::Idle;
        }
        !close
    }
}

/// One of the two progresses with its numbers and a button to keep it.
fn side(c: &mut Ctx, id: &str, b: Rect, icon: Icon, title: &str, s: Option<&Summary>) -> bool {
    widgets::well(&mut c.g, b, 12.0);
    let cx = b.x + b.w * 0.5;
    // a phone's short screen: the same, tighter
    let short = c.g.compact();
    let (iy, ty, ry, rh, step) = if short { (34.0, 74.0, 102.0, 42.0, 46.0) } else { (40.0, 84.0, 112.0, 40.0, 46.0) };
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, b.y + iy, 34.0, BRASS_HI);
    let fs = c.g.fit(title, 24.0, Style::Display, b.w - 40.0);
    c.g.text(title, cx, b.y + ty, TextOpts::title(fs));
    let rw = b.w - 52.0;
    let rx = b.x + 26.0;
    let mut y = b.y + ry;
    match s {
        Some(s) => {
            let rows = [
                (Icon::Star, tr("cloud_level").to_string(), s.level.to_string()),
                (Icon::Coin, tr("cloud_coins").to_string(), widgets::fmt_num(s.coins)),
                (Icon::StarOutline, tr("stat_stars").to_string(), s.stars.to_string()),
                (Icon::Cards, tr("stat_matches").to_string(), s.matches.to_string()),
                (Icon::Album, tr("stat_collection").to_string(), s.items.to_string()),
            ];
            for (icon, label, value) in rows {
                widgets::stat_row(c, Rect::new(rx, y, rw, rh), icon, &label, &value);
                y += step;
            }
        }
        None => {
            c.g.text(tr("cloud_failed"), cx, y + 60.0, TextOpts::body(18.0, BAD).style(Style::Bold).center());
        }
    }
    let br = if short { Rect::new(cx - 130.0, b.y + b.h - 72.0, 260.0, 58.0) } else { Rect::new(cx - 130.0, b.y + b.h - 80.0, 260.0, 62.0) };
    widgets::button(c, id, br, Btn::new(tr("keep_this")).brass().enabled(s.is_some()).size(19.0))
}
