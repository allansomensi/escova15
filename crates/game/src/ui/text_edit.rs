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
    /// A password shown as it is (its eye was pressed).
    pub reveal: bool,
    /// When a typed character was last turned away (the border flashes).
    pub bump: f32,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_change: Change,
}

/// What a field takes: each kind accepts the characters its value can hold, so a character
/// that would only be refused later is not typed at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accept {
    /// A player's name: letters of any language, digits, spaces and `_ - .`.
    Name,
    /// An account's user name: ASCII letters and digits and `. - _` (the server keeps it in
    /// lower case).
    Login,
    /// A password: any character that can be typed, symbols and spaces included.
    Password,
    /// A room code: ASCII letters and digits.
    Code,
    /// A chat message: any text, and the emoji the chat can draw.
    Chat,
    /// A network address: "192.168.0.12" or "192.168.0.12:7515".
    Address,
}

impl Accept {
    pub fn allows(self, ch: char) -> bool {
        if !typable(ch) {
            return false;
        }
        match self {
            Accept::Name => ch.is_alphanumeric() || " _-.".contains(ch),
            Accept::Login => ch.is_ascii_alphanumeric() || "._-".contains(ch),
            Accept::Password => true,
            Accept::Code => ch.is_ascii_alphanumeric(),
            Accept::Address => ch.is_ascii_digit() || ".:".contains(ch),
            Accept::Chat => !is_emoji(ch) || crate::emoji::EMOJI.iter().any(|(e, _)| *e == ch),
        }
    }
}

/// A character that stands for itself: not a control character, not one of the invisible
/// marks that turn text around or hide in it, not a key of the private use area (macOS
/// sends its arrows and function keys as those).
fn typable(ch: char) -> bool {
    !ch.is_control()
        && !matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{e000}'..='\u{f8ff}' | '\u{fe00}'..='\u{fe0f}')
}

/// Pictographs and emoji: the game's fonts draw none of them (the chat draws its own few).
fn is_emoji(ch: char) -> bool {
    matches!(ch, '\u{1f000}'..='\u{1faff}' | '\u{2600}'..='\u{27bf}' | '\u{e0020}'..='\u{e007f}' | '\u{200d}')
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
    pub fn insert(&mut self, value: &mut String, s: &str, max_chars: usize, accept: Accept, typing: bool) -> bool {
        let (a, b) = self.selection();
        let room = max_chars.saturating_sub(len(value) - (b - a));
        // pasted text: the line break copied with it at either end goes; one inside (or a tab)
        // is a space in a field of words
        let s = s.trim_matches(['\r', '\n']);
        let words = matches!(accept, Accept::Name | Accept::Chat);
        let text: String = s.chars().map(|c| if words && c.is_whitespace() { ' ' } else { c }).filter(|&c| accept.allows(c)).take(room).collect();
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

    /// Erases from the caret to `to` (Cmd+Backspace to the start, Cmd+Delete to the end on
    /// macOS), or the selection if there is one.
    pub fn delete_to(&mut self, value: &mut String, to: usize) -> bool {
        let (mut a, mut b) = self.selection();
        if a == b {
            (a, b) = (a.min(to), a.max(to).min(len(value)));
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
        e.insert(&mut v, "x", 16, Accept::Name, true);
        assert_eq!((v.as_str(), e.caret), ("Bellox15", 6));
        // shift+home selects back to the start; typing replaces the selection
        e.move_to(0, true);
        assert_eq!(e.selected(&v), "Bellox");
        e.insert(&mut v, "Primo", 16, Accept::Name, true);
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
        e.insert(&mut v, "!@ñ", 6, Accept::Name, false);
        assert_eq!(v, "Joséñ");
        e.insert(&mut v, "abc", 6, Accept::Name, false);
        assert_eq!(v, "Joséña");
        e.move_to(3, false);
        e.delete(&mut v, true, false);
        assert_eq!(v, "Josña");
        e.move_to(2, false);
        e.move_to(4, true);
        assert_eq!(e.selected(&v), "sñ");
    }

    #[test]
    fn each_field_takes_its_own_characters() {
        // a password takes any symbol (the @ of an e-mail, spaces too)
        let (mut e, mut v) = field("");
        e.insert(&mut v, "Senha@123 #!", 64, Accept::Password, true);
        assert_eq!(v, "Senha@123 #!");
        // a user name: ASCII letters, digits and . - _ only
        let (mut e, mut v) = field("");
        e.insert(&mut v, "joão.silva @x_1-2", 64, Accept::Login, false);
        assert_eq!(v, "joo.silvax_1-2");
        // a room code: letters and digits
        let (mut e, mut v) = field("");
        e.insert(&mut v, "ab-c 12", 8, Accept::Code, false);
        assert_eq!(v, "abc12");
        // chat: punctuation, and the chat's own emoji but not others
        let (mut e, mut v) = field("");
        e.insert(&mut v, "Boa! \u{1f600}\u{1f97a}?", 64, Accept::Chat, false);
        assert_eq!(v, "Boa! \u{1f600}?");
        // nothing invisible or out of a keyboard's private keys (macOS arrows) gets in
        let (mut e, mut v) = field("");
        assert!(!e.insert(&mut v, "\u{f702}\u{200b}\u{7}", 64, Accept::Password, true));
    }

    #[test]
    fn pasted_text_loses_its_line_breaks() {
        let (mut e, mut v) = field("");
        e.insert(&mut v, "minha senha\r\n", 64, Accept::Password, false);
        assert_eq!(v, "minha senha");
        let (mut e, mut v) = field("");
        e.insert(&mut v, "Rey\nde\tCopas\n", 64, Accept::Name, false);
        assert_eq!(v, "Rey de Copas");
    }

    #[test]
    fn erasing_to_either_end() {
        let (mut e, mut v) = field("Sette bello");
        e.move_to(5, false);
        e.delete_to(&mut v, 0);
        assert_eq!((v.as_str(), e.caret), (" bello", 0));
        e.delete_to(&mut v, 6);
        assert_eq!(v, "");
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
            e.insert(&mut v, ch, 16, Accept::Name, true);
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
        e.insert(&mut code, "x", 5, Accept::Code, true);
        code = code.to_uppercase();
        e.sync(&code);
        assert_eq!((code.as_str(), e.caret), ("AXBC", 2));
    }
}
