//! The match table: cards as animated sprites driven by engine events, player input,
//! HUD, quick chat, round summary, results and the tutorial coach.

mod chat;
mod coach;
pub mod driver;
mod hud;
mod panels;
mod talk;
mod view;

use std::collections::VecDeque;

use escova_core::card::{Card, Suit};
use escova_core::engine::{Event, MatchConfig};
use escova_core::protocol::{MatchResult, SeatInfo};
use escova_core::rules::{side_of, sides, PerSide, ScoreKind, ScoreLine};
use escova_sound::Sfx;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::data::CHAT;
use crate::gfx::*;
// explicit: macroquad's prelude also exports a (bright yellow) GOLD
use crate::gfx::color::GOLD;
use crate::i18n::{tr, trf};
use crate::progress::{MatchRewards, Mode, Outcome};
use crate::ui::anim::*;
use crate::ui::ToastKind;

pub use driver::{Driver, In};

/// Everything needed to start a match.
pub struct Setup {
    pub mode: Mode,
    pub cfg: MatchConfig,
    pub me: usize,
    pub seats: Vec<SeatInfo>,
    pub driver: Driver,
    /// Table theme id.
    pub theme: u16,
}

/// A Journey character at the table (see [`Table::character`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Character {
    /// The character of a Journey stage.
    Stage(usize),
    /// A secret master.
    Hidden(crate::data::Hidden),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    Deck,
    Hand(usize),
    Table,
    Play,
    Pile(usize),
    Mark(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub pos: Vec2,
    pub rot: f32,
    /// Card width (design units).
    pub w: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Spr {
    pub card: Option<Card>,
    pub zone: Zone,
    pub cur: Pose,
    pub from: Pose,
    pub to: Pose,
    pub t: f32,
    pub dur: f32,
    pub delay: f32,
    /// Height of the flight arc.
    pub arc: f32,
    pub face: f32,
    pub face_to: f32,
    pub z: f32,
    pub glow: f32,
    pub glow_to: f32,
    pub back: u16,
    pub shake: f32,
}

impl Spr {
    fn moving(&self) -> bool {
        self.t < 1.0 || self.delay > 0.0
    }
}

#[derive(Clone, Debug)]
pub(super) enum Act {
    /// Top deck card to a seat's hand (None = table).
    Deal(Option<usize>, Option<Card>),
    /// A seat plays `card`: to the play spot (capture) or straight to the table (lay).
    Play { seat: usize, card: Card, lay: bool },
    Highlight(Vec<Card>),
    Capture { team: usize, cards: Vec<Card>, mark: Option<Card> },
    Banner(Banner),
    Sfx(Sfx),
    EscovaFx(usize),
    SetteBelloFx,
    /// The settebello taken in an escova, by that team: its own celebration.
    BelloFx(usize),
    Shake(f32),
    Collect,
    Shuffle,
    Summary(Vec<ScoreLine>, PerSide<u32>, PerSide<Vec<Card>>),
    Turn(usize),
    GameOver(usize, PerSide<u32>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BannerKind {
    Round(u32),
    Escova(usize),
    InitialEscova(usize),
    SetteBello,
    Leftovers(usize),
    YourTurn,
    /// The sopro: that seat collected a forgotten 15.
    Sopro(usize),
    /// An escova that took the settebello, by that team ("belo escovado"): it takes the
    /// place of both announcements.
    BelloEscovado(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Banner {
    pub kind: BannerKind,
    pub t: f32,
    pub dur: f32,
}

pub(super) struct Summary {
    pub lines: Vec<ScoreLine>,
    /// Each side's primiera cards (the best of every suit).
    pub primiera: PerSide<Vec<Card>>,
    pub before: PerSide<u32>,
    pub after: PerSide<u32>,
    pub t: f32,
    pub ready_sent: bool,
    pub last_round: bool,
}

pub(super) struct ResultView {
    pub won: bool,
    pub scores: [u32; 2],
    pub rewards: MatchRewards,
    /// Online rating change and rating after the match.
    pub rating_delta: i32,
    pub rating: i32,
    pub forfeit: bool,
    pub t: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Drag {
    pub spr: usize,
    pub grab: Vec2,
    pub pos: Vec2,
    pub active: bool,
    /// Taken back with the right button while the left one was still down: the card is in
    /// the hand again, and letting go does nothing.
    pub off: bool,
}

pub struct Table {
    pub(super) mode: Mode,
    pub(super) cfg: MatchConfig,
    pub(super) me: usize,
    pub(super) seats: Vec<SeatInfo>,
    pub(super) driver: Driver,
    pub(super) theme: u16,
    pub(super) spr: Vec<Spr>,
    pub(super) deck: Vec<usize>,
    pub(super) hands: Vec<Vec<usize>>,
    pub(super) table: Vec<usize>,
    pub(super) playing: Option<usize>,
    pub(super) piles: PerSide<Vec<usize>>,
    pub(super) marks: PerSide<Vec<usize>>,
    pub(super) queue: VecDeque<In>,
    pub(super) tl: Vec<(f32, Act)>,
    pub(super) tl_t: f32,
    pub(super) tl_end: f32,
    pub(super) turn: usize,
    pub(super) prev_turn: usize,
    pub(super) round: u32,
    pub(super) dealer: usize,
    pub(super) scores: PerSide<u32>,
    pub(super) escovas: PerSide<u32>,
    pub(super) deck_left: usize,
    pub(super) sel_hand: Option<usize>,
    pub(super) sel_table: Vec<usize>,
    pub(super) drag: Option<Drag>,
    pub(super) waiting_server: f32,
    /// The hand card just played online: it sets off toward the middle at once, without
    /// waiting for the server's answer (which then carries it on from where it is).
    pub(super) sent: Option<usize>,
    /// Ranked: the player forfeited and the server's result is awaited (play stays locked).
    pub(super) forfeited: bool,
    pub(super) clock: Option<(usize, f32)>,
    pub(super) clock_tick: i32,
    pub(super) banners: Vec<Banner>,
    pub(super) summary: Option<Summary>,
    pub(super) result: Option<ResultView>,
    pub(super) server_result: Option<MatchResult>,
    pub(super) game_over: Option<(usize, PerSide<u32>)>,
    pub(super) recorded: bool,
    /// Speech bubbles on screen.
    pub(super) chats: Vec<Bubble>,
    /// Quick chat picker: seconds since opened (0 = closed).
    pub(super) chat_open: f32,
    pub(super) chat_cool: f32,
    pub(super) menu_open: Option<f32>,
    pub(super) confirm_quit: Option<f32>,
    pub(super) out: Outcome,
    pub(super) round_escovas: u32,
    pub(super) time: f32,
    pub(super) coach: Option<coach::Coach>,
    pub(super) last_click: (usize, f32),
    pub(super) lost: bool,
    pub(super) auto_play: Vec<(usize, f32)>,
    pub(super) intro: f32,
    pub(super) mute_chat: bool,
    /// Volumes to restore when sound is switched back on from the pause menu (music, sfx).
    pub(super) vol_restore: [f32; 2],
    /// Card back of the draw pile: the local player's equipped back (seat 0's online).
    pub(super) deck_back: u16,
    pub(super) mouse_cache: Vec2,
    pub(super) play_from: usize,
    pub(super) clock_pending: Option<(usize, f32)>,
    /// `moves` of the local driver when the match was last kept for pause and resume.
    pub(super) kept_moves: u32,
    /// The computer players said hello (or the match was resumed).
    pub(super) greeted: bool,
    /// When a computer player last spoke (`time`), so they do not all talk at once.
    pub(super) talk_last: f32,
    /// What a rival said when the match ended (shown with the result).
    pub(super) parting: Option<(usize, &'static str)>,
    /// Online table talk: the muted seats.
    pub(super) chat: chat::ChatState,
    /// The rematch offer after an online match.
    pub(super) rematch: Option<chat::RematchView>,
    /// The card under the keyboard / gamepad cursor (hand or table).
    pub(super) kcur: Option<usize>,
    /// The sopro: the card the previous player laid although it made 15 with the table.
    /// Whoever plays next may collect that 15 before playing.
    pub(super) forgotten: Option<Card>,
    /// The screen's design height, as of this frame: a phone's is short, and the table is
    /// laid out for it (see [`Table::compact`]).
    pub(super) screen_h: f32,
}

pub const HAND_W: f32 = 146.0;
pub const TABLE_W: f32 = 124.0;
pub const RATIO: f32 = 0.64;

impl Table {
    pub fn new(c: &mut Ctx, s: Setup) -> Table {
        let n = s.cfg.players;
        let mut t = Table {
            mode: s.mode,
            cfg: s.cfg,
            me: s.me,
            seats: s.seats,
            driver: s.driver,
            theme: s.theme,
            spr: vec![],
            deck: vec![],
            hands: vec![vec![]; n],
            table: vec![],
            playing: None,
            piles: Default::default(),
            marks: Default::default(),
            queue: VecDeque::new(),
            tl: vec![],
            tl_t: 0.0,
            tl_end: 0.0,
            turn: usize::MAX,
            prev_turn: usize::MAX,
            round: 0,
            dealer: 0,
            scores: [0; 3],
            escovas: [0; 3],
            deck_left: 40,
            sel_hand: None,
            sel_table: vec![],
            drag: None,
            waiting_server: 0.0,
            sent: None,
            forfeited: false,
            clock: None,
            clock_tick: -1,
            banners: vec![],
            summary: None,
            result: None,
            server_result: None,
            game_over: None,
            recorded: false,
            chats: vec![],
            chat_open: 0.0,
            chat_cool: 0.0,
            menu_open: None,
            confirm_quit: None,
            out: Outcome::default(),
            round_escovas: 0,
            time: 0.0,
            coach: None,
            last_click: (usize::MAX, -1.0),
            lost: false,
            auto_play: vec![],
            intro: 0.0,
            mute_chat: false,
            vol_restore: [0.6, 0.85],
            deck_back: 0,
            mouse_cache: Vec2::ZERO,
            play_from: 0,
            clock_pending: None,
            kept_moves: u32::MAX,
            greeted: false,
            talk_last: -100.0,
            parting: None,
            chat: Default::default(),
            rematch: None,
            kcur: None,
            forgotten: None,
            screen_h: c.g.h,
        };
        let opp: Vec<String> = (0..n).filter(|&p| t.side(p) != t.my_team()).map(|p| t.seats.get(p).map(|s| s.name.clone()).unwrap_or_default()).collect();
        t.out.opponent = opp.join(" & ");
        t.out.opp_country = (0..n).filter(|&p| t.side(p) != t.my_team() && !t.seats.get(p).is_some_and(|s| s.bot)).map(|p| t.seats[p].country.clone()).collect();
        // one deck at the table, the player's own: every hand and the deck show its back
        // (the backs others chose stay theirs, on their own screens)
        t.deck_back = c.save.profile.back;
        // 40 sprites, all in the deck
        let w = c.g.w;
        for i in 0..40 {
            let p = t.deck_pose(w, i);
            t.spr.push(Spr { card: None, zone: Zone::Deck, cur: p, from: p, to: p, t: 1.0, dur: 0.3, delay: 0.0, arc: 0.0, face: 0.0, face_to: 0.0, z: 0.0, glow: 0.0, glow_to: 0.0, back: t.deck_back, shake: 0.0 });
            t.deck.push(i);
        }
        if t.mode == Mode::Tutorial {
            t.coach = Some(coach::Coach::new());
        }
        // each computer player plays in the way of their persona
        let styles: Vec<_> = (0..n).map(|p| t.manner(p).unwrap_or((escova_core::ai::Style::NEUTRAL, 1.0))).collect();
        if let Some(l) = t.driver.as_local_mut() {
            l.styles = styles;
        }
        if t.counts_online(c) {
            // how many are online shows in a corner: the account connects for it
            c.online.ensure(&c.save);
        }
        c.fx.clear();
        t
    }

    /// An offline match whose corner shows how many people are online: only with an
    /// account already made (a player who never went online gets none for it).
    pub fn counts_online(&self, c: &Ctx) -> bool {
        self.pausable() && c.save.online.token.is_some()
    }

    pub fn is_online(&self) -> bool {
        self.driver.is_online()
    }

    pub(super) fn n(&self) -> usize {
        self.cfg.players
    }

    pub(super) fn my_team(&self) -> usize {
        self.side(self.me)
    }

    /// The side (team, or the player alone with three players) a seat scores for.
    pub(super) fn side(&self, seat: usize) -> usize {
        side_of(seat, self.n())
    }

    pub(super) fn sides(&self) -> usize {
        sides(self.n())
    }

    /// The local side first, then the others.
    pub(super) fn side_order(&self) -> Vec<usize> {
        let mt = self.my_team();
        std::iter::once(mt).chain((0..self.sides()).filter(|&s| s != mt)).collect()
    }

    /// The best placed other side.
    pub(super) fn rival(&self) -> usize {
        best_rival(&self.scores, self.my_team(), self.sides())
    }

    /// [local side, best placed other side].
    pub(super) fn duel(&self, scores: &PerSide<u32>) -> [u32; 2] {
        let mt = self.my_team();
        [scores[mt], scores[best_rival(scores, mt, self.sides())]]
    }

    /// Seat position relative to the local player: 0 bottom, then counter-clockwise
    /// (2 players: 1 = top; 3 players: 1 right, 3 left; 4 players: 1 right, 2 top, 3 left).
    pub(super) fn rel(&self, seat: usize) -> usize {
        let n = self.n();
        let r = (seat + n - self.me) % n;
        match (n, r) {
            (2, 1) => 2,
            (3, 2) => 3,
            _ => r,
        }
    }

    /// Nothing in motion: no step of the timeline playing, no card on its way.
    pub(crate) fn calm(&self) -> bool {
        self.idle() && !self.spr.iter().any(Spr::moving)
    }

    pub(super) fn idle(&self) -> bool {
        self.tl.is_empty() && self.tl_t >= self.tl_end
    }

    fn spr_of(&self, card: Card) -> Option<usize> {
        self.spr.iter().position(|s| s.card == Some(card))
    }

    pub(super) fn name_of(&self, seat: usize) -> String {
        if seat == self.me {
            return tr("you").to_string();
        }
        self.seats.get(seat).map(|s| s.name.clone()).unwrap_or_else(|| "?".into())
    }

    /// The players of a side by name ("Você & Camila"), for pairs; the side's name otherwise.
    pub(super) fn team_members(&self, team: usize) -> String {
        if self.n() != 4 {
            return self.team_name(team);
        }
        // the local player first on their side
        let mut seats: Vec<usize> = (0..self.n()).filter(|&p| self.side(p) == team).collect();
        seats.sort_by_key(|&p| p != self.me);
        seats.iter().map(|&p| self.name_of(p)).collect::<Vec<_>>().join(" & ")
    }

    pub(super) fn team_name(&self, team: usize) -> String {
        if team == self.my_team() {
            if self.n() == 4 { tr("your_team").to_string() } else { tr("you").to_string() }
        } else if self.n() == 4 {
            tr("opponents").to_string()
        } else {
            self.name_of(if self.n() == 3 { team } else { (self.me + 1) % 2 })
        }
    }

    // ───────────── main loop ─────────────

    pub fn update(&mut self, c: &mut Ctx) {
        let dt = c.g.dt;
        if (self.screen_h - c.g.h).abs() > 0.5 {
            self.screen_h = c.g.h;
            self.relayout(c.g.w);
        }
        self.time += dt;
        self.intro += dt;
        if !self.greeted && self.intro > 1.4 {
            self.greeted = true;
            self.talk_hello(c);
            match self.mode {
                // the day's visitor says what they came for
                Mode::Visitor(i) => {
                    if let Some(v) = c.save.visitor(c.now).filter(|v| v.stage == i && c.save.visitor_open(c.now)) {
                        c.toast(crate::i18n::trf("visit_toast", &[&v.task.text()]), ToastKind::Info);
                    }
                }
                // a secret master met once has their page in the album, even if the match is
                // left unfinished
                Mode::Hidden(h) if c.save.journey.hidden_met.insert(h.index() as u8) => c.mark(),
                _ => {}
            }
        }
        // the app went to the background (Android): an offline match waits in its pause menu
        // instead of playing on, and timing out, without the player
        if crate::touch::off_screen() && self.pausable() && self.result.is_none() && self.summary.is_none() && self.menu_open.is_none() {
            self.menu_open = Some(0.0);
        }
        // input from the driver
        let idle = self.idle() && self.queue.is_empty() && self.summary.is_none() && self.result.is_none() && self.menu_open.is_none() && !self.coach.as_ref().is_some_and(|c| c.blocking());
        let incoming = self.driver.poll(c, dt, idle);
        for i in incoming {
            match i {
                In::Clock(p, ms) => {
                    // the server adds a grace for our animations: start counting once idle
                    self.clock_pending = Some((p, ms as f32 / 1000.0));
                    self.clock = None;
                    self.clock_tick = -1;
                }
                In::Chat(seat, id) => self.show_chat(c, seat, id),
                // only reactions: the typed messages of older versions are not shown
                In::Said(seat, text) => {
                    if let Some(r) = escova_core::protocol::reaction(&text) {
                        self.say(c, seat, r.to_string());
                    }
                }
                In::Rematch(o) => self.rematch_offer(o),
                In::RematchOff => {
                    if let Some(r) = &mut self.rematch {
                        r.off = true;
                    }
                }
                In::NewMatch => {
                    // everybody agreed to a rematch: the next table takes the server's start
                    c.go(crate::scenes::Go::Online);
                }
                In::Seats(s) => {
                    for (i, seat) in s.into_iter().enumerate() {
                        if i < self.seats.len() {
                            self.seats[i] = seat;
                        }
                    }
                }
                In::Over(r) => {
                    self.server_result = Some(r);
                }
                In::Lost => {
                    self.lost = true;
                    c.toast(tr("connection_lost"), ToastKind::Bad);
                }
                In::Resume(snap, seats) => {
                    // back after a drop, or into a match from the menu: say so (a quiet
                    // resync after a refused move is not news)
                    let announce = self.lost || self.intro < 3.0;
                    self.lost = false;
                    self.seats = seats;
                    self.queue.clear();
                    self.tl.clear();
                    // selections and pending moves point at sprites that are dealt again
                    self.sel_hand = None;
                    self.sel_table.clear();
                    self.kcur = None;
                    self.drag = None;
                    self.waiting_server = 0.0;
                    self.resume(c, *snap, announce);
                }
                other => self.queue.push_back(other),
            }
        }
        // timeline
        if !self.tl.is_empty() || self.tl_t < self.tl_end {
            self.tl_t += dt;
            let now = self.tl_t;
            let mut due = vec![];
            self.tl.retain(|(at, a)| {
                if *at <= now {
                    due.push((*at, a.clone()));
                    false
                } else {
                    true
                }
            });
            due.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for (_, a) in due {
                self.apply(c, a);
            }
        }
        // next event
        // a paused offline match really waits: what was already queued plays once the menu
        // closes (otherwise the summary or the result could open under the pause menu)
        let paused = self.pausable() && self.menu_open.is_some();
        while !paused && self.idle() && self.summary.is_none() && self.result.is_none() && self.intro > 0.6 {
            let Some(i) = self.queue.pop_front() else { break };
            if let In::Ev(e) = i {
                self.start_event(c, e);
            }
        }
        // an online result with no GameEnd event to show it: after a forfeit, or when the match
        // ended while the connection was down (the server plays for an absent player, and on
        // reconnecting there is no match left to resume, only its result)
        if self.result.is_none()
            && self.game_over.is_none()
            && self.summary.is_none()
            && self.idle()
            && self.queue.is_empty()
            && let Some(r) = self.server_result.clone()
        {
            self.finish(c, self.my_team() == r.winner_team, self.duel(&r.scores), r.forfeit);
        }
        // clocks
        if self.clock_pending.is_some() && self.idle() && self.queue.is_empty() {
            self.clock = self.clock_pending.take();
        }
        if let Some((p, left)) = &mut self.clock {
            *left -= dt;
            if *p == self.me && self.turn == self.me && self.summary.is_none() {
                let s = left.ceil() as i32;
                if (1..=5).contains(&s) && s != self.clock_tick {
                    self.clock_tick = s;
                    c.sfx(if s <= 3 { Sfx::TimerWarn } else { Sfx::TimerTick });
                }
            }
            if *left < -2.0 {
                self.clock = None;
            }
        }
        if let Some(l) = self.driver.local_clock() {
            let s = l.ceil() as i32;
            if (1..=5).contains(&s) && s != self.clock_tick {
                self.clock_tick = s;
                c.sfx(if s <= 3 { Sfx::TimerWarn } else { Sfx::TimerTick });
            }
        }
        if self.waiting_server > 0.0 {
            self.waiting_server += dt;
            if self.waiting_server > 8.0 {
                self.waiting_server = 0.0;
                if self.forfeited && self.result.is_none() {
                    // the server's answer to the forfeit never came: the match is lost all the same
                    let sc = self.duel(&self.scores);
                    self.finish(c, false, sc, true);
                }
            }
        }
        // offline bots occasionally react
        self.auto_play.retain_mut(|(_, t)| {
            *t -= dt;
            *t > 0.0
        });
        self.step_sprites(c, dt);
        for b in &mut self.banners {
            b.t += dt;
        }
        self.banners.retain(|b| b.t < b.dur);
        let mut pops = 0;
        for e in &mut self.chats {
            if e.age < 0.0 && e.age + dt >= 0.0 {
                pops += 1;
            }
            e.age += dt;
        }
        if pops > 0 {
            c.sfx_vol(Sfx::ChatPop, 0.6);
        }
        self.chats.retain(|e| e.age < e.life);
        self.chat_cool = (self.chat_cool - dt).max(0.0);
        // offline, the summary's clock (it moves on by itself) waits for the player's return
        let away = crate::touch::off_screen() && self.pausable();
        if let Some(s) = &mut self.summary
            && !away
        {
            s.t += dt;
        }
        if let Some(r) = &mut self.result {
            r.t += dt;
        }
        if let Some(r) = &mut self.rematch {
            r.left -= dt;
        }

        // ── draw & interact ──
        self.draw_background(c);
        self.draw_zones(c);
        self.draw_cards(c);
        self.draw_hud(c);
        let can_play = self.can_play();
        // ESCOVA_AUTOPLAY plays the player's cards online too (two games against a local
        // server play whole matches by themselves)
        if can_play && self.is_online() && !c.online.simulated && crate::debug::autoplay() && self.sel_hand.is_none() {
            let hand: Vec<Card> = self.hands[self.me].iter().filter_map(|&i| self.spr[i].card).collect();
            let table: Vec<Card> = self.table.iter().filter_map(|&i| self.spr[i].card).collect();
            let mut rng = escova_core::card::Rng::new(self.time.to_bits() as u64);
            let mv = escova_core::ai::choose(&hand, &table, escova_core::ai::Level::Easy, None, &mut rng);
            let card = hand.get(mv.hand_idx).copied();
            let take: Vec<Card> = mv.capture.unwrap_or_default().into_iter().filter_map(|k| table.get(k).copied()).collect();
            if let Some(h) = self.hands[self.me].iter().copied().find(|&i| card.is_some() && self.spr[i].card == card) {
                self.sel_hand = Some(h);
                self.sel_table = self.table.iter().copied().filter(|&i| self.spr[i].card.is_some_and(|x| take.contains(&x))).collect();
                self.commit(c);
            }
        }
        self.handle_input(c, can_play);
        self.draw_actions(c, can_play);
        self.draw_banners(c);
        self.draw_chats(c);
        self.coach_update(c, dt);
        self.draw_coach(c);
        self.draw_summary(c);
        self.draw_result(c);
        self.draw_menu(c);
        self.keep_for_resume(c);
        if self.lost && !c.online.is_online() {
            self.draw_reconnecting(c);
        } else if c.online.is_online() {
            if self.lost {
                c.ui.reset(crate::ui::hid("reconn"));
            }
            self.lost = false;
        }
    }

    /// Whether this match can be paused and picked up later (offline, not the tutorial).
    pub(super) fn pausable(&self) -> bool {
        !self.is_online() && self.mode != Mode::Tutorial
    }

    /// The match as it stands, for pause and resume.
    pub(super) fn suspended(&self, c: &Ctx) -> Option<crate::suspend::Suspended> {
        let l = self.driver.as_local()?;
        // a match that is over has nothing to resume
        if l.m.phase != escova_core::engine::Phase::Playing {
            return None;
        }
        Some(crate::suspend::Suspended {
            version: crate::suspend::VERSION,
            when: c.now,
            mode: self.mode,
            cfg: self.cfg,
            me: self.me,
            seats: self.seats.clone(),
            theme: self.theme,
            levels: l.levels.clone(),
            timer: l.timer,
            m: l.m.clone(),
            rng: l.rng.clone(),
            out: self.out.clone(),
            time: self.time,
            round_escovas: self.round_escovas,
        })
    }

    /// At every quiet moment (nothing in flight, the player's or a computer's turn), keeps a
    /// copy of the match on disk, so closing the game loses nothing.
    fn keep_for_resume(&mut self, c: &mut Ctx) {
        if !self.pausable() || self.result.is_some() || self.summary.is_some() || self.game_over.is_some() {
            return;
        }
        // the first keep comes as soon as the cards are dealt, without waiting for the deal to
        // be shown: the stake (or a tournament's match) is already taken, and the app may be
        // closed or killed before the table is ever quiet (at worst, a capture made in the
        // deal is missing from the tally until the next keep, after the first move)
        let first = self.kept_moves == u32::MAX;
        if !first && (!self.idle() || !self.queue.is_empty()) {
            return;
        }
        let Some(l) = self.driver.as_local() else { return };
        // a move the scene has not shown yet is not in the tally (`out`) either: keeping the
        // match now would lose its captures from the player's stats on resume
        if l.m.phase != escova_core::engine::Phase::Playing || !l.started || l.moves == self.kept_moves || l.pending() {
            return;
        }
        self.kept_moves = l.moves;
        if let Some(s) = self.suspended(c) {
            crate::suspend::store(&s);
            c.suspend = Some(s);
        }
    }

    /// Picks up a paused match: the cards go back where they were.
    pub fn restore(&mut self, c: &mut Ctx, s: &crate::suspend::Suspended) {
        self.out = s.out.clone();
        self.time = s.time;
        self.round_escovas = s.round_escovas;
        self.kept_moves = 0;
        self.greeted = true;
        let snap = s.m.snapshot(Some(s.me));
        self.resume(c, snap, true);
        c.suspend = Some(s.clone());
    }

    /// Whether the local player may act now.
    pub(super) fn can_play(&self) -> bool {
        !self.coach.as_ref().is_some_and(|c| c.blocking())
            && self.turn == self.me
            && self.idle()
            && self.queue.is_empty()
            && self.summary.is_none()
            && self.result.is_none()
            && self.menu_open.is_none()
            && self.waiting_server <= 0.0
            && !self.forfeited
            && self.hands.get(self.me).is_some_and(|h| !h.is_empty())
    }

    // ───────────── events → timeline ─────────────

    fn push(&mut self, at: f32, a: Act) {
        self.tl.push((self.tl_t + at, a));
    }

    fn start_event(&mut self, c: &mut Ctx, e: Event) {
        self.tl_t = 0.0;
        self.tl.clear();
        self.read_out(&e);
        let dur;
        match e {
            Event::RoundStart { round, dealer, scores } => {
                self.round = round;
                self.dealer = dealer;
                self.scores = scores;
                self.escovas = [0; 3];
                self.round_escovas = 0;
                self.forgotten = None;
                let any_out = self.deck.len() < 40;
                let mut t = 0.0;
                if any_out {
                    self.push(0.0, Act::Collect);
                    self.push(0.0, Act::Sfx(Sfx::Whoosh));
                    t = 0.7;
                }
                self.push(t, Act::Shuffle);
                self.push(t, Act::Sfx(Sfx::Shuffle));
                self.push(t + 0.25, Act::Banner(Banner { kind: BannerKind::Round(round), t: 0.0, dur: 1.3 }));
                self.push(t + 0.25, Act::Sfx(Sfx::Whoosh));
                dur = t + 1.25;
            }
            Event::Deal { hands, table, deck_left } => {
                let n = self.n();
                let mut i = 0.0;
                let step = if hands.iter().map(|h| h.len()).sum::<usize>() > 12 { 0.045 } else { 0.085 };
                let per = hands.iter().map(|h| h.len()).max().unwrap_or(0);
                for k in 0..per {
                    for j in 1..=n {
                        let p = (self.dealer + j) % n;
                        if let Some(c) = hands.get(p).and_then(|h| h.get(k)) {
                            self.push(i * step, Act::Deal(Some(p), *c));
                            self.push(i * step, Act::Sfx(Sfx::CardDeal));
                            i += 1.0;
                        }
                    }
                }
                for card in &table {
                    self.push(i * step + 0.1, Act::Deal(None, Some(*card)));
                    self.push(i * step + 0.1, Act::Sfx(Sfx::CardDeal));
                    i += 1.0;
                }
                self.deck_left = deck_left;
                dur = i * step + 0.5;
            }
            Event::InitialEscova { dealer, count, cards } => {
                let team = self.side(dealer);
                self.push(0.0, Act::Highlight(cards.clone()));
                self.push(0.45, Act::Banner(Banner { kind: BannerKind::InitialEscova(team), t: 0.0, dur: 1.8 }));
                self.push(0.45, Act::Sfx(Sfx::InitialEscova));
                self.push(0.45, Act::EscovaFx(team));
                self.push(1.0, Act::Capture { team, cards: cards.clone(), mark: cards.last().copied() });
                self.push(1.0, Act::Sfx(Sfx::Sweep));
                self.escovas[team] += count;
                if team != self.my_team() {
                    self.out.opp_escovas += count;
                }
                if dealer == self.me {
                    self.note_capture(&cards, count);
                }
                dur = 2.1;
            }
            Event::Turn { player } => {
                self.push(0.0, Act::Turn(player));
                if player != self.me {
                    self.talk_turn(c, player);
                }
                dur = 0.0;
            }
            Event::Play { player, card, taken, escova, auto } => {
                let team = self.side(player);
                if auto {
                    self.auto_play.push((player, 2.0));
                }
                if taken.is_empty() {
                    self.push(0.0, Act::Play { seat: player, card, lay: true });
                    self.push(if player == self.me { 0.18 } else { 0.32 }, Act::Sfx(Sfx::CardPlace));
                    dur = if player == self.me { 0.35 } else { 0.55 };
                } else {
                    let mut all = taken.clone();
                    all.push(card);
                    let sb = all.iter().any(|c| c.is_settebello());
                    self.push(0.0, Act::Play { seat: player, card, lay: false });
                    if player != self.me {
                        self.push(0.0, Act::Sfx(Sfx::CardFlip));
                    }
                    let hl = if player == self.me { 0.2 } else { 0.42 };
                    self.push(hl, Act::Highlight(all.clone()));
                    self.push(hl, Act::Sfx(Sfx::CardSelect));
                    let cap = hl + 0.42;
                    self.push(cap, Act::Capture { team, cards: all.clone(), mark: if escova { Some(card) } else { None } });
                    // a capture that leads into a fanfare is a plain sweep of cards: the two
                    // tunes would clash
                    self.push(cap, Act::Sfx(if sb || escova { Sfx::Sweep } else { Sfx::Capture }));
                    let mut d = cap + 0.55;
                    if sb && escova {
                        d = self.bello_escovado(team, cap);
                    } else {
                        if sb {
                            self.push(cap + 0.1, Act::SetteBelloFx);
                            self.push(cap + 0.1, Act::Sfx(Sfx::SetteBello));
                            self.push(cap + 0.1, Act::Banner(Banner { kind: BannerKind::SetteBello, t: 0.0, dur: 1.4 }));
                            d += 0.5;
                        }
                        if escova {
                            let at = cap + 0.15;
                            self.escova_cue(team, at);
                            d = at + 1.6;
                        }
                    }
                    if player == self.me {
                        self.note_capture(&all, escova as u32);
                    }
                    self.talk_capture(c, player, escova, sb, if escova { d - 0.4 } else { cap + 0.8 });
                    dur = d;
                }
            }
            Event::Collect { player, card, taken, escova } => {
                let team = self.side(player);
                let mut all = taken.clone();
                all.push(card);
                let sb = all.iter().any(|c| c.is_settebello());
                self.forgotten = None;
                if player == self.me {
                    self.waiting_server = 0.0;
                    self.sel_table.clear();
                    if let Some(co) = &mut self.coach {
                        co.collected();
                    }
                }
                self.push(0.0, Act::Highlight(all.clone()));
                self.push(0.0, Act::Sfx(Sfx::CardSelect));
                self.push(0.05, Act::Banner(Banner { kind: BannerKind::Sopro(player), t: 0.0, dur: 1.3 }));
                self.push(0.05, Act::Sfx(Sfx::Whoosh));
                let cap = 0.55;
                self.push(cap, Act::Capture { team, cards: all.clone(), mark: if escova { Some(card) } else { None } });
                self.push(cap, Act::Sfx(if sb || escova { Sfx::Sweep } else { Sfx::Capture }));
                let mut d = cap + 0.55;
                if sb && escova {
                    d = self.bello_escovado(team, cap);
                } else {
                    if sb {
                        self.push(cap + 0.1, Act::SetteBelloFx);
                        self.push(cap + 0.1, Act::Sfx(Sfx::SetteBello));
                        d += 0.3;
                    }
                    if escova {
                        let at = cap + 0.3;
                        self.escova_cue(team, at);
                        d = at + 1.6;
                    }
                }
                if player == self.me {
                    self.note_capture(&all, escova as u32);
                }
                self.talk_sopro(c, player, cap + 0.3);
                dur = d;
            }
            Event::Leftovers { player, cards } => {
                let team = self.side(player);
                self.push(0.0, Act::Highlight(cards.clone()));
                self.push(0.1, Act::Banner(Banner { kind: BannerKind::Leftovers(player), t: 0.0, dur: 1.3 }));
                self.push(0.55, Act::Capture { team, cards: cards.clone(), mark: None });
                self.push(0.55, Act::Sfx(Sfx::Sweep));
                if player == self.me {
                    self.note_capture(&cards, 0);
                }
                dur = 1.4;
            }
            Event::RoundEnd { lines, scores, primiera } => {
                self.push(0.2, Act::Sfx(Sfx::RoundEnd));
                self.push(0.5, Act::Summary(lines.clone(), scores, primiera.clone()));
                let mt = self.my_team();
                if lines.iter().any(|l| l.kind == ScoreKind::Primiera && l.points[mt] > 0) {
                    self.out.primiera += 1;
                }
                self.out.best_round_escovas = self.out.best_round_escovas.max(self.round_escovas);
                // a word on the score after the round (unless the match is over)
                let top = *scores.iter().max().unwrap_or(&0);
                let over = top >= self.cfg.target && scores.iter().filter(|&&x| x == top).count() == 1;
                if !over && self.talks() {
                    self.talk_round(c, &scores[..]);
                }
                dur = 0.5;
            }
            Event::GameEnd { winner, scores } => {
                self.push(0.0, Act::GameOver(winner, scores));
                dur = 0.0;
            }
        }
        self.tl_end = dur;
    }

    /// Tells a screen reader what happens at the table, as the others see it.
    fn read_out(&self, e: &Event) {
        use crate::a11y::{card, cards, say};
        if !crate::a11y::on() {
            return;
        }
        match e {
            Event::Deal { hands, table, .. } => {
                let mine: Vec<Card> = hands.get(self.me).into_iter().flatten().flatten().copied().collect();
                say(trf("a11y_dealt", &[&cards(&mine)]));
                if !table.is_empty() {
                    say(trf("a11y_table", &[&cards(table)]));
                }
            }
            Event::Turn { player } if *player == self.me => say(tr("your_turn")),
            Event::Play { player, card: played, taken, escova, .. } => {
                let who = self.name_of(*player);
                say(if taken.is_empty() { trf("a11y_lays", &[&who, &card(*played)]) } else { trf("a11y_takes", &[&who, &card(*played), &cards(taken)]) });
                if *escova {
                    say(tr("escova_shout"));
                }
            }
            Event::Collect { player, card: played, taken, escova } => {
                say(trf("a11y_collects", &[&self.name_of(*player), &card(*played), &cards(taken)]));
                if *escova {
                    say(tr("escova_shout"));
                }
            }
            Event::Leftovers { player, cards: left } => say(trf("a11y_leftovers", &[&self.name_of(*player), &cards(left)])),
            _ => {}
        }
    }

    /// A long hand (nine or ten cards) is kept in order, lowest first, as a player sorts it
    /// in their hand; a short one stays as dealt.
    fn sort_hand(&mut self) {
        if self.cfg.hand_size < 9 {
            return;
        }
        let spr = &self.spr;
        if let Some(h) = self.hands.get_mut(self.me) {
            h.sort_by_key(|&i| spr[i].card.map(|c| (c.rank, c.suit)));
        }
    }

    /// Counts captured cards for the local player's stats.
    fn note_capture(&mut self, cards: &[Card], escovas: u32) {
        let o = &mut self.out;
        o.cards += cards.len() as u32;
        o.settebello += cards.iter().filter(|c| c.is_settebello()).count() as u32;
        o.sevens += cards.iter().filter(|c| c.rank == 7).count() as u32;
        o.coins += cards.iter().filter(|c| c.suit == Suit::Coins).count() as u32;
        o.escovas += escovas;
        if escovas > 0 && cards.iter().any(|c| c.is_settebello()) {
            o.bello_escovas += 1;
        }
        self.round_escovas += escovas;
    }

    /// An escova by `team`, announced at `at`.
    fn escova_cue(&mut self, team: usize, at: f32) {
        self.push(at, Act::Banner(Banner { kind: BannerKind::Escova(team), t: 0.0, dur: 1.9 }));
        self.push(at, Act::Sfx(Sfx::Escova));
        self.push(at, Act::EscovaFx(team));
        self.push(at, Act::Shake(0.3));
        self.count_escova(team);
    }

    fn count_escova(&mut self, team: usize) {
        self.escovas[team] += 1;
        if team != self.my_team() {
            self.out.opp_escovas += 1;
        }
    }

    /// An escova that took the settebello, by `team`, its cards swept in at `cap`: one
    /// celebration, bigger than either alone ("belo escovado"). Returns when it is over.
    fn bello_escovado(&mut self, team: usize, cap: f32) -> f32 {
        let at = cap + 0.1;
        self.push(at, Act::Banner(Banner { kind: BannerKind::BelloEscovado(team), t: 0.0, dur: BELLO_SECS }));
        self.push(at, Act::Sfx(Sfx::BelloEscovado));
        self.push(at, Act::SetteBelloFx);
        // the fanfare's chord lands 0.76 s in: the burst and the shake go with it
        self.push(at + 0.72, Act::BelloFx(team));
        self.push(at + 0.72, Act::Shake(0.45));
        self.count_escova(team);
        at + BELLO_SECS - 0.5
    }

    fn apply(&mut self, c: &mut Ctx, a: Act) {
        let w = c.g.w;
        match a {
            Act::Deal(seat, card) => {
                if let Some(id) = self.deck.pop() {
                    let s = &mut self.spr[id];
                    s.card = card;
                    match seat {
                        Some(p) => {
                            s.zone = Zone::Hand(p);
                            s.back = self.deck_back;
                            self.hands[p].push(id);
                            self.sort_hand();
                        }
                        None => {
                            s.zone = Zone::Table;
                            self.table.push(id);
                        }
                    }
                    self.relayout(w);
                    self.spr[id].arc = 30.0;
                }
            }
            Act::Play { seat, card, lay } => {
                // find the sprite: known card or any hidden card of that hand
                let hand = &self.hands[seat];
                let pos = hand.iter().position(|&i| self.spr[i].card == Some(card)).or_else(|| {
                    // reveal a hidden card (the middle one looks natural)
                    let hidden: Vec<usize> = hand.iter().enumerate().filter(|&(_, &i)| self.spr[i].card.is_none()).map(|(k, _)| k).collect();
                    hidden.get(hidden.len() / 2).copied()
                });
                let Some(k) = pos else { return };
                let id = self.hands[seat].remove(k);
                self.spr[id].card = Some(card);
                self.play_from = seat;
                // laid although it made 15 with the table: the next player may collect it
                self.forgotten = lay
                    .then(|| self.table.iter().filter_map(|&i| self.spr[i].card).collect::<Vec<Card>>())
                    .filter(|table| !escova_core::rules::find_captures(card, table).is_empty())
                    .map(|_| card);
                if lay {
                    self.spr[id].zone = Zone::Table;
                    self.table.push(id);
                } else {
                    self.spr[id].zone = Zone::Play;
                    self.playing = Some(id);
                }
                self.spr[id].arc = 40.0;
                if seat == self.me {
                    self.sel_hand = None;
                    self.waiting_server = 0.0;
                }
                self.relayout(w);
            }
            Act::Highlight(cards) => {
                for card in cards {
                    if let Some(i) = self.spr_of(card) {
                        self.spr[i].glow_to = 1.0;
                    }
                }
            }
            Act::Capture { team, cards, mark } => {
                for (k, card) in cards.iter().enumerate() {
                    let Some(i) = self.spr_of(*card) else { continue };
                    self.table.retain(|&x| x != i);
                    if self.playing == Some(i) {
                        self.playing = None;
                    }
                    self.spr[i].glow_to = 0.0;
                    self.spr[i].delay = k as f32 * 0.05;
                    self.spr[i].arc = 60.0;
                    if Some(*card) == mark {
                        self.spr[i].zone = Zone::Mark(team);
                        self.marks[team].push(i);
                    } else {
                        self.spr[i].zone = Zone::Pile(team);
                        self.piles[team].push(i);
                    }
                }
                self.sel_table.clear();
                self.relayout(w);
            }
            Act::Banner(b) => {
                if matches!(b.kind, BannerKind::Escova(_) | BannerKind::InitialEscova(_) | BannerKind::BelloEscovado(_)) {
                    self.banners.retain(|x| !matches!(x.kind, BannerKind::SetteBello | BannerKind::YourTurn));
                }
                self.banners.push(b);
            }
            Act::Sfx(s) => c.sfx(s),
            Act::EscovaFx(team) => {
                let (x, y) = (c.g.w * 0.5, c.g.h * 0.45);
                let style = if team == self.my_team() { c.save.profile.fx } else { 0 };
                c.fx.escova(style, x, y, c.g.w, c.g.h);
                c.fx.flash(0.16, hex(0xfff2d0));
            }
            Act::BelloFx(team) => {
                let (w, h) = (c.g.w, c.g.h);
                let (x, y) = (w * 0.5, h * 0.42);
                if team == self.my_team() {
                    // the settebello's own shower (coins, red petals, its suit), the player's
                    // escova on top, and fireworks in gold
                    c.fx.escova(SETTEBELLO_FX, x, y, w, h);
                    if c.save.profile.fx != SETTEBELLO_FX {
                        c.fx.escova(c.save.profile.fx, x, y, w, h);
                    }
                    c.fx.fireworks(w, h, &[0xf6dc8c, 0xe2bd62, 0xc81e3a, 0xfff4d6]);
                    c.fx.flash(0.26, hex(0xfff0c8));
                } else {
                    c.fx.sparks(x, y, 34, GOLD, 1.2);
                    c.fx.motes(x, y, 320.0, 16, alpha(BRASS_HI, 0.5));
                    c.fx.flash(0.1, hex(0xfff0c8));
                }
                c.fx.ring(x, y, 560.0, alpha(GOLD, 0.6));
                c.fx.sparks(x, y, 30, hex(0xffe2a0), 1.5);
            }
            Act::SetteBelloFx => {
                if let Some(i) = self.spr.iter().position(|s| s.card.is_some_and(|c| c.is_settebello())) {
                    let p = self.spr[i].cur.pos;
                    c.fx.sparks(p.x, p.y, 18, GOLD, 0.7);
                    c.fx.motes(p.x, p.y, 140.0, 14, alpha(BRASS_HI, 0.6));
                    c.fx.ring(p.x, p.y, 220.0, alpha(GOLD, 0.55));
                }
            }
            Act::Shake(a) => c.fx.shake(a),
            Act::Collect => {
                let mut all: Vec<usize> = vec![];
                for h in &mut self.hands {
                    all.append(h);
                }
                all.append(&mut self.table);
                for side in 0..self.piles.len() {
                    all.append(&mut self.piles[side]);
                    all.append(&mut self.marks[side]);
                }
                if let Some(p) = self.playing.take() {
                    all.push(p);
                }
                for (k, i) in all.iter().enumerate() {
                    let s = &mut self.spr[*i];
                    s.zone = Zone::Deck;
                    s.back = self.deck_back;
                    s.delay = (k as f32 * 0.008).min(0.3);
                    s.glow_to = 0.0;
                    s.arc = 20.0;
                }
                self.deck.extend(all);
                self.relayout(w);
                // identities are unknown again once the deck is shuffled
                for &i in &self.deck {
                    self.spr[i].card = None;
                }
            }
            Act::Shuffle => {
                for (k, &i) in self.deck.iter().enumerate() {
                    let s = &mut self.spr[i];
                    s.card = None;
                    s.shake = 0.5 + (k % 5) as f32 * 0.1;
                }
            }
            Act::Summary(lines, scores, primiera) => {
                let before = self.scores;
                self.scores = scores;
                let t = self.cfg.target;
                let top = *scores.iter().max().unwrap_or(&0);
                let last = top >= t && scores.iter().filter(|&&s| s == top).count() == 1;
                self.summary = Some(Summary { lines, primiera, before, after: scores, t: 0.0, ready_sent: false, last_round: last });
                self.clock = None;
            }
            Act::Turn(p) => {
                self.prev_turn = self.turn;
                self.turn = p;
                if p == self.me && self.prev_turn != self.me {
                    c.sfx(Sfx::YourTurn);
                    self.banners.retain(|b| b.kind != BannerKind::YourTurn);
                    if self.round <= 1 && self.hands[self.me].len() == self.cfg.hand_size && self.n() == 2 && self.time < 30.0 {
                        self.banners.push(Banner { kind: BannerKind::YourTurn, t: 0.0, dur: 1.2 });
                    }
                }
                if !self.is_online() {
                    self.clock = None;
                }
            }
            Act::GameOver(winner, scores) => {
                self.game_over = Some((winner, scores));
                if self.summary.is_none() {
                    let won = winner == self.my_team();
                    let sc = self.duel(&scores);
                    self.finish(c, won, sc, false);
                }
            }
        }
    }

    /// Ends the match: records progress and opens the results screen.
    pub(super) fn finish(&mut self, c: &mut Ctx, won: bool, scores: [u32; 2], forfeit: bool) {
        if self.result.is_some() {
            return;
        }
        let mut delta = 0;
        let mut rating = c.save.online.trophies;
        if let Some(r) = self.server_result.as_ref().filter(|_| self.mode.account()) {
            delta = r.trophy_delta;
            rating = r.trophies;
        }
        self.out.won = won;
        self.out.scores = scores;
        self.out.forfeit = forfeit;
        self.out.seconds = self.time as u64;
        self.out.target = self.cfg.target;
        self.out.trophies = delta;
        if self.pausable() {
            c.drop_suspended();
        }
        // the rival gave up before the first round was over: no match to count (the server
        // pays it nothing either)
        let early = won && self.server_result.as_ref().is_some_and(|r| r.early);
        let rewards = if !self.recorded {
            self.recorded = true;
            let r = if early {
                MatchRewards { level_before: c.save.level, xp_before: c.save.xp_progress(), ..Default::default() }
            } else {
                c.save.record_match(self.mode, &self.out, c.now)
            };
            if self.mode == Mode::Tutorial {
                c.save.tutorial_done = true;
            }
            // a goal of the week's event reached: it is claimed on the menu
            for q in r.goals_done.iter().filter_map(|&i| c.save.event.goals.get(i)).cloned().collect::<Vec<_>>() {
                if let Some(k) = q.kind {
                    c.toast(crate::i18n::trf("event_goal_done", &[&k.text(q.target)]), ToastKind::Reward);
                }
            }
            self.remember_rivals(c, won);
            if self.mode.account() {
                c.save.online.trophies = rating;
            }
            // on disk at once: the paused match is already gone, and a crash or a kill in the
            // second or two a marked save waits would lose the match and what it paid
            c.save_now();
            r
        } else {
            MatchRewards::default()
        };
        c.sfx(if won { Sfx::Victory } else { Sfx::Defeat });
        if won {
            // a few petals drifting down, nothing louder
            c.fx.petals(c.g.w * 0.5, 150.0, 36, crate::data::fx_palette(0));
        }
        self.clock = None;
        self.chat_open = 0.0;
        if self.talks() && !forfeit {
            self.talk_parting(c, won);
        }
        self.result = Some(ResultView { won, scores, rewards, rating_delta: delta, rating, forfeit, t: 0.0 });
    }

    fn resume(&mut self, c: &mut Ctx, snap: escova_core::engine::Snapshot, announce: bool) {
        let online = self.is_online();
        let w = c.g.w;
        self.scores = snap.scores;
        self.round = snap.round;
        self.dealer = snap.dealer;
        self.turn = snap.turn;
        self.escovas = snap.escovas;
        self.deck_left = snap.deck_left;
        self.forgotten = snap.forgotten;
        self.summary = None;
        // rebuild all zones
        for h in &mut self.hands {
            h.clear();
        }
        self.table.clear();
        self.piles = Default::default();
        self.marks = Default::default();
        self.playing = None;
        self.deck.clear();
        let mut next = 0usize;
        fn take(next: &mut usize, zone: Zone, card: Option<Card>, spr: &mut [Spr]) -> usize {
            let i = *next;
            *next += 1;
            spr[i].zone = zone;
            spr[i].card = card;
            i
        }
        for k in 0..snap.deck_left.min(40) {
            let _ = k;
            let i = take(&mut next, Zone::Deck, None, &mut self.spr);
            self.deck.push(i);
        }
        for (p, &cnt) in snap.hand_counts.iter().enumerate() {
            for k in 0..cnt {
                let card = if p == self.me { snap.hand.get(k).copied() } else { None };
                if next < 40 {
                    let i = take(&mut next, Zone::Hand(p), card, &mut self.spr);
                    self.hands[p].push(i);
                }
            }
        }
        self.sort_hand();
        for card in &snap.table {
            if next < 40 {
                let i = take(&mut next, Zone::Table, Some(*card), &mut self.spr);
                self.table.push(i);
            }
        }
        for team in 0..self.sides() {
            for card in &snap.escova_cards[team] {
                if next < 40 {
                    let i = take(&mut next, Zone::Mark(team), Some(*card), &mut self.spr);
                    self.marks[team].push(i);
                }
            }
            let rest = snap.captured_counts[team].saturating_sub(snap.escova_cards[team].len());
            for _ in 0..rest {
                if next < 40 {
                    let i = take(&mut next, Zone::Pile(team), None, &mut self.spr);
                    self.piles[team].push(i);
                }
            }
        }
        while next < 40 {
            let i = take(&mut next, Zone::Deck, None, &mut self.spr);
            self.deck.insert(0, i);
        }
        for s in &mut self.spr {
            s.back = self.deck_back;
        }
        self.relayout(w);
        if announce {
            c.toast(tr(if online { "reconnected" } else { "match_resumed" }), ToastKind::Good);
        }
    }

    /// Shows a quick chat bubble for a seat (`id` indexes `data::CHAT`).
    pub(super) fn show_chat(&mut self, c: &mut Ctx, seat: usize, id: u16) {
        self.say(c, seat, tr(CHAT[id as usize % CHAT.len()]).to_string());
    }

    /// Shows a speech bubble with any text for a seat, now.
    pub(super) fn say(&mut self, c: &mut Ctx, seat: usize, text: String) {
        if seat >= self.n() || self.is_muted(seat) {
            return;
        }
        self.chats.retain(|e| e.seat != seat);
        self.chats.push(Bubble::new(seat, text, 0.0));
        c.sfx_vol(Sfx::ChatPop, 0.6);
    }

    /// Queues a bubble that appears after `delay` seconds (computer players).
    fn say_later(&mut self, seat: usize, text: String, delay: f32) {
        if self.mute_chat || seat >= self.n() {
            return;
        }
        self.chats.retain(|e| e.seat != seat);
        self.chats.push(Bubble::new(seat, text, -delay));
    }

    /// The Journey character at the table: a stage's (on the road, or as the day's visitor)
    /// or a secret master.
    pub(super) fn character(&self) -> Option<Character> {
        match self.mode {
            Mode::Journey(i) | Mode::Visitor(i) => Some(Character::Stage(i.min(crate::data::JOURNEY.len() - 1))),
            Mode::Hidden(h) => Some(Character::Hidden(h)),
            _ => None,
        }
    }

    /// Seats held by the Journey character (two for a pair, none outside the Journey).
    pub(super) fn character_seats(&self) -> Vec<usize> {
        if self.character().is_none() {
            return vec![];
        }
        match self.n() {
            4 => vec![(self.me + 1) % 4, (self.me + 3) % 4],
            _ => vec![(self.me + 1) % self.n()],
        }
    }

    // ───────────── playing ─────────────

    /// Whether the local player may collect a forgotten 15 right now (no hand card picked:
    /// with one, the table cards picked are a capture as usual).
    pub(super) fn sopro_offer(&self) -> Option<Card> {
        self.forgotten.filter(|_| self.turn == self.me && self.sel_hand.is_none() && self.coach.as_ref().is_none_or(|co| co.sopro()))
    }

    /// Whether the table points at a forgotten 15. Only the tutorial's lesson does: in a real
    /// match the player has to notice it on their own, so nothing on the screen (glow, hint,
    /// button) changes when there is one.
    pub(super) fn sopro_hinted(&self) -> bool {
        self.coach.as_ref().is_some_and(|co| co.sopro()) && self.sopro_offer().is_some()
    }

    /// Table cards adding up to 15 picked and no hand card: the action button offers the sopro,
    /// whether or not a 15 was really left (the button must not tell: it only reads the
    /// player's own pick, never the forgotten card).
    pub(super) fn sopro_attempt(&self) -> bool {
        self.turn == self.me
            && self.sel_hand.is_none()
            && !self.sel_table.is_empty()
            && self.sel_sum() == 15
            && self.coach.as_ref().is_none_or(|co| co.sopro())
    }

    /// The table cards picked for a sopro, when they are one: the forgotten card and cards
    /// adding up to 15 with it.
    pub(super) fn sopro_take(&self) -> Option<Vec<Card>> {
        let card = self.sopro_offer()?;
        let take: Vec<Card> = self.sel_table.iter().filter_map(|&i| self.spr[i].card).collect();
        (take.contains(&card) && take.iter().map(|c| c.value() as u32).sum::<u32>() == 15).then_some(take)
    }

    /// The value of the table cards picked.
    pub(super) fn sel_sum(&self) -> u32 {
        self.sel_table.iter().filter_map(|&i| self.spr[i].card).map(|c| c.value() as u32).sum()
    }

    /// Collects the forgotten 15 with the table cards picked.
    pub(super) fn commit_sopro(&mut self, c: &mut Ctx) {
        match self.sopro_take() {
            Some(take) => {
                if self.driver.collect(c, take).is_ok() {
                    if self.is_online() {
                        self.waiting_server = 0.001;
                    }
                    c.sfx(Sfx::CardPlace);
                    self.sel_table.clear();
                }
            }
            None => {
                c.sfx(Sfx::UiError);
                for &i in &self.sel_table {
                    self.spr[i].shake = 1.0;
                }
                c.ui.toast(tr("sopro_bad"), ToastKind::Bad);
            }
        }
    }

    pub(super) fn commit(&mut self, c: &mut Ctx) {
        let Some(h) = self.sel_hand else { return };
        let Some(card) = self.spr[h].card else { return };
        let take: Vec<Card> = self.sel_table.iter().filter_map(|&i| self.spr[i].card).collect();
        if let Some(co) = &self.coach
            && !co.allows(card, &take)
        {
            // the tutorial's lesson is another move: what it still waits for shakes
            self.coach_refuse(c, None);
            return;
        }
        match self.driver.validate(card, &take) {
            Ok(()) => {
                if self.driver.play(c, card, take.clone()).is_ok() {
                    if self.is_online() {
                        self.waiting_server = 0.001;
                        self.sent = Some(h);
                    }
                    if !take.is_empty() {
                        c.sfx(Sfx::CardPlace);
                    }
                    if let Some(co) = &mut self.coach {
                        co.played(card);
                    }
                }
            }
            Err(_) => {
                c.sfx(Sfx::UiError);
                for &i in &self.sel_table {
                    self.spr[i].shake = 1.0;
                }
                self.spr[h].shake = 1.0;
                let msg = if take.is_empty() { tr("err_bad_move").to_string() } else { crate::i18n::trf("not_fifteen", &[&15]) };
                c.ui.toast(msg, ToastKind::Bad);
            }
        }
    }
}

/// The other side with the most points (the first one on a tie).
pub(super) fn best_rival(scores: &PerSide<u32>, mine: usize, sides: usize) -> usize {
    (0..sides).filter(|&s| s != mine).max_by_key(|&s| (scores[s], std::cmp::Reverse(s))).unwrap_or(1 - mine.min(1))
}

pub(super) fn lerp_pose(a: Pose, b: Pose, t: f32) -> Pose {
    Pose { pos: a.pos.lerp(b.pos, t), rot: lerp(a.rot, b.rot, t), w: lerp(a.w, b.w, t) }
}

pub(super) fn rect_of(p: Pose) -> (Vec2, f32, f32, f32) {
    (p.pos, p.w, p.w / RATIO, p.rot)
}

/// Point inside a rotated rectangle.
pub(super) fn hit(p: Vec2, center: Vec2, w: f32, h: f32, rot: f32) -> bool {
    let d = p - center;
    let (s, c) = (-rot).sin_cos();
    let l = vec2(d.x * c - d.y * s, d.x * s + d.y * c);
    l.x.abs() <= w * 0.5 && l.y.abs() <= h * 0.5
}

pub(super) fn team_color(mine: bool) -> Color {
    if mine { TEAM_US } else { TEAM_THEM }
}

/// How long a quick chat bubble stays (seconds).
pub(super) const CHAT_LIFE: f32 = 2.6;
/// How long the "belo escovado" holds the table: the length of its fanfare.
pub(super) const BELLO_SECS: f32 = 2.9;
/// The escova effect that is the settebello's own (coins, red petals, its suit).
const SETTEBELLO_FX: u16 = 14;

/// A speech bubble next to a seat's portrait.
#[derive(Clone, Debug)]
pub(super) struct Bubble {
    pub seat: usize,
    pub text: String,
    /// Seconds shown; negative while it waits to appear.
    pub age: f32,
    /// Seconds it stays, longer for longer texts.
    pub life: f32,
}

impl Bubble {
    fn new(seat: usize, text: String, age: f32) -> Bubble {
        let life = (CHAT_LIFE + text.chars().count().saturating_sub(18) as f32 * 0.06).min(6.0);
        Bubble { seat, text, age, life }
    }
}
