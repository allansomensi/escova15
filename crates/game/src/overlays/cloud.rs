//! Cloud save: its state, linking another device to the account, and the choice between
//! this device's progress and the cloud's when both changed.

use escova_art::Icon;
use escova_core::protocol::{clean_link_code, CloudSave};
use macroquad::prelude::*;

use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::cloud::{Phase, Redeem, Summary};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::online::Status;
use crate::save::Save;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::ToastKind;

pub struct CloudView {
    t: f32,
    code: String,
}

impl CloudView {
    pub fn new() -> CloudView {
        CloudView { t: 0.0, code: String::new() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        if self.t == 0.0 {
            // connect and look at the cloud right away
            c.online.cloud_refresh(&c.save);
        }
        self.t += c.g.dt;
        let (r, close) = widgets::modal(c, "cloud", 1000.0, 660.0, tr("cloud_save"), self.t);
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

        // ── link another device / use another device's account
        let gap = 28.0;
        let bw = (r.w - gap) * 0.5;
        let by = top.y + top.h + 22.0;
        let bh = r.h - top.h - 22.0;
        let left = Rect::new(r.x, by, bw, bh);
        let right = Rect::new(r.x + bw + gap, by, bw, bh);
        widgets::well(&mut c.g, left, 12.0);
        widgets::well(&mut c.g, right, 12.0);
        self.show_code(c, left);
        self.enter_code(c, right);

        widgets::modal_end(c);
        !close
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
