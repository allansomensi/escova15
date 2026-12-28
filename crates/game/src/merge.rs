//! The merge of two progresses that grew apart: this device's and the account's, when both
//! changed since they last matched (see [`crate::cloud`]). Nothing the player did on either
//! side is thrown away, and no choice is asked of them.
//!
//! It is a three-way merge: the progress both sides started from (the *base*: the last one
//! this device and the account agreed on) tells what each side did since, and both sides'
//! work is kept:
//!
//! * counters that only grow by play (matches, wins, escovas, seconds played…): the base
//!   plus what each side added;
//! * the coins, which are spent as well as earned: the base plus each side's difference (a
//!   purchase on one device and a win on the other both count; no coin is made twice, none
//!   is lost). The same coins spent on two devices leave the balance below zero: a debt,
//!   paid back by the next coins earned, before anything else can be bought;
//! * sets (pieces owned, stages cleared, secrets, milestones, leagues rewarded, hints,
//!   countries met, secret masters met and beaten…): everything either side has; the pieces
//!   not looked at yet lose the ones looked at on either side (a piece bought on both sides
//!   gives one price back);
//! * bests (stars per stage, achievement tiers claimed, personal records, best runs, best
//!   Cup finish, highest venue seen): the best of the two;
//! * experience: the base's total plus what each side gained, turned back into a level and
//!   points (the levels reached pay their coins once);
//! * the match history: both lists, newest first, as long as it is kept;
//! * choices (deck, card back, avatar, frame, table, effect, name, country, the quick
//!   match's and the next tournament's settings) and the current runs of wins: the side that
//!   changed it, and when both did, the side that changed its choices (or played) last;
//! * the server's own numbers (trophies, ranked wins and losses): the later ones;
//! * the day's challenges, when both sides are on the same day: each one's progress from
//!   both, claimed if claimed on either; otherwise the later day's. The week's event goes the
//!   same way, and its seals are a set;
//! * the same Cup or Arena played on both sides apart from each other (two devices offline):
//!   the run that did worse, the one that can end with fewer wins, and what the other one
//!   paid is taken back, so a match lost on one device is never a second chance on the
//!   other; of two different ones, the newer one;
//! * the computer rivals: the matches against each added up, the last result from the side
//!   that played last.
//!
//! A reward paid once ever (or once a day) and claimed on both sides was paid twice, once on
//! each: a daily challenge, a goal of the week's event, an achievement tier, a star milestone, a secret, a league, the
//! day's first win, the visitor's challenge, the tutorial, a Journey stage's first clear, a
//! secret master's first defeat, a level, the same Cup round or Arena. The merge takes the
//! second payment back, so nothing is paid twice.
//!
//! A device that played on its own before it ever synced, signing in to an account, merges
//! with a new player's progress as the base (see [`crate::cloud`]). Without any base (a
//! device that synced before merges kept one, or an account that lost its latest revisions),
//! there is no telling what each side did: every set is joined, every best kept, and every
//! number takes the larger side, the coins included. Nothing earned on either side is lost,
//! and nothing is counted twice (the two may well be copies of the same progress).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;

use crate::data::{self, JOURNEY};
use crate::event::{EventSave, GOAL_REWARD, SEAL_REWARD};
use crate::save::{Daily, Journey, MatchRecord, OnlineSave, PracticeCfg, Profile, Quest, Record, Records, Rival, Save, Stats};
use crate::tour::{Arena, Cup, Run, Tournaments};

/// One side of a merge: its progress, and when its player last changed one of their choices
/// (unix seconds, 0 when not known).
#[derive(Clone, Copy)]
pub struct Side<'a> {
    pub save: &'a Save,
    pub chose: u64,
}

/// What both sides were paid for the same reward: taken back once.
#[derive(Default)]
struct Twice {
    coins: i64,
    xp: u64,
    quests: u32,
    visits: u32,
    cups_won: [u32; 4],
    arenas: u32,
    medals: [u32; 3],
    /// Shop items bought on both sides: one price goes back (not as earnings).
    refund: i64,
    bought: u32,
}

/// What the merge looks at.
struct M<'a> {
    b: Option<&'a Save>,
    l: &'a Save,
    r: &'a Save,
    /// The remote side changed its choices last.
    remote_chose: bool,
    /// The remote side played last.
    remote_played: bool,
    twice: Twice,
}

/// Merges `local` (this device's progress) and `remote` (the account's) from `base`, the
/// progress both started from (`None` when not known). The device's own fields (settings,
/// update checks, the sync state and the account's token) are `local`'s.
pub fn merge(base: Option<&Save>, local: Side, remote: Side) -> Save {
    if progress(local.save) == progress(remote.save) {
        // the same progress on both sides (one side's own upload, come back): nothing to add
        let mut s = local.save.clone();
        s.fix();
        return s;
    }
    let last = |s: &Save| s.history.iter().map(|h| h.when).max().unwrap_or(0);
    let mut m = M { b: base, l: local.save, r: remote.save, remote_chose: remote.chose > local.chose, remote_played: last(remote.save) > last(local.save), twice: Twice::default() };
    let (b, l, r) = (m.b, m.l, m.r);
    let rc = m.remote_chose;
    // the device's own fields (settings, updates, cloud, online.token) come with the clone
    let mut s = l.clone();
    s.version = l.version.max(r.version);
    s.profile = profile(b.map(|b| &b.profile), &l.profile, &r.profile, rc);
    s.onboarded = l.onboarded || r.onboarded;
    s.tutorial_done = l.tutorial_done || r.tutorial_done;
    s.tutorial_paid = l.tutorial_paid || r.tutorial_paid;
    if b.is_some_and(|b| !b.tutorial_paid) && l.tutorial_paid && r.tutorial_paid {
        m.twice.coins += data::TUTORIAL_REWARD.0;
        m.twice.xp += u64::from(data::TUTORIAL_REWARD.1);
    }
    s.hints = union(&l.hints, &r.hints);
    s.owned = union(&l.owned, &r.owned);
    for it in both_added(b.map(|b| &b.owned), &l.owned, &r.owned) {
        // (the day's deal is the cheaper price either side may have paid)
        if let Some(p) = it.price() {
            let deal = l.daily.deal == Some(*it) || r.daily.deal == Some(*it);
            m.twice.refund += if deal { p * 3 / 4 } else { p };
            m.twice.bought += 1;
        }
    }
    s.fresh = set3(b.map(|b| &b.fresh), &l.fresh, &r.fresh).intersection(&s.owned).copied().collect();
    s.daily = daily(&mut m);
    s.event = event(&mut m);
    s.ach = achievements(&mut m);
    s.stats = stats(&m);
    s.journey = journey(&mut m);
    s.online = online(&mut m);
    s.history = history(&l.history, &r.history);
    s.practice = practice(b.map(|b| &b.practice), &l.practice, &r.practice, rc);
    s.countries_met = union(&l.countries_met, &r.countries_met);
    s.records = records(&l.records, &r.records);
    s.tour = tour(&mut m);
    s.rivals = rivals(&m);

    // experience, then the coins: both give back what was paid twice
    let total = count(b.map(total_xp), total_xp(l), total_xp(r)).saturating_sub(m.twice.xp);
    (s.level, s.xp) = from_total(total);
    // each side paid the levels it reached; the merged progress pays each level reached once
    let levels = match b {
        Some(b) => level_coins(b.level, s.level) - level_coins(b.level, l.level) - level_coins(b.level, r.level),
        None => 0,
    };
    // (below zero when both sides spent the same coins: a debt, which the next coins earned
    // pay back)
    let coins = match b {
        Some(b) => l.coins.saturating_add(r.coins).saturating_sub(b.coins),
        None => l.coins.max(r.coins),
    };
    s.coins = coins + levels - m.twice.coins + m.twice.refund;
    s.stats.coins_earned = (s.stats.coins_earned + levels - m.twice.coins).max(0);
    s.stats.quests_done = s.stats.quests_done.saturating_sub(m.twice.quests);
    s.stats.items_bought = s.stats.items_bought.saturating_sub(m.twice.bought);
    s.stats.visits = s.stats.visits.saturating_sub(m.twice.visits);
    for t in 0..4 {
        s.tour.cups_won[t] = s.tour.cups_won[t].saturating_sub(m.twice.cups_won[t]);
    }
    s.tour.arenas = s.tour.arenas.saturating_sub(m.twice.arenas);
    for k in 0..3 {
        s.tour.arena_medals[k] = s.tour.arena_medals[k].saturating_sub(m.twice.medals[k]);
    }
    s.fix();
    s
}

/// What a backup of this same account brings back into the current progress: whatever it
/// has that the current one is missing and that is never spent or played again (pieces,
/// Journey stages, stars and secrets, secret masters met, achievement tiers and star
/// milestones as claimed, records, countries met, hints). The coins, the experience, the
/// counters, the day's challenges, the tournaments, the server's numbers, the computer
/// rivals, the choices and the match paused stay as they are: bringing back a backup never
/// gives back coins spent or a match lost since, and never pays a reward twice.
pub fn recover(current: &Save, backup: &Save) -> Save {
    let mut s = merge(None, Side { save: current, chose: u64::MAX }, Side { save: backup, chose: 0 });
    let c = current;
    (s.coins, s.level, s.xp) = (c.coins, c.level, c.xp);
    s.profile = c.profile.clone();
    s.stats = c.stats.clone();
    s.daily = c.daily.clone();
    s.event = EventSave { seals: std::mem::take(&mut s.event.seals), ..c.event.clone() };
    s.tour = c.tour.clone();
    s.online = c.online.clone();
    s.rivals = c.rivals.clone();
    s.history = c.history.clone();
    s.practice = c.practice.clone();
    s.fresh = c.fresh.clone();
    s.fix();
    s
}

// ───────────────────────── rules ─────────────────────────

/// A counter: the base plus what each side added (never below zero); without a base, the
/// larger side.
fn count<T>(b: Option<T>, l: T, r: T) -> T
where
    T: Copy + Ord + Into<i128> + TryFrom<i128>,
{
    match b {
        Some(b) => T::try_from((l.into() + r.into() - b.into()).max(0)).unwrap_or(l.max(r)),
        None => l.max(r),
    }
}

/// A choice: the side that changed it; when both did, the newer one (`remote_newer`).
fn pick<T: Clone + PartialEq>(b: Option<&T>, l: &T, r: &T, remote_newer: bool) -> T {
    if l == r {
        return l.clone();
    }
    match b {
        Some(b) if l == b => r.clone(),
        Some(b) if r == b => l.clone(),
        _ if remote_newer => r.clone(),
        _ => l.clone(),
    }
}

fn union<T: Ord + Clone>(l: &BTreeSet<T>, r: &BTreeSet<T>) -> BTreeSet<T> {
    l.union(r).cloned().collect()
}

/// A set either side may add to or take from: what both kept, and what either added.
fn set3<T: Ord + Clone>(b: Option<&BTreeSet<T>>, l: &BTreeSet<T>, r: &BTreeSet<T>) -> BTreeSet<T> {
    let Some(b) = b else { return union(l, r) };
    let kept = b.iter().filter(|x| l.contains(x) && r.contains(x));
    let added = l.iter().chain(r.iter()).filter(|x| !b.contains(x));
    kept.chain(added).cloned().collect()
}

/// What both sides added to a set since the base (paid on each).
fn both_added<'a, T: Ord>(b: Option<&'a BTreeSet<T>>, l: &'a BTreeSet<T>, r: &'a BTreeSet<T>) -> impl Iterator<Item = &'a T> {
    l.intersection(r).filter(move |x| b.is_some_and(|b| !b.contains(x)))
}

/// Whether two values are the same (for the ones that do not compare themselves).
fn same<T: Serialize>(a: &T, b: &T) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

/// A save's progress: the save without what belongs to the device (settings, update checks,
/// the sync state, the account's token).
pub fn progress(s: &Save) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(s).ok()?;
    let o = v.as_object_mut()?;
    for k in ["settings", "updates", "cloud"] {
        o.remove(k);
    }
    o.get_mut("online")?.as_object_mut()?.remove("token");
    Some(v)
}

/// All the experience a progress gathered: every level passed and the points into the next.
pub fn total_xp(s: &Save) -> u64 {
    (1..s.level.clamp(1, data::MAX_LEVEL)).map(|l| u64::from(data::xp_need(l))).sum::<u64>() + u64::from(s.xp)
}

/// The level and the points into the next one of a total experience.
fn from_total(mut t: u64) -> (u32, u32) {
    let mut level = 1;
    while level < data::MAX_LEVEL && t >= u64::from(data::xp_need(level)) {
        t -= u64::from(data::xp_need(level));
        level += 1;
    }
    let xp = if level >= data::MAX_LEVEL { 0 } else { t as u32 };
    (level, xp)
}

/// Coins paid for reaching the levels after `from` up to `to`.
fn level_coins(from: u32, to: u32) -> i64 {
    (from + 1..=to).map(data::level_reward).sum()
}

// ───────────────────────── the parts ─────────────────────────

fn profile(b: Option<&Profile>, l: &Profile, r: &Profile, rc: bool) -> Profile {
    let mut p = l.clone();
    p.name = pick(b.map(|b| &b.name), &l.name, &r.name, rc);
    p.country = pick(b.map(|b| &b.country), &l.country, &r.country, rc);
    p.avatar = pick(b.map(|b| &b.avatar), &l.avatar, &r.avatar, rc);
    p.frame = pick(b.map(|b| &b.frame), &l.frame, &r.frame, rc);
    p.back = pick(b.map(|b| &b.back), &l.back, &r.back, rc);
    p.deck = pick(b.map(|b| &b.deck), &l.deck, &r.deck, rc);
    p.spanish_decks = pick(b.map(|b| &b.spanish_decks), &l.spanish_decks, &r.spanish_decks, rc);
    p.table = pick(b.map(|b| &b.table), &l.table, &r.table, rc);
    p.fx = pick(b.map(|b| &b.fx), &l.fx, &r.fx, rc);
    // when the player began (it also seeds the day's challenges): the earliest one known
    p.created = [b.map_or(0, |b| b.created), l.created, r.created].into_iter().filter(|&c| c != 0).min().unwrap_or(0);
    p
}

fn practice(b: Option<&PracticeCfg>, l: &PracticeCfg, r: &PracticeCfg, rc: bool) -> PracticeCfg {
    let mut p = l.clone();
    p.level = pick(b.map(|b| &b.level), &l.level, &r.level, rc);
    p.target = pick(b.map(|b| &b.target), &l.target, &r.target, rc);
    p.players = pick(b.map(|b| &b.players), &l.players, &r.players, rc);
    p.sevens = pick(b.map(|b| &b.sevens), &l.sevens, &r.sevens, rc);
    p.hand = pick(b.map(|b| &b.hand), &l.hand, &r.hand, rc);
    p.stake = pick(b.map(|b| &b.stake), &l.stake, &r.stake, rc);
    p
}

fn stats(m: &M) -> Stats {
    let (b, l, r) = (m.b.map(|b| &b.stats), &m.l.stats, &m.r.stats);
    let mut s = l.clone();
    macro_rules! counts {
        ($($f:ident),*) => { $( s.$f = count(b.map(|b| b.$f), l.$f, r.$f); )* };
    }
    macro_rules! bests {
        ($($f:ident),*) => { $( s.$f = l.$f.max(r.$f); )* };
    }
    counts!(matches, wins, losses, escovas, settebello, bello_escovas, sevens, coins, cards, master_wins, hard_wins, online_wins, online_matches, duo_wins, perfect_wins, primiera, friendly_matches, lan_matches, seconds_played, coins_earned, items_bought, quests_done, master_perfect, visits);
    bests!(best_streak, best_round_escovas, best_match_escovas, best_master_streak);
    // the runs going on now: the side that played last
    s.streak = pick(b.map(|b| &b.streak), &l.streak, &r.streak, m.remote_played).min(s.best_streak);
    s.master_streak = pick(b.map(|b| &b.master_streak), &l.master_streak, &r.master_streak, m.remote_played).min(s.best_master_streak);
    s
}

fn achievements(m: &mut M) -> BTreeMap<u16, u8> {
    let (ls, rs) = (m.l, m.r);
    let (l, r) = (&ls.ach, &rs.ach);
    let mut out = l.clone();
    for (&k, &t) in r {
        let e = out.entry(k).or_insert(0);
        *e = (*e).max(t);
    }
    if let Some(b) = m.b {
        // the tiers both sides claimed since the base were paid on each
        for (&k, &lt) in l {
            let both = lt.min(r.get(&k).copied().unwrap_or(0));
            for tier in b.ach.get(&k).copied().unwrap_or(0)..both {
                m.twice.coins += data::ach_reward(tier as usize);
            }
        }
    }
    out
}

fn journey(m: &mut M) -> Journey {
    let (bs, ls, rs) = (m.b, m.l, m.r);
    let (b, l, r) = (bs.map(|b| &b.journey), &ls.journey, &rs.journey);
    let mut j = l.clone();
    let n = l.stars.len().max(r.stars.len());
    j.stars = (0..n).map(|i| l.stars.get(i).copied().unwrap_or(0).max(r.stars.get(i).copied().unwrap_or(0))).collect();
    let n = l.cleared.len().max(r.cleared.len());
    j.cleared = (0..n).map(|i| l.cleared.get(i).copied().unwrap_or(false) || r.cleared.get(i).copied().unwrap_or(false)).collect();
    if let Some(b) = b {
        // a stage's prize is paid with its first clear
        for (i, stage) in JOURNEY.iter().enumerate().take(n) {
            let had = b.cleared.get(i).copied().unwrap_or(false);
            if !had && l.cleared.get(i).copied().unwrap_or(false) && r.cleared.get(i).copied().unwrap_or(false) {
                m.twice.coins += stage.coins;
            }
        }
    }
    j.milestones = union(&l.milestones, &r.milestones);
    for &k in both_added(b.map(|b| &b.milestones), &l.milestones, &r.milestones) {
        m.twice.coins += data::venue_star_reward((k / 3) as u8, (k % 3) as usize);
    }
    j.seen_venue = l.seen_venue.max(r.seen_venue);
    j.seen_stage = l.seen_stage.max(r.seen_stage);
    j.album_seen = union(&l.album_seen, &r.album_seen);
    j.secrets = union(&l.secrets, &r.secrets);
    for &i in both_added(b.map(|b| &b.secrets), &l.secrets, &r.secrets) {
        m.twice.coins += data::secret_coins(i as usize);
    }
    j.hidden_met = union(&l.hidden_met, &r.hidden_met);
    j.hidden_beaten = union(&l.hidden_beaten, &r.hidden_beaten);
    for &k in both_added(b.map(|b| &b.hidden_beaten), &l.hidden_beaten, &r.hidden_beaten) {
        if let Some(h) = data::Hidden::ALL.get(k as usize) {
            m.twice.coins += h.coins();
            m.twice.xp += 100;
        }
    }
    j
}

fn online(m: &mut M) -> OnlineSave {
    let (bs, ls, rs) = (m.b, m.l, m.r);
    let (b, l, r) = (bs.map(|b| &b.online), &ls.online, &rs.online);
    // (the token stays this device's)
    let mut o = l.clone();
    // the server's own numbers (it sends them again at the next sign-in anyway): the later
    // ones, those of the side that has more ranked matches
    let played = |o: &OnlineSave| o.wins + o.losses;
    o.trophies = match played(l).cmp(&played(r)) {
        std::cmp::Ordering::Less => r.trophies,
        std::cmp::Ordering::Greater => l.trophies,
        std::cmp::Ordering::Equal => pick(b.map(|b| &b.trophies), &l.trophies, &r.trophies, true),
    };
    o.wins = l.wins.max(r.wins);
    o.losses = l.losses.max(r.losses);
    o.name = pick(b.map(|b| &b.name), &l.name, &r.name, m.remote_chose);
    o.best_trophies = l.best_trophies.max(r.best_trophies);
    o.leagues_rewarded = union(&l.leagues_rewarded, &r.leagues_rewarded);
    for &t in both_added(b.map(|b| &b.leagues_rewarded), &l.leagues_rewarded, &r.leagues_rewarded) {
        m.twice.coins += data::league_reward(t);
    }
    o.registered = l.registered || r.registered;
    o
}

/// Both histories, newest first, each match once (in the same order whichever side merges).
fn history(l: &VecDeque<MatchRecord>, r: &VecDeque<MatchRecord>) -> VecDeque<MatchRecord> {
    let key = |h: &MatchRecord| (std::cmp::Reverse(h.when), h.mode.clone(), h.opponent.clone(), h.won, h.scores, h.trophies);
    let all: BTreeMap<_, &MatchRecord> = l.iter().chain(r.iter()).map(|h| (key(h), h)).collect();
    all.into_values().take(30).cloned().collect()
}

fn records(l: &Records, r: &Records) -> Records {
    // (the same value on both sides: the one reached first holds it)
    let better = |a: &Option<Record>, b: &Option<Record>, lower: bool| match (a, b) {
        (Some(x), Some(y)) if (lower && y.value < x.value) || (!lower && y.value > x.value) || (y.value == x.value && y.when < x.when) => Some(y.clone()),
        (Some(x), _) => Some(x.clone()),
        (None, y) => y.clone(),
    };
    let mut out = l.clone();
    out.escovas_match = better(&l.escovas_match, &r.escovas_match, false);
    out.escovas_round = better(&l.escovas_round, &r.escovas_round, false);
    out.high_score = better(&l.high_score, &r.high_score, false);
    out.margin = better(&l.margin, &r.margin, false);
    out.streak = better(&l.streak, &r.streak, false);
    for (k, y) in &r.fastest {
        let x = out.fastest.get(k).cloned();
        if let Some(best) = better(&x, &Some(y.clone()), true) {
            out.fastest.insert(*k, best);
        }
    }
    out
}

fn rivals(m: &M) -> BTreeMap<String, Rival> {
    let (b, l, r) = (m.b.map(|b| &b.rivals), &m.l.rivals, &m.r.rivals);
    let names: BTreeSet<&String> = l.keys().chain(r.keys()).collect();
    names
        .into_iter()
        .map(|n| {
            let get = |s: &BTreeMap<String, Rival>| s.get(n).copied().unwrap_or_default();
            let (bv, lv, rv) = (b.map(get), get(l), get(r));
            let met = count(bv.map(|v| v.met), lv.met, rv.met);
            let beaten = count(bv.map(|v| v.beaten), lv.beaten, rv.beaten).min(met);
            let last_won = pick(bv.as_ref().map(|v| &v.last_won), &lv.last_won, &rv.last_won, m.remote_played);
            (n.clone(), Rival { met, beaten, last_won })
        })
        // (one a side forgot, as it keeps only the most met, and the other did not meet)
        .filter(|(_, v)| v.met > 0)
        .collect()
}

// ───────────────────────── the day's challenges ─────────────────────────

fn daily(m: &mut M) -> Daily {
    let mut d = daily_of(m);
    // (a day dealt on either side is dealt)
    for &day in m.l.daily.dealt.iter().chain(&m.r.daily.dealt) {
        d.note_dealt(day);
    }
    d
}

fn daily_of(m: &mut M) -> Daily {
    let (bs, ls, rs) = (m.b, m.l, m.r);
    let (l, r) = (&ls.daily, &rs.daily);
    // another day: the later one's (the earlier day is over)
    if l.day != r.day {
        return if r.day > l.day { r.clone() } else { l.clone() };
    }
    // the same day: what the base had of it (nothing, if the base is from an earlier day)
    let empty = Daily { day: l.day, ..Default::default() };
    let b = bs.map(|b| if b.daily.day == l.day { &b.daily } else { &empty });
    let mut d = l.clone();
    let n = l.quests.len().max(r.quests.len());
    d.quests = (0..n).filter_map(|i| quest(m, b.and_then(|b| b.quests.get(i)), b.is_some(), l.quests.get(i), r.quests.get(i))).collect();
    d.rerolls = count(b.map(|b| b.rerolls), l.rerolls, r.rerolls);
    d.first_win = l.first_win || r.first_win;
    if b.is_some_and(|b| !b.first_win) && l.first_win && r.first_win {
        m.twice.coins += data::FIRST_WIN_COINS;
    }
    // (the day's deal is chosen when the day begins: both sides normally have the same)
    d.deal = pick(b.map(|b| &b.deal), &l.deal, &r.deal, false).or(l.deal).or(r.deal);
    if l.visitor == r.visitor {
        d.visitor = l.visitor;
        d.visitor_done = l.visitor_done || r.visitor_done;
        let was = b.is_some_and(|b| b.visitor == l.visitor && b.visitor_done);
        if let Some(v) = l.visitor.filter(|_| b.is_some() && !was && l.visitor_done && r.visitor_done) {
            let (coins, xp) = v.reward();
            m.twice.coins += coins;
            m.twice.xp += u64::from(xp);
            m.twice.visits += 1;
        }
    } else {
        // two visitors for the same day (one side began the day with another one): the one
        // whose challenge was met, else the one that is new since the base, else this
        // device's
        let new_l = b.is_none_or(|b| b.visitor != l.visitor);
        let take_r = match (l.visitor_done, r.visitor_done) {
            (false, true) => true,
            (true, false) => false,
            _ => l.visitor.is_none() || !new_l,
        };
        (d.visitor, d.visitor_done) = if take_r { (r.visitor, r.visitor_done) } else { (l.visitor, l.visitor_done) };
    }
    d
}

/// One challenge slot of the same day on both sides.
fn quest(m: &mut M, b: Option<&Quest>, based: bool, l: Option<&Quest>, r: Option<&Quest>) -> Option<Quest> {
    let (l, r) = match (l, r) {
        (Some(l), Some(r)) => (l, r),
        (l, r) => return l.or(r).cloned(),
    };
    let alike = |a: &Quest, b: &Quest| a.kind == b.kind && a.target == b.target;
    if alike(l, r) {
        // (a slot replaced since the base started over from nothing)
        let zero = Quest { kind: l.kind, target: l.target, ..Default::default() };
        let b = based.then(|| b.filter(|b| alike(b, l)).unwrap_or(&zero));
        let mut q = l.clone();
        q.claimed = l.claimed || r.claimed;
        q.progress = count(b.map(|b| b.progress), l.progress, r.progress).min(l.target);
        if q.claimed {
            q.progress = q.progress.max(l.target);
        }
        if let (Some(b), Some(k)) = (b, l.kind)
            && !b.claimed
            && l.claimed
            && r.claimed
        {
            let (coins, xp) = k.reward(l.target);
            m.twice.coins += coins;
            m.twice.xp += u64::from(xp);
            m.twice.quests += 1;
        }
        return Some(q);
    }
    // a side replaced the challenge: the claimed one, else the one that is new since the
    // base, else the one further along
    let done = |q: &Quest| q.progress as f32 / q.target.max(1) as f32;
    let new = |q: &Quest| b.is_some_and(|b| !alike(b, q));
    let take_r = match (l.claimed, r.claimed) {
        (true, false) => false,
        (false, true) => true,
        _ if new(r) != new(l) => new(r),
        _ => done(r) > done(l),
    };
    Some(if take_r { r.clone() } else { l.clone() })
}

// ───────────────────────── the week's event ─────────────────────────

fn event(m: &mut M) -> EventSave {
    let (bs, ls, rs) = (m.b, m.l, m.r);
    let (l, r) = (&ls.event, &rs.event);
    let mut e = if r.week > l.week { r.clone() } else { l.clone() };
    if l.week == r.week && !l.goals.is_empty() && !r.goals.is_empty() {
        // the same week: what the base had of it (nothing, if the base is from an earlier one)
        let empty = EventSave::default();
        let b = bs.map(|b| if b.event.week == l.week { &b.event } else { &empty });
        for (i, (q, o)) in e.goals.iter_mut().zip(&r.goals).enumerate() {
            let was = b.map(|b| b.goals.get(i).cloned().unwrap_or_default());
            q.progress = count(was.as_ref().map(|w| w.progress), q.progress, o.progress).min(q.target);
            if was.is_some_and(|w| !w.claimed) && q.claimed && o.claimed {
                m.twice.coins += GOAL_REWARD.0;
                m.twice.xp += u64::from(GOAL_REWARD.1);
            }
            q.claimed |= o.claimed;
            if q.claimed {
                q.progress = q.target;
            }
        }
        if b.is_some_and(|b| !b.sealed) && l.sealed && r.sealed {
            m.twice.coins += SEAL_REWARD.0;
            m.twice.xp += u64::from(SEAL_REWARD.1);
        }
        e.sealed = l.sealed || r.sealed;
    }
    e.seals = union(&l.seals, &r.seals);
    if !e.sealed && !e.goals.is_empty() && e.goals.iter().all(|q| q.claimed) {
        // the goals were claimed some here and some there: together they make the seal, and
        // neither side paid its coins
        e.sealed = true;
        e.seals.insert(e.theme().key.to_string());
        m.twice.coins -= SEAL_REWARD.0;
    }
    // (a week dealt on either side is dealt)
    for &w in l.dealt.iter().chain(&r.dealt) {
        e.note_dealt(w);
    }
    e
}

// ───────────────────────── tournaments ─────────────────────────

fn tour(m: &mut M) -> Tournaments {
    let (bs, ls, rs) = (m.b, m.l, m.r);
    let (b, l, r) = (bs.map(|b| &b.tour), &ls.tour, &rs.tour);
    let mut t = l.clone();
    let cups = forks(m, false);
    let arenas = forks(m, true);
    t.cup = slot(b.map(|b| &b.cup), &l.cup, &r.cup, &cups, Cup::run);
    t.arena = slot(b.map(|b| &b.arena), &l.arena, &r.arena, &arenas, Arena::run);
    for i in 0..4 {
        t.cups_played[i] = count(b.map(|b| b.cups_played[i]), l.cups_played[i], r.cups_played[i]);
        t.cups_won[i] = count(b.map(|b| b.cups_won[i]), l.cups_won[i], r.cups_won[i]);
        t.cup_best[i] = l.cup_best[i].max(r.cup_best[i]);
    }
    for i in 0..3 {
        t.arena_medals[i] = count(b.map(|b| b.arena_medals[i]), l.arena_medals[i], r.arena_medals[i]);
        t.online_podiums[i] = l.online_podiums[i].max(r.online_podiums[i]);
    }
    t.arenas = count(b.map(|b| b.arenas), l.arenas, r.arenas);
    let better = |p: u8, q: u8| p > 0 && (q == 0 || p < q);
    t.arena_best_place = if better(r.arena_best_place, l.arena_best_place) { r.arena_best_place } else { l.arena_best_place };
    // a best set by a run that was dropped does not stand: the other side's does
    for f in cups.iter().chain(&arenas).filter(|f| f.ended) {
        let (own, other) = if f.remote { (r, l) } else { (l, r) };
        let tier = f.drop.tier.min(3) as usize;
        if !f.drop.arena && own.cup_best[tier] == f.drop.best && other.cup_best[tier] < f.drop.best {
            t.cup_best[tier] = other.cup_best[tier];
        }
        if f.drop.arena && own.arena_best_place == f.drop.best && better(f.drop.best, other.arena_best_place) {
            t.arena_best_place = other.arena_best_place;
        }
    }
    t.ended = ended(&l.ended, &r.ended, &cups, &arenas);
    t.online_arena_best = l.online_arena_best.max(r.online_arena_best);
    t.team = pick(b.map(|b| &b.team), &l.team, &r.team, m.remote_chose);
    t.hand = pick(b.map(|b| &b.hand), &l.hand, &r.hand, m.remote_chose);
    t
}

/// The same Cup or Arena played on both sides apart from each other: the run kept, and the
/// one dropped, whose payments are taken back.
struct Fork {
    keep: Run,
    drop: Run,
    /// The dropped run is the remote side's.
    remote: bool,
    /// The dropped run ended since the base (it paid its end, and may have set a best).
    ended: bool,
}

/// Every run of one kind (Cups or Arenas) a side knows: the ones that ended, and the one
/// under way.
fn runs(t: &Tournaments, arena: bool) -> Vec<Run> {
    let slot = if arena { t.arena.as_ref().map(Arena::run) } else { t.cup.as_ref().map(Cup::run) };
    let mut v: Vec<Run> = t.ended.iter().filter(|r| r.arena == arena).copied().collect();
    if let Some(s) = slot {
        v.retain(|r| r.started != s.started);
        v.push(s);
    }
    v
}

/// Of two runs of the same Cup or Arena, the one kept is the worse: the one that can end
/// with fewer wins (its wins, and the matches it has left), then the one further along,
/// then the one with the smaller points difference. A match lost on one device is never
/// played again on the other: whatever one does on the second, it ends no better than the
/// first could.
fn worse(r: &Run) -> (u32, std::cmp::Reverse<u32>, i64) {
    (r.reach(), std::cmp::Reverse(r.played), r.diff)
}

/// The Cups (or Arenas) both sides played apart from each other since the base. What the
/// dropped run paid since the base is taken back.
fn forks(m: &mut M, arena: bool) -> Vec<Fork> {
    let (lr, rr) = (runs(&m.l.tour, arena), runs(&m.r.tour, arena));
    let br = m.b.map(|b| runs(&b.tour, arena));
    let mut out = vec![];
    for x in &lr {
        let Some(y) = rr.iter().find(|y| y.started == x.started) else { continue };
        // (without a base, nothing tells what each side was paid: nothing is taken back)
        let base = br.as_ref().map(|br| br.iter().find(|b| b.started == x.started).copied().unwrap_or_default());
        // (the same on both sides: unchanged, or copies; else both played the same since the
        // base, and it was paid on each)
        if x == y && base.is_none_or(|b| b == *x) {
            continue;
        }
        let (keep, drop, remote) = if worse(y) < worse(x) { (y, x, false) } else { (x, y, true) };
        let ended = drop.over && base.is_some_and(|b| !b.over);
        if let Some(base) = base {
            let tw = &mut m.twice;
            tw.coins += (drop.coins - base.coins).max(0);
            let tier = drop.tier.min(3) as usize;
            if drop.champion && !base.champion {
                tw.xp += u64::from(crate::tour::CUP_XP[tier]);
                tw.cups_won[tier] += 1;
            }
            if drop.arena && ended {
                tw.arenas += 1;
                if let Some(medal) = drop.medal {
                    tw.medals[medal.min(2) as usize] += 1;
                }
            }
        }
        out.push(Fork { keep: *keep, drop: *drop, remote, ended });
    }
    out
}

/// The Cup (or Arena) under way: a side's run that a fork dropped leaves; of two different
/// ones, the newer (the older one's rounds were paid as they came).
fn slot<T: Clone + Serialize>(b: Option<&Option<T>>, l: &Option<T>, r: &Option<T>, forks: &[Fork], run: fn(&T) -> Run) -> Option<T> {
    match b {
        Some(b) if same(b, l) => return r.clone(),
        Some(b) if same(b, r) => return l.clone(),
        None if same(l, r) => return l.clone(),
        _ => {}
    }
    let dropped = |x: &T, remote: bool| {
        let x = run(x);
        forks.iter().any(|f| f.remote == remote && f.drop == x)
    };
    let l = l.as_ref().filter(|x| !dropped(x, false)).map(|x| (run(x).started, x));
    let r = r.as_ref().filter(|x| !dropped(x, true)).map(|x| (run(x).started, x));
    match (l, r) {
        (Some(x), Some(y)) => Some(if y.0 > x.0 { y.1 } else { x.1 }.clone()),
        (x, y) => x.or(y).map(|x| x.1.clone()),
    }
}

/// The Cups and Arenas that ended, from both sides: of one played on both, the run kept
/// (if it ended).
fn ended(l: &[Run], r: &[Run], cups: &[Fork], arenas: &[Fork]) -> Vec<Run> {
    let mut v: Vec<Run> = vec![];
    for x in l.iter().chain(r) {
        if v.iter().any(|y| y.arena == x.arena && y.started == x.started) {
            continue;
        }
        let fork = cups.iter().chain(arenas).find(|f| f.keep.arena == x.arena && f.keep.started == x.started);
        match fork {
            Some(f) if f.keep.over => v.push(f.keep),
            Some(_) => {}
            None => v.push(*x),
        }
    }
    crate::tour::keep_ended(&mut v);
    v
}

#[cfg(test)]
mod tests;
