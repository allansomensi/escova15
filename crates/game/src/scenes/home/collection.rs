//! The collection: every card back, table, avatar, frame and escova effect, by kind.
//! Owned pieces are equipped from here; the rest are bought at a fixed price or earned.

use macroquad::prelude::*;

use super::{coin_pill, page_bar, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{Item, Kind};
use crate::gfx::*;
use crate::i18n::{tr, trn, up};
use crate::overlays::{draw_item, item_tile, ItemView, Overlay};
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, Scroll};

pub struct CollectionPage {
    kind: usize,
    scroll: Scroll,
    t: f32,
    switched: f32,
}

impl CollectionPage {
    pub fn new() -> CollectionPage {
        CollectionPage { kind: 0, scroll: Scroll::new(), t: 0.0, switched: 0.0 }
    }

    pub fn update(&mut self, c: &mut Ctx, a: f32) -> Option<Page> {
        let dt = c.g.dt;
        self.t += dt;
        self.switched += dt;
        let (w, h) = (c.g.w, c.g.h);
        c.g.backdrop(hex(0x34261b), hex(0x110c09), hexa(0xffffff, 0.06));
        c.g.push_alpha(a);
        let side = Rect::new(36.0, TOP + 26.0, 320.0, h - TOP - 56.0);
        let featured = self.side(c, side);
        let grid = Rect::new(side.x + side.w + 30.0, TOP + 26.0, w - (side.x + side.w + 30.0) - 36.0, h - TOP - 46.0);
        // a phone's short screen has no room under the kinds for the day's piece: it heads
        // the grid instead
        self.grid(c, grid, !featured);
        c.g.pop();
        let back = page_bar(c, tr("collection"));
        coin_pill(c, w - 30.0, TOP * 0.5);
        if back {
            return Some(Page::Table);
        }
        None
    }

    /// The kinds, and today's featured piece under them when there is room for it (returns
    /// whether there was).
    fn side(&mut self, c: &mut Ctx, r: Rect) -> bool {
        widgets::well(&mut c.g, r, 12.0);
        let all = Item::all();
        let owned = all.iter().filter(|i| c.save.owns(**i)).count();
        let ix = r.x + 22.0;
        let iw = r.w - 44.0;
        widgets::section(c, ix, r.y + 28.0, tr("pieces"), iw);
        widgets::bar_brass(&mut c.g, Rect::new(ix, r.y + 50.0, iw - 70.0, 8.0), owned as f32 / all.len() as f32);
        c.g.text(&format!("{owned}/{}", all.len()), ix + iw, r.y + 54.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Black).right());
        for (i, k) in Kind::ALL.iter().enumerate() {
            let row = Rect::new(r.x + 12.0, r.y + 78.0 + i as f32 * 53.0, r.w - 24.0, 48.0);
            let sel = self.kind == i;
            let resp = c.ui.interact(hid(&("kind", i)), row, true);
            crate::a11y::role(crate::a11y::Role::Choice(sel));
            let hl = c.ui.smooth(hid(&("kind-hl", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            c.g.rrect(row.x, row.y, row.w, row.h, 8.0, hexa(0xf3dfa2, 0.03 + hl * 0.07 + resp.hover_t * 0.04));
            if hl > 0.01 {
                c.g.rrect(row.x, row.y + 10.0, 3.0, row.h - 20.0, 1.5, alpha(BRASS_HI, hl));
            }
            let col = mix(TEXT_DIM, BRASS_HI, hl);
            c.art.draw_fit(&mut c.g, Art::Icon(k.icon()), row.x + 32.0, row.y + row.h * 0.5, 26.0, col);
            let items: Vec<Item> = (0..k.count()).map(|id| Item::new(*k, id)).collect();
            let have = items.iter().filter(|i| c.save.owns(**i)).count();
            let count = format!("{have}/{}", items.len());
            c.g.text(&count, row.x + row.w - 14.0, row.y + row.h * 0.5, TextOpts::body(15.0, TEXT_FAINT).style(Style::Black).right());
            // the new-pieces dot sits just left of the count, and the name gives way to both
            // (large text, long names)
            let mut right = row.x + row.w - 14.0 - c.g.measure(&count, 15.0, Style::Black) - 8.0;
            let fresh = items.iter().filter(|i| c.save.fresh.contains(*i)).count() as u32;
            if fresh > 0 {
                let dr = widgets::dot_radius(fresh);
                widgets::dot(&mut c.g, right - dr, row.y + row.h * 0.5, fresh);
                right -= dr * 2.0 + 6.0;
            }
            let fs = c.g.fit(k.name(), 19.0, Style::Bold, right - row.x - 60.0);
            c.g.text(k.name(), row.x + 60.0, row.y + row.h * 0.5, TextOpts::body(fs, mix(TEXT, BRASS_HI, hl)).style(Style::Bold).left());
            if resp.clicked && !sel {
                c.ui.sound(crate::ui::UiSound::Tab);
                self.kind = i;
                self.scroll = Scroll::new();
                self.switched = 0.0;
            }
        }
        // today's featured piece
        let fy = r.y + 78.0 + Kind::ALL.len() as f32 * 53.0 + 10.0;
        let fr = Rect::new(r.x + 16.0, fy, r.w - 32.0, r.y + r.h - 16.0 - fy);
        if fr.h < 200.0 {
            return false;
        }
        let Some((it, price)) = c.save.featured(c.now) else { return true };
        widgets::sheet(&mut c.g, fr, 10.0);
        let cx = fr.x + fr.w * 0.5;
        c.g.text(&up(tr("featured_today")), cx, fr.y + 26.0, TextOpts::caps(13.0, hex(0x7a2430)).track(0.14));
        // what the player still lacks for it, over the button
        let missing = price - c.save.coins;
        let note = if missing > 0 { 20.0 } else { 0.0 };
        let size = (fr.h - 150.0 - note).min(fr.w - 60.0).max(60.0);
        draw_item(c, it, cx, fr.y + 46.0 + size * 0.5, size);
        widgets::tag(&mut c.g, fr.x + fr.w - 38.0, fr.y + 52.0, "-25%", WINE, 0.08);
        let name = it.name();
        let fs = c.g.fit(&name, 19.0, Style::Display, fr.w - 30.0);
        c.g.text(&name, cx, fr.y + fr.h - 80.0 - note, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        if missing > 0 {
            let s = trn("need_coins", missing as u64, &[&widgets::fmt_num(missing)]);
            let fs = c.g.fit(&s, 14.0, Style::Bold, fr.w - 30.0);
            c.g.text(&s, cx, fr.y + fr.h - 76.0, TextOpts::body(fs, TEXT_MUTED).center());
        }
        let br = Rect::new(fr.x + 24.0, fr.y + fr.h - 62.0, fr.w - 48.0, 48.0);
        let full = it.price().unwrap_or(price);
        let mut btn = Btn::new("").brass().cost(price).size(20.0);
        if full > price {
            btn = btn.was(full);
        }
        if widgets::button(c, "featured", br, btn) {
            let v = ItemView::new(c, it);
            c.push(Overlay::Item(Box::new(v)));
        }
        true
    }

    /// Today's featured piece as a banner across the top of the grid (a phone's short
    /// screen): the piece, its name, the cut and what the player still lacks, and its price.
    fn banner(&mut self, c: &mut Ctx, b: Rect) {
        let Some((it, price)) = c.save.featured(c.now) else { return };
        widgets::sheet(&mut c.g, b, 10.0);
        let cy = b.y + b.h * 0.5;
        let size = b.h - 14.0;
        draw_item(c, it, b.x + 16.0 + size * 0.5, cy, size);
        let full = it.price().unwrap_or(price);
        let bw = 250.0_f32.min(b.w * 0.36);
        let br = Rect::new(b.x + b.w - bw - 18.0, cy - 27.0, bw, 54.0);
        let mut btn = Btn::new("").brass().cost(price).size(20.0);
        if full > price {
            btn = btn.was(full);
        }
        if widgets::button(c, "featured", br, btn) {
            let v = ItemView::new(c, it);
            c.push(Overlay::Item(Box::new(v)));
        }
        let tx = b.x + 32.0 + size;
        let tw = br.x - 20.0 - tx;
        let label = up(tr("featured_today"));
        let lo = TextOpts::caps(13.0, hex(0x7a2430)).track(0.14).left();
        let lw = c.g.measure_o(&label, &lo).min(tw - 60.0);
        c.g.text(&label, tx, b.y + 24.0, TextOpts { size: c.g.fit_o(&label, &lo, tw - 60.0), ..lo });
        widgets::tag(&mut c.g, tx + lw + 38.0, b.y + 24.0, "-25%", WINE, 0.0);
        let name = it.name();
        let fs = c.g.fit(&name, 24.0, Style::Display, tw);
        c.g.text(&name, tx, cy + 2.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).left());
        let missing = price - c.save.coins;
        if missing > 0 {
            let s = trn("need_coins", missing as u64, &[&widgets::fmt_num(missing)]);
            let fs = c.g.fit(&s, 15.0, Style::Bold, tw);
            c.g.text(&s, tx, b.y + b.h - 20.0, TextOpts::body(fs, TEXT_MUTED).left());
        }
    }

    fn grid(&mut self, c: &mut Ctx, r: Rect, banner: bool) {
        let kind = Kind::ALL[self.kind];
        let items: Vec<Item> = (0..kind.count()).map(|id| Item::new(kind, id)).collect();
        let gap = 18.0;
        let cols = ((r.w + gap) / 210.0).floor().max(3.0) as usize;
        let cw = (r.w - gap * (cols - 1) as f32) / cols as f32;
        let ch = cw * 1.2;
        let rows = items.len().div_ceil(cols);
        // the day's piece, when it heads the grid, scrolls away with it
        let head = if banner && c.save.featured(c.now).is_some() { 112.0 } else { 0.0 };
        let content = head + rows as f32 * (ch + gap) + 20.0;
        self.scroll.update(&mut c.ui, r, content, true);
        let clip = Rect::new(r.x - 16.0, r.y - 8.0, r.w + 32.0, r.h + 16.0);
        c.g.push_clip(clip.x, clip.y, clip.w, clip.h);
        if head > 0.0 {
            let b = Rect::new(r.x, r.y + 8.0 - self.scroll.off, r.w, head - 18.0);
            if b.y + b.h > clip.y {
                self.banner(c, b);
            }
        }
        let mut open = None;
        for (i, it) in items.iter().enumerate() {
            let x = r.x + (i % cols) as f32 * (cw + gap);
            let y = r.y + 8.0 + head + (i / cols) as f32 * (ch + gap) - self.scroll.off;
            if y > r.y + r.h || y + ch < r.y {
                continue;
            }
            let k = out_cubic((self.switched - i as f32 * 0.02) / 0.3).clamp(0.0, 1.0);
            let tile = Rect::new(x, y + (1.0 - k) * 14.0, cw, ch);
            c.g.push_alpha(k);
            let resp = widgets::pressable_begin(c, hid(&("item", kind as u8, it.id)), tile, true);
            item_tile(c, *it, tile, resp.hover_t);
            widgets::pressable_end(c);
            c.g.pop();
            if resp.clicked {
                open = Some(*it);
            }
        }
        c.g.pop_clip();
        // the grid fades under the edges where more of it waits
        self.scroll.hints(&mut c.g, clip, [hexa(0x0c0907, 0.8), hexa(0x0c0907, 0.92)], 4.0);
        if let Some(it) = open {
            let v = ItemView::new(c, it);
            c.push(Overlay::Item(Box::new(v)));
        }
    }
}
