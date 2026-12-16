//! Escova 15 procedural audio.
//!
//! Every sound effect and both music loops are synthesised at startup from
//! code — there are no sample files. Rendering is deterministic (all noise is
//! seeded) and fast: each effect renders in a few milliseconds and each music
//! loop in well under a second in optimised builds.
//!
//! * [`render_sfx_takes`] — every take of an effect: mono, click-free, set to
//!   the effect's loudness in the mix (the levels are part of the render) with
//!   true peaks under -1 dBTP. [`render_sfx`] is the first take.
//! * [`render_music`] — interleaved stereo, seamlessly looping.
//! * [`render_ambience`] — a venue's background, interleaved stereo, seamlessly looping.
//! * [`wav_mono`] / [`wav_stereo`] — 16-bit PCM WAV encoders.

// DSP code: index loops over parallel buffers and synth-parameter-heavy
// voice functions read better as written.
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

mod ambience;
mod dsp;
mod inst;
mod meter;
mod music;
mod reverb;
mod sfx;

#[doc(hidden)]
pub mod analysis;

#[cfg(test)]
mod tests;

pub const SAMPLE_RATE: u32 = 44_100;

/// Every sound effect in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// Button press: soft "plock".
    UiTap,
    /// Back / close: lower, softer pop.
    UiBack,
    /// Switching main tabs: airy whoosh-flick.
    UiTab,
    /// Toggle switch click-clack.
    UiToggle,
    /// Invalid action: soft low double "bonk".
    UiError,
    /// Card sliding off the deck onto felt.
    CardDeal,
    /// Card flipping face up.
    CardFlip,
    /// Card landing on the table.
    CardPlace,
    /// Selecting a card: tick + glassy ping.
    CardSelect,
    /// Deselecting a card.
    CardDeselect,
    /// Capturing cards: swoosh + two-note chime.
    Capture,
    /// Sweeping the table: fanfare stinger with shimmer.
    Escova,
    /// Capturing the seven of coins: golden bell shimmer.
    SetteBello,
    /// An escova that takes the seven of coins: bells, the broom of cards and the biggest
    /// fanfare of the table.
    BelloEscovado,
    /// Dealer's escova at the start of a hand (lighter fanfare).
    InitialEscova,
    /// It is your turn: ding-dong.
    YourTurn,
    /// Countdown woodblock tick.
    TimerTick,
    /// Five seconds left: tense double tick.
    TimerWarn,
    /// Round finished: rising wrap-up phrase.
    RoundEnd,
    /// Points counting up (spammable blip).
    ScoreTick,
    /// A scoring line won: coin-like ding.
    PointWon,
    /// Match won: joyful fanfare.
    Victory,
    /// Match lost: gentle descending phrase.
    Defeat,
    /// Receiving gold: coin clinks.
    Coin,
    /// Receiving gems: crystalline sparkle.
    Gem,
    /// XP bar filling: soft rising sweep.
    XpGain,
    /// Account level up: arpeggio + chord.
    LevelUp,
    /// Trophies gained: short "tada".
    TrophyUp,
    /// Trophies lost: soft "womp".
    TrophyDown,
    /// Chest dropping onto the ground.
    ChestLand,
    /// Chest wobbling before opening.
    ChestShake,
    /// Chest lid bursting open.
    ChestOpen,
    /// Common item reveal: pop.
    RevealCommon,
    /// Rare item reveal: pop + chime.
    RevealRare,
    /// Epic item reveal: magical chord.
    RevealEpic,
    /// Legendary item reveal: choir swell, bells, boom.
    RevealLegendary,
    /// Something unlocked: padlock click + chime.
    Unlock,
    /// Shop purchase: pop + coin chime.
    Purchase,
    /// Claiming a reward: sparkly rising collect.
    Claim,
    /// Notification toast: soft bell.
    Notify,
    /// Opponent found: hit + rising whoosh.
    MatchFound,
    /// VS-screen 3-2-1 drum hit.
    Countdown,
    /// Quick-chat bubble: bubbly pop.
    ChatPop,
    /// Generic UI transition swoosh.
    Whoosh,
    /// Earning a career star: sparkle ping.
    Star,
    /// The deck shuffled: a riffle, the bridge and the deck squared on the cloth.
    Shuffle,
    /// Cards gathered from the table without the capture's musical tag: for a
    /// capture that the settebello or an escova follows, which bring their own.
    Sweep,
}

/// How a player picks among the takes of an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TakeOrder {
    /// Any take but the one played last, so a run of the same sound never
    /// repeats one sample (the "machine-gun" effect).
    Shuffle,
    /// The takes are steps of a rising run: play them in order while the plays
    /// come less than `reset` seconds apart (the last one repeats at the top),
    /// and from the first again after a pause.
    Rising { reset: f32 },
}

impl Sfx {
    pub const ALL: &'static [Sfx] = &[
        Sfx::UiTap,
        Sfx::UiBack,
        Sfx::UiTab,
        Sfx::UiToggle,
        Sfx::UiError,
        Sfx::CardDeal,
        Sfx::CardFlip,
        Sfx::CardPlace,
        Sfx::CardSelect,
        Sfx::CardDeselect,
        Sfx::Capture,
        Sfx::Escova,
        Sfx::SetteBello,
        Sfx::InitialEscova,
        Sfx::YourTurn,
        Sfx::TimerTick,
        Sfx::TimerWarn,
        Sfx::RoundEnd,
        Sfx::ScoreTick,
        Sfx::PointWon,
        Sfx::Victory,
        Sfx::Defeat,
        Sfx::Coin,
        Sfx::Gem,
        Sfx::XpGain,
        Sfx::LevelUp,
        Sfx::TrophyUp,
        Sfx::TrophyDown,
        Sfx::ChestLand,
        Sfx::ChestShake,
        Sfx::ChestOpen,
        Sfx::RevealCommon,
        Sfx::RevealRare,
        Sfx::RevealEpic,
        Sfx::RevealLegendary,
        Sfx::Unlock,
        Sfx::Purchase,
        Sfx::Claim,
        Sfx::Notify,
        Sfx::MatchFound,
        Sfx::Countdown,
        Sfx::ChatPop,
        Sfx::Whoosh,
        Sfx::Star,
        Sfx::Shuffle,
        Sfx::Sweep,
        Sfx::BelloEscovado,
    ];

    /// Number of takes of the effect (subtly different renders of the same
    /// sound; 1 for most).
    pub fn takes(self) -> usize {
        sfx::takes(self)
    }

    /// How the takes are meant to be picked.
    pub fn order(self) -> TakeOrder {
        sfx::order(self)
    }

    /// Random volume spread per play (± dB): a hand never lays two cards
    /// exactly alike. 0 for musical cues.
    pub fn volume_spread(self) -> f32 {
        sfx::volume_spread(self)
    }
}

/// The first take of an effect: mono samples in -1..1 at the effect's level
/// in the mix, true peak under -1 dBTP, with short fades in and out (no
/// clicks).
pub fn render_sfx(s: Sfx) -> Vec<f32> {
    render_sfx_takes(s).swap_remove(0)
}

/// Every take of an effect ([`Sfx::takes`] of them), levelled to the same
/// loudness.
pub fn render_sfx_takes(s: Sfx) -> Vec<Vec<f32>> {
    let _ftz = dsp::FtzGuard::new();
    sfx::render_takes(s)
}

/// Background music loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Music {
    /// Warm Neapolitan/Brazilian menu theme (G major, 108 BPM, 28 bars).
    Menu,
    /// Driving tarantella for matches (A minor, 6/8, 126 BPM, 56 bars).
    Battle,
}

impl Music {
    pub const ALL: &'static [Music] = &[Music::Menu, Music::Battle];
}

/// Interleaved stereo samples (L,R,L,R...) of a seamlessly looping track.
pub fn render_music(m: Music) -> Vec<f32> {
    let _ftz = dsp::FtzGuard::new();
    match m {
        Music::Menu => music::menu::render(),
        Music::Battle => music::battle::render(),
    }
}

pub use ambience::Ambience;

/// Interleaved stereo samples of a venue's ambience, a seamless 20-second loop levelled
/// to the same loudness for every venue.
pub fn render_ambience(a: Ambience) -> Vec<f32> {
    let _ftz = dsp::FtzGuard::new();
    ambience::render(a)
}

/// 16-bit PCM WAV file bytes (mono).
pub fn wav_mono(samples: &[f32]) -> Vec<u8> {
    wav(samples, 1)
}

/// 16-bit PCM WAV file bytes (stereo, interleaved input).
pub fn wav_stereo(interleaved: &[f32]) -> Vec<u8> {
    wav(interleaved, 2)
}

fn wav(samples: &[f32], channels: u16) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    let block_align = channels * 2;
    let byte_rate = SAMPLE_RATE * block_align as u32;
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(b"fmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&channels.to_le_bytes());
    v.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    v.extend_from_slice(&byte_rate.to_le_bytes());
    v.extend_from_slice(&block_align.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    // TPDF dither (deterministic); exact silence stays silent.
    let mut rng = dsp::Rng::new(0x0D17_4E55);
    for &x in samples {
        let x = if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        let q = if x == 0.0 {
            0i16
        } else {
            let d = rng.uni() - rng.uni();
            let y = x * 32767.0 + d;
            let r = if y >= 0.0 { (y + 0.5) as i32 } else { (y - 0.5) as i32 };
            r.clamp(-32768, 32767) as i16
        };
        v.extend_from_slice(&q.to_le_bytes());
    }
    v
}

/// Development helpers (stem rendering for mix analysis). Not stable API.
#[doc(hidden)]
pub mod debug {
    use super::{Music, Sfx};

    /// Loudness (LUFS) and true peak (dBTP) of take `k` of an effect before
    /// mastering: how much limiting its target needs.
    pub fn sfx_raw_levels(s: Sfx, k: usize) -> (f32, f32) {
        let _ftz = crate::dsp::FtzGuard::new();
        let x = crate::sfx::render_raw(s, k, 0);
        (crate::meter::loudness(&x), crate::meter::true_peak_db(&x))
    }

    /// (stem name, instrument id) pairs of a track.
    pub fn stems(m: Music) -> &'static [(&'static str, usize)] {
        match m {
            Music::Menu => crate::music::menu::STEMS,
            Music::Battle => crate::music::battle::STEMS,
        }
    }

    /// Render only the instruments whose id bits are set in `mask`.
    pub fn render_music_mask(m: Music, mask: u32) -> Vec<f32> {
        let _ftz = crate::dsp::FtzGuard::new();
        match m {
            Music::Menu => crate::music::menu::render_mask(mask),
            Music::Battle => crate::music::battle::render_mask(mask),
        }
    }
}
