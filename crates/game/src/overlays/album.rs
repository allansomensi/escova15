//! The album of Journey characters: everyone the player has beaten, with their story, and the
//! secret masters: a riddle of when they come until the player has met them.

use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, Hidden, JOURNEY, PERSONAS, STAGES_PER_VENUE};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets;

/// Pages of the album: the Journey's characters, then the secret masters.
const PAGES: usize = JOURNEY.len() + Hidden::ALL.len();

/// The secret master on page `i`, if it is one of theirs.
fn hidden_at(i: usize) -> Option<Hidden> {
    i.checked_sub(JOURNEY.len()).and_then(|k| Hidden::ALL.get(k).copied())
}

fn hidden_look(h: Hidden) -> Look {
    Look { avatar: h.portrait(), frame: h.frame(), card_back: 0, level: 60 }
}

pub struct Album {
    t: f32,
    /// The page shown (see [`PAGES`]).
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
        if c.save.journey.cleared.get(self.sel).copied().unwrap_or(false) && c.save.journey.album_seen.insert(self.sel as u16) {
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
        // the venues' rows, then a lower one for the secret masters
        let ch = grid.h / (rows as f32 + 0.86);
        let sh = grid.h - ch * rows as f32;
        // friends met and not looked at yet
        let unseen = |c: &Ctx, i: usize| c.save.journey.cleared[i] && !c.save.journey.album_seen.contains(&(i as u16));
        // (a venue's name, over its four faces)
        let title = if short { 13.0 } else { 17.0 };
        for vrow in 0..rows {
            let y = grid.y + vrow as f32 * ch;
            // a faint plaque behind each venue's four
            for half in 0..2 {
                let v = (vrow * 2 + half) as u8;
                let px = grid.x + half as f32 * grid.w * 0.5;
                widgets::well(&mut c.g, Rect::new(px + 4.0, y + 4.0, grid.w * 0.5 - 8.0, ch - 8.0), 12.0);
                // a venue with new friends says so once, quietly: its name lit in brass, a
                // bead before it (and a small one on each new face)
                let first = v as usize * STAGES_PER_VENUE;
                let fresh = (first..(first + STAGES_PER_VENUE).min(JOURNEY.len())).any(|i| unseen(c, i));
                let label = data::venue_name(v);
                let ink = if fresh { BRASS_HI } else { alpha(TEXT_DIM, 0.8) };
                let (label, o) = (up(&label), TextOpts::caps(11.0, ink).track(0.1));
                let fs = c.g.fit_o(&label, &o, grid.w * 0.5 - 44.0);
                c.g.text(&label, px + grid.w * 0.25, y + title, TextOpts { size: fs, ..o });
                if fresh {
                    let lw = c.g.measure_o(&label, &TextOpts { size: fs, ..o });
                    widgets::soft_dot(&mut c.g, px + grid.w * 0.25 - lw * 0.5 - 12.0, y + title);
                }
            }
        }
        let mut pick = self.secret_row(c, Rect::new(grid.x, grid.y + ch * rows as f32, grid.w, sh), short);
        for i in 0..JOURNEY.len() {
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
            let d = if short { 38.0 } else { 54.0 } * (0.85 + 0.15 * pop) + resp.hover_t * 4.0;
            // a long name takes two lines under a portrait raised a little, rather than
            // shrinking past reading
            let name = if known { data::stage_name(i) } else { "???" };
            let fs = c.g.fit(name, 14.0, Style::Bold, cw - 8.0);
            let lines = if fs < 14.0 * 0.85 && name.contains(' ') { c.g.fit_lines(name, 12.5, Style::Bold, cw - 8.0, 2).1 } else { vec![name.to_string()] };
            let two = lines.len() > 1;
            let (fs, fy, d, ny) = match (two, short) {
                (true, false) => (12.5, cy - 3.0, d * 0.86, 30.0),
                (false, false) => (fs, cy - 2.0, d, 39.0),
                (true, true) => (12.0, cy - 6.0, d * 0.88, 23.0),
                (false, true) => (fs, cy - 1.0, d, 28.0),
            };
            c.g.push_alpha(pop);
            if selected {
                c.g.glow(cx, fy, d * 1.3, hexa(0xffd890, 0.16));
                c.g.ring(cx, fy, d * 0.5 + if short { 3.0 } else { 5.0 }, 2.0, BRASS_HI);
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
            if unseen(c, i) {
                let (bx, by) = (cx + d * 0.38, fy - d * 0.36);
                c.g.circle(bx, by + 1.0, 3.5, hexa(0x000000, 0.4));
                c.g.circle(bx, by, 3.2, Fill::v(BRASS_HI, BRASS));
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
            self.sel = (self.sel + 1) % PAGES;
            self.picked = 0.0;
        } else if c.ui.key(KeyCode::Left) || c.ui.key(KeyCode::Up) {
            self.sel = (self.sel + PAGES - 1) % PAGES;
            self.picked = 0.0;
        }

        let page = Rect::new(r.x + gw + 30.0, r.y, r.w - gw - 30.0, r.h);
        match hidden_at(self.sel) {
            Some(h) => self.hidden_page(c, page, h),
            None => self.page(c, page),
        }
        widgets::modal_end(c);
        !close
    }

    /// The row of the secret masters under the venues': a face once met, a question mark
    /// until then, a small check once beaten. Returns a page clicked.
    fn secret_row(&self, c: &mut Ctx, row: Rect, short: bool) -> Option<usize> {
        let j = &c.save.journey;
        let met = Hidden::ALL.iter().filter(|h| j.hidden_met.contains(&(h.index() as u8))).count();
        widgets::well(&mut c.g, Rect::new(row.x + 4.0, row.y + 4.0, row.w - 8.0, row.h - 8.0), 12.0);
        let label = up(&format!("{}  ·  {}", tr("hidden_title"), trf("hidden_count", &[&met, &Hidden::ALL.len()])));
        let o = TextOpts::caps(11.0, if met > 0 { BRASS_HI } else { alpha(TEXT_DIM, 0.8) }).track(0.1);
        let o = o.size(c.g.fit_o(&label, &o, row.w - 40.0));
        c.g.text(&label, row.x + row.w * 0.5, row.y + if short { 13.0 } else { 17.0 }, o);
        let mut pick = None;
        let step = row.w / 4.0;
        for (n, h) in Hidden::ALL.into_iter().enumerate() {
            let i = JOURNEY.len() + n;
            let cx = row.x + step * (n as f32 + 0.5) + step * 0.5;
            let d = if short { 28.0 } else { 46.0 };
            let fy = row.y + if short { 36.0 } else { 27.0 + d * 0.5 };
            let cell = Rect::new(cx - step * 0.45, row.y + 20.0, step * 0.9, row.h - 26.0);
            let resp = c.ui.interact(hid(&("album-hidden", n)), cell, true);
            if resp.clicked {
                pick = Some(i);
            }
            let known = c.save.journey.hidden_met.contains(&(h.index() as u8));
            let beaten = c.save.journey.hidden_beaten.contains(&(h.index() as u8));
            let selected = i == self.sel;
            let d = d + resp.hover_t * 3.0;
            if selected {
                c.g.glow(cx, fy, d * 1.3, hexa(0xffd890, 0.16));
                c.g.ring(cx, fy, d * 0.5 + if short { 3.0 } else { 5.0 }, 2.0, BRASS_HI);
            }
            if known {
                widgets::avatar(c, cx, fy, d, &hidden_look(h), false);
            } else {
                c.g.circle(cx, fy, d * 0.5, Fill::v(hex(0x2a221b), hex(0x17120e)));
                c.g.ring(cx, fy, d * 0.5, 1.0, alpha(BRASS, 0.25 + resp.hover_t * 0.3));
                c.g.text("?", cx, fy, TextOpts::title(24.0).color(alpha(TEXT_DIM, 0.5)));
            }
            if beaten {
                let (bx, by) = (cx + d * 0.38, fy - d * 0.36);
                c.g.circle(bx, by, 8.0, Fill::v(BRASS_HI, BRASS));
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), bx, by, 10.0, hex(0x241a0e));
            }
            let name = if known { h.name() } else { tr("hidden_unknown") };
            let ink = if selected { BRASS_HI } else if known { TEXT } else { TEXT_FAINT };
            let fs = c.g.fit(name, 13.0, Style::Bold, step - 8.0);
            c.g.text(name, cx, fy + d * 0.5 + if short { 9.0 } else { 12.0 }, TextOpts::body(fs, ink).style(Style::Bold).center());
        }
        pick
    }

    /// A secret master's page: the riddle of when they come until met, then their story.
    fn hidden_page(&self, c: &mut Ctx, p: Rect, h: Hidden) {
        let known = c.save.journey.hidden_met.contains(&(h.index() as u8));
        let beaten = c.save.journey.hidden_beaten.contains(&(h.index() as u8));
        widgets::sheet(&mut c.g, p, 14.0);
        let cx = p.x + p.w * 0.5;
        let k = out_cubic(self.picked / 0.3);
        c.g.push_alpha(k);
        c.g.push_offset(0.0, (1.0 - k) * 6.0);
        let short = c.g.compact();
        let (ay, asz, ny, ns, py_, sy, sty, ss, sstep, smax) =
            if short { (92.0, 92.0, 160.0, 28.0, 187.0, 213.0, 246.0, 17.0, 22.0, 7) } else { (140.0, 150.0, 246.0, 34.0, 282.0, 316.0, 360.0, 18.0, 25.0, 8) };
        c.art.draw(&mut c.g, Art::Venue(h.venue()), cx, p.y + ay + 10.0, p.w * 0.8, alpha(WHITE, 0.07));
        c.g.text(&up(&format!("{}  ·  {}", tr("hidden_badge"), data::venue_name(h.venue()))), cx, p.y + 30.0, TextOpts::caps(13.0, TEXT_MUTED).track(0.12));
        let py = p.y + ay;
        if known {
            widgets::avatar(c, cx, py, asz, &hidden_look(h), false);
        } else {
            c.g.circle(cx, py, asz * 0.5, Fill::v(hex(0x3a3027), hex(0x241c15)));
            c.g.text("?", cx, py, TextOpts::title(64.0).color(alpha(hex(0xd8c8a8), 0.6)));
        }
        let name = if known { h.name() } else { tr("hidden_unknown") };
        let fs = c.g.fit(name, ns, Style::Display, p.w - 40.0);
        c.g.text(name, cx, p.y + ny, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        if !known {
            // the riddle of when and where they come
            let lines = c.g.wrap(h.hint(), 19.0, Style::Italic, p.w - 90.0);
            for (n, l) in lines.iter().enumerate() {
                c.g.text(l, cx, p.y + ny + 54.0 + n as f32 * 26.0, TextOpts::body(19.0, TEXT_MUTED).style(Style::Italic).center());
            }
            c.g.pop();
            c.g.pop();
            return;
        }
        c.g.text(&up(super::play::level_name(h.level())), cx, p.y + py_, TextOpts::caps(13.0, BRASS_LO).track(0.18));
        // the prize once beaten, else the riddle again: when to find them
        let (line, style) = if beaten { (h.prize().name(), Style::Bold) } else { (h.hint().to_string(), Style::Italic) };
        let (lfs, lines) = c.g.fit_lines(&line, 16.0, style, p.w - 90.0, 2);
        let mut y = p.y + sy - (lines.len() as f32 - 1.0) * 10.0;
        if beaten {
            let lw = c.g.measure(&line, lfs, style);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), cx - lw * 0.5 - 14.0, y, 16.0, BRASS_LO);
        }
        for l in &lines {
            c.g.text(l, cx, y, TextOpts::body(lfs, if beaten { BRASS_LO } else { TEXT_MUTED }).style(style).center());
            y += 20.0;
        }
        // story
        let (fs, lines) = c.g.fit_lines(h.story(), ss, Style::Regular, p.w - 70.0, smax);
        let mut y = p.y + sty;
        for l in &lines {
            c.g.text(l, p.x + 35.0, y, TextOpts::body(fs, TEXT_DARK).style(Style::Regular).left());
            y += sstep;
        }
        let quote = format!("“{}”", h.quote());
        let qlines = c.g.wrap(&quote, 20.0, Style::Italic, p.w - 90.0);
        let qy = (y + 16.0).max(p.y + p.h - 40.0 - (qlines.len() as f32 - 1.0) * 26.0);
        widgets::ornament(&mut c.g, cx, qy - 26.0, 160.0, alpha(BRASS_LO, 0.7));
        for (n, l) in qlines.iter().enumerate() {
            c.g.text(l, cx, qy + n as f32 * 26.0, TextOpts::body(20.0, BRASS_LO).style(Style::Italic).center());
        }
        c.g.pop();
        c.g.pop();
    }

    /// The selected character's page, on paper.
    fn page(&self, c: &mut Ctx, p: Rect) {
        let i = self.sel;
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
            if short { (92.0, 92.0, 160.0, 28.0, 187.0, 211.0, 241.0, 17.0, 22.0, 7) } else { (140.0, 150.0, 246.0, 34.0, 282.0, 314.0, 356.0, 18.0, 25.0, 8) };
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
        let name = if known { data::stage_name(i) } else { "???" };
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
        let (fs, lines) = c.g.fit_lines(story, ss, Style::Regular, p.w - 70.0, smax);
        let mut y = p.y + sty;
        for l in &lines {
            c.g.text(l, p.x + 35.0, y, TextOpts::body(fs, TEXT_DARK).style(Style::Regular).left());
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
