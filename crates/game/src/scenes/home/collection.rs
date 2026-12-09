//! The collection: every card back, table, avatar, frame and escova effect, by kind.
//! Owned pieces are equipped from here; the rest are bought at a fixed price or earned.

use macroquad::prelude::*;

use super::{coin_pill, page_bar, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{Item, Kind};
use crate::gfx::*;
use crate::i18n::{tr, up};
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
        self.side(c, side);
        let grid = Rect::new(side.x + side.w + 30.0, TOP + 26.0, w - (side.x + side.w + 30.0) - 36.0, h - TOP - 46.0);
        self.grid(c, grid);
        c.g.pop();
        let back = page_bar(c, tr("collection"));
        coin_pill(c, w - 30.0, TOP * 0.5);
        if back {
            return Some(Page::Table);
        }
        None
    }

    fn side(&mut self, c: &mut Ctx, r: Rect) {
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
            let hl = c.ui.smooth(hid(&("kind-hl", i)), if sel { 1.0 } else { 0.0 }, 14.0);
            c.g.rrect(row.x, row.y, row.w, row.h, 8.0, hexa(0xf3dfa2, 0.03 + hl * 0.07 + resp.hover_t * 0.04));
            if hl > 0.01 {
                c.g.rrect(row.x, row.y + 10.0, 3.0, row.h - 20.0, 1.5, alpha(BRASS_HI, hl));
            }
            let col = mix(TEXT_DIM, BRASS_HI, hl);
            c.art.draw_fit(&mut c.g, Art::Icon(k.icon()), row.x + 32.0, row.y + row.h * 0.5, 26.0, col);
            c.g.text(k.name(), row.x + 60.0, row.y + row.h * 0.5, TextOpts::body(19.0, mix(TEXT, BRASS_HI, hl)).style(Style::Bold).left());
            let items: Vec<Item> = (0..k.count()).map(|id| Item::new(*k, id)).collect();
            let have = items.iter().filter(|i| c.save.owns(**i)).count();
            c.g.text(&format!("{have}/{}", items.len()), row.x + row.w - 14.0, row.y + row.h * 0.5, TextOpts::body(15.0, TEXT_FAINT).style(Style::Black).right());
            let fresh = items.iter().filter(|i| c.save.fresh.contains(*i)).count() as u32;
            if fresh > 0 {
                widgets::dot(&mut c.g, row.x + row.w - 66.0, row.y + row.h * 0.5, fresh);
            }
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
            return;
        }
        let Some((it, price)) = c.save.featured(c.now) else { return };
        widgets::sheet(&mut c.g, fr, 10.0);
        let cx = fr.x + fr.w * 0.5;
        c.g.text(&up(tr("featured_today")), cx, fr.y + 26.0, TextOpts::caps(13.0, hex(0x7a2430)).track(0.14));
        let size = (fr.h - 150.0).min(fr.w - 60.0).max(60.0);
        draw_item(c, it, cx, fr.y + 46.0 + size * 0.5, size);
        widgets::tag(&mut c.g, fr.x + fr.w - 38.0, fr.y + 52.0, "-25%", WINE, 0.08);
        let name = it.name();
        let fs = c.g.fit(&name, 19.0, Style::Display, fr.w - 30.0);
        c.g.text(&name, cx, fr.y + fr.h - 80.0, TextOpts::body(fs, TEXT_DARK).style(Style::Display).center());
        let br = Rect::new(fr.x + 24.0, fr.y + fr.h - 62.0, fr.w - 48.0, 48.0);
        if widgets::button(c, "featured", br, Btn::new("").brass().cost(price).size(20.0)) {
            let v = ItemView::new(c, it);
            c.push(Overlay::Item(Box::new(v)));
        }
    }

    fn grid(&mut self, c: &mut Ctx, r: Rect) {
        let kind = Kind::ALL[self.kind];
        let items: Vec<Item> = (0..kind.count()).map(|id| Item::new(kind, id)).collect();
        let gap = 18.0;
        let cols = ((r.w + gap) / 210.0).floor().max(3.0) as usize;
        let cw = (r.w - gap * (cols - 1) as f32) / cols as f32;
        let ch = cw * 1.2;
        let rows = items.len().div_ceil(cols);
        let content = rows as f32 * (ch + gap) + 20.0;
        self.scroll.update(&mut c.ui, r, content, true);
        c.g.push_clip(r.x - 16.0, r.y - 8.0, r.w + 32.0, r.h + 16.0);
        let mut open = None;
        for (i, it) in items.iter().enumerate() {
            let x = r.x + (i % cols) as f32 * (cw + gap);
            let y = r.y + 8.0 + (i / cols) as f32 * (ch + gap) - self.scroll.off;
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
        if let Some(it) = open {
            let v = ItemView::new(c, it);
            c.push(Overlay::Item(Box::new(v)));
        }
    }
}
