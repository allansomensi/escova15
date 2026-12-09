//! Immediate-mode UI: input, interaction state, per-widget animation memory, layers,
//! scrolling and toasts. Widgets live in [`widgets`].

pub mod anim;
pub mod nav;
pub mod text_edit;
pub mod widgets;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use macroquad::prelude::*;

use anim::{approach, Spring};

/// Stable widget id from any hashable value.
pub fn hid<T: Hash + ?Sized>(v: &T) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish() | 1
}

#[derive(Default)]
pub struct Input {
    /// Pointer in design units.
    pub mouse: Vec2,
    pub prev_mouse: Vec2,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub right_pressed: bool,
    /// Where the current press started.
    pub press_pos: Vec2,
    /// Total distance moved during the current press.
    pub press_travel: f32,
    pub wheel: f32,
    pub keys: Vec<KeyCode>,
    /// Text editing input of this frame, in the order it was typed.
    pub text: Vec<TextKey>,
    pub shift: bool,
    pub ctrl: bool,
}

/// One text editing input. Keys held down repeat at the system's rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextKey {
    Char(char),
    /// An editing key (arrows, Home/End, Backspace/Delete, Ctrl shortcuts) with its modifiers.
    Key(KeyCode, macroquad::miniquad::KeyMods),
}

/// Collects [`TextKey`]s from miniquad's event queue, in order.
#[derive(Default)]
struct TextEvents(Vec<TextKey>);

impl macroquad::miniquad::EventHandler for TextEvents {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn char_event(&mut self, ch: char, mods: macroquad::miniquad::KeyMods, _repeat: bool) {
        // Ctrl shortcuts aren't text (AltGr, which some layouts use for letters, is Ctrl+Alt)
        if !ch.is_control() && !(mods.ctrl && !mods.alt) && !mods.logo {
            self.0.push(TextKey::Char(ch));
        }
    }
    fn key_down_event(&mut self, key: KeyCode, mods: macroquad::miniquad::KeyMods, _repeat: bool) {
        use KeyCode::*;
        if matches!(key, Left | Right | Up | Down | Home | End | Backspace | Delete | Insert | A | C | V | X | Y | Z) {
            self.0.push(TextKey::Key(key, mods));
        }
    }
}

struct Mem {
    v: f32,
    spring: Spring,
    frame: u64,
}

/// Request to play a UI sound; drained by the app each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSound {
    Tap,
    Back,
    Tab,
    Toggle,
}

pub struct Ui {
    pub inp: Input,
    frame: u64,
    hot: u64,
    next_hot: u64,
    active: u64,
    focus: u64,
    mem: HashMap<u64, Mem>,
    /// Current drawing layer (modals push a layer); only the topmost layer drawn in the
    /// previous frame receives input.
    layer: u32,
    top_layer: u32,
    top_layer_next: u32,
    /// The current press turned into a drag/scroll: no click will fire on release.
    pub drag_cancel: bool,
    /// Sounds requested by widgets this frame.
    pub sounds: Vec<UiSound>,
    pub toasts: Vec<Toast>,
    pub dt: f32,
    pub time: f32,
    /// Seconds since the pointer last moved or clicked (idle hints).
    pub idle: f32,
    /// Text caret blink.
    pub caret: f32,
    /// Subscription to miniquad's input queue for [`TextKey`]s.
    text_sub: Option<usize>,
    /// Caret, selection and undo of each text field.
    pub edits: HashMap<u64, text_edit::Edit>,
    /// Mouse cursor widgets ask for this frame, and the one shown.
    pub cursor: macroquad::miniquad::CursorIcon,
    shown_cursor: macroquad::miniquad::CursorIcon,
    /// Keyboard and gamepad focus.
    pub nav: nav::Nav,
    /// Keys to press next frame (screenshots).
    pub inject: Vec<KeyCode>,
    /// Text to type next frame (screenshots).
    pub inject_text: Vec<char>,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub t: f32,
    pub dur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Good,
    Bad,
    Reward,
}

/// Result of [`Ui::interact`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Resp {
    pub hovered: bool,
    /// Pressed down this frame.
    pub pressed: bool,
    /// Held down (and started on this widget).
    pub held: bool,
    /// Released over the widget after pressing it: a click.
    pub clicked: bool,
    /// Smoothed hover 0..1.
    pub hover_t: f32,
    /// Smoothed press 0..1.
    pub press_t: f32,
}

impl Ui {
    pub fn new() -> Ui {
        Ui {
            inp: Input::default(),
            frame: 0,
            hot: 0,
            next_hot: 0,
            active: 0,
            focus: 0,
            mem: HashMap::new(),
            layer: 0,
            top_layer: 0,
            top_layer_next: 0,
            drag_cancel: false,
            sounds: vec![],
            toasts: vec![],
            dt: 0.016,
            time: 0.0,
            idle: 0.0,
            caret: 0.0,
            text_sub: None,
            edits: HashMap::new(),
            cursor: macroquad::miniquad::CursorIcon::Default,
            shown_cursor: macroquad::miniquad::CursorIcon::Default,
            nav: nav::Nav::default(),
            inject: vec![],
            inject_text: vec![],
        }
    }

    /// Reads input for this frame. `s` = design units → points.
    pub fn begin(&mut self, s: f32, dt: f32) {
        self.frame += 1;
        self.dt = dt;
        self.time += dt;
        self.caret += dt;
        let (mx, my) = mouse_position();
        let i = &mut self.inp;
        i.prev_mouse = i.mouse;
        i.mouse = vec2(mx / s, my / s);
        i.pressed = is_mouse_button_pressed(MouseButton::Left);
        i.released = is_mouse_button_released(MouseButton::Left);
        i.right_pressed = is_mouse_button_pressed(MouseButton::Right);
        i.down = is_mouse_button_down(MouseButton::Left);
        // touch input (Windows touch screens) maps to the left button
        for t in touches() {
            i.mouse = vec2(t.position.x / s, t.position.y / s);
            match t.phase {
                TouchPhase::Started => {
                    i.pressed = true;
                    i.down = true;
                }
                TouchPhase::Moved | TouchPhase::Stationary => i.down = true,
                TouchPhase::Ended | TouchPhase::Cancelled => i.released = true,
            }
        }
        if i.pressed {
            i.press_pos = i.mouse;
            i.press_travel = 0.0;
            self.drag_cancel = false;
        } else if i.down {
            i.press_travel += (i.mouse - i.prev_mouse).length();
        }
        let (_, wy) = mouse_wheel();
        // in wheel notches: miniquad passes Windows deltas in WHEEL_DELTA units (120 a notch;
        // precision touchpads send fractions of it), elsewhere about 1 a notch
        let unit = if cfg!(windows) { 120.0 } else { 1.0 };
        i.wheel = (wy / unit).clamp(-10.0, 10.0);
        // every key pressed this frame (get_last_key_pressed doesn't consume its key, so it
        // can't be drained in a loop)
        i.keys.clear();
        i.keys.extend(get_keys_pressed());
        i.keys.append(&mut self.inject);
        // gamepad buttons as keys, and held arrows repeating
        self.nav.input(&mut i.keys, dt);
        let sub = *self.text_sub.get_or_insert_with(macroquad::input::utils::register_input_subscriber);
        let mut text = TextEvents::default();
        macroquad::input::utils::repeat_all_miniquad_input(&mut text, sub);
        i.text = text.0;
        i.text.extend(self.inject_text.drain(..).map(TextKey::Char));
        // the char queue is not used, but would grow forever if not drained
        while get_char_pressed().is_some() {}
        i.shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        i.ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        if i.pressed || (i.mouse - i.prev_mouse).length_squared() > 0.5 || !i.keys.is_empty() {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
        self.hot = self.next_hot;
        self.next_hot = 0;
        self.top_layer = self.top_layer_next;
        self.top_layer_next = 0;
        self.layer = 0;
        self.cursor = macroquad::miniquad::CursorIcon::Default;
        if !self.inp.down && !self.inp.released {
            self.active = 0;
        }
        if self.inp.pressed && self.focus != 0 {
            // clicking anywhere drops text focus unless a text field claims it again
            self.focus = 0;
        }
        if self.focus != 0 && self.inp.keys.contains(&KeyCode::Tab) {
            // Tab leaves a text field for the next widget
            self.focus = 0;
        }
        let i = &self.inp;
        let pointer = i.pressed || i.right_pressed || i.wheel != 0.0 || (i.mouse - i.prev_mouse).length_squared() > 9.0;
        let used = self.nav.step(&i.keys, i.shift, i.mouse, pointer, self.focus != 0);
        self.inp.keys.retain(|k| !used.contains(k));
    }

    /// The focused widget `id` takes Left / Right itself next frame (sliders); true while it
    /// has the keyboard focus.
    pub fn nav_claim_sideways(&mut self, id: u64) -> bool {
        let mine = self.nav.on && self.nav.focus == id;
        if mine {
            self.nav.claim_h_next = id;
        }
        mine
    }

    /// The scene handles the arrows and Enter itself this frame (call every frame it does).
    pub fn nav_hold(&mut self) {
        self.nav.hold_next = true;
    }

    /// End of frame bookkeeping.
    pub fn end(&mut self) {
        if self.inp.released {
            self.active = 0;
        }
        if self.cursor != self.shown_cursor {
            self.shown_cursor = self.cursor;
            macroquad::miniquad::window::set_mouse_cursor(self.cursor);
        }
        let f = self.frame;
        if f.is_multiple_of(120) {
            self.mem.retain(|_, m| f - m.frame < 600);
        }
        let dt = self.dt;
        for t in &mut self.toasts {
            t.t += dt;
        }
        self.toasts.retain(|t| t.t < t.dur);
    }

    // ───────────── layers ─────────────

    /// Starts a modal layer: widgets drawn until [`Ui::pop_layer`] get input, everything
    /// below stops receiving it.
    pub fn push_layer(&mut self) {
        self.layer += 1;
        self.top_layer_next = self.top_layer_next.max(self.layer);
    }

    pub fn pop_layer(&mut self) {
        self.layer = self.layer.saturating_sub(1);
    }

    /// Whether widgets in the current layer can receive input.
    pub fn input_here(&self) -> bool {
        self.layer >= self.top_layer
    }

    /// Whether any modal layer is open.
    pub fn modal_open(&self) -> bool {
        self.top_layer > 0
    }

    // ───────────── memory ─────────────

    fn mem(&mut self, id: u64, init: f32) -> &mut Mem {
        let f = self.frame;
        let m = self.mem.entry(id).or_insert(Mem { v: init, spring: Spring::new(init), frame: f });
        m.frame = f;
        m
    }

    /// Exponentially smoothed value per id.
    pub fn smooth(&mut self, id: u64, target: f32, speed: f32) -> f32 {
        let dt = self.dt;
        let m = self.mem(id, target);
        m.v = approach(m.v, target, speed, dt);
        m.v
    }

    /// Same as [`Ui::smooth`] but starting from `init` the first time.
    pub fn smooth_from(&mut self, id: u64, init: f32, target: f32, speed: f32) -> f32 {
        let dt = self.dt;
        let m = self.mem(id, init);
        m.v = approach(m.v, target, speed, dt);
        m.v
    }

    /// Bouncy spring per id.
    pub fn spring(&mut self, id: u64, target: f32, k: f32, d: f32) -> f32 {
        let dt = self.dt;
        let m = self.mem(id, target);
        m.spring.step(target, k, d, dt)
    }

    pub fn kick(&mut self, id: u64, v: f32) {
        self.mem(id, 0.0).spring.kick(v);
    }

    /// A value that counts toward `target` (numbers ticking up). Returns the shown value.
    pub fn counter(&mut self, id: u64, target: f32) -> f32 {
        let dt = self.dt;
        let m = self.mem(id, target);
        let diff = target - m.v;
        if diff.abs() < 0.5 {
            m.v = target;
        } else {
            let step = (diff.abs() * 4.0 * dt).max(dt * 30.0).min(diff.abs());
            m.v += step * diff.signum();
        }
        m.v
    }

    /// Time accumulator per id (seconds since first asked, reset with [`Ui::reset`]).
    pub fn age(&mut self, id: u64) -> f32 {
        let dt = self.dt;
        let m = self.mem(id, 0.0);
        m.v += dt;
        m.v
    }

    pub fn reset(&mut self, id: u64) {
        self.mem.remove(&id);
    }

    // ───────────── interaction ─────────────

    /// Hit-tests `r` and updates hover/press state for widget `id`.
    pub fn interact(&mut self, id: u64, r: Rect, enabled: bool) -> Resp {
        let can = enabled && self.input_here();
        let over = can && r.contains(self.inp.mouse);
        if over {
            self.next_hot = id;
        }
        // the last widget drawn under the pointer in the previous frame wins (top-most)
        let mut resp = Resp { hovered: over && !self.nav.on && (self.hot == id || self.hot == 0), ..Resp::default() };
        if can {
            // keys and gamepad: a widget the focus can reach; the focused one looks hovered
            self.nav.cands.push((id, r));
            if self.nav.on && self.nav.focus == id {
                resp.hovered = true;
                self.nav.rect_next = Some(r);
            }
            if self.nav.activate == id {
                resp.clicked = true;
            }
        }
        if resp.hovered && self.inp.pressed && self.active == 0 {
            self.active = id;
            resp.pressed = true;
        }
        resp.held = self.active == id && self.inp.down;
        if self.active == id && self.inp.released {
            resp.clicked = over && !self.drag_cancel;
        }
        let hover_target = if resp.hovered { 1.0 } else { 0.0 };
        let press_target = if resp.held && over { 1.0 } else { 0.0 };
        resp.hover_t = self.smooth(id ^ 0x5151, hover_target, 18.0);
        resp.press_t = self.smooth(id ^ 0x7373, press_target, 30.0);
        resp
    }

    /// Whether the pointer is over `r` in a layer that receives input.
    pub fn over(&self, r: Rect) -> bool {
        self.input_here() && r.contains(self.inp.mouse)
    }

    /// Claims the pointer (e.g. a drag in progress) so widgets under it don't react.
    pub fn claim(&mut self, id: u64) {
        self.active = id;
    }

    pub fn key(&self, k: KeyCode) -> bool {
        self.input_here() && self.inp.keys.contains(&k)
    }

    /// Escape / back pressed in the current layer.
    pub fn back_pressed(&self) -> bool {
        self.key(KeyCode::Escape) || (self.input_here() && self.inp.right_pressed)
    }

    pub fn focus(&mut self, id: u64) {
        self.focus = id;
        self.caret = 0.0;
    }

    /// Frame counter (one per [`Ui::begin`]).
    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn focused(&self, id: u64) -> bool {
        self.focus == id
    }

    pub fn has_focus(&self) -> bool {
        self.focus != 0
    }

    pub fn sound(&mut self, s: UiSound) {
        if !self.sounds.contains(&s) {
            self.sounds.push(s);
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let text = text.into();
        if self.toasts.iter().any(|t| t.text == text && t.t < 0.5) {
            return;
        }
        self.toasts.push(Toast { text, kind, t: 0.0, dur: 2.8 });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }
}

/// Inertial scrolling for lists and maps (drag, wheel, fling, rubber band).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll {
    pub off: f32,
    pub vel: f32,
    dragging: bool,
    last: f32,
    pub max: f32,
    /// Where the mouse wheel is taking the offset (eased toward), while it glides.
    wheel_to: Option<f32>,
}

impl Scroll {
    pub fn new() -> Scroll {
        Scroll::default()
    }

    /// Keys and gamepad: brings a focused widget cut by the view's edge fully into view, and
    /// scrolls on when the focus finds nothing further that way inside the view.
    fn follow_focus(&mut self, ui: &mut Ui, view: Rect, len: f32, vertical: bool) {
        let Some(r) = ui.nav.rect.filter(|_| ui.nav.on && ui.input_here()) else { return };
        let (a, b, lo, hi) = if vertical { (r.y, r.y + r.h, view.y, view.y + view.h) } else { (r.x, r.x + r.w, view.x, view.x + view.w) };
        let across = if vertical { r.x < view.x + view.w && view.x < r.x + r.w } else { r.y < view.y + view.h && view.y < r.y + r.h };
        // only widgets that are (at least partly) inside the view belong to it
        if !across || b <= lo || a >= hi {
            return;
        }
        let m = 12.0;
        let to = if a < lo {
            Some(self.off - (lo - a) - m)
        } else if b > hi {
            Some(self.off + (b - hi) + m)
        } else if let Some(d) = ui.nav.blocked {
            let s = if vertical { d.y } else { d.x };
            (s != 0.0).then_some(self.off + s * len * 0.6)
        } else {
            None
        };
        if let Some(to) = to {
            self.wheel_to = Some(to.clamp(0.0, self.max));
            self.vel = 0.0;
            ui.nav.blocked = None;
        }
    }

    /// Updates the scroll offset for a viewport `view` (design rect) with content of
    /// `content` length along `vertical` (true) or horizontal axis.
    pub fn update(&mut self, ui: &mut Ui, view: Rect, content: f32, vertical: bool) {
        let len = if vertical { view.h } else { view.w };
        self.max = (content - len).max(0.0);
        let pos = if vertical { ui.inp.mouse.y } else { ui.inp.mouse.x };
        let inside = ui.over(view);
        self.follow_focus(ui, view, len, vertical);
        if inside && ui.inp.wheel != 0.0 {
            // each notch moves the target; the content glides there (notches add up)
            self.vel = 0.0;
            // large values are pixel deltas (macOS trackpads), not notches
            let step = if ui.inp.wheel.abs() > 2.0 { 18.0 } else { 120.0 };
            let from = self.wheel_to.unwrap_or(self.off.clamp(0.0, self.max));
            self.wheel_to = Some((from - ui.inp.wheel * step).clamp(0.0, self.max));
        }
        if ui.inp.pressed && inside {
            self.dragging = true;
            self.last = pos;
            self.vel = 0.0;
            self.wheel_to = None;
        }
        if self.dragging {
            if ui.inp.down {
                let d = pos - self.last;
                self.last = pos;
                if ui.inp.press_travel > 10.0 {
                    ui.drag_cancel = true;
                }
                let resist = if self.off < 0.0 || self.off > self.max { 0.45 } else { 1.0 };
                self.off -= d * resist;
                if ui.dt > 0.0 {
                    self.vel = approach(self.vel, -d / ui.dt, 25.0, ui.dt);
                }
            } else {
                self.dragging = false;
            }
        } else if let Some(to) = self.wheel_to {
            // ease out toward the wheel's target, the same at any frame rate
            let to = to.clamp(0.0, self.max);
            self.off += (to - self.off) * (1.0 - (-14.0 * ui.dt).exp());
            if (to - self.off).abs() < 0.3 {
                self.off = to;
                self.wheel_to = None;
            }
        } else {
            self.off += self.vel * ui.dt;
            self.vel *= (-3.2 * ui.dt).exp();
            if self.vel.abs() < 5.0 {
                self.vel = 0.0;
            }
            // rubber band back into range
            if self.off < 0.0 {
                self.off = approach(self.off, 0.0, 14.0, ui.dt);
                if self.off > -0.3 {
                    self.off = 0.0;
                }
                self.vel = 0.0;
            } else if self.off > self.max {
                self.off = approach(self.off, self.max, 14.0, ui.dt);
                if self.off < self.max + 0.3 {
                    self.off = self.max;
                }
                self.vel = 0.0;
            }
        }
        if !self.dragging {
            self.off = self.off.clamp(-200.0, self.max + 200.0);
        }
    }

}
