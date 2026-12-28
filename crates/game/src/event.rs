//! The event of the week: from Monday to Sunday (UTC) the menu wears a theme, with three
//! goals of its own to reach by playing any match, and a seal to collect for reaching them all.
//!
//! The calendar is worked out from the date alone, so every player has the same event, with
//! no connection needed: the feasts of the year on their own weeks (Carnival moves with
//! Easter), and the other weeks take turns among the game's own themes.

use escova_art::Icon;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::data::QuestKind;
use crate::progress::{day_of, Reward};
use crate::save::{Quest, Save, DAYS_DEALT};
use crate::ui::widgets::civil_date;

/// What each goal pays (coins, experience), and what reaching all three adds.
pub const GOAL_REWARD: (i64, u32) = (30, 30);
pub const SEAL_REWARD: (i64, u32) = (60, 60);

/// What drifts over the menu's felt during an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drift {
    /// Only the usual dust in the lamp's light.
    Dust,
    Snow,
    Petals,
    Leaves,
    Confetti,
    /// Sparks rising from a bonfire.
    Embers,
}

pub struct Theme {
    /// Kept in the saves (the seals): never renamed.
    pub key: &'static str,
    pub icon: Icon,
    pub goals: [(QuestKind, u32); 3],
    pub drift: Drift,
    pub palette: [u32; 3],
}

use QuestKind::*;

/// The feasts of the year, then the themes that take turns on the other weeks.
pub const THEMES: [Theme; 16] = [
    Theme { key: "new_year", icon: Icon::Sparkle, goals: [(Play, 10), (Win, 5), (Coins, 100)], drift: Drift::Confetti, palette: [0xf6dc8c, 0xe2bd62, 0xfff4d6] },
    Theme { key: "befana", icon: Icon::Broom, goals: [(Escovas, 30), (Play, 8), (SetteBello, 8)], drift: Drift::Snow, palette: [0xffffff, 0xdfe9f5, 0xf6e7c0] },
    Theme { key: "carnival", icon: Icon::Eye, goals: [(Win, 6), (Escovas, 25), (Primiera, 6)], drift: Drift::Confetti, palette: [0xd8434e, 0xf0b93c, 0x3f8fd0] },
    Theme { key: "spring", icon: Icon::Laurel, goals: [(Coins, 120), (Primiera, 6), (Play, 8)], drift: Drift::Petals, palette: [0xf3b6c4, 0xf9dbe2, 0xffffff] },
    Theme { key: "june", icon: Icon::Flame, goals: [(Play, 10), (Escovas, 25), (Coins, 100)], drift: Drift::Embers, palette: [0xffb347, 0xff7a2a, 0xffe09a] },
    Theme { key: "summer", icon: Icon::Crown, goals: [(Win, 6), (Sevens, 40), (SetteBello, 8)], drift: Drift::Petals, palette: [0xf6d365, 0xffe9a8, 0xf2a65a] },
    Theme { key: "harvest", icon: Icon::SuitCups, goals: [(Coins, 120), (Escovas, 25), (Win, 5)], drift: Drift::Leaves, palette: [0xc4692a, 0xd99a35, 0x8c2f2a] },
    Theme { key: "ghosts", icon: Icon::Hourglass, goals: [(WinHard, 2), (Sevens, 40), (Play, 8)], drift: Drift::Embers, palette: [0x9fd6c2, 0xd7f3e8, 0x6fa8dc] },
    Theme { key: "christmas", icon: Icon::Gift, goals: [(Play, 8), (Escovas, 25), (SetteBello, 8)], drift: Drift::Snow, palette: [0xffffff, 0xe8f0fa, 0xffffff] },
    Theme { key: "brooms", icon: Icon::Broom, goals: [(Escovas, 40), (Play, 10), (Win, 5)], drift: Drift::Dust, palette: [0xf3dfa2, 0xe2bd62, 0xffffff] },
    Theme { key: "gold", icon: Icon::SuitCoins, goals: [(Coins, 150), (SetteBello, 8), (Win, 5)], drift: Drift::Dust, palette: [0xf6dc8c, 0xe2bd62, 0xfff4d6] },
    Theme { key: "sevens", icon: Icon::Sevens, goals: [(Sevens, 60), (Primiera, 6), (Play, 8)], drift: Drift::Dust, palette: [0xf3dfa2, 0xe2bd62, 0xffffff] },
    Theme { key: "masters", icon: Icon::Swords, goals: [(WinHard, 3), (Win, 6), (Escovas, 25)], drift: Drift::Dust, palette: [0xf3dfa2, 0xe2bd62, 0xffffff] },
    Theme { key: "primiera", icon: Icon::Primiera, goals: [(Primiera, 10), (Sevens, 40), (Win, 5)], drift: Drift::Dust, palette: [0xf3dfa2, 0xe2bd62, 0xffffff] },
    Theme { key: "open_table", icon: Icon::Users, goals: [(Play, 14), (Coins, 120), (Win, 6)], drift: Drift::Dust, palette: [0xf3dfa2, 0xe2bd62, 0xffffff] },
    Theme { key: "sette_bello", icon: Icon::SetteBello, goals: [(SetteBello, 12), (Coins, 120), (Escovas, 25)], drift: Drift::Dust, palette: [0xf6dc8c, 0xe2bd62, 0xc81e3a] },
];

/// How many of [`THEMES`] are feasts with a week of their own.
const FEASTS: usize = 9;

impl Theme {
    pub fn name(&self) -> &'static str {
        crate::i18n::tr_dyn(&format!("event_{}", self.key))
    }

    pub fn text(&self) -> &'static str {
        crate::i18n::tr_dyn(&format!("event_{}_text", self.key))
    }
}

/// The week a time belongs to, counted from Monday to Sunday (UTC). Week 0 began on Monday,
/// 29 December 1969.
pub fn week_of(t: u64) -> u64 {
    (day_of(t) + 3) / 7
}

/// The first second of a week.
fn week_start(w: u64) -> u64 {
    (w * 7).saturating_sub(3) * 86_400
}

/// Seconds until the next event begins.
pub fn secs_left(t: u64) -> i64 {
    (week_start(week_of(t) + 1) - t) as i64
}

/// Easter Sunday of a year (month, day): the Gregorian computus.
fn easter(y: i64) -> (u32, u32) {
    let a = y % 19;
    let (b, c) = (y / 100, y % 100);
    let (d, e) = (b / 4, b % 4);
    let g = (8 * b + 13) / 25;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    ((n / 31) as u32, (n % 31 + 1) as u32)
}

/// The theme of week `w`.
pub fn theme_of(w: u64) -> &'static Theme {
    let start = week_start(w);
    // the feast whose day falls in the week (the first one listed, when two do)
    let feast = (0..7).flat_map(|d| feast(start + d * 86_400)).min();
    &THEMES[feast.unwrap_or_else(|| FEASTS + (w as usize % (THEMES.len() - FEASTS)))]
}

/// The feast on the day of `t`, as its place in [`THEMES`].
fn feast(t: u64) -> Option<usize> {
    let (y, m, d) = civil_date(t);
    // Shrove Tuesday, 47 days before Easter
    let (_, em, ed) = civil_date(t + 47 * 86_400);
    if (em, ed) == easter(y) {
        return Some(2);
    }
    match (m, d) {
        (1, 1) => Some(0),
        (1, 6) => Some(1),
        (3, 20) => Some(3),
        (6, 24) => Some(4),
        (8, 15) => Some(5),
        (9, 22) => Some(6),
        (10, 31) => Some(7),
        (12, 25) => Some(8),
        _ => None,
    }
}

/// A player's part in the events.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EventSave {
    /// The week the goals belong to (see [`week_of`]).
    pub week: u64,
    pub goals: Vec<Quest>,
    /// All three goals were claimed, and the seal given.
    pub sealed: bool,
    /// The seals won, by [`Theme::key`].
    pub seals: BTreeSet<String>,
    /// The last weeks dealt: a week is dealt once, however the device's clock moves.
    pub dealt: Vec<u64>,
}

impl EventSave {
    /// Notes `week` as dealt, keeping the last ones.
    pub fn note_dealt(&mut self, week: u64) {
        self.dealt.push(week);
        self.dealt.sort_unstable();
        self.dealt.dedup();
        let extra = self.dealt.len().saturating_sub(DAYS_DEALT);
        self.dealt.drain(..extra);
    }

    pub fn theme(&self) -> &'static Theme {
        theme_of(self.week)
    }

    pub fn claimable(&self) -> u32 {
        self.goals.iter().filter(|q| !q.claimed && q.progress >= q.target).count() as u32
    }

    /// Goals reached, claimed or not.
    pub fn reached(&self) -> usize {
        self.goals.iter().filter(|q| q.progress >= q.target).count()
    }

    /// Counts `n` towards the goals of a kind; returns those it completes.
    pub fn add(&mut self, kind: QuestKind, n: u32) -> Vec<usize> {
        let mut done = vec![];
        for (i, q) in self.goals.iter_mut().enumerate().filter(|(_, q)| q.kind == Some(kind) && q.progress < q.target) {
            q.progress = (q.progress + n).min(q.target);
            if q.progress >= q.target {
                done.push(i);
            }
        }
        done
    }
}

impl Save {
    /// Begins the week's event when a new week comes. The clock is held to the same rules as
    /// the daily challenges' ([`Save::refresh_daily`]): a week is never dealt twice.
    pub fn refresh_event(&mut self, t: u64) {
        let w = week_of(t);
        let e = &mut self.event;
        let begun = !e.goals.is_empty();
        if begun && (e.week == w || e.week == w + 1 || e.dealt.contains(&w)) {
            return;
        }
        e.week = w;
        e.note_dealt(w);
        e.sealed = false;
        e.goals = theme_of(w).goals.iter().map(|&(k, target)| Quest { kind: Some(k), target, progress: 0, claimed: false }).collect();
    }

    /// Claims goal `i`; the last one of the three brings the seal's reward along.
    pub fn claim_goal(&mut self, i: usize) -> Vec<Reward> {
        let e = &mut self.event;
        let Some(q) = e.goals.get_mut(i).filter(|q| !q.claimed && q.progress >= q.target) else { return vec![] };
        q.claimed = true;
        let (mut coins, mut xp) = GOAL_REWARD;
        if !e.sealed && e.goals.iter().all(|q| q.claimed) {
            e.sealed = true;
            let key = e.theme().key.to_string();
            e.seals.insert(key);
            coins += SEAL_REWARD.0;
            xp += SEAL_REWARD.1;
        }
        self.add_coins(coins);
        self.add_xp(xp);
        vec![Reward::Coins(coins), Reward::Xp(xp)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Midday (UTC) of a date.
    fn at(y: i64, m: u32, d: u32) -> u64 {
        // (days are few enough to look for it)
        (0..40_000u64).map(|n| n * 86_400 + 43_200).find(|&t| civil_date(t) == (y, m, d)).expect("a date after 1970")
    }

    fn key(y: i64, m: u32, d: u32) -> &'static str {
        theme_of(week_of(at(y, m, d))).key
    }

    #[test]
    fn weeks_run_from_monday_to_sunday() {
        // 28 December 2026 is a Monday
        let monday = at(2026, 12, 28);
        assert_eq!(week_of(monday), week_of(monday + 6 * 86_400));
        assert_eq!(week_of(monday) + 1, week_of(monday + 7 * 86_400));
        assert_eq!(week_of(monday) - 1, week_of(monday - 86_400));
        assert_eq!(week_start(week_of(monday)), monday - 43_200);
        assert_eq!(secs_left(monday), 6 * 86_400 + 43_200);
    }

    #[test]
    fn feasts_have_their_weeks() {
        assert_eq!((easter(2026), easter(2027), easter(2038)), ((4, 5), (3, 28), (4, 25)));
        assert_eq!(key(2027, 1, 1), "new_year");
        assert_eq!(key(2027, 1, 6), "befana");
        // Shrove Tuesday 2027 is 9 February: the week from the 8th
        assert_eq!((key(2027, 2, 8), key(2027, 2, 14)), ("carnival", "carnival"));
        assert_eq!(key(2026, 6, 24), "june");
        assert_eq!(key(2026, 12, 25), "christmas");
        // every feast comes once a year, and the weeks between take turns
        for y in 2026..2040 {
            let weeks: BTreeSet<u64> = (0..364).map(|d| week_of(at(y, 1, 1) + d * 86_400)).collect();
            let keys: Vec<&str> = weeks.iter().map(|&w| theme_of(w).key).collect();
            for t in &THEMES[1..FEASTS] {
                // (the Befana gives its week to the new year when both share it)
                let n = keys.iter().filter(|k| **k == t.key).count();
                assert!(n == 1 || (n == 0 && t.key == "befana"), "{} comes {n} times in {y}", t.key);
            }
            for t in &THEMES[FEASTS..] {
                assert!(keys.iter().filter(|k| **k == t.key).count() >= 4, "{} is rare in {y}", t.key);
            }
            assert!(keys.windows(2).all(|k| k[0] != k[1]), "the same event twice running in {y}");
        }
    }

    #[test]
    fn every_theme_is_written_and_can_be_done_offline() {
        for t in &THEMES {
            assert!(crate::i18n::has(&format!("event_{}", t.key)) && crate::i18n::has(&format!("event_{}_text", t.key)), "{}", t.key);
            // (no goal needs a connection, nor stars a finished Journey has no more of)
            assert!(t.goals.iter().all(|(k, _)| !matches!(k, WinOnline | Stars)), "{}", t.key);
            assert!(t.goals[0].0 != t.goals[1].0 && t.goals[1].0 != t.goals[2].0 && t.goals[0].0 != t.goals[2].0, "{}", t.key);
        }
    }

    #[test]
    fn goals_pay_once_and_the_last_brings_the_seal() {
        let mut s = Save::default();
        let t = at(2026, 12, 23);
        s.refresh_event(t);
        assert_eq!((s.event.theme().key, s.event.goals.len()), ("christmas", 3));
        assert!(s.claim_goal(0).is_empty());
        let coins = s.coins;
        for (k, n) in s.event.theme().goals {
            assert!(s.event.add(k, n - 1).is_empty());
            assert_eq!(s.event.add(k, 5).len(), 1);
            assert!(s.event.add(k, 5).is_empty());
        }
        assert_eq!((s.event.claimable(), s.event.reached()), (3, 3));
        assert_eq!(s.claim_goal(2), vec![Reward::Coins(GOAL_REWARD.0), Reward::Xp(GOAL_REWARD.1)]);
        assert!(s.claim_goal(2).is_empty());
        s.claim_goal(0);
        assert!(!s.event.sealed);
        assert_eq!(s.claim_goal(1)[0], Reward::Coins(GOAL_REWARD.0 + SEAL_REWARD.0));
        assert!(s.event.sealed && s.event.seals.contains("christmas"));
        // (levels reached on the way pay coins of their own)
        assert!(s.coins >= coins + 3 * GOAL_REWARD.0 + SEAL_REWARD.0);
        // the next week starts afresh, and keeps the seal
        s.refresh_event(t + 7 * 86_400);
        assert!(!s.event.sealed && s.event.reached() == 0 && s.event.seals.len() == 1);
        // the clock back a week: the event is not dealt again
        s.refresh_event(t);
        assert_eq!(s.event.theme().key, "new_year");
        // far ahead and back: neither is this week's
        s.event.add(Play, 3);
        s.refresh_event(t + 70 * 86_400);
        s.refresh_event(t + 7 * 86_400);
        assert_eq!(s.event.week, week_of(t + 70 * 86_400));
    }
}
