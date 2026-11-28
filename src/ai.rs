//! Jogador computador: heurística gulosa que valoriza escovas, sete belo,
//! setes, ouros e evita deixar a mesa "escovável" para o adversário.

use crate::card::{Card, Suit};
use crate::rules::{find_captures, table_sum, Move};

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

pub fn choose_move(hand: &[Card], table: &[Card]) -> Move {
    let total = table_sum(table);
    let mut best = Move { hand_idx: 0, capture: None };
    let mut best_score = f64::MIN;

    for (hi, &card) in hand.iter().enumerate() {
        for cap in find_captures(card, table) {
            let taken: f64 = cap.iter().map(|&i| card_worth(table[i])).sum::<f64>() + card_worth(card);
            let taken_sum: u32 = cap.iter().map(|&i| table[i].value() as u32).sum();
            let mut score = 10.0 + taken;
            if cap.len() == table.len() {
                score += 100.0; // escova!
            } else if sweepable(total - taken_sum) {
                score -= 12.0;
            }
            if score > best_score {
                best_score = score;
                best = Move { hand_idx: hi, capture: Some(cap) };
            }
        }

        // Descartar esta carta na mesa.
        let mut score = -card_worth(card) * 2.0;
        if sweepable(total + card.value() as u32) {
            score -= 30.0;
        }
        // Cartas altas são mais difíceis de combinar depois; prefira se livrar delas.
        score += card.value() as f64 * 0.1;
        if score > best_score {
            best_score = score;
            best = Move { hand_idx: hi, capture: None };
        }
    }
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
