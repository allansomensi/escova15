//! Ranked ladder: rating points ("trophies" in the protocol), leagues and rating changes. Shared by the server (authoritative)
//! and the client (display only).

use serde::{Deserialize, Serialize};

/// League tiers, lowest first, named after the deck: the four suits, then the court cards,
/// then the seven of coins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    Clubs,
    Cups,
    Swords,
    Coins,
    Knight,
    King,
    Settebello,
}

impl Tier {
    pub const ALL: [Tier; 7] = [Tier::Clubs, Tier::Cups, Tier::Swords, Tier::Coins, Tier::Knight, Tier::King, Tier::Settebello];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A league position: tier plus division (I = lowest, then II and III; 0 for Settebello).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct League {
    pub tier: Tier,
    pub division: u8,
}

/// Trophy threshold of every league step, lowest first: (tier, division, trophies).
pub const LADDER: [(Tier, u8, i32); 19] = [
    (Tier::Clubs, 1, 0),
    (Tier::Clubs, 2, 100),
    (Tier::Clubs, 3, 200),
    (Tier::Cups, 1, 300),
    (Tier::Cups, 2, 400),
    (Tier::Cups, 3, 500),
    (Tier::Swords, 1, 600),
    (Tier::Swords, 2, 750),
    (Tier::Swords, 3, 900),
    (Tier::Coins, 1, 1050),
    (Tier::Coins, 2, 1200),
    (Tier::Coins, 3, 1350),
    (Tier::Knight, 1, 1500),
    (Tier::Knight, 2, 1700),
    (Tier::Knight, 3, 1900),
    (Tier::King, 1, 2100),
    (Tier::King, 2, 2350),
    (Tier::King, 3, 2600),
    (Tier::Settebello, 0, 2850),
];

/// Trophies a new account starts with.
pub const START_TROPHIES: i32 = 0;

impl League {
    pub fn of(trophies: i32) -> League {
        let mut cur = LADDER[0];
        for step in LADDER {
            if trophies >= step.2 {
                cur = step;
            }
        }
        League { tier: cur.0, division: cur.1 }
    }

    /// Index of this step in [`LADDER`].
    pub fn step(self) -> usize {
        LADDER.iter().position(|s| s.0 == self.tier && s.1 == self.division).unwrap_or(0)
    }

    pub fn min_trophies(self) -> i32 {
        LADDER[self.step()].2
    }

    /// Trophies needed for the next step, if any.
    pub fn next_trophies(self) -> Option<i32> {
        LADDER.get(self.step() + 1).map(|s| s.2)
    }
}

/// Trophies can never drop below the start of the best tier reached (up to Master).
pub fn trophy_floor(best_trophies: i32) -> i32 {
    let tier = League::of(best_trophies).tier.min(Tier::King);
    LADDER.iter().find(|s| s.0 == tier).map(|s| s.2).unwrap_or(0)
}

/// Trophy change after a ranked match. `opp` is the opponent's trophy count.
/// Matches against bots are worth half.
pub fn trophy_delta(me: i32, opp: i32, won: bool, vs_bot: bool) -> i32 {
    // (saturating: the numbers may come from a store edited by hand, or from a server)
    let diff = (opp.saturating_sub(me) as f32 / 25.0).round() as i32;
    let d = if won { 30i32.saturating_add(diff).clamp(18, 42) } else { -(27i32.saturating_sub(diff).clamp(14, 38)) };
    if vs_bot { d / 2 } else { d }
}

/// Applies a delta respecting the floor. Returns the new trophy count.
pub fn apply_delta(trophies: i32, best: i32, delta: i32) -> i32 {
    let t = trophies.saturating_add(delta);
    if delta < 0 { t.max(trophy_floor(best)).min(trophies) } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leagues() {
        assert_eq!(League::of(0), League { tier: Tier::Clubs, division: 1 });
        assert_eq!(League::of(299), League { tier: Tier::Clubs, division: 3 });
        assert_eq!(League::of(300), League { tier: Tier::Cups, division: 1 });
        assert_eq!(League::of(5000), League { tier: Tier::Settebello, division: 0 });
        assert_eq!(League::of(-5).min_trophies(), 0);
        assert_eq!(League::of(950).next_trophies(), Some(1050));
        assert_eq!(League::of(3000).next_trophies(), None);
    }

    #[test]
    fn deltas() {
        assert_eq!(trophy_delta(1000, 1000, true, false), 30);
        assert_eq!(trophy_delta(1000, 1000, false, false), -27);
        assert!(trophy_delta(1000, 1500, true, false) > 30);
        assert!(trophy_delta(1500, 1000, false, false) < -27);
        assert_eq!(trophy_delta(1000, 1000, true, true), 15);
    }

    #[test]
    fn floors() {
        assert_eq!(apply_delta(310, 320, -30), 300);
        assert_eq!(apply_delta(20, 50, -30), 0);
        assert_eq!(apply_delta(1000, 1000, 30), 1030);
        // a floor never raises trophies
        assert_eq!(apply_delta(290, 900, -10), 290);
    }

    #[test]
    fn extreme_numbers_do_not_overflow() {
        assert_eq!(trophy_delta(i32::MIN, i32::MAX, true, false), 42);
        assert_eq!(trophy_delta(i32::MAX, i32::MIN, false, false), -38);
        assert_eq!(apply_delta(i32::MAX, i32::MAX, 30), i32::MAX);
        assert_eq!(apply_delta(i32::MIN, 0, -30), i32::MIN);
    }
}
