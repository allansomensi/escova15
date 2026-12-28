//! Backups of the progress. Before anything replaces or merges this device's progress (the
//! account's progress arriving, signing out, bringing back an older backup), what it was is
//! written to a file of its own in the `backups` folder next to the save, with its date and
//! why it was made. The last few are kept (automatic merges, which can come often, never
//! push out the others). Settings (Account, Backups) lists them and brings one back; that,
//! too, keeps a backup of what it replaces.
//!
//! The save's own `save.json.bak` is something else: the previous write of the save file,
//! for a write that a crash cut short (see [`crate::save::load`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cloud::Summary;
use crate::save::Save;

/// Why a backup was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Progress from the account was merged with this device's.
    Merged,
    /// The account's progress took the place of this device's (signing in on a fresh
    /// install).
    Replaced,
    /// The device signed out of the account.
    SignedOut,
    /// Another backup was brought back in its place.
    Restored,
}

impl Why {
    /// What the list says of it.
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Why::Merged => "backup_merged",
            Why::Replaced => "backup_replaced",
            Why::SignedOut => "backup_signed_out",
            Why::Restored => "backup_restored",
        })
    }

    fn key(self) -> &'static str {
        match self {
            Why::Merged => "merged",
            Why::Replaced => "replaced",
            Why::SignedOut => "signed-out",
            Why::Restored => "restored",
        }
    }
}

/// The file of a backup.
#[derive(Serialize, Deserialize)]
struct Stored {
    when: u64,
    why: Why,
    /// The account's user name then, if it had one.
    login: Option<String>,
    /// The whole save (kept as JSON: a newer version's save still lists, and loads as far as
    /// this version can read it).
    save: serde_json::Value,
}

/// A backup, as the list shows it.
#[derive(Clone, Debug)]
pub struct Backup {
    pub path: PathBuf,
    pub when: u64,
    pub why: Why,
    pub login: Option<String>,
    /// The account it was the progress of (its token; none for a device that never played
    /// with one): only a backup of the account this device plays with can be brought back.
    pub token: Option<String>,
    pub summary: Summary,
}

/// Backups kept, and how many of them may be automatic merges.
const KEPT: usize = 10;
const KEPT_MERGED: usize = 5;

/// The folder of the backups.
pub fn dir() -> PathBuf {
    crate::save::data_dir().join("backups")
}

/// Keeps a backup of `save` (written now: what replaces it is written after). Errors are
/// only reported: a backup that cannot be written must not stop the game.
pub fn keep(save: &Save, why: Why) {
    if let Err(e) = keep_in(&dir(), save, why, crate::progress::now()) {
        eprintln!("a backup of the progress could not be written: {e}");
    }
}

pub fn keep_in(dir: &Path, save: &Save, why: Why, when: u64) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stored = Stored { when, why, login: save.cloud.login.clone(), save: serde_json::to_value(save)? };
    let json = crate::seal::seal(SEAL, &serde_json::to_string(&stored)?);
    let mut n = 0;
    let path = loop {
        let name = if n == 0 { format!("progress-{when}-{}.json", why.key()) } else { format!("progress-{when}-{}-{n}.json", why.key()) };
        let p = dir.join(name);
        if !p.exists() {
            break p;
        }
        n += 1;
    };
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &path)?;
    prune(dir);
    Ok(path)
}

/// The backups, newest first.
pub fn list() -> Vec<Backup> {
    list_in(&dir())
}

pub fn list_in(dir: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Backup> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("progress-")))
        .filter_map(|path| {
            let s = read(&path)?;
            let save = to_save(s.save);
            Some(Backup { path, when: s.when, why: s.why, login: s.login, token: save.online.token.clone(), summary: Summary::of(&save) })
        })
        .collect();
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.path.cmp(&a.path)));
    out
}

/// Deletes the backups of the progress of the account `token` (it was deleted).
pub fn forget(token: Option<&str>) {
    forget_in(&dir(), token);
}

fn forget_in(dir: &Path, token: Option<&str>) {
    for b in list_in(dir) {
        if token.is_some() && b.token.as_deref() == token
            && let Err(e) = std::fs::remove_file(&b.path)
        {
            eprintln!("a backup could not be deleted: {e}");
        }
    }
}

/// The save a backup holds.
pub fn load(path: &Path) -> Option<Save> {
    Some(to_save(read(path)?.save))
}

/// What the seal of a backup is for (see [`crate::seal`]).
const SEAL: &str = "backup";

/// A backup the game wrote (one changed by hand, or not sealed, is not one).
fn read(path: &Path) -> Option<Stored> {
    let crate::seal::Opened::Good(json) = crate::seal::open(SEAL, &std::fs::read_to_string(path).ok()?) else { return None };
    serde_json::from_str(&json).ok()
}

fn to_save(v: serde_json::Value) -> Save {
    let mut s: Save = serde_json::from_value(v.clone()).unwrap_or_else(|_| crate::save::salvage(v));
    s.fix();
    s
}

/// Keeps the newest [`KEPT`] backups, no more than [`KEPT_MERGED`] of them merges.
fn prune(dir: &Path) {
    let mut merged = 0;
    let mut kept = 0;
    for b in list_in(dir) {
        let keep = kept < KEPT && (b.why != Why::Merged || merged < KEPT_MERGED);
        if keep {
            kept += 1;
            merged += usize::from(b.why == Why::Merged);
        } else {
            let _ = std::fs::remove_file(&b.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("escova-backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn backups_are_listed_newest_first_and_load_back() {
        let d = scratch("list");
        let mut s = Save { coins: 777, level: 9, ..Default::default() };
        s.cloud.login = Some("vera".into());
        keep_in(&d, &s, Why::SignedOut, 1000).unwrap();
        s.coins = 5;
        let p = keep_in(&d, &s, Why::Merged, 2000).unwrap();
        // the same second twice: two files
        keep_in(&d, &s, Why::Merged, 2000).unwrap();
        let l = list_in(&d);
        assert_eq!(l.len(), 3);
        assert_eq!((l[2].when, l[2].why, l[2].summary.coins, l[2].login.as_deref()), (1000, Why::SignedOut, 777, Some("vera")));
        assert_eq!(l[0].when, 2000);
        assert_eq!(load(&p).unwrap().coins, 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_backup_changed_by_hand_is_no_backup() {
        let d = scratch("sealed");
        let s = Save { coins: 5, ..Default::default() };
        let p = keep_in(&d, &s, Why::Merged, 1000).unwrap();
        assert!(!std::fs::read_to_string(&p).unwrap().contains("coins"), "not readable in the file");
        // written out in the clear with more coins: neither listed nor loaded
        let stored = Stored { when: 1000, why: Why::Merged, login: None, save: serde_json::to_value(Save { coins: 99_999, ..Default::default() }).unwrap() };
        std::fs::write(&p, serde_json::to_string(&stored).unwrap()).unwrap();
        assert!(list_in(&d).is_empty() && load(&p).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_deleted_account_takes_its_backups_along() {
        let d = scratch("forget");
        let mut s = Save { coins: 1, ..Default::default() };
        keep_in(&d, &s, Why::Merged, 10).unwrap();
        s.online.token = Some("a".repeat(32));
        keep_in(&d, &s, Why::Merged, 20).unwrap();
        s.online.token = Some("b".repeat(32));
        keep_in(&d, &s, Why::Merged, 30).unwrap();
        forget_in(&d, None);
        assert_eq!(list_in(&d).len(), 3);
        forget_in(&d, Some(&"a".repeat(32)));
        assert_eq!(list_in(&d).iter().map(|b| b.when).collect::<Vec<_>>(), [30, 10]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn merges_do_not_push_out_the_other_backups() {
        let d = scratch("prune");
        let s = Save::default();
        keep_in(&d, &s, Why::SignedOut, 10).unwrap();
        keep_in(&d, &s, Why::Restored, 20).unwrap();
        for t in 0..30 {
            keep_in(&d, &s, Why::Merged, 100 + t).unwrap();
        }
        let l = list_in(&d);
        assert_eq!(l.iter().filter(|b| b.why == Why::Merged).count(), KEPT_MERGED);
        assert!(l.iter().any(|b| b.why == Why::SignedOut) && l.iter().any(|b| b.why == Why::Restored));
        // the newest merges are the ones kept
        assert_eq!(l[0].when, 129);
        for t in 0..20 {
            keep_in(&d, &s, Why::SignedOut, 1000 + t).unwrap();
        }
        assert_eq!(list_in(&d).len(), KEPT);
        let _ = std::fs::remove_dir_all(&d);
    }
}
