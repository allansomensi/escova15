//! Rules parity: replays 240 AI-vs-AI games (2 and 4 players, every hand size) and compares
//! a hash of every event with the recorded trace (`parity.txt`). Any change to the rules,
//! the engine, the AI or the RNG breaks this test. The trace started as the one of the
//! original implementation and was recorded again when the sopro (the forgotten 15) became
//! a rule: after a change that is meant, `ESCOVA_PARITY_WRITE=1 cargo test -p escova-core
//! --test parity` records it anew.

use std::fmt::Write;

use escova_core::ai::Level;
use escova_core::card::{Card, Rng, Suit};
use escova_core::engine::{Event, Match, MatchConfig, Phase};
use escova_core::rules::ScoreKind;

fn c(card: &Card) -> String {
    let s = match card.suit {
        Suit::Coins => 'o',
        Suit::Cups => 'c',
        Suit::Swords => 'e',
        Suit::Clubs => 'p',
    };
    format!("{}{}", card.rank, s)
}

fn list(cards: &[Card]) -> String {
    cards.iter().map(c).collect::<Vec<_>>().join(",")
}

/// Score kinds with their names in the original implementation.
fn kind(k: ScoreKind) -> &'static str {
    match k {
        ScoreKind::Escovas => "Escovas",
        ScoreKind::Cards => "Cartas",
        ScoreKind::Coins => "Ouros",
        ScoreKind::SetteBello => "SeteBelo",
        ScoreKind::Sevens => "Setes",
        ScoreKind::Primiera => "Primeira",
    }
}

fn norm(e: &Event, out: &mut String) {
    match e {
        Event::RoundStart { round, dealer, scores } => write!(out, "R{} d{} {:?};", round, dealer, &scores[..2]),
        Event::Deal { hands, table, deck_left } => {
            let h: Vec<String> = hands
                .iter()
                .map(|h| h.iter().map(|x| x.map(|x| c(&x)).unwrap_or("?".into())).collect::<Vec<_>>().join(","))
                .collect();
            write!(out, "D[{}] t[{}] {};", h.join("|"), list(table), deck_left)
        }
        Event::InitialEscova { dealer, count, cards } => write!(out, "IE{} {} [{}];", dealer, count, list(cards)),
        Event::Turn { player } => write!(out, "T{};", player),
        Event::Play { player, card, taken, escova, auto } => write!(out, "P{} {} [{}] {} {};", player, c(card), list(taken), escova, auto),
        Event::Collect { player, card, taken, escova } => write!(out, "C{} {} [{}] {};", player, c(card), list(taken), escova),
        Event::Leftovers { player, cards } => write!(out, "L{} [{}];", player, list(cards)),
        Event::RoundEnd { lines, scores } => {
            let l: Vec<String> = lines.iter().map(|l| format!("{}{:?}{:?}", kind(l.kind), &l.values[..2], &l.points[..2])).collect();
            write!(out, "RE {} {:?};", l.join(","), &scores[..2])
        }
        Event::GameEnd { winner, scores } => write!(out, "G{} {:?};", winner, &scores[..2]),
    }
    .unwrap();
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[test]
fn rules_match_original_implementation() {
    let expected = include_str!("parity.txt");
    let mut lines = Vec::new();
    for seed in 0..60u64 {
        for (players, hs) in [(2usize, 3usize), (4, 3), (4, 9), (4, 10)] {
            let cfg = MatchConfig { players, target: 16, sevens: seed % 2 == 0, hand_size: hs };
            let mut rng = Rng::new(seed * 7919 + 13);
            let mut m = Match::new(cfg, seed as usize);
            let mut trace = String::new();
            loop {
                for e in m.start_round(&mut rng) {
                    norm(&e, &mut trace);
                }
                while m.phase == Phase::Playing {
                    let lvl = Level::ALL[(m.turn + seed as usize) % 4];
                    let p = m.turn;
                    if let Some(take) = m.ai_collect(lvl, &mut rng) {
                        for e in m.collect(p, &take).unwrap() {
                            norm(&e, &mut trace);
                        }
                    }
                    let (card, take) = m.ai_move(lvl, &mut rng);
                    for e in m.play(p, card, &take, false).unwrap() {
                        norm(&e, &mut trace);
                    }
                }
                if m.phase == Phase::GameOver {
                    break;
                }
            }
            lines.push(format!("{} {} {} {:016x}", seed, players, hs, fnv(&trace)));
        }
    }
    let got = lines.join("\n");
    if std::env::var_os("ESCOVA_PARITY_WRITE").is_some() {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity.txt"), format!("{got}\n")).unwrap();
        return;
    }
    for (a, b) in expected.trim().lines().zip(got.lines()) {
        assert_eq!(a, b, "game diverged from the original rules");
    }
    assert_eq!(expected.trim().lines().count(), got.lines().count());
}
