//! Cartas, baralho de 40 cartas e gerador de números aleatórios.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};

static COLOR: AtomicBool = AtomicBool::new(true);
static SPANISH: AtomicBool = AtomicBool::new(false);

/// Baralho em uso: napolitano (padrão) ou espanhol. Só muda os nomes das figuras
/// (Fante → Sota) e a numeração impressa (8, 9, 10 → 10, 11, 12); os valores são os mesmos.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Deck {
    Napolitano,
    Espanhol,
}

pub fn set_deck(d: Deck) {
    SPANISH.store(d == Deck::Espanhol, Ordering::Relaxed);
}

pub fn deck() -> Deck {
    if SPANISH.load(Ordering::Relaxed) { Deck::Espanhol } else { Deck::Napolitano }
}

pub fn set_color(enabled: bool) {
    COLOR.store(enabled, Ordering::Relaxed);
}

pub fn color_enabled() -> bool {
    COLOR.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Suit {
    Ouros,
    Copas,
    Espadas,
    Paus,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Ouros, Suit::Copas, Suit::Espadas, Suit::Paus];

    pub fn name(self) -> &'static str {
        match self {
            Suit::Ouros => "Ouros",
            Suit::Copas => "Copas",
            Suit::Espadas => "Espadas",
            Suit::Paus => "Paus",
        }
    }

    /// Cor ANSI de cada naipe.
    fn ansi(self) -> &'static str {
        match self {
            Suit::Ouros => "1;33",
            Suit::Copas => "1;31",
            Suit::Espadas => "1;36",
            Suit::Paus => "1;32",
        }
    }
}

/// Uma carta do baralho de 40 cartas (Ouros, Copas, Espadas, Paus). `rank` vai de
/// 1 a 10 e é o valor para somar 15: Ás=1, 2..7 = número, Fante/Sota=8, Cavalo=9, Rei=10.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Card {
    pub rank: u8,
    pub suit: Suit,
}

impl Card {
    pub const fn new(rank: u8, suit: Suit) -> Self {
        Card { rank, suit }
    }

    pub fn value(self) -> u8 {
        self.rank
    }

    /// Número impresso na carta: napolitano 1–10; espanhol 1–7, 10, 11, 12.
    pub fn label(self) -> String {
        match deck() {
            Deck::Espanhol if self.rank > 7 => (self.rank + 2).to_string(),
            _ => self.rank.to_string(),
        }
    }

    pub fn rank_name(self) -> &'static str {
        if self.rank == 8 && deck() == Deck::Espanhol {
            return "Sota";
        }
        ["Ás", "2", "3", "4", "5", "6", "7", "Fante", "Cavalo", "Rei"][(self.rank - 1) as usize]
    }

    /// O 7 de ouros.
    pub fn is_sete_belo(self) -> bool {
        self.rank == 7 && self.suit == Suit::Ouros
    }

    /// Valor da carta na contagem da "primeira".
    pub fn primeira_value(self) -> u32 {
        match self.rank {
            7 => 21,
            6 => 18,
            1 => 16,
            5 => 15,
            4 => 14,
            3 => 13,
            2 => 12,
            _ => 10, // Fante, Cavalo, Rei
        }
    }

    /// Representação curta e colorida para o terminal, ex.: "[Fante(8) Copas]".
    pub fn pretty(self) -> String {
        let val = if self.rank > 7 { format!("({})", self.rank) } else { String::new() };
        let text = format!("[{}{} {}]", self.rank_name(), val, self.suit.name());
        if !color_enabled() {
            return text;
        }
        if self.is_sete_belo() {
            format!("\x1b[1;4;33m{}\x1b[0m", text)
        } else {
            format!("\x1b[{}m{}\x1b[0m", self.suit.ansi(), text)
        }
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} de {}", self.rank_name(), self.suit.name())
    }
}

pub fn pretty_list(cards: &[Card]) -> String {
    cards.iter().map(|c| c.pretty()).collect::<Vec<_>>().join(" ")
}

/// Baralho de 40 cartas.
pub fn new_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(40);
    for suit in Suit::ALL {
        for rank in 1..=10 {
            deck.push(Card::new(rank, suit));
        }
    }
    deck
}

/// Gerador xorshift64* — simples e sem dependências.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
        if r.0 == 0 {
            r.0 = 0xDEAD_BEEF;
        }
        r.next_u64();
        r
    }

    pub fn from_time() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(42);
        Rng::new(nanos)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}
