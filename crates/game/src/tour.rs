//! Offline tournaments: the Cup, a sixteen-player knockout bracket against bots, and the
//! Arena, eight players who all meet each other once, ranked by wins. Everything here is
//! plain data kept in the save, so a tournament survives a restart and travels with the
//! cloud save.

use escova_core::ai::Level;
use escova_core::card::Rng;
use serde::{Deserialize, Serialize};

use crate::data::{self, JOURNEY, STAGES_PER_VENUE};
use crate::i18n::tr;

/// Entrants in a Cup.
pub const CUP_SIZE: usize = 16;
/// Rounds of a Cup: round of 16, quarterfinal, semifinal, final.
pub const CUP_ROUNDS: usize = 4;
/// Points a Cup match is played to.
pub const CUP_TARGET: u32 = escova_core::engine::TARGET;
/// Coins for winning each round of a Cup, per tier (the last one is the title).
pub const CUP_COINS: [[i64; CUP_ROUNDS]; 4] = [[4, 6, 10, 25], [6, 10, 16, 45], [10, 16, 26, 90], [20, 35, 60, 220]];
/// Coins to enter a Cup, per tier: the higher Cups are a bet on oneself, which a player who
/// goes far wins back many times over and one knocked out early loses.
pub const CUP_FEE: [i64; 4] = [0, 20, 50, 120];
/// Extra experience for lifting each Cup.
pub const CUP_XP: [u32; 4] = [40, 60, 90, 140];

/// Players in an Arena, and the rounds it takes for all of them to meet.
pub const ARENA_SIZE: usize = 8;
pub const ARENA_ROUNDS: usize = ARENA_SIZE - 1;
/// Points an Arena match is played to.
pub const ARENA_TARGET: u32 = escova_core::engine::TARGET;
/// Standings points for a win.
pub const ARENA_WIN: u32 = 3;
/// Coins for each win when the Arena ends, by difficulty, and the medal bonus (bronze,
/// silver, gold) by difficulty.
pub const ARENA_WIN_COINS: [i64; 4] = [2, 4, 7, 11];
pub const ARENA_MEDAL_COINS: [[i64; 3]; 4] = [[10, 20, 40], [20, 40, 80], [35, 70, 140], [60, 120, 240]];
/// Coins to enter an Arena, by difficulty.
pub const ARENA_FEE: [i64; 4] = [0, 15, 40, 90];

pub fn cup_name(tier: u8) -> &'static str {
    tr(["cup_bronze", "cup_silver", "cup_gold", "cup_masters"][tier.min(3) as usize])
}

/// "Round of 16", "Quarterfinal", "Semifinal", "Final": the name of a stage counted from
/// the first round of a full Cup (see [`Cup::stage`]).
pub fn round_name(stage: usize) -> &'static str {
    tr(["cup_round16", "cup_quarterfinal", "cup_semifinal", "cup_final"][stage.min(CUP_ROUNDS - 1)])
}

/// Medal for a final place in the Arena (0 bronze, 1 silver, 2 gold).
pub fn arena_medal(place: usize) -> Option<u8> {
    match place {
        1 => Some(2),
        2 => Some(1),
        3 => Some(0),
        _ => None,
    }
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

/// The bots of a tournament: some faces from the Journey venues already open, the rest
/// drawn from the usual names, with looks and strength that grow with `tier`.
fn field(rng: &mut Rng, tier: u8, venue: u8, n: usize) -> Vec<Entrant> {
    let mut field: Vec<Entrant> = vec![];
    // Journey characters met so far (single opponents only)
    let open = (venue as usize + 1) * STAGES_PER_VENUE;
    let mut faces: Vec<usize> = (0..JOURNEY.len().min(open)).filter(|&i| JOURNEY[i].players == 2).collect();
    rng.shuffle(&mut faces);
    for &i in faces.iter().take(n / 3) {
        let name = data::stage_name(i);
        if field.iter().any(|e| e.name == name) {
            continue;
        }
        field.push(Entrant { name: name.to_string(), avatar: data::stage_portrait(i), frame: JOURNEY[i].frame, level: 0, power: 0 });
    }
    let mut names: Vec<&str> = crate::scenes::BOT_NAMES.to_vec();
    rng.shuffle(&mut names);
    for name in names.iter().cycle().take(names.len() * 2) {
        if field.len() >= n {
            break;
        }
        if field.iter().any(|e| e.name == *name) {
            continue;
        }
        let avatar = rng.below(data::AVATAR_COUNT as usize) as u16;
        let frame = (tier as u16 * 2 + rng.below(3) as u16).min(escova_art::FRAME_COUNT - 1);
        field.push(Entrant { name: name.to_string(), avatar, frame, level: 0, power: 0 });
    }
    for e in &mut field {
        e.power = (25 + tier as usize * 15 + rng.below(30)) as u8;
        e.level = (4 + tier as u16 * 12 + rng.below(10) as u16).min(data::MAX_LEVEL as u16);
    }
    rng.shuffle(&mut field);
    field
}

/// Plays out a match between two bots of strength `pa` and `pb`.
fn simulate(rng: &mut Rng, pa: u8, pb: u8) -> [u32; 2] {
    let p = (0.5 + (pa as f32 - pb as f32) / 160.0).clamp(0.2, 0.8);
    let win = CUP_TARGET + rng.below(3) as u32;
    let lose = 2 + rng.below(CUP_TARGET as usize - 2) as u32;
    if rng.chance(p) { [win, lose] } else { [lose, win] }
}

/// A finished match cannot be level on points: the winner stays the one who won.
fn decided(won: bool, scores: [u32; 2]) -> [u32; 2] {
    if won { [scores[0].max(scores[1] + 1), scores[1]] } else { [scores[0], scores[1].max(scores[0] + 1)] }
}

/// The next seed of a tournament's own generator.
fn step_seed(seed: &mut u64) -> Rng {
    let r = Rng::new(*seed);
    *seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x2545_F491);
    r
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
    /// Played in pairs (2 vs 2: the player with a partner against each opponent and theirs).
    pub team: bool,
    /// Cards dealt to each player in its matches: 3, or 9 or 10 in pairs (0 in older saves: 3).
    pub hand: u8,
    seed: u64,
}

/// What a Cup match changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CupStep {
    pub tier: u8,
    /// The stage just played (0 round of 16, 1 quarterfinal, 2 semifinal, 3 final).
    pub stage: usize,
    pub won: bool,
    pub coins: i64,
    pub xp: u32,
    pub champion: bool,
}

/// Where the player stands in a Cup or an Arena: what a merge compares when two devices
/// played the same one apart from each other (see [`crate::merge`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    /// When it started: with `arena`, it names the Cup or the Arena.
    pub started: u64,
    pub arena: bool,
    pub tier: u8,
    /// It ended.
    pub over: bool,
    /// Matches the player played and won in it, the points difference over them, and the
    /// matches still to play.
    pub played: u32,
    pub wins: u32,
    pub diff: i64,
    pub left: u32,
    /// Coins it paid so far: the rounds and the title, or (when it ends) the wins and the
    /// medal.
    pub coins: i64,
    /// The Cup's title, or the Arena's medal.
    pub champion: bool,
    pub medal: Option<u8>,
    /// The finish it set as a best once it ended: the Cup's `finish() + 1`, the Arena's place.
    pub best: u8,
}

impl Run {
    /// The most wins it can still end with.
    pub fn reach(&self) -> u32 {
        self.wins.saturating_add(self.left)
    }
}

impl Cup {
    /// A new Cup of `tier`: the player and fifteen opponents, some of them faces from the
    /// Journey venues already open.
    pub fn new(tier: u8, venue: u8, player: Entrant, seed: u64, t: u64) -> Cup {
        let tier = tier.min(3);
        let mut rng = Rng::new(seed);
        let mut entrants = vec![player];
        entrants.extend(field(&mut rng, tier, venue, CUP_SIZE - 1));
        // the player opens the draw; the others are placed at random
        let mut draw: Vec<u8> = (1..CUP_SIZE as u8).collect();
        rng.shuffle(&mut draw);
        draw.insert(0, 0);
        Cup { tier, entrants, ties: vec![], alive: vec![draw], coins: 0, started: t, unseen: false, team: false, hand: 3, seed: rng.next_u64() }
    }

    pub fn level(&self) -> Level {
        Level::ALL[self.tier.min(3) as usize]
    }

    /// Rounds this Cup takes (a Cup kept from an older save had eight entrants and three).
    pub fn rounds(&self) -> usize {
        let n = self.alive.first().map_or(CUP_SIZE, |a| a.len()).max(2);
        (n.next_power_of_two().trailing_zeros() as usize).clamp(1, CUP_ROUNDS)
    }

    /// The round being played (`rounds()` once the Cup is decided).
    pub fn round(&self) -> usize {
        self.alive.len() - 1
    }

    /// A round of this Cup as a stage of a full one: 0 round of 16 .. 3 final.
    pub fn stage_of(&self, round: usize) -> usize {
        (CUP_ROUNDS - self.rounds() + round).min(CUP_ROUNDS - 1)
    }

    /// The stage being played.
    pub fn stage(&self) -> usize {
        self.stage_of(self.round())
    }

    pub fn finished(&self) -> bool {
        self.alive.last().is_some_and(|a| a.len() <= 1)
    }

    pub fn champion(&self) -> Option<u8> {
        self.finished().then(|| self.alive.last().and_then(|a| a.first().copied())).flatten()
    }

    /// The player lifted this Cup.
    pub fn won(&self) -> bool {
        self.champion() == Some(0)
    }

    /// Where the player stands in it.
    pub fn run(&self) -> Run {
        let mine: Vec<[u32; 2]> = self.ties.iter().filter_map(|round| round.iter().find(|t| t.a == 0 || t.b == 0)).map(|t| if t.a == 0 { t.score } else { [t.score[1], t.score[0]] }).collect();
        let finished = self.finished();
        Run {
            started: self.started,
            arena: false,
            tier: self.tier.min(3),
            over: finished,
            played: mine.len() as u32,
            wins: self.alive.iter().skip(1).filter(|a| a.contains(&0)).count() as u32,
            diff: mine.iter().map(|s| i64::from(s[0]) - i64::from(s[1])).sum(),
            left: if self.playing() { self.rounds().saturating_sub(self.round()) as u32 } else { 0 },
            coins: self.coins,
            champion: self.won(),
            medal: None,
            best: if finished { self.finish() + 1 } else { 0 },
        }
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

    /// How far the player went: 0 out in the round of 16, 1 in the quarterfinal, 2 in the
    /// semifinal, 3 runner-up, 4 champion.
    pub fn finish(&self) -> u8 {
        if self.won() {
            return CUP_ROUNDS as u8;
        }
        let wins = self.alive.iter().skip(1).filter(|a| a.contains(&0)).count();
        self.stage_of(wins) as u8
    }

    /// Plays the rest of the round being played, with the player's result if they are in it.
    fn play_round(&mut self, mine: Option<[u32; 2]>) {
        let mut rng = step_seed(&mut self.seed);
        let a = self.alive.last().cloned().unwrap_or_default();
        let mut ties = vec![];
        for pair in a.chunks(2) {
            let (x, y) = (pair[0], pair.get(1).copied().unwrap_or(pair[0]));
            let score = match mine {
                Some(s) if x == 0 => s,
                Some(s) if y == 0 => [s[1], s[0]],
                _ => simulate(&mut rng, self.entrants[x as usize].power, self.entrants[y as usize].power),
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
        let stage = self.stage();
        self.play_round(Some(decided(won, scores)));
        let tier = self.tier.min(3) as usize;
        let mut step = CupStep { tier: self.tier, stage, won, ..Default::default() };
        if won {
            step.coins = CUP_COINS[tier][stage];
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
        if self.won() {
            step.champion = true;
            step.xp = CUP_XP[tier];
        }
        Some(step)
    }
}

/// A line of the Arena standings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArenaRow {
    pub played: u32,
    pub wins: u32,
    /// Match points scored and conceded (the tiebreak).
    pub pf: u32,
    pub pa: u32,
}

impl ArenaRow {
    pub fn points(&self) -> u32 {
        self.wins * ARENA_WIN
    }

    pub fn diff(&self) -> i64 {
        self.pf as i64 - self.pa as i64
    }
}

/// An Arena under way: everyone plays everyone once.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Arena {
    pub level: u8,
    /// Entrant 0 is the player.
    pub entrants: Vec<Entrant>,
    /// The standings line of each entrant.
    pub rows: Vec<ArenaRow>,
    /// The matches played, round by round.
    pub results: Vec<Vec<Tie>>,
    pub streak: u32,
    pub best_streak: u32,
    pub started: u64,
    /// Ended.
    pub over: bool,
    /// Its summary was shown.
    pub shown: bool,
    /// Played in pairs (2 vs 2: the player with a partner against each opponent and theirs).
    pub team: bool,
    /// Cards dealt to each player in its matches: 3, or 9 or 10 in pairs (0 in older saves: 3).
    pub hand: u8,
    seed: u64,
}

/// What an Arena match changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArenaStep {
    /// Standings points won with this match.
    pub gained: u32,
    pub total: u32,
    /// The round just played, from 1.
    pub round: usize,
    /// The player's place after it, from 1.
    pub place: usize,
    pub over: bool,
    pub medal: Option<u8>,
    /// Coins paid when the Arena ended.
    pub coins: i64,
}

impl Arena {
    /// A new Arena: the player and seven opponents of `level`.
    pub fn new(level: u8, venue: u8, player: Entrant, seed: u64, t: u64) -> Arena {
        let level = level.min(3);
        let mut rng = Rng::new(seed);
        let mut entrants = vec![player];
        entrants.extend(field(&mut rng, level, venue, ARENA_SIZE - 1));
        let rows = vec![ArenaRow::default(); entrants.len()];
        Arena { level, entrants, rows, started: t, team: false, hand: 3, seed: rng.next_u64(), ..Default::default() }
    }

    pub fn level(&self) -> Level {
        Level::ALL[self.level.min(3) as usize]
    }

    /// Made by this version (an Arena kept from an older save was played against a clock).
    pub fn valid(&self) -> bool {
        self.entrants.len() == ARENA_SIZE && self.rows.len() == ARENA_SIZE && self.results.len() <= ARENA_ROUNDS
    }

    /// Rounds played.
    pub fn round(&self) -> usize {
        self.results.len()
    }

    /// Who meets whom in `round`: the player stays put and the others turn around them.
    pub fn fixtures(round: usize) -> [(u8, u8); ARENA_SIZE / 2] {
        let n = ARENA_SIZE - 1;
        let at = |k: usize| if k == 0 { 0u8 } else { (1 + (k - 1 + round) % n) as u8 };
        std::array::from_fn(|i| (at(i), at(ARENA_SIZE - 1 - i)))
    }

    /// The player's opponent in the round to be played.
    pub fn opponent(&self) -> Option<u8> {
        (!self.over && self.round() < ARENA_ROUNDS).then(|| Arena::fixtures(self.round())[0].1)
    }

    /// Entrants from first to last: by wins, then points difference, then points scored.
    pub fn standings(&self) -> Vec<u8> {
        let mut order: Vec<u8> = (0..self.rows.len() as u8).collect();
        order.sort_by_key(|&i| {
            let r = &self.rows[i as usize];
            (std::cmp::Reverse(r.wins), std::cmp::Reverse(r.diff()), std::cmp::Reverse(r.pf), i)
        });
        order
    }

    /// The player's place, from 1.
    pub fn place(&self) -> usize {
        self.standings().iter().position(|&i| i == 0).map_or(self.rows.len(), |p| p + 1)
    }

    pub fn me(&self) -> ArenaRow {
        self.rows.first().copied().unwrap_or_default()
    }

    /// Coins this Arena pays (or paid) for the wins and the medal.
    pub fn coins(&self) -> i64 {
        let medal = if self.over { arena_medal(self.place()) } else { None };
        let level = self.level.min(3) as usize;
        self.me().wins as i64 * ARENA_WIN_COINS[level] + medal.map_or(0, |m| ARENA_MEDAL_COINS[level][m as usize])
    }

    /// Where the player stands in it.
    pub fn run(&self) -> Run {
        let me = self.me();
        Run {
            started: self.started,
            arena: true,
            tier: self.level.min(3),
            over: self.over,
            played: me.played,
            wins: me.wins,
            diff: me.diff(),
            left: if self.over { 0 } else { ARENA_ROUNDS.saturating_sub(self.round()) as u32 },
            coins: if self.over { self.coins() } else { 0 },
            champion: false,
            medal: if self.over { arena_medal(self.place()) } else { None },
            best: if self.over { self.place().min(u8::MAX as usize) as u8 } else { 0 },
        }
    }

    /// Records the player's match ([mine, theirs]) and plays the rest of the round. The
    /// last round ends the Arena and pays.
    pub fn record(&mut self, won: bool, scores: [u32; 2]) -> ArenaStep {
        let mut step = ArenaStep::default();
        if self.over || !self.valid() || self.round() >= ARENA_ROUNDS {
            return step;
        }
        let mut rng = step_seed(&mut self.seed);
        let mut ties = vec![];
        for (k, (a, b)) in Arena::fixtures(self.round()).into_iter().enumerate() {
            let score = if k == 0 { decided(won, scores) } else { simulate(&mut rng, self.entrants[a as usize].power, self.entrants[b as usize].power) };
            for (who, mine, theirs) in [(a, score[0], score[1]), (b, score[1], score[0])] {
                let r = &mut self.rows[who as usize];
                r.played += 1;
                r.wins += u32::from(mine > theirs);
                r.pf += mine;
                r.pa += theirs;
            }
            ties.push(Tie { a, b, score });
        }
        self.results.push(ties);
        if won {
            step.gained = ARENA_WIN;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
        } else {
            self.streak = 0;
        }
        step.total = self.me().points();
        step.round = self.round();
        step.place = self.place();
        if self.round() >= ARENA_ROUNDS {
            self.over = true;
            step.over = true;
            step.medal = arena_medal(step.place);
            step.coins = self.coins();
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
    /// Best final place in an offline Arena (0 none yet).
    pub arena_best_place: u8,
    /// Online Arena podiums: first, second, third (as the server last reported).
    pub online_podiums: [u32; 3],
    pub online_arena_best: u32,
    /// The next Cup or Arena entered is played in pairs.
    pub team: bool,
    /// Cards each for the next Cup or Arena entered in pairs: 3, 9 or 10 (0: 3).
    pub hand: u8,
    /// The last Cups and Arenas that ended, as they ended: two devices that played the same
    /// one apart from each other are paid for one of the two (see [`crate::merge`]).
    pub ended: Vec<Run>,
}

/// Cups and Arenas that ended kept in [`Tournaments::ended`], of each kind.
pub const ENDED_KEPT: usize = 6;

/// Keeps the last [`ENDED_KEPT`] of each kind, oldest first, each once.
pub fn keep_ended(v: &mut Vec<Run>) {
    v.sort_by_key(|r| (r.started, r.arena));
    v.dedup_by_key(|r| (r.started, r.arena));
    for arena in [false, true] {
        let extra = v.iter().filter(|r| r.arena == arena).count().saturating_sub(ENDED_KEPT);
        let mut gone = 0;
        v.retain(|r| {
            let drop = r.arena == arena && gone < extra;
            gone += usize::from(drop);
            !drop
        });
    }
}

/// The table of a Cup or Arena match: players and cards each (nine or ten only in pairs).
pub fn table_of(team: bool, hand: u8) -> (usize, usize) {
    match (team, hand) {
        (true, 9 | 10) => (4, hand as usize),
        (true, _) => (4, 3),
        _ => (2, 3),
    }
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
        let t = c.tier.min(3) as usize;
        self.cup_best[t] = self.cup_best[t].max(c.finish() + 1);
        if c.won() {
            self.cups_won[t] += 1;
        }
        self.ended.push(c.run());
        keep_ended(&mut self.ended);
    }

    pub fn arena_ended(&mut self, a: &Arena) {
        self.arenas += 1;
        let place = a.place() as u8;
        if self.arena_best_place == 0 || place < self.arena_best_place {
            self.arena_best_place = place;
        }
        if let Some(m) = arena_medal(a.place()) {
            self.arena_medals[m as usize] += 1;
        }
        self.ended.push(a.run());
        keep_ended(&mut self.ended);
    }

    /// Brings what an older version saved up to date.
    pub fn fix(&mut self, from: u32) {
        // version 4 added the round of 16 below the quarterfinal
        if from < 4 {
            for b in &mut self.cup_best {
                if *b > 0 {
                    *b += 1;
                }
            }
        }
        if self.arena.as_ref().is_some_and(|a| !a.valid()) {
            self.arena = None;
        }
        // (a damaged Cup naming an entrant it does not have would stop the game when played)
        if self.cup.as_ref().is_some_and(|c| c.alive.is_empty() || c.entrants.is_empty() || c.alive.iter().flatten().any(|&e| e as usize >= c.entrants.len())) {
            self.cup = None;
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn nine_or_ten_cards_only_in_pairs() {
        assert_eq!(table_of(false, 10), (2, 3));
        assert_eq!(table_of(false, 3), (2, 3));
        assert_eq!(table_of(true, 0), (4, 3));
        assert_eq!(table_of(true, 9), (4, 9));
        assert_eq!(table_of(true, 10), (4, 10));
        assert_eq!(table_of(true, 7), (4, 3));
    }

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
        assert_eq!((c.round(), c.rounds(), c.stage()), (0, CUP_ROUNDS, 0));
        assert!(c.playing() && c.opponent().is_some_and(|o| o != 0));
        let s = c.record(true, [15, 5]).unwrap();
        assert_eq!((s.stage, s.won, s.coins, s.champion), (0, true, CUP_COINS[1][0], false));
        assert_eq!(c.round(), 1);
        assert_eq!(c.alive[1].len(), 8);
        assert!(!c.unseen);
        c.record(true, [16, 9]).unwrap();
        c.record(true, [15, 9]).unwrap();
        let s = c.record(true, [15, 0]).unwrap();
        assert!(s.champion && c.finished() && c.won());
        assert_eq!(c.finish(), 4);
        assert_eq!(c.coins, CUP_COINS[1].iter().sum::<i64>());
        assert!(c.unseen);
        assert!(c.record(true, [15, 0]).is_none(), "nothing left to play");
    }

    #[test]
    fn losing_plays_out_the_rest() {
        let mut c = Cup::new(0, 0, me(), 7, 0);
        let s = c.record(false, [4, 15]).unwrap();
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
        c.record(true, [15, 15]).unwrap();
        assert!(c.alive[1].contains(&0));
    }

    #[test]
    fn an_eight_player_cup_from_an_old_save_still_ends() {
        let mut c = Cup::new(2, 0, me(), 5, 0);
        c.entrants.truncate(8);
        c.alive = vec![(0..8).collect()];
        assert_eq!((c.rounds(), c.stage()), (3, 1));
        let s = c.record(true, [15, 3]).unwrap();
        assert_eq!((s.stage, s.coins), (1, CUP_COINS[2][1]));
        assert_eq!(c.record(false, [3, 15]).unwrap().stage, 2);
        assert_eq!(c.finish(), 2, "out in the semifinal");
    }

    #[test]
    fn a_damaged_cup_is_put_away() {
        let mut t = Tournaments { cup: Some(Cup::new(1, 0, me(), 3, 0)), ..Default::default() };
        t.fix(99);
        assert!(t.cup.is_some(), "a sound Cup stays");
        t.cup.as_mut().unwrap().alive[0][1] = 200;
        t.fix(99);
        assert!(t.cup.is_none(), "one that names an entrant it does not have goes");
    }

    #[test]
    fn cup_tiers_open_in_order() {
        let mut t = Tournaments::default();
        assert!(t.cup_open(0) && !t.cup_open(1));
        let mut c = Cup::new(0, 0, me(), 1, 0);
        t.start_cup(c.clone());
        for _ in 0..CUP_ROUNDS {
            c.record(true, [15, 3]);
        }
        t.cup = Some(c);
        t.cup_ended();
        assert!(t.cup_open(1) && !t.cup_open(2));
        assert_eq!((t.cups_won[0], t.cups_played[0], t.cup_best[0]), (1, 1, 5));
    }

    #[test]
    fn everyone_meets_everyone_once() {
        let mut met = std::collections::BTreeSet::new();
        for r in 0..ARENA_ROUNDS {
            let f = Arena::fixtures(r);
            assert_eq!(f[0].0, 0, "the player's match comes first");
            let mut seen: Vec<u8> = f.iter().flat_map(|&(a, b)| [a, b]).collect();
            seen.sort();
            assert_eq!(seen, (0..ARENA_SIZE as u8).collect::<Vec<_>>());
            for (a, b) in f {
                assert!(met.insert((a.min(b), a.max(b))), "{a} and {b} met twice");
            }
        }
        assert_eq!(met.len(), ARENA_SIZE * (ARENA_SIZE - 1) / 2);
    }

    #[test]
    fn a_perfect_arena_takes_the_gold() {
        let mut a = Arena::new(1, 3, me(), 11, 0);
        assert!(a.valid() && a.opponent().is_some());
        let mut names: Vec<&str> = a.entrants.iter().map(|e| e.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), ARENA_SIZE);
        for r in 1..=ARENA_ROUNDS {
            let s = a.record(true, [15, 6]);
            assert_eq!((s.gained, s.total, s.round), (ARENA_WIN, ARENA_WIN * r as u32, r));
            assert_eq!(s.over, r == ARENA_ROUNDS);
        }
        assert!(a.over && a.place() == 1 && a.best_streak == ARENA_ROUNDS as u32);
        assert!(a.rows.iter().all(|r| r.played == ARENA_ROUNDS as u32));
        assert_eq!(a.rows.iter().map(|r| r.wins).sum::<u32>(), (ARENA_ROUNDS * ARENA_SIZE / 2) as u32);
        assert_eq!(a.coins(), ARENA_ROUNDS as i64 * ARENA_WIN_COINS[1] + ARENA_MEDAL_COINS[1][2]);
        assert_eq!(a.record(true, [15, 0]), ArenaStep::default(), "an Arena that is over takes no more matches");
        let mut t = Tournaments::default();
        t.arena_ended(&a);
        assert_eq!((t.arenas, t.arena_best_place, t.arena_medals), (1, 1, [0, 0, 1]));
    }

    #[test]
    fn a_winless_arena_ends_last_with_nothing() {
        let mut a = Arena::new(0, 0, me(), 3, 0);
        let mut last = ArenaStep::default();
        for _ in 0..ARENA_ROUNDS {
            last = a.record(false, [0, 15]);
        }
        assert!(last.over && last.medal.is_none() && last.coins == 0);
        assert_eq!(a.place(), ARENA_SIZE);
        assert!(a.opponent().is_none());
    }

    #[test]
    fn old_saves_are_brought_up_to_date() {
        let mut t = Tournaments { cup_best: [4, 2, 0, 0], arena: Some(Arena::default()), ..Default::default() };
        t.fix(3);
        assert_eq!(t.cup_best, [5, 3, 0, 0]);
        assert!(t.arena.is_none(), "a timed Arena cannot go on");
        t.fix(4);
        assert_eq!(t.cup_best, [5, 3, 0, 0]);
    }
}
