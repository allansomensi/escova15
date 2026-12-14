//! Three-way merge of two progresses that grew apart from the same revision of the cloud
//! save: what this device did since that revision and what another device uploaded since,
//! put together field by field so that nothing earned on either side is lost.
//!
//! The merge works on the JSON of the uploaded progress (see [`super::pack`]), not on
//! [`Save`](crate::save::Save): a field or a value this version does not know (a deck added by
//! a newer version, say) is carried through untouched instead of being dropped.
//!
//! When only one side changed a field, that side's value is taken. When both did, the field's
//! [`Rule`] says how they combine: counters add up what each side gained, collections keep what
//! either side got, bests keep the better one, and choices (the avatar, the deck in play) are
//! this device's, where the player is now.

use serde_json::{Map, Value};

use crate::data::{MAX_LEVEL, level_reward, xp_need};

/// How a field changed on both sides combines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// An object: field by field (anything else: as [`Rule::Ours`]).
    Fields,
    /// This device's value.
    Ours,
    /// A counter: the cloud's value plus what this device added to the common one.
    Add,
    Max,
    /// The smaller one that is set (0 means not yet).
    MinSet,
    Or,
    /// A collection that only grows (pieces owned, rewards claimed): everything on either side.
    Grow,
    /// A collection that may also shrink (pieces not yet looked at): what either side added,
    /// without what either side took out.
    Set,
    /// An object of numbers: the larger number for each key (achievement tiers).
    MaxEach,
    /// Arrays of numbers or flags, element by element.
    EachMax,
    EachOr,
    EachAdd,
    /// The last matches of both, newest first.
    History,
    /// The day's challenges.
    Daily,
    /// A personal best (`None` or a record with a `value`): the better one.
    Best { lower: bool },
    /// An object of personal bests where lower is better (fastest wins).
    FastestEach,
}

/// The rule of the field at `path` (keys from the top of the progress).
fn rule(path: &[&str]) -> Rule {
    use Rule::*;
    match path {
        ["version"] => Max,
        ["onboarded" | "tutorial_done"] | ["online", "registered"] => Or,
        ["coins"] => Add,
        ["owned" | "hints" | "countries_met"] | ["journey", "milestones" | "album_seen" | "secrets"] | ["online", "leagues_rewarded"] => Grow,
        ["fresh"] | ["profile", "spanish_decks"] => Set,
        ["ach"] | [super::UPLOADS] => MaxEach,
        ["daily"] => Daily,
        ["history"] => History,
        ["profile", "created"] => MinSet,
        // (the current runs are this device's: a run on another device is another run)
        ["stats", "streak" | "master_streak"] => Ours,
        ["stats", k] if k.starts_with("best_") => Max,
        ["stats", _] => Add,
        ["journey", "stars"] => EachMax,
        ["journey", "cleared"] => EachOr,
        ["journey", "seen_venue" | "seen_stage"] => Max,
        // (as the server last reported them)
        ["online", "best_trophies" | "wins" | "losses"] => Max,
        ["records", "fastest"] => FastestEach,
        ["records", _] => Best { lower: false },
        ["tour", "cups_played" | "cups_won" | "arena_medals"] => EachAdd,
        ["tour", "cup_best" | "online_podiums"] => EachMax,
        ["tour", "arenas"] => Add,
        ["tour", "arena_best_place"] => MinSet,
        ["tour", "online_arena_best"] => Max,
        // a Cup or an Arena under way, and the choices for a match: whole, never mixed
        ["tour", "cup" | "arena"] | ["practice"] => Ours,
        // level and XP go together (see `levels`)
        ["level" | "xp"] => Ours,
        _ => Fields,
    }
}

/// `ours` and `theirs` put together, both grown from `base`.
pub fn merge3(base: &Value, ours: &Value, theirs: &Value) -> Value {
    let mut path = vec![];
    let mut m = at(&mut path, Some(base), Some(ours), Some(theirs)).unwrap_or_else(|| ours.clone());
    levels(base, ours, theirs, &mut m);
    m
}

fn at(path: &mut Vec<String>, base: Option<&Value>, ours: Option<&Value>, theirs: Option<&Value>) -> Option<Value> {
    let (o, t) = match (ours, theirs) {
        // (a field neither side has any more: kept as it was, rather than lost)
        (None, None) => return base.cloned(),
        // a field one side does not know: the other's
        (Some(v), None) | (None, Some(v)) => return Some(v.clone()),
        (Some(o), Some(t)) => (o, t),
    };
    let r = {
        let p: Vec<&str> = path.iter().map(String::as_str).collect();
        rule(&p)
    };
    // equal on both sides is that value, except for what adds up (one match played on each
    // side, from the same count, is two matches) and objects (which may hold such counters)
    if o == t && !matches!(r, Rule::Add | Rule::EachAdd | Rule::Fields) {
        return Some(o.clone());
    }
    let v = match r {
        Rule::Fields => match (o, t) {
            (Value::Object(om), Value::Object(tm)) => {
                let bm = base.and_then(Value::as_object);
                let mut out = Map::new();
                for k in om.keys().chain(tm.keys().filter(|k| !om.contains_key(*k))) {
                    path.push(k.clone());
                    if let Some(v) = at(path, bm.and_then(|m| m.get(k)), om.get(k), tm.get(k)) {
                        out.insert(k.clone(), v);
                    }
                    path.pop();
                }
                Value::Object(out)
            }
            _ => pick(base, o, t),
        },
        Rule::Ours => pick(base, o, t),
        Rule::Add => add(base, o, t).unwrap_or_else(|| pick(base, o, t)),
        Rule::Max => num2(o, t, i64::max).unwrap_or_else(|| pick(base, o, t)),
        Rule::MinSet => num2(o, t, min_set).unwrap_or_else(|| pick(base, o, t)),
        Rule::Or => match (o.as_bool(), t.as_bool()) {
            (Some(a), Some(b)) => Value::Bool(a || b),
            _ => pick(base, o, t),
        },
        Rule::Grow => match (o, t) {
            (Value::Array(oa), Value::Array(ta)) => Value::Array(union(oa, ta)),
            _ => pick(base, o, t),
        },
        Rule::Set => match (o, t) {
            (Value::Array(oa), Value::Array(ta)) => {
                let none = vec![];
                let ba = base.and_then(Value::as_array).unwrap_or(&none);
                // what this device took out stays out; what it added comes in
                let mut out: Vec<Value> = ta.iter().filter(|x| !(ba.contains(x) && !oa.contains(x))).cloned().collect();
                for x in oa {
                    if !ba.contains(x) && !out.contains(x) {
                        out.push(x.clone());
                    }
                }
                Value::Array(out)
            }
            _ => pick(base, o, t),
        },
        Rule::MaxEach => match (o, t) {
            (Value::Object(om), Value::Object(tm)) => {
                let mut out = om.clone();
                for (k, tv) in tm {
                    let v = match out.get(k) {
                        Some(ov) => num2(ov, tv, i64::max).unwrap_or_else(|| ov.clone()),
                        None => tv.clone(),
                    };
                    out.insert(k.clone(), v);
                }
                Value::Object(out)
            }
            _ => pick(base, o, t),
        },
        Rule::EachMax | Rule::EachOr | Rule::EachAdd => match (o, t) {
            (Value::Array(oa), Value::Array(ta)) => {
                let ba = base.and_then(Value::as_array);
                let n = oa.len().max(ta.len());
                let out = (0..n)
                    .map(|i| match (oa.get(i), ta.get(i)) {
                        (Some(x), None) | (None, Some(x)) => x.clone(),
                        (Some(x), Some(y)) if x == y && r != Rule::EachAdd => x.clone(),
                        (Some(x), Some(y)) => {
                            let b = ba.and_then(|b| b.get(i));
                            match r {
                                Rule::EachOr => Some(Value::Bool(x.as_bool().unwrap_or(false) || y.as_bool().unwrap_or(false))),
                                Rule::EachAdd => add(b, x, y),
                                _ => num2(x, y, i64::max),
                            }
                            .unwrap_or_else(|| pick(b, x, y))
                        }
                        (None, None) => Value::Null,
                    })
                    .collect();
                Value::Array(out)
            }
            _ => pick(base, o, t),
        },
        Rule::History => match (o, t) {
            (Value::Array(oa), Value::Array(ta)) => {
                let mut all = union(oa, ta);
                let when = |v: &Value| v.get("when").and_then(Value::as_u64).unwrap_or(0);
                // newest first (a stable sort: this device's first among equals)
                all.sort_by_key(|v| std::cmp::Reverse(when(v)));
                all.truncate(HISTORY);
                Value::Array(all)
            }
            _ => pick(base, o, t),
        },
        Rule::Daily => daily(o, t),
        Rule::Best { lower } => best(o, t, lower),
        Rule::FastestEach => match (o, t) {
            (Value::Object(om), Value::Object(tm)) => {
                let mut out = om.clone();
                for (k, tv) in tm {
                    let v = match out.get(k) {
                        Some(ov) => best(ov, tv, true),
                        None => tv.clone(),
                    };
                    out.insert(k.clone(), v);
                }
                Value::Object(out)
            }
            _ => pick(base, o, t),
        },
    };
    Some(v)
}

/// Matches kept in the history (as [`Save::fix`](crate::save::Save::fix) keeps).
const HISTORY: usize = 30;

/// The side that changed: this device's, unless only the other side did.
fn pick(base: Option<&Value>, o: &Value, t: &Value) -> Value {
    if base == Some(o) { t.clone() } else { o.clone() }
}

/// A counter both sides moved: the other side's value plus this device's change (never below
/// zero for a counter that cannot be). Without the common value, the larger one.
fn add(base: Option<&Value>, o: &Value, t: &Value) -> Option<Value> {
    let (x, y) = (o.as_i64()?, t.as_i64()?);
    let v = match base.and_then(Value::as_i64) {
        Some(b) => y.saturating_add(x.saturating_sub(b)),
        None => x.max(y),
    };
    Some(Value::from(if x >= 0 && y >= 0 { v.max(0) } else { v }))
}

fn num2(o: &Value, t: &Value, f: fn(i64, i64) -> i64) -> Option<Value> {
    Some(Value::from(f(o.as_i64()?, t.as_i64()?)))
}

fn min_set(a: i64, b: i64) -> i64 {
    match (a, b) {
        (0, x) | (x, 0) => x,
        _ => a.min(b),
    }
}

/// Everything in `a` and in `b`, `a`'s first.
fn union(a: &[Value], b: &[Value]) -> Vec<Value> {
    let mut out = a.to_vec();
    for x in b {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

/// The better of two personal bests (`null` is none).
fn best(o: &Value, t: &Value, lower: bool) -> Value {
    let value = |v: &Value| v.get("value").and_then(Value::as_u64);
    match (value(o), value(t)) {
        (Some(a), Some(b)) => {
            let theirs = if lower { b < a } else { b > a };
            if theirs { t.clone() } else { o.clone() }
        }
        (None, Some(_)) => t.clone(),
        _ => o.clone(),
    }
}

/// The day's challenges: those of the later day; on the same day, each challenge with the
/// progress and the claim of either side (when both still have the same one).
fn daily(o: &Value, t: &Value) -> Value {
    let day = |v: &Value| v.get("day").and_then(Value::as_u64).unwrap_or(0);
    if day(o) != day(t) {
        return if day(t) > day(o) { t.clone() } else { o.clone() };
    }
    let mut out = o.clone();
    if let (Some(oq), Some(tq)) = (out.get_mut("quests").and_then(Value::as_array_mut), t.get("quests").and_then(Value::as_array)) {
        for (q, tq) in oq.iter_mut().zip(tq) {
            if q.get("kind") != tq.get("kind") || q.get("target") != tq.get("target") {
                continue;
            }
            let Some(q) = q.as_object_mut() else { continue };
            if let (Some(a), Some(b)) = (q.get("progress").and_then(Value::as_u64), tq.get("progress").and_then(Value::as_u64)) {
                q.insert("progress".into(), Value::from(a.max(b)));
            }
            if tq.get("claimed").and_then(Value::as_bool) == Some(true) {
                q.insert("claimed".into(), Value::Bool(true));
            }
        }
    }
    if let (Some(a), Some(b)) = (o.get("rerolls").and_then(Value::as_u64), t.get("rerolls").and_then(Value::as_u64))
        && let Some(m) = out.as_object_mut()
    {
        m.insert("rerolls".into(), Value::from(a.max(b)));
    }
    out
}

/// XP earned from the first level up to `level` and `xp` into it.
fn total_xp(level: u32, xp: u32) -> u64 {
    (1..level.min(MAX_LEVEL)).map(|l| u64::from(xp_need(l))).sum::<u64>() + u64::from(xp)
}

/// The level and the XP into it of a total.
fn from_total(mut total: u64) -> (u32, u32) {
    let mut level = 1;
    while level < MAX_LEVEL && total >= u64::from(xp_need(level)) {
        total -= u64::from(xp_need(level));
        level += 1;
    }
    if level >= MAX_LEVEL { (MAX_LEVEL, 0) } else { (level, total as u32) }
}

/// Coins the levels after `from` up to `to` pay.
fn rewards(from: u32, to: u32) -> i64 {
    (from + 1..=to).map(level_reward).sum()
}

/// Level and XP: the XP each side earned, added up. The coins each side got for reaching a
/// level are put right too: a level both reached pays once, and a level only the two
/// together reach pays as well.
fn levels(base: &Value, ours: &Value, theirs: &Value, m: &mut Value) {
    let lv = |v: &Value| Some((u32::try_from(v.get("level")?.as_u64()?).ok()?.clamp(1, MAX_LEVEL), u32::try_from(v.get("xp")?.as_u64()?).ok()?));
    let (Some(b), Some(o), Some(t)) = (lv(base), lv(ours), lv(theirs)) else { return };
    // one side alone moved: its level and XP stand as they are
    if o == b || t == b {
        return;
    }
    let (tb, to, tt) = (total_xp(b.0, b.1), total_xp(o.0, o.1), total_xp(t.0, t.1));
    let total = (tt + to.saturating_sub(tb)).max(to).max(tt);
    let (level, xp) = from_total(total);
    let Some(mm) = m.as_object_mut() else { return };
    mm.insert("level".into(), Value::from(level));
    mm.insert("xp".into(), Value::from(xp));
    let (lo, hi) = (o.0.min(t.0), o.0.max(t.0));
    let fix = rewards(hi, level) - rewards(b.0, lo.max(b.0));
    if fix != 0 {
        if let Some(c) = mm.get("coins").and_then(Value::as_i64) {
            mm.insert("coins".into(), Value::from((c + fix).max(0)));
        }
        if let Some(e) = mm.get_mut("stats").and_then(Value::as_object_mut)
            && let Some(c) = e.get("coins_earned").and_then(Value::as_i64)
        {
            e.insert("coins_earned".into(), Value::from((c + fix).max(0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_side_changed_takes_that_side() {
        let base = json!({ "coins": 100, "profile": { "avatar": 1, "deck": 0 } });
        let ours = json!({ "coins": 100, "profile": { "avatar": 4, "deck": 0 } });
        let theirs = json!({ "coins": 60, "profile": { "avatar": 1, "deck": 7 } });
        assert_eq!(merge3(&base, &ours, &theirs), json!({ "coins": 60, "profile": { "avatar": 4, "deck": 7 } }));
    }

    #[test]
    fn counters_add_what_each_side_gained() {
        let base = json!({ "coins": 5000, "stats": { "matches": 10, "best_streak": 3, "streak": 1 } });
        // a deck bought for 4000 on one side, a match won for 30 on the other
        let ours = json!({ "coins": 5030, "stats": { "matches": 11, "best_streak": 4, "streak": 2 } });
        let theirs = json!({ "coins": 1000, "stats": { "matches": 12, "best_streak": 5, "streak": 0 } });
        let m = merge3(&base, &ours, &theirs);
        assert_eq!(m["coins"], 1030);
        assert_eq!(m["stats"], json!({ "matches": 13, "best_streak": 5, "streak": 2 }));
    }

    #[test]
    fn collections_never_lose_a_piece() {
        let deck = |id: u32| json!({ "kind": "Deck", "id": id });
        let base = json!({ "owned": [deck(0)], "fresh": [deck(3)] });
        // this device has looked at deck 3 and won deck 4; the other one bought deck 7
        let ours = json!({ "owned": [deck(0), deck(4)], "fresh": [deck(4)] });
        let theirs = json!({ "owned": [deck(0), deck(7)], "fresh": [deck(3), deck(7)] });
        let m = merge3(&base, &ours, &theirs);
        assert_eq!(m["owned"], json!([deck(0), deck(4), deck(7)]));
        assert_eq!(m["fresh"], json!([deck(7), deck(4)]));
        // an older version that dropped the deck it did not know does not take it away
        let lost = json!({ "owned": [deck(0)] });
        let m = merge3(&json!({ "owned": [deck(0), deck(7)] }), &json!({ "owned": [deck(0), deck(7)] }), &lost);
        assert_eq!(m["owned"], json!([deck(0), deck(7)]));
    }

    #[test]
    fn fields_one_side_does_not_know_are_kept() {
        let base = json!({ "coins": 1, "future": { "x": 1 } });
        let ours = json!({ "coins": 2 });
        let theirs = json!({ "coins": 1, "future": { "x": 2 }, "newer": true });
        assert_eq!(merge3(&base, &ours, &theirs), json!({ "coins": 2, "future": { "x": 2 }, "newer": true }));
    }

    #[test]
    fn journey_and_bests_keep_the_better_side() {
        let base = json!({ "journey": { "stars": [1, 0, 0], "cleared": [true, false, false] }, "records": { "high_score": null, "fastest": {} } });
        let ours = json!({ "journey": { "stars": [3, 0, 0], "cleared": [true, false, false] }, "records": { "high_score": { "value": 19 }, "fastest": { "15": { "value": 300 } } } });
        let theirs = json!({ "journey": { "stars": [2, 2, 0], "cleared": [true, true, false] }, "records": { "high_score": { "value": 21 }, "fastest": { "15": { "value": 250 } } } });
        let m = merge3(&base, &ours, &theirs);
        assert_eq!(m["journey"], json!({ "stars": [3, 2, 0], "cleared": [true, true, false] }));
        assert_eq!(m["records"], json!({ "high_score": { "value": 21 }, "fastest": { "15": { "value": 250 } } }));
    }

    #[test]
    fn histories_interleave_newest_first() {
        let r = |when: u64| json!({ "when": when, "mode": "ranked" });
        let base = json!({ "history": [r(10)] });
        let ours = json!({ "history": [r(30), r(10)] });
        let theirs = json!({ "history": [r(40), r(20), r(10)] });
        assert_eq!(merge3(&base, &ours, &theirs)["history"], json!([r(40), r(30), r(20), r(10)]));
    }

    #[test]
    fn daily_challenges_follow_the_later_day() {
        let q = |p: u32, c: bool| json!({ "kind": "Wins", "target": 3, "progress": p, "claimed": c });
        let base = json!({ "daily": { "day": 5, "quests": [q(0, false)], "rerolls": 0 } });
        let ours = json!({ "daily": { "day": 5, "quests": [q(2, false)], "rerolls": 1 } });
        let theirs = json!({ "daily": { "day": 5, "quests": [q(3, true)], "rerolls": 0 } });
        assert_eq!(merge3(&base, &ours, &theirs)["daily"], json!({ "day": 5, "quests": [q(3, true)], "rerolls": 1 }));
        let next = json!({ "daily": { "day": 6, "quests": [], "rerolls": 0 } });
        assert_eq!(merge3(&base, &ours, &next)["daily"], next["daily"]);
    }

    #[test]
    fn levels_add_their_xp_and_pay_each_level_once() {
        let at = |level: u32, xp: u32, coins: i64| json!({ "level": level, "xp": xp, "coins": coins });
        // both sides went from level 2 to 3; together they reach 4
        let need3 = xp_need(3);
        let base = at(2, 0, 100);
        let ours = at(3, need3 / 2 + 5, 100 + level_reward(3));
        let theirs = at(3, need3 / 2 + 5, 100 + level_reward(3));
        let m = merge3(&base, &ours, &theirs);
        let total = 2 * (u64::from(xp_need(2)) + u64::from(need3 / 2 + 5));
        let (level, xp) = from_total(total_xp(2, 0) + total);
        assert_eq!((m["level"].as_u64(), m["xp"].as_u64()), (Some(u64::from(level)), Some(u64::from(xp))));
        assert_eq!(level, 4);
        assert_eq!(m["coins"], 100 + level_reward(3) + level_reward(4));
        assert_eq!(from_total(total_xp(7, 33)), (7, 33));
        assert_eq!(from_total(u64::MAX / 2), (MAX_LEVEL, 0));
    }
}
