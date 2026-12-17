//! Saves from before seals (0.2.8 and older) are plain JSON. So that nobody who played
//! offline loses their progress on updating, the first version with seals takes such a save
//! once, on a device that has no sealed save yet (see [`super::load`]).
//!
//! A plain file can also be written by hand, so what it gives is bounded: what came after
//! 0.2.8 is dropped, what the server keeps comes back from the server, the numbers a hand
//! could raise stay within what months of honest play give, and the rewards they would
//! unlock are paid at once, within the same bounds. Whoever deletes their sealed save to
//! write a plain one starts again from those bounds at most, and only until [`UNTIL`].

use std::collections::BTreeSet;

use super::Save;
use crate::data::{xp_need, Item, Source, ACHIEVEMENTS, VENUE_COUNT};

// The bounds are those of the heaviest play since the first release (6 December 2026): a
// day of play pays about two hundred coins, and nobody played 0.2.x for more than a few weeks.

/// Until when a plain save is taken (unix seconds: 1 July 2027, UTC). Every player then had
/// six months to update, and no plain file is ever taken again.
pub const UNTIL: u64 = 1_814_400_000;
/// The most coins an imported save keeps.
pub const COINS_MAX: i64 = 15_000;
/// The highest level an imported save keeps (some 250 matches).
pub const LEVEL_MAX: u32 = 25;
/// The shop pieces an imported save keeps, the cheapest first, up to this total price.
pub const SHOP_VALUE_MAX: i64 = 20_000;

/// Whether a plain save may still be taken at `now` (unix seconds).
pub fn open(now: u64) -> bool {
    now < UNTIL
}

/// The progress a plain save from 0.2.8 or older gives, within bounds.
pub fn import(mut s: Save) -> Save {
    s.fix();
    // what came after 0.2.8: a save from then cannot hold it
    s.stats.bello_escovas = 0;
    s.stats.visits = 0;
    s.journey.hidden_met.clear();
    s.journey.hidden_beaten.clear();
    s.daily.deal = None;
    s.daily.visitor = None;
    s.daily.visitor_done = false;
    // 0.2.8 paid the tutorial whenever it was played
    s.tutorial_paid |= s.tutorial_done;
    // what the server keeps comes back from it when the account connects (and a player who
    // never went online has none of it)
    s.online.best_trophies = 0;
    s.tour.online_arena_best = 0;
    s.tour.online_podiums = [0; 3];
    if s.online.token.is_none() {
        s.online.trophies = 0;
        s.online.wins = 0;
        s.online.losses = 0;
    }
    // the level
    s.level = s.level.min(LEVEL_MAX);
    s.xp = s.xp.min(xp_need(s.level).saturating_sub(1));
    // the pieces: those the progress kept unlocks, and shop pieces up to a total price
    let mut shop: Vec<Item> = s.owned.iter().copied().filter(|i| i.source() == Source::Shop).collect();
    shop.sort_by_key(|i| (i.price().unwrap_or(0), *i));
    let mut kept = BTreeSet::new();
    let mut budget = SHOP_VALUE_MAX;
    for it in shop {
        let p = it.price().unwrap_or(0);
        if p > budget {
            break;
        }
        budget -= p;
        kept.insert(it);
    }
    let (level, venue, account) = (s.level, s.journey.venue(), s.online.token.is_some());
    let cleared = s.journey.cleared.clone();
    s.owned.retain(|it| match it.source() {
        Source::Start => true,
        Source::Shop => kept.contains(it),
        Source::Level(l) => level >= l,
        Source::Venue(v) => venue >= v,
        Source::Stage(k) => cleared.get(k).copied().unwrap_or(false),
        // the leagues are the account's, on the server
        Source::League(_) => account,
        // the secret masters came after 0.2.8
        Source::Hidden(_) => false,
    });
    let owned = s.owned.clone();
    s.fresh.retain(|it| owned.contains(it));
    // the rewards waiting to be claimed are paid now, within the bounds of the coins: what a
    // hand put in the numbers they count cannot pay later
    for v in 0..VENUE_COUNT {
        for m in 0..3 {
            s.claim_milestone(v, m);
        }
    }
    // (each round claims at least one tier: the coins it pays can reach another)
    while s.ach_claimable() > 0 {
        for i in 0..ACHIEVEMENTS.len() {
            s.claim_ach(i);
        }
    }
    s.coins = s.coins.min(COINS_MAX);
    s.fix();
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Kind;

    /// What a player of 0.2.8 had after a few weeks offline.
    fn honest() -> Save {
        let mut s = Save { coins: 1_850, level: 9, xp: 70, tutorial_done: true, ..Default::default() };
        s.stats.matches = 60;
        s.stats.wins = 34;
        s.stats.escovas = 41;
        for k in 0..4 {
            s.journey.cleared[k] = true;
            s.journey.stars[k] = 2;
        }
        let shop: Vec<Item> = Item::all().into_iter().filter(|i| i.source() == Source::Shop && i.price() == Some(600)).take(2).collect();
        s.owned.extend(shop);
        s.fix();
        s
    }

    #[test]
    fn an_honest_save_keeps_its_progress() {
        let s = honest();
        let pending: i64 = (0..ACHIEVEMENTS.len()).flat_map(|i| (s.ach_claimed(i)..s.ach_reached(i)).map(crate::data::ach_reward)).sum::<i64>()
            + (0..VENUE_COUNT).flat_map(|v| (0..3).map(move |m| (v, m))).filter(|&(v, m)| s.milestone_ready(v, m)).map(|(v, m)| crate::data::venue_star_reward(v, m)).sum::<i64>();
        let got = import(s.clone());
        assert_eq!((got.level, got.xp), (s.level, s.xp));
        assert_eq!(got.journey.cleared, s.journey.cleared);
        assert_eq!(got.journey.stars, s.journey.stars);
        assert_eq!(got.owned, s.owned);
        // the rewards that waited are paid, and nothing is left to claim
        assert_eq!(got.coins, s.coins + pending);
        assert_eq!((got.ach_claimable(), got.milestones_claimable()), (0, 0));
        assert!(got.tutorial_paid);
    }

    #[test]
    fn a_save_written_by_hand_gives_no_more_than_the_bounds() {
        let mut s = honest();
        s.coins = 9_999_999;
        s.level = 60;
        s.xp = 50_000;
        s.stats.wins = 1_000_000;
        s.stats.matches = 1_000_000;
        s.stats.coins_earned = i64::MAX / 4;
        s.stats.bello_escovas = 500;
        s.journey.hidden_beaten.extend([0, 1, 2]);
        s.online.best_trophies = 9_000;
        s.owned.extend(Item::all());
        let got = import(s);
        assert!(got.coins <= COINS_MAX, "{}", got.coins);
        assert!(got.level <= LEVEL_MAX && got.xp < xp_need(got.level));
        assert_eq!((got.stats.bello_escovas, got.online.best_trophies), (0, 0));
        assert!(got.journey.hidden_beaten.is_empty());
        let shop: i64 = got.owned.iter().filter(|i| i.source() == Source::Shop).filter_map(|i| i.price()).sum();
        assert!(shop <= SHOP_VALUE_MAX, "{shop}");
        assert!(got.owned.iter().all(|i| !matches!(i.source(), Source::Hidden(_) | Source::League(_))));
        // nothing is left to claim past the bounds
        assert_eq!((got.ach_claimable(), got.milestones_claimable()), (0, 0));
        // what is worn is still owned
        assert!(got.owned.contains(&Item::new(Kind::Avatar, got.profile.avatar)));
    }

    #[test]
    fn plain_saves_are_taken_only_until_the_date() {
        assert!(open(UNTIL - 1));
        assert!(!open(UNTIL));
    }
}
