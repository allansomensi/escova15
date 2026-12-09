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

/// Most sides a match can have: three players each on their own.
pub const MAX_SIDES: usize = 3;

/// Points, escovas or counts of each side; sides past [`sides`] stay 0.
pub type PerSide<T> = [T; MAX_SIDES];

/// Players 0 and 2 form team 0; players 1 and 3 form team 1.
/// In a two-player game each player is their own "team".
pub fn team_of(player: usize) -> usize {
    player % 2
}

/// The side `player` scores for: their team with 4 players, themselves otherwise.
pub fn side_of(player: usize, players: usize) -> usize {
    if players == 4 { player % 2 } else { player }
}

/// How many sides score in a match of `players`: two teams with 4, everyone alone otherwise.
pub fn sides(players: usize) -> usize {
    if players == 3 { 3 } else { 2 }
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

/// The cards a primiera is made of: the best card of each suit there is, in suit order
/// (fewer than four when a suit is missing).
pub fn primiera_cards(cards: &[Card]) -> Vec<Card> {
    Suit::ALL.into_iter().filter_map(|suit| cards.iter().copied().filter(|c| c.suit == suit).max_by_key(|c| c.primiera_value())).collect()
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
    /// Most sevens: a point of older versions, no longer scored (kept so their paused
    /// matches still load).
    Sevens,
    Primiera,
}

/// A line of the round score. `values` holds each side's number (escovas, cards, coins,
/// 1/0 for the seven of coins, primiera points; -1 = no primiera).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreLine {
    pub kind: ScoreKind,
    pub values: PerSide<i32>,
    pub points: PerSide<u32>,
}

/// One point to the side with the most, none on a tie for the most.
fn majority(v: &[usize]) -> PerSide<u32> {
    let mut out = [0; MAX_SIDES];
    let top = v.iter().copied().max().unwrap_or(0);
    let mut leaders = v.iter().enumerate().filter(|(_, x)| **x == top);
    if let (Some((i, _)), None) = (leaders.next(), leaders.next()) {
        out[i] = 1;
    }
    out
}

/// The round's score lines for `sides` sides (2 or 3).
pub fn score_round(captured: &PerSide<Vec<Card>>, escovas: PerSide<u32>, sides: usize) -> Vec<ScoreLine> {
    let sides = sides.clamp(2, MAX_SIDES);
    let mut lines = Vec::new();
    let per = |f: &dyn Fn(usize) -> usize| -> Vec<usize> { (0..sides).map(f).collect() };
    let vals = |v: &[usize]| -> PerSide<i32> { std::array::from_fn(|i| v.get(i).map(|x| *x as i32).unwrap_or(0)) };
    let line = |kind, v: &[usize], points| ScoreLine { kind, values: vals(v), points };

    let e = per(&|t| escovas[t] as usize);
    lines.push(line(ScoreKind::Escovas, &e, std::array::from_fn(|i| if i < sides { escovas[i] } else { 0 })));
    let n = per(&|t| captured[t].len());
    lines.push(line(ScoreKind::Cards, &n, majority(&n)));
    let o = per(&|t| captured[t].iter().filter(|c| c.suit == Suit::Coins).count());
    lines.push(line(ScoreKind::Coins, &o, majority(&o)));
    let b = per(&|t| captured[t].iter().any(|c| c.is_settebello()) as usize);
    lines.push(line(ScoreKind::SetteBello, &b, std::array::from_fn(|i| b.get(i).copied().unwrap_or(0) as u32)));
    let p: Vec<Option<u32>> = (0..sides).map(|t| primiera(&captured[t])).collect();
    // only sides with all four suits compete; 0 stands for "no primiera" below them
    let points = if p.iter().any(|x| x.is_some()) { majority(&p.iter().map(|x| x.map(|v| v as usize + 1).unwrap_or(0)).collect::<Vec<_>>()) } else { [0; MAX_SIDES] };
    let pv = |x: Option<u32>| x.map(|v| v as i32).unwrap_or(-1);
    let values = std::array::from_fn(|i| if i < sides { pv(p[i]) } else { 0 });
    lines.push(ScoreLine { kind: ScoreKind::Primiera, values, points });
    lines
}

/// Total points per side of a list of score lines.
pub fn total_points(lines: &[ScoreLine]) -> PerSide<u32> {
    lines.iter().fold([0; MAX_SIDES], |acc, l| std::array::from_fn(|i| acc[i] + l.points[i]))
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
        let lines = score_round(&[a, b, vec![]], [2, 1, 0], 2);
        // A: 2 escovas + coins + settebello + primiera (B has no coins); cards 13 x 27 → B
        assert_eq!(total_points(&lines), [5, 2, 0]);
        assert!(lines.iter().all(|l| l.kind != ScoreKind::Sevens), "most sevens is no longer a point");
    }

    #[test]
    fn three_sides_score_alone_and_ties_score_nothing() {
        let deck = new_deck();
        let coins: Vec<Card> = deck.iter().copied().filter(|c| c.suit == Coins).collect();
        let cups: Vec<Card> = deck.iter().copied().filter(|c| c.suit == Cups).collect();
        let rest: Vec<Card> = deck.iter().copied().filter(|c| c.suit == Swords || c.suit == Clubs).collect();
        let lines = score_round(&[coins, cups, rest], [0, 1, 1], 3);
        let line = |k| lines.iter().find(|l| l.kind == k).unwrap().points;
        assert_eq!(line(ScoreKind::Escovas), [0, 1, 1]);
        assert_eq!(line(ScoreKind::Cards), [0, 0, 1]);
        assert_eq!(line(ScoreKind::Coins), [1, 0, 0]);
        assert_eq!(line(ScoreKind::SetteBello), [1, 0, 0]);
        // nobody has all four suits
        assert_eq!(line(ScoreKind::Primiera), [0, 0, 0]);
    }
}
