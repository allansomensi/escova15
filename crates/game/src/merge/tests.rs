//! The merge's promises, checked on progress made the way the game makes it: nothing either
//! side did is lost, nothing is paid twice, and every field of the save is looked at.

use std::collections::BTreeSet;

use escova_core::ai::Level;
use serde_json::Value;

use super::*;
use crate::data::{ACHIEVEMENTS, Hidden, Item, Kind, SECRET_COUNT};
use crate::progress::{Mode, Outcome, Task, Visitor};
use crate::tour::Entrant;

/// Noon of a day of the tests (UTC).
const T: u64 = 20_000 * 86_400 + 43_200;

fn win(escovas: u32) -> Outcome {
    Outcome {
        won: true,
        scores: [16, 5],
        escovas,
        settebello: 1,
        sevens: 3,
        coins: 7,
        cards: 22,
        primiera: 1,
        best_round_escovas: escovas.min(2),
        seconds: 420,
        target: 15,
        opponent: "Nico".into(),
        ..Default::default()
    }
}

fn loss() -> Outcome {
    Outcome { won: false, scores: [9, 16], escovas: 1, opp_escovas: 2, seconds: 380, target: 15, opponent: "Lia".into(), ..Default::default() }
}

/// A player some way into the game, on the day `T`.
fn player() -> Save {
    let mut s = Save::default();
    s.profile.created = T - 40 * 86_400;
    s.profile.name = "Duda".into();
    s.onboarded = true;
    s.tutorial_done = true;
    s.record_match(Mode::Tutorial, &win(0), T - 5 * 3600);
    for i in 0..4 {
        s.record_match(Mode::Journey(i), &win(3), T - 4 * 3600 + i as u64 * 60);
    }
    s.met_rival("Nico", true);
    s.check_unlocks();
    // (saved up for the shop)
    s.coins += 3000;
    s.fix();
    s
}

/// The same player at the highest level (no level pays coins any more: sums are exact).
fn veteran() -> Save {
    let mut s = player();
    s.level = crate::data::MAX_LEVEL;
    s.xp = 0;
    s
}

fn merged(b: Option<&Save>, l: &Save, r: &Save) -> Save {
    merge(b, Side { save: l, chose: 1 }, Side { save: r, chose: 2 })
}

fn prog(s: &Save) -> Value {
    progress(s).unwrap()
}

/// The value at `path` ("stats.wins") of a save.
fn at(s: &Save, path: &str) -> Value {
    let v = serde_json::to_value(s).unwrap();
    path.split('.').fold(v, |v, k| v.get(k).cloned().unwrap_or(Value::Null))
}

/// One of the cheapest shop items this save does not own (`skip` of them passed over).
fn shop_item(s: &Save, skip: usize) -> Item {
    let mut items: Vec<(i64, Item)> = Item::all().into_iter().filter(|&it| !s.owns(it)).filter_map(|it| Some((s.price_of(it, T)?, it))).collect();
    items.sort();
    items.get(skip).map(|&(_, it)| it).expect("an item to buy")
}

// ───────────────────────── every field ─────────────────────────

/// Fields that belong to the device: never taken from the other side.
const DEVICE: [&str; 4] = ["settings", "updates", "cloud", "online.token"];

/// A change the player could make to a field on one side, and whether it also survives a
/// merge without a base (where only growth tells the sides apart).
struct Change {
    path: &'static str,
    apply: fn(&mut Save),
    without_base: bool,
}

fn changes() -> Vec<Change> {
    fn c(path: &'static str, apply: fn(&mut Save)) -> Change {
        Change { path, apply, without_base: true }
    }
    fn based(path: &'static str, apply: fn(&mut Save)) -> Change {
        Change { path, apply, without_base: false }
    }
    // (a later match, for the fields that follow the side that played last)
    fn played(s: &mut Save) {
        s.history.push_front(MatchRecord { when: T + 900, mode: "practice".into(), opponent: "Rui".into(), won: true, scores: [16, 3], trophies: 0 });
    }
    vec![
        c("version", |s| s.version += 1),
        c("profile.name", |s| s.profile.name = "Bia".into()),
        c("profile.country", |s| s.profile.country = "AR".into()),
        c("profile.avatar", |s| {
            s.owned.insert(Item::new(Kind::Avatar, 5));
            s.profile.avatar = 5;
        }),
        c("profile.frame", |s| {
            s.owned.insert(Item::new(Kind::Frame, 2));
            s.profile.frame = 2;
        }),
        c("profile.back", |s| {
            s.owned.insert(Item::new(Kind::Back, 4));
            s.profile.back = 4;
        }),
        c("profile.deck", |s| {
            s.owned.insert(Item::new(Kind::Deck, 1));
            s.profile.deck = 1;
        }),
        c("profile.spanish_decks", |s| {
            let d = (0..Kind::Deck.count()).find(|&d| crate::data::numbers_courts(d)).unwrap();
            s.profile.spanish_decks.insert(d);
        }),
        c("profile.table", |s| {
            s.owned.insert(Item::new(Kind::Table, 3));
            s.profile.table = Some(3);
        }),
        c("profile.fx", |s| {
            s.owned.insert(Item::new(Kind::Fx, 2));
            s.profile.fx = 2;
        }),
        c("profile.created", |s| s.profile.created -= 86_400),
        c("onboarded", |s| s.onboarded = true),
        c("tutorial_done", |s| s.tutorial_done = true),
        c("tutorial_paid", |s| s.tutorial_paid = true),
        c("hints", |s| {
            s.hints.insert("hint_new".into());
        }),
        c("coins", |s| s.coins += 37),
        c("xp", |s| s.xp += 3),
        c("level", |s| s.level += 1),
        c("owned", |s| {
            s.owned.insert(Item::new(Kind::Back, 6));
        }),
        c("fresh", |s| {
            s.owned.insert(Item::new(Kind::Back, 7));
            s.fresh.insert(Item::new(Kind::Back, 7));
        }),
        c("daily.day", |s| s.refresh_daily(T + 86_400)),
        c("daily.quests", |s| s.daily.quests[1].progress += 1),
        c("daily.rerolls", |s| s.daily.rerolls += 1),
        c("daily.first_win", |s| s.daily.first_win = true),
        based("daily.deal", |s| s.daily.deal = Some(Item::new(Kind::Back, 9))),
        based("daily.visitor", |s| s.daily.visitor = Some(Visitor { stage: 1, task: Task::Clean })),
        c("daily.visitor_done", |s| s.daily.visitor_done = true),
        c("event.week", |s| s.refresh_event(T + 7 * 86_400)),
        c("event.goals", |s| s.event.goals[1].progress += 1),
        c("event.sealed", |s| s.event.sealed = true),
        c("event.seals", |s| {
            s.event.seals.insert("carnival".into());
        }),
        c("event.dealt", |s| s.event.note_dealt(2800)),
        c("ach", |s| {
            s.ach.insert(30, 1);
        }),
        c("stats.matches", |s| s.stats.matches += 1),
        c("stats.wins", |s| s.stats.wins += 1),
        c("stats.losses", |s| s.stats.losses += 1),
        c("stats.escovas", |s| s.stats.escovas += 2),
        c("stats.settebello", |s| s.stats.settebello += 1),
        c("stats.bello_escovas", |s| s.stats.bello_escovas += 1),
        c("stats.sevens", |s| s.stats.sevens += 2),
        c("stats.coins", |s| s.stats.coins += 5),
        c("stats.cards", |s| s.stats.cards += 21),
        c("stats.streak", |s| {
            s.stats.streak += 1;
            s.stats.best_streak = s.stats.best_streak.max(s.stats.streak);
            played(s);
        }),
        c("stats.best_streak", |s| s.stats.best_streak += 2),
        c("stats.master_wins", |s| s.stats.master_wins += 1),
        c("stats.hard_wins", |s| s.stats.hard_wins += 1),
        c("stats.online_wins", |s| s.stats.online_wins += 1),
        c("stats.online_matches", |s| s.stats.online_matches += 1),
        c("stats.duo_wins", |s| s.stats.duo_wins += 1),
        c("stats.perfect_wins", |s| s.stats.perfect_wins += 1),
        c("stats.best_round_escovas", |s| s.stats.best_round_escovas += 1),
        c("stats.primiera", |s| s.stats.primiera += 1),
        c("stats.friendly_matches", |s| s.stats.friendly_matches += 1),
        c("stats.lan_matches", |s| s.stats.lan_matches += 1),
        c("stats.seconds_played", |s| s.stats.seconds_played += 400),
        c("stats.coins_earned", |s| s.stats.coins_earned += 12),
        c("stats.items_bought", |s| s.stats.items_bought += 1),
        c("stats.visits", |s| s.stats.visits += 1),
        c("stats.quests_done", |s| s.stats.quests_done += 1),
        c("stats.best_match_escovas", |s| s.stats.best_match_escovas += 1),
        c("stats.master_perfect", |s| s.stats.master_perfect += 1),
        c("stats.master_streak", |s| {
            s.stats.master_streak += 1;
            s.stats.best_master_streak = s.stats.best_master_streak.max(s.stats.master_streak);
            played(s);
        }),
        c("stats.best_master_streak", |s| s.stats.best_master_streak += 1),
        c("journey.stars", |s| s.journey.stars[5] = 2),
        c("journey.cleared", |s| s.journey.cleared[5] = true),
        c("journey.milestones", |s| {
            s.journey.milestones.insert(0);
        }),
        c("journey.seen_venue", |s| s.journey.seen_venue += 1),
        c("journey.seen_stage", |s| s.journey.seen_stage += 1),
        c("journey.album_seen", |s| {
            s.journey.album_seen.insert(2);
        }),
        c("journey.secrets", |s| {
            s.journey.secrets.insert(1);
        }),
        c("journey.hidden_met", |s| {
            s.journey.hidden_met.insert(0);
        }),
        c("journey.hidden_beaten", |s| {
            s.journey.hidden_beaten.insert(0);
        }),
        c("online.name", |s| s.online.name = "Bia".into()),
        c("online.trophies", |s| {
            s.online.trophies += 20;
            s.online.wins += 1;
        }),
        c("online.best_trophies", |s| s.online.best_trophies += 50),
        c("online.wins", |s| s.online.wins += 1),
        c("online.losses", |s| s.online.losses += 1),
        c("online.leagues_rewarded", |s| {
            s.online.leagues_rewarded.insert(1);
        }),
        c("online.registered", |s| s.online.registered = true),
        c("history", played),
        c("practice.level", |s| s.practice.level += 1),
        c("practice.target", |s| s.practice.target = 21),
        c("practice.players", |s| s.practice.players = 4),
        c("practice.sevens", |s| s.practice.sevens = !s.practice.sevens),
        c("practice.hand", |s| s.practice.hand = 4),
        c("practice.stake", |s| s.practice.stake = 50),
        c("countries_met", |s| {
            s.countries_met.insert("PT".into());
        }),
        c("records.escovas_match", |s| s.records.escovas_match = Some(Record { value: 9, when: T, mode: "practice".into(), opponent: "Rui".into(), target: 15 })),
        c("records.escovas_round", |s| s.records.escovas_round = Some(Record { value: 5, when: T, ..Default::default() })),
        c("records.high_score", |s| s.records.high_score = Some(Record { value: 30, when: T, ..Default::default() })),
        c("records.margin", |s| s.records.margin = Some(Record { value: 25, when: T, ..Default::default() })),
        c("records.streak", |s| s.records.streak = Some(Record { value: 12, when: T, ..Default::default() })),
        c("records.fastest", |s| {
            s.records.fastest.insert(21, Record { value: 200, when: T, ..Default::default() });
        }),
        c("tour.cup", |s| s.tour.start_cup(Cup::new(0, 0, Entrant::default(), 7, T))),
        c("tour.arena", |s| s.tour.arena = Some(Arena::new(0, 0, Entrant::default(), 7, T))),
        c("tour.cups_played", |s| s.tour.cups_played[1] += 1),
        c("tour.cups_won", |s| s.tour.cups_won[0] += 1),
        c("tour.cup_best", |s| s.tour.cup_best[0] = 3),
        c("tour.arena_medals", |s| s.tour.arena_medals[2] += 1),
        c("tour.arenas", |s| s.tour.arenas += 1),
        c("tour.arena_best_place", |s| s.tour.arena_best_place = 2),
        c("tour.online_podiums", |s| s.tour.online_podiums[0] += 1),
        c("tour.online_arena_best", |s| s.tour.online_arena_best += 5),
        c("tour.team", |s| s.tour.team = !s.tour.team),
        c("tour.hand", |s| s.tour.hand = 4),
        c("daily.dealt", |s| s.daily.note_dealt(19_990)),
        c("tour.ended", |s| s.tour.ended.push(Run { started: T, over: true, played: 2, wins: 1, best: 2, ..Default::default() })),
        c("rivals", |s| {
            s.met_rival("Rui", false);
            played(s);
        }),
    ]
}

/// The fields of a save, as paths: the top-level ones, and those of the parts that are
/// structs (the device's own parts are not looked into).
fn fields() -> BTreeSet<String> {
    let v = serde_json::to_value(Save::default()).unwrap();
    let mut out = BTreeSet::new();
    for (k, x) in v.as_object().unwrap() {
        match x.as_object() {
            Some(o) if !o.is_empty() && !["settings", "updates", "cloud"].contains(&k.as_str()) => out.extend(o.keys().map(|f| format!("{k}.{f}"))),
            _ => {
                out.insert(k.clone());
            }
        }
    }
    out
}

/// A field added to the save must be added to [`changes`] (and so to the merge): this fails
/// until it is.
#[test]
fn every_field_of_the_save_is_merged() {
    let listed: BTreeSet<String> = changes().iter().map(|c| c.path.to_string()).chain(DEVICE.iter().map(|d| d.to_string())).collect();
    let fields = fields();
    let missing: Vec<&String> = fields.difference(&listed).collect();
    let stale: Vec<&String> = listed.difference(&fields).collect();
    assert!(missing.is_empty() && stale.is_empty(), "fields the merge's tests do not know: {missing:?}; listed but gone: {stale:?}");
}

/// A change made on one side only is in the merge, whichever side made it.
#[test]
fn a_change_on_either_side_survives() {
    let mut base = player();
    // (the flags start unset, so that setting them is a change)
    base.onboarded = false;
    base.tutorial_done = false;
    base.tutorial_paid = false;
    base.daily.visitor = Some(Visitor { stage: 0, task: Task::Settebello });
    base.daily.deal = Some(Item::new(Kind::Back, 8));
    base.daily.quests[1].progress = 0;
    base.daily.first_win = false;
    base.fix();
    for ch in changes() {
        let mut changed = base.clone();
        (ch.apply)(&mut changed);
        changed.fix();
        let want = at(&changed, ch.path);
        assert_ne!(want, at(&base, ch.path), "{}: the change changes nothing", ch.path);
        let here = merge(Some(&base), Side { save: &changed, chose: 1 }, Side { save: &base, chose: 0 });
        assert_eq!(at(&here, ch.path), want, "{}: made on this device", ch.path);
        let there = merge(Some(&base), Side { save: &base, chose: 0 }, Side { save: &changed, chose: 1 });
        assert_eq!(at(&there, ch.path), want, "{}: made on the other device", ch.path);
        if ch.without_base {
            let here = merge(None, Side { save: &changed, chose: 1 }, Side { save: &base, chose: 0 });
            assert_eq!(at(&here, ch.path), want, "{}: made on this device, no base", ch.path);
            let there = merge(None, Side { save: &base, chose: 0 }, Side { save: &changed, chose: 1 });
            assert_eq!(at(&there, ch.path), want, "{}: made on the other device, no base", ch.path);
        }
    }
}

#[test]
fn the_device_keeps_its_own_fields() {
    let base = player();
    let mut here = base.clone();
    here.settings.music = 0.3;
    here.online.token = Some("a".repeat(32));
    here.cloud.rev = 4;
    here.coins += 1;
    let mut there = base.clone();
    there.settings.music = 0.9;
    there.online.token = Some("b".repeat(32));
    there.cloud.rev = 9;
    there.stats.matches += 1;
    let m = merged(Some(&base), &here, &there);
    assert_eq!((m.settings.music, m.online.token.clone(), m.cloud.rev), (0.3, here.online.token.clone(), 4));
    assert_eq!((m.coins, m.stats.matches), (here.coins, there.stats.matches));
}

// ───────────────────────── the basic promises ─────────────────────────

/// Some play since `base`: matches, a purchase, a claim.
fn play(base: &Save, k: u64) -> Save {
    let mut s = base.clone();
    s.record_match(Mode::Practice(Level::Easy), &win(2), T + 100 + k);
    s.record_match(Mode::Practice(Level::Medium), &loss(), T + 600 + k);
    let it = shop_item(&s, k as usize);
    assert!(s.buy(it, T));
    s.met_rival("Lia", false);
    s
}

#[test]
fn the_same_progress_on_both_sides_is_itself() {
    let base = player();
    for a in [base.clone(), play(&base, 0), veteran()] {
        assert_eq!(prog(&merged(Some(&base), &a, &a)), prog(&a));
        assert_eq!(prog(&merged(None, &a, &a)), prog(&a));
    }
}

#[test]
fn an_unchanged_side_gives_the_other() {
    let base = player();
    let a = play(&base, 3);
    assert_eq!(prog(&merged(Some(&base), &a, &base)), prog(&a));
    assert_eq!(prog(&merged(Some(&base), &base, &a)), prog(&a));
}

#[test]
fn play_on_both_sides_adds_up() {
    let base = veteran();
    let l = play(&base, 0);
    let r = play(&base, 1);
    let m = merged(Some(&base), &l, &r);
    // every match counts once, every coin won or spent on either side counts
    assert_eq!(m.stats.matches, base.stats.matches + 4);
    assert_eq!(m.stats.wins, base.stats.wins + 2);
    assert_eq!(m.stats.losses, base.stats.losses + 2);
    assert_eq!(m.stats.items_bought, base.stats.items_bought + 2);
    assert_eq!(m.coins, l.coins + r.coins - base.coins);
    assert_eq!(m.stats.coins_earned, l.stats.coins_earned + r.stats.coins_earned - base.stats.coins_earned);
    // both purchases, every match in the history, the rival met twice
    assert_eq!(m.owned, l.owned.union(&r.owned).copied().collect());
    assert_eq!(m.stats.items_bought, base.stats.items_bought + 2);
    assert_eq!(m.history.len(), base.history.len() + 4);
    assert!(m.history.iter().zip(m.history.iter().skip(1)).all(|(a, b)| a.when >= b.when), "newest first");
    assert_eq!(m.rivals["Lia"].met, 2);
    assert_eq!(m.rivals["Nico"], base.rivals["Nico"]);
    // the day's challenges: the progress of both
    for (i, q) in m.daily.quests.iter().enumerate() {
        let gained = l.daily.quests[i].progress + r.daily.quests[i].progress - 2 * base.daily.quests[i].progress;
        assert_eq!(q.progress, (base.daily.quests[i].progress + gained).min(q.target), "challenge {i}");
    }
}

#[test]
fn the_same_coins_spent_on_both_sides_leave_a_debt() {
    let mut base = veteran();
    let (a, b) = (shop_item(&base, 0), shop_item(&base, 1));
    // (enough for either, not for both)
    base.coins = base.price_of(a, T).unwrap().max(base.price_of(b, T).unwrap()) + 1;
    let mut l = base.clone();
    assert!(l.buy(a, T + 1));
    let mut r = base.clone();
    assert!(r.buy(b, T + 2));
    let (pa, pb) = (base.coins - l.coins, base.coins - r.coins);
    assert!(pa + pb > base.coins, "the two buys cost more than there was");
    let m = merged(Some(&base), &l, &r);
    // both pieces, both paid: what was spent twice is owed
    assert!(m.owns(a) && m.owns(b));
    assert_eq!(m.coins, base.coins - pa - pb);
    assert!(m.coins < 0);
    // the next coins earned pay it back first; nothing takes it deeper, nothing wipes it out
    let mut s = m.clone();
    s.add_coins(10);
    assert_eq!(s.coins, m.coins + 10);
    s.add_coins(-50);
    assert_eq!(s.coins, m.coins + 10);
    assert!(!s.buy(shop_item(&s, 0), T + 3), "nothing is bought on credit");
    s.add_coins(-s.coins + 5);
    assert_eq!(s.coins, 5);
}

#[test]
fn levels_reached_on_both_sides_pay_once() {
    let mut base = player();
    base.level = 5;
    base.xp = crate::data::xp_need(5) - 10;
    let gain = |s: &Save, k: u64| {
        let mut s = s.clone();
        s.record_match(Mode::Practice(Level::Hard), &win(1), T + k);
        s
    };
    let (l, r) = (gain(&base, 1), gain(&base, 2));
    assert_eq!((l.level, r.level), (6, 6), "each side reached level 6 and was paid for it");
    let m = merged(Some(&base), &l, &r);
    assert_eq!(total_xp(&m), total_xp(&l) + total_xp(&r) - total_xp(&base));
    // each side's own coins, and every level up to the merged one paid once
    let own = |s: &Save| s.coins - base.coins - level_coins(5, s.level);
    assert_eq!(m.coins, base.coins + own(&l) + own(&r) + level_coins(5, m.level));
}

#[test]
fn without_a_base_nothing_is_lost_or_counted_twice() {
    // the same progress, a little further on one side: it is that one
    let base = player();
    let further = play(&base, 2);
    // (but for the coins, which are the larger side's: nothing tells a purchase from coins
    // never had)
    for m in [merged(None, &base, &further), merged(None, &further, &base)] {
        let mut want = further.clone();
        want.coins = base.coins.max(further.coins);
        assert_eq!(prog(&m), prog(&want));
    }
    // two unrelated progresses: the larger of every number, everything either has
    let mut other = Save::default();
    other.profile.created = T - 3 * 86_400;
    other.coins = 9000;
    other.record_match(Mode::Practice(Level::Easy), &win(1), T - 60);
    other.owned.insert(Item::new(Kind::Back, 12));
    other.fix();
    let m = merged(None, &further, &other);
    assert_eq!(m.coins, other.coins);
    assert!(other.coins > further.coins);
    assert_eq!(m.stats.matches, further.stats.matches.max(other.stats.matches));
    assert!(m.owned.is_superset(&further.owned) && m.owned.is_superset(&other.owned));
    assert_eq!(m.journey.stars, further.journey.stars);
    assert_eq!(total_xp(&m), total_xp(&further).max(total_xp(&other)));
    assert_eq!(m.profile.created, further.profile.created.min(other.profile.created));
}

#[test]
fn a_choice_made_on_both_sides_follows_the_newer_one() {
    let base = player();
    let mut l = base.clone();
    l.owned.insert(Item::new(Kind::Avatar, 6));
    l.profile.avatar = 6;
    l.practice.stake = 20;
    let mut r = base.clone();
    r.owned.insert(Item::new(Kind::Avatar, 7));
    r.profile.avatar = 7;
    r.tour.hand = 4;
    let older_here = merge(Some(&base), Side { save: &l, chose: 10 }, Side { save: &r, chose: 20 });
    assert_eq!((older_here.profile.avatar, older_here.practice.stake, older_here.tour.hand), (7, 20, 4));
    let newer_here = merge(Some(&base), Side { save: &l, chose: 30 }, Side { save: &r, chose: 20 });
    assert_eq!((newer_here.profile.avatar, newer_here.practice.stake, newer_here.tour.hand), (6, 20, 4));
    // both avatars stay owned, so whichever was chosen is one the player has
    for m in [older_here, newer_here] {
        assert!(m.owns(Item::new(Kind::Avatar, 6)) && m.owns(Item::new(Kind::Avatar, 7)));
    }
}

#[test]
fn the_runs_of_wins_follow_the_side_that_played_last() {
    let base = player();
    let mut l = base.clone();
    l.record_match(Mode::Practice(Level::Easy), &win(1), T + 100);
    l.record_match(Mode::Practice(Level::Easy), &win(1), T + 200);
    let mut r = base.clone();
    r.record_match(Mode::Practice(Level::Easy), &loss(), T + 300);
    r.met_rival("Nico", false);
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.stats.streak, 0, "the last match, on the other device, was lost");
    assert_eq!(m.stats.best_streak, l.stats.best_streak);
    assert_eq!(m.rivals["Nico"].met, base.rivals["Nico"].met + 1);
    assert!(!m.rivals["Nico"].last_won);
}

#[test]
fn a_rival_one_side_forgot_is_not_brought_back_empty() {
    let base = player();
    let mut l = base.clone();
    l.rivals.remove("Nico");
    l.coins += 1;
    let mut r = base.clone();
    r.stats.matches += 1;
    let m = merged(Some(&base), &l, &r);
    assert!(!m.rivals.contains_key("Nico"));
}

#[test]
fn the_history_keeps_each_match_once_newest_first() {
    let base = player();
    let mut l = base.clone();
    let mut r = base.clone();
    for i in 0..20u64 {
        l.record_match(Mode::Practice(Level::Easy), &win(1), T + 10 * i);
        r.record_match(Mode::Practice(Level::Easy), &loss(), T + 10 * i + 5);
    }
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.history.len(), 30);
    assert_eq!(m.history[0].when, T + 195);
    let keys: BTreeSet<(u64, String)> = m.history.iter().map(|h| (h.when, h.opponent.clone())).collect();
    assert_eq!(keys.len(), 30);
}

// ───────────────────────── paid once ─────────────────────────

/// Claims a reward of each kind that pays once (the same claims on both sides).
fn claim_all(s: &mut Save) {
    // a finished challenge
    let i = 0;
    let target = s.daily.quests[i].target;
    s.daily.quests[i].progress = target;
    assert!(!s.claim_quest(i).is_empty());
    // an achievement tier
    let a = (0..ACHIEVEMENTS.len()).find(|&a| s.ach_reached(a) > s.ach_claimed(a)).expect("an achievement to claim");
    assert!(!s.claim_ach(a).is_empty());
    // a star milestone, a secret, the tutorial's prize
    assert!(!s.claim_milestone(0, 0).is_empty());
    assert!(!s.find_secret(0).is_empty());
    s.record_match(Mode::Tutorial, &win(0), T + 1);
}

#[test]
fn rewards_claimed_on_both_sides_pay_once() {
    let mut base = player();
    base.tutorial_paid = false;
    // (the claims and the purchases below on one device, one after the other)
    let mut one = base.clone();
    claim_all(&mut one);
    let mut l = one.clone();
    let mut r = one.clone();
    let mut all = one.clone();
    let (a, b) = (shop_item(&one, 0), shop_item(&one, 1));
    for s in [&mut l, &mut all] {
        assert!(s.buy(a, T));
    }
    for s in [&mut r, &mut all] {
        assert!(s.buy(b, T));
        assert!(!s.find_secret(1).is_empty());
    }
    // l and r both claimed everything since the base; `all` claimed it once
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.coins, all.coins);
    assert_eq!((m.level, m.xp), (all.level, all.xp));
    assert_eq!(m.stats.quests_done, all.stats.quests_done);
    assert_eq!(m.stats.coins_earned, all.stats.coins_earned);
    assert_eq!(m.ach, all.ach);
    assert_eq!(m.journey.milestones, all.journey.milestones);
    assert_eq!(m.journey.secrets, all.journey.secrets);
    assert_eq!(m.owned, all.owned);
    assert!(m.tutorial_paid && m.daily.quests[0].claimed);
    // and a claim made on one side only is paid
    let m = merged(Some(&base), &one, &base);
    assert_eq!(m.coins, one.coins);
}

#[test]
fn a_first_clear_and_the_day_s_first_win_pay_once() {
    let mut base = veteran();
    base.daily.first_win = false;
    let stage = 4;
    assert!(!base.journey.cleared[stage]);
    let mut l = base.clone();
    l.record_match(Mode::Journey(stage), &win(3), T + 100);
    let mut r = base.clone();
    r.record_match(Mode::Journey(stage), &win(3), T + 200);
    assert!(l.daily.first_win && r.daily.first_win);
    let first_win = crate::data::FIRST_WIN_COINS;
    let m = merged(Some(&base), &l, &r);
    // two matches won (each pays its win), the stage's prize and the first win once
    assert_eq!(m.coins, l.coins + r.coins - base.coins - JOURNEY[stage].coins - first_win);
    assert_eq!(m.stats.wins, base.stats.wins + 2);
    assert!(m.journey.cleared[stage]);
}

#[test]
fn the_visitor_and_a_secret_master_pay_once() {
    let mut base = veteran();
    base.daily.visitor = Some(Visitor { stage: 0, task: Task::Clean });
    base.daily.visitor_done = false;
    let h = Hidden::ALL[0];
    let clean = Outcome { opp_escovas: 0, ..win(2) };
    let mut l = base.clone();
    l.record_match(Mode::Visitor(0), &clean, T + 100);
    l.record_match(Mode::Hidden(h), &clean, T + 150);
    let mut r = base.clone();
    r.record_match(Mode::Visitor(0), &clean, T + 200);
    r.record_match(Mode::Hidden(h), &clean, T + 250);
    assert!(l.daily.visitor_done && r.daily.visitor_done);
    let m = merged(Some(&base), &l, &r);
    let visit = Visitor { stage: 0, task: Task::Clean }.reward().0;
    assert_eq!(m.coins, l.coins + r.coins - base.coins - visit - h.coins());
    assert_eq!(m.stats.visits, base.stats.visits + 1);
    assert!(m.daily.visitor_done && m.journey.hidden_beaten.contains(&(h.index() as u8)));
    assert_eq!(m.stats.matches, base.stats.matches + 4);
}

#[test]
fn a_league_reached_on_both_sides_pays_once() {
    let base = veteran();
    let reach = |s: &Save| {
        let mut s = s.clone();
        s.online.best_trophies = 2000;
        s.online.wins += 3;
        assert!(!s.check_leagues().is_empty());
        s
    };
    let (l, r) = (reach(&base), reach(&base));
    let mut r2 = r.clone();
    r2.stats.matches += 1;
    let m = merged(Some(&base), &l, &r2);
    assert_eq!(m.coins, l.coins);
    assert_eq!(m.online.leagues_rewarded, l.online.leagues_rewarded);
}

#[test]
fn the_same_cup_round_on_both_sides_pays_once() {
    let mut base = veteran();
    base.tour.start_cup(Cup::new(0, 0, Entrant::default(), 11, T - 600));
    let round = |s: &Save, t: u64| {
        let mut s = s.clone();
        s.record_match(Mode::Cup(Level::Easy), &win(1), t);
        s
    };
    let (l, r) = (round(&base, T + 100), round(&base, T + 200));
    let paid = l.tour.cup.as_ref().unwrap().coins - base.tour.cup.as_ref().unwrap().coins;
    assert!(paid > 0);
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.coins, l.coins + r.coins - base.coins - paid);
    assert_eq!(m.tour.cups_played, base.tour.cups_played);
    // one side went a round further: its Cup stays, the round both won is paid once
    let further = round(&l, T + 300);
    let m = merged(Some(&base), &further, &r);
    assert_eq!(m.tour.cup.as_ref().unwrap().round(), further.tour.cup.as_ref().unwrap().round());
    assert_eq!(m.coins, further.coins + r.coins - base.coins - paid);
    // without a base, nothing is taken back (the coins are the larger side's)
    let m = merged(None, &further, &r);
    assert_eq!(m.coins, further.coins.max(r.coins));
}

#[test]
fn the_same_arena_ended_on_both_sides_pays_once() {
    let mut base = veteran();
    base.tour.arena = Some(Arena::new(0, 0, Entrant::default(), 5, T - 600));
    let mut s = base.clone();
    // all but the last round on the base
    while s.tour.arena.as_ref().is_some_and(|a| a.round() + 1 < crate::tour::ARENA_ROUNDS) {
        s.record_match(Mode::Arena(Level::Easy), &win(1), T - 500);
    }
    let base = s;
    let last = |s: &Save, t: u64| {
        let mut s = s.clone();
        s.record_match(Mode::Arena(Level::Easy), &win(1), t);
        s
    };
    let (l, r) = (last(&base, T + 100), last(&base, T + 200));
    let a = l.tour.arena.as_ref().unwrap();
    assert!(a.over);
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.coins, l.coins + r.coins - base.coins - a.coins());
    assert_eq!(m.tour.arenas, base.tour.arenas + 1);
    assert_eq!(m.tour.arena_medals.iter().sum::<u32>(), base.tour.arena_medals.iter().sum::<u32>() + u32::from(crate::tour::arena_medal(a.place()).is_some()));
}

/// A Cup at its first round on the base, and a side that plays it on (`results`: the
/// player's results, won or lost, in order).
fn cup_base() -> Save {
    let mut base = veteran();
    base.tour.start_cup(Cup::new(2, 0, Entrant::default(), 11, T - 600));
    base
}

fn cup_play(s: &Save, results: &[bool], t: u64) -> Save {
    let mut s = s.clone();
    for (k, &won) in results.iter().enumerate() {
        s.record_match(Mode::Cup(Level::Hard), &if won { win(1) } else { loss() }, t + k as u64);
    }
    s
}

#[test]
fn a_cup_lost_on_one_device_is_not_won_on_the_other() {
    let base = cup_base();
    let lost = cup_play(&base, &[true, false], T + 100);
    let champion = cup_play(&base, &[true, true, true, true], T + 200);
    let (cl, cc) = (lost.tour.cup.as_ref().unwrap(), champion.tour.cup.as_ref().unwrap());
    assert!(cl.finished() && !cl.won() && cc.won());
    for m in [merged(Some(&base), &lost, &champion), merged(Some(&base), &champion, &lost)] {
        // the Cup is the one lost; what the title run paid for the Cup is taken back (its
        // matches, played, still count)
        assert_eq!(m.tour.cup.as_ref().unwrap().run(), cl.run());
        assert_eq!(m.coins, lost.coins + champion.coins - base.coins - cc.coins);
        assert_eq!(m.tour.cups_won, base.tour.cups_won);
        assert_eq!(m.tour.cup_best[2], lost.tour.cup_best[2]);
        assert_eq!(m.stats.matches, lost.stats.matches + champion.stats.matches - base.stats.matches);
        assert_eq!(m.tour.ended.iter().filter(|r| !r.arena).count(), 1);
    }
    // the title on one side, still playing on the other: the title (nothing lost on either)
    let going = cup_play(&base, &[true, true], T + 300);
    let m = merged(Some(&base), &going, &champion);
    assert!(m.tour.cup.as_ref().unwrap().won());
    let cg = going.tour.cup.as_ref().unwrap();
    assert_eq!(m.coins, going.coins + champion.coins - base.coins - cg.coins);
    assert_eq!(m.tour.cups_won[2], base.tour.cups_won[2] + 1);
}

#[test]
fn a_cup_lost_and_put_away_on_one_device_is_not_won_on_the_other() {
    let base = cup_base();
    // knocked out here, and a new Cup started; the title over there, and a new Cup too
    let mut lost = cup_play(&base, &[false], T + 100);
    lost.tour.start_cup(Cup::new(0, 0, Entrant::default(), 5, T + 150));
    let mut champion = cup_play(&base, &[true, true, true, true], T + 200);
    let title = champion.tour.cup.as_ref().unwrap().coins;
    champion.tour.start_cup(Cup::new(1, 0, Entrant::default(), 6, T + 250));
    for m in [merged(Some(&base), &lost, &champion), merged(Some(&base), &champion, &lost)] {
        assert_eq!(m.coins, lost.coins + champion.coins - base.coins - title);
        assert_eq!(m.tour.cups_won, base.tour.cups_won);
        assert_eq!(m.tour.cup.as_ref().unwrap().started, T + 250, "the newer Cup is the one under way");
        let kept = m.tour.ended.iter().find(|r| r.started == T - 600).unwrap();
        assert_eq!((kept.wins, kept.champion), (0, false));
    }
}

#[test]
fn an_arena_played_on_two_devices_keeps_the_worse_run() {
    let mut base = veteran();
    base.tour.arena = Some(Arena::new(1, 0, Entrant::default(), 9, T - 600));
    let play = |s: &Save, results: &[bool], t: u64| {
        let mut s = s.clone();
        for (k, &won) in results.iter().enumerate() {
            s.record_match(Mode::Arena(Level::Medium), &if won { win(1) } else { loss() }, t + k as u64);
        }
        s
    };
    // three losses then the rest here; seven wins there, and three wins so far elsewhere
    let bad = play(&base, &[false, false, false, true, true, true, true], T + 100);
    let good = play(&base, &[true; 7], T + 200);
    let short = play(&base, &[true, true, true], T + 300);
    let (ab, ag) = (bad.tour.arena.as_ref().unwrap(), good.tour.arena.as_ref().unwrap());
    assert!(ab.over && ag.over);
    for m in [merged(Some(&base), &bad, &good), merged(Some(&base), &good, &bad)] {
        assert_eq!(m.tour.arena.as_ref().unwrap().run(), ab.run());
        assert_eq!(m.coins, bad.coins + good.coins - base.coins - ag.coins());
        assert_eq!(m.tour.arenas, base.tour.arenas + 1);
        assert_eq!(m.tour.arena_best_place, bad.tour.arena_best_place);
    }
    // a run that could still end better than one that ended does not replace it
    let m = merged(Some(&base), &short, &bad);
    assert_eq!(m.tour.arena.as_ref().unwrap().run(), ab.run());
    assert_eq!(m.coins, short.coins + bad.coins - base.coins);
}

// ───────────────────────── backups ─────────────────────────

#[test]
fn a_backup_brings_back_only_what_is_missing() {
    let old = play(&player(), 1);
    let bought = *old.owned.difference(&player().owned).next().unwrap();
    let mut now = play(&old, 3);
    // coins spent, a stake lost, a Cup lost since the backup: they stay so
    now.coins = 5;
    now.tour.start_cup(Cup::new(0, 0, Entrant::default(), 3, T + 50));
    now.record_match(Mode::Cup(Level::Easy), &loss(), T + 60);
    // something the progress lost (as a bug could)
    now.owned.remove(&bought);
    now.journey.stars[0] = 0;
    let r = recover(&now, &old);
    assert!(r.owns(bought));
    assert_eq!(r.journey.stars[0], old.journey.stars[0]);
    assert_eq!((r.coins, r.level, r.xp), (now.coins, now.level, now.xp));
    assert_eq!(prog_of(&r, "stats"), prog_of(&now, "stats"));
    assert_eq!(prog_of(&r, "tour"), prog_of(&now, "tour"));
    assert_eq!(prog_of(&r, "daily"), prog_of(&now, "daily"));
    // brought back again, nothing changes
    assert_eq!(prog(&recover(&r, &old)), prog(&r));
    // a backup with more coins and a match not yet lost gives neither back
    let mut rich = now.clone();
    rich.coins = 99_999;
    rich.tour.cup = None;
    let r = recover(&now, &rich);
    assert_eq!(r.coins, now.coins);
    assert_eq!(prog_of(&r, "tour"), prog_of(&now, "tour"));
}

fn prog_of(s: &Save, k: &str) -> Value {
    prog(s).get(k).cloned().unwrap_or(Value::Null)
}

#[test]
fn a_new_player_s_gifts_count_once() {
    // a device that played on its own (the tutorial, a piece bought with the first coins, a
    // match) signs in to an account
    let mut guest = Save::default();
    guest.record_match(Mode::Tutorial, &win(0), T - 100);
    guest.record_match(Mode::Practice(Level::Easy), &win(1), T - 90);
    let piece = shop_item(&guest, 0);
    // (a few more matches' worth, to afford it)
    guest.coins = guest.coins.max(guest.price_of(piece, T).unwrap());
    assert!(guest.buy(piece, T - 80));
    let account = veteran();
    let m = merged(Some(&Save::default()), &guest, &account);
    assert!(m.owns(piece));
    assert_eq!(m.stats.matches, guest.stats.matches + account.stats.matches);
    // the guest's coins count, but not the first coins and the tutorial's reward again: the
    // piece was paid with them
    let start = Save::default().coins;
    let gifts = start + crate::data::TUTORIAL_REWARD.0;
    let levels = level_coins(1, m.level) - level_coins(1, guest.level) - level_coins(1, account.level);
    // (both won a match today: the day's first win pays once too)
    assert!(guest.daily.first_win && account.daily.first_win && guest.daily.day == account.daily.day);
    assert_eq!(m.coins, account.coins + guest.coins - gifts + levels - crate::data::FIRST_WIN_COINS);
    assert!(m.coins < account.coins + guest.coins - start);
}

// ───────────────────────── the day's challenges ─────────────────────────

#[test]
fn the_later_day_s_challenges_stay() {
    let base = player();
    let mut l = base.clone();
    l.refresh_daily(T + 86_400);
    let mut r = base.clone();
    r.daily.quests[0].progress = r.daily.quests[0].target;
    r.claim_quest(0);
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.daily.day, l.daily.day);
    assert!(m.daily.quests.iter().all(|q| !q.claimed));
    // (the claim on the earlier day was paid, and stays paid)
    assert_eq!(m.stats.quests_done, base.stats.quests_done + 1);
}

#[test]
fn a_challenge_replaced_on_one_side_keeps_the_new_one() {
    let base = player();
    let mut l = base.clone();
    assert!(l.reroll_quest(2));
    let mut r = base.clone();
    r.daily.quests[0].progress = (r.daily.quests[0].progress + 1).min(r.daily.quests[0].target);
    r.stats.matches += 1;
    let m = merged(Some(&base), &l, &r);
    assert_eq!(m.daily.quests[2].kind, l.daily.quests[2].kind);
    assert_eq!(m.daily.quests[0].progress, r.daily.quests[0].progress);
    assert_eq!(m.daily.rerolls, 1);
    // a challenge claimed on one side is never replaced by the other's
    let mut c = base.clone();
    c.daily.quests[2].progress = c.daily.quests[2].target;
    c.claim_quest(2);
    let m = merged(Some(&base), &l, &c);
    assert!(m.daily.quests[2].claimed && m.daily.quests[2].kind == base.daily.quests[2].kind);
}

// ───────────────────────── random play ─────────────────────────

/// A small random number generator for the tests.
struct Dice(u64);

impl Dice {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// A few things a player does, chosen by `dice`, at times `t0 + 2k` (both sides use
/// different times).
fn random_play(s: &mut Save, dice: &mut Dice, t0: u64, steps: u64) -> u64 {
    let mut chose = 0;
    for k in 0..steps {
        let t = t0 + 2 * k * 37;
        match dice.next(9) {
            0 => {
                let stage = (dice.next(8) as usize).min(s.journey.next_stage());
                let o = if dice.next(3) > 0 { win(dice.next(4) as u32) } else { loss() };
                s.record_match(Mode::Journey(stage), &o, t);
            }
            1 => {
                let o = if dice.next(2) == 0 { win(1) } else { loss() };
                s.record_match(Mode::Practice(Level::ALL[dice.next(4) as usize]), &o, t);
            }
            2 => {
                let skip = dice.next(5) as usize;
                if let Some(it) = Item::all().into_iter().filter(|&it| !s.owns(it) && s.price_of(it, t).is_some_and(|p| p <= s.coins)).nth(skip) {
                    s.buy(it, t);
                }
            }
            3 => {
                if let Some(i) = s.daily.quests.iter().position(|q| !q.claimed && q.progress >= q.target) {
                    s.claim_quest(i);
                }
            }
            4 => {
                if let Some(a) = (0..ACHIEVEMENTS.len()).find(|&a| s.ach_reached(a) > s.ach_claimed(a)) {
                    s.claim_ach(a);
                }
            }
            5 => {
                s.claim_milestone(0, dice.next(3) as usize);
            }
            6 => {
                s.find_secret(dice.next(SECRET_COUNT as u64) as usize);
            }
            7 => {
                let mine: Vec<u16> = s.owned.iter().filter(|it| it.kind == Kind::Avatar).map(|it| it.id).collect();
                s.profile.avatar = mine[dice.next(mine.len() as u64) as usize];
                chose = t;
            }
            _ => s.met_rival(["Nico", "Lia", "Rui"][dice.next(3) as usize], dice.next(2) == 0),
        }
    }
    s.fix();
    chose
}

#[test]
fn random_play_on_two_devices_loses_nothing() {
    for seed in 1..=60u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let base = player();
        let mut l = base.clone();
        let mut r = base.clone();
        let (nl, nr) = (4 + dice.next(10), 4 + dice.next(10));
        let cl = random_play(&mut l, &mut dice, T + 1, nl);
        let cr = random_play(&mut r, &mut dice, T + 2, nr);
        let m = merge(Some(&base), Side { save: &l, chose: cl }, Side { save: &r, chose: cr });
        let ctx = format!("seed {seed}");
        // nothing owned or won is lost
        assert!(m.owned.is_superset(&l.owned) && m.owned.is_superset(&r.owned), "{ctx}: items");
        for i in 0..m.journey.stars.len() {
            assert!(m.journey.stars[i] >= l.journey.stars[i].max(r.journey.stars[i]), "{ctx}: stars of stage {i}");
            assert_eq!(m.journey.cleared[i], l.journey.cleared[i] || r.journey.cleared[i], "{ctx}: stage {i} cleared");
        }
        for (k, t) in l.ach.iter().chain(r.ach.iter()) {
            assert!(m.ach.get(k).copied().unwrap_or(0) >= *t, "{ctx}: achievement {k}");
        }
        assert!(m.journey.milestones.is_superset(&l.journey.milestones) && m.journey.milestones.is_superset(&r.journey.milestones), "{ctx}: milestones");
        assert!(m.journey.secrets.is_superset(&l.journey.secrets) && m.journey.secrets.is_superset(&r.journey.secrets), "{ctx}: secrets");
        assert!(total_xp(&m) >= total_xp(&l).max(total_xp(&r)), "{ctx}: experience");
        // every match counted once
        assert_eq!(m.stats.matches, l.stats.matches + r.stats.matches - base.stats.matches, "{ctx}: matches");
        assert_eq!(m.stats.wins + m.stats.losses, m.stats.matches - base.stats.matches + base.stats.wins + base.stats.losses, "{ctx}: results");
        // what is chosen is owned
        assert!(m.owns(Item::new(Kind::Avatar, m.profile.avatar)), "{ctx}: avatar");
        // (a debt only when both sides spent: the same coins, twice)
        assert!(m.coins >= 0 || (l.stats.items_bought > base.stats.items_bought && r.stats.items_bought > base.stats.items_bought), "{ctx}: coins");
        // the same whichever device merges
        let other = merge(Some(&base), Side { save: &r, chose: cr }, Side { save: &l, chose: cl });
        assert_eq!(prog(&m), prog(&other), "{ctx}: the two devices merge alike");
        // each device, taking the merged progress next, ends with it as it is
        for (side, chose) in [(&l, cl), (&r, cr)] {
            let next = merge(Some(side), Side { save: side, chose }, Side { save: &m, chose: cl.max(cr) });
            assert_eq!(prog(&next), prog(&m), "{ctx}: settled");
        }
    }
}

/// The event's goals played for on both sides add up, pay once, and make one seal, also when
/// neither side claimed them all.
#[test]
fn the_week_s_event_is_shared() {
    let base = veteran();
    let done = |s: &mut Save, goals: &[usize]| {
        for &i in goals {
            s.event.goals[i].progress = s.event.goals[i].target;
            assert!(!s.claim_goal(i).is_empty());
        }
    };
    let seal = crate::event::SEAL_REWARD.0;
    let goal = crate::event::GOAL_REWARD.0;
    // the same goals on both sides
    let (mut l, mut r) = (base.clone(), base.clone());
    done(&mut l, &[0, 1, 2]);
    done(&mut r, &[0, 1, 2]);
    let s = merged(Some(&base), &l, &r);
    assert!(s.event.sealed && s.event.seals.len() == 1);
    assert_eq!(s.coins, base.coins + 3 * goal + seal);
    // some here and some there
    let (mut l, mut r) = (base.clone(), base.clone());
    done(&mut l, &[0, 1]);
    done(&mut r, &[2]);
    let s = merged(Some(&base), &l, &r);
    assert!(s.event.sealed && s.event.seals.len() == 1);
    assert_eq!(s.coins, base.coins + 3 * goal + seal);
    // progress adds up
    let (mut l, mut r) = (base.clone(), base.clone());
    l.event.goals[0].progress += 2;
    r.event.goals[0].progress += 3;
    assert_eq!(merged(Some(&base), &l, &r).event.goals[0].progress, (base.event.goals[0].progress + 5).min(base.event.goals[0].target));
}
