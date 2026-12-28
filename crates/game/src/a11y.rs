//! What a screen reader (Android's TalkBack) knows of the game.
//!
//! The game draws its own interface, so the system sees one blank picture. While a reader is
//! on, every widget that reaches [`crate::ui::Ui::interact`] and every text that is drawn is
//! noted here; at the end of the frame they become a list of [`Node`]s, each widget named by
//! the texts drawn inside it (or by [`name`], where there are none), and the app hands them
//! to the system (`GameSurface.java`). What the reader's user does comes back through
//! [`request`]: a double tap presses a widget as Enter would, a swipe moves a slider or a
//! list. Events that are only seen (a card played, a notice) are spoken with [`say`].
//!
//! Off, all of it costs a flag check. `ESCOVA_A11Y=1` turns it on without a reader and prints
//! the nodes and what is spoken.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use macroquad::prelude::Rect;

static ON: AtomicBool = AtomicBool::new(false);
/// What the reader asked for, from the system's thread.
static ASKED: Mutex<Vec<(i32, Ask)>> = Mutex::new(Vec::new());

/// Seconds between two lists sent to the system.
const EVERY: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub enum Ask {
    /// Double tap.
    Press,
    /// Swipe on a slider, or scroll a list.
    More,
    Less,
}

/// A screen reader is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The system: a screen reader was turned on or off.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The system: the reader's user acted on the node `id`.
pub fn request(id: i32, what: Ask) {
    if let Ok(mut q) = ASKED.lock() {
        q.push((id, what));
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Role {
    /// Text that does nothing.
    Text,
    #[default]
    Button,
    /// On or off.
    Switch(bool),
    /// One of several: chosen or not.
    Choice(bool),
    /// 0 to 1.
    Slider(f32),
    /// A field and what is typed in it (`None`: a password).
    Field(Option<String>),
    /// A list longer than its view: whether there is more before and after.
    List(bool, bool),
}

/// One thing the reader can stop at. `r` is in screen points.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: i32,
    /// The list it is in (0: none).
    pub parent: i32,
    pub role: Role,
    pub enabled: bool,
    pub r: Rect,
    pub label: String,
}

#[derive(Clone, Debug)]
struct Widget {
    id: u64,
    r: Rect,
    layer: u32,
    enabled: bool,
    role: Role,
    name: Option<String>,
}

#[derive(Clone, Debug)]
struct Text {
    r: Rect,
    layer: u32,
    s: String,
}

/// Widgets and texts in the order they were drawn, which is the order they are read in.
#[derive(Clone, Debug)]
enum Item {
    Widget(Widget),
    Text(Text),
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    layer: u32,
    /// Drawing is limited to this (screen points: left, top, right, bottom).
    clip: Option<(f32, f32, f32, f32)>,
    title: Option<String>,
    last_title: Option<String>,
    said: Vec<String>,
    /// Node numbers, which stay the same while the thing does.
    ids: HashMap<u64, i32>,
    keys: HashMap<i32, u64>,
    /// This frame's requests, by the widget's own id.
    asked: Vec<(u64, Ask)>,
    since: f32,
    last: Vec<Node>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    on().then(|| STATE.with_borrow_mut(f))
}

// ───────────────────────── what the interface tells ─────────────────────────

/// Drawing goes on in this input layer (dialogs stack them; only the top one is read).
pub fn layer(n: u32) {
    with(|s| s.layer = n);
}

pub fn clip(c: Option<(f32, f32, f32, f32)>) {
    with(|s| s.clip = c);
}

/// A widget at `r` (screen points).
pub fn widget(id: u64, r: Rect, enabled: bool) {
    with(|s| {
        let Some(r) = visible(s.clip, r) else { return };
        s.items.push(Item::Widget(Widget { id, r, layer: s.layer, enabled, role: Role::Button, name: None }));
    });
}

/// Names the widget drawn last, where the texts inside it do not.
pub fn name(label: &str) {
    last_widget(|w| w.name = Some(label.to_string()));
}

/// Says what kind of widget the one drawn last is.
pub fn role(role: Role) {
    last_widget(|w| w.role = role);
}

fn last_widget(f: impl FnOnce(&mut Widget)) {
    with(|s| {
        if let Some(Item::Widget(w)) = s.items.iter_mut().rev().find(|i| matches!(i, Item::Widget(_))) {
            f(w);
        }
    });
}

/// A text drawn at `r` (screen points).
pub fn text(t: &str, r: Rect) {
    with(|s| {
        if t.chars().any(char::is_alphanumeric) || t.chars().any(|c| c as u32 > 0x2600) {
            if let Some(r) = visible(s.clip, r) {
                s.items.push(Item::Text(Text { r, layer: s.layer, s: t.to_string() }));
            }
        }
    });
}

/// Puts the text drawn last (a bare number, say) in the words `label` makes of it.
pub fn reword(label: impl FnOnce(&str) -> String) {
    with(|s| {
        if let Some(Item::Text(t)) = s.items.last_mut() {
            t.s = label(&t.s);
        }
    });
}

/// The part of `r` that shows, when at least a third of it does.
fn visible(clip: Option<(f32, f32, f32, f32)>, r: Rect) -> Option<Rect> {
    let Some((x0, y0, x1, y1)) = clip else { return Some(r) };
    let (a, b, c, d) = (r.x.max(x0), r.y.max(y0), (r.x + r.w).min(x1), (r.y + r.h).min(y1));
    (c > a && d > b && (c - a) * (d - b) >= r.w * r.h / 3.0).then(|| Rect::new(a, b, c - a, d - b))
}

/// A list in the view `r`, with more before and after what shows. Returns its id.
pub fn list(id: u64, r: Rect, before: bool, after: bool) {
    if before || after {
        widget(id, r, true);
        role(Role::List(before, after));
    }
}

/// The title of the dialog being drawn: spoken when it opens.
pub fn title(t: &str) {
    with(|s| s.title = Some(t.to_string()));
}

/// Speaks `t` as soon as the reader can.
pub fn say(t: impl Into<String>) {
    with(|s| {
        let t = t.into();
        if !t.is_empty() && s.said.last() != Some(&t) {
            s.said.push(t);
        }
    });
}

/// Presses the first thing named with `part`, as the reader would (see `ESCOVA_A11Y_PRESS`).
pub fn press_named(part: &str) {
    let id = with(|s| s.last.iter().find(|n| n.role != Role::Text && n.label.contains(part)).map(|n| n.id)).flatten();
    match id {
        Some(id) => request(id, Ask::Press),
        None => eprintln!("a11y: nothing is called {part}"),
    }
}

/// The widget the reader pressed this frame.
pub fn pressed() -> Option<u64> {
    with(|s| s.asked.iter().find(|a| a.1 == Ask::Press).map(|a| a.0)).flatten()
}

/// How far the reader moved the slider or the list `id` this frame: 1, -1 or 0.
pub fn moved(id: u64) -> f32 {
    with(|s| {
        s.asked.iter().filter(|a| a.0 == id).map(|a| match a.1 {
            Ask::More => 1.0,
            Ask::Less => -1.0,
            Ask::Press => 0.0,
        })
        .sum()
    })
    .unwrap_or(0.0)
}

// ───────────────────────── frames ─────────────────────────

/// Starts a frame.
pub fn begin() {
    let asked = ASKED.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    with(|s| {
        s.items.clear();
        s.layer = 0;
        s.clip = None;
        s.title = None;
        s.asked = asked.iter().filter_map(|(id, a)| Some((*s.keys.get(id)?, *a))).collect();
    });
}

/// Ends a frame of `dt` seconds: what the reader finds on the screen, when it changed, and
/// what it should say now. Only layers from `top` up take input, so only those are read.
pub fn end(dt: f32, top: u32) -> (Option<Vec<Node>>, Vec<String>) {
    with(|s| {
        if s.title != s.last_title {
            if let Some(t) = &s.title {
                s.said.insert(0, t.clone());
            }
            s.last_title = s.title.clone();
        }
        let said = std::mem::take(&mut s.said);
        s.since += dt;
        if s.since < EVERY {
            return (None, said);
        }
        s.since = 0.0;
        let items = std::mem::take(&mut s.items);
        let nodes = assemble(&items, top, |key| {
            let n = s.ids.len() as i32 + 1;
            let id = *s.ids.entry(key).or_insert(n);
            s.keys.insert(id, key);
            id
        });
        // (between two screens nothing takes input: what was there stands until the next)
        if nodes.is_empty() || (nodes.len() == s.last.len() && nodes.iter().zip(&s.last).all(|(a, b)| a.same(b))) {
            return (None, said);
        }
        s.last = nodes.clone();
        (Some(nodes), said)
    })
    .unwrap_or_default()
}

impl Node {
    /// The same to who hears it: a widget that breathes by a point has not moved.
    fn same(&self, o: &Node) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 3.0;
        self.id == o.id && self.parent == o.parent && self.role == o.role && self.enabled == o.enabled && self.label == o.label
            && near(self.r.x, o.r.x) && near(self.r.y, o.r.y) && near(self.r.w, o.r.w) && near(self.r.h, o.r.h)
    }
}

fn holds(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h
}

/// Turns what was drawn into nodes: each text goes to the smallest widget around it, the
/// others stand on their own (the lines of a paragraph together).
fn assemble(items: &[Item], top: u32, mut number: impl FnMut(u64) -> i32) -> Vec<Node> {
    struct Out {
        key: u64,
        parent: Option<u64>,
        role: Role,
        enabled: bool,
        r: Rect,
        label: String,
        /// The last line of a paragraph being put together.
        line: Option<Rect>,
    }
    let widgets: Vec<&Widget> = items.iter().filter_map(|i| if let Item::Widget(w) = i { Some(w) } else { None }).filter(|w| w.layer >= top).collect();
    let around = |x: f32, y: f32, list: bool| {
        widgets.iter().filter(|w| matches!(w.role, Role::List(..)) == list && holds(w.r, x, y)).min_by(|a, b| (a.r.w * a.r.h).total_cmp(&(b.r.w * b.r.h))).map(|w| w.id)
    };
    let mut out: Vec<Out> = vec![];
    let mut place: HashMap<u64, usize> = HashMap::new();
    for i in items {
        match i {
            Item::Widget(w) if w.layer >= top => {
                if place.contains_key(&w.id) {
                    continue;
                }
                place.insert(w.id, out.len());
                let parent = if matches!(w.role, Role::List(..)) { None } else { around(w.r.x + w.r.w * 0.5, w.r.y + w.r.h * 0.5, true) };
                out.push(Out { key: w.id, parent, role: w.role.clone(), enabled: w.enabled, r: w.r, label: w.name.clone().unwrap_or_default(), line: None });
            }
            Item::Text(t) if t.layer >= top => {
                let (x, y) = (t.r.x + t.r.w * 0.5, t.r.y + t.r.h * 0.5);
                // (a count in a badge sits on the edge of what it counts)
                let badge = || (t.s.chars().count() <= 3).then(|| [(-14.0, 14.0), (14.0, 14.0)].iter().find_map(|d| around(x + d.0, y + d.1, false))).flatten();
                if let Some(id) = around(x, y, false).or_else(badge) {
                    // named already: the texts inside only repeat it
                    let named = widgets.iter().any(|w| w.id == id && w.name.is_some());
                    if !named && let Some(o) = place.get(&id).map(|&k| &mut out[k]) {
                        join(&mut o.label, &t.s, ", ");
                    }
                    continue;
                }
                if let Some(o) = out.last_mut()
                    && let Some(l) = o.line
                {
                    let step = t.r.y - l.y;
                    let lined = (t.r.x - l.x).abs() < 3.0 || (x - l.x - l.w * 0.5).abs() < 3.0;
                    if lined && (t.r.h - l.h).abs() < 1.0 && step > l.h * 0.5 && step < l.h * 2.0 {
                        join(&mut o.label, &t.s, " ");
                        o.r = o.r.combine_with(t.r);
                        o.line = Some(t.r);
                        continue;
                    }
                }
                // (by its place: a number that ticks stays the same thing)
                let key = crate::ui::hid(&("a11y-text", t.layer, t.r.y.round() as i32, x.round() as i32));
                if out.iter().any(|o| o.key == key) {
                    continue;
                }
                out.push(Out { key, parent: around(x, y, true), role: Role::Text, enabled: true, r: t.r, label: t.s.clone(), line: Some(t.r) });
            }
            _ => {}
        }
    }
    out.retain(|o| !o.label.is_empty() || matches!(o.role, Role::List(..)));
    let known: std::collections::HashSet<u64> = out.iter().map(|o| o.key).collect();
    out.into_iter()
        .map(|o| Node { id: number(o.key), parent: o.parent.filter(|p| known.contains(p)).map_or(0, &mut number), role: o.role, enabled: o.enabled, r: o.r, label: o.label })
        .collect()
}

fn join(to: &mut String, s: &str, sep: &str) {
    if !to.is_empty() {
        to.push_str(if to.ends_with([',', '.', ':', '!', '?']) { " " } else { sep });
    }
    to.push_str(s.trim());
}

/// The nodes as the app reads them: one a line, its fields separated by tabs (id, parent,
/// kind, state, left, top, width, height in pixels, label, value). `scale`: pixels a point.
pub fn encode(nodes: &[Node], scale: f32) -> String {
    use std::fmt::Write as _;
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut out = String::new();
    for n in nodes {
        let (kind, state, value) = match &n.role {
            Role::Text => ('t', 0, String::new()),
            Role::Button => ('b', 0, String::new()),
            Role::Switch(v) => ('s', *v as i32, String::new()),
            Role::Choice(v) => ('c', *v as i32, String::new()),
            Role::Slider(v) => ('v', 0, format!("{}", (v * 100.0).round() as i32)),
            Role::Field(Some(t)) => ('e', 0, clean(t)),
            Role::Field(None) => ('e', 1, String::new()),
            Role::List(before, after) => ('l', *before as i32 + 2 * *after as i32, String::new()),
        };
        let px = |v: f32| (v * scale).round() as i32;
        let _ = writeln!(out, "{}\t{}\t{kind}\t{}\t{}\t{}\t{}\t{}\t{}\t{value}", n.id, n.parent, state + if n.enabled { 0 } else { 8 }, px(n.r.x), px(n.r.y), px(n.r.w), px(n.r.h), clean(&n.label));
    }
    out
}

/// The spoken name of a card: "Seven of Coins", and what a court card is worth.
pub fn card(c: escova_core::card::Card) -> String {
    use crate::i18n::{tr_dyn, trf};
    use escova_core::card::Suit;
    let suit = match c.suit {
        Suit::Coins => "a11y_coins",
        Suit::Cups => "a11y_cups",
        Suit::Swords => "a11y_swords",
        Suit::Clubs => "a11y_clubs",
    };
    let rank = match c.rank {
        1 | 8..=10 => tr_dyn(&format!("a11y_rank_{}", c.rank)).to_string(),
        n => n.to_string(),
    };
    let name = trf("a11y_card", &[&rank, &tr_dyn(suit)]);
    if c.rank >= 8 { trf("a11y_worth", &[&name, &c.rank]) } else { name }
}

/// Several cards: "Seven of Coins, King of Cups".
pub fn cards(list: &[escova_core::card::Card]) -> String {
    list.iter().map(|&c| card(c)).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: u64, r: (f32, f32, f32, f32), layer: u32) -> Widget {
        Widget { id, r: Rect::new(r.0, r.1, r.2, r.3), layer, enabled: true, role: Role::Button, name: None }
    }

    fn t(s: &str, x: f32, y: f32, layer: u32) -> Item {
        Item::Text(Text { r: Rect::new(x, y, 80.0, 16.0), layer, s: s.into() })
    }

    fn nodes(items: &[Item], top: u32) -> Vec<Node> {
        let mut ids = HashMap::new();
        assemble(items, top, |k| {
            let n = ids.len() as i32 + 1;
            *ids.entry(k).or_insert(n)
        })
    }

    #[test]
    fn texts_name_the_widget_around_them() {
        // a tile with a button in it: each text goes to the closest one
        let l = nodes(&[Item::Widget(w(1, (0.0, 0.0, 300.0, 100.0), 0)), Item::Widget(w(2, (200.0, 20.0, 90.0, 40.0), 0)), t("Win 3 matches", 10.0, 10.0, 0), t("1/3", 10.0, 40.0, 0), t("Claim", 205.0, 32.0, 0)], 0);
        assert_eq!(l.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(), ["Win 3 matches, 1/3", "Claim"]);
        assert!(l.iter().all(|n| n.role == Role::Button));
    }

    #[test]
    fn the_lines_of_a_paragraph_are_one_text() {
        let l = nodes(&[t("The first line", 10.0, 0.0, 0), t("and the second.", 10.0, 22.0, 0), t("Elsewhere", 400.0, 22.0, 0)], 0);
        assert_eq!(l.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(), ["The first line and the second.", "Elsewhere"]);
        assert_eq!(l[0].r.h, 38.0);
    }

    #[test]
    fn only_the_dialog_on_top_is_read() {
        let l = nodes(&[Item::Widget(w(1, (0.0, 0.0, 300.0, 100.0), 0)), t("Under", 10.0, 10.0, 0), Item::Widget(w(2, (0.0, 0.0, 300.0, 100.0), 1)), t("Over", 10.0, 10.0, 1)], 1);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].label, "Over");
    }

    #[test]
    fn names_given_win_and_what_has_none_is_left_out() {
        let mut close = w(1, (0.0, 0.0, 40.0, 40.0), 0);
        close.name = Some("Close".into());
        let mut list = w(3, (0.0, 100.0, 300.0, 200.0), 0);
        list.role = Role::List(false, true);
        let l = nodes(&[Item::Widget(close), t("x", 0.0, 10.0, 0), Item::Widget(w(2, (100.0, 0.0, 40.0, 40.0), 0)), Item::Widget(list), t("A row", 10.0, 110.0, 0)], 0);
        assert_eq!(l.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(), ["Close", "", "A row"]);
        assert_eq!(l[2].parent, l[1].id, "a row belongs to its list");
        let text = encode(&l, 2.0);
        assert_eq!(text.lines().next().unwrap(), "1\t0\tb\t0\t0\t0\t80\t80\tClose\t");
        assert_eq!(text.lines().count(), 3);
    }

    #[test]
    fn what_scrolled_out_of_view_does_not_count() {
        let view = Some((0.0, 0.0, 100.0, 100.0));
        assert!(visible(view, Rect::new(0.0, 95.0, 50.0, 20.0)).is_none());
        assert_eq!(visible(view, Rect::new(0.0, 90.0, 50.0, 20.0)).unwrap().h, 10.0);
        assert!(visible(None, Rect::new(-5.0, 0.0, 1.0, 1.0)).is_some());
    }

    #[test]
    fn cards_are_named_in_words() {
        use escova_core::card::{Card, Suit};
        // (whatever language the other tests left on)
        let seven = card(Card { rank: 7, suit: Suit::Coins });
        assert!(seven.contains('7') && seven.contains(crate::i18n::tr("a11y_coins")), "{seven}");
        let king = card(Card { rank: 10, suit: Suit::Swords });
        assert!(king.contains("10") && king.contains(crate::i18n::tr("a11y_rank_10")), "{king}");
        assert_eq!(cards(&[Card { rank: 7, suit: Suit::Coins }, Card { rank: 10, suit: Suit::Swords }]), format!("{seven}, {king}"));
    }
}
