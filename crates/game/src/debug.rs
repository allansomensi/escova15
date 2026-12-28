//! Automation hooks for screenshots and QA, driven by environment variables (all optional):
//!
//! * `ESCOVA_SHOT=path.png` — save a screenshot and quit after `ESCOVA_SHOT_FRAMES` frames
//!   (default 150) in the target screen. With `ESCOVA_SHOT_EVERY=n`, also one every `n`
//!   frames before that, as `path_<frame>.png`. Time then advances 1/20 s every frame, however
//!   long the frame takes, so a frame number shows the same moment at any window size.
//! * `ESCOVA_GO=home|onboard|tutorial|journey:N|visitor:N|secret:ghost|practice|team[:9|:10]|trio|resume|online` — screen to open
//!   after loading (`online`: a made-up ranked match, with `ESCOVA_OVERLAY=chat|rematch`; any
//!   match with `ESCOVA_OVERLAY=result` ends at once, won, on its results).
//! * `ESCOVA_PAGE=journey|collection|ranking` — home page.
//! * `ESCOVA_OVERLAY=settings|profile|records|achievements|stage|visitor|ghost|stranger|lady|practice|online|search|room|venue|item|rules|rewards|leagues|quit|cloud|backups|sign_out|nudge|players|friends|recent|event|guide|feedback|delete`
//!   — dialog to open (`ESCOVA_ITEM=avatar:11` picks the piece shown by `item`).
//! * `ESCOVA_STEP=n` — the step `ESCOVA_GO=onboard` and `ESCOVA_OVERLAY=guide` start at.
//! * `ESCOVA_KEYS=40:Down,60:Enter` — keys pressed at those frames (Left, Right, Up, Down,
//!   Enter, Space, Tab, Escape, 1, 2, 3).
//! * `ESCOVA_TYPE=40:vera;70:a password` — text typed at those frames into the focused field.
//! * `ESCOVA_TEXT=0|1|2`, `ESCOVA_CONTRAST=1` — text size and high contrast.
//! * `ESCOVA_DECK=n`, `ESCOVA_TABLE=n` — play with that deck, on that table.
//! * `ESCOVA_SPANISH=1` — the decks number their courts 10, 11 and 12.
//! * `ESCOVA_UPDATE=0.2.0` — pretend a newer version was released.
//! * `ESCOVA_DEMO=1` — a progressed profile (levels, coins, items, stars) for screenshots.
//!   `ESCOVA_CLEARED=n` sets how many Journey stages it has won, `ESCOVA_SEEN=n` the stage
//!   the Journey's map last showed (the portrait walks from there), `ESCOVA_SECRETS=3,4,5`
//!   which of the map's secrets are found.
//! * `ESCOVA_CLOCK=2026-07-07T00:10` — the local date and time the game reads (the secret
//!   masters keep to it).
//!   Use it with `ESCOVA_DATA_DIR` pointing to a scratch folder.
//! * `ESCOVA_WINDOW=1920x1080` — window size at start (Store screenshots).
//! * `ESCOVA_AUTOPLAY=1` — the computer plays the player's cards (local and online matches).
//! * `ESCOVA_TARGET=n` — the points `practice` plays to (`1`: the match ends with the round).
//! * `ESCOVA_SOPRO=1` — the computer rivals lay their capturing cards without capturing.
//! * `ESCOVA_SEED=n` — the deal, the opponents and the dealer of local matches (the same
//!   match every run).
//! * `ESCOVA_PERF=1` — print frame times (average, worst, frames over 20 ms) every 120 frames.
//!   A frame whose own work took over 8 ms is printed too, part by part ("hitch").
//! * `ESCOVA_A11Y=1` — print what a screen reader would find and say (see [`crate::a11y`]);
//!   `ESCOVA_A11Y_PRESS=60:Label` presses the first thing whose name has `Label` at that frame.
//! * `ESCOVA_FIT_LOG=1` — print texts that had to shrink a lot to fit their box.
//!
//! The official builds (see [`crate::seal`]) keep only the hooks that change how the game is
//! shown ([`SHOWN`]): the others would hand out progress (a made-up profile, a match won at
//! once, the computer playing for the player), and are for builds made from the sources.

use escova_core::ai::Level;
use escova_core::engine::MatchConfig;

use crate::app::Ctx;
use crate::data::{Item, Kind};
use crate::progress::Reward;
use crate::scenes::home::Page;
use crate::overlays::*;
use crate::scenes::{Go, Scene};

pub struct Debug {
    shot: Option<String>,
    frames: u32,
    every: Option<u32>,
    go: Option<Go>,
    page: Option<Page>,
    overlay: Option<String>,
    counting: bool,
    count: u32,
    perf: Option<Perf>,
    /// Keys to press at given frames of the target screen (`ESCOVA_KEYS`).
    keys: Vec<(u32, macroquad::prelude::KeyCode)>,
    /// Text to type at given frames (`ESCOVA_TYPE`).
    /// Names a screen reader presses, and when.
    press: Vec<(u32, String)>,
    typed: Vec<(u32, String)>,
    pub done: bool,
}

/// Frame time statistics for `ESCOVA_PERF`.
struct Perf {
    last: std::time::Instant,
    frames: u32,
    sum: f32,
    worst: f32,
    slow: u32,
    /// The game's own work in this frame (the drawing it asks for is counted at the end),
    /// part by part, and since when the current one runs.
    laps: Vec<(&'static str, f32)>,
    lap: std::time::Instant,
}

impl Perf {
    fn new() -> Perf {
        let now = std::time::Instant::now();
        Perf { last: now, frames: 0, sum: 0.0, worst: 0.0, slow: 0, laps: Vec::with_capacity(8), lap: now }
    }

    /// The part `name` of the frame is done.
    fn lap(&mut self, name: &'static str) {
        let now = std::time::Instant::now();
        self.laps.push((name, (now - self.lap).as_secs_f32() * 1000.0));
        self.lap = now;
    }

    /// Reports a frame whose own work took more than half of one at 60 a second: on a phone
    /// it takes several times longer, and is seen as a hitch.
    fn hitch(&mut self) {
        let total: f32 = self.laps.iter().map(|l| l.1).sum();
        if total > 8.0 {
            let parts: Vec<String> = self.laps.iter().filter(|l| l.1 > 0.5).map(|(n, ms)| format!("{n} {ms:.1}")).collect();
            eprintln!("hitch {total:.1} ms: {}", parts.join(", "));
        }
        self.laps.clear();
    }

    fn tick(&mut self) {
        let now = std::time::Instant::now();
        let ms = (now - self.last).as_secs_f32() * 1000.0;
        self.last = now;
        self.frames += 1;
        self.sum += ms;
        self.worst = self.worst.max(ms);
        self.slow += u32::from(ms > 20.0);
        if self.frames == 120 {
            let (w, h) = (macroquad::prelude::screen_width(), macroquad::prelude::screen_height());
            eprintln!("perf {w}x{h}: avg {:.1} ms, worst {:.1} ms, {} over 20 ms", self.sum / 120.0, self.worst, self.slow);
            // the pixels each material shaded, per frame, in screens of this size
            let px = crate::gfx::fill::take();
            let screen = (w * h * macroquad::prelude::screen_dpi_scale().powi(2)).max(1.0) as f64 * 120.0;
            let parts: Vec<String> = px.iter().enumerate().filter(|(_, v)| **v / screen > 0.005).map(|(i, v)| format!("{} {:.2}", crate::gfx::fill::NAMES[i], v / screen)).collect();
            eprintln!("fill {:.2} screens/frame: {}", px.iter().sum::<f64>() / screen, parts.join(", "));
            (self.frames, self.sum, self.worst, self.slow) = (0, 0.0, 0.0, 0);
        }
    }
}

/// Whether `ESCOVA_AUTOPLAY` hands the player's turns in local matches to the computer.
pub fn autoplay() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| var("ESCOVA_AUTOPLAY").is_some())
}

/// Whether `ESCOVA_SOPRO` makes the computer rivals of local matches lay their capturing
/// cards without capturing (to see the sopro).
pub fn forgetful() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| var("ESCOVA_SOPRO").is_some())
}

/// Seconds since the last frame (see [`crate::pace`]), or a fixed step while taking
/// screenshots. Called once per frame.
pub fn frame_time() -> f32 {
    static FIXED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    thread_local! {
        static PACE: std::cell::RefCell<crate::pace::Pace> = Default::default();
    }
    if *FIXED.get_or_init(|| var("ESCOVA_SHOT").is_some()) { 0.05 } else { PACE.with(|p| p.borrow_mut().tick()) }
}

/// The seed `ESCOVA_SEED` fixes for local matches, if any.
pub fn seed() -> Option<u64> {
    var("ESCOVA_SEED").and_then(|v| v.trim().parse().ok())
}

/// The step `ESCOVA_STEP` opens the first steps or the menu's guided tour at (0 if unset).
pub fn step() -> usize {
    var("ESCOVA_STEP").and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// Route position `ESCOVA_MAP_AT` puts the Journey map's camera on (e.g. 3.5: the middle of
/// the fourth venue), if any.
pub fn map_at() -> Option<f32> {
    var("ESCOVA_MAP_AT").and_then(|v| v.trim().parse().ok())
}

/// The window size `ESCOVA_WINDOW` asks for, if any.
pub fn window_size() -> Option<(i32, i32)> {
    let v = var("ESCOVA_WINDOW")?;
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?)).filter(|&(w, h)| w >= 320 && h >= 240)
}

/// A ranked match against a made-up rival, fed to the online inbox as the server would
/// (no connection: point `ESCOVA_SERVER` at a closed port so nothing is reached).
fn fake_online(c: &mut Ctx) -> Go {
    use crate::online::MatchMsg;
    use escova_core::card::Rng;
    use escova_core::engine::Match;
    use escova_core::protocol::{Look, MatchKind, SeatInfo};
    let cfg = MatchConfig::default();
    let me = SeatInfo { name: c.save.profile.name.clone(), country: c.save.profile.country.clone(), look: c.save.look(), trophies: c.save.online.trophies, bot: false, connected: true };
    let rival = SeatInfo { name: "Giulia".into(), country: "IT".into(), look: Look { avatar: 7, frame: 2, card_back: 3, level: 24 }, trophies: 1480, bot: false, connected: true };
    c.online.in_match = true;
    c.online.simulated = true;
    c.online.inbox.clear();
    c.online.inbox.push_back(MatchMsg::Start { kind: MatchKind::Ranked, cfg, seat: 0, seats: vec![me, rival] });
    let mut m = Match::new(cfg, 1);
    let mut rng = Rng::new(seed().unwrap_or(15));
    for e in m.start_round(&mut rng) {
        c.online.inbox.push_back(MatchMsg::Game(e.for_viewer(Some(0))));
    }
    Go::Online
}

/// `ESCOVA_KEYS=40:Down,45:Right,60:Enter` — keys pressed at those frames of the target
/// screen (keyboard and gamepad navigation in screenshots).
fn parse_keys(v: &str) -> Vec<(u32, macroquad::prelude::KeyCode)> {
    use macroquad::prelude::KeyCode::*;
    v.split(',')
        .filter_map(|p| {
            let (f, k) = p.trim().split_once(':')?;
            let key = match k.trim() {
                "Left" => Left,
                "Right" => Right,
                "Up" => Up,
                "Down" => Down,
                "Enter" => Enter,
                "Space" => Space,
                "Tab" => Tab,
                "Escape" => Escape,
                "1" => Key1,
                "2" => Key2,
                "3" => Key3,
                _ => return None,
            };
            Some((f.trim().parse().ok()?, key))
        })
        .collect()
}

/// `ESCOVA_FIT_LOG=1`: prints every text that had to shrink below 80% of its size to fit
/// (once per text), to find labels that are too long in some language.
#[cfg(debug_assertions)]
pub fn squeezed(s: &str, ratio: f32) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static ON: OnceLock<bool> = OnceLock::new();
    static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if ratio >= 0.8 || !*ON.get_or_init(|| var("ESCOVA_FIT_LOG").is_some()) {
        return;
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.get_or_insert_with(HashSet::new).insert(s.to_string()) {
        if ratio <= 0.0 {
            eprintln!("FIT cut {s:?}");
        } else {
            eprintln!("FIT {:>3.0}% {s:?}", ratio.max(0.45) * 100.0);
        }
    }
}

/// The hooks an official build keeps: they change how the game is shown, never what it gives.
const SHOWN: [&str; 8] = ["ESCOVA_WINDOW", "ESCOVA_TOUCH", "ESCOVA_TEXT", "ESCOVA_CONTRAST", "ESCOVA_PERF", "ESCOVA_FIT_LOG", "ESCOVA_DESIGN_H", "ESCOVA_KEYBOARD_HEIGHT"];

/// The hooks are on (a build from the sources).
pub fn hooks() -> bool {
    !crate::seal::official()
}

/// A hook's value, if it is set (and this build keeps it).
pub fn var(k: &str) -> Option<String> {
    if !hooks() && !SHOWN.contains(&k) {
        return None;
    }
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

impl Debug {
    pub fn from_env(c: &mut Ctx) -> Debug {
        if var("ESCOVA_A11Y").is_some() {
            crate::a11y::set_on(true);
        }
        let go = var("ESCOVA_GO").map(|v| {
            let mut it = v.split(':');
            match it.next().unwrap_or("") {
                "onboard" => Go::Onboard,
                "resume" => Go::Resume,
                "tutorial" => Go::Tutorial,
                "journey" => Go::Journey(it.next().and_then(|n| n.parse().ok()).unwrap_or(0)),
                // (with no stage: today's visitor, once the demo profile is in)
                "visitor" => Go::Visitor(it.next().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX)),
                "secret" => {
                    let k = it.next().unwrap_or("ghost");
                    Go::Hidden(crate::data::Hidden::ALL.into_iter().find(|h| h.key() == k).unwrap_or(crate::data::Hidden::Ghost))
                }
                "practice" => {
                    // ESCOVA_TARGET=n: a match to n points (a short one, to see its end)
                    let target = var("ESCOVA_TARGET").and_then(|v| v.parse().ok()).unwrap_or(MatchConfig::default().target);
                    Go::Practice(Level::Medium, MatchConfig { target, ..MatchConfig::default() })
                }
                "team" => Go::Practice(Level::Medium, MatchConfig { players: 4, hand_size: it.next().and_then(|n| n.parse().ok()).unwrap_or(3), ..MatchConfig::default() }),
                "trio" => Go::Practice(Level::Medium, MatchConfig { players: 3, ..MatchConfig::default() }),
                "online" => fake_online(c),
                "cup" => {
                    // a Silver Cup at its semifinal
                    let me = crate::tour::Entrant { name: c.save.profile.name.clone(), level: c.save.level as u16, ..Default::default() };
                    let mut cup = crate::tour::Cup::new(1, c.save.journey.venue(), me, 77, c.now);
                    cup.record(true, [15, 8]);
                    cup.record(true, [16, 11]);
                    cup.record(true, [15, 12]);
                    c.save.tour.start_cup(cup);
                    Go::Cup
                }
                "arena" => {
                    let me = crate::tour::Entrant { name: c.save.profile.name.clone(), level: c.save.level as u16, ..Default::default() };
                    let mut a = crate::tour::Arena::new(1, c.save.journey.venue(), me, 77, c.now);
                    for won in [true, true, true] {
                        a.record(won, if won { [15, 8] } else { [9, 15] });
                    }
                    c.save.tour.arena = Some(a);
                    Go::Arena
                }
                _ => Go::Home,
            }
        });
        if var("ESCOVA_DEMO").is_some() {
            demo(c);
        }
        // ESCOVA_DECK=n and ESCOVA_TABLE=n play with that deck, on that table
        if let Some(d) = var("ESCOVA_DECK").and_then(|v| v.parse::<u16>().ok()) {
            c.save.profile.deck = d.min(crate::data::DECKS.len() as u16 - 1);
            c.cards.set_deck(c.save.profile.deck);
        }
        if let Some(t) = var("ESCOVA_TABLE").and_then(|v| v.parse::<u16>().ok()) {
            c.save.profile.table = Some(t.min(crate::data::TABLES.len() as u16 - 1));
        }
        let go = go.map(|g| match g {
            Go::Visitor(usize::MAX) => Go::Visitor(c.save.visitor(c.now).map_or(0, |v| v.stage)),
            g => g,
        });
        // ESCOVA_TEXT=0|1|2 and ESCOVA_CONTRAST=1: the accessibility settings (not saved)
        if let Some(n) = var("ESCOVA_TEXT").and_then(|v| v.parse::<u8>().ok()) {
            c.g.text_scale = crate::save::text_scale(n);
        }
        if var("ESCOVA_CONTRAST").is_some() {
            c.g.contrast = true;
            c.cards.set_print(crate::assets::Print::Bold);
        }
        // ESCOVA_SPANISH=1: every deck that numbers its courts numbers them 10, 11 and 12
        if var("ESCOVA_SPANISH").is_some() {
            for deck in (0..crate::data::DECKS.len() as u16).filter(|&d| crate::data::numbers_courts(d)) {
                c.save.profile.spanish_decks.insert(deck);
                c.cards.set_spanish(deck, true);
            }
        }
        // ESCOVA_UPDATE=0.2.0 pretends that version was released (the notice and the link)
        if let Some(v) = var("ESCOVA_UPDATE") {
            c.save.updates = crate::update::Updates { latest: v, ..Default::default() };
        }
        // ESCOVA_LANG=en|pt|es|it|fr shows the game in that language (not saved)
        if let Some(l) = var("ESCOVA_LANG").and_then(|v| crate::i18n::Lang::ALL.into_iter().find(|l| format!("{l:?}").eq_ignore_ascii_case(&v))) {
            crate::i18n::set_lang(l);
        }
        let shot = var("ESCOVA_SHOT");
        Debug {
            frames: var("ESCOVA_SHOT_FRAMES").and_then(|v| v.parse().ok()).unwrap_or(150),
            every: var("ESCOVA_SHOT_EVERY").and_then(|v| v.parse().ok()).filter(|&n: &u32| n > 0),
            counting: shot.is_some() && go.is_none(),
            shot,
            go,
            page: var("ESCOVA_PAGE").and_then(|v| match v.as_str() {
                "journey" => Some(Page::Journey),
                "collection" => Some(Page::Collection),
                "ranking" => Some(Page::Ranking),
                _ => None,
            }),
            overlay: var("ESCOVA_OVERLAY"),
            count: 0,
            keys: var("ESCOVA_KEYS").map(|v| parse_keys(&v)).unwrap_or_default(),
            typed: var("ESCOVA_TYPE")
                .map(|v| v.split(';').filter_map(|p| p.split_once(':')).filter_map(|(f, t)| Some((f.trim().parse().ok()?, t.to_string()))).collect())
                .unwrap_or_default(),
            perf: var("ESCOVA_PERF").map(|_| {
                crate::gfx::fill::enable();
                Perf::new()
            }),
            press: var("ESCOVA_A11Y_PRESS")
                .map(|v| v.split(';').filter_map(|p| p.split_once(':')).filter_map(|(f, t)| Some((f.trim().parse().ok()?, t.to_string()))).collect())
                .unwrap_or_default(),
            done: false,
        }
    }

    /// `ESCOVA_PERF`: the part `name` of this frame is done.
    pub fn lap(&mut self, name: &'static str) {
        if let Some(p) = &mut self.perf {
            p.lap(name);
        }
    }

    /// `ESCOVA_PERF`: the frame's work starts.
    pub fn start(&mut self) {
        if let Some(p) = &mut self.perf {
            p.hitch();
            p.lap = std::time::Instant::now();
        }
    }

    /// Called every frame (after drawing, before the transition).
    pub fn frame(&mut self, c: &mut Ctx, scene: &mut Scene) {
        if let Some(p) = &mut self.perf {
            p.tick();
        }
        if matches!(scene, Scene::Boot(_)) && c.next.is_some()
            && let Some(go) = self.go.take() {
                c.next = Some(go);
            }
        if self.counting {
            self.count += 1;
            for (_, k) in self.keys.iter().filter(|(f, _)| *f == self.count) {
                c.ui.inject.push(*k);
            }
            for (_, name) in self.press.iter().filter(|(f, _)| *f == self.count) {
                crate::a11y::press_named(name);
            }
            for (_, t) in self.typed.iter().filter(|(f, _)| *f == self.count) {
                c.ui.inject_text.extend(t.chars());
            }
        }
    }

    /// Takes the screenshots due this frame. Called once everything is drawn, the scene
    /// transition included, so a shot is the frame as the player sees it.
    pub fn capture(&mut self) {
        if !self.counting {
            return;
        }
        if let (Some(n), Some(p)) = (self.every, &self.shot)
            && self.count.is_multiple_of(n)
            && self.count < self.frames
        {
            let stem = p.strip_suffix(".png").unwrap_or(p);
            macroquad::prelude::get_screen_data().export_png(&format!("{stem}_{:05}.png", self.count));
        }
        if self.count == self.frames {
            if let Some(p) = &self.shot {
                macroquad::prelude::get_screen_data().export_png(p);
            }
            self.done = true;
        }
    }

    /// Called when a new scene starts.
    pub fn entered(&mut self, c: &mut Ctx, scene: &mut Scene) {
        if self.shot.is_some() && self.go.is_none() && !self.counting && !matches!(scene, Scene::Boot(_)) {
            self.counting = true;
            self.count = 0;
        }
        if let Scene::Home(_) = scene
            && let Some(p) = self.page.take() {
                c.goto_page = Some(p);
            }
        // table extras for screenshots of an online match
        if let Scene::Table(t) = scene
            && let Some(o) = self.overlay.as_deref()
            && matches!(o, "chat" | "react" | "rematch" | "result")
        {
            t.debug_show(c, o);
            self.overlay = None;
        }
        if let Some(o) = self.overlay.take() {
            let ov = match o.as_str() {
                "settings" => Overlay::settings_home(),
                "profile" => Overlay::Profile(Box::new(ProfileView::mine())),
                "records" => Overlay::Profile(Box::new(ProfileView::records())),
                "achievements" => Overlay::Profile(Box::new(ProfileView::achievements())),
                "stage" => Overlay::Stage(Box::new(StageInfo::new(c.save.journey.next_stage()))),
                // the day's visitor (with the demo save: someone is always beaten) and the
                // secret masters' cards
                "visitor" => {
                    let v = c.save.visitor(c.now).unwrap_or(crate::progress::Visitor { stage: 0, task: crate::progress::Task::Settebello });
                    Overlay::Encounter(Box::new(crate::overlays::Encounter::new(crate::overlays::Guest::Visitor(v))))
                }
                "ghost" | "stranger" | "lady" => {
                    let h = crate::data::Hidden::ALL.into_iter().find(|h| h.key() == o).unwrap_or(crate::data::Hidden::Ghost);
                    Overlay::Encounter(Box::new(crate::overlays::Encounter::new(crate::overlays::Guest::Hidden(h))))
                }
                "practice" => Overlay::Practice(Box::new(PracticeSetup::new())),
                "online" => Overlay::Online(Box::new(OnlineMenu::new(c))),
                "arena_online" => Overlay::Arena(Box::new(crate::overlays::ArenaView::new(c))),
                "search" => Overlay::Search(Box::new(Search::new(c, escova_core::protocol::QueueMode::Ranked))),
                "room" => Overlay::Room(Box::new(RoomView::new(c))),
                "venue" => Overlay::Venue(Box::new(VenueUnlock::new(4))),
                "item" => {
                    // ESCOVA_ITEM=kind:id (back, table, avatar, frame, fx)
                    let item = var("ESCOVA_ITEM")
                        .and_then(|v| {
                            let (k, id) = v.split_once(':')?;
                            let kind = Kind::ALL.into_iter().find(|k2| format!("{k2:?}").eq_ignore_ascii_case(k))?;
                            Some(Item::new(kind, id.parse().ok()?))
                        })
                        .unwrap_or(Item::new(Kind::Back, 7));
                    Overlay::Item(Box::new(ItemView::new(c, item)))
                }
                "rewards" => Overlay::rewards(crate::i18n::tr("daily_challenges"), vec![Reward::Coins(250), Reward::Xp(40), Reward::Item { item: Item::new(Kind::Frame, 4), dup: 0 }]),
                "leagues" => Overlay::leagues(),
                "event" => Overlay::event(),
                "feedback" => Overlay::feedback(),
                "delete" => Overlay::confirm(crate::i18n::tr("delete_account"), crate::i18n::tr("delete_account_q"), Action::DeleteAccount),
                "guide" => {
                    c.guide = true;
                    return;
                }
                "players" => Overlay::players(),
                "friends" => Overlay::friends(),
                "recent" => Overlay::Players(Box::new(PlayersView::at(PlayersTab::Recent))),
                "cloud" => {
                    // a sync a few hours ago (`ESCOVA_LOGIN=name`: signed in to that account)
                    c.save.cloud.login = var("ESCOVA_LOGIN");
                    if c.save.cloud.login.is_some() {
                        // (an account the server would not know: made anew if it is asked)
                        c.save.online.token.get_or_insert_with(|| "0".repeat(32));
                    }
                    c.save.cloud.at = c.now.saturating_sub(3 * 3600 + 840);
                    Overlay::cloud()
                }
                "backups" => {
                    // (a scratch folder only: three made-up backups when it has none)
                    if var("ESCOVA_DATA_DIR").is_some() && crate::backup::list().is_empty() {
                        let mut s = c.save.clone();
                        let dir = crate::backup::dir();
                        for (k, why) in [crate::backup::Why::SignedOut, crate::backup::Why::Merged, crate::backup::Why::Restored].into_iter().enumerate() {
                            s.coins += 350 * k as i64;
                            s.level += k as u32;
                            let _ = crate::backup::keep_in(&dir, &s, why, c.now.saturating_sub([9 * 86_400, 3 * 3600 + 600, 50 * 60][k]));
                        }
                    }
                    Overlay::backups()
                }
                "sign_out" => {
                    let user = var("ESCOVA_LOGIN").unwrap_or_else(|| "vera".into());
                    let text = crate::i18n::trf("sign_out_q", &[&user]);
                    Overlay::confirm(crate::i18n::tr("sign_out_title"), &text, Action::SignOut)
                }
                "nudge" => Overlay::confirm(crate::i18n::tr("nudge_title"), crate::i18n::tr("nudge_text"), Action::Account),
                "offline" => Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(0))),
                "lan" => Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(3))),
                "cup_choice" => {
                    c.save.tour.cups_won[0] = 2;
                    c.save.tour.cups_won[1] = 1;
                    Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(1)))
                }
                "cup" | "cup_won" => {
                    // a Cup in its semifinal, or won
                    let me = crate::tour::Entrant { name: c.save.profile.name.clone(), avatar: c.save.profile.avatar, frame: c.save.profile.frame, level: c.save.level as u16, power: 0 };
                    let mut cup = crate::tour::Cup::new(2, c.save.journey.venue(), me, 77, c.now);
                    cup.record(true, [15, 8]);
                    cup.record(true, [16, 13]);
                    if o == "cup_won" {
                        cup.record(true, [15, 9]);
                        cup.record(true, [15, 4]);
                    }
                    c.save.tour.start_cup(cup);
                    if o == "cup_won" {
                        c.save.tour.cup_ended();
                    }
                    Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(1)))
                }
                "arena" => Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(2))),
                "arena_live" | "arena_over" => {
                    let me = crate::tour::Entrant { name: c.save.profile.name.clone(), level: c.save.level as u16, ..Default::default() };
                    let mut a = crate::tour::Arena::new(2, c.save.journey.venue(), me, 77, c.now);
                    for (k, won) in [true, true, false, true].into_iter().enumerate() {
                        a.record(won, if won { [15, 6 + k as u32] } else { [11, 16] });
                    }
                    if o == "arena_over" {
                        while !a.over {
                            a.record(true, [15, 9]);
                        }
                        c.save.tour.arena_ended(&a);
                        a.shown = true;
                    }
                    c.save.tour.arena = Some(a);
                    Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(2)))
                }
                "trophies" => {
                    let t = &mut c.save.tour;
                    t.cups_won = [3, 2, 1, 0];
                    t.cup_best = [5, 5, 5, 3];
                    t.arena_medals = [2, 1, 1];
                    t.arenas = 6;
                    t.arena_best_place = 1;
                    t.online_podiums = [1, 0, 2];
                    t.online_arena_best = 19;
                    Overlay::Profile(Box::new(ProfileView::trophies()))
                }
                "album" => Overlay::Album(Box::new(crate::overlays::Album::new(c))),
                "quit" => Overlay::confirm(crate::i18n::tr("quit_game"), crate::i18n::tr("quit_q"), Action::Quit),
                "rules" => Overlay::info(crate::i18n::tr("how_to_play"), &crate::i18n::rules_text()),
                _ => return,
            };
            c.push(ov);
        }
    }
}

/// A progressed profile for screenshots.
fn demo(c: &mut Ctx) {
    let s = &mut c.save;
    s.onboarded = true;
    s.tutorial_done = true;
    if s.profile.name.is_empty() {
        s.profile.name = "Bello15".into();
    }
    s.profile.country = "BR".into();
    s.profile.created = c.now.saturating_sub(40 * 86400);
    s.level = 14;
    s.xp = 180;
    s.coins = 4_850;
    // ESCOVA_CLEARED=n: how many Journey stages are won (18 by default)
    let cleared = var("ESCOVA_CLEARED").and_then(|v| v.parse().ok()).unwrap_or(18usize).min(s.journey.cleared.len());
    for i in 0..cleared {
        s.journey.cleared[i] = true;
        s.journey.stars[i] = [3, 2, 3, 1, 3, 3][i % 6];
    }
    // ESCOVA_SECRETS=3,4,5: the map's secrets already found (venue * 3 + slot)
    for i in var("ESCOVA_SECRETS").unwrap_or_default().split(',').filter_map(|n| n.trim().parse::<u16>().ok()) {
        s.journey.secrets.insert(i);
    }
    s.journey.seen_stage = var("ESCOVA_SEEN").and_then(|v| v.parse().ok()).unwrap_or(cleared as u16);
    s.online.registered = true;
    s.online.trophies = 1260;
    s.online.best_trophies = 1310;
    s.stats.matches = 212;
    s.stats.wins = 131;
    s.stats.losses = 81;
    s.stats.escovas = 388;
    s.stats.settebello = 97;
    s.stats.best_streak = 9;
    s.stats.online_wins = 58;
    s.stats.seconds_played = 61_000;
    s.stats.coins_earned = 21_400;
    s.stats.streak = 3;
    let rec = |value, days: u64, opponent: &str, target| Some(crate::save::Record { value, when: c.now.saturating_sub(days * 86400), mode: "practice".into(), opponent: opponent.into(), target });
    s.records.escovas_match = rec(5, 12, "Don Bacco", 15);
    s.records.escovas_round = rec(3, 3, "Lucía", 15);
    s.records.high_score = rec(19, 20, "Maestro Astor", 15);
    s.records.margin = rec(13, 8, "Nico", 15);
    s.records.streak = rec(9, 5, "", 15);
    for (t, secs) in [(15, 402)] {
        if let Some(r) = rec(secs, 2, "Enzo", t) {
            s.records.fastest.insert(t, r);
        }
    }
    for it in Item::all().into_iter().step_by(3) {
        s.owned.insert(it);
    }
    // only beating the last stage gives the Legend's back
    if !s.journey.cleared.last().copied().unwrap_or(false) {
        s.owned.remove(&Item::new(Kind::Back, crate::data::LEGEND_BACK));
    }
    s.profile.frame = 3;
    s.profile.avatar = 7;
    s.profile.back = 6;
    // the classic green table
    s.profile.table = Some(0);
    s.owned.insert(Item::new(Kind::Table, 0));
    s.owned.insert(Item::new(Kind::Frame, 3));
    s.owned.insert(Item::new(Kind::Avatar, 7));
    s.owned.insert(Item::new(Kind::Back, 6));
    s.refresh_daily(c.now);
    if let Some(q) = s.daily.quests.get_mut(0) {
        q.progress = q.target;
    }
    if let Some(q) = s.daily.quests.get_mut(1) {
        q.progress = q.target / 2;
    }
    if let [a, b, c] = s.event.goals.as_mut_slice() {
        (a.progress, a.claimed) = (a.target, true);
        b.progress = b.target;
        c.progress = c.target * 2 / 3;
    }
    s.event.seals.extend(["befana", "carnival", "spring", "june", "brooms", "sevens"].map(String::from));
    let _ = s.check_leagues();
    // the pieces this profile has earned are already owned: no "unlocked" toasts on top of
    // the screenshots
    let _ = s.check_unlocks();
    s.journey.seen_venue = s.journey.venue();
    s.fresh.insert(Item::new(Kind::Back, 9));
}
