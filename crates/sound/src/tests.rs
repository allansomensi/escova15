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
    assert_eq!(Sfx::ALL.len(), 44);
}

#[test]
fn sfx_are_clean() {
    for &s in Sfx::ALL {
        let t = Instant::now();
        let x = render_sfx(s);
        let dt = t.elapsed().as_secs_f32();
        let st = stats(&x, 1, SR);
        assert!(!st.nan, "{s:?}: NaN/inf");
        assert!(x.len() > 400, "{s:?}: too short");
        assert!(st.peak_db > -1.2 && st.peak_db < -0.8, "{s:?}: peak {:.2} dBFS", st.peak_db);
        assert!(st.dc.abs() < 0.004, "{s:?}: DC {:.5}", st.dc);
        assert!(st.first < 0.01 && st.last < 0.01, "{s:?}: edge samples {} {}", st.first, st.last);
        assert!(st.tail5 < 0.05, "{s:?}: end not faded ({:.3})", st.tail5);
        // generous bound for unoptimised CI; release target is < 30 ms
        assert!(dt < 0.5, "{s:?}: render took {dt:.3}s");
    }
}

#[test]
fn sfx_are_deterministic() {
    for &s in &[Sfx::UiTap, Sfx::Escova, Sfx::ChestLand, Sfx::RevealLegendary] {
        assert_eq!(render_sfx(s), render_sfx(s), "{s:?} not deterministic");
    }
}

#[test]
fn ui_sounds_are_not_shrill_and_are_short() {
    let ui = [Sfx::UiTap, Sfx::UiBack, Sfx::UiToggle, Sfx::UiError, Sfx::CardDeal, Sfx::CardPlace, Sfx::TimerTick, Sfx::ScoreTick];
    for s in ui {
        let x = render_sfx(s);
        let st = stats(&x, 1, SR);
        assert!(st.centroid < 3500.0, "{s:?}: centroid {:.0} Hz", st.centroid);
        assert!(st.seconds < 0.4, "{s:?}: {:.2}s", st.seconds);
    }
    let tick = stats(&render_sfx(Sfx::ScoreTick), 1, SR);
    assert!(tick.seconds <= 0.06, "ScoreTick {:.3}s", tick.seconds);
}

#[test]
fn big_moments_are_louder_than_ticks() {
    // momentary loudness (max 300 ms RMS) with every buffer at the same peak
    let loud = |s| stats(&render_sfx(s), 1, SR).loud_db;
    let small = [Sfx::UiTap, Sfx::UiBack, Sfx::ScoreTick, Sfx::TimerTick, Sfx::CardSelect].map(loud);
    let small = small.iter().cloned().fold(f32::MIN, f32::max);
    for big in [Sfx::Escova, Sfx::Victory, Sfx::RevealLegendary, Sfx::LevelUp, Sfx::SetteBello, Sfx::ChestOpen] {
        let l = loud(big);
        assert!(l > small + 4.0, "{big:?} loudness {l:.1} dB not well above UI ticks ({small:.1} dB)");
    }
}

#[test]
fn durations_match_brief() {
    let d = |s| stats(&render_sfx(s), 1, SR).seconds;
    assert!((1.3..=2.1).contains(&d(Sfx::Escova)), "Escova {}", d(Sfx::Escova));
    assert!((0.8..=1.4).contains(&d(Sfx::SetteBello)));
    assert!((3.0..=4.2).contains(&d(Sfx::Victory)));
    assert!((2.0..=3.1).contains(&d(Sfx::Defeat)));
    assert!((1.2..=1.8).contains(&d(Sfx::LevelUp)));
    assert!((1.7..=2.7).contains(&d(Sfx::RevealLegendary)));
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
