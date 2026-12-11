//! Economy and progression rules: coins, levels, daily challenges, achievements, Journey
//! stars and milestones, league rewards and the shop. No randomness decides what a player
//! gets: every reward is known in advance.

use escova_core::ai::Level;
use escova_core::card::Rng;

use crate::data::*;
use crate::i18n::{tr, trf};
use crate::save::{MatchRecord, Quest, Record, Save};

/// Coins a Journey stage pays for a win, before the escova bonus (the stage's own prize is
/// added on its first clear).
pub fn journey_win_coins(i: usize) -> i64 {
    [3, 5, 7, 10][JOURNEY[i].level.index()]
}

pub fn now() -> u64 {
    escova_core::protocol::now_secs()
}

pub fn day_of(t: u64) -> u64 {
    t / 86400
}

/// Seconds until the next daily reset (00:00 UTC).
pub fn secs_to_reset(t: u64) -> i64 {
    (86400 - (t % 86400)) as i64
}

// ───────────────────────── rewards ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub enum Reward {
    Coins(i64),
    Xp(u32),
    /// An item; `dup` = coins given instead because it was already owned.
    Item { item: Item, dup: i64 },
}

/// Everything a finished match gives.
#[derive(Clone, Debug, Default)]
pub struct MatchRewards {
    pub coins: i64,
    pub xp: u32,
    pub stars_before: u8,
    pub stars_after: u8,
    /// Which Journey objectives were met (win, escovas, margin).
    pub objectives: [bool; 3],
    pub first_clear: bool,
    pub levels: Vec<u32>,
    /// Coins granted by the levels reached.
    pub level_coins: i64,
    pub xp_before: (u32, u32),
    pub level_before: u32,
    pub unlocked: Vec<Item>,
    pub venue_unlocked: Option<u8>,
    pub quests_done: Vec<usize>,
    /// Personal records this match set.
    pub records: Vec<RecordKind>,
    /// What a Cup match changed in the bracket.
    pub cup: Option<crate::tour::CupStep>,
    /// What an Arena match scored.
    pub arena: Option<crate::tour::ArenaStep>,
}

/// The personal records kept on the records page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    EscovasMatch,
    EscovasRound,
    HighScore,
    Margin,
    Streak,
    /// Fastest win to this many points.
    Fastest(u32),
}

impl RecordKind {
    pub fn label(self) -> String {
        match self {
            RecordKind::EscovasMatch => tr("rec_escovas_match").to_string(),
            RecordKind::EscovasRound => tr("rec_escovas_round").to_string(),
            RecordKind::HighScore => tr("rec_high_score").to_string(),
            RecordKind::Margin => tr("rec_margin").to_string(),
            RecordKind::Streak => tr("rec_streak").to_string(),
            RecordKind::Fastest(t) => trf("rec_fastest_to", &[&t]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Tutorial,
    Practice(Level),
    Journey(usize),
    Ranked,
    Duo,
    /// Online, three players each on their own.
    Trio,
    Friendly,
    /// Offline 2v2 against bots.
    Team(Level),
    /// A match of the offline Cup (the bracket is in the save).
    Cup(Level),
    /// A match of the offline Arena.
    Arena(Level),
    /// A match of the online Arena event.
    ArenaOnline,
    /// A table on the local network (no account: nothing of it reaches the online record).
    Lan,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Tutorial => "tutorial",
            Mode::Practice(_) | Mode::Team(_) => "practice",
            Mode::Journey(_) => "journey",
            Mode::Ranked => "ranked",
            Mode::Duo => "duo",
            Mode::Trio => "trio",
            Mode::Friendly => "friendly",
            Mode::Cup(_) => "cup",
            Mode::Arena(_) => "arena",
            Mode::ArenaOnline => "arena_online",
            Mode::Lan => "lan",
        }
    }

    /// Played over the network, against people (the online server or a table on the local
    /// network).
    pub fn online(self) -> bool {
        self.account() || self == Mode::Lan
    }

    /// Played on the online server, with the player's account: its numbers (trophies,
    /// online wins) belong to the account.
    pub fn account(self) -> bool {
        matches!(self, Mode::Ranked | Mode::Duo | Mode::Trio | Mode::Friendly | Mode::ArenaOnline)
    }

    /// A match that belongs to an offline tournament.
    pub fn tournament(self) -> bool {
        matches!(self, Mode::Cup(_) | Mode::Arena(_))
    }

    /// Difficulty of the bots in an offline match.
    pub fn level(self) -> Option<Level> {
        match self {
            Mode::Practice(l) | Mode::Team(l) | Mode::Cup(l) | Mode::Arena(l) => Some(l),
            Mode::Journey(i) => JOURNEY.get(i).map(|s| s.level),
            _ => None,
        }
    }
}

/// What happened in a match, from the local player's point of view.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Outcome {
    pub won: bool,
    /// [my team, other team]
    pub scores: [u32; 2],
    pub escovas: u32,
    pub settebello: u32,
    pub sevens: u32,
    pub coins: u32,
    pub cards: u32,
    pub best_round_escovas: u32,
    /// Rounds in which my team took the primiera point.
    pub primiera: u32,
    pub opponent: String,
    pub opp_country: Vec<String>,
    pub trophies: i32,
    pub forfeit: bool,
    pub seconds: u64,
    /// Points the match was played to.
    pub target: u32,
}

fn rng_for(s: &Save) -> Rng {
    Rng::new(now() ^ (s.stats.matches as u64).wrapping_mul(0x9E37_79B9) ^ (s.coins as u64) << 20)
}

impl Save {
    /// Adds (or removes, if negative) coins; earnings count for the statistics.
    pub fn add_coins(&mut self, n: i64) {
        self.coins = (self.coins + n).max(0);
        if n > 0 {
            self.stats.coins_earned += n;
        }
    }

    pub fn xp_progress(&self) -> (u32, u32) {
        (self.xp, xp_need(self.level))
    }

    /// Adds XP; returns the levels reached and the coins they granted.
    pub fn add_xp(&mut self, n: u32) -> (Vec<u32>, i64) {
        let mut out = vec![];
        let mut coins = 0;
        if self.level >= MAX_LEVEL {
            return (out, 0);
        }
        self.xp += n;
        while self.level < MAX_LEVEL && self.xp >= xp_need(self.level) {
            self.xp -= xp_need(self.level);
            self.level += 1;
            out.push(self.level);
            coins += level_reward(self.level);
        }
        if self.level >= MAX_LEVEL {
            self.xp = 0;
        }
        self.add_coins(coins);
        (out, coins)
    }

    // ───────────── shop ─────────────

    /// Today's featured item: an unowned shop item at a discount.
    pub fn featured(&self, t: u64) -> Option<(Item, i64)> {
        let pool: Vec<Item> = Item::all().into_iter().filter(|i| i.price().is_some() && !self.owns(*i)).collect();
        if pool.is_empty() {
            return None;
        }
        let mut rng = Rng::new(day_of(t).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ self.profile.created.rotate_left(17));
        let it = *rng.pick(&pool);
        Some((it, it.price().map(|p| p * 3 / 4).unwrap_or(0)))
    }

    /// Price the player pays for `it` today (None = not for sale or already owned).
    pub fn price_of(&self, it: Item, t: u64) -> Option<i64> {
        if self.owns(it) {
            return None;
        }
        match self.featured(t) {
            Some((f, p)) if f == it => Some(p),
            _ => it.price(),
        }
    }

    /// Buys an item. Returns false if it is not for sale or the player cannot afford it.
    pub fn buy(&mut self, it: Item, t: u64) -> bool {
        let Some(p) = self.price_of(it, t) else { return false };
        if self.coins < p {
            return false;
        }
        self.coins -= p;
        self.owned.insert(it);
        self.stats.items_bought += 1;
        true
    }

    /// Changes the player's name for [`data::RENAME_PRICE`] coins. Returns false if the player
    /// cannot afford it.
    pub fn rename(&mut self, name: String) -> bool {
        if self.coins < crate::data::RENAME_PRICE {
            return false;
        }
        self.coins -= crate::data::RENAME_PRICE;
        self.profile.name = name;
        true
    }

    // ───────────── daily challenges ─────────────

    /// Rolls new daily challenges when the day changes.
    pub fn refresh_daily(&mut self, t: u64) {
        let d = day_of(t);
        if self.daily.day == d && self.daily.quests.len() == 3 {
            return;
        }
        let mut rng = Rng::new(d.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ self.profile.created);
        self.daily.day = d;
        self.daily.rerolls = 0;
        self.daily.quests.clear();
        let mut kinds = self.quest_kinds();
        rng.shuffle(&mut kinds);
        for k in kinds.into_iter().take(3) {
            let target = self.quest_target(k, &mut rng);
            self.daily.quests.push(Quest { kind: Some(k), target, progress: 0, claimed: false });
        }
    }

    /// The challenges this player can still complete (no Journey stars to earn once every
    /// star is won).
    fn quest_kinds(&self) -> Vec<QuestKind> {
        let left = self.stars_left();
        QuestKind::ALL.iter().copied().filter(|&k| k != QuestKind::Stars || k.targets().iter().any(|&t| t <= left)).collect()
    }

    fn quest_target(&self, k: QuestKind, rng: &mut Rng) -> u32 {
        let left = self.stars_left();
        let ok: Vec<u32> = k.targets().iter().copied().filter(|&t| k != QuestKind::Stars || t <= left).collect();
        if ok.is_empty() { *rng.pick(k.targets()) } else { *rng.pick(&ok) }
    }

    /// Journey stars not yet won.
    fn stars_left(&self) -> u32 {
        (3 * JOURNEY.len() as u32).saturating_sub(self.journey.total_stars())
    }

    /// Replaces challenge `i` with another kind (one free replacement per day).
    pub fn reroll_quest(&mut self, i: usize) -> bool {
        if self.daily.rerolls >= 1 || i >= self.daily.quests.len() || self.daily.quests[i].claimed {
            return false;
        }
        let mut rng = rng_for(self);
        let used: Vec<QuestKind> = self.daily.quests.iter().filter_map(|q| q.kind).collect();
        let pool: Vec<QuestKind> = self.quest_kinds().into_iter().filter(|k| !used.contains(k)).collect();
        if pool.is_empty() {
            return false;
        }
        let k = *rng.pick(&pool);
        let target = self.quest_target(k, &mut rng);
        self.daily.quests[i] = Quest { kind: Some(k), target, progress: 0, claimed: false };
        self.daily.rerolls += 1;
        true
    }

    pub fn quest_add(&mut self, kind: QuestKind, n: u32) -> Vec<usize> {
        let mut done = vec![];
        for (i, q) in self.daily.quests.iter_mut().enumerate() {
            if q.kind == Some(kind) && !q.claimed && q.progress < q.target && n > 0 {
                q.progress = (q.progress + n).min(q.target);
                if q.progress >= q.target {
                    done.push(i);
                }
            }
        }
        done
    }

    pub fn claim_quest(&mut self, i: usize) -> Vec<Reward> {
        let Some(q) = self.daily.quests.get_mut(i) else { return vec![] };
        let Some(k) = q.kind else { return vec![] };
        if q.claimed || q.progress < q.target {
            return vec![];
        }
        q.claimed = true;
        self.stats.quests_done += 1;
        let (coins, xp) = k.reward(q.target);
        self.add_coins(coins);
        self.add_xp(xp);
        vec![Reward::Coins(coins), Reward::Xp(xp)]
    }

    // ───────────── achievements ─────────────

    /// Current value of achievement `i`.
    pub fn ach_value(&self, i: usize) -> u32 {
        let s = &self.stats;
        match ACHIEVEMENTS[i].key {
            "ach_sweeper" => s.escovas,
            "ach_settebello" => s.settebello,
            "ach_wins" => s.wins,
            "ach_online" => s.online_wins,
            "ach_master" => s.master_wins,
            "ach_collector" => self.owned.len() as u32,
            "ach_stars" => self.journey.total_stars(),
            "ach_streak" => s.best_streak,
            "ach_duo" => s.duo_wins,
            "ach_coins" => s.coins,
            "ach_biground" => s.best_round_escovas,
            "ach_trophies" => self.online.best_trophies.max(0) as u32,
            "ach_veteran" => s.matches,
            "ach_perfect" => s.perfect_wins,
            "ach_level" => self.level,
            "ach_globe" => self.countries_met.len() as u32,
            "ach_secrets" => self.journey.secrets.len() as u32,
            "ach_primiera" => s.primiera,
            "ach_sevens" => s.sevens,
            "ach_cards" => s.cards,
            "ach_hard" => s.hard_wins,
            "ach_hours" => (s.seconds_played / 3600) as u32,
            "ach_cups" => self.tour.cups_won.iter().sum(),
            "ach_masters_cup" => self.tour.cups_won[3],
            "ach_arena" => self.tour.arena_medals[2],
            "ach_podiums" => self.tour.online_podiums.iter().sum(),
            "ach_big_match" => s.best_match_escovas,
            "ach_untouchable" => s.master_perfect,
            "ach_master_streak" => s.best_master_streak,
            "ach_quests" => s.quests_done,
            "ach_regular" => s.online_matches,
            "ach_lan" => s.lan_matches,
            "ach_fortune" => s.coins_earned.clamp(0, u32::MAX as i64) as u32,
            "ach_patron" => s.items_bought,
            _ => 0,
        }
    }

    /// Tiers claimed for achievement `i`.
    pub fn ach_claimed(&self, i: usize) -> usize {
        self.ach.get(&(i as u16)).copied().unwrap_or(0) as usize
    }

    /// Tiers reached (0..=3).
    pub fn ach_reached(&self, i: usize) -> usize {
        let v = self.ach_value(i);
        ACHIEVEMENTS[i].tiers.iter().filter(|&&t| v >= t).count()
    }

    pub fn ach_claimable(&self) -> u32 {
        (0..ACHIEVEMENTS.len()).map(|i| self.ach_reached(i).saturating_sub(self.ach_claimed(i)) as u32).sum()
    }

    pub fn claim_ach(&mut self, i: usize) -> Vec<Reward> {
        let c = self.ach_claimed(i);
        if c >= self.ach_reached(i) {
            return vec![];
        }
        self.ach.insert(i as u16, c as u8 + 1);
        let g = ach_reward(c);
        self.add_coins(g);
        vec![Reward::Coins(g)]
    }

    // ───────────── unlocks ─────────────

    /// Best league tier reached online (None before the first ranked match).
    pub fn best_tier(&self) -> Option<u8> {
        (self.online.best_trophies > 0 || self.online.wins + self.online.losses > 0).then(|| escova_core::ranking::League::of(self.online.best_trophies).tier.index() as u8)
    }

    /// Grants items earned by level, Journey and leagues. Returns what became available.
    pub fn check_unlocks(&mut self) -> Vec<Item> {
        let mut out = vec![];
        let venue = self.journey.venue();
        let tier = self.best_tier();
        for it in Item::all() {
            let ok = match it.source() {
                Source::Start => true,
                Source::Shop => false,
                Source::Level(l) => self.level >= l,
                Source::Venue(v) => venue >= v,
                Source::League(t) => tier.is_some_and(|b| b >= t),
                Source::Stage(i) => self.journey.cleared.get(i).copied().unwrap_or(false),
            };
            if ok && !self.owns(it) {
                self.owned.insert(it);
                self.fresh.insert(it);
                out.push(it);
            }
        }
        out
    }

    /// Pays the first-reach reward of every league tier reached. Returns (tier, coins).
    pub fn check_leagues(&mut self) -> Vec<(u8, i64)> {
        let Some(best) = self.best_tier() else { return vec![] };
        let mut out = vec![];
        for t in 1..=best {
            if self.online.leagues_rewarded.insert(t) {
                let g = league_reward(t);
                self.add_coins(g);
                out.push((t, g));
            }
        }
        out
    }

    // ───────────── journey ─────────────

    pub fn milestone_ready(&self, venue: u8, m: usize) -> bool {
        self.journey.venue_stars(venue) >= STAR_MILESTONES[m] && !self.journey.milestones.contains(&(venue as u16 * 3 + m as u16))
    }

    pub fn claim_milestone(&mut self, venue: u8, m: usize) -> Vec<Reward> {
        if !self.milestone_ready(venue, m) {
            return vec![];
        }
        self.journey.milestones.insert(venue as u16 * 3 + m as u16);
        let g = venue_star_reward(venue, m);
        self.add_coins(g);
        vec![Reward::Coins(g)]
    }

    /// Collects secret `i` of the Journey map, if its venue is open and it is still there.
    pub fn find_secret(&mut self, i: usize) -> Vec<Reward> {
        if i >= SECRET_COUNT || secret(i).0 > self.journey.venue() || !self.journey.secrets.insert(i as u16) {
            return vec![];
        }
        let g = secret_coins(i);
        self.add_coins(g);
        vec![Reward::Coins(g)]
    }

    pub fn milestones_claimable(&self) -> u32 {
        (0..VENUE_COUNT).map(|v| (0..3).filter(|&m| self.milestone_ready(v, m)).count() as u32).sum()
    }

    // ───────────── matches ─────────────

    /// Applies a finished match: stats, challenges, xp, coins, stars.
    pub fn record_match(&mut self, mode: Mode, o: &Outcome, t: u64) -> MatchRewards {
        self.refresh_daily(t);
        let mut r = MatchRewards { level_before: self.level, xp_before: self.xp_progress(), ..Default::default() };
        // stats
        let s = &mut self.stats;
        s.matches += 1;
        s.seconds_played += o.seconds;
        s.escovas += o.escovas;
        s.settebello += o.settebello;
        s.sevens += o.sevens;
        s.coins += o.coins;
        s.cards += o.cards;
        s.primiera += o.primiera;
        s.best_round_escovas = s.best_round_escovas.max(o.best_round_escovas);
        s.best_match_escovas = s.best_match_escovas.max(o.escovas);
        if o.won {
            s.wins += 1;
            s.streak += 1;
            s.best_streak = s.best_streak.max(s.streak);
            if o.scores[1] == 0 {
                s.perfect_wins += 1;
            }
        } else {
            s.losses += 1;
            s.streak = 0;
        }
        let level = mode.level();
        if level == Some(Level::Master) {
            if o.won {
                s.master_wins += 1;
                s.master_streak += 1;
                s.best_master_streak = s.best_master_streak.max(s.master_streak);
                if o.scores[1] == 0 {
                    s.master_perfect += 1;
                }
            } else {
                s.master_streak = 0;
            }
        }
        let hard_win = o.won && (level.is_some_and(|l| l >= Level::Hard) || matches!(mode, Mode::Ranked | Mode::Duo | Mode::Trio | Mode::ArenaOnline));
        if hard_win {
            s.hard_wins += 1;
        }
        if mode == Mode::Lan {
            s.lan_matches += 1;
        }
        if mode.account() {
            s.online_matches += 1;
            if o.won && mode != Mode::Friendly {
                s.online_wins += 1;
            }
            if mode == Mode::Friendly {
                s.friendly_matches += 1;
            }
            for c in &o.opp_country {
                if !c.is_empty() {
                    self.countries_met.insert(c.clone());
                }
            }
        }
        if o.won && (mode == Mode::Duo || matches!(mode, Mode::Team(_))) {
            self.stats.duo_wins += 1;
        }
        // daily challenges
        let mut q = vec![];
        if mode != Mode::Tutorial {
            q.extend(self.quest_add(QuestKind::Play, 1));
            if o.won {
                q.extend(self.quest_add(QuestKind::Win, 1));
                if mode.account() && mode != Mode::Friendly {
                    q.extend(self.quest_add(QuestKind::WinOnline, 1));
                }
                if hard_win {
                    q.extend(self.quest_add(QuestKind::WinHard, 1));
                }
            }
            q.extend(self.quest_add(QuestKind::Escovas, o.escovas));
            q.extend(self.quest_add(QuestKind::SetteBello, o.settebello));
            q.extend(self.quest_add(QuestKind::Coins, o.coins));
            q.extend(self.quest_add(QuestKind::Sevens, o.sevens));
            q.extend(self.quest_add(QuestKind::Primiera, o.primiera));
        }
        // base rewards
        let (coins, xp): (i64, u32) = match mode {
            Mode::Tutorial => (40, 30),
            Mode::Practice(l) | Mode::Team(l) | Mode::Cup(l) | Mode::Arena(l) => {
                // coins are scarce: a win at the hardest level pays what an easy one paid before
                let k = (o.scores[0].max(o.scores[1]) as f32 / 15.0).clamp(0.8, 1.3);
                let g = [2, 4, 6, 10][l.index()] as f32 * k;
                let x = [8, 12, 18, 25][l.index()] as f32 * k;
                if o.won { (g.round() as i64, x.round() as u32) } else { ((g * 0.25).round() as i64, (x * 0.4).round() as u32) }
            }
            Mode::Journey(i) => {
                let x = [10, 14, 20, 28][JOURNEY[i].level.index()];
                if o.won { (journey_win_coins(i), x) } else { (1, x / 2) }
            }
            Mode::Ranked => {
                if o.won { (9, 25) } else { (2, 10) }
            }
            Mode::Duo | Mode::Trio | Mode::ArenaOnline => {
                if o.won { (7, 18) } else { (2, 8) }
            }
            Mode::Friendly | Mode::Lan => (2, 10),
        };
        r.coins = coins + if o.won { o.escovas.min(3) as i64 / 2 } else { 0 };
        r.xp = xp + if o.won { o.escovas.min(5) * 2 } else { 0 };
        if o.forfeit && !o.won {
            // the one who gave up takes nothing from the match
            r.coins = 0;
            r.xp = 0;
        }
        // journey
        if let Mode::Journey(i) = mode {
            let st = &JOURNEY[i];
            r.stars_before = self.journey.stars[i];
            if o.won {
                r.objectives = [true, o.escovas >= st.escovas, o.scores[0] >= o.scores[1] + st.margin];
                let stars = r.objectives.iter().filter(|&&b| b).count() as u8;
                let before = self.journey.venue();
                if !self.journey.cleared[i] {
                    self.journey.cleared[i] = true;
                    r.first_clear = true;
                    r.coins += st.coins;
                }
                let gained = stars.saturating_sub(self.journey.stars[i]);
                self.journey.stars[i] = self.journey.stars[i].max(stars);
                if gained > 0 {
                    q.extend(self.quest_add(QuestKind::Stars, gained as u32));
                }
                let after = self.journey.venue();
                if after > before {
                    r.venue_unlocked = Some(after);
                }
            }
            r.stars_after = self.journey.stars[i];
        }
        // tournaments
        match mode {
            Mode::Cup(_) => {
                if let Some(step) = self.tour.cup.as_mut().and_then(|c| c.record(o.won, o.scores)) {
                    r.coins += step.coins;
                    r.xp += step.xp;
                    if self.tour.cup.as_ref().is_some_and(|c| c.finished()) {
                        self.tour.cup_ended();
                    }
                    r.cup = Some(step);
                }
            }
            Mode::Arena(_) => {
                if let Some(a) = self.tour.arena.as_mut() {
                    let step = a.record(o.won, o.scores);
                    r.coins += step.coins;
                    if step.over {
                        let a = a.clone();
                        self.tour.arena_ended(&a);
                    }
                    r.arena = Some(step);
                }
            }
            _ => {}
        }
        self.add_coins(r.coins);
        let (levels, level_coins) = self.add_xp(r.xp);
        r.levels = levels;
        r.level_coins = level_coins;
        r.unlocked = self.check_unlocks();
        q.sort();
        q.dedup();
        r.quests_done = q;
        r.records = self.update_records(mode, o, t);
        // history
        self.history.push_front(MatchRecord {
            when: t,
            mode: mode.key().to_string(),
            opponent: o.opponent.clone(),
            won: o.won,
            scores: o.scores,
            trophies: o.trophies,
        });
        while self.history.len() > 30 {
            self.history.pop_back();
        }
        r
    }

    /// A tournament match given up (left, or replaced by another match): a lost match in
    /// the Cup or in the Arena. Nothing else is recorded.
    pub fn tour_forfeit(&mut self, mode: Mode, scores: [u32; 2]) {
        match mode {
            Mode::Cup(_) => {
                let ended = self.tour.cup.as_mut().and_then(|c| c.record(false, scores)).is_some();
                if ended {
                    self.tour.cup_ended();
                }
            }
            Mode::Arena(_) => self.arena_lost(scores),
            _ => {}
        }
    }

    /// A lost Arena match with nothing else recorded; the last one ends the Arena and pays.
    fn arena_lost(&mut self, scores: [u32; 2]) {
        let Some(a) = self.tour.arena.as_mut() else { return };
        let step = a.record(false, [scores[0].min(crate::tour::ARENA_TARGET - 1), scores[1].max(crate::tour::ARENA_TARGET)]);
        if step.over {
            let a = a.clone();
            self.tour.arena_ended(&a);
            self.add_coins(step.coins);
        }
    }

    /// Gives up the Arena: every match left counts as lost. Returns the coins it paid.
    pub fn arena_abandon(&mut self) -> i64 {
        let before = self.coins;
        while self.tour.arena.as_ref().is_some_and(|a| !a.over && a.valid()) {
            self.arena_lost([0, 0]);
        }
        self.coins - before
    }

    /// Keeps the personal bests up to date. Returns the records this match broke (a record
    /// set for the first time counts too, from the second match on, so the first match
    /// does not announce five of them at once).
    pub fn update_records(&mut self, mode: Mode, o: &Outcome, t: u64) -> Vec<RecordKind> {
        if mode == Mode::Tutorial || o.forfeit {
            return vec![];
        }
        let quiet = self.stats.matches <= 1;
        let make = |value: u32| Record { value, when: t, mode: mode.key().to_string(), opponent: o.opponent.clone(), target: o.target };
        let mut out = vec![];
        let mut beat = |slot: &mut Option<Record>, value: u32, kind: RecordKind| {
            if value == 0 {
                return;
            }
            // a whole-match best from the longer matches of older versions (to 16, 21 or 31
            // points) cannot be reached in a match to 15: the next match replaces it
            if kind != RecordKind::EscovasRound && kind != RecordKind::Streak && slot.as_ref().is_some_and(|r| !r.current()) {
                *slot = None;
            }
            let better = slot.as_ref().is_none_or(|r| value > r.value);
            if better {
                if slot.is_some() || !quiet {
                    out.push(kind);
                }
                *slot = Some(make(value));
            }
        };
        let rec = &mut self.records;
        beat(&mut rec.escovas_match, o.escovas, RecordKind::EscovasMatch);
        beat(&mut rec.escovas_round, o.best_round_escovas, RecordKind::EscovasRound);
        beat(&mut rec.high_score, o.scores[0], RecordKind::HighScore);
        if o.won {
            beat(&mut rec.margin, o.scores[0].saturating_sub(o.scores[1]), RecordKind::Margin);
            beat(&mut rec.streak, self.stats.streak, RecordKind::Streak);
            if o.seconds > 0 && o.target > 0 {
                let secs = o.seconds.min(u32::MAX as u64) as u32;
                let prev = rec.fastest.get(&o.target);
                if prev.is_none_or(|r| secs < r.value) {
                    if prev.is_some() || !quiet {
                        out.push(RecordKind::Fastest(o.target));
                    }
                    rec.fastest.insert(o.target, make(secs));
                }
            }
        }
        out
    }

    /// Things waiting for the player, per home menu card: (journey, collection, ranking,
    /// challenges, profile).
    pub fn badges(&self) -> Badges {
        Badges {
            journey: self.milestones_claimable(),
            collection: self.fresh.len() as u32,
        }
    }
}

/// Counts shown as small markers on the home screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Badges {
    pub journey: u32,
    pub collection: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_pay_coins_and_unlock_frames() {
        let mut s = Save::default();
        let before = s.coins;
        let (lv, coins) = s.add_xp(10_000);
        assert!(!lv.is_empty() && s.level > 5 && coins > 0);
        assert_eq!(s.coins, before + coins);
        assert!(s.check_unlocks().iter().any(|i| i.kind == Kind::Frame));
    }

    #[test]
    fn shop_prices_and_buying() {
        let mut s = Save::default();
        let t = 1_750_000_000;
        let it = Item::all().into_iter().find(|i| i.price().is_some()).unwrap();
        assert!(!s.buy(it, t) || s.coins >= 0);
        s.coins = 100_000;
        let p = s.price_of(it, t).unwrap();
        let c = s.coins;
        assert!(s.buy(it, t));
        assert_eq!(s.coins, c - p);
        assert!(s.price_of(it, t).is_none() && !s.buy(it, t));
        // frames are never sold
        assert!(Item::all().iter().filter(|i| i.kind == Kind::Frame).all(|i| i.price().is_none()));
        let (f, fp) = s.featured(t).unwrap();
        assert!(fp < f.price().unwrap());
    }

    #[test]
    fn renaming_costs_coins() {
        let mut s = Save::default();
        s.profile.name = "Bello15".into();
        s.coins = crate::data::RENAME_PRICE - 1;
        assert!(!s.rename("Primo99".into()));
        assert_eq!(s.profile.name, "Bello15");
        s.coins = crate::data::RENAME_PRICE + 20;
        assert!(s.rename("Primo99".into()));
        assert_eq!((s.profile.name.as_str(), s.coins), ("Primo99", 20));
    }

    #[test]
    fn match_flow() {
        let mut s = Save::default();
        let t = 1_750_000_000;
        s.refresh_daily(t);
        assert_eq!(s.daily.quests.len(), 3);
        let o = Outcome { won: true, scores: [12, 4], escovas: 3, settebello: 1, ..Default::default() };
        let c = s.coins;
        let r = s.record_match(Mode::Journey(0), &o, t);
        assert!(r.first_clear && r.stars_after == 3);
        assert_eq!(s.coins, c + r.coins + r.level_coins);
        for i in 1..4 {
            s.record_match(Mode::Journey(i), &o, t);
        }
        assert_eq!(s.journey.venue(), 1);
        assert!(s.owns(Item::new(Kind::Table, 1)));
        assert_eq!(s.milestones_claimable(), 3);
        // the Legend's card back: only by beating the last stage
        let legend = Item::new(Kind::Back, LEGEND_BACK);
        assert!(!s.owns(legend) && legend.price().is_none());
        s.record_match(Mode::Journey(JOURNEY.len() - 1), &o, t);
        assert!(s.owns(legend));
        let r = s.claim_milestone(0, 2);
        assert_eq!(r, vec![Reward::Coins(venue_star_reward(0, 2))]);
        assert!(s.claim_milestone(0, 2).is_empty());
    }

    #[test]
    fn achievements_can_be_reached_and_move() {
        let shop = Item::all().into_iter().filter(|i| i.source() == Source::Shop).count() as u32;
        for a in ACHIEVEMENTS {
            assert!(a.tiers[0] < a.tiers[1] && a.tiers[1] < a.tiers[2], "{}", a.key);
            assert_ne!(crate::i18n::tr(a.key), a.key);
            assert_ne!(crate::i18n::tr(a.desc), a.desc);
            // the gold of what has an end is within reach
            let most = match a.key {
                "ach_collector" => Item::all().len() as u32,
                "ach_stars" => JOURNEY.len() as u32 * 3,
                "ach_level" => crate::data::MAX_LEVEL,
                "ach_secrets" => SECRET_COUNT as u32,
                "ach_patron" => shop,
                "ach_trophies" => escova_core::ranking::LADDER[escova_core::ranking::LADDER.len() - 1].2 as u32,
                _ => u32::MAX,
            };
            assert!(a.tiers[2] <= most, "{}: {} of {most}", a.key, a.tiers[2]);
        }
        let at = |key: &str| ACHIEVEMENTS.iter().position(|a| a.key == key).unwrap();
        let mut s = Save::default();
        s.fix();
        let t = 1_750_000_000;
        let win = Outcome { won: true, scores: [16, 0], escovas: 6, sevens: 3, cards: 25, primiera: 1, ..Default::default() };
        for _ in 0..3 {
            s.record_match(Mode::Practice(Level::Master), &win, t);
        }
        assert_eq!(s.ach_value(at("ach_untouchable")), 3);
        assert_eq!(s.ach_value(at("ach_master_streak")), 3);
        assert_eq!(s.ach_value(at("ach_big_match")), 6);
        assert_eq!(s.ach_value(at("ach_sevens")), 9);
        assert_eq!(s.ach_value(at("ach_hard")), 3);
        // a loss to Master ends the run, not the record; other levels leave it alone
        s.record_match(Mode::Practice(Level::Easy), &Outcome { won: false, ..win.clone() }, t);
        assert_eq!(s.stats.master_streak, 3);
        s.record_match(Mode::Practice(Level::Master), &Outcome { won: false, ..win.clone() }, t);
        assert_eq!((s.stats.master_streak, s.ach_value(at("ach_master_streak"))), (0, 3));
        s.record_match(Mode::Lan, &win, t);
        assert_eq!(s.ach_value(at("ach_lan")), 1);
        assert_eq!(s.ach_value(at("ach_regular")), 0, "the local network is not online");
    }

    #[test]
    fn secrets_are_found_once_in_open_venues() {
        let mut s = Save::default();
        s.fix();
        let coins = s.coins;
        // venue 1 is closed: its secrets cannot be taken yet
        assert!(s.find_secret(SECRETS_PER_VENUE).is_empty());
        let got = s.find_secret(0);
        assert_eq!(got, vec![Reward::Coins(secret_coins(0))]);
        assert_eq!(s.coins, coins + secret_coins(0));
        assert!(s.find_secret(0).is_empty(), "a chest is only full once");
        assert!(s.find_secret(SECRET_COUNT).is_empty());
        assert!(secret_coins(0) > secret_coins(1), "the chest holds more than a purse");
        assert_eq!(s.ach_value(ACHIEVEMENTS.iter().position(|a| a.key == "ach_secrets").unwrap()), 1);
        // every spot is in the open middle of its region, clear of the faded seams
        for i in 0..SECRET_COUNT {
            let (_, (x, y), _) = secret(i);
            assert!((60.0..1860.0).contains(&x) && (250.0..1440.0).contains(&y), "secret {i}");
        }
    }

    #[test]
    fn records_follow_the_best_matches() {
        let mut s = Save::default();
        let t = 1_750_000_000;
        let o = |won, scores, escovas, seconds| Outcome { won, scores, escovas, best_round_escovas: escovas.min(2), seconds, target: 15, opponent: "Nico".into(), ..Default::default() };
        // the first match sets the records without announcing them
        let r = s.record_match(Mode::Practice(Level::Easy), &o(true, [21, 9], 3, 600), t);
        assert!(r.records.is_empty());
        assert_eq!(s.records.escovas_match.as_ref().unwrap().value, 3);
        assert_eq!(s.records.fastest[&15].value, 600);
        // a slower win with more escovas
        let r = s.record_match(Mode::Practice(Level::Easy), &o(true, [22, 4], 5, 700), t + 10);
        assert!(r.records.contains(&RecordKind::EscovasMatch) && r.records.contains(&RecordKind::Margin) && r.records.contains(&RecordKind::Streak));
        assert!(!r.records.iter().any(|k| matches!(k, RecordKind::Fastest(_))));
        assert_eq!(s.records.streak.as_ref().unwrap().value, 2);
        // a loss keeps the win records, a forfeit sets nothing
        let r = s.record_match(Mode::Ranked, &Outcome { forfeit: true, ..o(true, [30, 0], 9, 10) }, t + 20);
        assert!(r.records.is_empty());
        let r = s.record_match(Mode::Practice(Level::Easy), &o(false, [12, 21], 1, 100), t + 30);
        assert!(r.records.is_empty());
        assert_eq!(s.records.fastest[&15].value, 600);
        // giving up is a loss that pays nothing
        let losses = s.stats.losses;
        let r = s.record_match(Mode::Duo, &Outcome { forfeit: true, ..o(false, [3, 5], 1, 60) }, t + 40);
        assert_eq!((r.coins, r.xp, s.stats.losses, s.stats.streak), (0, 0, losses + 1, 0));
        // the tutorial never counts
        assert!(s.update_records(Mode::Tutorial, &o(true, [1, 0], 9, 5), t).is_empty());
        // a best from the matches to 31 points of older versions gives way to today's
        s.records.high_score = Some(crate::save::Record { value: 34, target: 31, ..Default::default() });
        s.record_match(Mode::Practice(Level::Easy), &o(true, [16, 9], 1, 900), t + 40);
        assert_eq!(s.records.high_score.as_ref().map(|r| (r.value, r.target)), Some((16, 15)));
    }

    /// The economy is meant to be scarce: a typical day of play (ten matches against the
    /// Medium computer, half of them won, and the three daily challenges) does not buy even
    /// a Common piece, and a Legendary one is a goal of weeks.
    #[test]
    fn a_purchase_takes_days_of_play() {
        use crate::data::{QuestKind, Rarity};
        let mut s = Save::default();
        let start = s.coins;
        let t = 1_750_000_000;
        for k in 0..10 {
            let won = k % 2 == 0;
            let o = Outcome { won, scores: if won { [16, 9] } else { [8, 15] }, escovas: 2, seconds: 400, target: 15, opponent: "Nico".into(), ..Default::default() };
            s.record_match(Mode::Practice(Level::Medium), &o, t + k);
        }
        // matches alone, without what levels and achievements pay along the way
        let matches: i64 = (0..10).map(|k| if k % 2 == 0 { 10 + 2 } else { 3 }).sum::<i64>() + 5;
        assert!(matches <= 90, "ten matches pay {matches}");
        let quests = QuestKind::ALL.iter().map(|k| k.reward(*k.targets().last().unwrap()).0).max().unwrap() * 3;
        let day = matches + quests;
        assert!(day < Rarity::Common.price(), "a day pays {day}");
        assert!(Rarity::Legendary.price() / day >= 30, "a Legendary piece in {} days", Rarity::Legendary.price() / day);
        assert!(s.coins > start);
    }

    #[test]
    fn league_rewards_are_paid_once() {
        let mut s = Save::default();
        s.online.best_trophies = 700;
        s.online.wins = 10;
        let got = s.check_leagues();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), vec![1, 2]);
        assert!(s.check_leagues().is_empty());
    }
}
