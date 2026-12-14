//! The cloud save sync: the state machine against a server kept in memory, and the
//! progress of two devices of the same account.

use super::*;
use crate::data::{Item, Kind};

fn played() -> Save {
    let mut s = Save { coins: 4321, level: 17, ..Default::default() };
    s.stats.matches = 80;
    s.online.token = Some("a".repeat(32));
    s.settings.music = 0.25;
    s
}

#[test]
fn password_answers_go_to_the_message_that_waits() {
    let mut save = Save::default();
    let mut sync = Sync::new();
    // nothing was asked: an error is not about a password
    assert!(!sync.on_auth_error(Auth::Bad));
    sync.set_login = Auth::Waiting;
    assert!(sync.on_auth_error(Auth::Taken));
    assert_eq!((sync.set_login, sync.sign_in), (Auth::Taken, Auth::Idle));
    // signing in takes the account's token
    sync.sign_in = Auth::Waiting;
    sync.on_linked("0123456789abcdef0123456789abcdef".into(), &mut save);
    assert_eq!(sync.sign_in, Auth::Done);
    assert_eq!(save.online.token.as_deref(), Some("0123456789abcdef0123456789abcdef"));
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
fn pack_and_merge_keep_device_fields() {
    let src = played();
    let (data, hash) = pack(&src).unwrap();
    assert_eq!(hash, fingerprint(&src));
    let mut here = Save::default();
    here.settings.music = 0.9;
    here.online.token = Some("b".repeat(32));
    here.cloud.rev = 3;
    let got = merge(&here, &data).unwrap();
    assert_eq!((got.coins, got.level, got.stats.matches), (4321, 17, 80));
    assert_eq!(got.settings.music, 0.9);
    assert_eq!(got.online.token, here.online.token);
    assert_eq!(got.cloud.rev, 3);
    // settings and the token are not part of the fingerprint
    let mut other = src.clone();
    other.settings.music = 0.5;
    other.online.token = None;
    other.cloud.rev = 9;
    assert_eq!(fingerprint(&other), hash);
    other.coins += 1;
    assert_ne!(fingerprint(&other), hash);
    assert!(merge(&here, "not base64!").is_none());
    assert!(merge(&here, &B64.encode(b"garbage")).is_none());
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
    let (data, _) = pack(&s).unwrap();
    assert!(data.len() <= CLOUD_MAX, "{}", data.len());
}

fn cloud(rev: u64, s: &Save) -> CloudSave {
    CloudSave { rev, at: 1000 + rev, data: pack(s).unwrap().0, fmt: CLOUD_FORMAT }
}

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
    sync.on_saved(1, 1001, &mut s);
    assert_eq!((s.cloud.rev, s.cloud.hash), (1, fingerprint(&s)));

    // unchanged on both sides: nothing to do
    sync.on_cloud(Some(cloud(1, &s)), &mut s, false, &mut out);
    assert!(out.is_empty());
    assert_eq!(sync.phase, Phase::Synced);

    // only the cloud changed: take it
    let mut newer = s.clone();
    newer.coins = 9999;
    sync.on_cloud(Some(cloud(2, &newer)), &mut s, false, &mut out);
    assert!(sync.landed.is_some() && out.is_empty());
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
fn sync_asks_when_both_changed_and_holds_during_a_match() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    s.cloud.rev = 4;
    s.cloud.hash = fingerprint(&s);
    s.coins += 1;
    let mut theirs = played();
    theirs.level = 30;
    // during a match the answer waits
    sync.on_cloud(Some(cloud(5, &theirs)), &mut s, true, &mut out);
    assert_eq!(sync.conflict, None);
    sync.tick(0.1, &mut s, true, false, &mut out);
    assert_eq!(sync.phase, Phase::Conflict);
    let r = sync.conflict.take().unwrap();
    sync.keep_local(r.rev, &mut s, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 5, .. })));
    assert_eq!(s.level, 17);

    // a fresh install takes the cloud's progress without asking
    let mut fresh = Save::default();
    sync.on_cloud(Some(cloud(5, &theirs)), &mut fresh, false, &mut out);
    assert_eq!(fresh.level, 30);
}

#[test]
fn keeping_this_device_survives_a_dropped_connection() {
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    s.cloud.rev = 4;
    s.cloud.hash = fingerprint(&s);
    s.coins += 1;
    let mut theirs = played();
    theirs.level = 30;
    // chosen while offline: nothing goes out, and the next look at the cloud uploads
    sync.keep_local_later(5);
    sync.on_closed();
    sync.on_welcome(&mut out);
    out.clear();
    sync.on_cloud(Some(cloud(5, &theirs)), &mut s, false, &mut out);
    assert_eq!(sync.conflict, None);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 5, .. })));
    assert_eq!(s.level, 17);
    // stored: the choice is spent
    sync.on_saved(6, 0, &mut s);
    assert_eq!(sync.keep_over, None);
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
    sync.on_cloud(None, &mut s, false, &mut out);
    out.clear();
    assert!(sync.on_rate_limited());
    sync.tick(1.0, &mut s, true, false, &mut out);
    assert!(out.is_empty());
    sync.tick(PUT_SPACING_SLOW, &mut s, true, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
    // not ours
    sync.on_saved(1, 5, &mut s);
    assert!(!sync.on_rate_limited());
}

#[test]
fn signing_in_asks_which_progress_to_keep() {
    let mut theirs = played();
    theirs.coins = 1;
    // a device with progress of its own: the player chooses
    let mut sync = Sync::new();
    let mut out = vec![];
    let mut s = played();
    sync.on_linked("c".repeat(32), &mut s);
    assert_eq!(s.online.token.as_deref(), Some(&*"c".repeat(32)));
    sync.on_welcome(&mut out);
    sync.on_cloud(Some(cloud(7, &theirs)), &mut s, false, &mut out);
    assert_eq!(sync.phase, Phase::Conflict);
    assert_eq!(s.coins, 4321, "nothing is replaced before the choice");
    assert!(!sync.settled(&s));
    // a fresh install takes the account's progress
    let mut sync = Sync::new();
    let mut fresh = Save::default();
    sync.on_linked("c".repeat(32), &mut fresh);
    sync.on_cloud(Some(cloud(7, &theirs)), &mut fresh, false, &mut out);
    assert_eq!((fresh.coins, fresh.cloud.rev), (1, 7));
    assert!(sync.landed.is_some() && sync.settled(&fresh));
    // the same progress as the account's: nothing to choose
    let mut sync = Sync::new();
    let mut same = theirs.clone();
    sync.on_linked("d".repeat(32), &mut same);
    sync.on_cloud(Some(cloud(3, &theirs)), &mut same, false, &mut out);
    assert_eq!((sync.phase, same.cloud.rev), (Phase::Synced, 3));
    // an account that never synced takes this device's progress
    let mut sync = Sync::new();
    let mut mine = played();
    out.clear();
    sync.on_linked("e".repeat(32), &mut mine);
    sync.on_cloud(None, &mut mine, false, &mut out);
    assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
}

// ───────────────────────── two devices, one account ─────────────────────────

/// The server, in memory: the account's cloud save.
#[derive(Default)]
struct Server {
    save: Option<CloudSave>,
    clock: u64,
    /// The next upload is kept, but its answer is lost (a dropped connection).
    lose_answer: bool,
    /// The next upload never arrives.
    lose_upload: bool,
}

impl Server {
    fn rev(&self) -> u64 {
        self.save.as_ref().map_or(0, |s| s.rev)
    }

    /// The progress stored now.
    fn progress(&self) -> Value {
        unpack(&self.save.as_ref().unwrap().data).unwrap()
    }

    /// What another game (a newer version, say) uploads: the stored progress changed by `f`.
    fn upload_from_elsewhere(&mut self, f: impl FnOnce(&mut Value)) {
        let mut v = self.progress();
        f(&mut v);
        self.clock += 1;
        self.save = Some(CloudSave { rev: self.rev() + 1, at: self.clock, data: encode(&v).unwrap(), fmt: CLOUD_FORMAT });
    }
}

/// A game signed in to the account.
struct Device {
    save: Save,
    sync: Sync,
}

impl Device {
    fn new(mut save: Save) -> Device {
        save.online.token = Some("f".repeat(32));
        save.cloud.login = Some("vera".into());
        Device { save, sync: Sync::new() }
    }

    /// Connects: the sign-in, and everything the sync says until it is quiet.
    fn connect(&mut self, srv: &mut Server) {
        let mut out = vec![];
        self.sync.on_welcome(&mut out);
        self.run(srv, out);
    }

    /// The player came back to this device.
    fn wake(&mut self, srv: &mut Server) {
        let mut out = vec![];
        self.sync.wake(&mut out, true);
        self.run(srv, out);
    }

    /// Plays on for a while: the sync sends what changed.
    fn idle(&mut self, srv: &mut Server) {
        self.run(srv, vec![]);
    }

    /// The connection drops (or the game closes).
    fn close(&mut self) {
        self.sync.on_closed();
    }

    /// The game starts again on this device from what it wrote to disk.
    fn restart(&mut self) {
        let text = serde_json::to_string(&self.save).unwrap();
        self.save = serde_json::from_str(&text).unwrap();
        self.sync = Sync::new();
    }

    fn run(&mut self, srv: &mut Server, mut out: Vec<ClientMsg>) {
        for _ in 0..100 {
            if out.is_empty() {
                // a while later
                self.sync.tick(PUT_SPACING_SLOW, &mut self.save, true, false, &mut out);
                if out.is_empty() {
                    return;
                }
            }
            for m in std::mem::take(&mut out) {
                match m {
                    ClientMsg::CloudGet => self.sync.on_cloud(srv.save.clone(), &mut self.save, false, &mut out),
                    ClientMsg::CloudPut { base, data, fmt } => {
                        assert_eq!(fmt, CLOUD_FORMAT);
                        if std::mem::take(&mut srv.lose_upload) {
                            self.close();
                            return;
                        }
                        if srv.rev() != base {
                            self.sync.on_cloud(srv.save.clone(), &mut self.save, false, &mut out);
                            continue;
                        }
                        srv.clock += 1;
                        srv.save = Some(CloudSave { rev: base + 1, at: srv.clock, data, fmt });
                        if std::mem::take(&mut srv.lose_answer) {
                            self.close();
                            return;
                        }
                        self.sync.on_saved(base + 1, srv.clock, &mut self.save);
                    }
                    other => panic!("unexpected {other:?}"),
                }
            }
        }
        panic!("the sync does not settle");
    }
}

/// A piece of `kind` sold in the shop.
fn for_sale(kind: Kind, skip: usize) -> Item {
    Item::all().into_iter().filter(|it| it.kind == kind && it.source() == crate::data::Source::Shop).nth(skip).unwrap()
}

/// Two devices that start from the same progress.
fn pair(srv: &mut Server) -> (Device, Device) {
    let mut pc = Device::new(played());
    pc.save.coins = 6000;
    pc.connect(srv);
    assert_eq!(srv.rev(), 1);
    let mut phone = Device::new(Save::default());
    phone.connect(srv);
    assert_eq!(phone.sync.landed, Some(Landed::Taken));
    phone.sync.landed = None;
    assert_eq!((phone.save.coins, phone.save.level), (6000, 17));
    (pc, phone)
}

#[test]
fn a_deck_bought_on_a_newer_version_survives_an_older_one() {
    // the player's own story: a deck bought for 4000 on the computer, with a version that
    // has it, then the phone, with a version that does not know it yet
    let mut srv = Server::default();
    let (_pc, mut phone) = pair(&mut srv);
    let unknown = serde_json::json!({ "kind": "Deck", "id": 999 });
    srv.upload_from_elsewhere(|v| {
        v["coins"] = Value::from(v["coins"].as_i64().unwrap() - 4000);
        v["owned"].as_array_mut().unwrap().push(unknown.clone());
        v["profile"]["deck"] = Value::from(999);
    });
    phone.wake(&mut srv);
    assert_eq!(phone.sync.landed, Some(Landed::Merged));
    // the phone shows what it can (its own deck in play), and loses nothing in the cloud
    assert_eq!((phone.save.coins, phone.save.profile.deck), (2000, 0));
    assert_eq!(srv.rev(), 2, "nothing to upload: the phone added nothing");
    // a match won on the phone
    phone.save.coins += 30;
    phone.save.stats.matches += 1;
    phone.idle(&mut srv);
    assert_eq!(srv.rev(), 3);
    let v = srv.progress();
    assert_eq!(v["coins"], 2030);
    assert!(v["owned"].as_array().unwrap().contains(&unknown), "the deck the phone does not know is still owned");
    assert_eq!(v["profile"]["deck"], 999, "and still the one in play");
    // the player picks another deck on the phone: that choice goes up, the deck stays
    let other = for_sale(Kind::Deck, 0);
    phone.save.owned.insert(other);
    phone.save.profile.deck = other.id;
    phone.idle(&mut srv);
    let v = srv.progress();
    assert_eq!(v["profile"]["deck"], other.id);
    assert!(v["owned"].as_array().unwrap().contains(&unknown));
}

#[test]
fn progress_made_on_both_devices_adds_up() {
    let mut srv = Server::default();
    let (mut pc, mut phone) = pair(&mut srv);
    let start = pc.save.clone();
    // offline on both: a deck bought and a match won on the computer...
    let deck = for_sale(Kind::Deck, 0);
    let price = pc.save.price_of(deck, 0).unwrap();
    assert!(pc.save.buy(deck, 0));
    pc.save.add_coins(20);
    pc.save.stats.matches += 1;
    pc.save.journey.stars[0] = 3;
    // ...two matches and an avatar on the phone
    let avatar = for_sale(Kind::Avatar, 0);
    phone.save.add_coins(50);
    phone.save.stats.matches += 2;
    phone.save.owned.insert(avatar);
    phone.save.journey.stars[1] = 2;
    pc.connect(&mut srv);
    assert_eq!(srv.rev(), 2);
    phone.connect(&mut srv);
    assert_eq!(phone.sync.landed, Some(Landed::Merged));
    assert_eq!(srv.rev(), 3);
    let want_coins = start.coins - price + 20 + 50;
    assert_eq!(phone.save.coins, want_coins);
    assert_eq!(phone.save.stats.matches, start.stats.matches + 3);
    assert!(phone.save.owns(deck) && phone.save.owns(avatar));
    assert_eq!(&phone.save.journey.stars[..2], &[3, 2]);
    // back on the computer: the same progress
    pc.wake(&mut srv);
    assert_eq!(pc.sync.landed, Some(Landed::Merged));
    assert_eq!(srv.rev(), 3, "nothing more to upload");
    assert_eq!(fingerprint(&pc.save), fingerprint(&phone.save));
    assert!(pc.save.owns(deck) && pc.save.owns(avatar));
    assert_eq!(pc.save.coins, want_coins);
    assert!(pc.sync.settled(&pc.save) && phone.sync.settled(&phone.save));
}

#[test]
fn an_upload_whose_answer_was_lost_counts_once() {
    let mut srv = Server::default();
    let (mut pc, mut phone) = pair(&mut srv);
    let coins = pc.save.coins;
    // kept by the server, but the game closed before the answer came
    pc.save.add_coins(100);
    srv.lose_answer = true;
    pc.idle(&mut srv);
    assert_eq!(srv.rev(), 2);
    pc.restart();
    pc.connect(&mut srv);
    assert_eq!(pc.save.coins, coins + 100);
    assert_eq!((srv.rev(), pc.save.cloud.rev), (2, 2));
    assert!(pc.sync.settled(&pc.save));
    // the same, with another device uploading on top of it before this one comes back
    pc.save.add_coins(100);
    srv.lose_answer = true;
    pc.idle(&mut srv);
    phone.connect(&mut srv);
    phone.save.add_coins(7);
    phone.idle(&mut srv);
    assert_eq!(srv.progress()["coins"], coins + 207);
    pc.restart();
    pc.connect(&mut srv);
    assert_eq!(pc.save.coins, coins + 207);
}

#[test]
fn an_upload_that_never_arrived_is_merged_again() {
    let mut srv = Server::default();
    let (mut pc, mut phone) = pair(&mut srv);
    let coins = pc.save.coins;
    pc.save.add_coins(100);
    srv.lose_upload = true;
    pc.idle(&mut srv);
    assert_eq!(srv.rev(), 1);
    phone.save.add_coins(50);
    phone.idle(&mut srv);
    pc.restart();
    pc.connect(&mut srv);
    assert_eq!(pc.save.coins, coins + 150);
    assert_eq!(srv.progress()["coins"], coins + 150);
}

#[test]
fn pieces_an_older_version_dropped_come_back() {
    // a computer that synced before the base was kept still owns a deck that an older
    // phone's upload lost: it is put back in the account
    let mut srv = Server::default();
    let (mut pc, _phone) = pair(&mut srv);
    let deck = for_sale(Kind::Deck, 1);
    pc.save.owned.insert(deck);
    pc.save.cloud.base = None;
    pc.save.cloud.sent = None;
    pc.save.cloud.hash = fingerprint(&pc.save);
    srv.upload_from_elsewhere(|v| {
        v["coins"] = Value::from(10);
    });
    pc.restart();
    pc.connect(&mut srv);
    assert_eq!(pc.save.coins, 10);
    assert!(pc.save.owns(deck));
    assert!(srv.progress()["owned"].as_array().unwrap().contains(&serde_json::to_value(deck).unwrap()));
}

#[test]
fn closing_sends_what_changed_at_once() {
    let mut srv = Server::default();
    let (mut pc, _phone) = pair(&mut srv);
    pc.save.add_coins(5);
    let mut out = vec![];
    // right after another upload: no waiting for the spacing
    pc.sync.since_put = 0.0;
    assert!(pc.sync.flush(&mut pc.save, &mut out));
    assert!(matches!(out.as_slice(), [ClientMsg::CloudPut { base: 1, .. }]));
    assert!(pc.sync.flushing());
}
