//! A message to the developers: an idea, a problem or a kind word. It goes through the
//! game's own server, with the version, the system and the language, which the dialog says.

use escova_art::Icon;
use escova_core::protocol::{clean_feedback, ClientMsg, FeedbackKind, FEEDBACK_MAX};
use macroquad::prelude::*;

use crate::app::{spinner, version, Ctx};
use crate::desk::{platform, Reply};
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::ui::widgets::{self, Btn};
use crate::ui::ToastKind;

const KINDS: [(FeedbackKind, &str, &str); 3] =
    [(FeedbackKind::Idea, "fb_idea", "fb_idea_hint"), (FeedbackKind::Problem, "fb_problem", "fb_problem_hint"), (FeedbackKind::Praise, "fb_praise", "fb_praise_hint")];

pub struct FeedbackView {
    t: f32,
    kind: usize,
    text: String,
}

impl FeedbackView {
    pub fn new() -> FeedbackView {
        FeedbackView { t: 0.0, kind: 0, text: String::new() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        if self.t == 0.0 && !c.online.feedback.waiting() {
            c.online.feedback.reply = Reply::None;
        }
        if self.t == 0.0 && !crate::touch::on() {
            // ready to type (on a touch screen, the on-screen keyboard waits for a tap)
            widgets::focus_field(c, "fb-text");
        }
        self.t += c.g.dt;
        let short = c.g.compact();
        let (w, h) = if short { ((c.g.w - 80.0).clamp(900.0, 1100.0), 560.0) } else { (900.0, 640.0) };
        let (r, close) = widgets::modal(c, "feedback", w, h, tr("feedback"), self.t);
        widgets::modal_begin(c, self.t);
        let reply = c.online.feedback.reply;
        let waiting = reply == Reply::Waiting;

        // what it is about
        let labels = KINDS.map(|k| tr(k.1));
        if let Some(i) = widgets::segmented(c, "fb-kind", Rect::new(r.x, r.y, r.w, 52.0), &labels, self.kind) {
            self.kind = i;
        }

        // the message
        let (bh, info_h) = (62.0, if short { 74.0 } else { 88.0 });
        let top = r.y + 52.0 + 16.0;
        let area = Rect::new(r.x, top, r.w, r.y + r.h - bh - info_h - top);
        let before = self.text.len();
        widgets::text_area(c, "fb-text", area, &mut self.text, FEEDBACK_MAX, tr(KINDS[self.kind].2));
        if self.text.len() != before && matches!(reply, Reply::Failed | Reply::Limited) {
            c.online.feedback.reply = Reply::None;
        }

        // how it went, or what goes along with it; and the room left
        let left = FEEDBACK_MAX - self.text.chars().count().min(FEEDBACK_MAX);
        let count = left.to_string();
        let cw = c.g.measure(&count, 16.0, Style::Bold);
        let iy = area.y + area.h;
        c.g.text(&count, r.x + r.w - 4.0, iy + 22.0, TextOpts::body(16.0, if left < 40 { BRASS_HI } else { TEXT_FAINT }).style(Style::Bold).right());
        let (note, col) = match reply {
            Reply::Failed | Reply::Busy => (tr("fb_failed").to_string(), BAD),
            Reply::Limited => (tr("fb_limited").to_string(), BAD),
            Reply::Waiting if !c.online.is_online() => (tr("connecting").to_string(), TEXT_DIM),
            _ => (trf("fb_info", &[&version(), &platform()]), TEXT_DIM),
        };
        let (fs, lines) = c.g.fit_lines(&note, 16.0, Style::Regular, r.w - cw - 30.0, 2);
        let step = crate::gfx::text::scaled(&c.g, fs) * 1.3;
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + 4.0, iy + 22.0 + i as f32 * step, TextOpts::body(fs, col).style(Style::Regular).left());
        }

        // send; and, on Android, the store's page for a rating
        let by = r.y + r.h - bh;
        let send = Rect::new(r.x + r.w - 260.0, by, 260.0, bh);
        let ready = !waiting && clean_feedback(&self.text).is_some();
        if waiting {
            spinner(&mut c.g, send.x - 30.0, send.y + send.h * 0.5, 11.0, BRASS);
        }
        if widgets::button(c, "fb-send", send, Btn::new(tr("fb_send")).icon(Icon::Check).brass().enabled(ready).size(19.0))
            && let Some(text) = clean_feedback(&self.text)
        {
            let m = ClientMsg::Feedback {
                kind: KINDS[self.kind].0,
                text,
                app: version().to_string(),
                platform: platform().to_string(),
                lang: crate::i18n::lang().native_name().to_string(),
            };
            c.online.ask_feedback(&c.save, m);
        }
        if crate::desk::rates() && widgets::button(c, "fb-rate", Rect::new(r.x, by, 300.0, bh), Btn::new(tr("fb_rate")).icon(Icon::Star).size(17.0)) {
            crate::update::open_update_page();
        }
        widgets::modal_end(c);
        if reply == Reply::Done {
            // (the answer is told by `feedback_events`)
            return false;
        }
        !close
    }
}

/// Tells how a message to the developers went, whether its dialog is still open or not.
pub fn feedback_events(c: &mut Ctx) {
    let open = c.overlays.iter().any(|o| matches!(o, super::Overlay::Feedback(_)));
    match c.online.feedback.reply {
        Reply::Done => {
            if !open {
                c.online.feedback.reply = Reply::None;
                c.toast(tr("fb_thanks"), ToastKind::Good);
            }
        }
        Reply::Failed | Reply::Limited | Reply::Busy if !open => {
            c.online.feedback.reply = Reply::None;
            c.toast(tr("fb_failed"), ToastKind::Bad);
        }
        _ => {}
    }
}
