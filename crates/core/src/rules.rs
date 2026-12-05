//! Pure rules: combinations adding up to 15, the dealer's initial escova and round scoring.
//!
//! These rules are the heart of the game and must not change. `tests/parity.rs` checks
//! that whole games play out exactly as in the original implementation.

use crate::card::{Card, Suit};
use serde::{Deserialize, Serialize};

/// A move: a hand card and, optionally, the table cards it captures.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub hand_idx: usize,
    /// Indices of the table cards to capture; `None` = lay the card on the table.
    pub capture: Option<Vec<usize>>,
}

/// Players 0 and 2 form team 0; players 1 and 3 form team 1.
/// In a two-player game each player is their own "team".
pub fn team_of(player: usize) -> usize {
    player % 2
}

/// Every subset (as indices) of `cards` whose values add up to exactly `target`.
pub fn subsets_with_sum(cards: &[Card], target: u32) -> Vec<Vec<usize>> {
    fn dfs(i: usize, remaining: u32, cards: &[Card], cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if remaining == 0 {
            if !cur.is_empty() {
                out.push(cur.clone());
            }
            return;
        }
        if i == cards.len() {
            return;
        }
        let v = cards[i].value() as u32;
        if v <= remaining {
            cur.push(i);
            dfs(i + 1, remaining - v, cards, cur, out);
            cur.pop();
        }
        dfs(i + 1, remaining, cards, cur, out);
    }
    let mut out = Vec::new();
    if target == 0 {
        return out;
    }
    dfs(0, target, cards, &mut Vec::new(), &mut out);
    out
}

/// Table combinations that, together with the played card, add up to 15.
pub fn find_captures(card: Card, table: &[Card]) -> Vec<Vec<usize>> {
    subsets_with_sum(table, 15 - card.value() as u32)
}

/// True when `card` plus `take` adds up to exactly 15 (an empty `take` is never a capture).
pub fn is_valid_capture(card: Card, take: &[Card]) -> bool {
    !take.is_empty() && take.iter().map(|c| c.value() as u32).sum::<u32>() + card.value() as u32 == 15
}

/// Escovas made by the dealer with the 4 initial table cards:
/// sum 15 → 1 escova; sum 30 split into two groups of 15 → 2 escovas.
pub fn initial_table_escovas(table: &[Card]) -> u32 {
    let sum: u32 = table.iter().map(|c| c.value() as u32).sum();
    match sum {
        15 => 1,
        30 if !subsets_with_sum(table, 15).is_empty() => 2,
        _ => 0,
    }
}

pub fn table_sum(table: &[Card]) -> u32 {
    table.iter().map(|c| c.value() as u32).sum()
}

/// Primiera score: sum of the best card of each suit.
/// `None` when a suit is missing (the team does not compete).
pub fn primiera(cards: &[Card]) -> Option<u32> {
    let mut total = 0;
    for suit in Suit::ALL {
        let best = cards.iter().filter(|c| c.suit == suit).map(|c| c.primiera_value()).max()?;
        total += best;
    }
    Some(total)
}

/// One item of the round score.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScoreKind {
    Escovas,
    /// Most cards.
    Cards,
    /// Most coins.
    Coins,
    /// The seven of coins.
    SetteBello,
    /// Most sevens (optional rule).
    Sevens,
    Primiera,
}

/// A line of the round score. `values` holds each team's number (escovas, cards, coins,
/// 1/0 for the seven of coins, sevens, primiera points; -1 = no primiera).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreLine {
    pub kind: ScoreKind,
    pub values: [i32; 2],
    pub points: [u32; 2],
}

fn majority(a: usize, b: usize) -> [u32; 2] {
    use std::cmp::Ordering::*;
    match a.cmp(&b) {
        Greater => [1, 0],
        Less => [0, 1],
        Equal => [0, 0],
    }
}

pub fn score_round(captured: &[Vec<Card>; 2], escovas: [u32; 2], count_sevens: bool) -> Vec<ScoreLine> {
    let mut lines = Vec::new();
    let line = |kind, a: usize, b: usize, points| ScoreLine { kind, values: [a as i32, b as i32], points };

    lines.push(line(ScoreKind::Escovas, escovas[0] as usize, escovas[1] as usize, escovas));
    let n = [captured[0].len(), captured[1].len()];
    lines.push(line(ScoreKind::Cards, n[0], n[1], majority(n[0], n[1])));
    let coins = |t: usize| captured[t].iter().filter(|c| c.suit == Suit::Coins).count();
    let o = [coins(0), coins(1)];
    lines.push(line(ScoreKind::Coins, o[0], o[1], majority(o[0], o[1])));
    let bello = |t: usize| captured[t].iter().any(|c| c.is_settebello()) as usize;
    let b = [bello(0), bello(1)];
    lines.push(line(ScoreKind::SetteBello, b[0], b[1], [b[0] as u32, b[1] as u32]));
    if count_sevens {
        let sevens = |t: usize| captured[t].iter().filter(|c| c.rank == 7).count();
        let s = [sevens(0), sevens(1)];
        lines.push(line(ScoreKind::Sevens, s[0], s[1], majority(s[0], s[1])));
    }
    let p = [primiera(&captured[0]), primiera(&captured[1])];
    let points = match (p[0], p[1]) {
        (Some(a), Some(b)) => majority(a as usize, b as usize),
        (Some(_), None) => [1, 0],
        (None, Some(_)) => [0, 1],
        (None, None) => [0, 0],
    };
    let pv = |x: Option<u32>| x.map(|v| v as i32).unwrap_or(-1);
    lines.push(ScoreLine { kind: ScoreKind::Primiera, values: [pv(p[0]), pv(p[1])], points });
    lines
}

/// Total points per team of a list of score lines.
pub fn total_points(lines: &[ScoreLine]) -> [u32; 2] {
    lines.iter().fold([0, 0], |acc, l| [acc[0] + l.points[0], acc[1] + l.points[1]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{new_deck, Suit::*};

    fn c(rank: u8, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    #[test]
    fn captures_sum_to_15() {
        let table = vec![c(5, Clubs), c(3, Cups), c(2, Coins), c(10, Swords)];
        let caps = find_captures(c(5, Coins), &table); // needs 10
        // 5+3+2 and K(10)
        assert_eq!(caps.len(), 2);
        for cap in caps {
            let s: u32 = cap.iter().map(|&i| table[i].value() as u32).sum();
            assert_eq!(s + 5, 15);
        }
    }

    #[test]
    fn no_capture() {
        let table = vec![c(10, Clubs), c(9, Cups)];
        assert!(find_captures(c(1, Coins), &table).is_empty());
    }

    #[test]
    fn valid_capture_check() {
        assert!(is_valid_capture(c(7, Coins), &[c(8, Cups)]));
        assert!(!is_valid_capture(c(7, Coins), &[c(7, Cups)]));
        assert!(!is_valid_capture(c(7, Coins), &[]));
    }

    #[test]
    fn initial_escovas() {
        assert_eq!(initial_table_escovas(&[c(1, Clubs), c(2, Clubs), c(5, Clubs), c(7, Clubs)]), 1);
        assert_eq!(initial_table_escovas(&[c(10, Clubs), c(5, Clubs), c(8, Cups), c(7, Clubs)]), 2);
        // sums 30 but cannot be split into 15 + 15: 10+10+9+1
        assert_eq!(initial_table_escovas(&[c(10, Clubs), c(10, Cups), c(9, Clubs), c(1, Clubs)]), 0);
        assert_eq!(initial_table_escovas(&[c(1, Clubs), c(2, Clubs), c(3, Clubs), c(4, Clubs)]), 0);
    }

    #[test]
    fn primiera_requires_all_suits() {
        assert_eq!(primiera(&[c(7, Coins), c(7, Cups), c(7, Swords)]), None);
        assert_eq!(primiera(&[c(7, Coins), c(7, Cups), c(7, Swords), c(7, Clubs)]), Some(84));
        assert_eq!(primiera(&[c(6, Coins), c(1, Cups), c(10, Swords), c(5, Clubs), c(2, Clubs)]), Some(18 + 16 + 10 + 15));
    }

    #[test]
    fn full_scoring() {
        let deck = new_deck();
        let a: Vec<Card> = deck.iter().copied().filter(|c| c.suit == Coins || c.rank == 7).collect();
        let b: Vec<Card> = deck.iter().copied().filter(|c| !(c.suit == Coins || c.rank == 7)).collect();
        let lines = score_round(&[a, b], [2, 1], true);
        // A: 2 escovas + coins + settebello + sevens + primiera (B has no coins); cards 13 x 27 → B
        assert_eq!(total_points(&lines), [6, 2]);
    }
}
