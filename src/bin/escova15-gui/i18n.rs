//! Idiomas: português (Brasil), espanhol e inglês.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use escova15::card::{deck, Card, Deck, Suit};

use crate::save::Lang;

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}

fn lang() -> usize {
    LANG.load(Ordering::Relaxed) as usize
}

include!("strings.rs");

fn table() -> &'static HashMap<&'static str, [&'static str; 3]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 3]>> = OnceLock::new();
    T.get_or_init(|| STRINGS.iter().map(|(k, pt, es, en)| (*k, [*pt, *es, *en])).collect())
}

pub fn tr(key: &str) -> String {
    match table().get(key) {
        Some(v) => v[lang()].to_string(),
        None => key.to_string(),
    }
}

pub fn trf(key: &str, args: &[&str]) -> String {
    let mut s = tr(key);
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{}}}", i), a);
    }
    s
}

pub fn card_name(c: Card) -> String {
    let l = lang();
    let esp = deck() == Deck::Espanhol;
    let rank = match (c.rank, l) {
        (1, 0) => "Ás".to_string(),
        (1, 1) => "As".to_string(),
        (1, _) => "Ace".to_string(),
        (8, 0) => if esp { "Sota" } else { "Fante" }.to_string(),
        (8, 1) => "Sota".to_string(),
        (8, _) => "Jack".to_string(),
        (9, 0) => "Cavalo".to_string(),
        (9, 1) => "Caballo".to_string(),
        (9, _) => "Knight".to_string(),
        (10, 0) => "Rei".to_string(),
        (10, 1) => "Rey".to_string(),
        (10, _) => "King".to_string(),
        (r, _) => r.to_string(),
    };
    let suit = match (c.suit, l) {
        (Suit::Ouros, 0) => "Ouros",
        (Suit::Copas, 0) => "Copas",
        (Suit::Espadas, 0) => "Espadas",
        (Suit::Paus, 0) => "Paus",
        (Suit::Ouros, 1) => "Oros",
        (Suit::Copas, 1) => "Copas",
        (Suit::Espadas, 1) => "Espadas",
        (Suit::Paus, 1) => "Bastos",
        (Suit::Ouros, _) => "Coins",
        (Suit::Copas, _) => "Cups",
        (Suit::Espadas, _) => "Swords",
        (Suit::Paus, _) => "Clubs",
    };
    match l {
        2 => format!("{} of {}", rank, suit),
        _ => format!("{} de {}", rank, suit),
    }
}

/// Nome do avatar: a figura do baralho (rostos) ou o emblema.
pub fn avatar_name(id: u32) -> String {
    if id < 12 {
        let suit = [Suit::Ouros, Suit::Copas, Suit::Espadas, Suit::Paus][(id / 3) as usize % 4];
        card_name(Card::new(8 + (id % 3) as u8, suit))
    } else {
        tr(&format!("av_{}", id))
    }
}

pub fn country_name(code: &str) -> String {
    match crate::content::country(code) {
        Some(c) => [c.1, c.2, c.3][lang()].to_string(),
        None => code.to_string(),
    }
}

/// Texto das regras: (texto, é_título).
pub fn rules_text() -> Vec<(String, bool)> {
    (1..=14)
        .map(|i| {
            let k = format!("rules_{}", i);
            let t = tr(&k);
            let head = t.starts_with('#');
            (t.trim_start_matches('#').trim().to_string(), head)
        })
        .filter(|(t, _)| !t.is_empty() && !t.starts_with("rules_"))
        .collect()
}
