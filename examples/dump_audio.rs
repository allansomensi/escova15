//! Grava os sons sintetizados em WAV (para conferência): cargo run --release --example dump_audio -- DIR
use escova15::synth::{music, sfx, wav, Sfx};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir).unwrap();
    for s in Sfx::ALL {
        let b = sfx(s);
        std::fs::write(format!("{}/{:?}.wav", dir, s), wav(&b, None)).unwrap();
    }
    let t = std::time::Instant::now();
    let (l, r) = music();
    eprintln!("música: {:.1} s gerada em {:?}", l.len() as f32 / 44100.0, t.elapsed());
    std::fs::write(format!("{}/music.wav", dir), wav(&l, Some(&r))).unwrap();
}
