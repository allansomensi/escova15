//! Cards, the 40-card deck and a small deterministic RNG.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// The four suits of the Italian/Spanish 40-card deck.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Suit {
    /// Ouros / Denari / Oros.
    Coins,
    /// Copas / Coppe.
    Cups,
    /// Espadas / Spade.
    Swords,
    /// Paus / Bastoni / Bastos.
    Clubs,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Coins, Suit::Cups, Suit::Swords, Suit::Clubs];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Suit {
        Suit::ALL[i % 4]
    }
}

/// One card of the 40-card deck. `rank` goes from 1 to 10 and is also the value used to
/// add up to 15: Ace=1, 2..7 = face value, Jack (Fante/Sota)=8, Knight (Cavallo/Caballo)=9,
/// King (Re/Rey)=10.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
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

    /// Compact id in 0..40 (suit * 10 + rank - 1). Used on the wire and for texture lookup.
    pub fn id(self) -> u8 {
        self.suit as u8 * 10 + (self.rank - 1)
    }

    pub fn from_id(id: u8) -> Option<Card> {
        if id >= 40 {
            return None;
        }
        Some(Card::new(id % 10 + 1, Suit::from_index((id / 10) as usize)))
    }

    /// The seven of coins ("Sete Belo" / "Settebello" / "Siete de Oros").
    pub fn is_settebello(self) -> bool {
        self.rank == 7 && self.suit == Suit::Coins
    }

    /// Card value for the "primiera" count.
    pub fn primiera_value(self) -> u32 {
        match self.rank {
            7 => 21,
            6 => 18,
            1 => 16,
            5 => 15,
            4 => 14,
            3 => 13,
            2 => 12,
            _ => 10, // Jack, Knight, King
        }
    }

    /// Short debug label such as "7C" (seven of coins).
    pub fn short(self) -> String {
        let s = ['C', 'U', 'S', 'B'][self.suit as usize];
        format!("{}{}", self.rank, s)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.short())
    }
}

impl Serialize for Card {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(self.id())
    }
}

impl<'de> Deserialize<'de> for Card {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = u8::deserialize(d)?;
        Card::from_id(id).ok_or_else(|| serde::de::Error::custom("invalid card id"))
    }
}

/// A fresh, ordered 40-card deck.
pub fn new_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(40);
    for suit in Suit::ALL {
        for rank in 1..=10 {
            deck.push(Card::new(rank, suit));
        }
    }
    deck
}

/// xorshift64* generator: tiny, fast and deterministic across platforms. Serializable, so
/// a paused match goes on with the same deals and the same computer moves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

    /// Uniform integer in `0..n` (`n` > 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// Uniform float in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }

    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_roundtrip() {
        for c in new_deck() {
            assert_eq!(Card::from_id(c.id()), Some(c));
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Card>(&json).unwrap(), c);
        }
        assert!(Card::from_id(40).is_none());
    }
}
