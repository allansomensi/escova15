//! Interface de terminal.

use std::io::{self, BufRead, Write};

use crate::card::{color_enabled, pretty_list};
use crate::game::{Config, Game, Move, Round};
use crate::rules::{table_sum, ScoreLine};

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn paint(s: &str, code: &str) -> String {
    if color_enabled() {
        format!("\x1b[{}m{}\x1b[0m", code, s)
    } else {
        s.to_string()
    }
}

fn out(s: &str) {
    if color_enabled() {
        println!("{}", s);
    } else {
        println!("{}", strip_ansi(s));
    }
}

fn clear() {
    if color_enabled() {
        print!("\x1b[2J\x1b[H");
    } else {
        println!("\n\n");
    }
    let _ = io::stdout().flush();
}

fn read_line() -> String {
    let _ = io::stdout().flush();
    let mut s = String::new();
    match io::stdin().lock().read_line(&mut s) {
        Ok(0) | Err(_) => {
            println!("\nAté a próxima!");
            std::process::exit(0);
        }
        Ok(_) => s.trim().to_string(),
    }
}

fn prompt(msg: &str) -> String {
    print!("{}", msg);
    read_line()
}

fn wait_enter(msg: &str) {
    prompt(&paint(msg, "2"));
}

pub fn show_rules() {
    clear();
    out(&paint("═══ REGRAS DA ESCOVA 15 ═══", "1;36"));
    out(
        "
• Baralho de 40 cartas: Ouros, Copas, Espadas e Paus.
  Napolitano: Ás=1, 2 a 7 = número, Fante=8, Cavalo=9, Rei=10.
  Espanhol (sem 8 e 9): Sota (10) vale 8, Cavalo (11) vale 9, Rei (12) vale 10.
• Cada jogador recebe 3 cartas e 4 vão para a mesa. Com 4 jogadores também
  dá para distribuir 9 cartas (uma única mão) ou 10 cartas (todo o baralho,
  e a mesa começa vazia).
  Se as 4 cartas da mesa somarem 15, o distribuidor leva e marca 1 escova;
  se somarem 30 (dois grupos de 15), marca 2 escovas.
• Na sua vez, jogue uma carta. Se ela, somada a uma ou mais cartas da mesa,
  der exatamente 15, você leva essas cartas. Senão, ela fica na mesa.
  Quando houver mais de uma combinação, você escolhe qual levar.
• Limpar a mesa inteira é ESCOVA: vale 1 ponto na hora.
• Acabando as mãos, distribuem-se mais 3 cartas para cada um (a mesa não
  recebe). No fim do baralho, as cartas que sobraram na mesa ficam com quem
  fez a última captura (não conta escova).
• 4 jogadores: duplas fixas — jogadores 1 e 3 contra 2 e 4.

PONTUAÇÃO AO FIM DE CADA RODADA (1 ponto cada; empate ninguém marca):
  – Cada escova
  – Maioria de cartas (mais de 20)
  – Maioria de ouros (6 ou mais)
  – Sete Belo (7 de Ouros)
  – Maioria de setes (3 ou mais)          [opcional]
  – Primeira: soma da melhor carta de cada naipe, com os valores
      7=21  6=18  Ás=16  5=15  4=14  3=13  2=12  Fante/Cavalo/Rei=10
    É preciso ter ao menos uma carta de cada naipe para concorrer.

Vence quem atingir a meta de pontos (padrão 21). Empatou acima da meta?
Joga-se mais uma rodada.
",
    );
    wait_enter("Pressione Enter para voltar...");
}

pub fn setup() -> Config {
    clear();
    out(&paint("╔══════════════════════════════╗", "1;36"));
    out(&paint("║        E S C O V A   1 5     ║", "1;36"));
    out(&paint("╚══════════════════════════════╝", "1;36"));
    println!();
    loop {
        let r = prompt("Digite 'r' para ver as regras ou Enter para começar: ");
        if r.eq_ignore_ascii_case("r") {
            show_rules();
            clear();
        } else {
            break;
        }
    }

    let players = loop {
        let r = prompt("Número de jogadores (2 ou 4) [2]: ");
        match r.as_str() {
            "" | "2" => break 2,
            "4" => break 4,
            _ => out("Escolha 2 ou 4."),
        }
    };
    if players == 4 {
        out(&paint("Duplas: jogadores 1 e 3 contra jogadores 2 e 4.", "2"));
    }

    let mut names = Vec::new();
    let mut humans = Vec::new();
    for i in 0..players {
        let default_human = i == 0;
        let human = loop {
            let r = prompt(&format!(
                "Jogador {} é (h)umano ou (c)omputador? [{}]: ",
                i + 1,
                if default_human { "h" } else { "c" }
            ));
            match r.to_lowercase().as_str() {
                "" => break default_human,
                "h" => break true,
                "c" => break false,
                _ => {}
            }
        };
        let name = if human {
            let default = if i == 0 { "Você".to_string() } else { format!("Jogador {}", i + 1) };
            let r = prompt(&format!("  Nome [{}]: ", default));
            if r.is_empty() { default } else { r }
        } else {
            format!("CPU {}", i + 1)
        };
        names.push(name);
        humans.push(human);
    }

    let hand_size = if players == 4 {
        loop {
            let r = prompt("Cartas por jogador: 3 (com reposição), 9 (mão única) ou 10 (todo o baralho, mesa vazia) [3]: ");
            match r.as_str() {
                "" | "3" => break 3,
                "9" => break 9,
                "10" => break 10,
                _ => out("Escolha 3, 9 ou 10."),
            }
        }
    } else {
        3
    };

    let deck = loop {
        let r = prompt("Baralho (n)apolitano ou (e)spanhol? [n]: ");
        match r.to_lowercase().as_str() {
            "" | "n" => break crate::card::Deck::Napolitano,
            "e" => break crate::card::Deck::Espanhol,
            _ => {}
        }
    };
    crate::card::set_deck(deck);

    let target = loop {
        let r = prompt("Meta de pontos [21]: ");
        if r.is_empty() {
            break 21;
        }
        match r.parse::<u32>() {
            Ok(v) if v > 0 => break v,
            _ => out("Digite um número positivo."),
        }
    };

    let count_setes = loop {
        let r = prompt("Contar ponto de maioria de setes? (s/n) [s]: ");
        match r.to_lowercase().as_str() {
            "" | "s" => break true,
            "n" => break false,
            _ => {}
        }
    };

    Config { names, humans, target, count_setes, hand_size, auto: false, cpu_delay_ms: 900 }
}

/// Desenha a mesa. `viewer` = jogador cuja mão aparece; se `None`, mostra a mão
/// do único humano (quando houver exatamente um).
pub fn render(game: &Game, round: &Round, viewer: Option<usize>) {
    if game.config.auto {
        return;
    }
    let cfg = &game.config;
    let viewer = viewer.or_else(|| {
        let hs: Vec<usize> = (0..cfg.num_players()).filter(|&i| cfg.humans[i]).collect();
        if hs.len() == 1 { Some(hs[0]) } else { None }
    });

    clear();
    out(&format!(
        "{}  Rodada {} · Meta {} pontos",
        paint("═══ ESCOVA 15 ═══", "1;36"),
        game.round_no,
        cfg.target
    ));
    out(&format!(
        "Placar: {} {}  ×  {} {}",
        game.team_name(0),
        paint(&game.scores[0].to_string(), "1;32"),
        paint(&game.scores[1].to_string(), "1;32"),
        game.team_name(1)
    ));
    for t in 0..2 {
        out(&paint(
            &format!(
                "  {}: {} cartas recolhidas, {} escova(s) nesta rodada",
                game.team_name(t),
                round.captured[t].len(),
                round.escovas[t]
            ),
            "2",
        ));
    }
    let seats: Vec<String> = (0..cfg.num_players())
        .map(|i| {
            let mark = if i == round.dealer { "*" } else { "" };
            format!("{}{} ({} na mão)", cfg.names[i], mark, round.hands[i].len())
        })
        .collect();
    out(&paint(&format!("  {}   · baralho: {}   (* distribuidor)", seats.join(" | "), round.deck.len()), "2"));
    println!();

    if round.table.is_empty() {
        out(&format!("MESA: {}", paint("(vazia)", "2")));
    } else {
        out(&format!("MESA (soma {}):  {}", table_sum(&round.table), pretty_list(&round.table)));
    }
    println!();

    out(&paint("Últimas jogadas:", "4"));
    let start = game.log.len().saturating_sub(7);
    for l in &game.log[start..] {
        out(&format!("  {}", l));
    }
    println!();

    if let Some(v) = viewer {
        let hand: Vec<String> = round.hands[v]
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{}) {}", i + 1, c.pretty()))
            .collect();
        out(&format!("Mão de {}:  {}", cfg.names[v], hand.join("   ")));
        if cfg.num_players() == 4 && !cfg.humans[(v + 2) % 4] {
            out(&paint(&format!("Parceiro: {}", cfg.names[(v + 2) % 4]), "2"));
        }
    }
}

pub fn ask_move(game: &Game, round: &Round, player: usize) -> Move {
    let cfg = &game.config;
    let human_count = cfg.humans.iter().filter(|&&h| h).count();
    if human_count > 1 {
        clear();
        out(&format!("Vez de {} — os outros não olhem!", paint(&cfg.names[player], "1;33")));
        wait_enter("Pressione Enter quando estiver pronto...");
    }

    let hand = &round.hands[player];
    loop {
        render(game, round, Some(player));
        println!();
        let r = prompt(&format!(
            "Escolha a carta (1-{}), 'r' regras, 's' sair: ",
            hand.len()
        ));
        match r.to_lowercase().as_str() {
            "r" => {
                show_rules();
                continue;
            }
            "s" => {
                if prompt("Tem certeza que quer sair? (s/n): ").eq_ignore_ascii_case("s") {
                    println!("Até a próxima!");
                    std::process::exit(0);
                }
                continue;
            }
            _ => {}
        }
        let idx = match r.parse::<usize>() {
            Ok(i) if i >= 1 && i <= hand.len() => i - 1,
            _ => continue,
        };
        let card = hand[idx];
        if round.table.is_empty() {
            return Move { hand_idx: idx, capture: None };
        }
        // sem sugestões: o jogador escolhe as cartas da mesa e a conta é dele
        println!();
        let nums: Vec<String> = round.table.iter().enumerate().map(|(i, c)| format!("{}) {}", i + 1, c.pretty())).collect();
        out(&format!("Mesa:  {}", nums.join("   ")));
        loop {
            let r = prompt(&format!(
                "Com {}: números das cartas da mesa para juntar (ex.: 1 3), Enter = baixar na mesa, 'v' = voltar: ",
                card.pretty()
            ));
            if r.eq_ignore_ascii_case("v") {
                break;
            }
            if r.is_empty() {
                return Move { hand_idx: idx, capture: None };
            }
            let mut picks: Vec<usize> = Vec::new();
            let mut ok = true;
            for tok in r.split(|c: char| c == ' ' || c == ',').filter(|t| !t.is_empty()) {
                match tok.parse::<usize>() {
                    Ok(i) if i >= 1 && i <= round.table.len() && !picks.contains(&(i - 1)) => picks.push(i - 1),
                    _ => ok = false,
                }
            }
            if !ok || picks.is_empty() {
                out("Digite números válidos da mesa, sem repetir.");
                continue;
            }
            let sum: u32 = picks.iter().map(|&i| round.table[i].value() as u32).sum::<u32>() + card.value() as u32;
            if sum != 15 {
                out(&paint("A soma precisa dar exatamente 15.", "1;31"));
                continue;
            }
            picks.sort_unstable();
            return Move { hand_idx: idx, capture: Some(picks) };
        }
    }
}

pub fn show_round_summary(game: &Game, lines: &[ScoreLine]) {
    if !game.config.auto {
        clear();
        out(&paint("Últimas jogadas:", "4"));
        let start = game.log.len().saturating_sub(4);
        for l in &game.log[start..] {
            out(&format!("  {}", l));
        }
        println!();
    }
    let n0 = game.team_name(0);
    let n1 = game.team_name(1);
    let w = n0.chars().count().max(n1.chars().count()).max(8);
    out(&paint(&format!("══ Fim da rodada {} ══", game.round_no), "1;36"));
    out(&format!("{:<22} {:>w$}   {:>w$}", "", n0, n1, w = w));
    let mut tot = [0, 0];
    for l in lines {
        tot[0] += l.points[0];
        tot[1] += l.points[1];
        let cell = |t: usize| {
            let txt = format!("{} {}", l.detail_pt(t), if l.points[t] > 0 { format!("+{}", l.points[t]) } else { "  ".into() });
            txt
        };
        out(&format!("{:<22} {:>w$}   {:>w$}", l.label_pt(), cell(0), cell(1), w = w));
    }
    out(&format!("{:<22} {:>w$}   {:>w$}", "Pontos na rodada", tot[0], tot[1], w = w));
    out(&paint(
        &format!("{:<22} {:>w$}   {:>w$}", "PLACAR GERAL", game.scores[0], game.scores[1], w = w),
        "1;32",
    ));
    println!();
    if !game.config.auto {
        wait_enter("Pressione Enter para continuar...");
    }
}

pub fn show_winner(game: &Game, team: usize) {
    let name = game.team_name(team);
    let verb = if game.config.num_players() == 4 { "venceram" } else { "venceu" };
    out(&paint(
        &format!(
            "★ {} {} por {} a {} em {} rodada(s)! ★",
            name,
            verb,
            game.scores[team],
            game.scores[1 - team],
            game.round_no
        ),
        "1;33",
    ));
}
