//! Cloud save: the progress of the online account, kept on the server so that it follows the
//! player to another computer.
//!
//! The upload is the save file without what belongs to the device (settings, update checks,
//! this sync state and the account token), deflated and in base64; the server keeps it
//! opaque, with a revision number. A device uploads on top of the revision it last saw: when
//! someone else uploaded in between, the server answers with the newer save and the player
//! chooses which one to keep (unless only one side changed, which is settled without asking).
//!
//! The account becomes portable once it has a user name and a password (`SetLogin`).
//! Another device signs in with them (`Login`): it then plays with the account's token and
//! its progress. When that device had progress of its own, the player chooses which one to
//! keep; a fresh install simply takes the account's.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use escova_core::protocol::{CLOUD_MAX, ClientMsg, CloudSave};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::save::Save;

/// What this device knows of the cloud save (stored in the save file, never uploaded).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudMeta {
    /// The account's user name, when it has one (as the server last told it): the device is
    /// signed in to an account that other devices can use.
    pub login: Option<String>,
    /// Revision of the cloud save this progress matches (0: never synced).
    pub rev: u64,
    /// Fingerprint of the progress at that revision: when it differs, there is something to
    /// upload.
    pub hash: u64,
    /// When the matching revision was uploaded (unix seconds).
    pub at: u64,
}

/// Top-level save fields that stay on the device.
const LOCAL_FIELDS: [&str; 3] = ["settings", "updates", "cloud"];
/// Largest progress JSON accepted from the server (it inflates from at most `CLOUD_MAX`).
const MAX_JSON: usize = 1 << 20;

/// The progress part of the save as JSON (object keys sorted, so equal progress gives equal
/// text).
fn progress(save: &Save) -> Option<Value> {
    let mut v = serde_json::to_value(save).ok()?;
    let o = v.as_object_mut()?;
    for k in LOCAL_FIELDS {
        o.remove(k);
    }
    if let Some(online) = o.get_mut("online").and_then(Value::as_object_mut) {
        online.remove("token");
    }
    Some(v)
}

/// The fingerprint of a progress. The day's challenges are left out: they roll over at the
/// first start of each day, before the cloud is asked, and that alone must not count as a
/// change (it would set this device against the progress another one uploaded meanwhile).
/// Real progress on them always comes with something else that changed (a match played,
/// coins claimed), and the challenges travel with the progress all the same.
fn hash_of(v: &Value) -> u64 {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.remove("daily");
    }
    serde_json::to_string(&v).map_or(0, |j| fnv(j.as_bytes()))
}

/// FNV-1a: a stable fingerprint (std's hasher may change between Rust versions).
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// The progress to upload and its fingerprint. When it would not fit, the match history
/// (the least valuable part) is left out; None if it still does not fit.
pub fn pack(save: &Save) -> Option<(String, u64)> {
    let mut v = progress(save)?;
    let json = serde_json::to_string(&v).ok()?;
    let hash = hash_of(&v);
    let enc = |json: &str| B64.encode(miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 9));
    let mut data = enc(&json);
    if data.len() > CLOUD_MAX {
        v.as_object_mut()?.remove("history");
        data = enc(&serde_json::to_string(&v).ok()?);
    }
    (data.len() <= CLOUD_MAX).then_some((data, hash))
}

/// The fingerprint of the progress as it is now.
pub fn fingerprint(save: &Save) -> u64 {
    progress(save).map_or(0, |v| hash_of(&v))
}

/// Reads an uploaded progress.
fn unpack(data: &str) -> Option<Value> {
    let raw = B64.decode(data).ok()?;
    let json = miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, MAX_JSON).ok()?;
    let v: Value = serde_json::from_slice(&json).ok()?;
    v.is_object().then_some(v)
}

/// This device's save with its progress replaced by an uploaded one (settings, update
/// checks, sync state and token stay). None if the upload cannot be read.
pub fn merge(local: &Save, data: &str) -> Option<Save> {
    let mut v = unpack(data)?;
    let mine = serde_json::to_value(local).ok()?;
    let o = v.as_object_mut()?;
    for k in LOCAL_FIELDS {
        o.insert(k.to_string(), mine.get(k).cloned().unwrap_or(Value::Null));
    }
    // left out when it did not fit: keep this device's
    if !o.contains_key("history") {
        o.insert("history".into(), mine.get("history").cloned().unwrap_or(Value::Null));
    }
    if let Some(online) = o.get_mut("online").and_then(Value::as_object_mut) {
        online.insert("token".into(), serde_json::to_value(&local.online.token).ok()?);
    }
    // uploaded by a newer version, it may hold values this one does not know: they cost only
    // their own field, as when loading the save from disk
    let mut save: Save = serde_json::from_value(v.clone()).unwrap_or_else(|_| crate::save::salvage(v));
    save.fix();
    Some(save)
}

/// A few numbers to tell two progresses apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub level: u32,
    pub coins: i64,
    pub stars: u32,
    pub matches: u32,
    pub items: usize,
}

impl Summary {
    pub fn of(s: &Save) -> Summary {
        Summary { level: s.level, coins: s.coins, stars: s.journey.total_stars(), matches: s.stats.matches, items: s.owned.len() }
    }
}

/// A save that holds nothing worth keeping (a fresh install).
fn is_fresh(s: &Save) -> bool {
    // the tutorial, which every new player goes through, counts as a match but is no progress
    let tutorial = s.history.iter().filter(|h| h.mode == crate::progress::Mode::Tutorial.key()).count() as u32;
    s.cloud.rev == 0 && s.stats.matches <= tutorial && s.journey.total_stars() == 0 && s.level <= 1
}

/// Where the sync stands, for the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing asked yet on this connection.
    Idle,
    Checking,
    Uploading,
    Synced,
    /// Both sides changed: waiting for the player's choice.
    Conflict,
    /// The server could not read or write the save, or it does not fit.
    Failed,
}

/// Setting the account's user name and password, or signing in with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    Idle,
    Waiting,
    /// Wrong user name or password (or ones the server does not take).
    Bad,
    /// Another account has that user name.
    Taken,
    /// Too many tries for now.
    Limited,
    /// No answer (the connection dropped, or a server that knows no user names yet).
    Failed,
    Done,
}

/// How long a password message waits for its answer.
const AUTH_WAIT: f32 = 15.0;

/// Seconds between two uploads (the server allows one per 20 s per connection).
const PUT_SPACING: f32 = 21.0;
/// How often the progress is looked at for changes while connected.
const CHECK_EVERY: f32 = 60.0;
/// Wait before asking again for a save after the server said "too soon".
const GET_RETRY: f32 = 6.0;
/// How long an upload waits for its answer before it is sent again.
const SEND_WAIT: f32 = 45.0;
/// While offline with changes to upload, how often to connect for them.
const RECONNECT_EVERY: f32 = 600.0;

pub struct Sync {
    pub phase: Phase,
    /// Fingerprint of the upload in flight.
    sending: Option<u64>,
    /// An upload waiting for the spacing, on top of this revision.
    queued: Option<u64>,
    since_put: f32,
    check_in: f32,
    /// Countdown to asking again for the cloud's save.
    get_in: Option<f32>,
    /// Countdown to the next connection made just for the sync.
    connect_in: f32,
    /// Looked at the cloud since the game started (once at launch, even with nothing to
    /// upload, to pick up progress made elsewhere).
    looked: bool,
    /// A server answer kept until no match or search is on.
    held: Option<Option<CloudSave>>,
    /// The cloud's save when both sides changed (taken by the app, which asks the player).
    pub conflict: Option<CloudSave>,
    /// The progress was just replaced by the cloud's (the app reloads the screens).
    pub adopted: bool,
    /// The sync state in the save changed (to be written to disk).
    pub changed: bool,
    /// Setting the user name and password of this account.
    pub set_login: Auth,
    /// Signing in to an account with its user name and password.
    pub sign_in: Auth,
    /// How long a password message has been waiting for its answer.
    auth_wait: f32,
    /// A match is on the table (online or not): changes from the cloud wait.
    pub hold: bool,
    /// The player chose this device's progress over the cloud's revision: kept until that
    /// upload is stored, so a dropped connection does not ask again.
    keep_over: Option<u64>,
}

impl Sync {
    pub fn new() -> Sync {
        Sync {
            phase: Phase::Idle,
            sending: None,
            queued: None,
            since_put: PUT_SPACING,
            check_in: CHECK_EVERY,
            get_in: None,
            connect_in: 4.0,
            looked: false,
            held: None,
            conflict: None,
            adopted: false,
            changed: false,
            set_login: Auth::Idle,
            sign_in: Auth::Idle,
            auth_wait: 0.0,
            hold: false,
            keep_over: None,
        }
    }

    /// Signed in: ask for the cloud's save.
    pub fn on_welcome(&mut self, out: &mut Vec<ClientMsg>) {
        self.looked = true;
        self.sending = None;
        self.queued = None;
        self.since_put = PUT_SPACING;
        self.phase = Phase::Checking;
        out.push(ClientMsg::CloudGet);
    }

    /// The connection closed.
    pub fn on_closed(&mut self) {
        if matches!(self.phase, Phase::Checking | Phase::Uploading) {
            self.phase = Phase::Idle;
        }
        self.sending = None;
        self.queued = None;
        self.get_in = None;
        for a in [&mut self.set_login, &mut self.sign_in] {
            if *a == Auth::Waiting {
                *a = Auth::Failed;
            }
        }
    }

    /// The server refused a password message, or answered it with "too many tries". False
    /// when no such message was waiting for an answer.
    pub fn on_auth_error(&mut self, to: Auth) -> bool {
        let waiting = if self.sign_in == Auth::Waiting {
            &mut self.sign_in
        } else if self.set_login == Auth::Waiting {
            &mut self.set_login
        } else {
            return false;
        };
        *waiting = to;
        true
    }

    /// The cloud's save (an answer to `CloudGet`, or to an upload that came too late).
    /// `busy`: a match or a search is on, so the progress must not change under it.
    pub fn on_cloud(&mut self, remote: Option<CloudSave>, save: &mut Save, busy: bool, out: &mut Vec<ClientMsg>) {
        self.sending = None;
        if busy || self.hold {
            self.held = Some(remote);
            return;
        }
        self.settle(remote, save, out);
    }

    fn settle(&mut self, remote: Option<CloudSave>, save: &mut Save, out: &mut Vec<ClientMsg>) {
        let dirty = fingerprint(save) != save.cloud.hash;
        match remote {
            // nothing kept yet (an account signed in to before it ever synced): this progress
            // becomes the account's
            None => self.upload(0, save, out),
            Some(r) if r.rev == save.cloud.rev => {
                if dirty {
                    self.upload(r.rev, save, out);
                } else {
                    self.phase = Phase::Synced;
                }
            }
            Some(r) => {
                // the same progress on both sides (signing in again) is no choice either
                let same = || merge(save, &r.data).is_some_and(|m| fingerprint(&m) == fingerprint(save));
                if self.keep_over == Some(r.rev) && dirty && !is_fresh(save) {
                    // the choice made before the connection dropped
                    self.upload(r.rev, save, out);
                } else if !dirty || is_fresh(save) || same() {
                    self.adopt(r, save);
                } else {
                    self.phase = Phase::Conflict;
                    self.conflict = Some(r);
                }
            }
        }
    }

    /// Replaces the progress with the cloud's.
    pub fn adopt(&mut self, r: CloudSave, save: &mut Save) {
        match merge(save, &r.data) {
            Some(mut new) => {
                new.cloud.rev = r.rev;
                new.cloud.at = r.at;
                new.cloud.hash = fingerprint(&new);
                *save = new;
                self.adopted = true;
                self.changed = true;
                self.phase = Phase::Synced;
            }
            None => self.phase = Phase::Failed,
        }
    }

    /// The player kept this device's progress over the cloud's revision `over`.
    pub fn keep_local(&mut self, over: u64, save: &mut Save, out: &mut Vec<ClientMsg>) {
        self.keep_over = Some(over);
        self.upload(over, save, out);
    }

    /// Signed out: a choice made for the account no longer stands.
    pub fn forget_choice(&mut self) {
        self.keep_over = None;
    }

    /// The same choice made while offline: it is sent once the cloud's save is looked at again.
    pub fn keep_local_later(&mut self, over: u64) {
        self.keep_over = Some(over);
        self.phase = Phase::Idle;
    }

    fn upload(&mut self, base: u64, save: &Save, out: &mut Vec<ClientMsg>) {
        if self.since_put < PUT_SPACING {
            self.queued = Some(base);
            self.phase = Phase::Uploading;
            return;
        }
        match pack(save) {
            Some((data, hash)) => {
                self.queued = None;
                self.sending = Some(hash);
                self.since_put = 0.0;
                self.phase = Phase::Uploading;
                out.push(ClientMsg::CloudPut { base, data });
            }
            None => self.phase = Phase::Failed,
        }
    }

    /// The upload was stored as revision `rev`.
    pub fn on_saved(&mut self, rev: u64, at: u64, save: &mut Save) {
        self.keep_over = None;
        if let Some(hash) = self.sending.take() {
            save.cloud.hash = hash;
        }
        save.cloud.rev = rev;
        save.cloud.at = at;
        self.phase = Phase::Synced;
        self.changed = true;
    }

    /// The server could not read or keep the save.
    pub fn on_unavailable(&mut self) {
        self.phase = Phase::Failed;
        self.sending = None;
    }

    /// The server turned a request down as too soon. True when it was a cloud request
    /// (tried again a little later).
    pub fn on_rate_limited(&mut self, save: &Save) -> bool {
        if self.sending.take().is_some() {
            self.since_put = 0.0;
            self.queued = Some(save.cloud.rev);
            true
        } else if self.phase == Phase::Checking {
            self.get_in = Some(GET_RETRY);
            true
        } else {
            false
        }
    }

    /// Per frame. `online`: signed in; `busy`: a match or search is on.
    pub fn tick(&mut self, dt: f32, save: &mut Save, online: bool, busy: bool, out: &mut Vec<ClientMsg>) {
        self.since_put += dt;
        // (counted once connected: waking the server may take a minute)
        if (self.set_login == Auth::Waiting || self.sign_in == Auth::Waiting) && online {
            self.auth_wait += dt;
            if self.auth_wait >= AUTH_WAIT {
                self.on_auth_error(Auth::Failed);
            }
        } else {
            self.auth_wait = 0.0;
        }
        if !online {
            return;
        }
        if !busy && !self.hold && let Some(remote) = self.held.take() {
            self.settle(remote, save, out);
        }
        if let Some(t) = self.get_in.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.get_in = None;
                out.push(ClientMsg::CloudGet);
            }
        }
        if self.sending.is_some() && self.since_put >= SEND_WAIT {
            // no answer to the upload (its "too soon" may have been taken for a sign-in's):
            // send it again
            self.sending = None;
            self.queued = Some(self.keep_over.unwrap_or(save.cloud.rev));
        }
        if let Some(base) = self.queued
            && self.since_put >= PUT_SPACING
        {
            self.upload(base, save, out);
        }
        self.check_in -= dt;
        if self.check_in <= 0.0 {
            self.check_in = CHECK_EVERY;
            // (after a failure too: the server may keep it now)
            if matches!(self.phase, Phase::Synced | Phase::Failed) && save.cloud.rev > 0 && fingerprint(save) != save.cloud.hash {
                self.upload(save.cloud.rev, save, out);
            }
        }
    }

    /// Per frame while not connected: true when it is time to connect for the sync (players
    /// with an account): soon after launch, then every few minutes while there
    /// are changes to upload.
    pub fn wants_connection(&mut self, dt: f32, save: &Save) -> bool {
        self.connect_in -= dt;
        if self.connect_in > 0.0 {
            return false;
        }
        self.connect_in = RECONNECT_EVERY;
        save.online.token.is_some()
            && (!self.looked || save.cloud.rev == 0 || fingerprint(save) != save.cloud.hash)
    }

    /// Asks again now (the player pressed "sync").
    pub fn refresh(&mut self, out: &mut Vec<ClientMsg>) {
        if !matches!(self.phase, Phase::Checking | Phase::Uploading | Phase::Conflict) && self.held.is_none() {
            self.phase = Phase::Checking;
            out.push(ClientMsg::CloudGet);
        }
    }

    /// Signed in with a user name and a password: the next sign-in uses `token`. A fresh
    /// install then takes the account's progress; a device with progress of its own asks which
    /// one to keep (see [`Sync::settle`]).
    pub fn on_linked(&mut self, token: String, save: &mut Save) {
        self.sign_in = Auth::Done;
        if save.online.token.as_deref() == Some(token.as_str()) {
            // signed in to the account this device already plays with: nothing to take
            return;
        }
        save.online.token = Some(token);
        save.cloud = CloudMeta::default();
        self.keep_over = None;
        self.changed = true;
        self.phase = Phase::Idle;
    }

    /// Whether everything this device has is in the account: nothing waiting to be sent, no
    /// choice pending. Signing out is safe only then.
    pub fn settled(&self, save: &Save) -> bool {
        self.phase == Phase::Synced && self.held.is_none() && self.queued.is_none() && save.cloud.rev > 0 && fingerprint(save) == save.cloud.hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Item;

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
        CloudSave { rev, at: 1000 + rev, data: pack(s).unwrap().0 }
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
        assert!(sync.adopted && out.is_empty());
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
        assert!(sync.on_rate_limited(&s));
        sync.tick(GET_RETRY + 0.1, &mut s, true, false, &mut out);
        assert_eq!(out, vec![ClientMsg::CloudGet]);
        // an upload turned down goes again after the spacing
        sync.on_cloud(None, &mut s, false, &mut out);
        out.clear();
        assert!(sync.on_rate_limited(&s));
        sync.tick(1.0, &mut s, true, false, &mut out);
        assert!(out.is_empty());
        sync.tick(PUT_SPACING, &mut s, true, false, &mut out);
        assert!(matches!(out.pop(), Some(ClientMsg::CloudPut { base: 0, .. })));
        // not ours
        sync.on_saved(1, 5, &mut s);
        assert!(!sync.on_rate_limited(&s));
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
        assert!(sync.adopted && sync.settled(&fresh));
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
}
