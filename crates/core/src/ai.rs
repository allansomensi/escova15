//! Computer player with four levels.
//!
//! * Easy: sometimes misses captures and never thinks about defense.
//! * Medium: greedy, values escovas / the seven of coins / sevens / coins and avoids
//!   leaving a table that can be swept.
//! * Hard: counts the cards not seen yet and estimates the real chance that the
//!   opponent can sweep the table left behind.
//! * Master: like Hard, but weighs the opponent's best expected reply
//!   (a two-ply search over the unseen cards).

use serde::{Deserialize, Serialize};

use crate::card::{Card, Rng, Suit};
use crate::rules::{find_captures, table_sum, Move};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash, PartialOrd, Ord)]
pub enum Level {
    Easy,
    Medium,
    Hard,
    Master,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Master];

    pub fn index(self) -> usize {
        self as usize
    }
}

fn card_worth(c: Card) -> f64 {
    let mut v = 1.0;
    if c.suit == Suit::Coins {
        v += 1.5;
    }
    if c.is_settebello() {
        v += 25.0;
    }
    v += match c.rank {
        7 => 6.0,
        6 => 2.5,
        1 => 1.5,
        5 => 1.0,
        _ => 0.0,
    };
    v
}

/// What a set of captured cards is worth to whoever takes it.
pub fn haul_worth(cards: &[Card]) -> f64 {
    cards.iter().map(|&c| card_worth(c)).sum()
}

/// Table sum the next player can sweep with a single card.
fn sweepable(sum: u32) -> bool {
    (5..=14).contains(&sum)
}

/// Extra information used by the higher levels.
pub struct Knowledge<'a> {
    /// Cards this player has not seen yet (other hands + deck).
    pub unseen: &'a [Card],
    /// How many cards the next opponent holds.
    pub opp_hand: usize,
}

/// Probability that the opponent holds at least one card of value `v`.
fn p_has_value(k: &Knowledge, v: u32) -> f64 {
    if !(1..=10).contains(&v) || k.unseen.is_empty() || k.opp_hand == 0 {
        return 0.0;
    }
    let n = k.unseen.len() as f64;
    let c = k.unseen.iter().filter(|c| c.value() as u32 == v).count() as f64;
    if c == 0.0 {
        return 0.0;
    }
    // approximate hypergeometric: 1 - P(none of the h cards has value v)
    let mut p_none = 1.0;
    for i in 0..k.opp_hand {
        let rem = n - i as f64;
        if rem <= 0.0 {
            break;
        }
        p_none *= ((rem - c) / rem).max(0.0);
    }
    1.0 - p_none
}

/// Best gain a card of value `v` (unknown suit) gets on a table.
fn best_gain_for_value(v: u32, table: &[Card]) -> f64 {
    let probe = Card::new(v as u8, Suit::Clubs);
    let mut best = 0.0f64;
    for cap in find_captures(probe, table) {
        let mut g = 8.0 + cap.iter().map(|&i| card_worth(table[i])).sum::<f64>() + 1.2;
        if cap.len() == table.len() {
            g += 60.0;
        }
        best = best.max(g);
    }
    best
}

/// Chooses the move for `level`. `rng` adds variety to the lower levels.
pub fn choose(hand: &[Card], table: &[Card], level: Level, know: Option<&Knowledge>, rng: &mut Rng) -> Move {
    let total = table_sum(table);
    let mut options: Vec<(f64, Move)> = Vec::new();

    for (hi, &card) in hand.iter().enumerate() {
        for cap in find_captures(card, table) {
            let taken: f64 = cap.iter().map(|&i| card_worth(table[i])).sum::<f64>() + card_worth(card);
            let taken_sum: u32 = cap.iter().map(|&i| table[i].value() as u32).sum();
            let rest: Vec<Card> = table.iter().enumerate().filter(|(i, _)| !cap.contains(i)).map(|(_, c)| *c).collect();
            let mut score = 10.0 + taken;
            if cap.len() == table.len() {
                score += 100.0;
            } else {
                score -= risk(total - taken_sum, &rest, level, know);
            }
            options.push((score, Move { hand_idx: hi, capture: Some(cap) }));
        }
        // lay the card on the table
        let mut rest = table.to_vec();
        rest.push(card);
        let mut score = -card_worth(card) * 2.0 + card.value() as f64 * 0.1;
        score -= risk(total + card.value() as u32, &rest, level, know) * if level == Level::Easy { 0.0 } else { 1.0 };
        if level == Level::Medium && sweepable(total + card.value() as u32) {
            score -= 18.0;
        }
        // the sopro: a card laid although it makes 15 is the next player's for the taking
        if level != Level::Easy {
            let gift = find_captures(card, table)
                .into_iter()
                .map(|cap| 10.0 + card_worth(card) + cap.iter().map(|&i| card_worth(table[i])).sum::<f64>() + if cap.len() == table.len() { 100.0 } else { 0.0 })
                .fold(0.0, f64::max);
            score -= gift;
        }
        options.push((score, Move { hand_idx: hi, capture: None }));
    }

    if options.is_empty() {
        return Move { hand_idx: 0, capture: None };
    }
    if level == Level::Easy {
        // 35% of the time plays any option; sometimes "does not see" captures
        if rng.below(100) < 35 {
            let i = rng.below(options.len());
            return options.swap_remove(i).1;
        }
    }
    options.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    if level == Level::Medium && options.len() > 1 && rng.below(100) < 8 {
        return options.swap_remove(1).1;
    }
    options.swap_remove(0).1
}

/// Penalty for leaving the table with sum `sum` and cards `rest`.
fn risk(sum: u32, rest: &[Card], level: Level, know: Option<&Knowledge>) -> f64 {
    match (level, know) {
        (Level::Easy, _) => 0.0,
        (Level::Medium, _) | (_, None) => {
            if sweepable(sum) {
                12.0
            } else {
                0.0
            }
        }
        (Level::Hard, Some(k)) => {
            if sweepable(sum) {
                p_has_value(k, 15 - sum) * 55.0
            } else {
                0.0
            }
        }
        (Level::Master, Some(k)) => {
            // expected opponent reply over every possible card value
            let mut exp = 0.0;
            for v in 1..=10u32 {
                let p = p_has_value(k, v);
                if p > 0.0 {
                    exp += p * best_gain_for_value(v, rest);
                }
            }
            exp * 0.75
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Suit::*;

    #[test]
    fn takes_escova() {
        let table = vec![Card::new(3, Clubs), Card::new(5, Cups)];
        let hand = vec![Card::new(2, Clubs), Card::new(7, Swords), Card::new(10, Cups)];
        for level in [Level::Medium, Level::Hard, Level::Master] {
            let mut rng = Rng::new(3);
            let mv = choose(&hand, &table, level, None, &mut rng);
            assert_eq!(mv.hand_idx, 1, "{:?}", level);
            assert_eq!(mv.capture.map(|c| c.len()), Some(2));
        }
    }

    #[test]
    fn grabs_settebello() {
        let table = vec![Card::new(7, Coins), Card::new(4, Clubs), Card::new(10, Clubs)];
        let hand = vec![Card::new(8, Cups), Card::new(1, Swords)];
        let mut rng = Rng::new(9);
        let mv = choose(&hand, &table, Level::Hard, None, &mut rng);
        assert_eq!(mv.hand_idx, 0);
        assert_eq!(mv.capture, Some(vec![0]));
    }
}
