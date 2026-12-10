//! Editing state of a single-line text field: caret, selection, word moves, clipboard text
//! and undo. Positions are char indices into the value. Drawing and input live in
//! `widgets::text_field`; this part has no I/O so it can be tested.

/// What a change was, to merge consecutive typing into one undo step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Change {
    #[default]
    None,
    Typing,
    Other,
}

#[derive(Clone, Debug)]
struct Snapshot {
    text: String,
    caret: usize,
    anchor: usize,
}

/// Caret, selection and history of one field.
#[derive(Clone, Debug, Default)]
pub struct Edit {
    /// Caret position (char index).
    pub caret: usize,
    /// The other end of the selection; equal to `caret` when nothing is selected.
    pub anchor: usize,
    /// Horizontal scroll of long text, in design units.
    pub scroll: f32,
    /// The value as this state last saw it (a different value was changed from outside).
    pub known: String,
    /// The field had focus last frame.
    pub was_focused: bool,
    /// A mouse drag that started in the field is selecting.
    pub dragging: bool,
    /// Time of the last click and how many clicks in a row (double, triple click).
    pub last_click: f32,
    pub clicks: u32,
    /// Frame the field was last drawn in (a field that went away starts afresh).
    pub seen: u64,
    /// Characters typed since the last editing key that the field turned away (full, or not
    /// allowed): Android's keyboard, correcting a word it composes, erases those too, and
    /// erasing one of them must not take a character that is really there.
    pub refused: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_change: Change,
}

/// Chars a field accepts: letters, digits and a few separators.
pub fn allowed(ch: char) -> bool {
    ch.is_alphanumeric() || " _-.".contains(ch)
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Byte offset of char index `i`.
fn byte(s: &str, i: usize) -> usize {
    s.char_indices().nth(i).map(|(b, _)| b).unwrap_or(s.len())
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

impl Edit {
    /// Selection as an ordered range (empty when nothing is selected).
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn selected<'a>(&self, value: &'a str) -> &'a str {
        let (a, b) = self.selection();
        &value[byte(value, a)..byte(value, b)]
    }

    /// Keeps the caret inside the value; a value changed from outside puts the caret at its end
    /// (a change of letter case only, such as a field shown in capitals, keeps it).
    pub fn sync(&mut self, value: &str) {
        if value != self.known && value.to_lowercase() != self.known.to_lowercase() {
            self.caret = len(value);
            self.anchor = self.caret;
            self.known = value.to_string();
            self.last_change = Change::None;
        }
        self.known = value.to_string();
        let n = len(value);
        self.caret = self.caret.min(n);
        self.anchor = self.anchor.min(n);
    }

    /// Moves the caret to `i`; with `extend`, the selection grows from its anchor.
    pub fn move_to(&mut self, i: usize, extend: bool) {
        self.caret = i;
        if !extend {
            self.anchor = i;
        }
        self.last_change = Change::None;
    }

    pub fn select_all(&mut self, value: &str) {
        self.anchor = 0;
        self.caret = len(value);
        self.last_change = Change::None;
    }

    /// Start of the word before `i` (Ctrl+Left, Ctrl+Backspace).
    pub fn word_left(value: &str, i: usize) -> usize {
        let chars: Vec<char> = value.chars().collect();
        let mut j = i.min(chars.len());
        while j > 0 && !is_word(chars[j - 1]) {
            j -= 1;
        }
        while j > 0 && is_word(chars[j - 1]) {
            j -= 1;
        }
        j
    }

    /// End of the word after `i` (Ctrl+Right, Ctrl+Delete).
    pub fn word_right(value: &str, i: usize) -> usize {
        let chars: Vec<char> = value.chars().collect();
        let mut j = i.min(chars.len());
        while j < chars.len() && !is_word(chars[j]) {
            j += 1;
        }
        while j < chars.len() && is_word(chars[j]) {
            j += 1;
        }
        j
    }

    /// The word around `i` (double click): (start, end).
    pub fn word_at(value: &str, i: usize) -> (usize, usize) {
        let chars: Vec<char> = value.chars().collect();
        if chars.is_empty() {
            return (0, 0);
        }
        let i = i.min(chars.len() - 1);
        let kind = is_word(chars[i]);
        let mut a = i;
        while a > 0 && is_word(chars[a - 1]) == kind {
            a -= 1;
        }
        let mut b = i + 1;
        while b < chars.len() && is_word(chars[b]) == kind {
            b += 1;
        }
        (a, b)
    }

    fn remember(&mut self, value: &str, change: Change) {
        // typing merges into one step until something else happens
        if change == Change::Typing && self.last_change == Change::Typing {
            return;
        }
        self.undo.push(Snapshot { text: value.to_string(), caret: self.caret, anchor: self.anchor });
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_change = change;
    }

    fn replace(&mut self, value: &mut String, a: usize, b: usize, with: &str) {
        let (ba, bb) = (byte(value, a), byte(value, b));
        value.replace_range(ba..bb, with);
        self.caret = a + len(with);
        self.anchor = self.caret;
        self.known = value.clone();
    }

    /// Types or pastes `s` over the selection. Characters the field doesn't accept are dropped
    /// and the text is cut to `max_chars`. Returns whether the value changed.
    pub fn insert(&mut self, value: &mut String, s: &str, max_chars: usize, typing: bool) -> bool {
        let (a, b) = self.selection();
        let room = max_chars.saturating_sub(len(value) - (b - a));
        let text: String = s.chars().filter(|&c| allowed(c)).take(room).collect();
        if text.is_empty() {
            return false;
        }
        self.remember(value, if typing { Change::Typing } else { Change::Other });
        self.replace(value, a, b, &text);
        true
    }

    /// Backspace (`forward` false) or Delete (`forward` true); with `word`, a whole word.
    pub fn delete(&mut self, value: &mut String, forward: bool, word: bool) -> bool {
        let (mut a, mut b) = self.selection();
        if a == b {
            if forward {
                b = if word { Self::word_right(value, b) } else { (b + 1).min(len(value)) };
            } else {
                a = if word { Self::word_left(value, a) } else { a.saturating_sub(1) };
            }
        }
        if a == b {
            return false;
        }
        self.remember(value, Change::Other);
        self.replace(value, a, b, "");
        true
    }

    /// Ctrl+Z.
    pub fn undo(&mut self, value: &mut String) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        self.redo.push(Snapshot { text: value.clone(), caret: self.caret, anchor: self.anchor });
        self.restore(value, s);
        true
    }

    /// Ctrl+Y or Ctrl+Shift+Z.
    pub fn redo(&mut self, value: &mut String) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        self.undo.push(Snapshot { text: value.clone(), caret: self.caret, anchor: self.anchor });
        self.restore(value, s);
        true
    }

    fn restore(&mut self, value: &mut String, s: Snapshot) {
        *value = s.text;
        self.caret = s.caret;
        self.anchor = s.anchor;
        self.known = value.clone();
        self.last_change = Change::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(s: &str) -> (Edit, String) {
        let mut e = Edit::default();
        let v = s.to_string();
        e.sync(&v);
        (e, v)
    }

    #[test]
    fn typing_moving_and_selecting() {
        let (mut e, mut v) = field("Bello15");
        assert_eq!(e.caret, 7);
        e.move_to(5, false);
        e.insert(&mut v, "x", 16, true);
        assert_eq!((v.as_str(), e.caret), ("Bellox15", 6));
        // shift+home selects back to the start; typing replaces the selection
        e.move_to(0, true);
        assert_eq!(e.selected(&v), "Bellox");
        e.insert(&mut v, "Primo", 16, true);
        assert_eq!((v.as_str(), e.caret, e.has_selection()), ("Primo15", 5, false));
    }

    #[test]
    fn deleting_chars_words_and_selections() {
        let (mut e, mut v) = field("Rey de Copas");
        e.delete(&mut v, false, true);
        assert_eq!(v, "Rey de ");
        e.delete(&mut v, false, true);
        assert_eq!(v, "Rey ");
        e.move_to(0, false);
        e.delete(&mut v, true, false);
        assert_eq!((v.as_str(), e.caret), ("ey ", 0));
        e.select_all(&v);
        e.delete(&mut v, false, false);
        assert_eq!(v, "");
        assert!(!e.delete(&mut v, false, false));
    }

    #[test]
    fn limits_filter_and_accents() {
        let (mut e, mut v) = field("José");
        e.insert(&mut v, "!@ñ", 6, false);
        assert_eq!(v, "Joséñ");
        e.insert(&mut v, "abc", 6, false);
        assert_eq!(v, "Joséña");
        e.move_to(3, false);
        e.delete(&mut v, true, false);
        assert_eq!(v, "Josña");
        e.move_to(2, false);
        e.move_to(4, true);
        assert_eq!(e.selected(&v), "sñ");
    }

    #[test]
    fn words_and_undo() {
        let v = "Sette bello_7 x";
        assert_eq!(Edit::word_right(v, 0), 5);
        assert_eq!(Edit::word_right(v, 5), 13);
        assert_eq!(Edit::word_left(v, 15), 14);
        assert_eq!(Edit::word_left(v, 13), 6);
        assert_eq!(Edit::word_at(v, 8), (6, 13));
        let (mut e, mut v) = field("Ace");
        for ch in ["1", "2", "3"] {
            e.insert(&mut v, ch, 16, true);
        }
        e.delete(&mut v, false, false);
        assert_eq!(v, "Ace12");
        e.undo(&mut v);
        assert_eq!(v, "Ace123");
        // the three typed characters are one step
        e.undo(&mut v);
        assert_eq!(v, "Ace");
        e.redo(&mut v);
        assert_eq!((v.as_str(), e.caret), ("Ace123", 6));
    }

    #[test]
    fn outside_changes_move_the_caret_to_the_end() {
        let (mut e, _) = field("Lucky10");
        e.move_to(2, false);
        e.sync("Dealer42");
        assert_eq!((e.caret, e.anchor), (8, 8));
        // a caller shows the value in capitals: the caret stays
        let mut code = String::from("abc");
        e.sync(&code);
        e.move_to(1, false);
        e.insert(&mut code, "x", 5, true);
        code = code.to_uppercase();
        e.sync(&code);
        assert_eq!((code.as_str(), e.caret), ("AXBC", 2));
    }
}
