//! Playing without a mouse: focus that moves between widgets with the arrow keys, Tab or a
//! gamepad, Enter / Space / the A button to press the focused widget, and the gamepad's
//! buttons turned into the keys the game already knows.
//!
//! Every enabled widget of the top layer registers its rect while it is drawn; at the start
//! of the next frame the arrows pick the nearest one in their direction. Moving the mouse
//! hands control back to the pointer and hides the focus.

use macroquad::prelude::*;

/// Seconds a direction is held before it repeats, then between repeats.
const REPEAT_AFTER: f32 = 0.42;
const REPEAT_EVERY: f32 = 0.085;

const DIRS: [KeyCode; 4] = [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down];

#[derive(Default)]
pub struct Nav {
    /// Keys or a gamepad are in use: the focus shows and Enter presses it.
    pub on: bool,
    /// Focused widget.
    pub focus: u64,
    /// Where the focused widget was drawn last frame.
    pub rect: Option<Rect>,
    /// Where it is drawn this frame (filled in while widgets are drawn).
    pub(super) rect_next: Option<Rect>,
    /// Widgets of the top layer drawn this frame, in order.
    pub(super) cands: Vec<(u64, Rect)>,
    prev: Vec<(u64, Rect)>,
    /// Widget pressed by key this frame.
    pub(super) activate: u64,
    /// The scene takes the arrows and Enter itself (the card table): asked every frame.
    hold: bool,
    pub(super) hold_next: bool,
    /// A focused widget that uses Left / Right itself (a slider), asked every frame.
    claim_h: u64,
    pub(super) claim_h_next: u64,
    /// The last move found nothing that way: a scroll view under the focus may scroll.
    pub blocked: Option<Vec2>,
    /// Seconds each direction has been held (key repeat).
    rep: [f32; 4],
    pad: Option<Pad>,
    pad_tried: bool,
}

impl Nav {
    /// Where the focus ring goes this frame (None while the mouse is in use).
    pub fn ring(&self) -> Option<Rect> {
        self.rect_next.filter(|_| self.on)
    }

    /// Turns gamepad input into keys and repeats held directions. Call after the frame's
    /// keys are read.
    pub(super) fn input(&mut self, keys: &mut Vec<KeyCode>, dt: f32) -> bool {
        if !self.pad_tried {
            self.pad_tried = true;
            self.pad = Pad::new();
        }
        let mut held = [false; 4];
        let mut used = false;
        if let Some(p) = &mut self.pad {
            let (pressed, h) = p.poll();
            used = !pressed.is_empty();
            keys.extend(pressed);
            held = h;
        }
        for (k, key) in DIRS.iter().enumerate() {
            let down = held[k] || is_key_down(*key);
            if !down || keys.contains(key) {
                self.rep[k] = 0.0;
                continue;
            }
            self.rep[k] += dt;
            if self.rep[k] >= REPEAT_AFTER {
                self.rep[k] -= REPEAT_EVERY;
                keys.push(*key);
            }
        }
        used
    }

    /// Moves the focus for this frame's keys. `pointer` = the mouse moved or clicked;
    /// `typing` = a text field has the keyboard. Returns the keys it used up.
    pub(super) fn step(&mut self, keys: &[KeyCode], shift: bool, mouse: Vec2, pointer: bool, typing: bool) -> Vec<KeyCode> {
        // (the two lists trade places, keeping their room: no allocation every frame)
        std::mem::swap(&mut self.prev, &mut self.cands);
        self.cands.clear();
        self.rect = self.rect_next.take();
        self.hold = std::mem::take(&mut self.hold_next);
        self.claim_h = std::mem::take(&mut self.claim_h_next);
        self.activate = 0;
        self.blocked = None;
        if pointer {
            self.on = false;
        }
        if typing || self.hold {
            return vec![];
        }
        let mut used = vec![];
        let sideways = !(self.on && self.claim_h != 0 && self.claim_h == self.focus);
        let dir = keys.iter().find_map(|k| match k {
            KeyCode::Left if sideways => Some(vec2(-1.0, 0.0)),
            KeyCode::Right if sideways => Some(vec2(1.0, 0.0)),
            KeyCode::Up => Some(vec2(0.0, -1.0)),
            KeyCode::Down => Some(vec2(0.0, 1.0)),
            _ => None,
        });
        let tab = keys.contains(&KeyCode::Tab);
        let known = self.prev.iter().position(|(id, _)| *id == self.focus);
        if dir.is_some() || tab {
            used.extend(keys.iter().copied().filter(|k| match k {
                KeyCode::Left | KeyCode::Right => sideways,
                KeyCode::Up | KeyCode::Down | KeyCode::Tab => true,
                _ => false,
            }));
            if !self.on || known.is_none() {
                // the first key shows the focus where the player was looking: the widget
                // nearest to the pointer
                self.on = true;
                self.focus = nearest(&self.prev, mouse).unwrap_or(0);
            } else if let Some(i) = known {
                if tab {
                    let n = self.prev.len();
                    let j = if shift { (i + n - 1) % n } else { (i + 1) % n };
                    self.focus = self.prev[j].0;
                } else if let Some(d) = dir {
                    match toward(&self.prev, self.prev[i].1, d) {
                        Some(id) => self.focus = id,
                        None => self.blocked = Some(d),
                    }
                }
            }
            return used;
        }
        let press = keys.iter().any(|k| matches!(k, KeyCode::Enter | KeyCode::KpEnter | KeyCode::Space));
        if press && self.on && known.is_some() {
            self.activate = self.focus;
            used.extend(keys.iter().copied().filter(|k| matches!(k, KeyCode::Enter | KeyCode::KpEnter | KeyCode::Space)));
        }
        used
    }
}

fn center(r: Rect) -> Vec2 {
    vec2(r.x + r.w * 0.5, r.y + r.h * 0.5)
}

fn nearest(cands: &[(u64, Rect)], p: Vec2) -> Option<u64> {
    cands.iter().min_by(|a, b| center(a.1).distance_squared(p).total_cmp(&center(b.1).distance_squared(p))).map(|c| c.0)
}

/// The widget the focus moves to from `from` going `d`: the closest one ahead, preferring
/// those in line with it.
pub fn toward(cands: &[(u64, Rect)], from: Rect, d: Vec2) -> Option<u64> {
    let o = center(from);
    let mut best: Option<(u64, f32)> = None;
    for &(id, r) in cands {
        if r == from {
            continue;
        }
        let c = center(r);
        let v = c - o;
        let along = v.dot(d);
        // ahead of the current widget's edge, not merely its centre
        let edge = if d.x != 0.0 { from.w * 0.5 } else { from.h * 0.5 };
        if along <= edge * 0.5 {
            continue;
        }
        let across = (v - d * along).length();
        // overlapping rows / columns count as in line
        let overlap = if d.x != 0.0 { r.y < from.y + from.h && from.y < r.y + r.h } else { r.x < from.x + from.w && from.x < r.x + r.w };
        let score = along + across * if overlap { 0.5 } else { 2.5 };
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((id, score));
        }
    }
    best.map(|b| b.0)
}

/// A gamepad through gilrs: the A button is Enter, B / Back / Start are Escape, X is Space,
/// the shoulder buttons are Page Up / Page Down, the d-pad and left stick are the arrows.
struct Pad {
    g: gilrs::Gilrs,
    /// Stick directions held (left, right, up, down), with hysteresis.
    stick: [bool; 4],
    dpad: [bool; 4],
}

impl Pad {
    fn new() -> Option<Pad> {
        match gilrs::Gilrs::new() {
            Ok(g) => Some(Pad { g, stick: [false; 4], dpad: [false; 4] }),
            Err(e) => {
                eprintln!("gamepads unavailable: {e}");
                None
            }
        }
    }

    /// Keys pressed this frame and directions held.
    fn poll(&mut self) -> (Vec<KeyCode>, [bool; 4]) {
        use gilrs::{Axis, Button, EventType};
        let mut keys = vec![];
        let mut active = None;
        while let Some(ev) = self.g.next_event() {
            active = Some(ev.id);
            match ev.event {
                EventType::ButtonPressed(b, _) => {
                    let k = match b {
                        Button::South => Some(KeyCode::Enter),
                        Button::East | Button::Select | Button::Start => Some(KeyCode::Escape),
                        Button::West => Some(KeyCode::Space),
                        Button::LeftTrigger => Some(KeyCode::PageUp),
                        Button::RightTrigger => Some(KeyCode::PageDown),
                        Button::DPadLeft => self.dpad(0, true),
                        Button::DPadRight => self.dpad(1, true),
                        Button::DPadUp => self.dpad(2, true),
                        Button::DPadDown => self.dpad(3, true),
                        _ => None,
                    };
                    keys.extend(k);
                }
                EventType::ButtonReleased(b, _) => {
                    match b {
                        Button::DPadLeft => self.dpad[0] = false,
                        Button::DPadRight => self.dpad[1] = false,
                        Button::DPadUp => self.dpad[2] = false,
                        Button::DPadDown => self.dpad[3] = false,
                        _ => {}
                    };
                }
                EventType::Disconnected => {
                    self.dpad = [false; 4];
                    self.stick = [false; 4];
                }
                _ => {}
            }
        }
        // the left stick, from the pad that was used last (or any connected one)
        let id = active.or_else(|| self.g.gamepads().next().map(|(id, _)| id));
        if let Some(id) = id {
            let pad = self.g.gamepad(id);
            let x = pad.value(Axis::LeftStickX);
            let y = pad.value(Axis::LeftStickY);
            // (left, right, up, down); gilrs' y points up
            let vals = [-x, x, y, -y];
            for (k, v) in vals.into_iter().enumerate() {
                let was = self.stick[k];
                self.stick[k] = if was { v > 0.35 } else { v > 0.6 };
                if self.stick[k] && !was {
                    keys.push(DIRS[k]);
                }
            }
        }
        let held = std::array::from_fn(|k| self.stick[k] || self.dpad[k]);
        (keys, held)
    }

    fn dpad(&mut self, k: usize, down: bool) -> Option<KeyCode> {
        self.dpad[k] = down;
        Some(DIRS[k])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 100.0, 40.0)
    }

    #[test]
    fn arrows_move_to_the_next_widget_that_way() {
        // a 2 x 2 grid and a wide button under it
        let c = vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0)), (3, r(0.0, 100.0)), (4, r(200.0, 100.0)), (5, Rect::new(0.0, 200.0, 300.0, 50.0))];
        assert_eq!(toward(&c, c[0].1, vec2(1.0, 0.0)), Some(2));
        assert_eq!(toward(&c, c[0].1, vec2(0.0, 1.0)), Some(3));
        assert_eq!(toward(&c, c[1].1, vec2(0.0, 1.0)), Some(4));
        assert_eq!(toward(&c, c[3].1, vec2(0.0, 1.0)), Some(5));
        assert_eq!(toward(&c, c[4].1, vec2(0.0, -1.0)), Some(3));
        assert_eq!(toward(&c, c[0].1, vec2(-1.0, 0.0)), None);
        assert_eq!(toward(&c, c[0].1, vec2(0.0, -1.0)), None);
    }

    #[test]
    fn keys_show_then_move_then_press() {
        let mut n = Nav { cands: vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0))], ..Nav::default() };
        // the first arrow only shows the focus, next to the pointer
        let used = n.step(&[KeyCode::Right], false, vec2(220.0, 10.0), false, false);
        assert_eq!((n.on, n.focus, used), (true, 2, vec![KeyCode::Right]));
        n.cands = vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0))];
        n.step(&[KeyCode::Left], false, Vec2::ZERO, false, false);
        assert_eq!(n.focus, 1);
        n.cands = vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0))];
        let used = n.step(&[KeyCode::Enter], false, Vec2::ZERO, false, false);
        assert_eq!((n.activate, used), (1, vec![KeyCode::Enter]));
        // Tab wraps around, Shift+Tab goes back
        n.cands = vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0))];
        n.step(&[KeyCode::Tab], true, Vec2::ZERO, false, false);
        assert_eq!(n.focus, 2);
        // moving the mouse hands control back
        n.cands = vec![(1, r(0.0, 0.0)), (2, r(200.0, 0.0))];
        n.step(&[], false, Vec2::ZERO, true, false);
        assert!(!n.on);
        // Enter without a shown focus is left to the screen
        n.cands = vec![(1, r(0.0, 0.0))];
        assert!(n.step(&[KeyCode::Enter], false, Vec2::ZERO, false, false).is_empty());
    }
}
