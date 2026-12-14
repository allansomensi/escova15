//! Cloud save: the progress of the online account, kept on the server so that it follows the
//! player from one device to another.
//!
//! The upload is the save file without what belongs to the device (settings, update checks,
//! this sync state and the account token), deflated and in base64; the server keeps it
//! opaque, with a revision number. A device uploads on top of the revision it last saw, and
//! keeps that revision's save (the *base*). When another device uploaded in between, the
//! server answers with the newer save and the two are put together against the base (see
//! [`merge`]): coins, matches and XP earned on each side add up, pieces bought or won on
//! either side are kept, and the better of each record stays. Nobody is asked anything and
//! nothing is lost.
//!
//! Changes are sent a couple of seconds after they are made, and before the game closes or a
//! phone puts it away; the account's save is looked at when the game starts and whenever the
//! player comes back to it, so picking up another device finds the progress already there.
//!
//! What a version does not know (a deck added later, a field of a newer save) is never
//! dropped: it is carried from the base into every upload, so an older version cannot take
//! away what a newer one bought. (Versions from before this could: the server no longer
//! takes their uploads once a save went through this one, see [`CLOUD_FORMAT`].)
//!
//! The account becomes portable once it has a user name and a password (`SetLogin`).
//! Another device signs in with them (`Login`): it then plays with the account's token and
//! its progress. A fresh install simply takes the account's progress; a device that had
//! progress of its own and no common past with the account asks which one to keep (the
//! pieces owned on either side are kept whichever is chosen).

mod merge;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use escova_core::protocol::{CLOUD_FORMAT, CLOUD_MAX, ClientMsg, CloudSave};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::save::{SAVE_VERSION, Save};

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
    /// That revision's save as the server keeps it: the common past that this device's
    /// changes and another device's are merged against.
    pub base: Option<String>,
    /// This device's mark in the uploads (random, made at the first upload).
    pub device: u64,
    /// Uploads this device made (each one carries its number: see [`UPLOADS`]).
    pub seq: u64,
    /// The last upload, until the server says it kept it. If that answer never comes (the
    /// connection dropped, the game closed), the cloud's save tells by its marks whether it
    /// holds this upload, which is then the common past.
    pub sent: Option<Sent>,
}

/// An upload of this device not yet known to be kept.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sent {
    pub data: String,
    /// Fingerprint of the progress it was made from.
    pub hash: u64,
    /// Its number among this device's uploads.
    pub seq: u64,
}

/// The key of the uploaded progress that marks, for each device, the number of its last
/// upload that the progress holds (a device's own uploads are told apart from another's:
/// counted once, never twice).
const UPLOADS: &str = "uploads";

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
/// change. Real progress on them always comes with something else that changed (a match
/// played, coins claimed), and the challenges travel with the progress all the same.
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

/// The fingerprint of the progress as it is now.
pub fn fingerprint(save: &Save) -> u64 {
    progress(save).map_or(0, |v| hash_of(&v))
}

/// The progress to upload: this device's, with what the base holds that this version cannot
/// (pieces, fields and values of a newer version) carried over untouched.
fn prepared(save: &Save) -> Option<Value> {
    let mine = progress(save)?;
    let Some(raw) = save.cloud.base.as_deref().and_then(unpack) else { return Some(mine) };
    // a save written by an older version holds nothing this one does not know (and its
    // numbers are from before this version's changes to them)
    if raw.get("version").and_then(Value::as_u64).unwrap_or(0) < u64::from(SAVE_VERSION) {
        return Some(mine);
    }
    // the base as this version reads it: what differs from the base itself is what it
    // could not keep
    let known = progress(&merge_value(save, raw.clone())?)?;
    if known == raw {
        return Some(mine);
    }
    Some(merge::merge3(&known, &mine, &raw))
}

/// A progress as uploaded: deflated, in base64. When it would not fit, the match history (the
/// least valuable part) is left out; None if it still does not fit.
fn encode(v: &Value) -> Option<String> {
    let enc = |v: &Value| serde_json::to_string(v).ok().map(|json| B64.encode(miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 9)));
    let mut data = enc(v)?;
    if data.len() > CLOUD_MAX {
        let mut v = v.clone();
        v.as_object_mut()?.remove("history");
        data = enc(&v)?;
    }
    (data.len() <= CLOUD_MAX).then_some(data)
}

/// The progress to upload and its fingerprint.
pub fn pack(save: &Save) -> Option<(String, u64)> {
    Some((encode(&prepared(save)?)?, fingerprint(save)))
}

/// The number of `device`'s last upload that a progress holds (0: none).
fn seen(v: &Value, device: u64) -> u64 {
    v.get(UPLOADS).and_then(|m| m.get(device_key(device))).and_then(Value::as_u64).unwrap_or(0)
}

fn device_key(device: u64) -> String {
    format!("{device:016x}")
}

/// Marks a progress as holding upload `seq` of `device`, and every upload the base held.
fn stamp(v: &mut Value, base: Option<&Value>, device: u64, seq: u64) {
    let Some(o) = v.as_object_mut() else { return };
    let mut marks = match o.remove(UPLOADS) {
        Some(Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    if let Some(Value::Object(b)) = base.and_then(|b| b.get(UPLOADS)) {
        for (k, n) in b {
            let n = n.as_u64().unwrap_or(0);
            if marks.get(k).and_then(Value::as_u64).unwrap_or(0) < n {
                marks.insert(k.clone(), Value::from(n));
            }
        }
    }
    marks.insert(device_key(device), Value::from(seq));
    o.insert(UPLOADS.into(), Value::Object(marks));
}

/// A mark for this device, different from every other one's.
fn new_device() -> u64 {
    use std::hash::BuildHasher;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    // (std's hasher state is seeded at random)
    std::collections::hash_map::RandomState::new().hash_one((nanos, std::process::id())).max(1)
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
    merge_value(local, unpack(data)?)
}

fn merge_value(local: &Save, mut v: Value) -> Option<Save> {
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
    // their own field here, as when loading the save from disk (and the base keeps them)
    let mut save: Save = serde_json::from_value(v.clone()).unwrap_or_else(|_| crate::save::salvage(v));
    save.fix();
    Some(save)
}

/// Adds to `save` the pieces owned in an uploaded progress (marked as new to look at).
pub fn keep_items(save: &mut Save, data: &str) {
    if let Some(theirs) = merge(save, data) {
        for it in theirs.owned {
            if save.owned.insert(it) {
                save.fresh.insert(it);
            }
        }
    }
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

/// The Cup and the Arena under way, to tell whether a paused match still belongs to them.
fn tournaments(s: &Save) -> Option<String> {
    serde_json::to_string(&(&s.tour.cup, &s.tour.arena)).ok()
}

/// Where the sync stands, for the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing asked yet on this connection.
    Idle,
    Checking,
    Uploading,
    Synced,
    /// No common past and both sides have progress: waiting for the player's choice.
    Conflict,
    /// The server could not read or write the save, or it does not fit.
    Failed,
}

/// How the progress on this device changed with the account's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Replaced by the account's (a fresh install, or the player's choice).
    Taken,
    /// Put together with what another device did.
    Merged,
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

/// Seconds between two uploads.
const PUT_SPACING: f32 = 3.0;
/// The same, once the server turned an upload down as too soon (older servers take one
/// every 20 s).
const PUT_SPACING_SLOW: f32 = 21.0;
/// How often the progress is looked at for changes: often for an account that other devices
/// can use (a change is on its way a moment after it is made), seldom for one that lives on
/// this device only (the upload is a backup).
const CHECK_SHARED: f32 = 2.0;
const CHECK_ALONE: f32 = 60.0;
/// Wait before asking again for a save after the server said "too soon".
const GET_RETRY: f32 = 6.0;
/// How long an upload waits for its answer before it is sent again.
const SEND_WAIT: f32 = 45.0;
/// After the server could not keep the save, wait before trying again.
const FAIL_RETRY: f32 = 60.0;
/// While offline with changes to upload, how often to connect for them.
const RECONNECT_SHARED: f32 = 60.0;
const RECONNECT_ALONE: f32 = 600.0;

pub struct Sync {
    pub phase: Phase,
    /// An upload on its way, on top of this revision (what it holds: `CloudMeta::sent`).
    sending: Option<u64>,
    /// An upload waiting for the spacing, on top of this revision.
    queued: Option<u64>,
    since_put: f32,
    /// Seconds between two uploads on this connection.
    put_gap: f32,
    check_in: f32,
    /// The progress differs from the revision it matches (as last looked at).
    dirty: bool,
    /// Countdown to trying again after a failure.
    fail_in: f32,
    /// Countdown to asking again for the cloud's save.
    get_in: Option<f32>,
    /// Countdown to the next connection made just for the sync.
    connect_in: f32,
    /// Looked at the cloud since the game started (once at launch, even with nothing to
    /// upload, to pick up progress made elsewhere).
    looked: bool,
    /// The player came back to this device: look at the cloud again.
    wake: bool,
    /// A server answer kept until no match or search is on.
    held: Option<Option<CloudSave>>,
    /// The cloud's save when the player must choose (taken by the app, which asks).
    pub conflict: Option<CloudSave>,
    /// The progress just changed with the cloud's (the app reloads the screens).
    pub landed: Option<Landed>,
    /// The Cup or Arena under way changed with it: a paused match no longer belongs to it.
    pub drop_paused: bool,
    /// The sync state in the save changed (to be written to disk).
    pub changed: bool,
    /// An upload just went out: the save says so on disk at once (should the game end before
    /// the answer, the next start must know what it sent).
    pub write_now: bool,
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
            put_gap: PUT_SPACING,
            check_in: 0.0,
            dirty: false,
            fail_in: 0.0,
            get_in: None,
            connect_in: 4.0,
            looked: false,
            wake: false,
            held: None,
            conflict: None,
            landed: None,
            drop_paused: false,
            changed: false,
            write_now: false,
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
        self.wake = false;
        self.sending = None;
        self.queued = None;
        self.since_put = PUT_SPACING;
        self.put_gap = PUT_SPACING;
        self.get_in = None;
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

    fn recheck(&mut self, save: &Save) {
        self.dirty = fingerprint(save) != save.cloud.hash;
    }

    fn settle(&mut self, remote: Option<CloudSave>, save: &mut Save, out: &mut Vec<ClientMsg>) {
        // an upload whose answer never came: when the cloud holds it, it is the common past
        // (what it held must not be counted again as if another device had done it)
        let mine = remote.as_ref().and_then(|r| unpack(&r.data)).map_or(0, |v| seen(&v, save.cloud.device));
        if let Some(sent) = save.cloud.sent.take() {
            self.changed = true;
            if let Some(r) = &remote
                && r.rev != save.cloud.rev
                && mine >= sent.seq
            {
                save.cloud.base = Some(sent.data);
                save.cloud.hash = sent.hash;
            }
        }
        save.cloud.seq = save.cloud.seq.max(mine);
        self.recheck(save);
        match remote {
            // nothing kept yet (an account signed in to before it ever synced): this progress
            // becomes the account's
            None => self.upload(0, save, out),
            Some(r) => {
                if r.rev != save.cloud.rev && save.cloud.base.as_deref() == Some(r.data.as_str()) {
                    // the cloud holds just what this device last saw (its own upload)
                    save.cloud.rev = r.rev;
                    save.cloud.at = r.at;
                    self.changed = true;
                }
                if r.rev == save.cloud.rev {
                    // (a save from before the base was kept: this revision is the common past)
                    if save.cloud.base.as_deref() != Some(r.data.as_str()) {
                        save.cloud.base = Some(r.data);
                        self.changed = true;
                    }
                    if self.dirty {
                        self.upload(r.rev, save, out);
                    } else {
                        self.phase = Phase::Synced;
                    }
                } else if is_fresh(save) {
                    self.take(r, save, out);
                } else if save.cloud.base.is_some() {
                    // another device uploaded since: both put together
                    if let Err(r) = self.combine(r, save, out) {
                        self.no_common_past(r, save, out);
                    }
                } else {
                    self.no_common_past(r, save, out);
                }
            }
        }
    }

    /// The cloud moved on and this device does not know from where (it was just signed in
    /// to the account with progress of its own, or it synced before the base was kept).
    fn no_common_past(&mut self, r: CloudSave, save: &mut Save, out: &mut Vec<ClientMsg>) {
        // the same progress on both sides (signing in again) is no choice either
        let same = || merge(save, &r.data).is_some_and(|m| fingerprint(&m) == fingerprint(save));
        if self.keep_over == Some(r.rev) && self.dirty {
            // the choice made before the connection dropped
            self.upload(r.rev, save, out);
        } else if !self.dirty || same() {
            self.take(r, save, out);
        } else {
            self.phase = Phase::Conflict;
            self.conflict = Some(r);
        }
    }

    /// Puts this device's progress and the cloud's newer revision together, against the
    /// revision this device last saw; then uploads the result if it holds anything the cloud
    /// does not. Err when a side cannot be read.
    fn combine(&mut self, r: CloudSave, save: &mut Save, out: &mut Vec<ClientMsg>) -> Result<(), CloudSave> {
        let parts = (|| {
            let base = unpack(save.cloud.base.as_deref()?)?;
            let theirs = unpack(&r.data)?;
            let ours = prepared(save)?;
            let mut new = merge_value(save, merge::merge3(&base, &ours, &theirs))?;
            // the cloud's revision as this device reads it: what differs from it is to upload
            let there = fingerprint(&merge_value(save, theirs)?);
            new.cloud.hash = there;
            Some(new)
        })();
        let Some(mut new) = parts else { return Err(r) };
        new.cloud.rev = r.rev;
        new.cloud.at = r.at;
        new.cloud.base = Some(r.data);
        if fingerprint(&new) != fingerprint(save) {
            self.landed = Some(Landed::Merged);
            self.drop_paused |= tournaments(&new) != tournaments(save);
        }
        *save = new;
        self.changed = true;
        self.after_landing(save, out);
        Ok(())
    }

    /// Replaces the progress with the cloud's, keeping the pieces owned on this device.
    fn take(&mut self, r: CloudSave, save: &mut Save, out: &mut Vec<ClientMsg>) {
        let Some(mut new) = merge(save, &r.data) else {
            self.phase = Phase::Failed;
            return;
        };
        new.cloud.hash = fingerprint(&new);
        for it in &save.owned {
            if new.owned.insert(*it) {
                new.fresh.insert(*it);
            }
        }
        new.cloud.rev = r.rev;
        new.cloud.at = r.at;
        new.cloud.base = Some(r.data);
        if fingerprint(&new) != fingerprint(save) {
            self.landed = Some(Landed::Taken);
            self.drop_paused = true;
        }
        *save = new;
        self.changed = true;
        self.after_landing(save, out);
    }

    /// After the progress took the cloud's: uploads what this device adds to it.
    fn after_landing(&mut self, save: &mut Save, out: &mut Vec<ClientMsg>) {
        self.keep_over = None;
        self.recheck(save);
        if self.dirty {
            self.upload(save.cloud.rev, save, out);
        } else {
            self.phase = Phase::Synced;
        }
    }

    /// The player chose the account's progress (the pieces owned here are kept).
    pub fn adopt(&mut self, r: CloudSave, save: &mut Save, out: &mut Vec<ClientMsg>) {
        self.take(r, save, out);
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

    fn upload(&mut self, base: u64, save: &mut Save, out: &mut Vec<ClientMsg>) {
        if self.since_put < self.put_gap {
            self.queued = Some(base);
            self.phase = Phase::Uploading;
            return;
        }
        if save.cloud.device == 0 {
            save.cloud.device = new_device();
        }
        let base_save = save.cloud.base.as_deref().and_then(unpack);
        // (after the base's mark too: a number is never used twice, even if the save on disk
        // fell behind)
        let seq = save.cloud.seq.max(base_save.as_ref().map_or(0, |b| seen(b, save.cloud.device))) + 1;
        let data = prepared(save).and_then(|mut v| {
            stamp(&mut v, base_save.as_ref(), save.cloud.device, seq);
            encode(&v)
        });
        match data {
            Some(data) => {
                self.queued = None;
                self.since_put = 0.0;
                self.phase = Phase::Uploading;
                self.sending = Some(base);
                self.changed = true;
                self.write_now = true;
                out.push(ClientMsg::CloudPut { base, data: data.clone(), fmt: CLOUD_FORMAT });
                save.cloud.seq = seq;
                save.cloud.sent = Some(Sent { data, hash: fingerprint(save), seq });
            }
            None => {
                self.phase = Phase::Failed;
                self.fail_in = FAIL_RETRY;
            }
        }
    }

    /// The upload was stored as revision `rev`.
    pub fn on_saved(&mut self, rev: u64, at: u64, save: &mut Save) {
        self.keep_over = None;
        self.sending = None;
        if let Some(s) = save.cloud.sent.take() {
            save.cloud.hash = s.hash;
            save.cloud.base = Some(s.data);
        }
        save.cloud.rev = rev;
        save.cloud.at = at;
        self.phase = Phase::Synced;
        self.changed = true;
        // (changes made while it was on its way go next)
        self.recheck(save);
    }

    /// The server could not read or keep the save.
    pub fn on_unavailable(&mut self) {
        self.phase = Phase::Failed;
        self.fail_in = FAIL_RETRY;
        self.sending = None;
    }

    /// The server turned a request down as too soon. True when it was a cloud request
    /// (tried again a little later).
    pub fn on_rate_limited(&mut self) -> bool {
        if let Some(base) = self.sending.take() {
            self.since_put = 0.0;
            self.put_gap = PUT_SPACING_SLOW;
            self.queued = Some(base);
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
        self.fail_in -= dt;
        // (counted once connected: waking the server may take a minute)
        if (self.set_login == Auth::Waiting || self.sign_in == Auth::Waiting) && online {
            self.auth_wait += dt;
            if self.auth_wait >= AUTH_WAIT {
                self.on_auth_error(Auth::Failed);
            }
        } else {
            self.auth_wait = 0.0;
        }
        self.check_in -= dt;
        if self.check_in <= 0.0 {
            self.check_in = if save.cloud.login.is_some() { CHECK_SHARED } else { CHECK_ALONE };
            if save.online.token.is_some() {
                self.recheck(save);
            }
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
        if let Some(base) = self.sending
            && self.since_put >= SEND_WAIT
        {
            // no answer to the upload (its "too soon" may have been taken for a sign-in's):
            // send it again
            self.queued = Some(base);
            self.sending = None;
        }
        if let Some(base) = self.queued
            && self.since_put >= self.put_gap
        {
            self.upload(base, save, out);
        }
        // changes made here go out a moment after they are made (after a failure too, now and
        // then: the server may keep it now)
        if self.dirty && save.cloud.rev > 0 && self.sending.is_none() && self.queued.is_none() && self.held.is_none() {
            let go = match self.phase {
                Phase::Synced => true,
                Phase::Failed => self.fail_in <= 0.0,
                _ => false,
            };
            if go {
                self.fail_in = FAIL_RETRY;
                self.upload(save.cloud.rev, save, out);
            }
        }
    }

    /// Per frame while not connected: true when it is time to connect for the sync (players
    /// with an account): soon after launch, when the player comes back to this device, and
    /// while they play here with changes to upload. `active`: the player is using this device
    /// (a device left aside does not take the account from the one in use).
    pub fn wants_connection(&mut self, dt: f32, save: &Save, active: bool) -> bool {
        self.connect_in -= dt;
        if self.connect_in > 0.0 {
            return false;
        }
        let want = save.online.token.is_some() && (!self.looked || self.wake || (active && (save.cloud.rev == 0 || self.dirty)));
        if !want {
            self.connect_in = 1.0;
            return false;
        }
        self.wake = false;
        self.connect_in = if save.cloud.login.is_some() { RECONNECT_SHARED } else { RECONNECT_ALONE };
        true
    }

    /// The player came back to this device (from another app, or after a while away): the
    /// account's save is looked at again, connecting for it if needed.
    pub fn wake(&mut self, out: &mut Vec<ClientMsg>, online: bool) {
        if online {
            self.refresh(out);
        } else {
            self.wake = true;
            self.connect_in = 0.0;
        }
    }

    /// Asks again now (the player pressed "sync", or came back).
    pub fn refresh(&mut self, out: &mut Vec<ClientMsg>) {
        if !matches!(self.phase, Phase::Checking | Phase::Uploading | Phase::Conflict) && self.held.is_none() && self.get_in.is_none() {
            self.phase = Phase::Checking;
            out.push(ClientMsg::CloudGet);
        }
    }

    /// The game is closing, or a phone is putting it away: what changed goes out now, without
    /// the usual short wait. True while an upload is on its way.
    pub fn flush(&mut self, save: &mut Save, out: &mut Vec<ClientMsg>) -> bool {
        self.recheck(save);
        if self.dirty && save.cloud.rev > 0 && self.sending.is_none() && self.held.is_none() && matches!(self.phase, Phase::Synced | Phase::Uploading | Phase::Failed) {
            let base = self.queued.take().unwrap_or(save.cloud.rev);
            self.since_put = self.since_put.max(self.put_gap);
            self.upload(base, save, out);
        }
        self.flushing()
    }

    /// An upload is on its way, or waiting to go.
    pub fn flushing(&self) -> bool {
        self.sending.is_some() || self.queued.is_some()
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
        self.phase == Phase::Synced && self.held.is_none() && self.queued.is_none() && self.sending.is_none() && save.cloud.rev > 0 && fingerprint(save) == save.cloud.hash
    }
}

#[cfg(test)]
mod tests;
