//! Cloud save: its state, linking another device to the account, and the choice between
//! this device's progress and the cloud's when both changed.

use escova_art::Icon;
use escova_core::protocol::{clean_link_code, clean_login, valid_password, CloudSave, LOGIN_MAX, PASSWORD_MAX};
use macroquad::prelude::*;

use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::cloud::{Auth, Phase, Redeem, Summary};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::online::Status;
use crate::save::Save;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::ToastKind;

pub struct CloudView {
    t: f32,
    code: String,
    /// 0: user name and password, 1: device code.
    tab: usize,
    /// The user name and password this account is given.
    own: (String, String),
    /// The account's user name was put in its field (once, when the server tells it).
    own_known: bool,
    /// The user name and password of the account to sign in to.
    other: (String, String),
}

/// The two ways of carrying the account to another device, side by side under the state.
const TAB_H: f32 = 46.0;
const LOGIN_H: f32 = 440.0;
const CODE_H: f32 = 324.0;

impl CloudView {
    pub fn new() -> CloudView {
        CloudView { t: 0.0, code: String::new(), tab: 0, own: Default::default(), own_known: false, other: Default::default() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        if self.t == 0.0 {
            // connect and look at the cloud right away
            c.online.cloud_refresh(&c.save);
        }
        self.t += c.g.dt;
        let wells = if self.tab == 0 { LOGIN_H } else { CODE_H };
        let (r, close) = widgets::modal(c, "cloud", 1000.0, 124.0 + 190.0 + 16.0 + TAB_H + 16.0 + wells, tr("cloud_save"), self.t);
        widgets::modal_begin(c, self.t);

        // ── state
        let top = Rect::new(r.x, r.y, r.w, 190.0);
        widgets::well(&mut c.g, top, 12.0);
        let ix = top.x + 28.0;
        let cy = top.y + 64.0;
        c.g.circle(ix + 40.0, cy, 40.0, Fill::v(hex(0x3a322a), hex(0x1e1915)));
        c.g.ring(ix + 40.0, cy, 40.0, 1.5, alpha(BRASS, 0.7));
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Cloud), ix + 40.0, cy, 44.0, BRASS_HI);
        let tx = ix + 104.0;
        let tw = top.w - 104.0 - 56.0 - 300.0;
        let (line, col, busy) = status_line(c);
        if busy {
            spinner(&mut c.g, tx + 10.0, cy - 16.0, 9.0, BRASS);
        }
        let sx = if busy { tx + 30.0 } else { tx };
        let fs = c.g.fit(&line, 22.0, Style::Bold, tw - (sx - tx));
        c.g.text(&line, sx, cy - 16.0, TextOpts::body(fs, col).style(Style::Bold).left());
        let hint = c.g.wrap(tr("cloud_text"), 17.0, Style::Regular, tw);
        for (i, l) in hint.iter().take(3).enumerate() {
            c.g.text(l, tx, cy + 14.0 + i as f32 * 23.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
        }
        // automatic sync and "sync now"
        let rx = top.x + top.w - 28.0 - 300.0;
        c.g.text(tr("cloud_auto"), rx, top.y + 44.0, TextOpts::body(18.0, TEXT).style(Style::Bold).left());
        let mut on = c.save.cloud.on;
        if widgets::toggle(c, "cloud-auto", rx + 300.0 - 32.0, top.y + 44.0, &mut on) {
            c.save.cloud.on = on;
            c.mark();
            if on {
                c.online.cloud_refresh(&c.save);
            }
        }
        let can_sync = !matches!(c.online.cloud.phase, Phase::Checking | Phase::Uploading | Phase::Conflict);
        if widgets::button(c, "cloud-now", Rect::new(rx, top.y + 92.0, 300.0, 60.0), Btn::new(tr("sync_now")).icon(Icon::Refresh).enabled(can_sync).size(18.0)) {
            c.online.cloud_refresh(&c.save);
        }

        // ── the account on another device: with its user name and password, or with a code
        let tabs = Rect::new(r.x + (r.w - 560.0) * 0.5, top.y + top.h + 16.0, 560.0, TAB_H);
        if let Some(i) = widgets::segmented(c, "cloud-tab", tabs, &[tr("cloud_tab_login"), tr("cloud_tab_code")], self.tab) {
            self.tab = i;
        }
        let gap = 28.0;
        let bw = (r.w - gap) * 0.5;
        let by = tabs.y + tabs.h + 16.0;
        let bh = r.y + r.h - by;
        let left = Rect::new(r.x, by, bw, bh);
        let right = Rect::new(r.x + bw + gap, by, bw, bh);
        widgets::well(&mut c.g, left, 12.0);
        widgets::well(&mut c.g, right, 12.0);
        if self.tab == 0 {
            self.own_login(c, left);
            self.sign_in(c, right);
        } else {
            self.show_code(c, left);
            self.enter_code(c, right);
        }

        widgets::modal_end(c);
        !close
    }

    /// Left: the user name and password of this account.
    fn own_login(&mut self, c: &mut Ctx, b: Rect) {
        let login = c.online.cloud.login.clone();
        if !self.own_known
            && let Some(user) = &login
        {
            self.own_known = true;
            if self.own.0.is_empty() {
                self.own.0 = user.clone();
            }
        }
        if c.online.cloud.set_login == Auth::Done {
            // saved: the password leaves the screen
            self.own.1.clear();
        }
        let (title, hint, pass_hint, label) = match &login {
            Some(user) => (tr("login_yours"), trf("login_yours_hint", &[user]), tr("login_new_pass"), tr("save")),
            None => (tr("login_create"), tr("login_create_hint").to_string(), tr("login_pass"), tr("login_create")),
        };
        let state = c.online.cloud.set_login;
        let (msg, col) = match state {
            Auth::Bad => (Some(tr("login_wrong")), BAD),
            Auth::Taken => (Some(tr("login_taken")), BAD),
            Auth::Limited => (Some(tr("cloud_limited")), BAD),
            Auth::Failed => (Some(tr("cloud_failed")), BAD),
            Auth::Done => (Some(tr("login_saved")), GOOD),
            _ => (None, TEXT_DIM),
        };
        let form = Form { ids: ["login-own-user", "login-own-pass", "login-own-go"], title, hint: &hint, pass_hint, label, icon: Icon::User, brass: true, rules: true };
        let (edited, go) = form.show(c, b, &mut self.own, msg.map(|m| (m, col)), state == Auth::Waiting);
        if edited && matches!(state, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed | Auth::Done) {
            c.online.cloud.set_login = Auth::Idle;
        }
        if let Some((user, pass)) = go {
            c.online.set_login(&c.save, user, pass);
            if !c.online.is_online() {
                c.toast(tr("connecting"), ToastKind::Info);
            }
        }
    }

    /// Right: the user name and password of the account to play with on this device.
    fn sign_in(&mut self, c: &mut Ctx, b: Rect) {
        let state = c.online.cloud.sign_in;
        if state == Auth::Done {
            self.other.1.clear();
        }
        let (msg, col) = match state {
            Auth::Bad | Auth::Taken => (Some(tr("login_wrong")), BAD),
            Auth::Limited => (Some(tr("cloud_limited")), BAD),
            Auth::Failed => (Some(tr("cloud_failed")), BAD),
            Auth::Done => (Some(tr("login_done")), GOOD),
            _ => (None, TEXT_DIM),
        };
        let form = Form {
            ids: ["login-in-user", "login-in-pass", "login-in-go"],
            title: tr("login_in"),
            hint: tr("login_in_hint"),
            pass_hint: tr("login_pass"),
            label: tr("login_in_btn"),
            icon: Icon::Key,
            brass: false,
            rules: false,
        };
        let (edited, go) = form.show(c, b, &mut self.other, msg.map(|m| (m, col)), state == Auth::Waiting);
        if edited && matches!(state, Auth::Bad | Auth::Taken | Auth::Limited | Auth::Failed | Auth::Done) {
            c.online.cloud.sign_in = Auth::Idle;
        }
        if let Some((user, pass)) = go {
            c.online.sign_in(&c.save, user, pass);
            if !c.online.is_online() {
                c.toast(tr("connecting"), ToastKind::Info);
            }
        }
    }

    /// Left: a code for the other device.
    fn show_code(&mut self, c: &mut Ctx, b: Rect) {
        let ix = b.x + 26.0;
        let iw = b.w - 52.0;
        widgets::section(c, ix, b.y + 30.0, &up(tr("cloud_link")), iw);
        let lines = c.g.wrap(tr("cloud_link_hint"), 17.0, Style::Regular, iw);
        for (i, l) in lines.iter().take(3).enumerate() {
            c.g.text(l, ix, b.y + 66.0 + i as f32 * 24.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
        }
        let cx = b.x + b.w * 0.5;
        let code = c.online.link_code().map(|(s, left)| (s.to_string(), left));
        match code {
            Some((code, left)) => {
                let cw = iw.min(360.0);
                let sr = Rect::new(cx - cw * 0.5, b.y + 132.0, cw, 76.0);
                widgets::sheet(&mut c.g, sr, 8.0);
                let shown = format!("{}-{}", &code[..4], &code[4..]);
                c.g.text(&shown, sr.x + (sr.w - 56.0) * 0.5 + 6.0, sr.y + 38.0, TextOpts::body(38.0, TEXT_DARK).style(Style::Display).center());
                if widgets::icon_button(c, "cloud-copy", sr.x + sr.w - 36.0, sr.y + 38.0, 46.0, Icon::Copy, BtnStyle::Dark) {
                    crate::clipboard::set(&shown);
                    c.toast(tr("copied"), ToastKind::Good);
                }
                let left = trf("cloud_code_expires", &[&widgets::fmt_dur(left.ceil() as i64)]);
                let lw = c.g.measure(&left, 17.0, Style::Bold);
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Hourglass), cx - lw * 0.5 - 16.0, sr.y + sr.h + 30.0, 18.0, BRASS);
                c.g.text(&left, cx + 8.0, sr.y + sr.h + 30.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Bold).center());
            }
            None => {
                let online = c.online.is_online();
                let waiting = matches!(c.online.status, Status::Connecting | Status::LoggingIn);
                if waiting {
                    spinner(&mut c.g, cx, b.y + 190.0, 14.0, BRASS);
                }
                let br = Rect::new(cx - 140.0, b.y + b.h - 80.0, 280.0, 60.0);
                if widgets::button(c, "cloud-show", br, Btn::new(tr("show_code")).brass().icon(Icon::Key).enabled(!waiting).size(19.0)) {
                    if online {
                        c.online.request_link_code(&c.save);
                    } else {
                        c.online.ensure(&c.save);
                    }
                }
            }
        }
    }

    /// Right: the code shown on the other device.
    fn enter_code(&mut self, c: &mut Ctx, b: Rect) {
        let ix = b.x + 26.0;
        let iw = b.w - 52.0;
        widgets::section(c, ix, b.y + 30.0, &up(tr("cloud_use")), iw);
        let lines = c.g.wrap(tr("cloud_use_hint"), 17.0, Style::Regular, iw);
        for (i, l) in lines.iter().take(3).enumerate() {
            c.g.text(l, ix, b.y + 66.0 + i as f32 * 24.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
        }
        let fr = Rect::new(ix + 20.0, b.y + 132.0, iw - 40.0, 70.0);
        let before = self.code.clone();
        let submit = widgets::text_field(c, "link-code", fr, &mut self.code, 9, "ABCD-EFGH");
        self.code = self.code.to_uppercase();
        if self.code != before && matches!(c.online.cloud.redeem, Redeem::Bad | Redeem::Done) {
            c.online.cloud.redeem = Redeem::Idle;
        }
        let valid = clean_link_code(&self.code);
        let redeem = c.online.cloud.redeem;
        let (msg, col) = match redeem {
            Redeem::Bad => (Some(tr("cloud_bad_code")), BAD),
            Redeem::Limited => (Some(tr("cloud_limited")), BAD),
            Redeem::Done => (Some(tr("cloud_linked")), GOOD),
            _ => (None, TEXT_DIM),
        };
        let cx = b.x + b.w * 0.5;
        if let Some(m) = msg {
            let fs = c.g.fit(m, 17.0, Style::Bold, iw);
            c.g.text(m, cx, fr.y + fr.h + 22.0, TextOpts::body(fs, col).style(Style::Bold).center());
        }
        let waiting = redeem == Redeem::Waiting;
        let br = Rect::new(cx - 140.0, b.y + b.h - 80.0, 280.0, 60.0);
        let go = widgets::button(c, "cloud-redeem", br, Btn::new(tr("link_device")).felt().icon(Icon::Link).enabled(valid.is_some() && !waiting).size(19.0));
        if (go || (submit && !waiting))
            && let Some(code) = valid
        {
            c.online.redeem_link_code(&c.save, code);
            if !c.online.is_online() {
                c.toast(tr("connecting"), ToastKind::Info);
            }
        }
    }
}

/// A user name, a password and a button, in one of the two wells.
struct Form<'a> {
    ids: [&'a str; 3],
    title: &'a str,
    hint: &'a str,
    pass_hint: &'a str,
    label: &'a str,
    icon: Icon,
    brass: bool,
    /// Say what a user name and a password must look like while they do not (where they
    /// are chosen; where they are only typed again, a wrong one is just wrong).
    rules: bool,
}

impl Form<'_> {
    /// Draws the form over `value` (user name, password) with `msg` under the fields.
    /// Returns whether a field changed, and the user name and password to send when the
    /// button or Enter asked for it.
    fn show(&self, c: &mut Ctx, b: Rect, value: &mut (String, String), msg: Option<(&str, Color)>, waiting: bool) -> (bool, Option<(String, String)>) {
        let ix = b.x + 26.0;
        let iw = b.w - 52.0;
        widgets::section(c, ix, b.y + 30.0, &up(self.title), iw);
        let lines = c.g.wrap(self.hint, 17.0, Style::Regular, iw);
        for (i, l) in lines.iter().take(4).enumerate() {
            c.g.text(l, ix, b.y + 66.0 + i as f32 * 24.0, TextOpts::body(17.0, TEXT_DIM).style(Style::Regular).left());
        }
        let before = value.clone();
        let user_r = Rect::new(ix, b.y + 172.0, iw, 58.0);
        let pass_r = Rect::new(ix, user_r.y + user_r.h + 12.0, iw, 58.0);
        let mut submit = widgets::text_field(c, self.ids[0], user_r, &mut value.0, LOGIN_MAX, tr("login_user"));
        value.0 = value.0.to_lowercase();
        submit |= widgets::password_field(c, self.ids[1], pass_r, &mut value.1, PASSWORD_MAX, self.pass_hint);
        let user = clean_login(&value.0);
        let pass_ok = valid_password(&value.1);
        let rule = if !self.rules {
            None
        } else if user.is_none() && !value.0.is_empty() {
            Some((tr("login_user_rule"), TEXT_DIM))
        } else if !pass_ok && !value.1.is_empty() {
            Some((tr("login_pass_rule"), TEXT_DIM))
        } else {
            None
        };
        let cx = b.x + b.w * 0.5;
        if let Some((m, col)) = msg.or(rule) {
            let lines = c.g.wrap(m, 16.0, Style::Bold, iw);
            for (i, l) in lines.iter().take(2).enumerate() {
                c.g.text(l, cx, pass_r.y + pass_r.h + 22.0 + i as f32 * 21.0, TextOpts::body(16.0, col).style(Style::Bold).center());
            }
        }
        let br = Rect::new(cx - 140.0, b.y + b.h - 80.0, 280.0, 60.0);
        let ready = user.is_some() && pass_ok && !waiting;
        let btn = Btn::new(self.label).icon(self.icon).enabled(ready).size(19.0);
        let go = widgets::button(c, self.ids[2], br, if self.brass { btn.brass() } else { btn.felt() });
        let send = ((go || submit) && ready).then(|| user.map(|u| (u, value.1.clone()))).flatten();
        (*value != before, send)
    }
}

/// What the sync is doing, its color, and whether it is busy.
fn status_line(c: &Ctx) -> (String, Color, bool) {
    let o = &c.online;
    if !c.save.cloud.on {
        return (tr("cloud_off").to_string(), TEXT_DIM, false);
    }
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
        let (r, close) = widgets::modal(c, "cloud-choice", 900.0, 640.0, tr("cloud_choose"), self.t);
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
            c.online.cloud_keep_local(self.remote.rev, &mut c.save);
            return false;
        }
        if take_cloud {
            let remote = self.remote.clone();
            c.online.cloud.adopt(remote, &mut c.save);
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
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, b.y + 40.0, 34.0, BRASS_HI);
    let fs = c.g.fit(title, 24.0, Style::Display, b.w - 40.0);
    c.g.text(title, cx, b.y + 84.0, TextOpts::title(fs));
    let rw = b.w - 52.0;
    let rx = b.x + 26.0;
    let mut y = b.y + 112.0;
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
                widgets::stat_row(c, Rect::new(rx, y, rw, 40.0), icon, &label, &value);
                y += 46.0;
            }
        }
        None => {
            c.g.text(tr("cloud_failed"), cx, y + 60.0, TextOpts::body(18.0, BAD).style(Style::Bold).center());
        }
    }
    let br = Rect::new(cx - 130.0, b.y + b.h - 80.0, 260.0, 62.0);
    widgets::button(c, id, br, Btn::new(tr("keep_this")).brass().enabled(s.is_some()).size(19.0))
}
