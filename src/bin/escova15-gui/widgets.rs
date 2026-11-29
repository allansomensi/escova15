//! Componentes de interface (modo imediato) com camadas para janelas modais.

use macroquad::prelude::*;

use crate::audio::Sfx;
use crate::gfx::*;
use crate::gfx::{GOLD, RED};

pub struct Ui {
    pub mouse: Vec2,
    pub click: bool,
    pub down: bool,
    pub released: bool,
    pub wheel: f32,
    /// Camada que recebe entrada neste quadro (modais ficam em camadas maiores).
    pub input_layer: u32,
    pub layer: u32,
    pub hover: u64,
    prev_hover: u64,
    pub sounds: Vec<Sfx>,
    pub focus: u64,
    pub chars: Vec<char>,
    pub backspace: bool,
    pub enter: bool,
    pub esc: bool,
    pub tab: bool,
    pub consumed: bool,
    pub drag: Option<(u64, f32)>,
    pub time: f32,
    pub cursor_text: bool,
}

impl Ui {
    pub fn new() -> Ui {
        Ui {
            mouse: Vec2::ZERO,
            click: false,
            down: false,
            released: false,
            wheel: 0.0,
            input_layer: 0,
            layer: 0,
            hover: 0,
            prev_hover: 0,
            sounds: vec![],
            focus: 0,
            chars: vec![],
            backspace: false,
            enter: false,
            esc: false,
            tab: false,
            consumed: false,
            drag: None,
            time: 0.0,
            cursor_text: false,
        }
    }

    pub fn begin(&mut self, g: &Gfx) {
        self.mouse = g.mouse();
        self.click = is_mouse_button_pressed(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        self.released = is_mouse_button_released(MouseButton::Left);
        self.wheel = mouse_wheel().1;
        self.chars.clear();
        while let Some(c) = get_char_pressed() {
            if !c.is_control() {
                self.chars.push(c);
            }
        }
        self.backspace = is_key_pressed(KeyCode::Backspace);
        self.enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        self.esc = is_key_pressed(KeyCode::Escape);
        self.tab = is_key_pressed(KeyCode::Tab);
        self.prev_hover = self.hover;
        self.hover = 0;
        self.consumed = false;
        self.layer = 0;
        self.time = get_time() as f32;
        if !self.down {
            self.drag = None;
        }
    }

    pub fn end(&mut self) {
        if self.hover != 0 && self.hover != self.prev_hover {
            self.sounds.push(Sfx::Hover);
        }
        if self.click && !self.consumed {
            // clique fora de campo de texto tira o foco
            self.focus = 0;
        }
    }

    pub fn active(&self) -> bool {
        self.layer >= self.input_layer
    }

    pub fn inside(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.active() && self.mouse.x >= x && self.mouse.x <= x + w && self.mouse.y >= y && self.mouse.y <= y + h
    }

    /// Clique na área (consome o clique).
    pub fn hit(&mut self, x: f32, y: f32, w: f32, h: f32) -> bool {
        if self.click && !self.consumed && self.inside(x, y, w, h) {
            self.consumed = true;
            return true;
        }
        false
    }

    pub fn id(x: f32, y: f32, salt: &str) -> u64 {
        let mut h: u64 = 1469598103934665603;
        for b in salt.bytes().chain(x.to_bits().to_le_bytes()).chain(y.to_bits().to_le_bytes()) {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        h | 1
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Primary,
    Secondary,
    Danger,
    Ghost,
    Green,
}

pub fn button(g: &Gfx, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, label: &str, style: Style, enabled: bool) -> bool {
    button_icon(g, ui, x, y, w, h, label, None, style, enabled)
}

#[allow(clippy::too_many_arguments)]
pub fn button_icon(g: &Gfx, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, label: &str, icon: Option<Icon>, style: Style, enabled: bool) -> bool {
    let hover = enabled && ui.inside(x, y, w, h);
    let pressed = hover && ui.down;
    if hover {
        ui.hover = Ui::id(x, y, label);
    }
    let (mut top, mut bot, txt) = match style {
        Style::Primary => (hex(0xffd96a), hex(0xd49a24), hex(0x3a2300)),
        Style::Secondary => (hex(0x34383f), hex(0x22252b), INK),
        Style::Danger => (hex(0xe0584f), hex(0xa82c25), WHITE),
        Style::Ghost => (rgba(1.0, 1.0, 1.0, 0.06), rgba(1.0, 1.0, 1.0, 0.03), INK),
        Style::Green => (hex(0x5fd37c), hex(0x2b9a4a), hex(0x05240f)),
    };
    if !enabled {
        top = mix(top, hex(0x2a2a2a), 0.7);
        bot = mix(bot, hex(0x1a1a1a), 0.7);
    } else if hover {
        top = mix(top, WHITE, 0.12);
        bot = mix(bot, WHITE, 0.08);
    }
    let dy = if pressed { 2.0 } else { 0.0 };
    let r = (h * 0.28).min(14.0);
    if style != Style::Ghost {
        g.shadow(x, y + dy, w, h, r, if pressed { 0.4 } else { 0.8 });
    }
    g.rrect_grad(x, y + dy, w, h, r, top, bot);
    if style != Style::Ghost {
        g.rrect_grad(x + 2.0, y + dy + 1.5, w - 4.0, h * 0.45, r - 1.0, rgba(1.0, 1.0, 1.0, 0.16), rgba(1.0, 1.0, 1.0, 0.0));
    }
    let edge = if hover { alpha(GOLD, 0.9) } else { rgba(1.0, 1.0, 1.0, 0.10) };
    g.rrect_line(x, y + dy, w, h, r, 1.2, edge);
    let tc = if enabled { txt } else { alpha(txt, 0.45) };
    let mut size = (h * 0.42).clamp(12.0, 26.0);
    let extra = if icon.is_some() && !label.is_empty() { 1.4 } else { 0.0 };
    while size > 11.0 && g.tw(label, size, F::Bold) + size * extra > w - 20.0 {
        size -= 1.0;
    }
    match icon {
        Some(ic) if !label.is_empty() => {
            let tw = g.tw(label, size, F::Bold);
            let total = tw + size * 1.4;
            let sx = x + w / 2.0 - total / 2.0;
            g.icon(ic, sx + size * 0.5, y + h / 2.0 + dy, size * 1.05, tc);
            g.text(label, sx + size * 1.4, y + h / 2.0 + dy + size * 0.36, size, tc, F::Bold);
        }
        Some(ic) => g.icon(ic, x + w / 2.0, y + h / 2.0 + dy, h * 0.55, tc),
        None => {
            let label = g.ellipsize(label, size, F::Bold, w - 12.0);
            g.text_c(&label, x + w / 2.0, y + h / 2.0 + dy, size, tc, F::Bold);
        }
    }
    if hover && ui.click && !ui.consumed {
        ui.consumed = true;
        ui.sounds.push(Sfx::Click);
        return true;
    }
    false
}

/// Botão grande do menu principal (cartão com ícone).
#[allow(clippy::too_many_arguments)]
pub fn tile(g: &Gfx, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, title: &str, sub: &str, icon: Icon, accent: Color, badge: u32) -> bool {
    let hover = ui.inside(x, y, w, h);
    if hover {
        ui.hover = Ui::id(x, y, title);
    }
    let lift = if hover { 4.0 } else { 0.0 };
    let y = y - lift;
    g.shadow(x, y, w, h, 18.0, if hover { 1.4 } else { 1.0 });
    g.rrect_grad(x, y, w, h, 18.0, mix(accent, hex(0x111418), 0.55), mix(accent, hex(0x07080a), 0.82));
    g.rrect_grad(x + 2.0, y + 2.0, w - 4.0, h * 0.5, 16.0, rgba(1.0, 1.0, 1.0, 0.10), rgba(1.0, 1.0, 1.0, 0.0));
    g.rrect_line(x, y, w, h, 18.0, if hover { 2.0 } else { 1.2 }, if hover { alpha(GOLD, 0.9) } else { alpha(accent, 0.6) });
    let isz = (h * 0.42).min(72.0);
    g.circle(x + w / 2.0, y + h * 0.40, isz * 0.78, alpha(accent, 0.25));
    g.icon(icon, x + w / 2.0, y + h * 0.40, isz, mix(accent, WHITE, 0.45));
    g.text_shadow_c(title, x + w / 2.0, y + h * 0.76, (h * 0.13).clamp(16.0, 30.0), INK, F::Bold);
    if !sub.is_empty() {
        let s = g.ellipsize(sub, 14.0, F::Sans, w - 16.0);
        g.text_c(&s, x + w / 2.0, y + h * 0.9, 14.0, MUTED, F::Sans);
    }
    if badge > 0 {
        g.circle(x + w - 18.0, y + 18.0, 14.0, RED);
        g.text_c(&badge.min(99).to_string(), x + w - 18.0, y + 18.0, 14.0, WHITE, F::Bold);
    }
    if hover && ui.click && !ui.consumed {
        ui.consumed = true;
        ui.sounds.push(Sfx::Click);
        return true;
    }
    false
}

/// Botões segmentados; retorna o índice clicado.
pub fn segmented(g: &Gfx, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, opts: &[&str], sel: usize) -> Option<usize> {
    let n = opts.len().max(1) as f32;
    let bw = w / n;
    g.rrect(x, y, w, h, h * 0.3, rgba(0.0, 0.0, 0.0, 0.35));
    let mut out = None;
    for (i, o) in opts.iter().enumerate() {
        let bx = x + i as f32 * bw;
        let hover = ui.inside(bx, y, bw, h);
        if hover {
            ui.hover = Ui::id(bx, y, o);
        }
        if i == sel {
            g.rrect_grad(bx + 3.0, y + 3.0, bw - 6.0, h - 6.0, h * 0.25, hex(0xffd96a), hex(0xd49a24));
        } else if hover {
            g.rrect(bx + 3.0, y + 3.0, bw - 6.0, h - 6.0, h * 0.25, rgba(1.0, 1.0, 1.0, 0.08));
        }
        let mut size = (h * 0.4).clamp(12.0, 20.0);
        while size > 11.0 && g.tw(o, size, F::Bold) > bw - 12.0 {
            size -= 0.5;
        }
        let label = g.ellipsize(o, size, F::Bold, bw - 10.0);
        g.text_c(&label, bx + bw / 2.0, y + h / 2.0, size, if i == sel { hex(0x3a2300) } else { INK }, F::Bold);
        if hover && ui.click && !ui.consumed {
            ui.consumed = true;
            ui.sounds.push(Sfx::Click);
            out = Some(i);
        }
    }
    out
}

pub fn slider(g: &Gfx, ui: &mut Ui, id: &str, x: f32, y: f32, w: f32, value: f32) -> f32 {
    let key = Ui::id(x, y, id);
    let h = 28.0;
    let hover = ui.inside(x - 10.0, y, w + 20.0, h);
    if hover && ui.click && !ui.consumed {
        ui.consumed = true;
        ui.drag = Some((key, 0.0));
    }
    let mut v = value;
    if let Some((k, _)) = ui.drag {
        if k == key && ui.down {
            v = ((ui.mouse.x - x) / w).clamp(0.0, 1.0);
        }
    }
    let cy = y + h / 2.0;
    g.rrect(x, cy - 4.0, w, 8.0, 4.0, rgba(0.0, 0.0, 0.0, 0.45));
    g.rrect_grad(x, cy - 4.0, w * v, 8.0, 4.0, hex(0xffd96a), hex(0xd49a24));
    g.circle(x + w * v, cy, 11.0, if hover { WHITE } else { hex(0xf0e8d0) });
    g.circle(x + w * v, cy, 6.0, GOLD_D);
    g.text(&format!("{}%", (v * 100.0).round()), x + w + 18.0, cy + 6.0, 16.0, MUTED, F::Bold);
    v
}

/// Campo de texto. Retorna true quando Enter é pressionado com foco.
#[allow(clippy::too_many_arguments)]
pub fn text_input(g: &Gfx, ui: &mut Ui, id: &str, x: f32, y: f32, w: f32, h: f32, text: &mut String, placeholder: &str, max: usize) -> bool {
    let key = Ui::id(x, y, id);
    let hover = ui.inside(x, y, w, h);
    if hover {
        ui.cursor_text = true;
    }
    if hover && ui.click && !ui.consumed {
        ui.consumed = true;
        ui.focus = key;
    }
    let focused = ui.focus == key && ui.active();
    g.rrect(x, y, w, h, 10.0, rgba(0.0, 0.0, 0.0, 0.45));
    g.rrect_line(x, y, w, h, 10.0, if focused { 2.0 } else { 1.0 }, if focused { GOLD } else { rgba(1.0, 1.0, 1.0, 0.15) });
    let mut submitted = false;
    if focused {
        for c in ui.chars.clone() {
            if text.chars().count() < max {
                text.push(c);
            }
        }
        if ui.backspace {
            text.pop();
        }
        if is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::V) {
            // colar não é suportado em todas as plataformas sem dependências extras
        }
        if ui.enter {
            submitted = true;
        }
    }
    let size = (h * 0.42).clamp(13.0, 20.0);
    if text.is_empty() && !focused {
        g.text(placeholder, x + 12.0, y + h / 2.0 + size * 0.36, size, alpha(MUTED, 0.7), F::Sans);
    } else {
        // mostra o final do texto se não couber
        let mut shown: String = text.clone();
        while g.tw(&shown, size, F::Sans) > w - 28.0 && !shown.is_empty() {
            shown.remove(0);
        }
        g.text(&shown, x + 12.0, y + h / 2.0 + size * 0.36, size, INK, F::Sans);
        if focused && (ui.time * 2.0).fract() < 0.55 {
            let cx = x + 13.0 + g.tw(&shown, size, F::Sans);
            g.rect(cx, y + h * 0.22, 2.0, h * 0.56, GOLD);
        }
    }
    submitted
}

pub fn progress(g: &Gfx, x: f32, y: f32, w: f32, h: f32, frac: f32, c1: Color, c2: Color) {
    g.rrect(x, y, w, h, h / 2.0, rgba(1.0, 1.0, 1.0, 0.12));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        g.rrect_grad(x, y, (w * f).max(h), h, h / 2.0, c1, c2);
    }
}

pub fn coins_badge(g: &Gfx, x: f32, y: f32, coins: u64) {
    let txt = fmt_num(coins);
    let w = g.tw(&txt, 20.0, F::Bold) + 52.0;
    g.rrect(x, y, w, 38.0, 19.0, rgba(0.0, 0.0, 0.0, 0.45));
    g.rrect_line(x, y, w, 38.0, 19.0, 1.0, alpha(GOLD, 0.35));
    g.icon(Icon::Coin, x + 19.0, y + 19.0, 26.0, WHITE);
    g.text(&txt, x + 38.0, y + 26.0, 20.0, GOLD, F::Bold);
}

pub fn fmt_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Bandeira simplificada do país.
pub fn flag(g: &Gfx, code: &str, x: f32, y: f32, w: f32, h: f32) {
    let Some(c) = crate::content::country(code) else {
        g.rrect(x, y, w, h, 2.0, rgba(0.5, 0.5, 0.5, 0.6));
        return;
    };
    let cols = [hex(c.5[0]), hex(c.5[1]), hex(c.5[2])];
    match c.4 {
        'v' => {
            for i in 0..3 {
                g.rect(x + i as f32 * w / 3.0, y, w / 3.0 + 0.5, h, cols[i]);
            }
        }
        'b' => {
            g.rect(x, y, w, h, cols[0]);
            g.tri(vec2(x + w * 0.1, y + h / 2.0), vec2(x + w / 2.0, y + h * 0.1), vec2(x + w * 0.9, y + h / 2.0), cols[1]);
            g.tri(vec2(x + w * 0.1, y + h / 2.0), vec2(x + w / 2.0, y + h * 0.9), vec2(x + w * 0.9, y + h / 2.0), cols[1]);
            g.circle(x + w / 2.0, y + h / 2.0, h * 0.24, cols[2]);
        }
        'x' => {
            g.rect(x, y, w, h, cols[0]);
            g.rect(x + w * 0.4, y, w * 0.2, h, cols[1]);
            g.rect(x, y + h * 0.38, w, h * 0.24, cols[1]);
            g.rect(x + w * 0.45, y, w * 0.1, h, cols[2]);
            g.rect(x, y + h * 0.44, w, h * 0.12, cols[2]);
            if code == "JP" {
                g.rect(x, y, w, h, WHITE);
                g.circle(x + w / 2.0, y + h / 2.0, h * 0.3, cols[1]);
            }
        }
        _ => {
            for i in 0..3 {
                g.rect(x, y + i as f32 * h / 3.0, w, h / 3.0 + 0.5, cols[i]);
            }
        }
    }
    g.rrect_line(x, y, w, h, 2.0, 1.0, rgba(0.0, 0.0, 0.0, 0.35));
}
