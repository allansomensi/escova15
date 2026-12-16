//! The sync, against a server that keeps the progress as the real one does: an upload is
//! stored only on top of the revision it holds, and answers may be late, out of order or
//! lost with the connection.

use escova_core::ai::Level;

use super::*;
use crate::data::{Item, Kind};
use crate::progress::{Mode, Outcome};

/// Noon of a day of the tests (UTC).
const T: u64 = 20_000 * 86_400 + 43_200;

fn played() -> Save {
    let mut s = Save { coins: 4321, level: 17, ..Default::default() };
    s.stats.matches = 80;
    s.profile.created = T - 30 * 86_400;
    s.online.token = Some("a".repeat(32));
    s.settings.music = 0.25;
    s
}

fn cloud(rev: u64, s: &Save) -> CloudSave {
    CloudSave { rev, at: 1000 + rev, data: pack(s).unwrap().0 }
}

fn win() -> Outcome {
    Outcome { won: true, scores: [16, 7], escovas: 1, seconds: 300, target: 15, opponent: "Nico".into(), ..Default::default() }
}

/// A save synced at `rev` (its base known).
fn synced_at(mut s: Save, rev: u64) -> Save {
    s.cloud.rev = rev;
    s.cloud.base = pack(&s).unwrap().0;
    s.cloud.hash = fingerprint(&s);
    s
}

// ───────────────────────── packing ─────────────────────────

#[test]
fn password_answers_go_to_the_message_that_waits() {
    let mut save = Save::default();
    let mut sync = Sync::new();
    // nothing was asked: an error is not about a password
    assert!(!sync.on_auth_error(Auth::Bad));
    sync.set_login = Auth::Waiting;
    assert!(sync.on_auth_error(Auth::Taken));
    assert_eq!((sync.set_login, sync.sign_in), (Auth::Taken, Auth::Idle));
    // signing in takes the account's token, and forgets what it knew of the one before
    save.cloud.rev = 9;
    save.cloud.chose = 77;
    sync.sign_in = Auth::Waiting;
    sync.on_linked("0123456789abcdef0123456789abcdef".into(), &mut save);
    assert_eq!(sync.sign_in, Auth::Done);
    assert_eq!(save.online.token.as_deref(), Some("0123456789abcdef0123456789abcdef"));
    assert_eq!((save.cloud.rev, save.cloud.chose), (0, 77));
    // no answer in time, or a dropped connection, ends the wait
    sync.sign_in = Auth::Waiting;
    let mut out = vec![];
    sync.tick(AUTH_WAIT - 1.0, &mut save, true, true, &mut out);
    assert_eq!(sync.sign_in, Auth::Waiting);
    sync.tick(1.5, &mut save, true, true, &mut out);
    assert_eq!(sync.sign_in, Auth::Failed);
    sync.set_login = Auth::Waiting;
    sync.on_closed();
    assert_eq!(sync.set_login, Auth::Failed);
}

#[test]
fn pack_and_replace_keep_device_fields() {
    let src = played();
    let (data, hash) = pack(&src).unwrap();
    assert_eq!(hash, fingerprint(&src));
    let mut here = Save::default();
    here.settings.music = 0.9;
    here.online.token = Some("b".repeat(32));
    here.cloud.rev = 3;
    let got = replace(&here, &data).unwrap();
    assert_eq!((got.coins, got.level, got.stats.matches), (4321, 17, 80));
    assert_eq!(got.settings.music, 0.9);
    assert_eq!(got.online.token, here.online.token);
    assert_eq!(got.cloud.rev, 3);
    // settings, the token, the sync state and the lineage are not part of the fingerprint
    let mut other = src.clone();
    other.settings.music = 0.5;
    other.online.token = None;
    other.cloud.rev = 9;
    assert_eq!(fingerprint(&other), hash);
    let (with_lineage, h) = pack_with(&src, &Lineage { ids: vec![5, 7], chose: 3 }).unwrap();
    assert_eq!(h, hash);
    assert_eq!(lineage(&with_lineage), Lineage { ids: vec![5, 7], chose: 3 });
    assert_eq!(lineage(&data), Lineage::default());
    other.coins += 1;
    assert_ne!(fingerprint(&other), hash);
    assert!(replace(&here, "not base64!").is_none());
    assert!(replace(&here, &B64.encode(b"garbage")).is_none());
}

#[test]
fn a_full_save_fits() {
    let mut s = played();
    s.owned.extend(Item::all());
    s.fresh.extend(Item::all());
    for st in s.journey.stars.iter_mut() {
        *st = 3;
    }
    for c in s.journey.cleared.iter_mut() {
        *c = true;
    }
    for i in 0..30u32 {
        s.history.push_back(crate::save::MatchRecord {
            when: 1_790_000_000 + u64::from(i) * 7919,
            mode: "ranked".into(),
            opponent: format!("Player {}", i * 37),
            won: i % 3 != 0,
            scores: [i % 21, 21 - i % 7],
            trophies: i as i32 * 13 - 100,
        });
    }
    for i in 0..96 {
        s.met_rival(&format!("Rival number {i}"), i % 2 == 0);
    }
    let lineage = Lineage { ids: (0..IDS_KEPT as u64).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1).collect(), chose: T };
    let (data, _) = pack_with(&s, &lineage).unwrap();
    assert!(data.len() <= CLOUD_MAX, "{}", data.len());
}

// ───────────────────────── one connection ─────────────────────────

#[test]
fn sync_settles_without_asking_when_one_side_changed() {
    let mut sync = Sync::new();
    let mut out = vec![];
    // nothing in the cloud: upload
    let mut s = played();
    sync.on_welcome(&mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    sync.on_cloud(None, &mut s, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
    assert!(sync.store_now && s.cloud.sent.len() == 1, "the upload is on disk before its answer");
    sync.on_saved(1, 1001, &mut s, &mut out);
    assert_eq!((s.cloud.rev, s.cloud.hash), (1, fingerprint(&s)));
    assert!(s.cloud.sent.is_empty() && !s.cloud.base.is_empty());
    assert!(sync.settled(&s));

    // unchanged on both sides: nothing to do
    let stored = CloudSave { rev: 1, at: 1001, data: s.cloud.base.clone() };
    sync.on_cloud(Some(stored), &mut s, false, &mut out);
    assert!(out.is_empty() && sync.news.is_none());
    assert_eq!(sync.phase, Phase::Synced);

    // only the cloud changed: take it
    let mut newer = s.clone();
    newer.coins = 9999;
    sync.on_cloud(Some(cloud(2, &newer)), &mut s, false, &mut out);
    assert!(sync.news.take().is_some_and(|n| !n.replaced) && out.is_empty());
    assert_eq!((s.coins, s.cloud.rev), (9999, 2));
    assert_eq!(s.cloud.hash, fingerprint(&s));

    // only this device changed: upload (after the spacing)
    s.coins += 5;
    sync.on_cloud(Some(cloud(2, &newer)), &mut s, false, &mut out);
    assert!(out.is_empty(), "too soon after the last upload");
    sync.tick(PUT_SPACING, &mut s, true, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 2, .. })));
}

#[test]
fn both_sides_changed_merges_after_the_match() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 4);
    s.coins += 10;
    let mut theirs = synced_at(played(), 4);
    theirs.stats.matches += 5;
    theirs.owned.insert(Item::new(Kind::Back, 6));
    // during a match the answer waits
    sync.on_cloud(Some(cloud(5, &theirs)), &mut s, true, &mut out);
    assert_eq!((s.coins, s.stats.matches), (4331, 80));
    sync.tick(0.1, &mut s, true, true, &mut out);
    assert_eq!(s.stats.matches, 80, "still playing");
    sync.tick(0.1, &mut s, true, false, &mut out);
    // both sides' progress, nothing asked, and it goes up on top of the account's
    assert_eq!((s.coins, s.stats.matches), (4331, 85));
    assert!(s.owns(Item::new(Kind::Back, 6)));
    assert!(sync.news.take().is_some());
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 5, .. })));
    // a fresh install takes the cloud's progress as it is
    let mut sync = Sync::new();
    let mut fresh = Save::default();
    fresh.online.token = theirs.online.token.clone();
    sync.on_cloud(Some(cloud(5, &theirs)), &mut fresh, false, &mut out);
    assert_eq!(fresh.stats.matches, 85);
    assert!(sync.news.take().is_some_and(|n| n.replaced));
}

#[test]
fn an_upload_whose_answer_was_lost_is_not_counted_twice() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 3);
    s.coins += 100;
    s.stats.matches += 1;
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(cloud(3, &s.clone())), &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, data }) = out.pop() else { panic!("an upload") };
    // stored as revision 4, but the connection dropped before the answer
    sync.on_closed();
    // more play meanwhile
    s.coins += 7;
    s.stats.matches += 1;
    // the next connection finds revision 4, holding this device's own upload: it is the base
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 4, at: 1004, data: data.clone() }), &mut s, false, &mut out);
    assert_eq!((s.coins, s.stats.matches), (4321 + 107, 82));
    assert_eq!(s.cloud.rev, 4);
    // (what was played since goes up on top of it)
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 4, .. })));
    assert!(s.cloud.sent.len() == 1 && s.cloud.sent[0].on == 4);
    // and another device that merged it into its own counts it once too
    let mut other = replace(&Save::default(), &data).unwrap();
    other.online.token = Some("a".repeat(32));
    other.stats.matches += 3;
    let ids = lineage(&data).ids;
    let (merged_there, _) = pack_with(&other, &Lineage { ids: [ids, vec![99]].concat(), chose: 0 }).unwrap();
    let mut s2 = synced_at(played(), 3);
    s2.coins += 100;
    s2.stats.matches += 1;
    s2.cloud.sent.push(Sent { id: lineage(&data).ids[0], on: 3, data: data.clone(), hash: fingerprint(&s2) });
    s2.coins += 7;
    let mut sync = Sync::new();
    sync.on_cloud(Some(CloudSave { rev: 5, at: 1005, data: merged_there }), &mut s2, false, &mut out);
    assert_eq!((s2.coins, s2.stats.matches), (4321 + 107, 81 + 3));
}

#[test]
fn an_answer_that_cannot_be_told_apart_is_looked_up() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 3);
    s.coins += 1;
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: s.cloud.base.clone() }), &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, data: first }) = out.pop() else { panic!("an upload") };
    // no answer for long: sent again (both on top of revision 3)
    s.coins += 1;
    sync.tick(SEND_WAIT, &mut s, true, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, .. }) = out.pop() else { panic!("sent again") };
    assert_eq!(s.cloud.sent.len(), 2);
    // "stored as 4": which one? the account's progress tells
    sync.on_saved(4, 1004, &mut s, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    assert_eq!(s.cloud.rev, 3);
    sync.on_cloud(Some(CloudSave { rev: 4, at: 1004, data: first }), &mut s, false, &mut out);
    assert_eq!((s.cloud.rev, s.coins), (4, 4323));
    assert!(s.cloud.sent.is_empty());
}

#[test]
fn an_older_answer_is_checked_before_it_counts() {
    let mut sync = Sync::new();
    let mut out = vec![];
    // (revision 3 came from an upload numbered 11)
    let mut start = synced_at(played(), 3);
    start.cloud.base = pack_with(&start, &Lineage { ids: vec![11], chose: 0 }).unwrap().0;
    let mut s = start.clone();
    s.coins -= 300;
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: start.cloud.base.clone() }), &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, data }) = out.pop() else { panic!("an upload") };
    sync.on_saved(4, 1004, &mut s, &mut out);
    assert_eq!(s.cloud.rev, 4);
    // an answer about revision 3 comes late: asked again, nothing taken from it
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: start.cloud.base.clone() }), &mut s, false, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    assert_eq!((s.coins, s.cloud.rev), (4021, 4));
    sync.on_cloud(Some(CloudSave { rev: 4, at: 1004, data }), &mut s, false, &mut out);
    assert_eq!((s.coins, s.cloud.rev, sync.phase), (4021, 4, Phase::Synced));
    // the account really went back to revision 3 (it lost the latest): this device's
    // progress, which grew from it, goes up again as it is
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: start.cloud.base.clone() }), &mut s, false, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: start.cloud.base.clone() }), &mut s, false, &mut out);
    assert_eq!((s.coins, s.cloud.rev), (4021, 3));
    sync.tick(PUT_SPACING, &mut s, true, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 3, .. })));
}

#[test]
fn a_refused_request_is_tried_again() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    sync.on_welcome(&mut out);
    out.clear();
    assert!(sync.on_rate_limited());
    sync.tick(GET_RETRY + 0.1, &mut s, true, false, &mut out);
    assert_eq!(out, vec![ClientMsg::CloudGet]);
    // an upload turned down goes again after the spacing
    out.clear();
    sync.on_cloud(None, &mut s, false, &mut out);
    out.clear();
    assert!(sync.on_rate_limited());
    sync.tick(1.0, &mut s, true, false, &mut out);
    assert!(out.is_empty());
    sync.tick(PUT_SPACING, &mut s, true, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 0, data }) = out.pop() else { panic!("sent again") };
    // "stored as 1": the first upload may have been stored after all (the "too soon" may
    // have been about something else), so the account's progress tells which one it is
    sync.on_saved(1, 5, &mut s, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    sync.on_cloud(Some(CloudSave { rev: 1, at: 5, data }), &mut s, false, &mut out);
    assert_eq!((s.cloud.rev, sync.phase), (1, Phase::Synced));
    assert!(s.cloud.sent.is_empty());
    // not ours
    assert!(!sync.on_rate_limited());
}

/// The server's "too soon" names no message: one about an invitation or a room code that
/// comes while an upload is on its way does not make the upload's own progress, once the
/// account holds it, count twice.
#[test]
fn a_too_soon_about_something_else_does_not_count_an_upload_twice() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 3);
    s.coins += 100;
    s.stats.matches += 1;
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: s.cloud.base.clone() }), &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, data }) = out.pop() else { panic!("an upload") };
    // an invitation turned down as too soon, while the upload is on its way
    assert!(sync.on_rate_limited());
    // the upload was stored all the same
    sync.on_saved(4, 1004, &mut s, &mut out);
    // a match played meanwhile; the account's progress, when it comes, is this device's own
    s.coins += 7;
    s.stats.matches += 1;
    if out.pop() == Some(ClientMsg::CloudGet) {
        sync.on_cloud(Some(CloudSave { rev: 4, at: 1004, data }), &mut s, false, &mut out);
    }
    assert_eq!((s.coins, s.stats.matches, s.cloud.rev), (4321 + 107, 82, 4));
}

#[test]
fn a_failure_is_tried_again_later_and_later() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_unavailable();
    assert_eq!(sync.phase, Phase::Failed);
    sync.tick(RETRY_WAITS[0] - 1.0, &mut s, true, false, &mut out);
    assert!(out.is_empty());
    sync.tick(1.5, &mut s, true, false, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
    sync.on_unavailable();
    sync.tick(RETRY_WAITS[0] + 1.0, &mut s, true, false, &mut out);
    assert!(out.is_empty(), "the second wait is longer");
    sync.tick(RETRY_WAITS[1], &mut s, true, false, &mut out);
    assert_eq!(out.pop(), Some(ClientMsg::CloudGet));
}

#[test]
fn progress_waiting_to_go_up_brings_the_connection_back() {
    let mut sync = Sync::new();
    let mut s = synced_at(played(), 2);
    sync.looked = true;
    assert!(!sync.wants_connection(5.0, &s), "nothing to send");
    s.coins += 1;
    assert!(sync.pending(&s));
    let mut waited = 0.0;
    while !sync.wants_connection(1.0, &s) {
        waited += 1.0;
        assert!(waited < 700.0);
    }
    // back on the screen: look at once
    let s = synced_at(played(), 2);
    sync.wants_connection(1.0, &s);
    sync.wake();
    assert!(sync.wants_connection(0.1, &s));
}

#[test]
fn closing_sends_what_waits() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 2);
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 2, at: 1002, data: s.cloud.base.clone() }), &mut s, false, &mut out);
    assert_eq!(sync.phase, Phase::Synced);
    s.coins += 3;
    assert!(sync.flush(&mut s, &mut out), "an answer is awaited");
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 2, .. })));
    sync.on_saved(3, 1003, &mut s, &mut out);
    assert!(!sync.flush(&mut s, &mut out) && out.is_empty());
}

#[test]
fn signing_in_merges_with_the_account() {
    let mut theirs = played();
    theirs.owned.insert(Item::new(Kind::Back, 6));
    theirs.coins = 1;
    // (the account's progress, signed for it)
    theirs.online.token = Some("c".repeat(32));
    // a device with progress of its own: both, nothing asked
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    s.owned.insert(Item::new(Kind::Avatar, 5));
    let own = s.clone();
    sync.on_linked("c".repeat(32), &mut s);
    assert_eq!(s.online.token.as_deref(), Some(&*"c".repeat(32)));
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(cloud(7, &theirs)), &mut s, false, &mut out);
    assert!(s.owns(Item::new(Kind::Back, 6)) && s.owns(Item::new(Kind::Avatar, 5)));
    // (a progress of its own, never the account's: both count, from a new player's, whose
    // first coins count once)
    assert_eq!(s.stats.matches, own.stats.matches + theirs.stats.matches);
    let want = crate::merge::merge(Some(&Save::default()), Side { save: &own, chose: 0 }, Side { save: &theirs, chose: 0 });
    assert_eq!(s.coins, want.coins);
    assert!(s.coins < own.coins + theirs.coins, "the new player's first coins count once");
    assert!(sync.news.take().is_some_and(|n| !n.replaced));
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 7, .. })));
    assert!(!sync.settled(&s));
    sync.on_saved(8, 1008, &mut s, &mut out);
    assert!(sync.settled(&s));
    // a fresh install takes the account's progress
    let mut sync = Sync::new();
    let mut fresh = Save::default();
    sync.on_linked("c".repeat(32), &mut fresh);
    sync.on_cloud(Some(cloud(7, &theirs)), &mut fresh, false, &mut out);
    assert_eq!((fresh.coins, fresh.cloud.rev), (1, 7));
    assert!(sync.settled(&fresh));
    // the same progress as the account's: nothing to change
    let mut sync = Sync::new();
    let mut same = theirs.clone();
    sync.on_linked("c".repeat(32), &mut same);
    sync.on_cloud(Some(cloud(3, &theirs)), &mut same, false, &mut out);
    assert_eq!((sync.phase, same.cloud.rev), (Phase::Synced, 3));
    assert!(sync.news.is_none());
    // an account that never synced takes this device's progress
    let mut sync = Sync::new();
    let mut mine = played();
    out.clear();
    sync.on_linked("e".repeat(32), &mut mine);
    sync.on_cloud(None, &mut mine, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
}

#[test]
fn choices_carry_when_they_were_made() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    sync.tick(CHOICES_EVERY, &mut s, false, false, &mut out);
    assert_eq!(s.cloud.chose, 0, "the first look only learns the choices");
    s.owned.insert(Item::new(Kind::Avatar, 5));
    s.profile.avatar = 5;
    sync.tick(CHOICES_EVERY, &mut s, false, false, &mut out);
    assert!(s.cloud.chose > 0);
    sync.on_cloud(None, &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { data, .. }) = out.pop() else { panic!("an upload") };
    assert_eq!(lineage(&data).chose, s.cloud.chose);
}

// ───────────────────────── two devices ─────────────────────────

/// An answer of the server.
enum Reply {
    Cloud(Option<CloudSave>),
    Saved(u64, u64),
}

/// The server's cloud save: an upload is stored only on top of the revision it holds.
#[derive(Default)]
struct Server {
    cur: Option<CloudSave>,
}

impl Server {
    fn answer(&mut self, msg: ClientMsg) -> Option<Reply> {
        match msg {
            ClientMsg::CloudGet => Some(Reply::Cloud(self.cur.clone())),
            ClientMsg::CloudPut { base, data } => {
                let rev = self.cur.as_ref().map_or(0, |c| c.rev);
                if base != rev {
                    return Some(Reply::Cloud(self.cur.clone()));
                }
                self.cur = Some(CloudSave { rev: rev + 1, at: 1000 + rev + 1, data });
                Some(Reply::Saved(rev + 1, 1000 + rev + 1))
            }
            _ => None,
        }
    }
}

/// A small random number generator for the tests.
struct Dice(u64);

impl Dice {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next(100) < percent
    }
}

struct Device {
    save: Save,
    sync: Sync,
    out: Vec<ClientMsg>,
    online: bool,
    /// Answers on their way: when they arrive (seconds), and what.
    inbox: Vec<(u64, Reply)>,
    /// What the player did here: matches, coins won or spent, items bought.
    matches: u32,
    coins: i64,
    bought: Vec<Item>,
    /// The shop items this device's player buys.
    kind: Kind,
    /// Merges with the other device's progress, and uploads stored whose answer was lost.
    merges: u32,
    lost: u32,
}

impl Device {
    fn new(save: Save, kind: Kind) -> Device {
        Device { save, sync: Sync::new(), out: vec![], online: false, inbox: vec![], matches: 0, coins: 0, bought: vec![], kind, merges: 0, lost: 0 }
    }

    /// One second of the device's life at second `now`. `rough`: the network loses and
    /// delays things.
    fn second(&mut self, now: u64, server: &mut Server, dice: &mut Dice, rough: bool, play: bool) {
        if self.online {
            for msg in std::mem::take(&mut self.out) {
                if rough && dice.chance(5) {
                    // lost on the way to the server
                    continue;
                }
                if let Some(reply) = server.answer(msg) {
                    if rough && dice.chance(10) {
                        // stored (or read), but the answer is lost
                        self.lost += u32::from(matches!(reply, Reply::Saved(..)));
                        continue;
                    }
                    let late = if rough && dice.chance(30) { dice.next(70) } else { 0 };
                    self.inbox.push((now + late, reply));
                }
            }
            // what has arrived, in the order it arrives
            self.inbox.sort_by_key(|(t, _)| *t);
            while self.inbox.first().is_some_and(|(t, _)| *t <= now) {
                let (_, reply) = self.inbox.remove(0);
                match reply {
                    Reply::Cloud(c) => self.sync.on_cloud(c, &mut self.save, false, &mut self.out),
                    Reply::Saved(rev, at) => self.sync.on_saved(rev, at, &mut self.save, &mut self.out),
                }
                self.merges += u32::from(self.sync.news.take().is_some());
            }
        } else {
            self.out.clear();
        }
        self.sync.tick(1.0, &mut self.save, self.online, false, &mut self.out);
        if rough && self.online && dice.chance(2) {
            self.online = false;
            self.inbox.clear();
            self.sync.on_closed();
        } else if !self.online && (!rough || dice.chance(8)) {
            self.online = true;
            self.sync.on_welcome(&mut self.out);
        }
        if play && dice.chance(4) {
            let before = self.save.coins;
            if dice.chance(70) {
                let o = if dice.chance(60) { win() } else { Outcome { won: false, scores: [8, 16], ..win() } };
                self.save.record_match(Mode::Practice(Level::ALL[dice.next(4) as usize]), &o, T + now);
                self.matches += 1;
            } else {
                let kind = self.kind;
                let mut shop: Vec<(i64, Item)> = Item::all().into_iter().filter(|it| it.kind == kind && !self.save.owns(*it)).filter_map(|it| Some((self.save.price_of(it, T)?, it))).collect();
                shop.sort();
                if let Some(&(_, it)) = shop.first()
                    && self.save.buy(it, T)
                {
                    self.bought.push(it);
                }
            }
            self.coins += self.save.coins - before;
        }
    }
}

#[test]
fn two_devices_converge_and_lose_nothing() {
    let (mut merges, mut lost) = (0, 0);
    for seed in 1..=16u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut server = Server::default();
        // a player at the top level (no level pays coins: every coin is accounted for), who
        // already won today
        let mut start = played();
        start.level = crate::data::MAX_LEVEL;
        start.coins = 1_000_000;
        start.refresh_daily(T);
        start.daily.first_win = true;
        start.fix();
        // this device made the account; the other one signs in fresh and takes it
        let mut a = Device::new(start.clone(), Kind::Back);
        let mut fresh = Save::default();
        fresh.online.token = start.online.token.clone();
        let mut b = Device::new(fresh, Kind::Avatar);
        let mut now = 0;
        for _ in 0..60 {
            a.second(now, &mut server, &mut dice, false, false);
            now += 1;
        }
        assert_eq!(a.sync.phase, Phase::Synced, "seed {seed}: the account is made");
        for _ in 0..30 {
            b.second(now, &mut server, &mut dice, false, false);
            now += 1;
        }
        assert_eq!(b.save.coins, start.coins, "seed {seed}: the second device took the account's progress");
        // both play for a while over a rough network
        for _ in 0..1500 {
            a.second(now, &mut server, &mut dice, true, true);
            b.second(now, &mut server, &mut dice, true, true);
            now += 1;
        }
        // then a calm network, and nothing new
        for _ in 0..300 {
            a.second(now, &mut server, &mut dice, false, false);
            b.second(now, &mut server, &mut dice, false, false);
            now += 1;
            if now % 60 == 0 {
                // (each looks at the account now and then, as at a launch)
                for d in [&mut a, &mut b] {
                    if d.online && !d.sync.busy() {
                        d.sync.refresh(&mut d.out);
                    }
                }
            }
        }
        let ctx = format!("seed {seed} ({} + {} matches)", a.matches, b.matches);
        assert!(a.sync.settled(&a.save) && b.sync.settled(&b.save), "{ctx}: both settled");
        let (pa, pb) = (progress(&a.save).unwrap(), progress(&b.save).unwrap());
        let differ: Vec<String> = pa.as_object().unwrap().iter().filter(|(k, v)| pb.get(k.as_str()) != Some(v)).map(|(k, v)| format!("{k}: {v} / {}", pb[k.as_str()])).collect();
        assert!(differ.is_empty(), "{ctx}: both devices hold the same progress: {differ:?}");
        let held = replace(&a.save, &server.cur.as_ref().unwrap().data).unwrap();
        assert_eq!(progress(&held), progress(&a.save), "{ctx}: the account holds it too");
        // every match, coin and item of both devices, once
        let s = &a.save;
        assert_eq!(s.stats.matches, start.stats.matches + a.matches + b.matches, "{ctx}: matches");
        assert_eq!(s.coins, start.coins + a.coins + b.coins, "{ctx}: coins");
        for it in a.bought.iter().chain(b.bought.iter()) {
            assert!(s.owns(*it), "{ctx}: {it:?} bought");
        }
        assert_eq!(s.stats.items_bought, start.stats.items_bought + (a.bought.len() + b.bought.len()) as u32, "{ctx}: purchases");
        merges += a.merges + b.merges;
        lost += a.lost + b.lost;
    }
    // (the rough network did its part)
    assert!(merges > 50 && lost > 10, "{merges} merges, {lost} answers lost");
}

/// Opening the account dialog connects, which makes a guest account and uploads a fresh
/// install's empty progress at once: signing in from there still has nothing to combine (no
/// "combine progress?" question for a new player), while a device that played has.
#[test]
fn a_fresh_install_whose_guest_account_synced_has_nothing_to_combine() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = Save::default();
    s.online.token = Some("f".repeat(32));
    sync.on_welcome(&mut out);
    sync.on_cloud(None, &mut s, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
    sync.on_saved(1, 1001, &mut s, &mut out);
    assert_eq!(s.cloud.rev, 1);
    assert!(!is_fresh(&s));
    assert!(nothing_to_combine(&s));
    assert!(!nothing_to_combine(&played()));
}

#[test]
fn the_account_s_progress_is_taken_only_as_the_game_made_it() {
    let mut theirs = synced_at(played(), 4);
    theirs.coins = 50;
    theirs.stats.matches += 5;
    let take = |data: String| {
        let mut sync = Sync::new();
        let mut out = vec![];
        let mut s = synced_at(played(), 4);
        s.stats.matches += 1;
        sync.on_cloud(Some(CloudSave { rev: 5, at: 2005, data }), &mut s, false, &mut out);
        (s, out, sync.phase)
    };
    let packed = |v: &Value, mark: &str| format!("{mark}{}", B64.encode(miniz_oxide::deflate::compress_to_vec(v.to_string().as_bytes(), 9)));
    // signed for this account: merged
    let (s, _, _) = take(cloud(5, &theirs).data);
    assert_eq!(s.stats.matches, 86);
    // signed for another account: nothing taken, this progress goes up in its place
    let mut other = theirs.clone();
    other.online.token = Some("b".repeat(32));
    other.coins = 999_999;
    let (s, out, _) = take(cloud(5, &other).data);
    assert_eq!((s.coins, s.stats.matches), (4321, 81));
    assert!(matches!(out.last(), Some(ClientMsg::CloudPut { base: 5, .. })));
    // the coins changed, the signature kept: not taken
    let mut v = unpack(&cloud(5, &theirs).data).unwrap();
    v["coins"] = 999_999.into();
    let (s, _, _) = take(packed(&v, CLOUD_SIGNED));
    assert_eq!(s.coins, 4321);
    // the signature taken off: not taken
    v.as_object_mut().unwrap().remove(SIGNED);
    let (s, _, _) = take(packed(&v, CLOUD_SIGNED));
    assert_eq!(s.coins, 4321);
    // stored before signatures (by a version without them, through a server that took such
    // uploads): it is taken
    let (s, _, _) = take(packed(&v, ""));
    assert!(s.coins > 4321);
    // a build from the sources takes only its own, and replaces nothing
    let mine = synced_at(played(), 4);
    assert!(read_remote(&mine, &cloud(5, &theirs).data, false).is_ok());
    assert_eq!(read_remote(&mine, &cloud(5, &other).data, false).err(), Some(Refused::NotThisBuild));
    assert_eq!(read_remote(&mine, &packed(&v, ""), false).err(), Some(Refused::NotThisBuild));
    assert_eq!(read_remote(&mine, &packed(&v, ""), true).err(), None);
}

#[test]
fn an_older_progress_of_this_device_sent_again_changes_nothing() {
    // the account (or a server that is not the game's) sends back an upload this device grew
    // from as a newer revision: it holds nothing new, and nothing is taken from it (not the
    // coins spent since, which it still had)
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = synced_at(played(), 3);
    s.coins += 100;
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(CloudSave { rev: 3, at: 1003, data: s.cloud.base.clone() }), &mut s, false, &mut out);
    let Some(ClientMsg::CloudPut { base: 3, data: first }) = out.pop() else { panic!("an upload") };
    sync.on_saved(4, 1004, &mut s, &mut out);
    assert_eq!(s.cloud.rev, 4);
    s.coins -= 400;
    s.stats.matches += 1;
    let before = (s.coins, s.stats.matches);
    let mut sync = Sync::new();
    sync.on_cloud(Some(CloudSave { rev: 9, at: 1009, data: first }), &mut s, false, &mut out);
    assert_eq!((s.coins, s.stats.matches), before);
    assert_eq!(s.cloud.rev, 9);
}
