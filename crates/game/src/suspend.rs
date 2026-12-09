//! Pause and resume: an offline match in progress is kept on disk at every quiet moment
//! (no card in flight), so closing the game, or "Continue later" in the match menu, leaves
//! it exactly where it stopped. One match is kept; starting another offline match replaces it.

use escova_core::ai::Level;
use escova_core::card::Rng;
use escova_core::engine::{Match, MatchConfig};
use escova_core::protocol::SeatInfo;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use crate::progress::{Mode, Outcome};

/// Raised when the layout of [`Suspended`] changes in a way older files can't follow.
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Suspended {
    pub version: u32,
    /// When it was last written (Unix seconds).
    pub when: u64,
    pub mode: Mode,
    pub cfg: MatchConfig,
    pub me: usize,
    pub seats: Vec<SeatInfo>,
    pub theme: u16,
    pub levels: Vec<Level>,
    pub timer: bool,
    pub m: Match,
    pub rng: Rng,
    /// The local player's tally so far.
    pub out: Outcome,
    /// Seconds played.
    pub time: f32,
    pub round_escovas: u32,
}

impl Suspended {
    /// "vs Nico" and the score, for the resume prompts.
    pub fn score(&self) -> [u32; 2] {
        let mine = escova_core::rules::side_of(self.me, self.cfg.players);
        let sides = escova_core::rules::sides(self.cfg.players);
        let best = (0..sides).filter(|&s| s != mine).map(|s| self.m.scores[s]).max().unwrap_or(0);
        [self.m.scores[mine], best]
    }
}

fn path() -> std::path::PathBuf {
    crate::save::data_dir().join("match.json")
}

/// The paused match, if there is one that this version can read.
pub fn load() -> Option<Suspended> {
    let s = std::fs::read_to_string(path()).ok()?;
    let m: Suspended = serde_json::from_str(&s).ok()?;
    let ok = m.version == VERSION && !m.mode.online() && m.mode != Mode::Tutorial && m.m.cfg == m.cfg && m.seats.len() == m.cfg.players && m.levels.len() == m.cfg.players && m.me < m.cfg.players;
    ok.then_some(m)
}

/// Serializes writes and removals. [`GEN`] keeps a write that was queued before a
/// [`clear`] from bringing the file back, and [`SEQ`]/[`WRITTEN`] keep an older snapshot
/// from landing after a newer one (each write runs on its own thread, in any order).
static LOCK: Mutex<()> = Mutex::new(());
static GEN: AtomicU64 = AtomicU64::new(0);
static SEQ: AtomicU64 = AtomicU64::new(0);
static WRITTEN: AtomicU64 = AtomicU64::new(0);

/// Writes the match on a background thread (atomic replace).
pub fn store(s: &Suspended) {
    let Ok(json) = serde_json::to_string(s) else { return };
    let (generation, seq) = (GEN.load(Ordering::SeqCst), SEQ.fetch_add(1, Ordering::SeqCst) + 1);
    std::thread::spawn(move || {
        let _ = write(&json, generation, seq);
    });
}

/// Writes the match now (the game is closing).
pub fn store_now(s: &Suspended) {
    if let Ok(json) = serde_json::to_string(s) {
        let _ = write(&json, GEN.load(Ordering::SeqCst), SEQ.fetch_add(1, Ordering::SeqCst) + 1);
    }
}

fn write(json: &str, generation: u64, seq: u64) -> std::io::Result<()> {
    let _g = LOCK.lock();
    if GEN.load(Ordering::SeqCst) != generation || seq <= WRITTEN.load(Ordering::SeqCst) {
        return Ok(());
    }
    WRITTEN.store(seq, Ordering::SeqCst);
    std::fs::create_dir_all(crate::save::data_dir())?;
    let tmp = path().with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path())
}

/// Forgets the paused match (it ended, was left, or another one started).
pub fn clear() {
    let _g = LOCK.lock();
    GEN.fetch_add(1, Ordering::SeqCst);
    let _ = std::fs::remove_file(path());
}
