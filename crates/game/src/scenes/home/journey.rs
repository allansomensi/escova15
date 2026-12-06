//! The Journey: ten venues as postcards laid side by side, four opponents each, with star
//! milestones that pay coins.

use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use super::{page_bar, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, JOURNEY, STAGES_PER_VENUE, STAR_MILESTONES, TABLES, VENUE_COUNT};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::overlays::{claim_feedback, level_name, Overlay, StageInfo};
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, Scroll};

const CARD_W: f32 = 430.0;
const GAP: f32 = 36.0;
const PAD: f32 = 70.0;

pub struct JourneyPage {
    t: f32,
    scroll: Scroll,
    placed: bool,
}

impl JourneyPage {
    pub fn new() -> JourneyPage {
        JourneyPage { t: 0.0, scroll: Scroll::new(), placed: false }
    }

    /// Centers the current venue next time the page is drawn.
    pub fn opened(&mut self) {
        self.placed = false;
        self.t = 0.0;
    }

    pub fn update(&mut self, c: &mut Ctx, a: f32) -> Option<Page> {
        self.t += c.g.dt;
        let (w, h) = (c.g.w, c.g.h);
        let cur = c.save.journey.venue();
        let def = TABLES.iter().find(|t| t.venue == Some(cur)).unwrap_or(&TABLES[0]);
        c.g.backdrop(mix(def.rail, hex(0x3a281c), 0.5), hex(0x100b08), hexa(0xffffff, 0.06));
        let content = PAD * 2.0 + VENUE_COUNT as f32 * CARD_W + (VENUE_COUNT as f32 - 1.0) * GAP;
        let view = Rect::new(0.0, TOP, w, h - TOP);
        if !self.placed {
            self.scroll.max = (content - w).max(0.0);
            self.scroll.off = (PAD + cur as f32 * (CARD_W + GAP) + CARD_W * 0.5 - w * 0.5).clamp(0.0, self.scroll.max);
            self.placed = true;
        }
        self.scroll.update(&mut c.ui, view, content, false);
        let ch = (h - TOP - 70.0).min(740.0);
        let cy = TOP + 22.0;
        c.g.push_alpha(a);
        for v in 0..VENUE_COUNT {
            let x = PAD + v as f32 * (CARD_W + GAP) - self.scroll.off;
            if x > w + 20.0 || x + CARD_W < -20.0 {
                continue;
            }
            let k = out_cubic((self.t - 0.04 * (v as f32 - cur as f32).abs()) / 0.4).clamp(0.0, 1.0);
            c.g.push_alpha(k);
            c.g.push_offset(0.0, (1.0 - k) * 24.0);
            self.postcard(c, v, Rect::new(x, cy, CARD_W, ch));
            c.g.pop();
            c.g.pop();
        }
        // progress dots under the cards
        let dy = cy + ch + 24.0;
        for v in 0..VENUE_COUNT {
            let x = w * 0.5 + (v as f32 - (VENUE_COUNT as f32 - 1.0) * 0.5) * 22.0;
            let reached = v <= cur;
            if v == cur {
                c.g.rrect_rot(x, dy, 10.0, 10.0, 1.0, std::f32::consts::FRAC_PI_4, BRASS_HI);
            } else {
                c.g.circle(x, dy, 3.5, if reached { BRASS } else { alpha(TEXT_FAINT, 0.6) });
            }
        }
        c.g.pop();
        let back = page_bar(c, tr("journey"));
        // total stars, top right
        let total = c.save.journey.total_stars();
        let s = format!("{} / {}", total, JOURNEY.len() * 3);
        let tw = c.g.measure(&s, 22.0, Style::Black);
        widgets::star(c, w - 60.0 - tw - 22.0, TOP * 0.5, 26.0, true);
        c.g.text(&s, w - 60.0, TOP * 0.5, TextOpts::label(22.0).right());
        if back {
            return Some(Page::Table);
        }
        None
    }

    fn postcard(&mut self, c: &mut Ctx, v: u8, r: Rect) {
        let cur = c.save.journey.venue();
        let locked = v > cur;
        let def = TABLES.iter().find(|t| t.venue == Some(v)).unwrap_or(&TABLES[0]);
        widgets::tile(&mut c.g, r, if v == cur { BRASS_HI } else { alpha(BRASS, 0.55) }, 0.0);
        // the venue's table with its emblem
        let pic = Rect::new(r.x + 16.0, r.y + 16.0, r.w - 32.0, 184.0);
        c.g.rrect(pic.x, pic.y, pic.w, pic.h, 10.0, Fill::v(lighten(def.rail, 0.1), darken(def.rail, 0.2)));
        c.g.felt_round(pic.x + 8.0, pic.y + 8.0, pic.w - 16.0, pic.h - 16.0, 6.0, &def.felt);
        c.g.stroke(pic.x + 4.0, pic.y + 4.0, pic.w - 8.0, pic.h - 8.0, 8.0, 1.0, alpha(BRASS, 0.5));
        let float = if locked { 0.0 } else { (self.t * 1.2 + v as f32).sin() * 3.0 };
        c.art.draw(&mut c.g, Art::Venue(v), pic.x + pic.w * 0.5, pic.y + pic.h * 0.5 + float, 158.0, if locked { alpha(WHITE, 0.35) } else { WHITE });
        let cx = r.x + r.w * 0.5;
        c.g.text(&up(&trf("venue_n", &[&(v + 1), &VENUE_COUNT])), cx, r.y + 228.0, TextOpts::caps(13.0, BRASS).track(0.16));
        let name = data::venue_name(v);
        let fs = c.g.fit(&name, 32.0, Style::Display, r.w - 40.0);
        c.g.text(&name, cx, r.y + 262.0, TextOpts::title(fs));
        let blurb = data::venue_blurb(v);
        let lines = c.g.wrap(blurb, 16.0, Style::Italic, r.w - 60.0);
        for (i, l) in lines.iter().take(2).enumerate() {
            c.g.text(l, cx, r.y + 296.0 + i as f32 * 22.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).center());
        }
        let list_y = r.y + 346.0;
        if locked {
            c.g.rrect(r.x + 16.0, list_y - 6.0, r.w - 32.0, r.h - (list_y - r.y) - 10.0, 10.0, hexa(0x000000, 0.25));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx, list_y + 110.0, 44.0, TEXT_DIM);
            let prev = data::venue_name(v - 1);
            let lines = c.g.wrap(&trf("venue_locked", &[&prev]), 18.0, Style::Regular, r.w - 90.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, cx, list_y + 170.0 + i as f32 * 26.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).center());
            }
            return;
        }
        // the four opponents
        let next = c.save.journey.next_stage();
        let rh = 60.0;
        let mut open = None;
        for k in 0..STAGES_PER_VENUE {
            let i = v as usize * STAGES_PER_VENUE + k;
            let st = &JOURNEY[i];
            let row = Rect::new(r.x + 16.0, list_y + k as f32 * (rh + 6.0), r.w - 32.0, rh);
            let unlocked = i <= next;
            let current = i == next && !c.save.journey.cleared[i];
            let resp = widgets::pressable_begin(c, hid(&("stage-row", i)), row, true);
            c.g.rrect(row.x, row.y, row.w, row.h, 8.0, hexa(0x000000, 0.22 + resp.hover_t * 0.08));
            if current {
                let pulse = 0.6 + 0.4 * (self.t * 2.4).sin();
                c.g.stroke(row.x, row.y, row.w, row.h, 8.0, 1.5, alpha(BRASS_HI, pulse));
            } else {
                c.g.stroke(row.x, row.y, row.w, row.h, 8.0, 1.0, alpha(BRASS, 0.12 + resp.hover_t * 0.3));
            }
            let look = Look { avatar: st.avatar, frame: st.frame, card_back: 0, level: 0 };
            if !unlocked {
                c.g.push_alpha(0.4);
            }
            widgets::avatar(c, row.x + 34.0, row.y + rh * 0.5, 52.0, &look, false);
            c.g.text(st.name, row.x + 70.0, row.y + 22.0, TextOpts::body(19.0, TEXT).style(Style::Bold).left());
            let mut sub = level_name(st.level).to_string();
            if st.players == 4 {
                sub = format!("{sub}  ·  {}", tr("mode_2v2"));
            }
            c.g.text(&sub, row.x + 70.0, row.y + 45.0, TextOpts::body(15.0, TEXT_DIM).style(Style::Italic).left());
            if !unlocked {
                c.g.pop();
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), row.x + row.w - 30.0, row.y + rh * 0.5, 20.0, TEXT_FAINT);
            } else if current {
                widgets::draw_button_body(&mut c.g, Rect::new(row.x + row.w - 92.0, row.y + 14.0, 80.0, 36.0), widgets::BtnStyle::Felt, resp.press_t, resp.hover_t);
                c.g.text(tr("play"), row.x + row.w - 52.0, row.y + 32.0, TextOpts::caps(13.0, TEXT));
            } else {
                let stars = c.save.journey.stars[i];
                for s in 0..3 {
                    widgets::star(c, row.x + row.w - 78.0 + s as f32 * 24.0, row.y + rh * 0.5, 20.0, (s as u8) < stars);
                }
            }
            widgets::pressable_end(c);
            if resp.clicked {
                open = Some(i);
            }
        }
        // star milestones
        let my = r.y + r.h - 52.0;
        widgets::separator(&mut c.g, r.x + 24.0, my - 38.0, r.w - 48.0);
        let have = c.save.journey.venue_stars(v);
        widgets::star(c, r.x + 40.0, my, 24.0, true);
        c.g.text(&format!("{have}/{}", STAGES_PER_VENUE * 3), r.x + 58.0, my, TextOpts::label(19.0).left());
        let mut claim = None;
        for m in 0..3 {
            let mx = r.x + 168.0 + m as f32 * 86.0;
            let key = v as u16 * 3 + m as u16;
            let claimed = c.save.journey.milestones.contains(&key);
            let ready = c.save.milestone_ready(v, m);
            let need = STAR_MILESTONES[m];
            let reward = data::venue_star_reward(v, m);
            if ready {
                let br = Rect::new(mx - 40.0, my - 22.0, 80.0, 44.0);
                if widgets::button(c, ("ms", key), br, Btn::new(&widgets::fmt_num(reward)).brass().art(Art::Coin).size(15.0).pulse(true)) {
                    claim = Some((m, vec2(mx, my)));
                }
                continue;
            }
            c.g.circle(mx, my - 6.0, 19.0, hexa(0x000000, 0.3));
            c.g.ring(mx, my - 6.0, 19.0, 1.0, alpha(BRASS, if claimed { 0.8 } else { 0.35 }));
            if claimed {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), mx, my - 6.0, 18.0, BRASS_HI);
            } else {
                c.g.text(&need.to_string(), mx, my - 6.0, TextOpts::label(16.0).color(TEXT_DIM));
            }
            c.g.text(&widgets::fmt_num(reward), mx, my + 24.0, TextOpts::body(13.0, if claimed { TEXT_FAINT } else { BRASS }).style(Style::Black).center());
        }
        if let Some((m, at)) = claim {
            let list = c.save.claim_milestone(v, m);
            claim_feedback(c, &data::venue_name(v), at, list);
        }
        if let Some(i) = open {
            c.push(Overlay::Stage(Box::new(StageInfo::new(i))));
        }
    }
}
