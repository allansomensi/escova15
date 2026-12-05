//! Ranked ladder: trophies, leagues and trophy changes. Shared by the server (authoritative)
//! and the client (display only).

use serde::{Deserialize, Serialize};

/// League tiers, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Master,
    Champion,
}

impl Tier {
    pub const ALL: [Tier; 7] = [Tier::Bronze, Tier::Silver, Tier::Gold, Tier::Platinum, Tier::Diamond, Tier::Master, Tier::Champion];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A league position: tier plus division (3 = lowest, 1 = highest; 0 for Champion).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct League {
    pub tier: Tier,
    pub division: u8,
}

/// Trophy threshold of every league step, lowest first: (tier, division, trophies).
pub const LADDER: [(Tier, u8, i32); 19] = [
    (Tier::Bronze, 3, 0),
    (Tier::Bronze, 2, 100),
    (Tier::Bronze, 1, 200),
    (Tier::Silver, 3, 300),
    (Tier::Silver, 2, 400),
    (Tier::Silver, 1, 500),
    (Tier::Gold, 3, 600),
    (Tier::Gold, 2, 750),
    (Tier::Gold, 1, 900),
    (Tier::Platinum, 3, 1050),
    (Tier::Platinum, 2, 1200),
    (Tier::Platinum, 1, 1350),
    (Tier::Diamond, 3, 1500),
    (Tier::Diamond, 2, 1700),
    (Tier::Diamond, 1, 1900),
    (Tier::Master, 3, 2100),
    (Tier::Master, 2, 2350),
    (Tier::Master, 1, 2600),
    (Tier::Champion, 0, 2850),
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
    let tier = League::of(best_trophies).tier.min(Tier::Master);
    LADDER.iter().find(|s| s.0 == tier).map(|s| s.2).unwrap_or(0)
}

/// Trophy change after a ranked match. `opp` is the opponent's trophy count.
/// Matches against bots are worth half.
pub fn trophy_delta(me: i32, opp: i32, won: bool, vs_bot: bool) -> i32 {
    let diff = ((opp - me) as f32 / 25.0).round() as i32;
    let d = if won { (30 + diff).clamp(18, 42) } else { -(27 - diff).clamp(14, 38) };
    if vs_bot { d / 2 } else { d }
}

/// Applies a delta respecting the floor. Returns the new trophy count.
pub fn apply_delta(trophies: i32, best: i32, delta: i32) -> i32 {
    let t = trophies + delta;
    if delta < 0 { t.max(trophy_floor(best)).min(trophies) } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leagues() {
        assert_eq!(League::of(0), League { tier: Tier::Bronze, division: 3 });
        assert_eq!(League::of(299), League { tier: Tier::Bronze, division: 1 });
        assert_eq!(League::of(300), League { tier: Tier::Silver, division: 3 });
        assert_eq!(League::of(5000), League { tier: Tier::Champion, division: 0 });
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
}
