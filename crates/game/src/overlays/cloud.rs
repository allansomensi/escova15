//! The account: playing as a guest on this device, or signed in to an account that keeps
//! the progress and follows the player to any device (the progress of both is merged, see
//! [`crate::cloud`]); signing out; and the backups of the progress, which bring back what the
//! device had before a merge, a sign-out or another backup took its place.

use escova_art::Icon;
use escova_core::protocol::{clean_login, valid_password, LOGIN_MAX, PASSWORD_MAX};
use macroquad::prelude::*;

use super::{Action, Overlay};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::backup::{Backup, Why};
use crate::cloud::{Auth, Phase};
use crate::desk::Reply;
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
const DELETE_H: f32 = 44.0;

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
        // the server has an account of this device: it can be deleted, from a line below all
        // the rest
        let del = if c.save.online.token.is_some() { DELETE_H } else { 0.0 };
        let h = h + del;
        let (r, close) = widgets::modal(c, "cloud", w, h, tr("account"), self.t);
        widgets::modal_begin(c, self.t);
        let line = Rect::new(r.x, r.y + r.h - del + 10.0, r.w, del);
        let r = Rect::new(r.x, r.y, r.w, r.h - del);
        if del > 0.0 {
            delete_line(c, line);
        }
        match login {
            Some(user) => self.signed_in(c, r, &user),
            None => self.guest(c, r),
        }
        widgets::modal_end(c);
        if close {
            // a sign-in still waiting is called off with its dialog (its answer then changes
            // nothing); a new password, once sent, is told when its answer comes
            c.online.cancel_sign_in();
        }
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
            for (i, l) in lines.iter().take(7).enumerate() {
                c.g.text(l, cx, card.y + 204.0 + i as f32 * 24.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).center());
            }
            backups_button(c, Rect::new(card.x + 24.0, card.y + card.h - 70.0, card.w - 48.0, 52.0));
            Rect::new(r.x + side + GAP + 6.0, r.y, r.w - side - GAP - 6.0, r.h)
        } else {
            let top = Rect::new(r.x, r.y, r.w, HEAD_H);
            widgets::well(&mut c.g, top, 12.0);
            let cy = top.y + top.h * 0.5;
            emblem(c, top.x + 72.0, cy, Icon::User);
            let tx = top.x + 136.0;
            let tw = top.w - 136.0 - 32.0 - 200.0;
            backups_button(c, Rect::new(top.x + top.w - 24.0 - 190.0, cy - 26.0, 190.0, 52.0));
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
            if crate::cloud::nothing_to_combine(&c.save) {
                c.online.sign_in(&c.save, user, pass);
            } else {
                // this device's progress goes into the account, and its guest account (no
                // password) is left behind: said before it happens
                let text = trf("sign_in_merge_q", &[&user]);
                c.push(Overlay::confirm(tr("sign_in_merge_title"), &text, Action::SignIn(user, pass)));
            }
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
        let can_sync = !busy;
        let br = Rect::new(top.x + top.w - 28.0 - 220.0, cy - 30.0, 220.0, 60.0);
        if widgets::button(c, "account-sync", br, Btn::new(tr("sync_now")).icon(Icon::Refresh).enabled(can_sync).size(17.0)) {
            c.online.cloud_refresh(&c.save);
        }

        // a new password
        let pw = Rect::new(r.x, top.y + top.h + GAP, r.w, 230.0);
        widgets::well(&mut c.g, pw, 12.0);
        self.password(c, pw, user);

        // signing out (on the left, away from the thumb's corner; it asks first), what it
        // takes, and the backups
        let by = pw.y + pw.h + GAP;
        let settled = c.online.cloud.settled(&c.save);
        let out = Rect::new(r.x, by + 4.0, 230.0, 62.0);
        let bk = Rect::new(r.x + r.w - 210.0, by + 4.0, 210.0, 62.0);
        let note = if settled { tr("sign_out_hint") } else { tr("sign_out_wait") };
        let nx = out.x + out.w + 22.0;
        let nw = bk.x - 22.0 - nx;
        let (fs, lines) = c.g.fit_lines(note, 16.0, Style::Regular, nw, 3);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.3;
        let ly = by + 35.0 - (lines.len() as f32 - 1.0) * step * 0.5;
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, nx, ly + i as f32 * step, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
        }
        if widgets::button(c, "account-out", out, Btn::new(tr("sign_out")).wine().icon(Icon::Exit).enabled(settled).size(18.0)) {
            let mut text = trf("sign_out_q", &[&user]);
            if crate::suspend::paused_mode().is_some() {
                text = format!("{text} {}", tr("sign_out_paused"));
            }
            c.push(Overlay::confirm(tr("sign_out_title"), &text, Action::SignOut));
        }
        backups_button(c, bk);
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

/// Leaves the account on this device, which starts over as a new player. The progress stays
/// in the account (it comes back by signing in again), and a backup of it stays on the
/// device. Only offered once the account holds everything this device has.
pub fn sign_out(c: &mut Ctx) {
    crate::backup::keep(&c.save, Why::SignedOut);
    start_over(c);
    c.toast(tr("signed_out"), ToastKind::Info);
}

/// Brings back from a backup of this account what the progress is missing (see
/// [`crate::merge::recover`]), keeping first a backup of the progress as it was. The coins,
/// the day's challenges, the tournaments and a match paused stay as they are.
pub fn restore(c: &mut Ctx, path: &std::path::Path) {
    let Some(old) = crate::backup::load(path) else {
        c.toast(tr("backup_unreadable"), ToastKind::Bad);
        return;
    };
    if old.online.token != c.save.online.token {
        // (another account's progress: it comes back by signing in to that account)
        c.toast(tr("backup_other_account"), ToastKind::Bad);
        return;
    }
    let new = crate::merge::recover(&c.save, &old);
    if crate::merge::progress(&new) == crate::merge::progress(&c.save) {
        c.toast(tr("backup_nothing"), ToastKind::Info);
        return;
    }
    crate::backup::keep(&c.save, Why::Restored);
    c.save = new;
    c.save_now();
    c.toast(tr("backup_done"), ToastKind::Good);
    c.go(Go::Home);
}

/// The line that deletes the account: a link, what it is doing, or why it could not.
fn delete_line(c: &mut Ctx, r: Rect) {
    let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    let reply = c.online.deletion.reply;
    if matches!(reply, Reply::Waiting | Reply::Done) {
        let text = tr("deleting_account");
        let tw = c.g.measure(text, 17.0, Style::Bold);
        spinner(&mut c.g, cx - tw * 0.5 - 22.0, cy, 8.0, BRASS);
        c.g.text(text, cx, cy, TextOpts::body(17.0, TEXT).style(Style::Bold).center());
        return;
    }
    let mut x = r.x;
    let label = tr("delete_account");
    let tw = c.g.measure(label, 17.0, Style::Bold);
    let why = match reply {
        Reply::Busy => Some(tr("delete_busy")),
        Reply::Failed | Reply::Limited => Some(tr("delete_failed")),
        _ => None,
    };
    if let Some(why) = why {
        let fs = c.g.fit(why, 16.0, Style::Bold, r.w - tw - 60.0);
        c.g.text(why, r.x + r.w, cy, TextOpts::body(fs, BAD).style(Style::Bold).right());
    } else {
        x = cx - tw * 0.5;
    }
    let lr = Rect::new(x - 14.0, cy - 22.0, tw + 28.0, 44.0);
    let resp = widgets::pressable_begin(c, crate::ui::hid(&"account-delete"), lr, true);
    let col = mix(TEXT_DIM, BAD, resp.hover_t);
    c.g.text(label, x + tw * 0.5, cy, TextOpts::body(17.0, col).style(Style::Bold).center());
    c.g.rrect(x, cy + 12.0, tw, 1.0, 0.0, alpha(col, 0.6));
    widgets::pressable_end(c);
    if resp.clicked {
        c.online.deletion.reply = Reply::None;
        c.push(Overlay::confirm(tr("delete_account"), tr("delete_account_q"), Action::DeleteAccount));
    }
}

/// The account is gone from the server: the device starts over as a new player, and the
/// backups of that account's progress go too. Only the settings stay.
fn account_deleted(c: &mut Ctx, token: Option<String>) {
    crate::backup::forget(token.as_deref());
    start_over(c);
    c.toast(tr("account_deleted"), ToastKind::Good);
}

/// Resets the game to a new player's, keeping the settings.
fn start_over(c: &mut Ctx) {
    let old = std::mem::take(&mut c.save);
    let mut fresh = Save { settings: old.settings, updates: old.updates, tutorial_done: old.tutorial_done, ..Save::default() };
    fresh.profile.country = old.profile.country;
    c.save = fresh;
    c.drop_suspended();
    c.online.sign_out();
    c.save_now();
    c.go(Go::Onboard);
}

/// The button that opens the backups.
fn backups_button(c: &mut Ctx, r: Rect) {
    if widgets::button(c, "account-backups", r, Btn::new(tr("backups")).icon(Icon::Shield).size(17.0)) {
        c.push(Overlay::backups());
    }
}

/// What the account's answers say when its dialog is no longer open, and, on a calm menu
/// (`calm`), the reminder to give an account without a password a user name and a password.
pub fn account_events(c: &mut Ctx, calm: bool) {
    if let Some(token) = c.online.deleted.take() {
        c.online.deletion.reply = Reply::None;
        c.overlays.clear();
        account_deleted(c, token);
        return;
    }
    let open = c.overlays.iter().any(|o| matches!(o, Overlay::Cloud(_)));
    if !open {
        match c.online.cloud.set_login {
            Auth::Done => {
                c.online.cloud.set_login = Auth::Idle;
                c.toast(tr("login_saved"), ToastKind::Good);
            }
            Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed => {
                c.online.cloud.set_login = Auth::Idle;
                c.toast(tr("login_not_saved"), ToastKind::Bad);
            }
            Auth::Idle | Auth::Waiting => {}
        }
        if c.online.cloud.sign_in != Auth::Waiting {
            c.online.cloud.sign_in = Auth::Idle;
        }
    }
    // an account without a password lives on this device only: a reminder, now and then,
    // once there is progress worth keeping
    const NUDGE_EVERY: u64 = 4 * 86_400;
    let s = &c.save;
    let worth = s.level >= 4 || s.journey.total_stars() >= 6;
    if calm && s.cloud.login.is_none() && s.online.token.is_some() && worth && c.now.saturating_sub(s.cloud.nudged) >= NUDGE_EVERY && c.g.t > 90.0 {
        c.save.cloud.nudged = c.now;
        c.mark();
        c.push(Overlay::confirm(tr("nudge_title"), tr("nudge_text"), Action::Account));
    }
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
        Phase::Failed => (tr("cloud_failed").to_string(), BAD, false),
        // offline, with progress the account does not have yet (safe on this device)
        _ if o.status != Status::Online && o.cloud.pending(&c.save) => (tr("cloud_pending").to_string(), BRASS_HI, false),
        _ if o.status != Status::Online && c.save.cloud.at == 0 => (tr("offline_error").to_string(), TEXT_DIM, false),
        _ if c.save.cloud.at == 0 => (tr("cloud_never").to_string(), TEXT_DIM, false),
        _ => {
            let ago = c.now.saturating_sub(c.save.cloud.at);
            let s = if ago < 60 { tr("cloud_synced_now").to_string() } else { trf("cloud_synced_ago", &[&widgets::fmt_dur(ago as i64)]) };
            (s, GOOD, false)
        }
    }
}

// ───────────────────────── backups ─────────────────────────

/// When a backup was made: how long ago, for the last two days, else the date.
fn backup_when(now: u64, when: u64) -> String {
    let ago = now.saturating_sub(when);
    // whole minutes under an hour: the seconds of a backup's age are only noise
    let dur = if ago < 3600 { format!("{}m", (ago / 60).max(1)) } else { widgets::fmt_dur(ago as i64) };
    if ago < 2 * 86_400 { trf("backup_ago", &[&dur]) } else { widgets::fmt_date(when) }
}

/// The backups of the progress, newest first, each with a button that brings it back.
pub struct BackupsView {
    t: f32,
    list: Vec<Backup>,
    scroll: crate::ui::Scroll,
}

impl BackupsView {
    pub fn new() -> BackupsView {
        BackupsView { t: 0.0, list: crate::backup::list(), scroll: crate::ui::Scroll::new() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let (w, h) = (920.0, widgets::on_phone(c, 760.0, 640.0));
        let (r, close) = widgets::modal(c, "backups", w, h, tr("backups"), self.t);
        widgets::modal_begin(c, self.t);
        let (fs, lines) = c.g.fit_lines(tr("backups_text"), 18.0, Style::Regular, r.w - 40.0, 3);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.3;
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + r.w * 0.5, r.y + 16.0 + i as f32 * step, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).center());
        }
        let top = r.y + 16.0 + lines.len() as f32 * step + 6.0;
        let view = Rect::new(r.x, top, r.w, r.y + r.h - top);
        widgets::well(&mut c.g, view, 12.0);
        if self.list.is_empty() {
            c.g.text(tr("backups_none"), view.x + view.w * 0.5, view.y + view.h * 0.5, TextOpts::body(19.0, TEXT_DIM).style(Style::Italic).center());
        }
        let row_h = 96.0;
        let content = self.list.len() as f32 * row_h + 12.0;
        self.scroll.update(&mut c.ui, view, content, true);
        c.g.push_clip(view.x, view.y + 4.0, view.w, view.h - 8.0);
        let mut restore = None;
        for (i, b) in self.list.iter().enumerate() {
            let y = view.y + 6.0 + i as f32 * row_h - self.scroll.off;
            if y + row_h < view.y || y > view.y + view.h {
                continue;
            }
            let mid = y + row_h * 0.5;
            if i > 0 {
                widgets::separator(&mut c.g, view.x + 24.0, y, view.w - 48.0);
            }
            // when, and why
            let when = backup_when(c.now, b.when);
            let head = format!("{when} · {}", b.why.label());
            let tx = view.x + 28.0;
            let tw = view.w - 28.0 - 230.0;
            let hs = c.g.fit(&head, 20.0, Style::Bold, tw);
            c.g.text(&head, tx, mid - 18.0, TextOpts::body(hs, TEXT).style(Style::Bold).left());
            // whose, and what it holds
            let who = match &b.login {
                Some(u) => trf("account_user", &[u]),
                None => tr("backup_guest").to_string(),
            };
            let s = &b.summary;
            let what = format!("{who} · {} {} · {} {} · {} · {}", tr("cloud_level"), s.level, widgets::fmt_num(s.coins), tr("cloud_coins").to_lowercase(), trf("backup_stars", &[&s.stars]), trf("backup_items", &[&s.items]));
            let ws = c.g.fit(&what, 16.0, Style::Regular, tw);
            c.g.text(&what, tx, mid + 16.0, TextOpts::body(ws, TEXT_DIM).style(Style::Regular).left());
            let br = Rect::new(view.x + view.w - 24.0 - 200.0, mid - 29.0, 200.0, 58.0);
            // (another account's progress comes back by signing in to that account)
            if b.token != c.save.online.token {
                let note = tr("backup_other_account_short");
                let ns = c.g.fit(note, 15.0, Style::Italic, br.w);
                c.g.text(note, br.x + br.w * 0.5, mid, TextOpts::body(ns, TEXT_FAINT).style(Style::Italic).center());
                continue;
            }
            let pressable = mid > view.y && mid < view.y + view.h;
            if widgets::button(c, ("backup-restore", i), br, Btn::new(tr("backup_restore")).icon(Icon::Refresh).enabled(pressable).size(17.0)) {
                restore = Some(b.clone());
            }
        }
        c.g.pop_clip();
        self.scroll.hints(&mut c.g, view, [hexa(0x1b1713, 0.95), hexa(0x17130f, 0.95)], -4.0);
        widgets::modal_end(c);
        if let Some(b) = restore {
            let when = backup_when(c.now, b.when);
            let text = trf("backup_restore_q", &[&when]);
            c.push(Overlay::confirm(tr("backup_restore_title"), &text, Action::Restore(b.path)));
        }
        !close
    }
}
