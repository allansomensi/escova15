//! Instant rematches: when a ranked, duo or trio match ends normally, its players may play
//! again together. Every human must agree within `rematch_window` of seeing the results
//! (bots always agree); the
//! new match keeps the seats, so teams stay the same. Declining, leaving, queueing or
//! joining a room calls the offer off for everyone, and the same players can chain at most
//! `rematch_limit` rematches. A rated rematch between two players counts against their daily
//! limit of rated matches by agreement (`invite_ranked_day`, see `invite.rs`).

use std::collections::HashSet;
use std::time::Instant;

use escova_core::ai::Level;
use escova_core::engine::MatchConfig;
use escova_core::protocol::{MatchKind, RematchOffer, SeatInfo, ServerMsg};

use crate::game::{GSeat, Game};
use crate::state::State;

pub struct Rematch {
    kind: MatchKind,
    cfg: MatchConfig,
    seats: Vec<Seat>,
    accepted: HashSet<String>,
    expires: Instant,
    /// Rematches in a row the new match will be.
    round: u32,
}

enum Seat {
    Human(String),
    Bot(SeatInfo, Level),
}

impl Rematch {
    fn humans(&self) -> impl Iterator<Item = &String> {
        self.seats.iter().filter_map(|s| match s {
            Seat::Human(t) => Some(t),
            Seat::Bot(..) => None,
        })
    }

    fn offer(&self, now: Instant) -> RematchOffer {
        let accepted = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| match s {
                Seat::Human(t) => self.accepted.contains(t),
                Seat::Bot(..) => true,
            })
            .map(|(i, _)| i)
            .collect();
        let ms = self
            .expires
            .saturating_duration_since(now)
            .as_millis()
            .min(u32::MAX as u128) as u32;
        RematchOffer { accepted, ms }
    }
}

impl State {
    /// The two humans of a rated rematch: a rematch is a rated match they agree to play
    /// together, so it counts against the same daily limit as an invitation (otherwise each
    /// invitation would open a chain of rematches, and friends could farm the rating).
    fn rated_pair(kind: MatchKind, humans: &[&String]) -> Option<(String, String)> {
        match (kind, humans) {
            (MatchKind::Ranked, [a, b]) => Some(((*a).clone(), (*b).clone())),
            _ => None,
        }
    }

    /// Offers the players of `g` (just finished, results sent) a rematch, unless a human
    /// left it, someone is offline, they already chained the most rematches allowed or
    /// (rated) they played all the rated matches they may play together today.
    pub(crate) fn offer_rematch(&mut self, g: &Game) {
        if g.room.is_some() || g.rematch_round >= self.cfg.rematch_limit {
            return;
        }
        let humans: Vec<&String> = g.seats.iter().filter_map(|s| s.token.as_ref()).collect();
        if let Some((a, b)) = Self::rated_pair(g.kind, &humans)
            && self.invite_pair_full(&a, &b, Instant::now())
        {
            return;
        }
        let mut seats = Vec::with_capacity(g.seats.len());
        for (i, s) in g.seats.iter().enumerate() {
            match (&s.token, s.level) {
                (Some(t), _) if self.is_online(t) && !self.activity.contains_key(t) => {
                    seats.push(Seat::Human(t.clone()))
                }
                (None, Some(level)) if g.start_bots[i] => {
                    seats.push(Seat::Bot(s.info.clone(), level))
                }
                // a human who left or is away: no rematch
                _ => return,
            }
        }
        let now = Instant::now();
        // the window opens once the players can answer: after the last moves' animations and
        // the last round's summary (given as long as the summary between rounds), when the
        // results show the offer; counted from the last move, it ran out while people read
        let shown = g.over_at.map_or(now, |t| t.max(now)) + self.cfg.round_ready_timeout;
        let r = Rematch {
            kind: g.kind,
            cfg: g.m.cfg,
            seats,
            accepted: HashSet::new(),
            expires: shown + self.cfg.rematch_window,
            round: g.rematch_round + 1,
        };
        let humans: Vec<String> = r.humans().cloned().collect();
        for t in &humans {
            // a player is in one offer at a time
            self.leave_rematch(t);
            self.rematch_of.insert(t.clone(), g.id);
        }
        let msg = ServerMsg::Rematch {
            offer: r.offer(now),
        };
        self.rematches.insert(g.id, r);
        for t in &humans {
            self.send_to(t, &msg);
        }
    }

    /// The player's answer to the rematch offer they are in.
    pub(crate) fn rematch_answer(&mut self, token: &str, accept: bool) {
        let Some(&id) = self.rematch_of.get(token) else {
            // the offer is gone already: say so, so the button resets
            return self.send_to(token, &ServerMsg::RematchOff);
        };
        if !accept || self.activity.contains_key(token) {
            return self.cancel_rematch(id);
        }
        let now = Instant::now();
        let Some(r) = self.rematches.get_mut(&id) else {
            return;
        };
        r.accepted.insert(token.to_string());
        let all = r.humans().all(|t| r.accepted.contains(t));
        if !all {
            let msg = ServerMsg::Rematch {
                offer: r.offer(now),
            };
            let humans: Vec<String> = r.humans().cloned().collect();
            for t in &humans {
                self.send_to(t, &msg);
            }
            return;
        }
        let Some(r) = self.rematches.remove(&id) else {
            return;
        };
        for t in r.humans() {
            self.rematch_of.remove(t);
        }
        // everybody must still be free to play (and a rated pair still have a match left
        // today: another rematch or invitation may have used it meanwhile)
        let pair = Self::rated_pair(r.kind, &r.humans().collect::<Vec<_>>());
        if r.humans().any(|t| !self.is_online(t) || self.activity.contains_key(t))
            || pair.as_ref().is_some_and(|(a, b)| self.invite_pair_full(a, b, now))
        {
            for t in r.humans().cloned().collect::<Vec<_>>() {
                self.send_to(&t, &ServerMsg::RematchOff);
            }
            return;
        }
        if let Some((a, b)) = pair {
            self.count_rated_pair(&a, &b, now);
        }
        let seats: Vec<GSeat> = r
            .seats
            .iter()
            .map(|s| match s {
                Seat::Human(t) => self.human_seat(t),
                Seat::Bot(info, level) => GSeat::bot(info.clone(), *level),
            })
            .collect();
        tracing::info!(after = id, round = r.round, "rematch");
        let new = self.start_game(r.kind, r.cfg, seats, None);
        if let Some(g) = self.games.get_mut(&new) {
            g.rematch_round = r.round;
        }
    }

    /// Takes the player out of their rematch offer, calling it off for the others.
    pub(crate) fn leave_rematch(&mut self, token: &str) {
        if let Some(&id) = self.rematch_of.get(token) {
            self.cancel_rematch(id);
        }
    }

    fn cancel_rematch(&mut self, id: u64) {
        let Some(r) = self.rematches.remove(&id) else {
            return;
        };
        let humans: Vec<String> = r.humans().cloned().collect();
        for t in &humans {
            self.rematch_of.remove(t);
            self.send_to(t, &ServerMsg::RematchOff);
        }
    }

    /// Calls off the offers nobody answered in time.
    pub(crate) fn tick_rematches(&mut self, now: Instant) {
        let late: Vec<u64> = self
            .rematches
            .iter()
            .filter(|(_, r)| r.expires <= now)
            .map(|(&id, _)| id)
            .collect();
        for id in late {
            self.cancel_rematch(id);
        }
    }
}
