//! Fluxo da partida: distribuição, turnos, fim de rodada e placar.

use crate::ai;
use crate::card::{new_deck, pretty_list, Card, Rng};
use crate::rules::{find_captures, initial_table_escovas, score_round};
use crate::ui;

pub struct Config {
    pub names: Vec<String>,
    pub humans: Vec<bool>,
    pub target: u32,
    pub count_setes: bool,
    /// Cartas por jogador em cada distribuição: 3 (padrão), 9 ou 10 (só com 4 jogadores).
    pub hand_size: usize,
    /// Modo automático (todos CPU, sem pausas) — útil para testes.
    pub auto: bool,
    pub cpu_delay_ms: u64,
}

impl Config {
    pub fn num_players(&self) -> usize {
        self.names.len()
    }
}

pub use crate::rules::team_of;

pub use crate::rules::Move;

pub struct Round {
    pub deck: Vec<Card>,
    pub table: Vec<Card>,
    pub hands: Vec<Vec<Card>>,
    pub captured: [Vec<Card>; 2],
    pub escovas: [u32; 2],
    pub last_capturer: Option<usize>,
    pub dealer: usize,
    pub hand_size: usize,
}

impl Round {
    fn deal_hands(&mut self) {
        let n = self.hands.len();
        for _ in 0..self.hand_size {
            for k in 1..=n {
                let p = (self.dealer + k) % n;
                if let Some(c) = self.deck.pop() {
                    self.hands[p].push(c);
                }
            }
        }
    }

    /// Aplica a jogada e devolve (carta jogada, cartas capturadas, foi escova?).
    fn apply(&mut self, player: usize, mv: &Move) -> (Card, Vec<Card>, bool) {
        let card = self.hands[player].remove(mv.hand_idx);
        match &mv.capture {
            None => {
                self.table.push(card);
                (card, vec![], false)
            }
            Some(idx) => {
                let mut idx = idx.clone();
                idx.sort_unstable_by(|a, b| b.cmp(a));
                let mut taken: Vec<Card> = idx.iter().map(|&i| self.table.remove(i)).collect();
                taken.reverse();
                let team = team_of(player);
                let escova = self.table.is_empty();
                if escova {
                    self.escovas[team] += 1;
                }
                self.captured[team].push(card);
                self.captured[team].extend(taken.iter().copied());
                self.last_capturer = Some(player);
                (card, taken, escova)
            }
        }
    }
}

pub struct Game {
    pub config: Config,
    pub scores: [u32; 2],
    pub dealer: usize,
    pub round_no: u32,
    pub rng: Rng,
    pub log: Vec<String>,
}

impl Game {
    pub fn new(config: Config, rng: Rng) -> Self {
        let mut rng = rng;
        let dealer = rng.below(config.num_players());
        Game { config, scores: [0, 0], dealer, round_no: 0, rng, log: vec![] }
    }

    pub fn team_name(&self, team: usize) -> String {
        let names = &self.config.names;
        if names.len() == 2 {
            names[team].clone()
        } else {
            format!("{} & {}", names[team], names[team + 2])
        }
    }

    pub fn log(&mut self, msg: String) {
        if self.config.auto {
            println!("{}", ui::strip_ansi(&msg));
        }
        self.log.push(msg);
        if self.log.len() > 50 {
            self.log.remove(0);
        }
    }

    /// Roda partidas até alguma dupla atingir a meta. Retorna o vencedor.
    pub fn play(&mut self) -> usize {
        loop {
            self.play_round();
            let [a, b] = self.scores;
            let t = self.config.target;
            if (a >= t || b >= t) && a != b {
                let winner = if a > b { 0 } else { 1 };
                ui::show_winner(self, winner);
                return winner;
            }
            if a >= t && a == b {
                self.log("Empate acima da meta — joga-se mais uma rodada!".into());
            }
        }
    }

    fn play_round(&mut self) {
        self.round_no += 1;
        let n = self.config.num_players();
        let mut deck = new_deck();
        self.rng.shuffle(&mut deck);
        let mut round = Round {
            deck,
            table: vec![],
            hands: vec![vec![]; n],
            captured: [vec![], vec![]],
            escovas: [0, 0],
            last_capturer: None,
            dealer: self.dealer,
            hand_size: self.config.hand_size,
        };
        self.log.clear();
        let dealer_name = self.config.names[self.dealer].clone();
        self.log(format!("── Rodada {} · {} distribui ──", self.round_no, dealer_name));

        round.deal_hands();
        // Com 10 cartas para cada um dos 4 jogadores o baralho acaba: a mesa começa vazia.
        let table_cards = if self.config.hand_size * n >= 40 { 0 } else { 4 };
        for _ in 0..table_cards {
            let c = round.deck.pop().unwrap();
            round.table.push(c);
        }

        // Escova na mesa inicial: fica com o distribuidor.
        let e = initial_table_escovas(&round.table);
        if e > 0 {
            let team = team_of(self.dealer);
            let cards = std::mem::take(&mut round.table);
            self.log(format!(
                "Mesa inicial {} soma {} → {} faz {} escova{} de mão!",
                pretty_list(&cards),
                e * 15,
                dealer_name,
                e,
                if e > 1 { "s" } else { "" }
            ));
            round.captured[team].extend(cards);
            round.escovas[team] += e;
            round.last_capturer = Some(self.dealer);
        }

        let mut turn = (self.dealer + 1) % n;
        loop {
            if round.hands.iter().all(|h| h.is_empty()) {
                if round.deck.is_empty() {
                    break;
                }
                round.deal_hands();
                self.log(format!("Nova distribuição — restam {} cartas no baralho.", round.deck.len()));
            }

            let mv = if self.config.humans[turn] {
                ui::ask_move(self, &round, turn)
            } else {
                ai::choose_move(&round.hands[turn], &round.table)
            };
            let (card, taken, escova) = round.apply(turn, &mv);
            let name = self.config.names[turn].clone();
            let msg = if taken.is_empty() {
                format!("{} jogou {} na mesa.", name, card.pretty())
            } else if escova {
                format!(
                    "{} jogou {} e levou {} — \x1b[1;32mESCOVA!\x1b[0m",
                    name,
                    card.pretty(),
                    pretty_list(&taken)
                )
            } else {
                format!("{} jogou {} e levou {}", name, card.pretty(), pretty_list(&taken))
            };
            self.log(msg);
            if !self.config.humans[turn] && !self.config.auto {
                ui::render(self, &round, None);
                std::thread::sleep(std::time::Duration::from_millis(self.config.cpu_delay_ms));
            }
            turn = (turn + 1) % n;
        }

        // Sobras da mesa vão para quem capturou por último (não conta como escova).
        if !round.table.is_empty() {
            let who = round.last_capturer.unwrap_or(self.dealer);
            let cards = std::mem::take(&mut round.table);
            self.log(format!(
                "Sobras da mesa {} vão para {} (última captura).",
                pretty_list(&cards),
                self.config.names[who]
            ));
            round.captured[team_of(who)].extend(cards);
        }

        debug_assert_eq!(round.captured[0].len() + round.captured[1].len(), 40);
        let lines = score_round(&round.captured, round.escovas, self.config.count_setes);
        for l in &lines {
            self.scores[0] += l.points[0];
            self.scores[1] += l.points[1];
        }
        ui::show_round_summary(self, &lines);
        self.dealer = (self.dealer + 1) % n;
    }
}

/// Usado pela interface: lista de capturas possíveis para uma carta.
pub fn captures_for(card: Card, table: &[Card]) -> Vec<Vec<usize>> {
    find_captures(card, table)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto_config(players: usize, seed: u64) -> Config {
        Config {
            names: (1..=players).map(|i| format!("CPU {}", i)).collect(),
            humans: vec![false; players],
            target: 21,
            count_setes: true,
            hand_size: if players == 4 { [3, 9, 10][seed as usize % 3] } else { 3 },
            auto: true,
            cpu_delay_ms: 0,
        }
    }

    #[test]
    fn full_games_finish_and_conserve_cards() {
        for players in [2, 4] {
            for seed in 0..20 {
                let mut g = Game::new(auto_config(players, seed), Rng::new(seed));
                let w = g.play();
                assert!(w < 2);
                assert!(g.scores[w] >= 21);
            }
        }
    }
}
