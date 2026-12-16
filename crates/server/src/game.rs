//! Match runtime: seats, the turn clock with an animation grace, bots, reconnects,
//! forfeits and results (trophies, statistics).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use axum::extract::ws::Message;
use escova_core::ai::Level;
use escova_core::card::{Card, Rng};
use escova_core::engine::{Event, Match, MatchConfig, Phase, PlayError};
use escova_core::protocol::{Clock, ErrorCode, MatchKind, MatchResult, SeatInfo, ServerMsg};
use escova_core::ranking::{apply_delta, trophy_delta};
use escova_core::rules::{side_of, sides};

use crate::friends::remember;
use crate::state::{Activity, ConnId, State, encode};
use crate::store::Account;

/// Level of the AI that takes over the seat of a player who forfeited a Duo/Friendly match.
const TAKEOVER_LEVEL: Level = Level::Hard;
/// Largest `take` list worth validating (the table never holds more cards than the deck).
const MAX_TAKE: usize = 40;

pub struct GSeat {
    pub info: SeatInfo,
    /// The human seated here, while attached (cleared when they forfeit and a bot takes over).
    pub token: Option<String>,
    /// `Some` = the AI plays this seat (a bot, or a human who forfeited).
    pub level: Option<Level>,
    /// Ready for the next round.
    pub ready: bool,
    pub last_chat: Option<Instant>,
    /// Since when the human seated here is disconnected.
    pub gone_since: Option<Instant>,
}

impl GSeat {
    pub fn bot(mut info: SeatInfo, level: Level) -> GSeat {
        info.bot = true;
        info.connected = true;
        GSeat {
            info,
            token: None,
            level: Some(level),
            ready: true,
            last_chat: None,
            gone_since: None,
        }
    }
}

pub struct Game {
    pub id: u64,
    pub kind: MatchKind,
    pub m: Match,
    pub rng: Rng,
    pub seats: Vec<GSeat>,
    /// Room code of a friendly match.
    pub room: Option<String>,
    /// Trophies and bot flags when the match started (used for the trophy change).
    start_trophies: Vec<i32>,
    pub(crate) start_bots: Vec<bool>,
    /// The human seated at each seat when the match started (they stay here when a bot
    /// takes their seat over): whom each of them met, for their lists of players met.
    humans: Vec<Option<String>>,
    /// The human whose turn it is must move before this instant.
    deadline: Option<Instant>,
    /// The AI moves at this instant.
    bot_at: Option<Instant>,
    /// The next round starts at this instant unless everybody is ready earlier.
    round_at: Option<Instant>,
    /// When the match is over: the instant its last moves are done animating on the clients.
    pub(crate) over_at: Option<Instant>,
    /// Since when no attached human is connected.
    empty_since: Option<Instant>,
    /// Rematches played in a row before this match by the same players.
    pub rematch_round: u32,
    /// Start of the Arena event an Arena match counts for.
    pub arena_event: u64,
}

impl Game {
    /// One against one outside a room (ranked, Arena, a friendly match by invitation): a
    /// player who leaves loses at once, no bot plays on in their place.
    fn duel(&self) -> bool {
        matches!(self.kind, MatchKind::Ranked | MatchKind::Arena) || (self.kind == MatchKind::Friendly && self.room.is_none())
    }

    pub fn seat_of(&self, token: &str) -> Option<usize> {
        self.seats
            .iter()
            .position(|s| s.token.as_deref() == Some(token))
    }

    /// The other humans who sat down to this match with the player at `seat`, and whether
    /// each played on that player's side.
    fn met(&self, seat: usize) -> Vec<(String, bool)> {
        let n = self.humans.len();
        self.humans
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != seat)
            .filter_map(|(i, t)| Some((t.clone()?, side_of(i, n) == side_of(seat, n))))
            .collect()
    }

    fn attached(&self) -> impl Iterator<Item = (usize, &String)> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.token.as_ref().map(|t| (i, t)))
    }
}

/// Approximate time (ms) the client needs to animate `evs`, so the turn clock and the bots
/// wait for the animations before counting.
pub fn anim_ms(evs: &[Event], players: usize) -> u64 {
    let mut ms = 600u64;
    for e in evs {
        ms += match e {
            Event::RoundStart { .. } => 900,
            Event::Deal { hands, table, .. } => {
                let n = hands.iter().map(|h| h.len()).sum::<usize>() + table.len();
                let step = if n > 12 + players { 50 } else { 90 };
                n as u64 * step + 500
            }
            Event::InitialEscova { .. } => 2000,
            Event::Play { taken, escova, .. } => {
                if *escova {
                    2400
                } else if taken.is_empty() {
                    600
                } else {
                    1700
                }
            }
            Event::Collect { escova, .. } => {
                if *escova {
                    2400
                } else {
                    1700
                }
            }
            Event::Leftovers { .. } => 1200,
            _ => 0,
        };
    }
    ms
}

/// Updates wins/losses/streaks/escovas after a match.
fn record(acc: &mut Account, won: bool, escovas: u32) {
    let p = &mut acc.profile;
    acc.games += 1;
    p.escovas += escovas;
    if won {
        p.wins += 1;
        p.streak += 1;
        p.best_streak = p.best_streak.max(p.streak);
    } else {
        p.losses += 1;
        p.streak = 0;
    }
}

impl State {
    pub fn human_info(&self, token: &str) -> SeatInfo {
        let p = self
            .accounts
            .get(token)
            .map(|a| a.profile.clone())
            .unwrap_or_default();
        SeatInfo {
            name: p.name,
            country: p.country,
            look: p.look,
            trophies: p.trophies,
            bot: false,
            connected: self.is_online(token),
        }
    }

    pub fn human_seat(&self, token: &str) -> GSeat {
        GSeat {
            info: self.human_info(token),
            token: Some(token.to_string()),
            level: None,
            ready: false,
            last_chat: None,
            gone_since: None,
        }
    }

    fn grace(&self, evs: &[Event], players: usize) -> Duration {
        Duration::from_millis(
            (anim_ms(evs, players) as f64 * self.cfg.anim_scale.max(0.0) as f64) as u64,
        )
    }

    /// Seats as the clients see them (connection state is live).
    fn seat_infos(&self, g: &Game) -> Vec<SeatInfo> {
        g.seats
            .iter()
            .map(|s| {
                let mut info = s.info.clone();
                info.connected = s.token.as_deref().is_none_or(|t| self.is_online(t));
                info
            })
            .collect()
    }

    /// Live connections of the humans attached to a match: (seat, connection).
    fn game_targets(&self, g: &Game) -> Vec<(usize, ConnId)> {
        g.attached()
            .filter_map(|(i, t)| self.sessions.get(t).map(|&c| (i, c)))
            .collect()
    }

    fn game_broadcast(&mut self, g: &Game, msg: &ServerMsg) {
        let m = encode(msg);
        for (_, cid) in self.game_targets(g) {
            self.send_raw(cid, m.clone());
        }
    }

    /// Streams engine events, each filtered for the receiving seat.
    fn game_events(&mut self, g: &Game, evs: &[Event]) {
        let targets = self.game_targets(g);
        for e in evs {
            if matches!(e, Event::Deal { .. }) {
                for &(seat, cid) in &targets {
                    self.send(
                        cid,
                        &ServerMsg::Game {
                            ev: e.for_viewer(Some(seat)),
                        },
                    );
                }
            } else {
                let m: Message = encode(&ServerMsg::Game { ev: e.clone() });
                for &(_, cid) in &targets {
                    self.send_raw(cid, m.clone());
                }
            }
        }
    }

    /// Creates a match, announces it and deals the first round.
    pub fn start_game(
        &mut self,
        kind: MatchKind,
        cfg: MatchConfig,
        seats: Vec<GSeat>,
        room: Option<String>,
    ) -> u64 {
        let cfg = cfg.sanitized();
        let id = self.next_game;
        self.next_game += 1;
        if seats.len() != cfg.players {
            // never expected; refusing keeps every later `seats[turn]` in bounds
            tracing::error!(
                seats = seats.len(),
                players = cfg.players,
                "match not started: wrong number of seats"
            );
            for t in seats.iter().filter_map(|s| s.token.as_ref()) {
                self.activity.remove(t);
                self.send_to(t, &crate::state::error(ErrorCode::Internal));
            }
            return id;
        }
        let mut rng = Rng::new(crate::state::secure_seed());
        let dealer = rng.below(cfg.players);
        let mut g = Game {
            id,
            kind,
            m: Match::new(cfg, dealer),
            rng,
            start_trophies: seats.iter().map(|s| s.info.trophies).collect(),
            start_bots: seats.iter().map(|s| s.level.is_some()).collect(),
            humans: seats.iter().map(|s| s.token.clone()).collect(),
            seats,
            room,
            deadline: None,
            bot_at: None,
            round_at: None,
            over_at: None,
            empty_since: None,
            rematch_round: 0,
            arena_event: if kind == MatchKind::Arena { escova_core::protocol::arena_event(self.arena_now()).0 } else { 0 },
        };
        let names: Vec<String> = g
            .seats
            .iter()
            .map(|s| {
                format!(
                    "{}{}",
                    s.info.name,
                    if s.level.is_some() { " (bot)" } else { "" }
                )
            })
            .collect();
        tracing::info!(id, ?kind, players = ?names, "match start");
        let tokens: Vec<String> = g.attached().map(|(_, t)| t.clone()).collect();
        for t in tokens {
            self.activity.insert(t, Activity::Match(id));
        }
        let seats = self.seat_infos(&g);
        for (seat, cid) in self.game_targets(&g) {
            self.send(
                cid,
                &ServerMsg::MatchStart {
                    kind,
                    cfg,
                    seat,
                    seats: seats.clone(),
                },
            );
        }
        let evs = g.m.start_round(&mut g.rng);
        self.game_events(&g, &evs);
        let grace = self.grace(&evs, cfg.players);
        self.schedule(&mut g, grace);
        self.games.insert(id, g);
        id
    }

    /// Arms the timer for whatever comes next, `grace` after now (client animations).
    fn schedule(&mut self, g: &mut Game, grace: Duration) {
        g.deadline = None;
        g.bot_at = None;
        g.round_at = None;
        let now = Instant::now();
        match g.m.phase {
            Phase::Playing => {
                let p = g.m.turn;
                if g.seats[p].level.is_some() {
                    let (lo, hi) = self.cfg.bot_think;
                    let think = lo + hi.saturating_sub(lo).mul_f32(g.rng.unit());
                    g.bot_at = Some(now + grace + think);
                } else {
                    g.deadline = Some(now + grace + self.cfg.turn_time);
                    let ms = self.cfg.turn_time.as_millis().min(u32::MAX as u128) as u32;
                    self.game_broadcast(g, &ServerMsg::Clock { player: p, ms });
                }
            }
            Phase::RoundOver => g.round_at = Some(now + grace + self.cfg.round_ready_timeout),
            Phase::GameOver => g.over_at = Some(now + grace),
            Phase::WaitingStart => {}
        }
    }

    /// Applies a move, streams the events and schedules what comes next.
    fn apply_play(
        &mut self,
        g: &mut Game,
        seat: usize,
        card: Card,
        take: &[Card],
        auto: bool,
    ) -> Result<(), PlayError> {
        let evs = g.m.play(seat, card, take, auto)?;
        self.game_events(g, &evs);
        let grace = self.grace(&evs, g.m.n());
        self.schedule(g, grace);
        Ok(())
    }

    /// Moves for the AI or for a human whose time ran out.
    fn auto_play(&mut self, g: &mut Game, level: Level, timeout: bool) {
        let p = g.m.turn;
        // the sopro first: a bot collects the 15 the previous player left behind (a human
        // whose time ran out does not get it collected for them)
        if !timeout
            && let Some(take) = g.m.ai_collect(level, &mut g.rng)
            && let Ok(evs) = g.m.collect(p, &take)
        {
            self.game_events(g, &evs);
            // its own turn, after the animation, plays the card
            let grace = self.grace(&evs, g.m.n());
            self.schedule(g, grace);
            return;
        }
        let (card, take) = if timeout {
            g.m.timeout_move(&mut g.rng)
        } else {
            g.m.ai_move(level, &mut g.rng)
        };
        if self.apply_play(g, p, card, &take, timeout).is_err() {
            // never expected; laying any card is always legal
            tracing::error!(
                id = g.id,
                "AI produced an illegal move; laying a card instead"
            );
            if let Some(&c) = g.m.hands[p].first() {
                let _ = self.apply_play(g, p, c, &[], timeout);
            }
        }
    }

    fn next_round(&mut self, g: &mut Game) {
        // a fresh secret seed per round: the cards seen in one round reveal nothing of the next
        g.rng = Rng::new(crate::state::secure_seed());
        let evs = g.m.start_round(&mut g.rng);
        for s in &mut g.seats {
            s.ready = s.level.is_some();
        }
        self.game_events(g, &evs);
        let grace = self.grace(&evs, g.m.n());
        self.schedule(g, grace);
    }

    /// Every connected human of the match sent `Ready`.
    fn all_ready(&self, g: &Game) -> bool {
        g.seats
            .iter()
            .all(|s| s.ready || s.token.as_deref().is_none_or(|t| !self.is_online(t)))
    }

    pub fn tick_games(&mut self, now: Instant) {
        let ids: Vec<u64> = self.games.keys().copied().collect();
        for id in ids {
            let Some(mut g) = self.games.remove(&id) else {
                continue;
            };
            let attached: Vec<(usize, String)> =
                g.attached().map(|(i, t)| (i, t.clone())).collect();
            if attached.is_empty() {
                self.end_silently(g);
                continue;
            }
            let mut any_online = false;
            for (seat, token) in &attached {
                let s = &mut g.seats[*seat];
                if self.is_online(token) {
                    s.gone_since = None;
                    any_online = true;
                } else if s.gone_since.is_none() {
                    s.gone_since = Some(now);
                }
            }
            // 1v1 rage-quit (ranked, Arena): gone too long while the opponent stays (or against a bot)
            if g.duel() && (any_online || attached.len() == 1) {
                let quitter = attached.iter().map(|(i, _)| *i).find(|&i| {
                    g.seats[i]
                        .gone_since
                        .is_some_and(|t| now.duration_since(t) >= self.cfg.abandon_after)
                });
                if let Some(seat) = quitter {
                    tracing::info!(id, seat, "ranked match abandoned, counted as a forfeit");
                    self.finish_game(g, Some(seat));
                    continue;
                }
            }
            // pairs, trios and rooms: a player gone for good while the others play on is
            // replaced by a bot (and loses), instead of making everyone wait out every turn
            if !g.duel() && any_online {
                let gone: Vec<String> = attached
                    .iter()
                    .filter(|(i, _)| {
                        g.seats[*i]
                            .gone_since
                            .is_some_and(|t| now.duration_since(t) >= self.cfg.abandon_after * 3)
                    })
                    .map(|(_, t)| t.clone())
                    .collect();
                if !gone.is_empty() {
                    tracing::info!(id, players = gone.len(), "gone for good, a bot takes over");
                    self.games.insert(id, g);
                    for token in gone {
                        self.game_forfeit(&token);
                    }
                    continue;
                }
            }
            if any_online {
                g.empty_since = None;
            } else {
                let since = *g.empty_since.get_or_insert(now);
                if now.duration_since(since) >= self.cfg.abandon_after {
                    // ranked and Arena: whoever left first, well before the other, forfeits
                    // (both leaving does not let a rage-quit go unrecorded)
                    if g.duel() {
                        let mut left: Vec<(Instant, usize)> = attached
                            .iter()
                            .filter_map(|(i, _)| g.seats[*i].gone_since.map(|t| (t, *i)))
                            .collect();
                        left.sort();
                        let first = match left.as_slice() {
                            [(t0, s), (t1, _), ..] if t1.duration_since(*t0) >= Duration::from_secs(15) => Some(*s),
                            _ => None,
                        };
                        if let Some(seat) = first.filter(|&s| {
                            g.seats[s].gone_since.is_some_and(|t| now.duration_since(t) >= self.cfg.abandon_after)
                        }) {
                            tracing::info!(id, seat, "ranked match left by both, the first to go forfeits");
                            self.finish_game(g, Some(seat));
                            continue;
                        }
                    }
                    tracing::info!(id, "match abandoned by every human");
                    self.end_silently(g);
                    continue;
                }
            }
            match g.m.phase {
                Phase::Playing => {
                    let p = g.m.turn;
                    match g.seats[p].level {
                        Some(level) if g.bot_at.is_some_and(|t| now >= t) => {
                            self.auto_play(&mut g, level, false)
                        }
                        None if g.deadline.is_some_and(|t| now >= t) => {
                            self.auto_play(&mut g, Level::Medium, true)
                        }
                        _ => {}
                    }
                    if g.m.phase == Phase::Playing && g.bot_at.is_none() && g.deadline.is_none() {
                        self.schedule(&mut g, Duration::ZERO);
                    }
                }
                Phase::RoundOver => {
                    if self.all_ready(&g) || g.round_at.is_none_or(|t| now >= t) {
                        self.next_round(&mut g);
                    }
                }
                Phase::WaitingStart | Phase::GameOver => {}
            }
            if g.m.phase == Phase::GameOver {
                self.finish_game(g, None);
            } else {
                self.games.insert(id, g);
            }
        }
    }

    /// The match of a player, removed from the map (callers put it back).
    fn take_game(&mut self, token: &str) -> Option<(Game, usize)> {
        let Some(Activity::Match(id)) = self.activity.get(token).cloned() else {
            self.fail(token, ErrorCode::NotInMatch);
            return None;
        };
        let Some(g) = self.games.remove(&id) else {
            self.activity.remove(token);
            self.fail(token, ErrorCode::NotInMatch);
            return None;
        };
        match g.seat_of(token) {
            Some(seat) => Some((g, seat)),
            None => {
                self.games.insert(id, g);
                self.activity.remove(token);
                self.fail(token, ErrorCode::NotInMatch);
                None
            }
        }
    }

    pub fn game_play(&mut self, token: &str, card: Card, take: Vec<Card>) {
        let Some((mut g, seat)) = self.take_game(token) else {
            return;
        };
        let id = g.id;
        let bad = take.len() > MAX_TAKE || self.apply_play(&mut g, seat, card, &take, false).is_err();
        if g.m.phase == Phase::GameOver {
            self.finish_game(g, None);
        } else {
            self.games.insert(g.id, g);
        }
        if bad {
            self.refused_move(token, id);
        }
    }

    /// A move the server turned down: the player's table no longer shows the match as it is
    /// (a move sent as the turn's clock ran out, a desync). Besides the error, the match as it
    /// stands goes to them at once, as on a reconnect, so the table recovers without waiting.
    fn refused_move(&mut self, token: &str, id: u64) {
        self.fail(token, ErrorCode::BadMove);
        if let Some(&cid) = self.sessions.get(token) {
            self.game_resume(cid, token, id, false);
        }
    }

    /// The sopro: collects the 15 the previous player left on the table. The turn and its
    /// clock go on: the player still has a card to play.
    pub fn game_collect(&mut self, token: &str, take: Vec<Card>) {
        let Some((mut g, seat)) = self.take_game(token) else {
            return;
        };
        let id = g.id;
        let bad = match (take.len() <= MAX_TAKE).then(|| g.m.collect(seat, &take)) {
            Some(Ok(evs)) => {
                self.game_events(&g, &evs);
                false
            }
            _ => true,
        };
        self.games.insert(id, g);
        if bad {
            self.refused_move(token, id);
        }
    }

    pub fn game_ready(&mut self, token: &str, id: u64) {
        let Some(mut g) = self.games.remove(&id) else {
            return;
        };
        if g.m.phase == Phase::RoundOver
            && let Some(seat) = g.seat_of(token)
        {
            g.seats[seat].ready = true;
            if self.all_ready(&g) {
                self.next_round(&mut g);
            }
        }
        self.games.insert(id, g);
    }

    pub fn game_chat(&mut self, token: &str, id: u16) {
        if id >= 16 {
            return;
        }
        self.relay_chat(token, ServerMsg::Chat { seat: 0, id });
    }

    /// A reaction (one of the picker's emoji), relayed like a quick phrase. Anything else
    /// (the typed messages of older versions) goes nowhere: the table has no free chat.
    pub fn game_say(&mut self, token: &str, text: &str) {
        if let Some(r) = escova_core::protocol::reaction(text) {
            self.relay_chat(token, ServerMsg::Said { seat: 0, text: r.to_string() });
        }
    }

    /// Sends a chat message (its `seat` filled in) from `token` to the other humans of
    /// their match, at most one every `chat_interval` per player.
    fn relay_chat(&mut self, token: &str, mut msg: ServerMsg) {
        let Some(Activity::Match(gid)) = self.activity.get(token).cloned() else {
            return self.fail(token, ErrorCode::NotInMatch);
        };
        let now = Instant::now();
        let interval = self.cfg.chat_interval;
        let Some(g) = self.games.get_mut(&gid) else {
            return;
        };
        let Some(seat) = g.seat_of(token) else { return };
        if g.seats[seat]
            .last_chat
            .is_some_and(|t| now.duration_since(t) < interval)
        {
            return;
        }
        g.seats[seat].last_chat = Some(now);
        let Some(g) = self.games.get(&gid) else {
            return;
        };
        let targets: Vec<ConnId> = self
            .game_targets(g)
            .into_iter()
            .filter(|&(s, _)| s != seat)
            .map(|(_, c)| c)
            .collect();
        match &mut msg {
            ServerMsg::Chat { seat: s, .. } | ServerMsg::Said { seat: s, .. } => *s = seat,
            _ => return,
        }
        let m = encode(&msg);
        for cid in targets {
            self.send_raw(cid, m.clone());
        }
    }

    /// Ranked: the forfeiter loses at once. Duo/Friendly: a bot takes the seat, the
    /// forfeiter gets a loss and leaves (also the room).
    pub fn game_forfeit(&mut self, token: &str) {
        let Some((mut g, seat)) = self.take_game(token) else {
            return;
        };
        if g.duel() {
            tracing::info!(id = g.id, seat, kind = ?g.kind, "1v1 forfeit");
            self.finish_game(g, Some(seat));
            return;
        }
        let s = &mut g.seats[seat];
        s.token = None;
        s.level = Some(TAKEOVER_LEVEL);
        s.info.bot = true;
        s.info.connected = true;
        s.ready = true;
        let escovas = g.m.stats[seat].escovas;
        let met = g.met(seat);
        let result = self.accounts.get_mut(token).map(|acc| {
            record(acc, false, escovas);
            remember(acc, &met, g.kind, false);
            (
                MatchResult {
                    // the side ahead among the others (with three, not just the next seat)
                    winner_team: {
                        let (mine, n) = (side_of(seat, g.seats.len()), sides(g.seats.len()));
                        (0..n)
                            .filter(|&s| s != mine)
                            .max_by_key(|&s| (g.m.scores[s], std::cmp::Reverse(s)))
                            .unwrap_or((mine + 1) % n)
                    },
                    scores: g.m.scores,
                    trophy_delta: 0,
                    trophies: acc.profile.trophies,
                    forfeit: true,
                    arena: None,
                    early: false,
                },
                acc.profile.clone(),
            )
        });
        self.mark_dirty(token);
        self.activity.remove(token);
        if let Some((result, me)) = result {
            if self.is_online(token) {
                self.send_to(token, &ServerMsg::MatchOver { result });
                self.send_to(token, &ServerMsg::Me { me });
            } else {
                // replaced while away: they learn it when they come back
                self.unseen_results.insert(token.to_string(), (Instant::now(), result));
            }
        }
        if g.room.is_some() {
            self.send_to(token, &ServerMsg::RoomLeft);
        }
        tracing::info!(id = g.id, seat, "forfeit, a bot takes over");
        if g.attached().next().is_none() {
            self.end_silently(g);
            return;
        }
        let seats = self.seat_infos(&g);
        self.game_broadcast(&g, &ServerMsg::Seats { seats });
        if g.m.phase == Phase::Playing && g.m.turn == seat {
            self.schedule(&mut g, Duration::ZERO);
        }
        self.games.insert(g.id, g);
    }

    /// Someone of the match connected or disconnected.
    pub fn game_seats_changed(&mut self, id: u64) {
        let Some(g) = self.games.get(&id) else { return };
        let seats = self.seat_infos(g);
        let m = encode(&ServerMsg::Seats { seats });
        for (_, cid) in self.game_targets(g) {
            self.send_raw(cid, m.clone());
        }
    }

    /// Reconnect: the full state of the match for this player, then live events again.
    pub fn game_resume(&mut self, cid: ConnId, token: &str, id: u64, announce: bool) {
        let msg = match self.games.get(&id) {
            Some(g) => match g.seat_of(token) {
                Some(seat) => {
                    let now = Instant::now();
                    let turn_ms = self.cfg.turn_time.as_millis() as u64;
                    let clock = match (g.m.phase, g.deadline) {
                        (Phase::Playing, Some(dl)) => {
                            let left = dl.saturating_duration_since(now).as_millis() as u64;
                            Some(Clock {
                                player: g.m.turn,
                                ms: left.min(turn_ms) as u32,
                            })
                        }
                        _ => None,
                    };
                    Some(ServerMsg::Resume {
                        kind: g.kind,
                        cfg: g.m.cfg,
                        seat,
                        seats: self.seat_infos(g),
                        snap: g.m.snapshot(Some(seat)),
                        clock,
                    })
                }
                None => None,
            },
            None => None,
        };
        match msg {
            Some(m) => {
                self.send(cid, &m);
                if announce {
                    self.game_seats_changed(id);
                }
            }
            None => {
                self.activity.remove(token);
            }
        }
    }

    /// Results for everyone still attached. `forfeiter` = ranked forfeit (that seat loses).
    /// Players who are offline get their result when they log in again.
    fn finish_game(&mut self, g: Game, forfeiter: Option<usize>) {
        let n = g.seats.len();
        let winner = match forfeiter {
            Some(f) => (side_of(f, n) + 1) % sides(n),
            None => g.m.winner().unwrap_or(0),
        };
        let ranked = g.kind == MatchKind::Ranked;
        let team_avg = |team: usize| {
            let v: Vec<i32> = (0..n)
                .filter(|&i| side_of(i, n) == team)
                .map(|i| g.start_trophies[i])
                .collect();
            v.iter().sum::<i32>() / v.len().max(1) as i32
        };
        let team_has_bot = |team: usize| (0..n).any(|i| side_of(i, n) == team && g.start_bots[i]);
        // A forfeit before the first round is over pays the winner nothing (trophies, Arena
        // points): two accounts cannot farm each other by queueing together and quitting at
        // once. The forfeiter still loses as usual.
        let early = forfeiter.is_some() && g.m.round_history.is_empty();
        let mut seated = HashSet::new();
        let mut log = Vec::new();
        for (seat, s) in g.seats.iter().enumerate() {
            let Some(token) = s.token.clone() else {
                continue;
            };
            seated.insert(token.clone());
            let team = side_of(seat, n);
            let won = team == winner;
            let Some(acc) = self.accounts.get_mut(&token) else {
                continue;
            };
            record(acc, won, g.m.stats[seat].escovas);
            remember(acc, &g.met(seat), g.kind, won);
            let mut delta = 0;
            if ranked && !(won && early) {
                acc.ranked_games += 1;
                let p = &mut acc.profile;
                let d = trophy_delta(p.trophies, team_avg(1 - team), won, team_has_bot(1 - team));
                let t = apply_delta(p.trophies, p.best_trophies, d);
                delta = t - p.trophies;
                p.trophies = t;
                p.best_trophies = p.best_trophies.max(t);
            }
            let trophies = acc.profile.trophies;
            let arena = if g.kind == MatchKind::Arena && !(won && early) {
                self.arena_record(&token, g.arena_event, won, team_has_bot(1 - team))
            } else {
                None
            };
            let result = MatchResult {
                winner_team: winner,
                scores: g.m.scores,
                trophy_delta: delta,
                trophies,
                forfeit: forfeiter.is_some(),
                arena,
                early,
            };
            let Some(acc) = self.accounts.get(&token) else {
                continue;
            };
            let me = acc.profile.clone();
            log.push(format!(
                "{} {}{:+}",
                me.name,
                if won { "won" } else { "lost" },
                delta
            ));
            self.mark_dirty(&token);
            if self.activity.get(&token) == Some(&Activity::Match(g.id)) {
                self.activity.remove(&token);
            }
            if self.is_online(&token) {
                self.send_to(&token, &ServerMsg::MatchOver { result });
                self.send_to(&token, &ServerMsg::Me { me });
            } else {
                self.unseen_results.insert(token, (Instant::now(), result));
            }
        }
        tracing::info!(id = g.id, kind = ?g.kind, scores = ?g.m.scores, forfeit = forfeiter.is_some(), results = ?log, "match over");
        if let Some(code) = &g.room {
            self.room_after_game(code, g.id, &seated);
        } else if forfeiter.is_none() && g.kind != MatchKind::Arena {
            // in the Arena the next match is against someone new
            self.offer_rematch(&g);
        }
    }

    /// Ends a match without results (every human left or stayed away too long).
    fn end_silently(&mut self, g: Game) {
        let tokens: Vec<String> = g.attached().map(|(_, t)| t.clone()).collect();
        for t in &tokens {
            if self.activity.get(t) == Some(&Activity::Match(g.id)) {
                self.activity.remove(t);
            }
        }
        if let Some(code) = &g.room {
            // nobody is connected, so the lobby keeps no human and is deleted
            self.room_after_game(code, g.id, &HashSet::new());
        }
        tracing::info!(id = g.id, "match ended without result");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use escova_core::card::Suit;

    #[test]
    fn animation_estimate() {
        let c = Card::new(1, Suit::Coins);
        assert_eq!(anim_ms(&[], 2), 600);
        assert_eq!(
            anim_ms(
                &[Event::RoundStart {
                    round: 1,
                    dealer: 0,
                    scores: [0, 0, 0]
                }],
                2
            ),
            1500
        );
        // 6 hand cards + 4 table cards = 10 ≤ 14 → 90 ms each
        let deal = Event::Deal {
            hands: vec![vec![Some(c); 3], vec![None; 3]],
            table: vec![c; 4],
            deck_left: 30,
        };
        assert_eq!(anim_ms(&[deal], 2), 600 + 10 * 90 + 500);
        // 40 cards dealt to 4 players → 50 ms each
        let big = Event::Deal {
            hands: vec![vec![None; 10]; 4],
            table: vec![],
            deck_left: 0,
        };
        assert_eq!(anim_ms(&[big], 4), 600 + 40 * 50 + 500);
        let play = |taken: Vec<Card>, escova| Event::Play {
            player: 0,
            card: c,
            taken,
            escova,
            auto: false,
        };
        assert_eq!(anim_ms(&[play(vec![], false)], 2), 1200);
        assert_eq!(anim_ms(&[play(vec![c], false)], 2), 2300);
        assert_eq!(anim_ms(&[play(vec![c], true)], 2), 3000);
        assert_eq!(
            anim_ms(
                &[
                    Event::Leftovers {
                        player: 0,
                        cards: vec![]
                    },
                    Event::Turn { player: 1 }
                ],
                2
            ),
            1800
        );
    }
}
