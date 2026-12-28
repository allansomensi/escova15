//! Cloud save: the progress of the online account, kept on the server so that it follows the
//! player to every device, and never lost on the way.
//!
//! The upload is the save file without what belongs to the device (settings, update checks,
//! this sync state and the account token), deflated and in base64; the server keeps it
//! opaque, with a revision number, and stores an upload only on top of the revision it holds.
//!
//! **Merging, never choosing.** Each device keeps, besides its progress, the progress of the
//! last revision it agreed on with the account (the *base*, [`CloudMeta::base`], never
//! uploaded). When the account moved on meanwhile (another device uploaded) and this device
//! has progress of its own, the two are merged ([`crate::merge`]): what each side did since
//! the base is kept, the merged progress replaces this device's and goes up on top of the
//! account's revision. No player is ever asked which progress to keep. A fresh install takes
//! the account's progress as it is; a device that played on its own before it ever synced
//! (signing in to an account it never knew) merges from a new player's progress as the base:
//! everything played on either side counts, and the new player's gifts (the first coins, the
//! tutorial's reward) once. Whatever this device had before its progress is replaced or
//! merged is kept as a backup first ([`crate::backup`]), from which Settings recovers what
//! the progress would be missing ([`crate::merge::recover`]).
//!
//! **Uploads that lose their answer.** An upload whose answer never comes (a connection that
//! drops, a game closed right after) may still be stored: each upload carries its own number,
//! and the progress the server keeps lists the numbers of the uploads it descends from (its
//! lineage, which a merge on another device carries on). The uploads sent and not answered
//! are kept in the save ([`CloudMeta::sent`]); when the account's progress turns out to hold
//! one of them, that upload becomes the base, so this device's own progress is never taken
//! for someone else's and counted twice. An answer is taken only when it can be told which
//! upload it answers (otherwise the account's progress is looked at again). Uploads go out
//! every few seconds while there are changes (the server takes one per 20 s per connection),
//! are tried again with a growing wait after a failure, and once more when the phone's app
//! leaves the screen or the game closes. A match on the table is never disturbed: the
//! account's progress waits for the end of it (and for the menus) to be merged. The account's
//! progress is looked at when the game starts and when it comes back to the screen after a
//! while away; an answer about an older revision than the one this device knows (one
//! overtaken by a newer answer) is checked again before anything is taken from it.
//!
//! The account becomes portable once it has a user name and a password (`SetLogin`).
//! Another device signs in with them (`Login`): it then plays with the account's token and
//! its progress, merged with whatever it had (see above). Signing out keeps a backup of the
//! progress on the device, and is only offered once the account holds all of it.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use escova_core::protocol::{CLOUD_MAX, CLOUD_SIGNED, ClientMsg, CloudSave};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::merge::{self, Side};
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
    /// The progress of revision `rev`, packed as the server keeps it: the last progress this
    /// device and the account agreed on, the base of the next merge (empty: not known, as in
    /// a save from before merges).
    pub base: String,
    /// Uploads sent whose answer never came, oldest first: the server may hold one of them.
    pub sent: Vec<Sent>,
    /// When the player last changed one of their choices on this device (deck, avatar,
    /// table…; unix seconds), and a fingerprint of the choices then: when both sides of a
    /// merge changed the same choice, the newer one stays.
    pub chose: u64,
    pub choices: u64,
    /// When the player of an account without a password was last reminded to give it one.
    pub nudged: u64,
}

/// An upload whose answer has not come.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sent {
    /// Its number, in the lineage of what it holds (see [`Lineage`]).
    pub id: u64,
    /// The revision it was sent on top of.
    pub on: u64,
    /// What was sent.
    pub data: String,
    /// The fingerprint of the progress it holds.
    pub hash: u64,
}

/// Top-level save fields that stay on the device.
const LOCAL_FIELDS: [&str; 3] = ["settings", "updates", "cloud"];
/// Where an upload keeps its [`Lineage`] (a key no version's save has).
const LINEAGE: &str = "_sync";
/// Upload numbers a lineage keeps (the latest ones: only recent uploads are looked for).
const IDS_KEPT: usize = 32;
/// Unanswered uploads kept (older ones could no longer be stored).
const SENT_KEPT: usize = 4;
/// Largest progress JSON accepted from the server (it inflates from at most `CLOUD_MAX`).
const MAX_JSON: usize = 1 << 20;

/// What an upload carries besides the progress: the numbers of the uploads whose progress it
/// holds (its own last), and when its choices were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lineage {
    pub ids: Vec<u64>,
    pub chose: u64,
}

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

/// The fingerprint of a progress. The day's challenges and the week's event are left out: they
/// roll over at the first start of each day, before the cloud is asked, and that alone must not count as a
/// change. Real progress on them always comes with something else that changed (a match
/// played, coins claimed), and the challenges travel with the progress all the same.
fn hash_of(v: &Value) -> u64 {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.remove("daily");
        o.remove("event");
        o.remove(LINEAGE);
    }
    serde_json::to_string(&v).map_or(0, |j| fnv(j.as_bytes()))
}

/// FNV-1a: a stable fingerprint (std's hasher may change between Rust versions).
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Where an upload carries its signature: the game's, for this account (see
/// [`crate::seal::sign`]). The account's progress is taken only with it.
const SIGNED: &str = "_seal";
/// What the signature of an upload is for.
const SEAL: &str = "cloud";

/// The progress to upload, with its lineage and the game's signature for this account, and
/// its fingerprint. When it would not fit, the match history (the least valuable part) is
/// left out; None if it still does not fit.
fn pack_with(save: &Save, lineage: &Lineage) -> Option<(String, u64)> {
    let mut v = progress(save)?;
    let hash = hash_of(&v);
    v.as_object_mut()?.insert(LINEAGE.into(), serde_json::to_value(lineage).ok()?);
    let who = save.online.token.as_deref().unwrap_or("");
    let enc = |v: &mut Value| {
        let o = v.as_object_mut()?;
        o.remove(SIGNED);
        let sig = crate::seal::sign(SEAL, who, &serde_json::to_string(o).ok()?);
        o.insert(SIGNED.into(), sig.into());
        let json = serde_json::to_string(v).ok()?;
        Some(format!("{CLOUD_SIGNED}{}", B64.encode(miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 9))))
    };
    let mut data = enc(&mut v)?;
    if data.len() > CLOUD_MAX {
        v.as_object_mut()?.remove("history");
        data = enc(&mut v)?;
    }
    (data.len() <= CLOUD_MAX).then_some((data, hash))
}

/// Why the account's progress was not taken.
#[derive(Debug, PartialEq, Eq)]
enum Refused {
    /// It cannot be read.
    Unreadable,
    /// It was not made by the game for this account: signed by a build from the sources or
    /// for another account, or made up.
    NotOurs,
    /// This is a build from the sources, and the progress is not its own (an official
    /// build's, or one from before signatures): it is not this build's to take or replace.
    NotThisBuild,
}

/// Whether this build takes the account's progress from the official builds (and from before
/// signatures), and replaces one it cannot trust. A build from the sources keeps to its own.
fn official() -> bool {
    crate::seal::official() || cfg!(test)
}

/// The account's progress as the server sent it, if the game made it for this account.
fn read_remote(local: &Save, data: &str, official: bool) -> Result<(Save, Lineage), Refused> {
    let mut v = unpack(data).ok_or(Refused::Unreadable)?;
    let o = v.as_object_mut().ok_or(Refused::Unreadable)?;
    let signed = match o.remove(SIGNED) {
        Some(Value::String(sig)) => {
            serde_json::to_string(o).is_ok_and(|text| crate::seal::verify(SEAL, local.online.token.as_deref().unwrap_or(""), &text, &sig))
        }
        _ => false,
    };
    // (one stored before signatures, by a version without them: the server stores no other
    // since, so it is the game's)
    let before_signatures = !data.starts_with(CLOUD_SIGNED);
    match (signed, before_signatures, official) {
        (true, _, _) | (false, true, true) => read(local, data).ok_or(Refused::Unreadable),
        (false, _, false) => Err(Refused::NotThisBuild),
        (false, false, true) => Err(Refused::NotOurs),
    }
}

/// The progress to upload and its fingerprint (with no lineage).
#[cfg(test)]
pub fn pack(save: &Save) -> Option<(String, u64)> {
    pack_with(save, &Lineage::default())
}

/// The fingerprint of the progress as it is now.
pub fn fingerprint(save: &Save) -> u64 {
    progress(save).map_or(0, |v| hash_of(&v))
}

/// Reads an uploaded progress.
fn unpack(data: &str) -> Option<Value> {
    let raw = B64.decode(data.strip_prefix(CLOUD_SIGNED).unwrap_or(data)).ok()?;
    let json = miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, MAX_JSON).ok()?;
    let v: Value = serde_json::from_slice(&json).ok()?;
    v.is_object().then_some(v)
}

/// The lineage of an uploaded progress (empty for one uploaded before lineages).
fn lineage_of(v: &Value) -> Lineage {
    v.get(LINEAGE).and_then(|l| serde_json::from_value(l.clone()).ok()).unwrap_or_default()
}

/// The lineage of a packed progress.
pub fn lineage(data: &str) -> Lineage {
    unpack(data).map(|v| lineage_of(&v)).unwrap_or_default()
}

/// This device's save with its progress replaced by an uploaded one (settings, update
/// checks, sync state and token stay). None if the upload cannot be read.
pub fn replace(local: &Save, data: &str) -> Option<Save> {
    read(local, data).map(|(s, _)| s)
}

/// An uploaded progress in this device's save (see [`replace`]), and its lineage.
fn read(local: &Save, data: &str) -> Option<(Save, Lineage)> {
    let mut v = unpack(data)?;
    let lineage = lineage_of(&v);
    let mine = serde_json::to_value(local).ok()?;
    let o = v.as_object_mut()?;
    o.remove(LINEAGE);
    o.remove(SIGNED);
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
    Some((save, lineage))
}

/// The fingerprint of the player's choices (never 0).
fn choice_sig(s: &Save) -> u64 {
    let p = &s.profile;
    let v = serde_json::json!([p.name, p.country, p.avatar, p.frame, p.back, p.deck, p.spanish_decks, p.table, p.fx, s.practice, s.tour.team, s.tour.hand]);
    fnv(v.to_string().as_bytes()) | 1
}

/// A number for an upload, different every time.
fn new_id() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u64(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    h.finish() | 1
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
pub fn is_fresh(s: &Save) -> bool {
    // the tutorial, which every new player goes through, counts as a match but is no progress
    let tutorial = s.history.iter().filter(|h| h.mode == crate::progress::Mode::Tutorial.key()).count() as u32;
    s.cloud.rev == 0 && s.stats.matches <= tutorial && s.journey.total_stars() == 0 && s.level <= 1
}

/// Whether signing in to an account would bring nothing of this device's into it: a fresh
/// install, even one whose guest account already holds its (empty) progress, as opening the
/// account dialog connects, makes a guest account and uploads at once.
pub fn nothing_to_combine(s: &Save) -> bool {
    is_fresh(&Save { cloud: CloudMeta::default(), ..s.clone() })
}

/// Where the sync stands, for the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing asked yet on this connection.
    Idle,
    Checking,
    Uploading,
    Synced,
    /// The server could not read or write the save, or it does not fit (tried again later).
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

/// This device's progress was replaced or merged with the account's: the app keeps a backup
/// of what it was and tells the player.
pub struct News {
    /// The progress before.
    pub before: Box<Save>,
    /// Replaced by the account's (a fresh install signing in) rather than merged.
    pub replaced: bool,
}

/// How long a password message waits for its answer.
const AUTH_WAIT: f32 = 15.0;

/// Seconds between two uploads (the server allows one per 20 s per connection).
const PUT_SPACING: f32 = 21.0;
/// How often the progress is looked at for changes while connected.
const CHECK_EVERY: f32 = 15.0;
/// Wait before asking again for a save after the server said "too soon".
const GET_RETRY: f32 = 6.0;
/// How long an upload waits for its answer before it is sent again.
const SEND_WAIT: f32 = 45.0;
/// Waits before trying again after the server could not keep or read the save (then the
/// last one, until it works).
const RETRY_WAITS: [f32; 6] = [20.0, 40.0, 80.0, 160.0, 320.0, 600.0];
/// While offline with changes to upload, the waits between connections made for them.
const RECONNECT_WAITS: [f32; 5] = [45.0, 90.0, 180.0, 360.0, 600.0];
/// How often the player's choices are looked at for a change.
const CHOICES_EVERY: f32 = 2.0;

pub struct Sync {
    pub phase: Phase,
    /// The upload in flight on this connection (its number).
    sending: Option<u64>,
    /// `CloudGet`s sent on this connection that have not been answered, and for how long the
    /// last one has waited.
    asking: u32,
    ask_for: f32,
    /// An upload waits for the spacing (or for the answer in flight).
    queued: bool,
    since_put: f32,
    check_in: f32,
    /// Countdown to asking again for the cloud's save.
    get_in: Option<f32>,
    /// After a failure: countdown to trying again, and the failures in a row.
    retry_in: Option<f32>,
    fails: u32,
    /// Countdown to the next connection made just for the sync, and how many were made in a
    /// row without the progress getting through.
    connect_in: f32,
    connects: u32,
    /// Looked at the cloud since the game started (once at launch, even with nothing to
    /// upload, to pick up progress made elsewhere).
    looked: bool,
    /// A server answer kept until no match or search is on.
    held: Option<Option<CloudSave>>,
    /// The account answered with an older revision of this device's own progress, and was
    /// asked again (a second such answer means it lost its latest revisions).
    rechecked: bool,
    /// The progress was replaced or merged (taken by the app).
    pub news: Option<News>,
    /// The sync state in the save changed (to be written to disk).
    pub changed: bool,
    /// An upload's record is in the save: written to disk at once, before its answer can
    /// come (a game closed right after must still know it).
    pub store_now: bool,
    /// Setting the user name and password of this account.
    pub set_login: Auth,
    /// Signing in to an account with its user name and password.
    pub sign_in: Auth,
    /// How long a password message has been waiting for its answer.
    auth_wait: f32,
    /// A match is on the table (online or not), or a scene is loading: changes from the
    /// cloud wait.
    pub hold: bool,
    choices_in: f32,
}

impl Sync {
    pub fn new() -> Sync {
        Sync {
            phase: Phase::Idle,
            sending: None,
            asking: 0,
            ask_for: 0.0,
            queued: false,
            since_put: PUT_SPACING,
            check_in: CHECK_EVERY,
            get_in: None,
            retry_in: None,
            fails: 0,
            connect_in: 4.0,
            connects: 0,
            looked: false,
            held: None,
            rechecked: false,
            news: None,
            changed: false,
            store_now: false,
            set_login: Auth::Idle,
            sign_in: Auth::Idle,
            auth_wait: 0.0,
            hold: false,
            choices_in: 0.0,
        }
    }

    /// Signed in: ask for the cloud's save.
    pub fn on_welcome(&mut self, out: &mut Vec<ClientMsg>) {
        self.looked = true;
        self.sending = None;
        self.asking = 0;
        self.queued = false;
        self.since_put = PUT_SPACING;
        self.get_in = None;
        self.retry_in = None;
        self.ask(out);
    }

    fn ask(&mut self, out: &mut Vec<ClientMsg>) {
        self.asking += 1;
        self.ask_for = 0.0;
        self.phase = Phase::Checking;
        out.push(ClientMsg::CloudGet);
    }

    /// The connection closed: what was in flight gets no answer on it (an upload may still
    /// be stored; see [`CloudMeta::sent`]).
    pub fn on_closed(&mut self) {
        if matches!(self.phase, Phase::Checking | Phase::Uploading) {
            self.phase = Phase::Idle;
        }
        self.sending = None;
        self.asking = 0;
        self.queued = false;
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
        if self.asking > 0 {
            self.asking -= 1;
        } else {
            self.sending = None;
        }
        if busy || self.hold {
            // the newest answer waits (one about an older revision is no news)
            let older = matches!((&self.held, &remote), (Some(Some(h)), Some(r)) if r.rev < h.rev);
            if !older {
                self.held = Some(remote);
            }
            return;
        }
        self.settle(remote, save, out);
    }

    fn settle(&mut self, remote: Option<CloudSave>, save: &mut Save, out: &mut Vec<ClientMsg>) {
        let Some(r) = remote else {
            // nothing kept yet (a new account, or one signed in to before it ever synced):
            // this progress becomes the account's
            if save.cloud.rev != 0 && !self.rechecked {
                // (it held a revision of this device's: an answer overtaken by a newer one,
                // or an account that lost its progress; asked again to tell which)
                self.rechecked = true;
                self.ask(out);
                return;
            }
            self.rechecked = false;
            if save.cloud.rev != 0 || !save.cloud.base.is_empty() {
                // (the account no longer holds what this device last agreed with it)
                save.cloud.rev = 0;
                save.cloud.base.clear();
                save.cloud.hash = 0;
            }
            save.cloud.sent.retain(|s| s.on == 0);
            self.changed = true;
            self.upload(save, out);
            return;
        };
        let (theirs, lineage) = match read_remote(save, &r.data, official()) {
            Ok(x) => x,
            Err(Refused::Unreadable) => {
                self.failed();
                return;
            }
            Err(Refused::NotThisBuild) => {
                // (a build from the sources signed in to an account the official builds keep)
                eprintln!("the account's progress (revision {}) is not this build's: it is left as it is", r.rev);
                self.failed();
                return;
            }
            Err(Refused::NotOurs) => {
                // nothing in it is taken: this device's progress takes its place (on top of
                // its revision), and stays as it is
                eprintln!("the account's progress (revision {}) was not made by the game for this account: it is not taken", r.rev);
                self.rechecked = false;
                save.cloud.rev = r.rev;
                save.cloud.at = r.at;
                save.cloud.base.clear();
                save.cloud.hash = 0;
                save.cloud.sent.clear();
                self.changed = true;
                self.upload(save, out);
                return;
            }
        };
        let dirty = fingerprint(save) != save.cloud.hash;
        // an upload of this device that the account holds (stored, or merged into what it
        // holds by another device) though its answer never came: it is the base
        let mine = save.cloud.sent.iter().rev().find(|s| lineage.ids.contains(&s.id)).cloned();
        // an older revision than the one this device agreed on: an answer overtaken by a
        // newer one, or an account that lost its latest revisions (asked again to tell which)
        let behind = r.rev < save.cloud.rev && mine.is_none();
        if behind && !self.rechecked {
            self.rechecked = true;
            self.ask(out);
            return;
        }
        self.rechecked = false;
        // the others sent on top of an older revision can no longer be stored
        let before_sent = save.cloud.sent.len();
        save.cloud.sent.retain(|s| s.on >= r.rev && mine.as_ref().is_none_or(|m| m.id != s.id));
        self.changed |= save.cloud.sent.len() != before_sent;
        if r.rev == save.cloud.rev && mine.is_none() {
            // the account holds what this device last agreed with it
            if save.cloud.base.is_empty() {
                save.cloud.base = r.data;
                self.changed = true;
            }
            if dirty {
                self.upload(save, out);
            } else {
                self.synced();
            }
            return;
        }
        let before = save.clone();
        let replaced = is_fresh(save) && mine.is_none();
        let mut new = if replaced {
            // a fresh install takes the account's progress as it is
            theirs.clone()
        } else {
            // the account went back to an older revision (it lost the latest ones): one this
            // device's progress grew from (its lineage is in the base's) is the base, and all
            // of this progress goes up again; another one, and nothing tells what each side
            // did, so nothing is taken from either
            let own = lineage.ids.last().is_some_and(|id| self::lineage(&save.cloud.base).ids.contains(id));
            let base = match &mine {
                // (the account's progress is this device's base, or an older one: it holds
                // nothing this device does not have, whatever revision it comes as)
                _ if own => Some(theirs.clone()),
                _ if behind => None,
                Some(m) => replace(save, &m.data),
                None if !save.cloud.base.is_empty() => replace(save, &save.cloud.base),
                // (this device's progress is still the one of its revision)
                None if !dirty => Some(save.clone()),
                // a progress that never was this account's (a device that played on its own
                // before signing in): both grew from a new player's, so everything played on
                // each side counts, and the new player's gifts (the first coins, the
                // tutorial's reward) count once
                None if save.cloud.rev == 0 => Some(Save::default()),
                // (a progress that was the account's, from before merges kept a base: the two
                // may be copies of each other)
                None => None,
            };
            merge::merge(base.as_ref(), Side { save, chose: save.cloud.chose }, Side { save: &theirs, chose: lineage.chose })
        };
        new.cloud = save.cloud.clone();
        new.cloud.rev = r.rev;
        new.cloud.at = r.at;
        new.cloud.hash = fingerprint(&theirs);
        new.cloud.base = r.data;
        new.cloud.chose = save.cloud.chose.max(lineage.chose);
        new.cloud.choices = choice_sig(&new);
        let moved = progress(&new) != progress(save);
        *save = new;
        self.changed = true;
        if moved {
            self.note(before, replaced);
        }
        if fingerprint(save) != save.cloud.hash {
            self.upload(save, out);
        } else {
            self.synced();
        }
    }

    /// Tells the app that the progress changed under it (the first change of a frame keeps
    /// its `before`, the older one).
    fn note(&mut self, before: Save, replaced: bool) {
        match &mut self.news {
            Some(n) => n.replaced |= replaced,
            None => self.news = Some(News { before: Box::new(before), replaced }),
        }
    }

    fn synced(&mut self) {
        self.phase = Phase::Synced;
        self.fails = 0;
        self.retry_in = None;
        self.connects = 0;
    }

    fn failed(&mut self) {
        self.phase = Phase::Failed;
        self.retry_in = Some(RETRY_WAITS[(self.fails as usize).min(RETRY_WAITS.len() - 1)]);
        self.fails += 1;
    }

    /// Sends the progress on top of the revision this device knows (or waits for the
    /// spacing, the answer in flight, or a held answer).
    fn upload(&mut self, save: &mut Save, out: &mut Vec<ClientMsg>) {
        self.phase = Phase::Uploading;
        if self.sending.is_some() || self.asking > 0 || self.held.is_some() || self.since_put < PUT_SPACING {
            self.queued = true;
            return;
        }
        // its lineage: the base's, the unanswered uploads (whose progress it holds) and itself
        let id = new_id();
        let mut ids = lineage(&save.cloud.base).ids;
        ids.extend(save.cloud.sent.iter().map(|s| s.id));
        ids.push(id);
        let mut seen = std::collections::HashSet::new();
        let mut ids: Vec<u64> = ids.into_iter().rev().filter(|i| seen.insert(*i)).take(IDS_KEPT).collect();
        ids.reverse();
        let Some((data, hash)) = pack_with(save, &Lineage { ids, chose: save.cloud.chose }) else {
            self.failed();
            return;
        };
        let on = save.cloud.rev;
        save.cloud.sent.push(Sent { id, on, data: data.clone(), hash });
        while save.cloud.sent.len() > SENT_KEPT {
            save.cloud.sent.remove(0);
        }
        self.changed = true;
        self.store_now = true;
        self.queued = false;
        self.sending = Some(id);
        self.since_put = 0.0;
        out.push(ClientMsg::CloudPut { base: on, data });
    }

    /// An upload was stored as revision `rev`.
    pub fn on_saved(&mut self, rev: u64, at: u64, save: &mut Save, out: &mut Vec<ClientMsg>) {
        self.sending = None;
        // the upload it answers: the one sent on top of the revision before (when it is not
        // the only one, the account's progress tells)
        let mut on = save.cloud.sent.iter().filter(|s| s.on + 1 == rev);
        match (on.next().cloned(), on.next()) {
            (Some(s), None) => {
                save.cloud.rev = rev;
                save.cloud.at = at;
                save.cloud.hash = s.hash;
                save.cloud.base = s.data;
                save.cloud.sent.clear();
                self.changed = true;
                self.synced();
                if fingerprint(save) != save.cloud.hash {
                    // (played on meanwhile)
                    self.queued = true;
                }
            }
            // about something settled already
            _ if rev <= save.cloud.rev => {}
            _ => self.ask(out),
        }
    }

    /// The server could not read or keep the save.
    pub fn on_unavailable(&mut self) {
        if self.asking > 0 {
            self.asking -= 1;
        } else {
            self.sending = None;
        }
        self.failed();
    }

    /// The server turned a request down as too soon. True when it was a cloud request
    /// (tried again a little later).
    pub fn on_rate_limited(&mut self) -> bool {
        if self.sending.take().is_some() {
            // (most likely turned down before the store; but the server's "too soon" names no
            // message, and one about something else, an invitation or a room code, may come
            // while the upload is stored all the same: its record stays among the unanswered
            // ones, so the account's progress is never taken for someone else's when it holds
            // it, and counted twice)
            self.since_put = 0.0;
            self.queued = true;
            true
        } else if self.asking > 0 {
            self.asking -= 1;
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
        // when the player changes a choice (for a merge where both sides changed it)
        self.choices_in -= dt;
        if self.choices_in <= 0.0 {
            self.choices_in = CHOICES_EVERY;
            let sig = choice_sig(save);
            if sig != save.cloud.choices {
                if save.cloud.choices != 0 {
                    save.cloud.chose = crate::progress::now();
                }
                save.cloud.choices = sig;
                self.changed = true;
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
                self.ask(out);
            }
        }
        if let Some(t) = self.retry_in.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.retry_in = None;
                if self.phase == Phase::Failed && self.asking == 0 && self.sending.is_none() {
                    // look again: the answer says whether to upload
                    self.ask(out);
                }
            }
        }
        if self.asking > 0 {
            self.ask_for += dt;
            if self.ask_for >= SEND_WAIT {
                // no answer (the server may drop one when the connection is slow): ask again
                self.asking = 0;
                self.ask(out);
            }
        }
        if self.sending.is_some() && self.since_put >= SEND_WAIT {
            // no answer to the upload: send it again (should both be stored, the account's
            // lineage tells which one holds what)
            self.sending = None;
            self.queued = true;
        }
        if self.queued && self.since_put >= PUT_SPACING && self.sending.is_none() && self.asking == 0 && self.held.is_none() {
            self.upload(save, out);
        }
        self.check_in -= dt;
        if self.check_in <= 0.0 {
            self.check_in = CHECK_EVERY;
            if self.phase == Phase::Synced && !self.queued && fingerprint(save) != save.cloud.hash {
                self.upload(save, out);
            }
        }
    }

    /// Sends what is waiting now if the server can take it (the game is closing, or the
    /// phone's app leaves the screen). Whether an answer is still awaited.
    pub fn flush(&mut self, save: &mut Save, out: &mut Vec<ClientMsg>) -> bool {
        let ready = matches!(self.phase, Phase::Synced | Phase::Uploading) && self.held.is_none() && self.sending.is_none() && self.asking == 0;
        if ready && self.since_put >= PUT_SPACING && fingerprint(save) != save.cloud.hash {
            self.upload(save, out);
        }
        self.busy()
    }

    /// An answer is awaited.
    pub fn busy(&self) -> bool {
        self.sending.is_some() || self.asking > 0
    }

    /// Per frame while not connected: true when it is time to connect for the sync (players
    /// with an account): soon after launch, then, while there are changes to upload, after
    /// longer and longer waits.
    pub fn wants_connection(&mut self, dt: f32, save: &Save) -> bool {
        self.connect_in -= dt;
        if self.connect_in > 0.0 {
            return false;
        }
        let want = save.online.token.is_some() && (!self.looked || save.cloud.rev == 0 || !save.cloud.sent.is_empty() || fingerprint(save) != save.cloud.hash);
        self.connect_in = if want { RECONNECT_WAITS[(self.connects as usize).min(RECONNECT_WAITS.len() - 1)] } else { RECONNECT_WAITS[RECONNECT_WAITS.len() - 1] };
        self.connects += u32::from(want);
        want
    }

    /// The game is back after a while away while not connected: connect soon to look at the
    /// account's progress (another device may have played meanwhile).
    pub fn wake(&mut self) {
        self.looked = false;
        self.connect_in = 0.0;
        self.connects = 0;
    }

    /// Asks again now (the player pressed "sync").
    pub fn refresh(&mut self, out: &mut Vec<ClientMsg>) {
        if !self.busy() && self.held.is_none() {
            self.retry_in = None;
            self.ask(out);
        }
    }

    /// Signed in with a user name and a password: the next sign-in uses `token`. A fresh
    /// install then takes the account's progress; a device with progress of its own merges
    /// it with the account's (see [`Sync::settle`]).
    pub fn on_linked(&mut self, token: String, save: &mut Save) {
        self.sign_in = Auth::Done;
        if save.online.token.as_deref() == Some(token.as_str()) {
            // signed in to the account this device already plays with: nothing to take
            return;
        }
        save.online.token = Some(token);
        self.forget_account(save);
    }

    /// The device plays with another account now: what it knew of the cloud belonged to
    /// the one before (its progress is merged with the new one's at the next look).
    pub fn forget_account(&mut self, save: &mut Save) {
        let c = &save.cloud;
        save.cloud = CloudMeta { chose: c.chose, choices: c.choices, nudged: c.nudged, ..Default::default() };
        self.changed = true;
        self.phase = Phase::Idle;
        self.queued = false;
        self.held = None;
        self.retry_in = None;
    }

    /// Whether everything this device has is in the account: nothing waiting to be sent or
    /// answered. Signing out is offered only then.
    pub fn settled(&self, save: &Save) -> bool {
        self.phase == Phase::Synced && self.held.is_none() && !self.queued && !self.busy() && save.cloud.rev > 0 && fingerprint(save) == save.cloud.hash
    }

    /// Progress made here that the account does not have yet.
    pub fn pending(&self, save: &Save) -> bool {
        save.online.token.is_some() && fingerprint(save) != save.cloud.hash
    }
}

#[cfg(test)]
mod tests;
