//! Regras puras: combinações que somam 15, escova inicial e contagem de pontos.

use crate::card::{Card, Suit};
use serde::{Deserialize, Serialize};

/// Uma jogada: carta da mão e, opcionalmente, as cartas da mesa a levar.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub hand_idx: usize,
    /// Índices das cartas da mesa a capturar; `None` = deixar a carta na mesa.
    pub capture: Option<Vec<usize>>,
}

/// Jogadores 0 e 2 formam a dupla 0; 1 e 3 formam a dupla 1.
/// No jogo de 2, cada jogador é sua própria "dupla".
pub fn team_of(player: usize) -> usize {
    player % 2
}

/// Todos os subconjuntos (índices) de `cards` cuja soma é exatamente `target`.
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

/// Combinações da mesa que, junto com a carta jogada, somam 15.
pub fn find_captures(card: Card, table: &[Card]) -> Vec<Vec<usize>> {
    subsets_with_sum(table, 15 - card.value() as u32)
}

/// Escovas feitas pelo distribuidor com as 4 cartas iniciais da mesa:
/// soma 15 → 1 escova; soma 30 dividida em dois grupos de 15 → 2 escovas.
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

/// Pontuação da primeira: soma da melhor carta de cada naipe.
/// `None` se faltar algum naipe (não concorre).
pub fn primeira(cards: &[Card]) -> Option<u32> {
    let mut total = 0;
    for suit in Suit::ALL {
        let best = cards.iter().filter(|c| c.suit == suit).map(|c| c.primeira_value()).max()?;
        total += best;
    }
    Some(total)
}

/// Item da contagem de pontos de uma rodada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScoreKind {
    Escovas,
    Cartas,
    Ouros,
    SeteBelo,
    Setes,
    Primeira,
}

/// Linha do placar da rodada. `values` traz o número de cada dupla
/// (escovas, cartas, ouros, 1/0 para o sete belo, setes, pontos da primeira;
/// -1 = não concorre na primeira).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoreLine {
    pub kind: ScoreKind,
    pub values: [i32; 2],
    pub points: [u32; 2],
}

impl ScoreLine {
    pub fn label_pt(&self) -> &'static str {
        match self.kind {
            ScoreKind::Escovas => "Escovas",
            ScoreKind::Cartas => "Cartas (maioria)",
            ScoreKind::Ouros => "Ouros (maioria)",
            ScoreKind::SeteBelo => "Sete Belo (7 Ouros)",
            ScoreKind::Setes => "Setes (maioria)",
            ScoreKind::Primeira => "Primeira",
        }
    }

    pub fn detail_pt(&self, t: usize) -> String {
        let v = self.values[t];
        match self.kind {
            ScoreKind::SeteBelo => if v > 0 { "sim".into() } else { "-".into() },
            ScoreKind::Primeira if v < 0 => "sem naipe".into(),
            _ => v.to_string(),
        }
    }
}

fn majority(a: usize, b: usize) -> [u32; 2] {
    use std::cmp::Ordering::*;
    match a.cmp(&b) {
        Greater => [1, 0],
        Less => [0, 1],
        Equal => [0, 0],
    }
}

pub fn score_round(captured: &[Vec<Card>; 2], escovas: [u32; 2], count_setes: bool) -> Vec<ScoreLine> {
    let mut lines = Vec::new();
    let line = |kind, a: usize, b: usize, points| ScoreLine { kind, values: [a as i32, b as i32], points };

    lines.push(line(ScoreKind::Escovas, escovas[0] as usize, escovas[1] as usize, escovas));
    let n = [captured[0].len(), captured[1].len()];
    lines.push(line(ScoreKind::Cartas, n[0], n[1], majority(n[0], n[1])));
    let ouros = |t: usize| captured[t].iter().filter(|c| c.suit == Suit::Ouros).count();
    let o = [ouros(0), ouros(1)];
    lines.push(line(ScoreKind::Ouros, o[0], o[1], majority(o[0], o[1])));
    let belo = |t: usize| captured[t].iter().any(|c| c.is_sete_belo()) as usize;
    let b = [belo(0), belo(1)];
    lines.push(line(ScoreKind::SeteBelo, b[0], b[1], [b[0] as u32, b[1] as u32]));
    if count_setes {
        let setes = |t: usize| captured[t].iter().filter(|c| c.rank == 7).count();
        let s = [setes(0), setes(1)];
        lines.push(line(ScoreKind::Setes, s[0], s[1], majority(s[0], s[1])));
    }
    let p = [primeira(&captured[0]), primeira(&captured[1])];
    let points = match (p[0], p[1]) {
        (Some(a), Some(b)) => majority(a as usize, b as usize),
        (Some(_), None) => [1, 0],
        (None, Some(_)) => [0, 1],
        (None, None) => [0, 0],
    };
    let pv = |x: Option<u32>| x.map(|v| v as i32).unwrap_or(-1);
    lines.push(ScoreLine { kind: ScoreKind::Primeira, values: [pv(p[0]), pv(p[1])], points });
    lines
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
        let table = vec![c(5, Paus), c(3, Copas), c(2, Ouros), c(10, Espadas)];
        let caps = find_captures(c(5, Ouros), &table); // precisa somar 10
        // 5+3+2 e K(10)
        assert_eq!(caps.len(), 2);
        for cap in caps {
            let s: u32 = cap.iter().map(|&i| table[i].value() as u32).sum();
            assert_eq!(s + 5, 15);
        }
    }

    #[test]
    fn no_capture() {
        let table = vec![c(10, Paus), c(9, Copas)];
        assert!(find_captures(c(1, Ouros), &table).is_empty());
    }

    #[test]
    fn initial_escovas() {
        assert_eq!(initial_table_escovas(&[c(1, Paus), c(2, Paus), c(5, Paus), c(7, Paus)]), 1);
        assert_eq!(initial_table_escovas(&[c(10, Paus), c(5, Paus), c(8, Copas), c(7, Paus)]), 2);
        // soma 30 mas sem como formar 15: 10+10+9+1
        assert_eq!(initial_table_escovas(&[c(10, Paus), c(10, Copas), c(9, Paus), c(1, Paus)]), 0);
        assert_eq!(initial_table_escovas(&[c(1, Paus), c(2, Paus), c(3, Paus), c(4, Paus)]), 0);
    }

    #[test]
    fn primeira_requires_all_suits() {
        assert_eq!(primeira(&[c(7, Ouros), c(7, Copas), c(7, Espadas)]), None);
        assert_eq!(primeira(&[c(7, Ouros), c(7, Copas), c(7, Espadas), c(7, Paus)]), Some(84));
        assert_eq!(primeira(&[c(6, Ouros), c(1, Copas), c(10, Espadas), c(5, Paus), c(2, Paus)]), Some(18 + 16 + 10 + 15));
    }

    #[test]
    fn full_scoring() {
        let deck = new_deck();
        let a: Vec<Card> = deck.iter().copied().filter(|c| c.suit == Ouros || c.rank == 7).collect();
        let b: Vec<Card> = deck.iter().copied().filter(|c| !(c.suit == Ouros || c.rank == 7)).collect();
        let lines = score_round(&[a, b], [2, 1], true);
        let total: [u32; 2] = lines.iter().fold([0, 0], |acc, l| [acc[0] + l.points[0], acc[1] + l.points[1]]);
        // A: 2 escovas + ouros + belo + setes + primeira (B não tem ouros) ; cartas 13 x 27 → B
        assert_eq!(total, [6, 2]);
    }
}
