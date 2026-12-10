//! Computer opponents: names, looks and strength. Bots are always marked
//! `SeatInfo.bot = true`, so the client can show that they are bots.

use std::collections::HashSet;

use escova_core::ai::Level;
use escova_core::card::Rng;
use escova_core::protocol::{Look, SeatInfo};

/// Friendly international names (all valid for `sanitize_name`), with a country code.
pub const BOT_NAMES: [(&str, &str); 40] = [
    ("Lucas", "BR"),
    ("Sofia", "IT"),
    ("Mateo", "AR"),
    ("Valentina", "CO"),
    ("Giulia", "IT"),
    ("Diego", "MX"),
    ("Camila", "CL"),
    ("Marco", "IT"),
    ("Lucia", "ES"),
    ("Pedro", "PT"),
    ("Beatriz", "BR"),
    ("Santiago", "UY"),
    ("Martina", "AR"),
    ("Joao", "BR"),
    ("Chiara", "IT"),
    ("Pablo", "ES"),
    ("Isabela", "BR"),
    ("Tomas", "CL"),
    ("Elena", "ES"),
    ("Rafael", "PT"),
    ("Luana", "BR"),
    ("Andres", "CO"),
    ("Francesca", "IT"),
    ("Nicolas", "AR"),
    ("Ines", "PT"),
    ("Gabriel", "BR"),
    ("Paula", "PE"),
    ("Matias", "PY"),
    ("Alessia", "IT"),
    ("Carmen", "MX"),
    ("Thiago", "BR"),
    ("Renata", "MX"),
    ("Hugo", "FR"),
    ("Emma", "US"),
    ("Noah", "CA"),
    ("Mia", "DE"),
    ("Leo", "BE"),
    ("Clara", "CH"),
    ("Daniel", "VE"),
    ("Julia", "PL"),
];

/// Ranked bot strength for a player with `trophies`.
pub fn level_for(trophies: i32, rng: &mut Rng) -> Level {
    match trophies {
        t if t < 300 => {
            if rng.chance(0.4) {
                Level::Easy
            } else {
                Level::Medium
            }
        }
        t if t < 900 => Level::Medium,
        t if t < 1800 => Level::Hard,
        _ => Level::Master,
    }
}

/// Picks a bot name not in `avoid` (lower-cased names: players online, seats taken).
pub fn pick_name(rng: &mut Rng, avoid: &HashSet<String>) -> (String, String) {
    let free: Vec<&(&str, &str)> = BOT_NAMES
        .iter()
        .filter(|(n, _)| !avoid.contains(&n.to_lowercase()))
        .collect();
    if !free.is_empty() {
        let (n, c) = *rng.pick(&free);
        return (n.to_string(), c.to_string());
    }
    // every name is in use: add digits
    let (n, c) = *rng.pick(&BOT_NAMES);
    (format!("{n}{}", 10 + rng.below(90)), c.to_string())
}

/// A random look; `level` is close to the reference player's level.
pub fn random_look(rng: &mut Rng, level: u16) -> Look {
    // frame 0..=3, weighted towards the plain ones
    let roll = rng.below(100);
    let frame = match roll {
        0..=54 => 0,
        55..=79 => 1,
        80..=93 => 2,
        _ => 3,
    };
    let lvl = level as i32 + rng.below(7) as i32 - 3;
    Look {
        avatar: rng.below(40) as u16,
        frame,
        card_back: rng.below(14) as u16,
        level: lvl.clamp(1, escova_core::protocol::LEVEL_MAX as i32) as u16,
    }
}

/// Seat info of a new bot whose trophies are around `trophies` (± 60).
pub fn seat_info(rng: &mut Rng, avoid: &HashSet<String>, trophies: i32, level: u16) -> SeatInfo {
    let (name, country) = pick_name(rng, avoid);
    let t = (trophies + rng.below(121) as i32 - 60).max(0);
    SeatInfo {
        name,
        country,
        look: random_look(rng, level),
        trophies: t,
        bot: true,
        connected: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use escova_core::protocol::sanitize_name;

    #[test]
    fn names_are_valid_and_unique() {
        let mut seen = HashSet::new();
        for (n, c) in BOT_NAMES {
            assert_eq!(sanitize_name(n).as_deref(), Some(n), "{n}");
            assert_eq!(c.len(), 2);
            assert!(seen.insert(n.to_lowercase()));
        }
    }

    #[test]
    fn avoids_names_in_use() {
        let mut rng = Rng::new(1);
        let avoid: HashSet<String> = BOT_NAMES
            .iter()
            .skip(1)
            .map(|(n, _)| n.to_lowercase())
            .collect();
        for _ in 0..20 {
            assert_eq!(pick_name(&mut rng, &avoid).0, BOT_NAMES[0].0);
        }
        let all: HashSet<String> = BOT_NAMES.iter().map(|(n, _)| n.to_lowercase()).collect();
        let (n, _) = pick_name(&mut rng, &all);
        assert!(!all.contains(&n.to_lowercase()));
        assert!(sanitize_name(&n).is_some());
    }

    #[test]
    fn looks_in_range() {
        let mut rng = Rng::new(5);
        for _ in 0..500 {
            let l = random_look(&mut rng, 2);
            assert!(
                l.avatar < 40 && l.frame < 4 && l.card_back < 14 && l.level >= 1 && l.level <= 5
            );
            let s = seat_info(&mut rng, &HashSet::new(), 10, 2);
            assert!(s.bot && s.connected && (0..=70).contains(&s.trophies));
        }
        assert_eq!(level_for(5000, &mut rng), Level::Master);
        assert_eq!(level_for(1000, &mut rng), Level::Hard);
        assert_eq!(level_for(500, &mut rng), Level::Medium);
    }
}
