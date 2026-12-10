//! The online Arena: timed events (see [`arena_event`]) in which every 1v1 match counts
//! points, more on a winning streak. When an event is over and its last matches have
//! ended, the three best players get a podium on their profile.
//!
//! An account keeps only its line for the event it last played in ([`ArenaEntry`]); the
//! standings are built from the accounts in memory, so they survive a restart with them.

use std::collections::HashMap;
use std::time::Duration;

use escova_core::protocol::{arena_event, arena_win_points, ArenaGain, ArenaInfo, ArenaRow, MatchKind, ServerMsg, ARENA_LENGTH, ARENA_TOP};
use serde::{Deserialize, Serialize};

use crate::state::State;

/// How long after its end an event waits for matches still being played before its
/// podium is decided (a match started at the last second still counts).
pub const ARENA_GRACE: Duration = Duration::from_secs(20 * 60);

/// An account's line in the Arena event it last played in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaEntry {
    /// Start of the event (unix seconds).
    pub event: u64,
    pub points: u32,
    pub wins: u32,
    pub played: u32,
    pub streak: u32,
    /// When the points last went up (earlier ranks first on a tie).
    pub last: u64,
    /// The event's podium was decided.
    pub done: bool,
}

/// Order of the standings: points, then wins, then fewer matches, then who got there first.
fn better(a: &ArenaEntry, b: &ArenaEntry) -> std::cmp::Ordering {
    b.points.cmp(&a.points).then(b.wins.cmp(&a.wins)).then(a.played.cmp(&b.played)).then(a.last.cmp(&b.last))
}

impl State {
    /// Unix time as the Arena sees it (`cfg.arena_offset` moves it in tests).
    pub fn arena_now(&self) -> u64 {
        escova_core::protocol::now_secs().saturating_add_signed(self.cfg.arena_offset)
    }

    /// Whether an Arena event is open now.
    pub fn arena_open(&self) -> bool {
        let now = self.arena_now();
        now < arena_event(now).1
    }

    /// Calls `f` with the tokens of the players of `event`, best first. The order is built
    /// once and kept until a line changes ([`State::arena_record`], [`State::arena_close`]):
    /// players ask for the standings far more often than an Arena match ends.
    fn with_standings<R>(&self, event: u64, f: impl FnOnce(&[String]) -> R) -> R {
        let mut cache = self.arena_cache.borrow_mut();
        if cache.as_ref().is_none_or(|(e, _)| *e != event) {
            let mut v: Vec<(&String, &ArenaEntry)> = self.accounts.iter().filter(|(_, a)| a.arena.event == event && a.arena.played > 0).map(|(t, a)| (t, &a.arena)).collect();
            v.sort_by(|a, b| better(a.1, b.1).then_with(|| a.0.cmp(b.0)));
            *cache = Some((event, v.into_iter().map(|(t, _)| t.clone()).collect()));
        }
        f(cache.as_ref().map(|(_, v)| v.as_slice()).unwrap_or_default())
    }

    fn arena_row(&self, token: &str, rank: usize) -> Option<ArenaRow> {
        let a = self.accounts.get(token)?;
        let p = &a.profile;
        let e = &a.arena;
        Some(ArenaRow { rank: rank as u32 + 1, name: p.name.clone(), country: p.country.clone(), look: p.look.clone(), points: e.points, wins: e.wins, played: e.played, streak: e.streak })
    }

    /// The event under way (or the last one, between events) and its standings.
    pub fn arena_info(&self, token: &str) -> ArenaInfo {
        let now = self.arena_now();
        let (start, end) = arena_event(now);
        self.with_standings(start, |list| {
            let top = list.iter().take(ARENA_TOP).enumerate().filter_map(|(i, t)| self.arena_row(t, i)).collect();
            let me = list.iter().position(|t| t == token).and_then(|i| self.arena_row(token, i));
            ArenaInfo { now, start, end, top, me, players: list.len() as u32 }
        })
    }

    /// Counts an Arena match for `token` in `event`. Returns what it scored.
    /// `vs_bot`: a win against a bot is worth half the points (rounded up), as in Ranked.
    pub(crate) fn arena_record(&mut self, token: &str, event: u64, won: bool, vs_bot: bool) -> Option<ArenaGain> {
        let now = self.arena_now();
        if event <= self.arena_closed {
            // its podium is decided (a match that ran past the grace): nothing changes now,
            // or the podium would be decided a second time
            return None;
        }
        let acc = self.accounts.get_mut(token)?;
        let e = &mut acc.arena;
        if e.event != event {
            if e.event > event {
                // a match of an older event, finished after the player moved on
                return None;
            }
            *e = ArenaEntry { event, ..Default::default() };
        }
        if e.done {
            return None;
        }
        let mut gained = 0;
        e.played += 1;
        if won {
            gained = arena_win_points(e.streak);
            if vs_bot {
                gained = gained.div_ceil(2);
            }
            e.points += gained;
            e.wins += 1;
            e.streak += 1;
            e.last = now;
        } else {
            e.streak = 0;
        }
        let (points, streak) = (e.points, e.streak);
        acc.profile.arena_best = acc.profile.arena_best.max(points);
        self.mark_dirty(token);
        self.arena_cache.get_mut().take();
        let rank = self.with_standings(event, |list| list.iter().position(|t| t == token).map(|i| i as u32 + 1).unwrap_or(0));
        Some(ArenaGain { gained, points, streak, rank })
    }

    /// Decides the podium of every event that is over and has no match left to finish.
    /// Called from the housekeeping, every minute (the first time a minute after start-up).
    pub fn arena_award(&mut self) {
        let now = self.arena_now();
        // events with lines still waiting for their podium
        let mut events: Vec<u64> = self.accounts.values().filter(|a| a.arena.played > 0 && !a.arena.done).map(|a| a.arena.event).collect();
        events.sort_unstable();
        events.dedup();
        for event in events {
            let end = event + ARENA_LENGTH;
            if now < end {
                continue;
            }
            let playing = self.games.values().any(|g| g.kind == MatchKind::Arena && g.arena_event == event);
            if playing && now < end + ARENA_GRACE.as_secs() {
                continue;
            }
            self.arena_close(event);
        }
    }

    fn arena_close(&mut self, event: u64) {
        self.arena_closed = self.arena_closed.max(event);
        let podium: Vec<(String, u32)> = self.with_standings(event, |list| {
            list.iter().filter_map(|t| Some((t.clone(), self.accounts.get(t)?.arena.points))).filter(|(_, p)| *p > 0).take(3).collect()
        });
        self.arena_cache.get_mut().take();
        let tokens: Vec<String> = self.accounts.iter().filter(|(_, a)| a.arena.event == event && !a.arena.done).map(|(t, _)| t.clone()).collect();
        for t in &tokens {
            if let Some(a) = self.accounts.get_mut(t) {
                a.arena.done = true;
            }
            self.mark_dirty(t);
        }
        let mut names = HashMap::new();
        for (place, (token, points)) in podium.iter().enumerate() {
            let Some(acc) = self.accounts.get_mut(token) else { continue };
            acc.profile.arena_podiums[place] += 1;
            names.insert(acc.profile.name.clone(), place + 1);
            let me = acc.profile.clone();
            if self.is_online(token) {
                self.send_to(token, &ServerMsg::ArenaPodium { place: place as u8 + 1, points: *points, start: event });
                self.send_to(token, &ServerMsg::Me { me });
            }
        }
        tracing::info!(event, players = tokens.len(), podium = ?names, "arena event closed");
    }
}

/// `cfg.arena_offset` that puts the clock inside an open event (`open`) or between two.
pub fn offset_for(open: bool) -> i64 {
    let now = escova_core::protocol::now_secs();
    let (start, end) = arena_event(now);
    match (open, now < end) {
        (true, true) | (false, false) => 0,
        (true, false) => (start + escova_core::protocol::ARENA_EVERY + 60) as i64 - now as i64,
        (false, true) => (end + 60) as i64 - now as i64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Account;
    use std::sync::Arc;

    fn state(offset: i64, names: &[&str]) -> (State, Vec<String>) {
        let cfg = crate::Config { arena_offset: offset, ..Default::default() };
        let rows: Vec<(String, Account)> = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let mut a = Account::default();
                a.profile.name = n.to_string();
                a.profile.since = i as u64;
                (format!("{:0>32}", i + 1), a)
            })
            .collect();
        let tokens = rows.iter().map(|r| r.0.clone()).collect();
        (State::new(Arc::new(cfg), rows), tokens)
    }

    #[test]
    fn a_match_ending_after_the_podium_changes_nothing() {
        let (mut st, t) = state(offset_for(false), &["Ana", "Bia"]);
        let ev = arena_event(st.arena_now()).0;
        st.arena_record(&t[0], ev, true, false);
        st.arena_award();
        assert_eq!(st.accounts[&t[0]].profile.arena_podiums, [1, 0, 0]);
        // Bia's first match of that event ends long after the close
        assert!(st.arena_record(&t[1], ev, true, false).is_none());
        st.arena_award();
        assert_eq!(st.accounts[&t[0]].profile.arena_podiums, [1, 0, 0], "one podium per event");
        assert_eq!(st.accounts[&t[1]].profile.arena_podiums, [0, 0, 0]);
    }

    #[test]
    fn bot_wins_count_half_and_standings_follow() {
        let (mut st, t) = state(offset_for(true), &["Ana", "Bia"]);
        let ev = arena_event(st.arena_now()).0;
        st.arena_record(&t[0], ev, true, false);
        assert_eq!(st.arena_info(&t[1]).players, 1);
        let g = st.arena_record(&t[1], ev, true, true).unwrap();
        assert_eq!((g.gained, g.points, g.rank), (1, 1, 2), "a win against a bot is worth half");
        st.arena_record(&t[1], ev, true, false);
        let g = st.arena_record(&t[1], ev, true, true).unwrap();
        assert_eq!((g.gained, g.points, g.rank), (2, 5, 1), "half of a streak win, rounded up");
        assert_eq!(st.arena_info(&t[0]).me.map(|r| r.rank), Some(2), "the cached standings follow every change");
    }

    #[test]
    fn points_streaks_and_standings() {
        let (mut st, t) = state(offset_for(true), &["Ana", "Bia", "Caio"]);
        assert!(st.arena_open());
        let ev = arena_event(st.arena_now()).0;
        let g = st.arena_record(&t[0], ev, true, false).unwrap();
        assert_eq!((g.gained, g.points, g.streak, g.rank), (2, 2, 1, 1));
        st.arena_record(&t[0], ev, true, false);
        let g = st.arena_record(&t[0], ev, true, false).unwrap();
        assert_eq!((g.gained, g.points, g.streak), (3, 7, 3), "the third win in a row is worth one more");
        let g = st.arena_record(&t[1], ev, false, false).unwrap();
        assert_eq!((g.gained, g.points, g.rank), (0, 0, 2));
        let info = st.arena_info(&t[1]);
        assert_eq!(info.players, 2);
        assert_eq!(info.top.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Ana", "Bia"]);
        assert_eq!(info.me.map(|r| (r.rank, r.played)), Some((2, 1)));
        assert!(st.arena_info(&t[2]).me.is_none(), "no line before the first match");
        assert_eq!(st.accounts[&t[0]].profile.arena_best, 7);
        // a match of an older event finishing late changes nothing
        assert!(st.arena_record(&t[0], ev - escova_core::protocol::ARENA_EVERY, true, false).is_none());
        // nothing is decided while the event is open
        st.arena_award();
        assert_eq!(st.accounts[&t[0]].profile.arena_podiums, [0, 0, 0]);
    }

    #[test]
    fn the_podium_is_given_once_the_event_is_over() {
        let (mut st, t) = state(offset_for(false), &["Ana", "Bia", "Caio", "Davi", "Eva"]);
        assert!(!st.arena_open());
        // the event that just ended
        let ev = arena_event(st.arena_now()).0;
        for (i, wins) in [1, 4, 0, 2, 3].iter().enumerate() {
            for _ in 0..*wins {
                st.arena_record(&t[i], ev, true, false);
            }
            st.arena_record(&t[i], ev, false, false);
        }
        st.arena_award();
        let podiums: Vec<[u32; 3]> = t.iter().map(|k| st.accounts[k].profile.arena_podiums).collect();
        assert_eq!(podiums, vec![[0, 0, 0], [1, 0, 0], [0, 0, 0], [0, 0, 1], [0, 1, 0]]);
        assert!(t.iter().all(|k| st.accounts[k].arena.done));
        // once only
        st.arena_award();
        assert_eq!(st.accounts[&t[1]].profile.arena_podiums, [1, 0, 0]);
        assert!(st.arena_record(&t[1], ev, true, false).is_none(), "a decided event takes no more points");
    }

    #[test]
    fn no_podium_without_points() {
        let (mut st, t) = state(offset_for(false), &["Ana"]);
        let ev = arena_event(st.arena_now()).0;
        st.arena_record(&t[0], ev, false, false);
        st.arena_award();
        assert_eq!(st.accounts[&t[0]].profile.arena_podiums, [0, 0, 0]);
        assert!(st.accounts[&t[0]].arena.done);
    }

    #[test]
    fn standings_order() {
        let e = |points, wins, played, last| ArenaEntry { points, wins, played, last, ..Default::default() };
        let mut v = [e(6, 3, 5, 10), e(8, 4, 6, 50), e(6, 3, 4, 30), e(6, 3, 4, 20)];
        v.sort_by(better);
        let order: Vec<(u32, u32, u64)> = v.iter().map(|x| (x.points, x.played, x.last)).collect();
        assert_eq!(order, vec![(8, 6, 50), (6, 4, 20), (6, 4, 30), (6, 5, 10)]);
    }
}
