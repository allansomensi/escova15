//! Unit tests: numerical sanity, levels, clicks, loop seams, timing.

use crate::analysis::*;
use crate::*;
use std::time::Instant;

const SR: f32 = SAMPLE_RATE as f32;

#[test]
fn sfx_list_is_complete_and_unique() {
    let mut seen = std::collections::HashSet::new();
    for s in Sfx::ALL {
        assert!(seen.insert(*s), "{s:?} listed twice");
    }
    assert_eq!(Sfx::ALL.len(), 47);
}

/// Every take of every effect: finite, silent at both ends (no clicks), no DC, band
/// limited, at its level in the mix and under its true-peak ceiling.
#[test]
fn sfx_are_clean_and_levelled() {
    for &s in Sfx::ALL {
        let t = Instant::now();
        let takes = render_sfx_takes(s);
        let dt = t.elapsed().as_secs_f32();
        assert_eq!(takes.len(), s.takes(), "{s:?}: takes");
        let target = crate::sfx::target(s);
        let (ceiling, _) = crate::sfx::ceiling(s);
        for (k, x) in takes.iter().enumerate() {
            let st = stats(x, 1, SR);
            assert!(!st.nan, "{s:?}/{k}: NaN/inf");
            assert!(x.len() > 400, "{s:?}/{k}: too short");
            let tp = true_peak_db(x);
            assert!(tp <= ceiling + 0.05, "{s:?}/{k}: true peak {tp:.2} dBTP over {ceiling}");
            assert!(st.dc.abs() < 0.002, "{s:?}/{k}: DC {:.5}", st.dc);
            assert!(st.first < 1e-4 && st.last < 1e-4, "{s:?}/{k}: edge samples {} {}", st.first, st.last);
            assert!(st.tail5 < 0.05 * st.peak, "{s:?}/{k}: end not faded ({:.3} of the peak)", st.tail5 / st.peak);
            // a step anywhere would spray energy far above what any voice plays
            let hf = energy_above(x, SR, 12_000.0);
            assert!(hf < 0.002, "{s:?}/{k}: {:.2}% of the energy above 12 kHz", hf * 100.0);
            let l = loudness(x);
            assert!((l - target).abs() < 0.8, "{s:?}/{k}: {l:.1} LUFS, its level is {target}");
        }
        // generous bound for unoptimised CI; release takes a few ms per effect
        assert!(dt < 3.0, "{s:?}: render took {dt:.3}s");
    }
}

#[test]
fn sfx_are_deterministic() {
    for &s in &[Sfx::UiTap, Sfx::CardDeal, Sfx::Escova, Sfx::ChestLand, Sfx::PointWon] {
        assert_eq!(render_sfx_takes(s), render_sfx_takes(s), "{s:?} not deterministic");
    }
    assert_eq!(render_sfx(Sfx::CardPlace), render_sfx_takes(Sfx::CardPlace)[0]);
}

/// The takes of a sound are audibly different renders of it, at the same loudness.
#[test]
fn takes_differ_at_the_same_level() {
    for &s in Sfx::ALL.iter().filter(|s| s.takes() > 1) {
        let takes = render_sfx_takes(s);
        let l: Vec<f32> = takes.iter().map(|x| loudness(x)).collect();
        let spread = l.iter().cloned().fold(f32::MIN, f32::max) - l.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread < 0.3, "{s:?}: takes {spread:.2} LU apart");
        for a in 0..takes.len() {
            for b in a + 1..takes.len() {
                let (x, y) = (&takes[a], &takes[b]);
                let n = x.len().max(y.len());
                let at = |v: &[f32], i: usize| v.get(i).copied().unwrap_or(0.0);
                let diff: f64 = (0..n).map(|i| ((at(x, i) - at(y, i)) as f64).powi(2)).sum();
                let own: f64 = x.iter().map(|&v| (v as f64).powi(2)).sum();
                assert!(diff > 0.1 * own, "{s:?}: takes {a} and {b} are nearly the same sound");
            }
        }
    }
}

/// The rising runs (points won, stars) climb.
#[test]
fn rising_runs_rise() {
    for s in [Sfx::PointWon, Sfx::Star] {
        assert!(matches!(s.order(), TakeOrder::Rising { .. }), "{s:?}");
        let c: Vec<f32> = render_sfx_takes(s).iter().map(|x| centroid(x, SR)).collect();
        assert!(c.windows(2).all(|w| w[1] > w[0]), "{s:?}: centroids {c:?} do not rise");
    }
}

/// The sounds of the cards and the interface are soft (no harsh highs) and short.
#[test]
fn foley_is_soft_and_short() {
    let foley = [
        Sfx::UiTap,
        Sfx::UiBack,
        Sfx::UiToggle,
        Sfx::UiError,
        Sfx::CardDeal,
        Sfx::CardPlace,
        Sfx::CardFlip,
        Sfx::CardSelect,
        Sfx::CardDeselect,
        Sfx::Sweep,
        Sfx::TimerTick,
        Sfx::ScoreTick,
    ];
    for s in foley {
        for (k, x) in render_sfx_takes(s).iter().enumerate() {
            let st = stats(x, 1, SR);
            assert!(st.centroid < 3500.0, "{s:?}/{k}: centroid {:.0} Hz", st.centroid);
            let hi = energy_above(x, SR, 6000.0);
            assert!(hi < 0.04, "{s:?}/{k}: {:.1}% of the energy above 6 kHz", hi * 100.0);
            assert!(st.seconds < 0.4, "{s:?}/{k}: {:.2}s", st.seconds);
        }
    }
    let tick = stats(&render_sfx(Sfx::ScoreTick), 1, SR);
    assert!(tick.seconds <= 0.06, "ScoreTick {:.3}s", tick.seconds);
}

/// The mix: the big moments stand well above the musical cues, which stand above the
/// sounds of the table.
#[test]
fn big_moments_stand_out() {
    let loud = |s| loudness(&render_sfx(s));
    let foley = [Sfx::UiTap, Sfx::UiBack, Sfx::CardDeal, Sfx::CardPlace, Sfx::CardFlip, Sfx::ScoreTick, Sfx::TimerTick, Sfx::CardSelect];
    let foley = foley.map(loud).iter().cloned().fold(f32::MIN, f32::max);
    let cue = [Sfx::Capture, Sfx::PointWon, Sfx::Coin].map(loud).iter().cloned().fold(f32::MIN, f32::max);
    assert!(cue > foley + 6.0, "cues {cue:.1} LUFS not well above the table ({foley:.1})");
    for big in [Sfx::Escova, Sfx::Victory, Sfx::RevealLegendary, Sfx::LevelUp, Sfx::SetteBello, Sfx::ChestOpen, Sfx::BelloEscovado] {
        let l = loud(big);
        assert!(l > cue + 4.0, "{big:?} loudness {l:.1} not well above the cues ({cue:.1})");
    }
}

/// Sounds that play together, at full effects volume, stay under full scale: a fast
/// deal, a row of the score with its point, a sweep into the settebello and an escova.
#[test]
fn mix_has_headroom() {
    let t = render_sfx_takes;
    // forty cards, one every 45 ms, each take in turn and up to its volume spread
    let deal = t(Sfx::CardDeal);
    let up = 10f32.powf(Sfx::CardDeal.volume_spread() / 20.0);
    let ev: Vec<(f32, &[f32], f32)> = (0..40).map(|k| (k as f32 * 0.045, deal[k % deal.len()].as_slice(), up)).collect();
    let tp = true_peak_db(&mix_events(&ev, SR));
    assert!(tp < -1.0, "fast deal peaks at {tp:.2} dBTP");
    // the summary rows: a tick and a point won every 0.3 s
    let (tick, point) = (t(Sfx::ScoreTick), t(Sfx::PointWon));
    let ev: Vec<(f32, &[f32], f32)> = (0..4).flat_map(|k| [(k as f32 * 0.3, tick[k % tick.len()].as_slice(), 1.0), (k as f32 * 0.3, point[k].as_slice(), 1.0)]).collect();
    let tp = true_peak_db(&mix_events(&ev, SR));
    assert!(tp < -1.0, "score rows peak at {tp:.2} dBTP");
    // the table's timing (scenes/table): highlight, sweep, settebello, escova
    let (sel, sweep, sb, esc) = (t(Sfx::CardSelect), t(Sfx::Sweep), t(Sfx::SetteBello), t(Sfx::Escova));
    let tp = true_peak_db(&mix_events(&[(0.0, &sel[0], 1.0), (0.42, &sweep[0], 1.0), (0.52, &sb[0], 1.0), (1.32, &esc[0], 1.0)], SR));
    assert!(tp < -0.3, "sweep, settebello and escova peak at {tp:.2} dBTP");
    let cap = t(Sfx::Capture);
    let tp = true_peak_db(&mix_events(&[(0.0, &sel[0], 1.0), (0.42, &cap[0], 1.0), (0.57, &esc[0], 1.0)], SR));
    assert!(tp < -0.3, "capture and escova peak at {tp:.2} dBTP");
    // an escova with the settebello: the sweep, then its own fanfare
    let be = t(Sfx::BelloEscovado);
    let tp = true_peak_db(&mix_events(&[(0.0, &sel[0], 1.0), (0.42, &sweep[0], 1.0), (0.52, &be[0], 1.0)], SR));
    assert!(tp < -0.3, "sweep and bello escovado peak at {tp:.2} dBTP");
}

/// The mixer keeps every take as stereo f32 (8 bytes a frame): keep the effects under a
/// minute of audio (about 20 MB).
#[test]
fn sfx_memory_budget() {
    let frames: usize = Sfx::ALL.iter().flat_map(|&s| render_sfx_takes(s)).map(|x| x.len()).sum();
    let secs = frames as f32 / SR;
    assert!(secs < 50.0, "{secs:.1} s of effects");
}

#[test]
fn durations_match_brief() {
    let d = |s| stats(&render_sfx(s), 1, SR).seconds;
    assert!((1.3..=2.1).contains(&d(Sfx::Escova)), "Escova {}", d(Sfx::Escova));
    assert!((0.8..=1.4).contains(&d(Sfx::SetteBello)));
    assert!((2.2..=3.0).contains(&d(Sfx::BelloEscovado)), "BelloEscovado {}", d(Sfx::BelloEscovado));
    assert!((3.0..=4.2).contains(&d(Sfx::Victory)));
    assert!((2.0..=3.1).contains(&d(Sfx::Defeat)));
    assert!((1.2..=1.8).contains(&d(Sfx::LevelUp)));
    assert!((1.7..=2.7).contains(&d(Sfx::RevealLegendary)));
    assert!((0.6..=1.1).contains(&d(Sfx::Shuffle)), "Shuffle {}", d(Sfx::Shuffle));
}

#[test]
fn wav_headers() {
    let w = wav_mono(&[0.0, 0.5, -0.5]);
    assert_eq!(&w[0..4], b"RIFF");
    assert_eq!(&w[8..12], b"WAVE");
    assert_eq!(w.len(), 44 + 6);
    assert_eq!(u16::from_le_bytes([w[22], w[23]]), 1);
    let w = wav_stereo(&[0.0, 0.0, 1.0, -1.0]);
    assert_eq!(u16::from_le_bytes([w[22], w[23]]), 2);
    assert_eq!(u32::from_le_bytes([w[24], w[25], w[26], w[27]]), SAMPLE_RATE);
    assert_eq!(w.len(), 44 + 8);
    assert_eq!(i16::from_le_bytes([w[48], w[49]]), 32767);
    assert_eq!(i16::from_le_bytes([w[50], w[51]]), -32767);
}

#[test]
fn scores_parse_and_align() {
    // bar lines are asserted inside the parser
    let _ = crate::music::menu::melody_events();
    let _ = crate::music::battle::melodies();
    let m = crate::music::menu::chart();
    assert!((m.last().unwrap().t + m.last().unwrap().d - 112.0).abs() < 1e-3);
    let b = crate::music::battle::chart();
    assert!((b.last().unwrap().t + b.last().unwrap().d - 168.0).abs() < 1e-3);
}

#[test]
fn music_loops_are_clean_and_seamless() {
    for &m in Music::ALL {
        let t = Instant::now();
        let x = render_music(m);
        let dt = t.elapsed().as_secs_f32();
        assert_eq!(x.len() % 2, 0);
        let st = stats(&x, 2, SR);
        assert!(!st.nan, "{m:?}: NaN");
        assert!((48.0..=64.0).contains(&st.seconds), "{m:?}: {:.1}s", st.seconds);
        assert!(st.peak_db > -1.2 && st.peak_db < -0.8, "{m:?}: peak {:.2}", st.peak_db);
        assert!(st.dc.abs() < 0.002, "{m:?}: DC {}", st.dc);
        assert!(st.rms_db > -24.0 && st.rms_db < -10.0, "{m:?}: rms {:.1}", st.rms_db);
        let seam = seam_ratio(&x);
        assert!(seam < 1.0, "{m:?}: loop seam stands out ({seam:.2})");
        // level just before and after the loop point should be comparable
        let end = window_rms_db(&x, SR, st.seconds - 0.5, st.seconds);
        let start = window_rms_db(&x, SR, 0.0, 0.5);
        assert!((end - start).abs() < 8.0, "{m:?}: level jump at loop {end:.1} vs {start:.1}");
        assert!(dt < 20.0, "{m:?}: render took {dt:.2}s");
    }
}

#[test]
fn plucked_strings_are_in_tune() {
    use crate::dsp::Rng;
    use crate::inst::*;
    let _ftz = crate::dsp::FtzGuard::new();
    let mut s = KsScratch::default();
    let mut rng = Rng::new(7);
    // mandolin, guitar, pizzicato and bass loss settings
    for &(damp, bright) in &[(0.1f32, 0.82f32), (0.36, 0.5), (0.3, 0.7), (0.45, 0.3)] {
        for &f in &[55.0f32, 98.0, 196.0, 293.66, 440.0, 659.25, 987.77] {
            let mut buf = vec![0f32; 22050];
            let p = Pluck { freq: f, t60: 3.0, bright, damp, pick: 0.2, hold: usize::MAX, mute_t60: 0.1 };
            ks(&mut buf, &p, &[(0, 1.0)], &mut rng, &mut s);
            let est = pitch(&buf[4410..4410 + 8192], SR, f * 0.7, f * 1.4);
            let err = 1200.0 * (est / f).log2();
            assert!(err.abs() < 4.0, "KS {f} Hz (damp {damp}) measured {est:.2} Hz ({err:+.1} cents)");
        }
    }
}

#[test]
fn ambiences_are_clean_level_and_seamless() {
    for &a in Ambience::ALL {
        let t = Instant::now();
        let x = render_ambience(a);
        let dt = t.elapsed().as_secs_f32();
        let st = stats(&x, 2, SR);
        assert!(!st.nan, "{a:?}: NaN/inf");
        assert_eq!(x.len(), 2 * 20 * SAMPLE_RATE as usize, "{a:?}: not a 20 s loop");
        assert!(st.dc.abs() < 0.002, "{a:?}: DC {:.5}", st.dc);
        assert!(st.peak_db < -1.0, "{a:?}: peak {:.2} dBFS", st.peak_db);
        let rms = window_rms_db(&x, SR, 0.0, 20.0);
        assert!((rms + 24.0).abs() < 1.5, "{a:?}: loudness {rms:.1} dBFS");
        let seam = seam_ratio(&x);
        assert!(seam < 1.0, "{a:?}: loop seam stands out ({seam:.2})");
        assert!(dt < 8.0, "{a:?}: render took {dt:.2}s");
    }
    assert_eq!(Ambience::of_venue(7), Some(Ambience::Train));
    assert_eq!(Ambience::of_venue(10), None);
}

#[test]
#[ignore]
fn ambience_report() {
    for &a in Ambience::ALL {
        let x = render_ambience(a);
        let m = mono(&x, 2);
        let b = bands(&m, SR);
        let c = centroid(&m, SR);
        let w: Vec<String> = (0..10).map(|k| format!("{:.0}", window_rms_db(&x, SR, k as f32 * 2.0, k as f32 * 2.0 + 2.0))).collect();
        println!("{a:?}: centroid {c:.0} Hz, bands {:?}, rms/2s {}", b.map(|v| (v * 100.0).round() / 100.0), w.join(" "));
    }
}
