//! Where match events come from: the local engine with computer players, or the server.

use escova_core::ai::Level;
use escova_core::card::{Card, Rng, Suit};
use escova_core::engine::{Event, Match, MatchConfig, Phase};
use escova_core::protocol::{ClientMsg, ErrorCode, MatchResult, RematchOffer, SeatInfo};

use crate::app::Ctx;
use crate::online::MatchMsg;
use crate::ui::ToastKind;

/// What the scene receives.
#[derive(Clone, Debug)]
pub enum In {
    Ev(Event),
    Clock(usize, u32),
    /// A quick chat phrase (index into `data::CHAT`) said by a seat.
    Chat(usize, u16),
    Seats(Vec<SeatInfo>),
    Over(MatchResult),
    Resume(Box<escova_core::engine::Snapshot>, Vec<SeatInfo>),
    /// A typed chat message from a seat (online only, already cleaned by the server).
    Said(usize, String),
    /// The rematch offer changed: who has accepted and how long it stays open.
    Rematch(RematchOffer),
    /// The rematch offer was withdrawn (someone declined, left or it timed out).
    RematchOff,
    /// A new match started from this table (an accepted rematch): the scene hands over.
    NewMatch,
    /// The server connection dropped (online only).
    Lost,
}

pub enum Driver {
    Local(Box<Local>),
    Online(OnlineDrv),
}

pub struct Local {
    pub m: Match,
    pub me: usize,
    pub levels: Vec<Level>,
    pub rng: Rng,
    out: Vec<In>,
    /// Waiting for the scene to finish animating before the next bot move.
    think: f32,
    /// Scripted opening for the tutorial: (seat, card, take).
    script: Vec<(usize, Card, Vec<Card>)>,
    pub started: bool,
    pub ready_for_next: bool,
    /// Turn timer (offline option): seconds left.
    pub clock: Option<f32>,
    pub timer: bool,
    /// Counts every change to the match (a deal or a move), so the scene knows when to keep
    /// a paused copy.
    pub moves: u32,
    /// How each computer player plays and how quickly (neutral when empty).
    pub styles: Vec<(escova_core::ai::Style, f32)>,
    /// How long the computer player whose turn it is takes over this move.
    wait: Option<f32>,
}

pub struct OnlineDrv {
    pub seat: usize,
    /// Players at this table: a match of another size is not this table's.
    pub players: usize,
    pub lost: bool,
    /// The server sent the result: the match is over, nothing to reconnect to.
    pub over: bool,
}

impl Driver {
    pub fn local(cfg: MatchConfig, me: usize, levels: Vec<Level>, seed: u64, dealer: usize, timer: bool) -> Driver {
        let m = Match::new(cfg, dealer);
        Driver::Local(Box::new(Local { m, me, levels, rng: Rng::new(seed), out: vec![], think: 0.0, script: vec![], started: false, ready_for_next: false, clock: None, timer, moves: 0, styles: vec![], wait: None }))
    }

    /// The tutorial: a stacked first deal that teaches a capture, the sette bello and an
    /// escova, then normal play against an easy opponent.
    pub fn tutorial() -> Driver {
        let cfg = MatchConfig { players: 2, target: 1, sevens: false, hand_size: 3 };
        let mut d = Local { m: Match::new(cfg, 1), me: 0, levels: vec![Level::Easy, Level::Easy], rng: Rng::new(15), out: vec![], think: 0.0, script: vec![], started: true, ready_for_next: false, clock: None, timer: false, moves: 0, styles: vec![], wait: None };
        let c = |rank: u8, suit: Suit| Card { rank, suit };
        let mut ev = d.m.start_round(&mut d.rng);
        // replace the random deal by the lesson
        let table = vec![c(2, Suit::Cups), c(4, Suit::Swords), c(7, Suit::Coins), c(6, Suit::Clubs)];
        let mine = vec![c(8, Suit::Clubs), c(2, Suit::Coins), c(5, Suit::Cups)];
        let theirs = vec![c(1, Suit::Swords), c(6, Suit::Swords), c(4, Suit::Cups)];
        let mut rest: Vec<Card> = escova_core::card::new_deck().into_iter().filter(|x| !table.contains(x) && !mine.contains(x) && !theirs.contains(x)).collect();
        d.rng.shuffle(&mut rest);
        d.m.table = table.clone();
        d.m.hands = vec![mine.clone(), theirs.clone()];
        d.m.deck = rest;
        d.m.turn = 0;
        d.m.phase = Phase::Playing;
        d.m.captured = Default::default();
        d.m.escovas = [0; 3];
        d.m.escova_cards = Default::default();
        d.m.last_capturer = None;
        d.m.stats = vec![Default::default(); 2];
        ev.retain(|e| matches!(e, Event::RoundStart { .. }));
        ev.push(Event::Deal { hands: vec![mine.iter().map(|&x| Some(x)).collect(), theirs.iter().map(|&x| Some(x)).collect()], table, deck_left: d.m.deck.len() });
        ev.push(Event::Turn { player: 0 });
        // the last one leaves a 15 on the table (4 + 6 + 5), for the lesson of the sopro
        d.script = vec![(1, c(1, Suit::Swords), vec![]), (1, c(6, Suit::Swords), vec![]), (1, c(4, Suit::Cups), vec![])];
        for e in ev {
            d.out.push(In::Ev(e.for_viewer(Some(0))));
        }
        Driver::Local(Box::new(d))
    }

    /// A paused offline match, picked up where it stopped.
    pub fn restore(s: &crate::suspend::Suspended) -> Driver {
        Driver::Local(Box::new(Local { m: s.m.clone(), me: s.me, levels: s.levels.clone(), rng: s.rng.clone(), out: vec![], think: 0.0, script: vec![], started: true, ready_for_next: false, clock: None, timer: s.timer, moves: 0, styles: vec![], wait: None }))
    }

    /// The offline match and its generator (None online).
    pub fn as_local(&self) -> Option<&Local> {
        match self {
            Driver::Local(l) => Some(l),
            Driver::Online(_) => None,
        }
    }

    pub fn as_local_mut(&mut self) -> Option<&mut Local> {
        match self {
            Driver::Local(l) => Some(l),
            Driver::Online(_) => None,
        }
    }

    pub fn online(seat: usize, players: usize) -> Driver {
        Driver::Online(OnlineDrv { seat, players, lost: false, over: false })
    }

    pub fn is_online(&self) -> bool {
        matches!(self, Driver::Online(_))
    }

    /// Collects new input. `idle` = the scene finished animating everything it received.
    pub fn poll(&mut self, c: &mut Ctx, dt: f32, idle: bool) -> Vec<In> {
        match self {
            Driver::Local(l) => l.poll(dt, idle),
            Driver::Online(o) => {
                let mut v = vec![];
                while let Some(m) = c.online.inbox.pop_front() {
                    match m {
                        MatchMsg::Game(e) => v.push(In::Ev(e)),
                        MatchMsg::Clock(p, ms) => v.push(In::Clock(p, ms)),
                        MatchMsg::Chat(s, id) => v.push(In::Chat(s, id)),
                        MatchMsg::Seats(s) => v.push(In::Seats(s)),
                        MatchMsg::Over(r) => {
                            o.over = true;
                            v.push(In::Over(r));
                        }
                        resume @ MatchMsg::Resume { .. } if !matches!(&resume, MatchMsg::Resume { seats, .. } if seats.len() == o.players) => {
                            // a match of another size (another match than this table's, or
                            // a broken server): a table of its own is built for it
                            c.online.inbox.push_front(resume);
                            v.push(In::NewMatch);
                            break;
                        }
                        MatchMsg::Resume { seat, seats, snap, clock, .. } => {
                            o.seat = seat;
                            v.push(In::Resume(snap, seats));
                            // the turn timer that was running when the connection dropped
                            if let Some(k) = clock {
                                v.push(In::Clock(k.player, k.ms));
                            }
                        }
                        MatchMsg::Said(s, text) => v.push(In::Said(s, text)),
                        MatchMsg::Rematch(r) => v.push(In::Rematch(r)),
                        MatchMsg::RematchOff => v.push(In::RematchOff),
                        start @ MatchMsg::Start { .. } => {
                            // a rematch: leave the start for the next table to pick up
                            c.online.inbox.push_front(start);
                            v.push(In::NewMatch);
                            break;
                        }
                    }
                }
                // a move the server turned down is said here, where it was made (the server
                // sends the match as it stands with it, and the table takes that at once)
                if let Some(i) = c.online.errors.iter().position(|e| *e == ErrorCode::BadMove) {
                    c.online.errors.remove(i);
                    c.toast(crate::online::error_text(ErrorCode::BadMove), ToastKind::Bad);
                }
                // the server lost the match (it restarted while the connection was down):
                // nothing more comes of it, so the table is left instead of waiting for ever
                if c.online.match_gone && !o.over {
                    c.online.match_gone = false;
                    if let Some(i) = c.online.errors.iter().position(|e| *e == ErrorCode::NotInMatch) {
                        c.online.errors.remove(i);
                    }
                    c.toast(crate::i18n::tr("match_gone"), ToastKind::Bad);
                    // (no match waits in the inbox: this goes back to the menus)
                    v.push(In::NewMatch);
                    return v;
                }
                // the connection dropped while the match runs: the reconnecting screen (with
                // its way out) until it is back; moves made meanwhile would go nowhere. The
                // results stay on screen whatever the connection does.
                if c.online.is_online() {
                    // back: a later drop is announced again
                    o.lost = false;
                }
                let lost = !c.online.is_online() && !o.over && !c.online.simulated;
                if lost && !o.lost && c.online.status != crate::online::Status::Connecting {
                    o.lost = true;
                    v.push(In::Lost);
                }
                // keep trying to reconnect while the match is running (not on its results)
                if c.online.status == crate::online::Status::Failed && !o.over {
                    c.online.in_match = true;
                }
                v
            }
        }
    }

    /// The local player plays `card` taking `take` (empty = lay it).
    pub fn play(&mut self, c: &mut Ctx, card: Card, take: Vec<Card>) -> Result<(), escova_core::engine::PlayError> {
        match self {
            Driver::Local(l) => {
                let ev = l.m.play(l.me, card, &take, false)?;
                l.push(ev);
                l.clock = None;
                Ok(())
            }
            Driver::Online(_) => {
                c.online.send(ClientMsg::Play { card, take });
                Ok(())
            }
        }
    }

    /// The sopro: the local player collects the 15 the previous player left on the table.
    pub fn collect(&mut self, c: &mut Ctx, take: Vec<Card>) -> Result<(), escova_core::engine::PlayError> {
        match self {
            Driver::Local(l) => {
                let ev = l.m.collect(l.me, &take)?;
                l.push(ev);
                Ok(())
            }
            Driver::Online(_) => {
                c.online.send(ClientMsg::Collect { take });
                Ok(())
            }
        }
    }

    /// Validates a move locally (online: with the scene's own view of the table).
    pub fn validate(&self, card: Card, take: &[Card]) -> Result<(), escova_core::engine::PlayError> {
        match self {
            Driver::Local(l) => l.m.validate(l.me, card, take),
            Driver::Online(_) => {
                if take.is_empty() || escova_core::rules::is_valid_capture(card, take) {
                    Ok(())
                } else {
                    Err(escova_core::engine::PlayError::BadSum)
                }
            }
        }
    }

    /// The round summary was dismissed.
    pub fn ready(&mut self, c: &mut Ctx) {
        match self {
            Driver::Local(l) => l.ready_for_next = true,
            Driver::Online(_) => c.online.send(ClientMsg::Ready),
        }
    }

    /// Sends a quick chat phrase to the other players (online only).
    pub fn chat(&mut self, c: &mut Ctx, id: u16) {
        if let Driver::Online(_) = self {
            c.online.send(ClientMsg::Chat { id });
        }
    }

    /// Sends a reaction to the other players (online only).
    pub fn react(&mut self, c: &mut Ctx, r: char) {
        if let Driver::Online(_) = self {
            c.online.react(r);
        }
    }

    /// Accepts or declines the rematch offer (online only).
    pub fn rematch(&mut self, c: &mut Ctx, accept: bool) {
        if let Driver::Online(_) = self {
            c.online.rematch(accept);
        }
    }

    pub fn forfeit(&mut self, c: &mut Ctx) {
        if let Driver::Online(_) = self {
            c.online.forfeit();
        }
    }

    /// Offline timer: seconds left for the local player.
    pub fn local_clock(&self) -> Option<f32> {
        match self {
            Driver::Local(l) => l.clock,
            _ => None,
        }
    }
}

/// How long a computer player takes over a move, like a person would: the last card of a
/// hand goes down at once, a table with many ways to take makes them think, and now and
/// then they stop to weigh it a little longer. Derived from the match, not from its random
/// numbers, so the deal stays the same with a fixed seed.
fn think_time(m: &Match, p: usize, level: Level, tempo: f32, moves: u32) -> f32 {
    let hand = m.hands.get(p).map(Vec::as_slice).unwrap_or(&[]);
    let ways: usize = hand.iter().map(|&c| escova_core::rules::find_captures(c, &m.table).len()).sum();
    // a stable pseudo-random number in 0..1 for this move
    let h = (moves.wrapping_mul(0x9E37_79B9) ^ (p as u32).wrapping_mul(0x85EB_CA6B)).wrapping_mul(0xC2B2_AE35);
    let r = (h >> 8) as f32 / (1u32 << 24) as f32;
    let mut t = 0.45 + level.index() as f32 * 0.08 + r * 0.35;
    if hand.len() <= 1 {
        // nothing to choose
        t *= 0.6;
    } else {
        t += ways.min(6) as f32 * 0.1;
        // a long look at a busy table, once in a while
        if ways >= 3 && r > 0.85 {
            t += 0.7;
        }
    }
    (t * tempo).clamp(0.3, 2.4)
}

impl Local {
    /// Events of a move already applied to the match that the scene has not seen yet.
    pub fn pending(&self) -> bool {
        !self.out.is_empty()
    }

    fn push(&mut self, ev: Vec<Event>) {
        self.moves += 1;
        for e in ev {
            self.out.push(In::Ev(e.for_viewer(Some(self.me))));
        }
    }

    fn poll(&mut self, dt: f32, idle: bool) -> Vec<In> {
        if !self.started {
            self.started = true;
            let ev = self.m.start_round(&mut self.rng);
            self.push(ev);
            return std::mem::take(&mut self.out);
        }
        if !self.out.is_empty() {
            return std::mem::take(&mut self.out);
        }
        if !idle {
            self.think = 0.0;
            self.wait = None;
            return vec![];
        }
        match self.m.phase {
            Phase::Playing => {
                let p = self.m.turn;
                if p == self.me && !crate::debug::autoplay() {
                    if self.timer {
                        let left = self.clock.get_or_insert(escova_core::protocol::TURN_SECONDS as f32);
                        *left -= dt;
                        if *left <= 0.0 {
                            self.clock = None;
                            let (card, take) = self.m.timeout_move(&mut self.rng);
                            if let Ok(ev) = self.m.play(p, card, &take, true) {
                                self.push(ev);
                            }
                        }
                    }
                    return std::mem::take(&mut self.out);
                }
                self.think += dt;
                let level = self.levels.get(p).copied().unwrap_or(Level::Medium);
                let (style, tempo) = self.styles.get(p).copied().unwrap_or((escova_core::ai::Style::NEUTRAL, 1.0));
                let wait = *self.wait.get_or_insert_with(|| think_time(&self.m, p, level, tempo, self.moves));
                if self.think >= wait {
                    self.think = 0.0;
                    self.wait = None;
                    // the sopro first; the card is played on the next thought (the tutorial's
                    // scripted rival plays its lines only)
                    if self.script.is_empty()
                        && let Some(take) = self.m.ai_collect(level, &mut self.rng)
                        && let Ok(ev) = self.m.collect(p, &take)
                    {
                        self.push(ev);
                        return std::mem::take(&mut self.out);
                    }
                    let mv = if let Some(i) = self.script.iter().position(|s| s.0 == p) {
                        let (_, card, take) = self.script.remove(i);
                        (card, take)
                    } else if let Some(card) = crate::debug::forgetful().then(|| self.m.hands[p].iter().copied().find(|&k| !escova_core::rules::find_captures(k, &self.m.table).is_empty())).flatten() {
                        (card, vec![])
                    } else {
                        self.m.ai_move_styled(level, &style, &mut self.rng)
                    };
                    if let Ok(ev) = self.m.play(p, mv.0, &mv.1, false) {
                        self.push(ev);
                    }
                }
            }
            Phase::RoundOver if self.ready_for_next => {
                self.ready_for_next = false;
                let ev = self.m.start_round(&mut self.rng);
                self.push(ev);
            }
            _ => {}
        }
        std::mem::take(&mut self.out)
    }
}
