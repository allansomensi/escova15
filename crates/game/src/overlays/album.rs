//! The album of Journey characters: everyone the player has beaten, with their story.

use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, JOURNEY, PERSONAS, STAGES_PER_VENUE};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets;

pub struct Album {
    t: f32,
    sel: usize,
    /// When the selection changed (the page fades in).
    picked: f32,
}

impl Album {
    pub fn new(c: &Ctx) -> Album {
        let j = &c.save.journey;
        // open on the newest friend, else on the last one met, else on the first
        let sel = (0..JOURNEY.len())
            .find(|&i| j.cleared[i] && !j.album_seen.contains(&(i as u16)))
            .or_else(|| (0..JOURNEY.len()).rev().find(|&i| j.cleared[i]))
            .unwrap_or(0);
        Album { t: 0.0, sel, picked: 0.0 }
    }

    fn look(i: usize) -> Look {
        let venue = (i / STAGES_PER_VENUE) as u16;
        Look { avatar: data::stage_portrait(i), frame: JOURNEY[i].frame, card_back: 0, level: (venue * 3 + 2).min(60) }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        self.picked += c.g.dt;
        // the shown page counts as seen
        if c.save.journey.cleared[self.sel] && c.save.journey.album_seen.insert(self.sel as u16) {
            c.mark();
        }
        // a phone's short screen: lower, and wider for the page's story
        let (w, h) = if c.g.compact() { ((c.g.w - 60.0).clamp(1000.0, 1280.0), 592.0) } else { (1180.0, 700.0) };
        let (r, close) = widgets::modal(c, "album", w, h, tr("album"), self.t);
        widgets::modal_begin(c, self.t);

        // the grid: one row per two venues, four faces each
        // a phone's short screen: a wider grid for its shorter rows
        let short = c.g.compact();
        let gw = if short { 720.0 } else { 620.0 };
        let grid = Rect::new(r.x, r.y + 30.0, gw, r.h - 30.0);
        let met = c.save.journey.cleared.iter().filter(|&&x| x).count();
        c.g.text(&up(&trf("album_met", &[&met, &JOURNEY.len()])), grid.x + grid.w * 0.5, r.y + 8.0, TextOpts::caps(13.0, BRASS).track(0.14));
        let cols = 8;
        let cw = grid.w / cols as f32;
        let rows = JOURNEY.len().div_ceil(cols);
        let ch = grid.h / rows as f32;
        for vrow in 0..rows {
            let y = grid.y + vrow as f32 * ch;
            // a faint plaque behind each venue's four
            for half in 0..2 {
                let v = (vrow * 2 + half) as u8;
                let px = grid.x + half as f32 * grid.w * 0.5;
                widgets::well(&mut c.g, Rect::new(px + 4.0, y + 4.0, grid.w * 0.5 - 8.0, ch - 8.0), 12.0);
                let label = data::venue_name(v);
                let (label, o) = (up(&label), TextOpts::caps(11.0, alpha(TEXT_DIM, 0.8)).track(0.1));
                let fs = c.g.fit_o(&label, &o, grid.w * 0.5 - 24.0);
                c.g.text(&label, px + grid.w * 0.25, y + 17.0, TextOpts { size: fs, ..o });
            }
        }
        let mut pick = None;
        for (i, st) in JOURNEY.iter().enumerate() {
            let (col, row) = (i % cols, i / cols);
            let cx = grid.x + (col as f32 + 0.5) * cw;
            let cy = grid.y + row as f32 * ch + ch * 0.5 + 4.0;
            let cell = Rect::new(cx - cw * 0.5 + 6.0, cy - ch * 0.5 + 18.0, cw - 12.0, ch - 26.0);
            let resp = c.ui.interact(hid(&("album-cell", i)), cell, true);
            if resp.clicked {
                pick = Some(i);
            }
            let known = c.save.journey.cleared[i];
            let selected = i == self.sel;
            let pop = out_cubic((self.t - 0.05 - i as f32 * 0.008) / 0.3).clamp(0.0, 1.0);
            let d = if short { 48.0 } else { 54.0 } * (0.85 + 0.15 * pop) + resp.hover_t * 4.0;
            // a long name takes two lines under a portrait raised a little, rather than
            // shrinking past reading
            let name = if known { st.name } else { "???" };
            let fs = c.g.fit(name, 14.0, Style::Bold, cw - 8.0);
            let lines = if fs < 14.0 * 0.85 && name.contains(' ') { c.g.fit_lines(name, 12.5, Style::Bold, cw - 8.0, 2).1 } else { vec![name.to_string()] };
            let two = lines.len() > 1;
            let (fs, fy, d, ny) = match (two, short) {
                (true, false) => (12.5, cy - 8.0, d * 0.88, 33.0),
                (false, false) => (fs, cy - 2.0, d, 39.0),
                (true, true) => (12.5, cy - 4.0, d * 0.88, 30.0),
                (false, true) => (fs, cy + 1.0, d, 35.0),
            };
            c.g.push_alpha(pop);
            if selected {
                c.g.glow(cx, fy, d * 1.3, hexa(0xffd890, 0.16));
                c.g.ring(cx, fy, d * 0.5 + 5.0, 2.0, BRASS_HI);
            }
            if known {
                widgets::avatar(c, cx, fy, d, &Self::look(i), false);
            } else {
                c.g.circle(cx, fy, d * 0.5, Fill::v(hex(0x2a221b), hex(0x17120e)));
                c.g.ring(cx, fy, d * 0.5, 1.0, alpha(BRASS, 0.25 + resp.hover_t * 0.3));
                c.g.text("?", cx, fy, TextOpts::title(28.0).color(alpha(TEXT_DIM, 0.5)));
            }
            let ink = if selected { BRASS_HI } else if known { TEXT } else { TEXT_FAINT };
            let lh = crate::gfx::text::scaled(&c.g, fs) * 0.95;
            for (k, l) in lines.iter().enumerate() {
                c.g.text(l, cx, fy + ny + k as f32 * lh, TextOpts::body(fs, ink).style(Style::Bold).center());
            }
            if known && !c.save.journey.album_seen.contains(&(i as u16)) {
                widgets::dot(&mut c.g, cx + d * 0.4, fy - d * 0.34, 0);
            }
            c.g.pop();
        }
        if let Some(i) = pick
            && i != self.sel
        {
            self.sel = i;
            self.picked = 0.0;
            c.ui.sound(crate::ui::UiSound::Tap);
        }
        // arrows step through the album (Escape or B closes it)
        c.ui.nav_hold();
        if c.ui.key(KeyCode::Right) || c.ui.key(KeyCode::Down) {
            self.sel = (self.sel + 1) % JOURNEY.len();
            self.picked = 0.0;
        } else if c.ui.key(KeyCode::Left) || c.ui.key(KeyCode::Up) {
            self.sel = (self.sel + JOURNEY.len() - 1) % JOURNEY.len();
            self.picked = 0.0;
        }

        self.page(c, Rect::new(r.x + gw + 30.0, r.y, r.w - gw - 30.0, r.h));
        widgets::modal_end(c);
        !close
    }

    /// The selected character's page, on paper.
    fn page(&self, c: &mut Ctx, p: Rect) {
        let i = self.sel;
        let st = &JOURNEY[i];
        let venue = (i / STAGES_PER_VENUE) as u8;
        let known = c.save.journey.cleared[i];
        widgets::sheet(&mut c.g, p, 14.0);
        let cx = p.x + p.w * 0.5;
        let k = out_cubic(self.picked / 0.3);
        c.g.push_alpha(k);
        c.g.push_offset(0.0, (1.0 - k) * 6.0);
        // a phone's short screen: the same page, tighter
        let short = c.g.compact();
        let (ay, asz, ny, ns, py_, sy, sty, ss, sstep, smax) =
            if short { (112.0, 120.0, 200.0, 30.0, 232.0, 260.0, 296.0, 17.0, 23.0, 6) } else { (140.0, 150.0, 246.0, 34.0, 282.0, 314.0, 356.0, 18.0, 25.0, 8) };
        c.art.draw(&mut c.g, Art::Venue(venue), cx, p.y + ay + 10.0, p.w * 0.8, alpha(WHITE, 0.07));
        let stage = trf("stage_n", &[&(i % STAGES_PER_VENUE + 1), &STAGES_PER_VENUE]);
        c.g.text(&up(&format!("{}  ·  {}", data::venue_name(venue), stage)), cx, p.y + 30.0, TextOpts::caps(13.0, TEXT_MUTED).track(0.12));
        let py = p.y + ay;
        if known {
            widgets::avatar(c, cx, py, asz, &Self::look(i), false);
        } else {
            c.g.circle(cx, py, asz * 0.5, Fill::v(hex(0x3a3027), hex(0x241c15)));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx, py, 46.0, alpha(hex(0xd8c8a8), 0.6));
        }
        let name = if known { st.name } else { "???" };
        c.g.text(name, cx, p.y + ny, TextOpts::body(ns, TEXT_DARK).style(Style::Display).center());
        if !known {
            let hint = trf("album_locked", &[&data::venue_name(venue)]);
            let lines = c.g.wrap(&hint, 19.0, Style::Italic, p.w - 90.0);
            for (n, l) in lines.iter().enumerate() {
                c.g.text(l, cx, p.y + ny + 54.0 + n as f32 * 26.0, TextOpts::body(19.0, TEXT_MUTED).style(Style::Italic).center());
            }
            c.g.pop();
            c.g.pop();
            return;
        }
        // persona and stars
        let persona = up(PERSONAS[i].name());
        c.g.text(&persona, cx, p.y + py_, TextOpts::caps(13.0, BRASS_LO).track(0.18));
        let stars = c.save.journey.stars[i];
        for s in 0..3u8 {
            widgets::star(c, cx + (s as f32 - 1.0) * 30.0, p.y + sy, 26.0, s < stars);
        }
        // story
        let story = data::character_story(i);
        let lines = c.g.wrap(story, ss, Style::Regular, p.w - 70.0);
        let mut y = p.y + sty;
        for l in lines.iter().take(smax) {
            c.g.text(l, p.x + 35.0, y, TextOpts::body(ss, TEXT_DARK).style(Style::Regular).left());
            y += sstep;
        }
        // catchphrase
        let quote = format!("“{}”", data::character_quote(i));
        let qlines = c.g.wrap(&quote, 20.0, Style::Italic, p.w - 90.0);
        let qy = (y + 16.0).max(p.y + p.h - 40.0 - (qlines.len() as f32 - 1.0) * 26.0);
        widgets::ornament(&mut c.g, cx, qy - 26.0, 160.0, alpha(BRASS_LO, 0.7));
        for (n, l) in qlines.iter().enumerate() {
            c.g.text(l, cx, qy + n as f32 * 26.0, TextOpts::body(20.0, BRASS_LO).style(Style::Italic).center());
        }
        c.g.pop();
        c.g.pop();
    }
}
