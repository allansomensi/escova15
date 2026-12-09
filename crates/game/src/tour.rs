//! Offline tournaments: the Cup, an eight-player knockout bracket against bots, and the
//! Arena, as many short matches as fit in twenty minutes of play, scored by wins and
//! streaks. Everything here is plain data kept in the save, so a tournament survives a
//! restart and travels with the cloud save.

use escova_core::ai::Level;
use escova_core::card::Rng;
use serde::{Deserialize, Serialize};

use crate::data::{self, JOURNEY, STAGES_PER_VENUE};
use crate::i18n::tr;

/// Entrants in a Cup.
pub const CUP_SIZE: usize = 8;
/// Rounds of a Cup: quarterfinal, semifinal, final.
pub const CUP_ROUNDS: usize = 3;
/// Points a Cup match is played to.
pub const CUP_TARGET: u32 = escova_core::engine::TARGET;
/// Coins for winning each round of a Cup, per tier (the last one is the title).
pub const CUP_COINS: [[i64; CUP_ROUNDS]; 4] = [[15, 25, 60], [25, 40, 100], [40, 65, 160], [60, 100, 260]];
/// Extra experience for lifting each Cup.
pub const CUP_XP: [u32; 4] = [40, 60, 90, 140];

/// Seconds of play an Arena lasts. The clock only runs during Arena matches, and the match
/// in progress when it runs out is played to the end.
pub const ARENA_SECONDS: f32 = 45.0 * 60.0;
/// Points an Arena match is played to.
pub const ARENA_TARGET: u32 = escova_core::engine::TARGET;
/// Arena points for a win, by difficulty.
pub const ARENA_WIN: [u32; 4] = [2, 3, 4, 6];
/// Wins in a row from which every win earns one more point.
pub const ARENA_STREAK_FROM: u32 = 3;
/// Points for the bronze, silver and gold medals.
pub const ARENA_MEDALS: [u32; 3] = [8, 16, 24];
/// Coins per Arena point when the Arena ends, and the medal bonus.
pub const ARENA_COINS_PER_POINT: i64 = 4;
pub const ARENA_MEDAL_COINS: [i64; 3] = [40, 90, 180];

pub fn cup_name(tier: u8) -> &'static str {
    tr(["cup_bronze", "cup_silver", "cup_gold", "cup_masters"][tier.min(3) as usize])
}

/// "Quarterfinal", "Semifinal", "Final" for the round being played.
pub fn round_name(round: usize) -> &'static str {
    tr(["cup_quarterfinal", "cup_semifinal", "cup_final"][round.min(CUP_ROUNDS - 1)])
}

/// Medal won with `points` (0 bronze, 1 silver, 2 gold).
pub fn arena_medal(points: u32) -> Option<u8> {
    ARENA_MEDALS.iter().rposition(|&m| points >= m).map(|i| i as u8)
}

pub fn medal_name(m: u8) -> &'static str {
    tr(["medal_bronze", "medal_silver", "medal_gold"][m.min(2) as usize])
}

/// Someone playing in a Cup.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entrant {
    pub name: String,
    pub avatar: u16,
    pub frame: u16,
    /// Level shown on the avatar.
    pub level: u16,
    /// Strength used to play out the matches the player is not in (0..=100).
    pub power: u8,
}

/// Result of one match of the bracket: the two entrants and their scores, in bracket order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    pub a: u8,
    pub b: u8,
    pub score: [u32; 2],
}

impl Tie {
    pub fn winner(&self) -> u8 {
        if self.score[0] >= self.score[1] { self.a } else { self.b }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cup {
    pub tier: u8,
    /// Entrant 0 is the player.
    pub entrants: Vec<Entrant>,
    /// The matches played, round by round.
    pub ties: Vec<Vec<Tie>>,
    /// Entrants still in, in bracket order: `alive[0]` is the draw, then each round's winners.
    pub alive: Vec<Vec<u8>>,
    /// Coins won so far.
    pub coins: i64,
    pub started: u64,
    /// The end of the Cup has not been shown yet.
    pub unseen: bool,
    seed: u64,
}

/// What a Cup match changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CupStep {
    pub tier: u8,
    /// The round just played (0 quarterfinal, 1 semifinal, 2 final).
    pub round: usize,
    pub won: bool,
    pub coins: i64,
    pub xp: u32,
    pub champion: bool,
}

impl Cup {
    /// A new Cup of `tier`: the player and seven opponents, some of them faces from the
    /// Journey venues already open.
    pub fn new(tier: u8, venue: u8, player: Entrant, seed: u64, t: u64) -> Cup {
        let tier = tier.min(3);
        let mut rng = Rng::new(seed);
        let mut field: Vec<Entrant> = vec![];
        // Journey characters met so far (single opponents only)
        let open = (venue as usize + 1) * STAGES_PER_VENUE;
        let mut faces: Vec<usize> = (0..JOURNEY.len().min(open)).filter(|&i| JOURNEY[i].players == 2).collect();
        rng.shuffle(&mut faces);
        for &i in faces.iter().take(3) {
            let st = &JOURNEY[i];
            field.push(Entrant { name: st.name.to_string(), avatar: data::stage_portrait(i), frame: st.frame, level: 0, power: 0 });
        }
        let mut names: Vec<&str> = crate::scenes::BOT_NAMES.to_vec();
        rng.shuffle(&mut names);
        for n in names {
            if field.len() >= CUP_SIZE - 1 {
                break;
            }
            if field.iter().any(|e| e.name == n) {
                continue;
            }
            let avatar = rng.below(data::AVATAR_COUNT as usize) as u16;
            let frame = (tier as u16 * 2 + rng.below(3) as u16).min(escova_art::FRAME_COUNT - 1);
            field.push(Entrant { name: n.to_string(), avatar, frame, level: 0, power: 0 });
        }
        for e in &mut field {
            e.power = (25 + tier as usize * 15 + rng.below(30)) as u8;
            e.level = (4 + tier as u16 * 12 + rng.below(10) as u16).min(data::MAX_LEVEL as u16);
        }
        let mut entrants = vec![player];
        entrants.extend(field);
        // the player opens the draw; the others are placed at random
        let mut draw: Vec<u8> = (1..CUP_SIZE as u8).collect();
        rng.shuffle(&mut draw);
        draw.insert(0, 0);
        Cup { tier, entrants, ties: vec![], alive: vec![draw], coins: 0, started: t, unseen: false, seed: rng.next_u64() }
    }

    pub fn level(&self) -> Level {
        Level::ALL[self.tier.min(3) as usize]
    }

    /// The round being played (CUP_ROUNDS once the Cup is decided).
    pub fn round(&self) -> usize {
        self.alive.len() - 1
    }

    pub fn finished(&self) -> bool {
        self.alive.last().is_some_and(|a| a.len() <= 1)
    }

    pub fn champion(&self) -> Option<u8> {
        self.finished().then(|| self.alive.last().and_then(|a| a.first().copied())).flatten()
    }

    /// The player is still in and the Cup goes on.
    pub fn playing(&self) -> bool {
        !self.finished() && self.alive.last().is_some_and(|a| a.contains(&0))
    }

    /// The player's opponent in the round being played.
    pub fn opponent(&self) -> Option<u8> {
        if !self.playing() {
            return None;
        }
        let a = self.alive.last()?;
        let i = a.iter().position(|&e| e == 0)?;
        a.get(i ^ 1).copied()
    }

    /// How far the player went: 0 out in the quarterfinal, 1 semifinal, 2 runner-up,
    /// 3 champion.
    pub fn finish(&self) -> u8 {
        if self.champion() == Some(0) {
            return 3;
        }
        (self.alive.iter().skip(1).filter(|a| a.contains(&0)).count() as u8).min(2)
    }

    fn rng(&mut self) -> Rng {
        let r = Rng::new(self.seed);
        self.seed = self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x2545_F491);
        r
    }

    /// Plays out a match between two bots.
    fn simulate(&self, rng: &mut Rng, a: u8, b: u8) -> [u32; 2] {
        let pa = self.entrants[a as usize].power as f32;
        let pb = self.entrants[b as usize].power as f32;
        let p = (0.5 + (pa - pb) / 160.0).clamp(0.2, 0.8);
        let win = CUP_TARGET + rng.below(3) as u32;
        let lose = 2 + rng.below(CUP_TARGET as usize - 2) as u32;
        if rng.chance(p) { [win, lose] } else { [lose, win] }
    }

    /// Plays the rest of the round being played, with the player's result if they are in it.
    fn play_round(&mut self, mine: Option<[u32; 2]>) {
        let mut rng = self.rng();
        let a = self.alive.last().cloned().unwrap_or_default();
        let mut ties = vec![];
        for pair in a.chunks(2) {
            let (x, y) = (pair[0], pair.get(1).copied().unwrap_or(pair[0]));
            let score = match mine {
                Some(s) if x == 0 => s,
                Some(s) if y == 0 => [s[1], s[0]],
                _ => self.simulate(&mut rng, x, y),
            };
            ties.push(Tie { a: x, b: y, score });
        }
        self.alive.push(ties.iter().map(|t| t.winner()).collect());
        self.ties.push(ties);
    }

    /// Records the player's match ([mine, theirs]). Rounds the player is out of are played
    /// out at once, so the bracket always ends with a champion.
    pub fn record(&mut self, won: bool, scores: [u32; 2]) -> Option<CupStep> {
        if !self.playing() {
            return None;
        }
        let round = self.round();
        // a tie on points cannot happen in a finished match; keep the winner the one who won
        let s = if won { [scores[0].max(scores[1] + 1), scores[1]] } else { [scores[0], scores[1].max(scores[0] + 1)] };
        self.play_round(Some(s));
        let tier = self.tier as usize;
        let mut step = CupStep { tier: self.tier, round, won, ..Default::default() };
        if won {
            step.coins = CUP_COINS[tier][round];
            self.coins += step.coins;
        }
        if !won {
            while !self.finished() {
                self.play_round(None);
            }
        }
        if self.finished() {
            self.unseen = true;
        }
        if self.champion() == Some(0) {
            step.champion = true;
            step.xp = CUP_XP[tier];
        }
        Some(step)
    }
}

/// An Arena under way.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Arena {
    pub level: u8,
    /// Seconds of play left.
    pub left: f32,
    pub points: u32,
    pub wins: u32,
    pub played: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub started: u64,
    /// Ended.
    pub over: bool,
    /// Its summary was shown.
    pub shown: bool,
}

/// What an Arena match changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArenaStep {
    pub gained: u32,
    /// A streak bonus point was part of `gained`.
    pub bonus: bool,
    pub total: u32,
    pub streak: u32,
    pub over: bool,
    pub medal: Option<u8>,
    /// Coins paid when the Arena ended.
    pub coins: i64,
}

impl Arena {
    pub fn new(level: u8, t: u64) -> Arena {
        Arena { level: level.min(3), left: ARENA_SECONDS, started: t, ..Default::default() }
    }

    pub fn level(&self) -> Level {
        Level::ALL[self.level.min(3) as usize]
    }

    /// Points the next win is worth.
    pub fn next_win(&self) -> u32 {
        ARENA_WIN[self.level.min(3) as usize] + u32::from(self.streak + 1 >= ARENA_STREAK_FROM)
    }

    /// Counts down the clock during an Arena match.
    pub fn tick(&mut self, dt: f32) {
        self.left = (self.left - dt).max(0.0);
    }

    pub fn time_up(&self) -> bool {
        self.left <= 0.0
    }

    /// Records a finished match. When the clock has run out the Arena ends and pays.
    pub fn record(&mut self, won: bool) -> ArenaStep {
        let mut step = ArenaStep::default();
        if self.over {
            return step;
        }
        self.played += 1;
        if won {
            step.gained = self.next_win();
            step.bonus = self.streak + 1 >= ARENA_STREAK_FROM;
            self.points += step.gained;
            self.wins += 1;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
        } else {
            self.streak = 0;
        }
        step.total = self.points;
        step.streak = self.streak;
        if self.time_up() {
            self.over = true;
            step.over = true;
            step.medal = arena_medal(self.points);
            step.coins = self.points as i64 * ARENA_COINS_PER_POINT + step.medal.map(|m| ARENA_MEDAL_COINS[m as usize]).unwrap_or(0);
        }
        step
    }
}

/// Everything the save keeps about tournaments.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tournaments {
    /// The Cup under way, or the last one until a new one starts.
    pub cup: Option<Cup>,
    pub arena: Option<Arena>,
    /// Cups entered and won, per tier.
    pub cups_played: [u32; 4],
    pub cups_won: [u32; 4],
    /// Best finish per tier (see [`Cup::finish`]), +1 so 0 means never played.
    pub cup_best: [u8; 4],
    /// Offline Arena medals: bronze, silver, gold.
    pub arena_medals: [u32; 3],
    pub arenas: u32,
    pub arena_best: u32,
    /// Online Arena podiums: first, second, third (as the server last reported).
    pub online_podiums: [u32; 3],
    pub online_arena_best: u32,
}

impl Tournaments {
    /// A Cup tier is open once the one below it has been won.
    pub fn cup_open(&self, tier: u8) -> bool {
        tier == 0 || self.cups_won.get(tier as usize - 1).is_some_and(|&n| n > 0)
    }


    /// Starts a Cup, replacing a finished one.
    pub fn start_cup(&mut self, cup: Cup) {
        self.cups_played[cup.tier as usize] += 1;
        self.cup = Some(cup);
    }

    /// Keeps the totals when a Cup ends.
    pub fn cup_ended(&mut self) {
        let Some(c) = &self.cup else { return };
        let t = c.tier as usize;
        let f = c.finish();
        self.cup_best[t] = self.cup_best[t].max(f + 1);
        if f == 3 {
            self.cups_won[t] += 1;
        }
    }

    pub fn arena_ended(&mut self, a: &Arena) {
        self.arenas += 1;
        self.arena_best = self.arena_best.max(a.points);
        if let Some(m) = arena_medal(a.points) {
            self.arena_medals[m as usize] += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> Entrant {
        Entrant { name: "Me".into(), ..Default::default() }
    }

    #[test]
    fn cup_bracket_runs_to_a_champion() {
        let mut c = Cup::new(1, 3, me(), 42, 0);
        assert_eq!(c.entrants.len(), CUP_SIZE);
        let mut names: Vec<&str> = c.entrants.iter().map(|e| e.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), CUP_SIZE, "entrants are all different");
        assert_eq!(c.round(), 0);
        assert!(c.playing() && c.opponent().is_some_and(|o| o != 0));
        let s = c.record(true, [11, 5]).unwrap();
        assert_eq!((s.round, s.won, s.coins, s.champion), (0, true, CUP_COINS[1][0], false));
        assert_eq!(c.round(), 1);
        assert_eq!(c.alive[1].len(), 4);
        assert!(!c.unseen);
        c.record(true, [12, 9]).unwrap();
        let s = c.record(true, [11, 0]).unwrap();
        assert!(s.champion && c.finished() && c.champion() == Some(0));
        assert_eq!(c.finish(), 3);
        assert_eq!(c.coins, CUP_COINS[1].iter().sum::<i64>());
        assert!(c.unseen);
        assert!(c.record(true, [11, 0]).is_none(), "nothing left to play");
    }

    #[test]
    fn losing_plays_out_the_rest() {
        let mut c = Cup::new(0, 0, me(), 7, 0);
        let s = c.record(false, [4, 11]).unwrap();
        assert!(!s.won && s.coins == 0);
        assert!(c.finished() && c.champion().is_some_and(|w| w != 0));
        assert_eq!(c.ties.len(), CUP_ROUNDS);
        assert_eq!(c.finish(), 0);
        assert!(c.unseen && !c.playing() && c.opponent().is_none());
        // every winner went through the round before
        for r in 1..c.alive.len() {
            for w in &c.alive[r] {
                assert!(c.alive[r - 1].contains(w));
            }
        }
    }

    #[test]
    fn a_tied_report_keeps_the_winner() {
        let mut c = Cup::new(0, 0, me(), 9, 0);
        c.record(true, [11, 11]).unwrap();
        assert!(c.alive[1].contains(&0));
    }

    #[test]
    fn cup_tiers_open_in_order() {
        let mut t = Tournaments::default();
        assert!(t.cup_open(0) && !t.cup_open(1));
        let mut c = Cup::new(0, 0, me(), 1, 0);
        t.start_cup(c.clone());
        for _ in 0..3 {
            c.record(true, [11, 3]);
        }
        t.cup = Some(c);
        t.cup_ended();
        assert!(t.cup_open(1) && !t.cup_open(2));
        assert_eq!((t.cups_won[0], t.cups_played[0], t.cup_best[0]), (1, 1, 4));
    }

    #[test]
    fn arena_scores_wins_and_streaks() {
        let mut a = Arena::new(1, 0);
        let w = ARENA_WIN[1];
        assert_eq!(a.record(true).gained, w);
        assert_eq!(a.record(true).gained, w);
        let s = a.record(true);
        assert!(s.bonus && s.gained == w + 1 && s.streak == 3);
        assert_eq!(a.record(false).gained, 0);
        assert_eq!(a.streak, 0);
        assert!(!a.over);
        a.tick(ARENA_SECONDS + 5.0);
        assert!(a.time_up());
        let s = a.record(true);
        assert!(s.over && a.over);
        let total = w * 4 + 1;
        assert_eq!(s.total, total);
        assert_eq!(s.medal, arena_medal(total));
        assert_eq!(s.coins, total as i64 * ARENA_COINS_PER_POINT + s.medal.map(|m| ARENA_MEDAL_COINS[m as usize]).unwrap_or(0));
        assert_eq!(a.record(true), ArenaStep::default(), "an Arena that is over takes no more matches");
    }

    #[test]
    fn medals_by_points() {
        assert_eq!(arena_medal(0), None);
        assert_eq!(arena_medal(ARENA_MEDALS[0]), Some(0));
        assert_eq!(arena_medal(ARENA_MEDALS[2] + 10), Some(2));
    }
}
