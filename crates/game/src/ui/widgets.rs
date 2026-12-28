//! Classic Table widgets: brass and leather buttons, dark panels with fine brass rules,
//! ivory paper notes, thin progress bars, toggles, sliders, segmented choices, text fields,
//! portraits and toasts. Restrained shapes: small radii, thin lines, soft shadows.

use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use super::anim::*;
pub use super::text_edit::Accept;
use super::{hid, Resp, TextKey, ToastKind, UiSound};
use crate::app::Ctx;
use crate::assets::Art;
use crate::i18n::tr;
use crate::gfx::*;
// explicit: macroquad's prelude also exports a (bright yellow) GOLD
use crate::gfx::color::GOLD;

// ───────────────────────── buttons ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtnStyle {
    /// Polished brass, dark text: the main action.
    Brass,
    /// Dark leather with a brass edge: secondary actions.
    Dark,
    /// Green baize: play / confirm.
    Felt,
    /// Deep wine: leave, destructive.
    Wine,
    /// Outline only.
    Ghost,
    /// Ivory paper.
    Paper,
}

impl BtnStyle {
    /// (top, bottom, border)
    pub fn colors(self) -> (Color, Color, Color) {
        match self {
            BtnStyle::Brass => (hex(0xead08a), hex(0xb48a3c), hex(0x6e521c)),
            BtnStyle::Dark => (hex(0x3a3129), hex(0x231d18), alpha(BRASS, 0.55)),
            BtnStyle::Felt => (hex(0x2f7f58), hex(0x1b5539), alpha(BRASS, 0.6)),
            BtnStyle::Wine => (hex(0x983039), hex(0x611b22), alpha(BRASS, 0.5)),
            BtnStyle::Ghost => (hexa(0x000000, 0.0), hexa(0x000000, 0.0), alpha(BRASS, 0.6)),
            BtnStyle::Paper => (PAPER_TOP, PAPER_BOTTOM, PAPER_LINE),
        }
    }

    pub fn text_color(self) -> Color {
        match self {
            BtnStyle::Brass => hex(0x2a1d0e),
            BtnStyle::Paper => TEXT_DARK,
            BtnStyle::Ghost => BRASS_HI,
            _ => TEXT,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Btn<'a> {
    pub label: &'a str,
    pub style: BtnStyle,
    pub icon: Option<Icon>,
    pub art: Option<Art>,
    pub size: f32,
    pub enabled: bool,
    /// Slow shimmer to attract attention.
    pub pulse: bool,
    /// Second, smaller line under the label.
    pub sub: Option<&'a str>,
    /// Price: coin + amount (drawn instead of `sub`).
    pub cost: Option<String>,
    /// The usual price of a piece on offer, struck through before `cost`.
    pub was: Option<String>,
    pub sound: bool,
}

impl<'a> Btn<'a> {
    pub fn new(label: &'a str) -> Btn<'a> {
        Btn { label, style: BtnStyle::Dark, icon: None, art: None, size: 0.0, enabled: true, pulse: false, sub: None, cost: None, was: None, sound: true }
    }
    pub fn style(mut self, s: BtnStyle) -> Self {
        self.style = s;
        self
    }
    pub fn brass(self) -> Self {
        self.style(BtnStyle::Brass)
    }
    pub fn felt(self) -> Self {
        self.style(BtnStyle::Felt)
    }
    pub fn wine(self) -> Self {
        self.style(BtnStyle::Wine)
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn art(mut self, a: Art) -> Self {
        self.art = Some(a);
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn pulse(mut self, p: bool) -> Self {
        self.pulse = p;
        self
    }
    pub fn cost(mut self, amount: i64) -> Self {
        self.cost = Some(fmt_num(amount));
        self
    }
    /// A price cut: `amount` is the usual price, struck through before the [`Btn::cost`].
    pub fn was(mut self, amount: i64) -> Self {
        self.was = Some(fmt_num(amount));
        self
    }
}

/// Draws a button body (no interaction). `press` and `hover` 0..1.
pub fn draw_button_body(g: &mut Gfx, r: Rect, style: BtnStyle, press: f32, hover: f32) {
    let (top, bottom, border) = style.colors();
    let rad = (r.h * 0.16).min(12.0);
    let dy = press * 1.5;
    if style != BtnStyle::Ghost {
        g.soft_rect(r.x + 1.0, r.y + 4.0 - dy, r.w - 2.0, r.h, rad, 8.0, hexa(0x000000, 0.45 * (1.0 - press * 0.5)));
    }
    let r = Rect::new(r.x, r.y + dy, r.w, r.h);
    let lift = hover * 0.08 - press * 0.06;
    let (t2, b2) = if lift >= 0.0 { (lighten(top, lift), lighten(bottom, lift)) } else { (darken(top, -lift), darken(bottom, -lift)) };
    if style == BtnStyle::Ghost {
        g.rrect(r.x, r.y, r.w, r.h, rad, hexa(0xf3dfa2, 0.05 + hover * 0.07));
    } else {
        g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(t2, b2));
    }
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.5, mix(border, BRASS_HI, hover * 0.35));
    // fine light line along the top edge
    if style != BtnStyle::Ghost {
        let hl = if style == BtnStyle::Brass || style == BtnStyle::Paper { 0.55 } else { 0.14 };
        g.rrect(r.x + rad * 0.6, r.y + 1.5, r.w - rad * 1.2, 1.2, 0.6, hexa(0xffffff, hl));
    }
}

/// Text button. Returns true when clicked.
pub fn button(c: &mut Ctx, id: impl std::hash::Hash, r: Rect, b: Btn) -> bool {
    let id = hid(&("btn", hid(&id)));
    let resp = c.ui.interact(id, r, b.enabled);
    draw_button(c, r, &b, &resp);
    if resp.clicked && b.sound {
        c.ui.sound(UiSound::Tap);
    }
    resp.clicked
}

fn draw_button(c: &mut Ctx, r: Rect, b: &Btn, resp: &Resp) {
    let style = b.style;
    let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    let scale = 1.0 - resp.press_t * 0.015;
    c.g.push_scale(scale, cx, cy);
    if !b.enabled {
        c.g.push_alpha(0.45);
    }
    draw_button_body(&mut c.g, r, style, resp.press_t, resp.hover_t);
    if b.pulse && b.enabled {
        // a slow sheen sweeping across
        let p = (c.g.t * 0.45).fract();
        if p < 0.5 {
            let x = r.x + r.w * (p * 2.0 * 1.4 - 0.2);
            c.g.push_clip(r.x, r.y, r.w, r.h);
            c.g.rrect_rot(x, cy, 26.0, r.h * 2.2, 4.0, 0.35, hexa(0xffffff, if style == BtnStyle::Brass { 0.32 } else { 0.10 }));
            c.g.pop_clip();
        }
    }
    let dy = resp.press_t * 1.5;
    let size = if b.size > 0.0 { b.size } else { (r.h * 0.34).min(26.0) };
    let tc = style.text_color();
    let has_sub = b.sub.is_some() || b.cost.is_some();
    let ly = cy + dy - if has_sub { size * 0.45 } else { 0.0 };
    let mut opts = TextOpts::caps(size, tc).track(0.08);
    let icon_h = size * 1.25;
    let gap = if b.label.is_empty() { 0.0 } else { size * 0.45 };
    let has_icon = b.icon.is_some() || b.art.is_some();
    let avail = r.w - 28.0 - if has_icon { icon_h + gap } else { 0.0 };
    let tw0 = c.g.measure_o(b.label, &opts);
    if tw0 > avail && tw0 > 0.0 {
        opts.size = (size * avail / tw0).max(size * 0.55);
    }
    let tw = if b.label.is_empty() { 0.0 } else { c.g.measure_o(b.label, &opts) };
    let total = tw + if has_icon { icon_h + gap } else { 0.0 };
    let mut x = cx - total * 0.5;
    if has_icon {
        match (b.art, b.icon) {
            (Some(a), _) => c.art.draw_fit(&mut c.g, a, x + icon_h * 0.5, ly, icon_h, WHITE),
            (None, Some(i)) => c.art.draw_fit(&mut c.g, Art::Icon(i), x + icon_h * 0.5, ly, icon_h, tc),
            _ => {}
        }
        x += icon_h + gap;
    }
    if !b.label.is_empty() {
        c.g.text(b.label, x, ly, opts.left());
    }
    if let Some(amount) = &b.cost {
        let s2 = size * 0.92;
        // the usual price, smaller and struck through, before the coin
        let sw = b.was.as_ref().map_or(0.0, |was| c.g.measure(was, s2 * 0.8, Style::Bold) + s2 * 0.5);
        let w = sw + c.g.measure(amount, s2, Style::Black) + s2 * 1.35;
        let x0 = cx - w * 0.5;
        // a price-only button carries the price on its centre line
        let y2 = cy + dy + if b.label.is_empty() && !has_icon { 0.0 } else { size * 0.6 };
        if let Some(was) = &b.was {
            let ww = c.g.measure(was, s2 * 0.8, Style::Bold);
            let ink = alpha(tc, 0.6);
            c.g.text(was, x0, y2, TextOpts::body(s2 * 0.8, ink).left());
            c.g.rrect_rot(x0 + ww * 0.5, y2, ww + 4.0, 1.4, 0.7, -0.12, ink);
        }
        let x0 = x0 + sw;
        c.art.draw_fit(&mut c.g, Art::Coin, x0 + s2 * 0.55, y2, s2 * 1.1, WHITE);
        c.g.text(amount, x0 + s2 * 1.35, y2, TextOpts::body(s2, tc).style(Style::Black));
    } else if let Some(sub) = b.sub {
        let s2 = size * 0.78;
        let fs2 = c.g.fit(sub, s2, Style::Bold, r.w - 24.0);
        c.g.text(sub, cx, cy + dy + size * 0.62, TextOpts::body(fs2, alpha(tc, 0.75)).center());
    }
    if !b.enabled {
        c.g.pop();
    }
    c.g.pop();
}

/// Round icon button (close, settings, back...).
pub fn icon_button(c: &mut Ctx, id: impl std::hash::Hash, cx: f32, cy: f32, size: f32, icon: Icon, style: BtnStyle) -> bool {
    let r = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size);
    let id = hid(&("ibtn", hid(&id)));
    let resp = c.ui.interact(id, r, true);
    if crate::a11y::on() {
        crate::a11y::name(icon_name(icon));
    }
    let (top, bottom, border) = style.colors();
    let rad = size * 0.5;
    let dy = resp.press_t * 1.5;
    if style != BtnStyle::Ghost {
        c.g.circle(cx, cy + 3.0, rad + 1.0, hexa(0x000000, 0.35));
        let lift = resp.hover_t * 0.08 - resp.press_t * 0.06;
        c.g.circle(cx, cy + dy, rad, Fill::v(lighten(top, lift.max(0.0)), darken(bottom, (-lift).max(0.0))));
    } else {
        c.g.circle(cx, cy + dy, rad, hexa(0xf3dfa2, resp.hover_t * 0.08));
    }
    c.g.ring(cx, cy + dy, rad - 0.75, 1.5, mix(border, BRASS_HI, resp.hover_t * 0.4));
    let tint = if style == BtnStyle::Dark || style == BtnStyle::Ghost { mix(BRASS_HI, TEXT, resp.hover_t) } else { style.text_color() };
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy + dy, size * 0.5, tint);
    if resp.clicked {
        c.ui.sound(if icon == Icon::Close || icon == Icon::ArrowLeft { UiSound::Back } else { UiSound::Tap });
    }
    resp.clicked
}

/// What an icon that stands for a word says to a screen reader.
fn icon_name(icon: Icon) -> &'static str {
    tr(match icon {
        Icon::Close => "a11y_close",
        Icon::ArrowLeft => "a11y_back",
        Icon::Exit => "quit",
        Icon::Gear => "settings",
        Icon::Medal => "achievements",
        Icon::Album => "album",
        Icon::Pencil => "a11y_edit",
        Icon::Globe => "country",
        Icon::Copy => "a11y_copy",
        Icon::Refresh => "a11y_refresh",
        Icon::Chat => "a11y_chat",
        _ => "a11y_button",
    })
}

/// Flat hit area with a gentle hover lift applied to whatever the caller draws between
/// `pressable_begin` and `pressable_end`.
pub fn pressable_begin(c: &mut Ctx, id: u64, r: Rect, enabled: bool) -> Resp {
    let resp = c.ui.interact(id, r, enabled);
    let scale = 1.0 + resp.hover_t * 0.012 - resp.press_t * 0.02;
    c.g.push_scale(scale, r.x + r.w * 0.5, r.y + r.h * 0.5);
    if resp.clicked {
        c.ui.sound(UiSound::Tap);
    }
    resp
}

pub fn pressable_end(c: &mut Ctx) {
    c.g.pop();
}

// ───────────────────────── surfaces ─────────────────────────

/// Dialog panel: charcoal leather, brass edge and a fine inner rule.
pub fn panel(g: &mut Gfx, r: Rect) {
    let rad = 14.0;
    // (once the panel is opaque, the part of its shadow it hides is not shaded)
    if g.opacity() >= 0.999 {
        g.shadow(r.x - 4.0, r.y + 12.0, r.w + 8.0, r.h, rad, 30.0, 0.0, hexa(0x000000, 0.6));
    } else {
        g.soft_rect(r.x - 4.0, r.y + 12.0, r.w + 8.0, r.h, rad, 30.0, hexa(0x000000, 0.6));
    }
    g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(PANEL_TOP, PANEL_BOTTOM));
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.5, alpha(BRASS, 0.75));
    g.stroke(r.x + 7.0, r.y + 7.0, r.w - 14.0, r.h - 14.0, rad - 5.0, 1.0, alpha(BRASS, 0.22));
    // lamp light on the upper part
    g.rrect(r.x + 2.0, r.y + 2.0, r.w - 4.0, (r.h * 0.4).min(220.0), rad - 2.0, Fill::v(hexa(0xffe0a0, 0.05), hexa(0xffe0a0, 0.0)));
}

/// Recessed area inside a panel (lists, stats).
pub fn well(g: &mut Gfx, r: Rect, rad: f32) {
    g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(hexa(0x000000, 0.32), hexa(0x000000, 0.2)));
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.0, hexa(0x000000, 0.35));
    g.rrect(r.x + rad, r.y + r.h - 1.0, r.w - rad * 2.0, 1.0, 0.5, hexa(0xffe8b8, 0.06));
}

/// Ivory paper (notes, detail areas).
pub fn sheet(g: &mut Gfx, r: Rect, rad: f32) {
    // (once the paper is opaque, the part of its shadow it hides is not shaded)
    if g.opacity() >= 0.999 {
        g.shadow(r.x, r.y + 5.0, r.w, r.h, rad, 12.0, rad, hexa(0x000000, 0.4));
    } else {
        g.soft_rect(r.x, r.y + 5.0, r.w, r.h, rad, 12.0, hexa(0x000000, 0.4));
    }
    g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(PAPER_TOP, PAPER_BOTTOM));
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.0, alpha(PAPER_LINE, 0.8));
    g.stroke(r.x + 6.0, r.y + 6.0, r.w - 12.0, r.h - 12.0, (rad - 4.0).max(1.0), 1.0, alpha(PAPER_LINE, 0.45));
}

/// Raised tile (items, offers, rows). `accent` colors the edge (rarity, selection).
pub fn tile(g: &mut Gfx, r: Rect, accent: Color, hover: f32) {
    let rad = 10.0;
    g.soft_rect(r.x, r.y + 4.0, r.w, r.h, rad, 10.0, hexa(0x000000, 0.4));
    g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(lighten(SURFACE_TOP, hover * 0.05), SURFACE_BOTTOM));
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.2, mix(alpha(accent, 0.5), accent, hover));
    g.rrect(r.x + rad, r.y + 1.0, r.w - rad * 2.0, 1.0, 0.5, hexa(0xffe8b8, 0.1));
}

/// Ornamental rule: a fine line with a small diamond in the middle.
pub fn ornament(g: &mut Gfx, cx: f32, cy: f32, w: f32, color: Color) {
    let half = w * 0.5;
    g.rrect(cx - half, cy - 0.6, half - 12.0, 1.2, 0.6, Fill::h(alpha(color, 0.0), color));
    g.rrect(cx + 12.0, cy - 0.6, half - 12.0, 1.2, 0.6, Fill::h(color, alpha(color, 0.0)));
    g.rrect_rot(cx, cy, 7.0, 7.0, 0.5, std::f32::consts::FRAC_PI_4, color);
    g.circle(cx - 12.0, cy, 1.6, color);
    g.circle(cx + 12.0, cy, 1.6, color);
}

/// Serif title with an ornamental rule under it.
pub fn heading(c: &mut Ctx, cx: f32, cy: f32, title: &str, size: f32, max_w: f32) {
    let fs = c.g.fit(title, size, Style::Display, max_w);
    c.g.text(title, cx, cy, TextOpts::title(fs));
    let w = (c.g.measure(title, fs, Style::Display) + 80.0).min(max_w);
    ornament(&mut c.g, cx, cy + fs * 0.62, w, alpha(BRASS, 0.8));
}

/// Small spaced capitals in brass with a hairline after it (section labels).
pub fn section(c: &mut Ctx, x: f32, cy: f32, label: &str, w: f32) {
    let o = TextOpts::caps(15.0, BRASS).left();
    let tw = c.g.measure_o(label, &o);
    c.g.text(label, x, cy, o);
    if w > tw + 20.0 {
        c.g.rrect(x + tw + 14.0, cy - 0.5, w - tw - 14.0, 1.0, 0.5, Fill::h(alpha(BRASS, 0.45), alpha(BRASS, 0.0)));
    }
}

/// Dims the screen behind a modal.
pub fn dim(g: &mut Gfx, a: f32) {
    let (w, h) = (g.w, g.h);
    g.rrect(-10.0, -10.0, w + 20.0, h + 20.0, 0.0, hexa(0x070504, 0.68 * a));
}

/// [`dim`] less `hole`, which something opaque drawn next hides (four flat strips around it).
fn dim_around(g: &mut Gfx, a: f32, hole: Rect) {
    let (x0, y0, x1, y1) = (-10.0, -10.0, g.w + 10.0, g.h + 10.0);
    let (hx0, hy0) = (hole.x.clamp(x0, x1), hole.y.clamp(y0, y1));
    let (hx1, hy1) = ((hole.x + hole.w).clamp(hx0, x1), (hole.y + hole.h).clamp(hy0, y1));
    let col = hexa(0x070504, 0.68 * a);
    for (ax, ay, bx, by) in [(x0, y0, x1, hy0), (x0, hy1, x1, y1), (x0, hy0, hx0, hy1), (hx1, hy0, x1, hy1)] {
        if bx > ax && by > ay {
            g.quad([(ax, ay), (bx, ay), (bx, by), (ax, by)], [col; 4]);
        }
    }
}

/// Modal dialog: dim backdrop, panel fading in, serif title and close button.
/// `t` = seconds since opened. Returns (content rect, close requested).
///
/// On a phone the dialog is drawn larger, as much as the screen lets it
/// ([`crate::touch::dialog_zoom`]): its content, drawn between [`modal_begin`] and
/// [`modal_end`], follows.
pub fn modal(c: &mut Ctx, id: &str, w: f32, h: f32, title: &str, t: f32) -> (Rect, bool) {
    let a = out_cubic(t / 0.2);
    let cx = c.g.w * 0.5;
    let cy = c.g.h * 0.5;
    let r = Rect::new(cx - w * 0.5, cy - h * 0.5, w, h);
    zoom_for(c, w, h);
    // once the panel stands still and opaque (see [`modal_begin`]), the dimming leaves out
    // what it hides: all of it but its rounded corners
    let z = c.ui.next_zoom;
    if t >= 0.28 && c.g.opacity() >= 0.999 {
        let (zw, zh, inset) = (w * z, h * z, 15.0 * z);
        dim_around(&mut c.g, a, Rect::new(cx - zw * 0.5 + inset, cy - zh * 0.5 + inset, zw - inset * 2.0, zh - inset * 2.0));
    } else {
        dim(&mut c.g, a);
    }
    modal_begin(c, t);
    panel(&mut c.g, r);
    let mut close = false;
    // a phone's short screen gets a slimmer title bar
    let short = c.g.compact();
    let (ty, ts, top) = if short { (36.0, 30.0, 72.0) } else { (46.0, 34.0, 96.0) };
    if !title.is_empty() {
        crate::a11y::title(title);
        heading(c, cx, r.y + ty, title, ts, w - 160.0);
    }
    let inset = if short { 34.0 } else { 38.0 };
    if icon_button(c, (id, "close"), r.x + r.w - inset, r.y + inset, 44.0, Icon::Close, BtnStyle::Ghost) {
        close = true;
    }
    modal_end(c);
    if c.ui.back_pressed() {
        close = true;
        c.ui.sound(UiSound::Back);
    }
    let top = if title.is_empty() { 30.0 } else { top };
    let bottom = if short { 22.0 } else { 28.0 };
    (Rect::new(r.x + 32.0, r.y + top, w - 64.0, h - top - bottom), close)
}

/// `desktop` on a computer (or a tablet), `phone` on a phone's short screen: a dialog's
/// size or a place in it, so it fits the phone's height without shrinking.
pub fn on_phone(c: &Ctx, desktop: f32, phone: f32) -> f32 {
    if c.g.compact() { phone } else { desktop }
}

/// A dialog of `w × h` that draws its own panel: on a phone, the next [`modal_begin`] draws it
/// as large as the screen lets it (as [`modal`] does). Where it lands is noted for the toasts.
pub fn zoom_for(c: &mut Ctx, w: f32, h: f32) {
    let z = crate::touch::dialog_zoom(c.g.s, c.g.dpi, c.g.w, c.g.h, w, h);
    c.ui.next_zoom = z;
    let (zw, zh) = (w * z, h * z);
    c.ui.dialog_at(Rect::new((c.g.w - zw) * 0.5, (c.g.h - zh) * 0.5, zw, zh));
}

/// Same transform as [`modal`] so content can be drawn inside it: pair with [`modal_end`].
pub fn modal_begin(c: &mut Ctx, t: f32) {
    let a = out_cubic(t / 0.2);
    let k = 0.97 + 0.03 * out_cubic(t / 0.28);
    let z = c.ui.next_zoom;
    let cx = c.g.w * 0.5;
    let cy = c.g.h * 0.5;
    c.g.push_offset(0.0, (1.0 - out_cubic(t / 0.28)) * 14.0);
    c.g.push_scale(k * z, cx, cy);
    c.g.push_alpha(a);
    c.ui.push_zoom(z, vec2(cx, cy));
}

pub fn modal_end(c: &mut Ctx) {
    c.ui.pop_zoom();
    c.g.pop();
    c.g.pop();
    c.g.pop();
}

// ───────────────────────── bars, counters, dots ─────────────────────────

/// Slim progress bar. `t` 0..1.
pub fn bar(g: &mut Gfx, r: Rect, t: f32, top: Color, bottom: Color) {
    let rad = r.h * 0.5;
    g.rrect(r.x, r.y, r.w, r.h, rad, hexa(0x000000, 0.4));
    g.stroke(r.x, r.y, r.w, r.h, rad, 1.0, alpha(BRASS, 0.25));
    let t = t.clamp(0.0, 1.0);
    if t > 0.001 {
        let inset = 2.0_f32.min(r.h * 0.2);
        let fw = ((r.w - inset * 2.0) * t).max(r.h - inset * 2.0);
        g.rrect(r.x + inset, r.y + inset, fw, r.h - inset * 2.0, rad - inset, Fill::v(top, bottom));
        g.rrect(r.x + inset + 2.0, r.y + inset + 0.5, (fw - 4.0).max(0.0), 1.0, 0.5, hexa(0xffffff, 0.35));
    }
}

/// Brass bar (XP, progress).
pub fn bar_brass(g: &mut Gfx, r: Rect, t: f32) {
    bar(g, r, t, hex(0xead08a), hex(0xb48a3c));
}

/// Coin counter: coin + animated amount. Returns its width.
pub fn coins(c: &mut Ctx, id: &str, x: f32, cy: f32, value: i64, size: f32) -> f32 {
    let hid_ = hid(&("coins", id));
    let shown = c.ui.counter(hid_ ^ 1, value as f32);
    let bump_ = c.ui.spring(hid_ ^ 2, 0.0, 260.0, 14.0);
    if (shown - value as f32).abs() > 0.5 && c.ui.age(hid_ ^ 3) > 0.07 {
        c.ui.reset(hid_ ^ 3);
        c.ui.kick(hid_ ^ 2, 1.5);
    }
    let k = 1.0 + bump_ * 0.05;
    c.g.push_scale(k, x + size * 0.6, cy);
    c.art.draw_fit(&mut c.g, Art::Coin, x + size * 0.6, cy, size * 1.2, WHITE);
    c.g.pop();
    let txt = fmt_num(shown.round() as i64);
    // (below zero: a debt, the same coins spent on two devices, paid back by the next wins)
    let color = if value < 0 { BAD } else { TEXT };
    let w = c.g.text(&txt, x + size * 1.45, cy, TextOpts::label(size).left().color(color));
    size * 1.45 + w
}

/// Radius of the [`dot`] showing `n`.
pub fn dot_radius(n: u32) -> f32 {
    if n > 9 { 13.0 } else { 11.0 }
}

/// Small notification marker, with an optional number.
pub fn dot(g: &mut Gfx, cx: f32, cy: f32, n: u32) {
    let k = 1.0 + ((g.t * 2.6).sin() * 0.5 + 0.5) * 0.06;
    g.push_scale(k, cx, cy);
    let r = dot_radius(n);
    g.circle(cx, cy + 2.0, r + 1.0, hexa(0x000000, 0.4));
    g.circle(cx, cy, r, Fill::v(hex(0xb83a40), hex(0x7a1c24)));
    g.ring(cx, cy, r - 0.5, 1.2, alpha(BRASS_HI, 0.8));
    let s = if n == 0 { "!".to_string() } else if n > 99 { "99+".to_string() } else { n.to_string() };
    g.text(&s, cx, cy, TextOpts::label(if n > 9 { 12.0 } else { 14.0 }).no_shadow());
    g.pop();
}

/// A quiet "new" marker: a small brass bead with a soft glow, for where many things are new
/// at once and a [`dot`] each would shout.
pub fn soft_dot(g: &mut Gfx, cx: f32, cy: f32) {
    let k = 0.75 + 0.25 * ((g.t * 1.8).sin() * 0.5 + 0.5);
    g.glow(cx, cy, 14.0, alpha(BRASS_HI, 0.22 * k));
    g.circle(cx, cy + 1.0, 5.0, hexa(0x000000, 0.4));
    g.circle(cx, cy, 4.5, Fill::v(BRASS_HI, BRASS));
}

/// Formats an integer with thin separators: 12 345.
pub fn fmt_num(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(ch);
    }
    if neg { format!("-{out}") } else { out }
}

/// Formats a duration: 1h 05m, 4m 10s, 9s.
pub fn fmt_dur(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 86400 {
        // (the day's letter is the language's: "j" in French, "g" in Italian)
        format!("{}{} {}h", s / 86400, crate::i18n::tr("unit_day"), (s % 86400) / 3600)
    } else if s >= 3600 {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

/// A calendar date in the player's language: "3 Mar 2026" (UTC).
pub fn fmt_date(t: u64) -> String {
    let (y, m, d) = civil_date(t);
    const MONTHS: [&str; 12] = ["month_1", "month_2", "month_3", "month_4", "month_5", "month_6", "month_7", "month_8", "month_9", "month_10", "month_11", "month_12"];
    crate::i18n::trf("date_fmt", &[&d, &crate::i18n::tr(MONTHS[(m - 1) as usize]), &y])
}

/// (year, month 1..=12, day 1..=31) of a Unix time, in UTC.
pub fn civil_date(t: u64) -> (i64, u32, u32) {
    // Howard Hinnant's days-to-civil
    let z = (t / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

// ───────────────────────── toggles, sliders, choices, fields ─────────────────────────

/// On/off switch. Returns true when toggled (and flips `on`).
pub fn toggle(c: &mut Ctx, id: impl std::hash::Hash, cx: f32, cy: f32, on: &mut bool) -> bool {
    let (w, h) = (64.0, 32.0);
    let r = Rect::new(cx - w * 0.5, cy - h * 0.5, w, h);
    let id = hid(&("toggle", hid(&id)));
    let resp = c.ui.interact(id, Rect::new(r.x - 8.0, r.y - 8.0, w + 16.0, h + 16.0), true);
    crate::a11y::role(crate::a11y::Role::Switch(*on));
    if resp.clicked {
        *on = !*on;
        c.ui.sound(UiSound::Toggle);
    }
    let t = c.ui.spring(id ^ 5, if *on { 1.0 } else { 0.0 }, 300.0, 26.0).clamp(0.0, 1.0);
    c.g.rrect(r.x, r.y, w, h, h * 0.5, mix(hexa(0x000000, 0.45), EMERALD_DEEP, t));
    c.g.stroke(r.x, r.y, w, h, h * 0.5, 1.2, mix(alpha(BRASS, 0.35), alpha(BRASS, 0.8), t));
    let kx = r.x + h * 0.5 + (w - h) * t;
    c.g.circle(kx, cy + 1.5, h * 0.5 - 4.0, hexa(0x000000, 0.35));
    c.g.circle(kx, cy, h * 0.5 - 4.0, Fill::v(PAPER_TOP, PAPER_BOTTOM));
    c.g.ring(kx, cy, h * 0.5 - 4.5, 1.0, alpha(BRASS_LO, 0.6));
    resp.clicked
}

/// Horizontal slider 0..1. Returns true while the value changes.
pub fn slider(c: &mut Ctx, id: impl std::hash::Hash, r: Rect, v: &mut f32) -> bool {
    let id = hid(&("slider", hid(&id)));
    let hit = Rect::new(r.x - 14.0, r.y - 16.0, r.w + 28.0, r.h + 32.0);
    let resp = c.ui.interact(id, hit, true);
    crate::a11y::role(crate::a11y::Role::Slider(*v));
    let mut changed = false;
    let by = crate::a11y::moved(id);
    if by != 0.0 {
        *v = (*v + by * 0.1).clamp(0.0, 1.0);
        changed = true;
    }
    if resp.held {
        let nv = ((c.ui.inp.mouse.x - r.x) / r.w).clamp(0.0, 1.0);
        if (nv - *v).abs() > 0.0001 {
            *v = nv;
            changed = true;
        }
    }
    // keys and gamepad: Left / Right move it by 5 %
    if c.ui.nav_claim_sideways(id) {
        let step = if c.ui.key(KeyCode::Right) { 0.05 } else if c.ui.key(KeyCode::Left) { -0.05 } else { 0.0 };
        if step != 0.0 {
            let nv = ((*v + step) * 20.0).round() / 20.0;
            *v = nv.clamp(0.0, 1.0);
            changed = true;
        }
    }
    bar_brass(&mut c.g, r, *v);
    let kx = r.x + r.w * *v;
    let cy = r.y + r.h * 0.5;
    let kr = 11.0 + resp.hover_t * 1.5 + resp.press_t * 1.5;
    c.g.circle(kx, cy + 2.0, kr, hexa(0x000000, 0.4));
    c.g.circle(kx, cy, kr, Fill::v(PAPER_TOP, PAPER_BOTTOM));
    c.g.ring(kx, cy, kr - 0.75, 1.5, BRASS);
    changed
}

/// Segmented choice (difficulty, target...). Returns the new index when changed.
pub fn segmented(c: &mut Ctx, id: &str, r: Rect, labels: &[&str], sel: usize) -> Option<usize> {
    let n = labels.len().max(1);
    let w = r.w / n as f32;
    let rad = (r.h * 0.18).min(10.0);
    c.g.rrect(r.x, r.y, r.w, r.h, rad, hexa(0x000000, 0.35));
    c.g.stroke(r.x, r.y, r.w, r.h, rad, 1.0, alpha(BRASS, 0.3));
    let hid_ = hid(&("seg", id));
    let pos = c.ui.smooth_from(hid_, sel as f32, sel as f32, 18.0);
    let sx = r.x + 3.0 + pos * w;
    let sr = Rect::new(sx, r.y + 3.0, w - 6.0, r.h - 6.0);
    c.g.rrect(sr.x, sr.y, sr.w, sr.h, rad - 2.0, Fill::v(hex(0xead08a), hex(0xb48a3c)));
    let mut out = None;
    for (i, l) in labels.iter().enumerate() {
        let cell = Rect::new(r.x + i as f32 * w, r.y, w, r.h);
        let resp = c.ui.interact(hid(&(id, i)), cell, true);
        crate::a11y::role(crate::a11y::Role::Choice(i == sel));
        if resp.clicked && i != sel {
            out = Some(i);
            c.ui.sound(UiSound::Toggle);
        }
        let near = 1.0 - (pos - i as f32).abs().min(1.0);
        let col = mix(mix(TEXT_DIM, TEXT, resp.hover_t), hex(0x2a1d0e), near);
        // measured with its letter spacing, which `fit` alone leaves out
        let o = TextOpts::caps((r.h * 0.36).min(19.0), col).track(0.06);
        let fs = c.g.fit_o(l, &o, w - 16.0);
        c.g.text(l, cell.x + w * 0.5, cell.y + r.h * 0.5, TextOpts { size: fs, ..o });
    }
    out
}

/// The keyboard / gamepad focus: a glowing brass outline that glides from widget to widget.
pub fn draw_focus(c: &mut Ctx) {
    const PARTS: [&str; 4] = ["x", "y", "w", "h"];
    let Some(r) = c.ui.nav.ring() else {
        // the next ring starts where it appears, without gliding in
        for n in PARTS {
            c.ui.reset(hid(&("focus", n)));
        }
        return;
    };
    let pad = 5.0;
    let target = [r.x - pad, r.y - pad, r.w + pad * 2.0, r.h + pad * 2.0];
    let mut v = [0.0; 4];
    for (k, n) in PARTS.iter().enumerate() {
        v[k] = c.ui.smooth(hid(&("focus", n)), target[k], 22.0);
    }
    let [x, y, w, h] = v;
    // round widgets get a round ring
    let rad = if (r.w - r.h).abs() < 2.0 { w * 0.5 } else { 12.0f32.min(h * 0.5) };
    let pulse = 0.75 + 0.25 * (c.g.t * 4.0).sin();
    c.g.glow_rect(x + w * 0.5, y + h * 0.5, w, h, rad, 0.0, 10.0, alpha(BRASS_HI, 0.25 * pulse));
    c.g.stroke(x, y, w, h, rad, 2.5, alpha(BRASS_HI, 0.95 * pulse));
}

/// Moves the typing to the text field `id` (Enter in one field of a form goes on to the next).
pub fn focus_field(c: &mut Ctx, id: &str) {
    c.ui.focus(hid(&("field", id)));
}

/// Single-line text input: caret and selection by keyboard and mouse (drag, double click for a
/// word, triple click for all), word moves and deletes with Ctrl, clipboard, undo and redo.
/// Returns true when Enter is pressed.
/// `accept` says which characters it takes.
pub fn text_field(c: &mut Ctx, id: &str, r: Rect, value: &mut String, max_chars: usize, placeholder: &str, accept: Accept) -> bool {
    field(c, id, r, value, max_chars, placeholder, accept)
}

/// A text field for a password: shows a dot per character (the eye at its end shows the
/// text, and hides it again) and never copies its text.
pub fn password_field(c: &mut Ctx, id: &str, r: Rect, value: &mut String, max_chars: usize, placeholder: &str) -> bool {
    field(c, id, r, value, max_chars, placeholder, Accept::Password)
}

/// A text of several lines: like [`text_field`], wrapped to the width of `r` and scrolled to
/// keep the caret in sight. Enter puts the keyboard away.
pub fn text_area(c: &mut Ctx, id: &str, r: Rect, value: &mut String, max_chars: usize, placeholder: &str) {
    if field(c, id, r, value, max_chars, placeholder, Accept::Text) {
        c.ui.focus(0);
    }
}

/// Space above and below the lines of a [`text_area`].
const AREA_PAD: f32 = 14.0;

/// A line of a wrapped text: the characters it holds (from, up to), and the x of each caret
/// position in it, from its start.
struct Line {
    from: usize,
    to: usize,
    xs: Vec<f32>,
}

/// Breaks `v` into lines at most `width` wide, after a space where there is one (`None`: a
/// single line, however long).
fn lay_out(g: &Gfx, v: &str, o: &TextOpts, width: Option<f32>) -> Vec<Line> {
    let at: Vec<(usize, char)> = v.char_indices().collect();
    let byte = |i: usize| at.get(i).map_or(v.len(), |p| p.0);
    let mut out = vec![];
    let mut line = Line { from: 0, to: 0, xs: vec![0.0] };
    let mut i = 0;
    while i < at.len() {
        let x = g.measure_o(&v[byte(line.from)..byte(i + 1)], o);
        if width.is_some_and(|w| x > w) && at[i].1 != ' ' && i > line.from {
            // back to the start of this word, unless it fills the line on its own
            let cut = (line.from + 1..=i).rev().find(|&k| at[k - 1].1 == ' ').unwrap_or(i);
            line.to = cut;
            line.xs.truncate(cut - line.from + 1);
            out.push(line);
            line = Line { from: cut, to: cut, xs: vec![0.0] };
            i = cut;
            continue;
        }
        line.xs.push(x);
        i += 1;
        line.to = i;
    }
    out.push(line);
    out
}

/// The line that shows the caret at character `i` (the start of a line rather than the end
/// of the one before).
fn line_of(lines: &[Line], i: usize) -> usize {
    lines.iter().rposition(|l| l.from <= i).unwrap_or(0)
}

/// The caret position of `line` nearest to `x`.
fn nearest_in(lines: &[Line], line: usize, x: f32) -> usize {
    let l = &lines[line];
    // (the end of a wrapped line is the start of the next one)
    let n = if line + 1 < lines.len() { l.xs.len().saturating_sub(1).max(1) } else { l.xs.len() };
    l.from + l.xs[..n].iter().enumerate().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |(i, _)| i)
}

fn field(c: &mut Ctx, id: &str, r: Rect, value: &mut String, max_chars: usize, placeholder: &str, accept: Accept) -> bool {
    use super::text_edit::Edit;
    use crate::clipboard;
    use macroquad::miniquad::{CursorIcon, KeyMods};

    let hid_ = hid(&("field", id));
    let resp = c.ui.interact(hid_, r, true);
    if crate::a11y::on() {
        crate::a11y::name(placeholder);
        crate::a11y::role(crate::a11y::Role::Field((accept != Accept::Password).then(|| value.clone())));
    }
    let frame = c.ui.frame();
    let mut e = c.ui.edits.remove(&hid_).unwrap_or_default();
    if e.seen + 1 < frame {
        // the field wasn't on screen: start afresh
        e = Edit::default();
    }
    e.seen = frame;
    e.sync(value);

    let secret = accept == Accept::Password;
    let area = accept == Accept::Text;
    let fs = if area { 21.0 } else { (r.h * 0.42).min(26.0) };
    let o = TextOpts::body(fs, TEXT).style(if area { Style::Regular } else { Style::Black });
    let line_h = crate::gfx::text::scaled(&c.g, fs) * 1.35;
    let pad = 18.0;
    let x0 = r.x + pad;
    // a password's eye, at the field's end
    let eye_w = if secret { r.h.min(52.0) } else { 0.0 };
    // typing a password with Caps Lock on: said beside the eye
    let caps_o = TextOpts::caps(12.0, BRASS_HI).track(0.06);
    let caps_tw = c.g.measure_o("Caps Lock", &caps_o);
    let caps = secret && c.ui.focused(hid_) && c.ui.inp.caps == Some(true);
    let caps_w = if caps { caps_tw + 26.0 } else { 0.0 };
    let inner = r.w - pad * 2.0 - eye_w - caps_w;
    let eye_r = Rect::new(r.x + r.w - eye_w - 4.0, r.y, eye_w, r.h);
    let eye = if secret {
        let er = c.ui.interact(hid(&("field-eye", id)), eye_r, true);
        crate::a11y::name(tr("a11y_show_password"));
        if er.clicked {
            e.reveal = !e.reveal;
            c.ui.sound(UiSound::Toggle);
        }
        if er.pressed && e.was_focused {
            // the eye keeps the typing where it was
            c.ui.focus(hid_);
        }
        if er.hovered {
            c.ui.cursor = CursorIcon::Pointer;
        }
        Some(er)
    } else {
        None
    };
    let masked = secret && !e.reveal;
    let width = area.then_some(inner);

    // what is drawn and measured: the text, or a dot for each of its characters
    let shown = |v: &str| if masked { "•".repeat(v.chars().count()) } else { v.to_string() };

    // mouse: place the caret, drag to select, double click a word, triple click everything
    let lines = lay_out(&c.g, &shown(value), &o, width);
    // (a text of several lines scrolls up and down, a single one sideways)
    let (sx, sy) = if area { (0.0, e.scroll) } else { (e.scroll, 0.0) };
    let mx = c.ui.inp.mouse.x - x0 + sx;
    let under = if area { ((c.ui.inp.mouse.y - r.y - AREA_PAD + sy) / line_h).max(0.0) as usize } else { 0 };
    let row = under.min(lines.len() - 1);
    let nearest = nearest_in(&lines, row, mx);
    if resp.clicked && !c.ui.focused(hid_) {
        // pressed with Enter or the gamepad: start typing
        c.ui.focus(hid_);
    }
    if resp.pressed {
        c.ui.focus(hid_);
        let t = c.ui.time;
        e.clicks = if t - e.last_click < 0.45 && e.was_focused { e.clicks + 1 } else { 1 };
        e.last_click = t;
        e.dragging = false;
        match e.clicks {
            1 => {
                e.move_to(nearest, c.ui.inp.shift && e.was_focused);
                e.dragging = true;
            }
            2 => {
                let under = lines[row].from + lines[row].xs.iter().rposition(|&x| x <= mx).unwrap_or(0);
                // a word of a password would give away where its spaces are
                let (a, b) = if secret { (0, value.chars().count()) } else { Edit::word_at(value, under) };
                e.move_to(a, false);
                e.move_to(b, true);
            }
            _ => e.select_all(value),
        }
    } else if e.dragging {
        if c.ui.inp.down {
            e.move_to(nearest, true);
        } else {
            e.dragging = false;
        }
    }
    if (resp.hovered && !eye.as_ref().is_some_and(|er| er.hovered)) || e.dragging {
        c.ui.cursor = CursorIcon::Text;
    }

    let focused = c.ui.focused(hid_);
    if focused {
        // the on-screen keyboard keeps this in sight (touch screens)
        c.ui.field_rect = Some(c.ui.outer(r));
        c.ui.field_tapped |= resp.pressed;
    }
    if focused && !e.was_focused {
        e.refused = 0;
    }
    if focused && !e.was_focused && !resp.pressed {
        // focused from elsewhere (an edit button): select it all, so typing replaces it
        e.select_all(value);
    }
    let mut submit = false;
    if focused {
        // Ctrl shortcuts (Cmd on macOS); Ctrl+Alt is AltGr, which types letters on some layouts
        let cmd = |m: KeyMods| (m.ctrl && !m.alt) || m.logo;
        let word = |m: KeyMods| if cfg!(target_os = "macos") { m.alt } else { m.ctrl };
        // macOS: Cmd with an arrow or an erasing key goes to the start or the end
        let line = |m: KeyMods| cfg!(target_os = "macos") && m.logo;
        let copy = |e: &Edit, v: &str| {
            if e.has_selection() && !secret {
                clipboard::set(e.selected(v));
            }
        };
        for k in c.ui.inp.text.clone() {
            let n = value.chars().count();
            if matches!(k, TextKey::Key(..)) {
                e.refused = 0;
            }
            match k {
                TextKey::Char(ch) => {
                    if !e.insert(value, ch.encode_utf8(&mut [0; 4]), max_chars, accept, true) {
                        e.refused += 1;
                        // the border says the key was heard and turned away (full, or a
                        // character this field does not take)
                        e.bump = c.ui.time;
                    }
                }
                TextKey::Uncompose if e.refused > 0 => e.refused -= 1,
                TextKey::Uncompose => {
                    e.delete(value, false, false);
                }
                TextKey::Key(key, m) => match key {
                    KeyCode::Left if line(m) => e.move_to(0, m.shift),
                    KeyCode::Right if line(m) => e.move_to(n, m.shift),
                    KeyCode::Backspace if line(m) => {
                        e.delete_to(value, 0);
                    }
                    KeyCode::Delete if line(m) => {
                        e.delete_to(value, n);
                    }
                    KeyCode::Left => {
                        let to = if e.has_selection() && !m.shift {
                            e.selection().0
                        } else if word(m) {
                            Edit::word_left(value, e.caret)
                        } else {
                            e.caret.saturating_sub(1)
                        };
                        e.move_to(to, m.shift);
                    }
                    KeyCode::Right => {
                        let to = if e.has_selection() && !m.shift {
                            e.selection().1
                        } else if word(m) {
                            Edit::word_right(value, e.caret)
                        } else {
                            (e.caret + 1).min(n)
                        };
                        e.move_to(to, m.shift);
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::Home | KeyCode::End if area => {
                        let lines = lay_out(&c.g, value, &o, width);
                        let at = line_of(&lines, e.caret);
                        let x = lines[at].xs[e.caret - lines[at].from];
                        let to = match key {
                            KeyCode::Home => lines[at].from,
                            KeyCode::End => nearest_in(&lines, at, f32::MAX),
                            KeyCode::Up if at == 0 => 0,
                            KeyCode::Up => nearest_in(&lines, at - 1, x),
                            _ if at + 1 == lines.len() => n,
                            _ => nearest_in(&lines, at + 1, x),
                        };
                        e.move_to(to, m.shift);
                    }
                    KeyCode::Home | KeyCode::Up => e.move_to(0, m.shift),
                    KeyCode::End | KeyCode::Down => e.move_to(n, m.shift),
                    KeyCode::Backspace => {
                        e.delete(value, false, word(m));
                    }
                    // Shift+Delete cuts, Ctrl+Insert copies, Shift+Insert pastes (Windows)
                    KeyCode::Delete if m.shift && e.has_selection() => {
                        copy(&e, value);
                        e.delete(value, false, false);
                    }
                    KeyCode::Delete => {
                        e.delete(value, true, word(m));
                    }
                    KeyCode::Insert if m.ctrl => copy(&e, value),
                    KeyCode::A if cmd(m) => e.select_all(value),
                    KeyCode::C if cmd(m) => copy(&e, value),
                    // a password is not cut (nor copied): it would only be erased
                    KeyCode::X if cmd(m) && secret => {}
                    KeyCode::X if cmd(m) => {
                        copy(&e, value);
                        e.delete(value, false, false);
                    }
                    KeyCode::V if cmd(m) => {
                        if let Some(t) = clipboard::get() {
                            e.insert(value, &t, max_chars, accept, false);
                        }
                    }
                    KeyCode::Insert if m.shift => {
                        if let Some(t) = clipboard::get() {
                            e.insert(value, &t, max_chars, accept, false);
                        }
                    }
                    KeyCode::Z if cmd(m) && m.shift => {
                        e.redo(value);
                    }
                    KeyCode::Z if cmd(m) => {
                        e.undo(value);
                    }
                    KeyCode::Y if cmd(m) => {
                        e.redo(value);
                    }
                    _ => continue,
                },
            }
            // the caret shows steadily while editing
            c.ui.caret = 0.0;
        }
        if c.ui.inp.keys.contains(&KeyCode::Enter) || c.ui.inp.keys.contains(&KeyCode::KpEnter) {
            submit = true;
        }
    }

    // keep the caret in view when the text is wider than the field
    let shown = shown(value);
    let lines = lay_out(&c.g, &shown, &o, width);
    let row = line_of(&lines, e.caret);
    let cx = lines[row].xs.get(e.caret - lines[row].from).or(lines[row].xs.last()).copied().unwrap_or(0.0);
    if area {
        let view = r.h - AREA_PAD * 2.0;
        let cy = row as f32 * line_h;
        e.scroll = e.scroll.clamp((cy + line_h - view).max(0.0), cy.max(0.0)).min((lines.len() as f32 * line_h - view).max(0.0));
    } else {
        let total = lines[0].xs.last().copied().unwrap_or(0.0);
        let margin = 4.0;
        if cx - e.scroll > inner - margin {
            e.scroll = cx - inner + margin;
        }
        if cx - e.scroll < margin {
            e.scroll = cx - margin;
        }
        e.scroll = e.scroll.min(total - inner + margin).max(0.0);
    }

    let rad = 8.0;
    let bump = (1.0 - (c.ui.time - e.bump) / 0.45).clamp(0.0, 1.0);
    let edge = if focused { BRASS } else { mix(alpha(BRASS, 0.3), alpha(BRASS, 0.6), resp.hover_t) };
    c.g.rrect(r.x, r.y, r.w, r.h, rad, Fill::v(hex(0x15110e), hex(0x1d1814)));
    c.g.stroke(r.x, r.y, r.w, r.h, rad, if focused { 1.5 } else { 1.0 } + bump, mix(edge, BAD, bump));
    // where a line's middle is
    let ly = |i: usize| if area { r.y + AREA_PAD + (i as f32 + 0.5) * line_h - e.scroll } else { r.y + r.h * 0.5 };
    let tx = if area { x0 } else { x0 - e.scroll };
    c.g.push_clip(r.x + 6.0, r.y + 2.0, r.w - 12.0 - eye_w - caps_w, r.h - 4.0);
    if value.is_empty() {
        let po = TextOpts::body(fs, if focused { alpha(TEXT_FAINT, 0.6) } else { TEXT_FAINT });
        if area {
            for (i, l) in c.g.wrap(placeholder, fs, Style::Regular, inner).iter().enumerate() {
                c.g.text(l, x0, ly(i), po.style(Style::Regular));
            }
        } else {
            c.g.text(placeholder, x0, ly(0), po);
        }
    } else {
        let chars: Vec<usize> = shown.char_indices().map(|(b, _)| b).chain([shown.len()]).collect();
        for (i, l) in lines.iter().enumerate() {
            let y = ly(i);
            if area && (y + line_h < r.y || y - line_h > r.y + r.h) {
                continue;
            }
            if focused && e.has_selection() {
                let (a, b) = e.selection();
                let (a, b) = (a.clamp(l.from, l.to), b.clamp(l.from, l.to));
                if a < b {
                    let (sa, sb) = (l.xs[a - l.from], l.xs[b - l.from]);
                    c.g.rrect(tx + sa, y - fs * 0.66, sb - sa, fs * 1.32, 3.0, alpha(BRASS, 0.42));
                }
            }
            c.g.text(&shown[chars[l.from]..chars[l.to]], tx, y, o);
        }
    }
    if focused && (c.ui.caret * 2.0) as i32 % 2 == 0 {
        c.g.rrect(tx + cx - 1.0, ly(row) - fs * 0.6, 2.0, fs * 1.2, 1.0, BRASS_HI);
    }
    c.g.pop_clip();
    if caps {
        let (bx, by) = (r.x + r.w - eye_w - caps_tw - 26.0, r.y + r.h * 0.5);
        c.g.rrect(bx, by - 12.0, caps_tw + 16.0, 24.0, 6.0, alpha(BRASS, 0.18));
        c.g.text("Caps Lock", bx + 8.0 + caps_tw * 0.5, by, caps_o);
    }
    if let Some(er) = eye {
        // the eye shows the password; struck through while it shows, it hides it again
        let (ex, ey) = (eye_r.x + eye_r.w * 0.5, eye_r.y + eye_r.h * 0.5);
        let col = mix(TEXT_DIM, BRASS_HI, er.hover_t.max(if e.reveal { 0.6 } else { 0.0 }));
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Eye), ex, ey, fs * 1.05, col);
        if e.reveal {
            c.g.rrect_rot(ex, ey, fs * 1.25, 2.4, 1.2, -0.75, col);
        }
    }

    e.was_focused = focused;
    c.ui.edits.insert(hid_, e);
    submit
}

/// Underlined text tab (sub-pages). Returns true when clicked.
pub fn text_tab(c: &mut Ctx, id: impl std::hash::Hash, r: Rect, label: &str, selected: bool, badge: u32) -> bool {
    tab(c, hid(&("ttab", hid(&id))), r, label, None, selected, badge)
}

/// A [`text_tab`] with an icon before its label.
pub fn icon_tab(c: &mut Ctx, id: impl std::hash::Hash, r: Rect, label: &str, icon: Icon, selected: bool, badge: u32) -> bool {
    tab(c, hid(&("ttab", hid(&id))), r, label, Some(icon), selected, badge)
}

/// A tab that reads as one: a pill of its own (dark and outlined at rest, lit and filled when
/// chosen) so a row of them plainly offers to switch.
fn tab(c: &mut Ctx, hid_: u64, r: Rect, label: &str, icon: Option<Icon>, selected: bool, badge: u32) -> bool {
    let resp = c.ui.interact(hid_, r, true);
    crate::a11y::role(crate::a11y::Role::Choice(selected));
    let s = c.ui.smooth(hid_ ^ 3, if selected { 1.0 } else { 0.0 }, 14.0);
    let p = Rect::new(r.x + 5.0, r.y + 3.0, r.w - 10.0, r.h - 6.0);
    let rad = p.h * 0.5;
    let press = resp.press_t * 1.5;
    c.g.rrect(p.x, p.y + press, p.w, p.h, rad, Fill::v(mix(hexa(0x000000, 0.22 + 0.1 * resp.hover_t), alpha(BRASS, 0.32), s), mix(hexa(0x000000, 0.3), alpha(BRASS, 0.16), s)));
    c.g.stroke(p.x, p.y + press, p.w, p.h, rad, 1.0 + 0.4 * s, mix(alpha(BRASS, 0.28 + 0.3 * resp.hover_t), BRASS_HI, s));
    let col = mix(mix(TEXT_DIM, TEXT, resp.hover_t), BRASS_HI, s);
    let mut o = TextOpts::caps(17.0, col);
    let iw = if icon.is_some() { 26.0 } else { 0.0 };
    // the badge follows the label, clear of its last letter, and the two are centered together
    let br = dot_radius(badge);
    let bw = if badge > 0 { br * 2.0 + 8.0 } else { 0.0 };
    let tw0 = c.g.measure_o(label, &o);
    if tw0 + iw + bw > p.w - 28.0 {
        o.size = (17.0 * (p.w - 28.0 - iw - bw) / tw0).max(11.0);
    }
    let tw = c.g.measure_o(label, &o);
    let cy = p.y + p.h * 0.5 + press;
    let x0 = p.x + p.w * 0.5 - (tw + iw + bw) * 0.5;
    if let Some(ic) = icon {
        c.art.draw_fit(&mut c.g, Art::Icon(ic), x0 + 10.0, cy, 20.0, col);
    }
    c.g.text(label, x0 + iw + tw * 0.5, cy, o);
    if badge > 0 {
        dot(&mut c.g, x0 + iw + tw + 8.0 + br, cy - 1.0, badge);
    }
    if resp.clicked && !selected {
        c.ui.sound(UiSound::Tab);
    }
    resp.clicked
}

// ───────────────────────── portraits ─────────────────────────

/// Player portrait: avatar image in a circle, the frame ring around it, optional level.
pub fn avatar(c: &mut Ctx, cx: f32, cy: f32, size: f32, look: &Look, with_level: bool) {
    let r = size * 0.5;
    // the avatar disc reaches under the frame ring (78% to 97% of the radius)
    let ir = r * 0.94;
    c.g.circle(cx, cy + size * 0.03, r * 0.96, hexa(0x000000, 0.4));
    crate::data::draw_avatar(c, look.avatar, cx, cy, ir * 2.0);
    c.art.draw(&mut c.g, Art::Frame(look.frame % escova_art::FRAME_COUNT), cx, cy, size, WHITE);
    if with_level {
        level_badge(c, cx + r * 0.7, cy + r * 0.66, size * 0.3, look.level as u32);
    }
}

/// Account level: a small dark medallion with a brass ring and the number.
pub fn level_badge(c: &mut Ctx, cx: f32, cy: f32, d: f32, level: u32) {
    let r = d * 0.5;
    c.g.circle(cx, cy + 1.5, r + 1.0, hexa(0x000000, 0.45));
    c.g.circle(cx, cy, r, Fill::v(hex(0x2e2620), hex(0x15110e)));
    c.g.ring(cx, cy, r - 1.0, 2.0, BRASS);
    c.g.ring(cx, cy, r - 4.0, 0.8, alpha(BRASS, 0.4));
    let s = level.max(1).to_string();
    let fs = if s.len() > 1 { d * 0.44 } else { d * 0.52 };
    c.g.text(&s, cx, cy, TextOpts::label(fs).color(BRASS_HI).no_shadow());
    crate::a11y::reword(|n| crate::i18n::trf("level_n", &[&n]));
}

/// Country flag with rounded corners and a thin border.
pub fn flag(c: &mut Ctx, code: &str, cx: f32, cy: f32, h: f32) {
    let Some(art) = Art::flag(code) else { return };
    let w = h * 1.5;
    c.g.rrect(cx - w * 0.5 - 1.5, cy - h * 0.5 - 1.5, w + 3.0, h + 3.0, h * 0.14 + 1.5, hexa(0x000000, 0.5));
    let px = c.g.len(w) * c.g.dpi;
    if let Some(t) = c.art.get(art, px) {
        let t = t.clone();
        c.g.masked(&t, [0.0, 0.0, 1.0, 1.0], cx, cy, w, h, 0.28, WHITE);
    }
}

/// Server presence: a pill with a live dot, the people icon and how many players are online
/// (or that it is connecting, or offline), placed at `x` by `align`. Returns its width.
pub fn online_pill(c: &mut Ctx, x: f32, cy: f32, align: Align) -> f32 {
    pill(c, None, x, cy, align).0
}

/// The [`online_pill`] as a button that opens the list of who is online (an arrow at its end
/// says so). Returns whether it was pressed, after which the caller opens the list.
pub fn online_pill_button(c: &mut Ctx, id: &str, x: f32, cy: f32, align: Align) -> bool {
    let clicked = pill(c, Some(id), x, cy, align).1;
    if clicked {
        c.ui.sound(UiSound::Tap);
    }
    clicked
}

/// How wide the [`online_pill_button`] is as it stands, so that something can sit beside it.
pub fn online_pill_button_width(c: &Ctx) -> f32 {
    let (_, count, label) = pill_text(c);
    pill_width(c, count.as_deref(), &label, true)
}

/// The pill's dot color, its count (only once online) and its label.
fn pill_text(c: &Ctx) -> (Color, Option<String>, String) {
    use crate::online::Status;
    let n = c.online.players_online;
    match c.online.status {
        Status::Online => (GOOD, Some(fmt_num(n as i64)), crate::i18n::trn("online_players_label", n as u64, &[])),
        Status::Connecting | Status::LoggingIn => (GOLD, None, crate::i18n::tr("connecting").to_string()),
        Status::Offline | Status::Failed => (BAD, None, crate::i18n::tr("status_offline").to_string()),
    }
}

fn pill_width(c: &Ctx, count: Option<&str>, label: &str, link: bool) -> f32 {
    let cw = count.map_or(0.0, |s| c.g.measure(s, 21.0, Style::Black) + 7.0);
    let lw = c.g.measure(label, 17.0, Style::Bold);
    let arrow = if link { 26.0 } else { 0.0 };
    18.0 + 10.0 + 12.0 + 24.0 + 8.0 + cw + lw + 18.0 + arrow
}

fn pill(c: &mut Ctx, link: Option<&str>, x: f32, cy: f32, align: Align) -> (f32, bool) {
    use crate::online::Status;
    let (dot_col, count, label) = pill_text(c);
    let h = 40.0;
    let cw = count.as_ref().map_or(0.0, |s| c.g.measure(s, 21.0, Style::Black) + 7.0);
    let w = pill_width(c, count.as_deref(), &label, link.is_some());
    let x0 = match align {
        Align::Left => x,
        Align::Center => x - w * 0.5,
        Align::Right => x - w,
    };
    let r = Rect::new(x0, cy - h * 0.5, w, h);
    let resp = link.map(|id| c.ui.interact(hid(&("online-pill", id)), r, true));
    let hover = resp.as_ref().map_or(0.0, |r| r.hover_t);
    c.g.soft_rect(x0, cy - h * 0.5 + 3.0, w, h, h * 0.5, 8.0, hexa(0x000000, 0.35));
    c.g.rrect(x0, cy - h * 0.5, w, h, h * 0.5, Fill::v(mix(hex(0x1c1713), hex(0x2c241c), hover), hex(0x14100d)));
    c.g.stroke(x0, cy - h * 0.5, w, h, h * 0.5, 1.0, alpha(BRASS, 0.45 + 0.4 * hover));
    // the live dot breathes; connecting blinks
    let t = c.ui.time;
    let dx = x0 + 18.0 + 5.0;
    if c.online.status == Status::Online {
        let p = (t * 0.8).fract();
        c.g.circle(dx, cy, 5.0 + p * 9.0, alpha(dot_col, 0.45 * (1.0 - p)));
        c.g.glow(dx, cy, 14.0, alpha(dot_col, 0.35));
    }
    let blink = if matches!(c.online.status, Status::Connecting | Status::LoggingIn) { 0.45 + 0.55 * (t * 4.0).sin().abs() } else { 1.0 };
    c.g.circle(dx, cy, 5.0, alpha(dot_col, blink));
    let ix = dx + 5.0 + 12.0 + 12.0;
    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Users), ix, cy, 22.0, BRASS_HI);
    let mut tx = ix + 12.0 + 8.0;
    if let Some(s) = &count {
        c.g.text(s, tx, cy, TextOpts::body(21.0, TEXT).style(Style::Black).left());
        tx += cw;
    }
    c.g.text(&label, tx, cy, TextOpts::body(17.0, TEXT_DIM).style(Style::Bold).left());
    if link.is_some() {
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), x0 + w - 26.0 + hover * 3.0, cy, 15.0, alpha(BRASS_HI, 0.7 + 0.3 * hover));
    }
    (w, resp.is_some_and(|r| r.clicked))
}

/// Rating counter: laurel + number. Returns its width.
pub fn rating(c: &mut Ctx, x: f32, cy: f32, n: i32, size: f32, align_right: bool) -> f32 {
    let s = fmt_num(n as i64);
    let tw = c.g.measure(&s, size, Style::Black);
    let total = tw + size * 1.4;
    let x0 = if align_right { x - total } else { x };
    c.art.draw_fit(&mut c.g, Art::Icon(Icon::Laurel), x0 + size * 0.55, cy, size * 1.15, BRASS);
    c.g.text(&s, x0 + size * 1.4, cy, TextOpts::label(size).left().color(BRASS_HI));
    total
}

// ───────────────────────── toasts ─────────────────────────

/// The toasts, stacked under the top bar. With a dialog open they keep off it: above it, or
/// else below it, or else at the foot of the screen (a phone's dialog fills it), never on its
/// frame.
pub fn draw_toasts(c: &mut Ctx) {
    let toasts = c.ui.toasts.clone();
    if toasts.is_empty() {
        return;
    }
    let (fs, h, step) = (20.0, 50.0, 60.0);
    let show = |t: &super::Toast| (out_cubic(t.t / 0.25).min(1.0) * (1.0 - smooth((t.t - (t.dur - 0.35)) / 0.35))).max(0.0);
    let stack = toasts.iter().map(|t| step * show(t)).sum::<f32>() - (step - h);
    let widest = toasts.iter().map(|t| c.g.measure(&t.text, fs, Style::Bold).min(c.g.w - 200.0) + 84.0).fold(0.0, f32::max);
    let (gw, gh) = (c.g.w, c.g.h);
    let top = 95.0;
    let clear = |d: Rect, y0: f32| y0 + stack + 6.0 <= d.y || y0 >= d.y + d.h + 6.0 || (gw - widest) * 0.5 >= d.x + d.w || (gw + widest) * 0.5 <= d.x;
    let y0 = match c.ui.dialog {
        Some(d) if !clear(d, top) => {
            if d.y - 10.0 - stack >= 6.0 {
                d.y - 10.0 - stack
            } else if d.y + d.h + 10.0 + stack <= gh - 6.0 {
                d.y + d.h + 10.0
            } else {
                gh - 14.0 - stack
            }
        }
        _ => top,
    };
    let mut y = y0 + h * 0.5;
    for t in &toasts {
        let a_in = out_cubic(t.t / 0.25);
        let a = show(t);
        let tw = c.g.measure(&t.text, fs, Style::Bold).min(c.g.w - 200.0);
        let w = tw + 84.0;
        let cx = c.g.w * 0.5;
        let yy = y - (1.0 - a_in.min(1.0)) * 16.0;
        let (col, icon) = match t.kind {
            ToastKind::Info => (TEXT_DIM, Icon::Info),
            ToastKind::Good => (GOOD, Icon::Check),
            ToastKind::Bad => (BAD, Icon::Warning),
            ToastKind::Reward => (GOLD, Icon::Sparkle),
        };
        c.g.push_alpha(a);
        c.g.soft_rect(cx - w * 0.5, yy - h * 0.5 + 6.0, w, h, 10.0, 14.0, hexa(0x000000, 0.5));
        c.g.rrect(cx - w * 0.5, yy - h * 0.5, w, h, 10.0, Fill::v(PANEL_TOP, PANEL_BOTTOM));
        c.g.stroke(cx - w * 0.5, yy - h * 0.5, w, h, 10.0, 1.2, alpha(BRASS, 0.6));
        c.g.rrect(cx - w * 0.5 + 1.0, yy - h * 0.5 + 10.0, 2.5, h - 20.0, 1.0, col);
        c.art.draw_fit(&mut c.g, Art::Icon(icon), cx - w * 0.5 + 34.0, yy, 26.0, col);
        c.g.text(&t.text, cx - w * 0.5 + 58.0, yy, TextOpts::body(fs, TEXT));
        c.g.pop();
        y += step * a;
    }
}

/// Small label tag ("NEW", "-25%").
pub fn tag(g: &mut Gfx, cx: f32, cy: f32, label: &str, color: Color, rot: f32) {
    let o = TextOpts::caps(13.0, TEXT).track(0.1);
    let w = g.measure_o(label, &o) + 18.0;
    let h = 22.0;
    g.rrect_rot(cx, cy + 2.0, w, h, 4.0, rot, hexa(0x000000, 0.35));
    g.rrect_rot(cx, cy, w, h, 4.0, rot, color);
    g.stroke_rot(cx, cy, w - 4.0, h - 4.0, 3.0, rot, 0.8, hexa(0xffffff, 0.35));
    g.text(label, cx, cy, o.rot(rot));
}

/// Journey star (filled in brass or an empty outline).
pub fn star(c: &mut Ctx, cx: f32, cy: f32, size: f32, filled: bool) {
    if filled {
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Star), cx, cy, size, GOLD);
    } else {
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::StarOutline), cx, cy, size, alpha(TEXT_DIM, 0.6));
    }
}

/// Hairline separator.
pub fn separator(g: &mut Gfx, x: f32, y: f32, w: f32) {
    g.rrect(x, y, w, 1.0, 0.5, Fill::h(alpha(BRASS, 0.0), alpha(BRASS, 0.0)));
    g.rrect(x, y, w * 0.5, 1.0, 0.5, Fill::h(alpha(BRASS, 0.0), alpha(BRASS, 0.35)));
    g.rrect(x + w * 0.5, y, w * 0.5, 1.0, 0.5, Fill::h(alpha(BRASS, 0.35), alpha(BRASS, 0.0)));
}

/// Label + value row used in statistics lists.
pub fn stat_row(c: &mut Ctx, r: Rect, icon: Icon, label: &str, value: &str) {
    well(&mut c.g, r, 8.0);
    let isz = (r.h * 0.5).min(30.0);
    c.art.draw_fit(&mut c.g, Art::Icon(icon), r.x + 16.0 + isz * 0.5, r.y + r.h * 0.5, isz, BRASS);
    let lx = r.x + 30.0 + isz;
    let fs = (r.h * 0.36).min(19.0);
    let vw = c.g.measure(value, fs * 1.15, Style::Black);
    let fs_l = c.g.fit(label, fs, Style::Bold, r.x + r.w - 32.0 - vw - lx);
    c.g.text(label, lx, r.y + r.h * 0.5, TextOpts::body(fs_l, TEXT_DIM));
    c.g.text(value, r.x + r.w - 16.0, r.y + r.h * 0.5, TextOpts::label(fs * 1.15).right());
}

#[cfg(test)]
mod tests {
    #[test]
    fn civil_dates() {
        assert_eq!(super::civil_date(0), (1970, 1, 1));
        assert_eq!(super::civil_date(951_782_400), (2000, 2, 29));
        assert_eq!(super::civil_date(1_796_774_400), (2026, 12, 9));
    }
}
