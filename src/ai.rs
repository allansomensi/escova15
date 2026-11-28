//! Jogador computador com quatro níveis.
//!
//! * Fácil: às vezes deixa passar capturas e não pensa em defesa.
//! * Médio: guloso, valoriza escova/sete belo/setes/ouros e evita mesa "escovável".
//! * Difícil: conta as cartas que ainda não apareceram e estima a chance real de o
//!   adversário fazer escova na mesa que sobra.
//! * Mestre: como o difícil, mas avalia a melhor resposta esperada do adversário
//!   (busca de 2 lances com as cartas desconhecidas).

use serde::{Deserialize, Serialize};

use crate::card::{Card, Rng, Suit};
use crate::rules::{find_captures, table_sum, Move};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Level {
    Facil,
    Medio,
    Dificil,
    Mestre,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Facil, Level::Medio, Level::Dificil, Level::Mestre];
}

fn card_worth(c: Card) -> f64 {
    let mut v = 1.0;
    if c.suit == Suit::Ouros {
        v += 1.5;
    }
    if c.is_sete_belo() {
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

/// Soma da mesa em que o próximo jogador pode fazer escova com uma única carta.
fn sweepable(sum: u32) -> bool {
    (5..=14).contains(&sum)
}

/// Informação extra para os níveis altos.
pub struct Knowledge<'a> {
    /// Cartas que este jogador ainda não viu (mãos alheias + baralho).
    pub unseen: &'a [Card],
    /// Quantas cartas o próximo adversário tem na mão.
    pub opp_hand: usize,
}

/// Probabilidade de o adversário ter pelo menos uma carta de valor `v`.
fn p_has_value(k: &Knowledge, v: u32) -> f64 {
    if !(1..=10).contains(&v) || k.unseen.is_empty() || k.opp_hand == 0 {
        return 0.0;
    }
    let n = k.unseen.len() as f64;
    let c = k.unseen.iter().filter(|c| c.value() as u32 == v).count() as f64;
    if c == 0.0 {
        return 0.0;
    }
    // hipergeométrica aproximada: 1 - P(nenhuma das h cartas tem valor v)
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

/// Melhor ganho que uma carta de valor `v` (naipe desconhecido) obtém numa mesa.
fn best_gain_for_value(v: u32, table: &[Card]) -> f64 {
    let probe = Card::new(v as u8, Suit::Paus);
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

/// Escolhe a jogada para `level`. `rng` dá variedade aos níveis baixos.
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
        // deixar a carta na mesa
        let mut rest = table.to_vec();
        rest.push(card);
        let mut score = -card_worth(card) * 2.0 + card.value() as f64 * 0.1;
        score -= risk(total + card.value() as u32, &rest, level, know) * if level == Level::Facil { 0.0 } else { 1.0 };
        if level == Level::Medio && sweepable(total + card.value() as u32) {
            score -= 18.0;
        }
        options.push((score, Move { hand_idx: hi, capture: None }));
    }

    if options.is_empty() {
        return Move { hand_idx: 0, capture: None };
    }
    if level == Level::Facil {
        // 35% das vezes joga uma opção qualquer; às vezes "não vê" capturas
        if rng.below(100) < 35 {
            let i = rng.below(options.len());
            return options.swap_remove(i).1;
        }
    }
    options.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    if level == Level::Medio && options.len() > 1 && rng.below(100) < 8 {
        return options.swap_remove(1).1;
    }
    options.swap_remove(0).1
}

/// Penalidade por deixar a mesa com soma `sum` e cartas `rest`.
fn risk(sum: u32, rest: &[Card], level: Level, know: Option<&Knowledge>) -> f64 {
    match (level, know) {
        (Level::Facil, _) => 0.0,
        (Level::Medio, _) | (_, None) => {
            if sweepable(sum) { 12.0 } else { 0.0 }
        }
        (Level::Dificil, Some(k)) => {
            if sweepable(sum) { p_has_value(k, 15 - sum) * 55.0 } else { 0.0 }
        }
        (Level::Mestre, Some(k)) => {
            // resposta esperada do adversário considerando todos os valores possíveis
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

/// Compatibilidade: jogada de nível médio, sem aleatoriedade.
pub fn choose_move(hand: &[Card], table: &[Card]) -> Move {
    let mut rng = Rng::new(1);
    let total = table_sum(table);
    let _ = total;
    let mut best = Move { hand_idx: 0, capture: None };
    let mut best_score = f64::MIN;
    for (hi, &card) in hand.iter().enumerate() {
        for cap in find_captures(card, table) {
            let taken: f64 = cap.iter().map(|&i| card_worth(table[i])).sum::<f64>() + card_worth(card);
            let taken_sum: u32 = cap.iter().map(|&i| table[i].value() as u32).sum();
            let mut score = 10.0 + taken;
            if cap.len() == table.len() {
                score += 100.0;
            } else if sweepable(table_sum(table) - taken_sum) {
                score -= 12.0;
            }
            if score > best_score {
                best_score = score;
                best = Move { hand_idx: hi, capture: Some(cap) };
            }
        }
        let mut score = -card_worth(card) * 2.0;
        if sweepable(table_sum(table) + card.value() as u32) {
            score -= 30.0;
        }
        score += card.value() as f64 * 0.1;
        if score > best_score {
            best_score = score;
            best = Move { hand_idx: hi, capture: None };
        }
    }
    let _ = &mut rng;
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Suit::*;

    #[test]
    fn takes_escova() {
        let table = vec![Card::new(3, Paus), Card::new(5, Copas)];
        let hand = vec![Card::new(2, Paus), Card::new(7, Espadas), Card::new(10, Copas)];
        let mv = choose_move(&hand, &table);
        assert_eq!(mv.hand_idx, 1);
        assert_eq!(mv.capture.map(|c| c.len()), Some(2));
        for level in [Level::Medio, Level::Dificil, Level::Mestre] {
            let mut rng = Rng::new(3);
            let mv = choose(&hand, &table, level, None, &mut rng);
            assert_eq!(mv.hand_idx, 1, "{:?}", level);
        }
    }

    #[test]
    fn grabs_sete_belo() {
        let table = vec![Card::new(7, Ouros), Card::new(4, Paus), Card::new(10, Paus)];
        let hand = vec![Card::new(8, Copas), Card::new(1, Espadas)];
        let mv = choose_move(&hand, &table);
        assert_eq!(mv.hand_idx, 0);
        assert_eq!(mv.capture, Some(vec![0]));
    }
}
