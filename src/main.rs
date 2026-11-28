mod game;
mod ui;

use escova15::{ai, card, rules};

use card::Rng;
use game::{Config, Game};

#[cfg(windows)]
fn enable_windows_ansi() -> bool {
    type Handle = *mut core::ffi::c_void;
    unsafe extern "system" {
        fn GetStdHandle(n: u32) -> Handle;
        fn GetConsoleMode(h: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: Handle, mode: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(h, &mut mode) == 0 {
            return false;
        }
        SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

fn main() {
    #[cfg(windows)]
    if !enable_windows_ansi() {
        card::set_color(false);
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let value = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();

    if has("--help") || has("-h") {
        println!("Escova 15 — jogo de cartas no terminal\n");
        println!("Uso: escova15 [opções]");
        println!("  --sem-cor          desativa cores ANSI");
        println!("  --seed N           semente fixa do embaralhamento");
        println!("  --auto [2|4]       partida só entre CPUs (demonstração)");
        println!("  --cartas 3|9|10    cartas por jogador no modo --auto com 4 jogadores");
        return;
    }

    if has("--sem-cor") || std::env::var_os("NO_COLOR").is_some() {
        card::set_color(false);
    }
    let rng = match value("--seed").and_then(|s| s.parse().ok()) {
        Some(seed) => Rng::new(seed),
        None => Rng::from_time(),
    };

    let config = if has("--auto") {
        card::set_color(false);
        let players = if value("--auto").as_deref() == Some("4") { 4 } else { 2 };
        Config {
            names: (1..=players).map(|i| format!("CPU {}", i)).collect(),
            humans: vec![false; players],
            target: 21,
            count_setes: true,
            hand_size: value("--cartas").and_then(|v| v.parse().ok()).filter(|v| players == 4 && [9, 10].contains(v)).unwrap_or(3),
            auto: true,
            cpu_delay_ms: 0,
        }
    } else {
        ui::setup()
    };

    let auto = config.auto;
    Game::new(config, rng).play();
    if !auto {
        print!("\nPressione Enter para sair...");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
    }
}
