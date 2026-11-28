//! Motor autoritativo de uma partida de Escova. Usado pelo jogo offline e pelo
//! servidor online. Cada ação gera uma lista de [`Event`]s que a interface anima;
//! [`Event::for_viewer`] esconde as cartas que um jogador não pode ver.

use serde::{Deserialize, Serialize};

use crate::ai::{self, Knowledge, Level};
use crate::card::{new_deck, Card, Rng};
use crate::rules::{initial_table_escovas, score_round, team_of, ScoreLine};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchConfig {
    /// 2 ou 4 jogadores.
    pub players: usize,
    /// Pontos para vencer.
    pub target: u32,
    /// Contar o ponto da maioria dos setes.
    pub setes: bool,
    /// Cartas por jogador em cada distribuição (3; com 4 jogadores também 9 ou 10).
    pub hand_size: usize,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig { players: 2, target: 21, setes: true, hand_size: 3 }
    }
}

impl MatchConfig {
    pub fn sanitized(mut self) -> Self {
        if self.players != 4 {
            self.players = 2;
        }
        if self.players == 2 || ![3, 9, 10].contains(&self.hand_size) {
            self.hand_size = 3;
        }
        self.target = self.target.clamp(1, 99);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    RoundStart { round: u32, dealer: usize, scores: [u32; 2] },
    /// Cartas distribuídas nesta mão (na ordem de distribuição de cada jogador)
    /// e cartas abertas na mesa. `None` = carta escondida.
    Deal { hands: Vec<Vec<Option<Card>>>, table: Vec<Card>, deck_left: usize },
    /// As cartas iniciais da mesa somaram 15 (ou 30): escova do distribuidor.
    InitialEscova { dealer: usize, count: u32, cards: Vec<Card> },
    Turn { player: usize },
    Play { player: usize, card: Card, taken: Vec<Card>, escova: bool, auto: bool },
    /// Sobras da mesa para quem capturou por último.
    Leftovers { player: usize, cards: Vec<Card> },
    RoundEnd { lines: Vec<ScoreLine>, scores: [u32; 2] },
    GameEnd { winner: usize, scores: [u32; 2] },
}

impl Event {
    /// Versão do evento que o jogador `viewer` pode ver (`None` = espectador).
    pub fn for_viewer(&self, viewer: Option<usize>) -> Event {
        match self {
            Event::Deal { hands, table, deck_left } => Event::Deal {
                hands: hands
                    .iter()
                    .enumerate()
                    .map(|(p, h)| h.iter().map(|c| if Some(p) == viewer { *c } else { None }).collect())
                    .collect(),
                table: table.clone(),
                deck_left: *deck_left,
            },
            e => e.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayError {
    NotYourTurn,
    NotPlaying,
    NotInHand,
    NotOnTable,
    Duplicate,
    BadSum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    WaitingStart,
    Playing,
    RoundOver,
    GameOver,
}

/// Estatísticas de um jogador numa partida (para conquistas e missões).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub escovas: u32,
    pub captures: u32,
    pub cards: u32,
    pub belos: u32,
    pub setes: u32,
    pub max_escovas_round: u32,
    pub round_escovas: u32,
}

#[derive(Clone)]
pub struct Match {
    pub cfg: MatchConfig,
    pub phase: Phase,
    pub scores: [u32; 2],
    pub round: u32,
    pub dealer: usize,
    pub turn: usize,
    pub deck: Vec<Card>,
    pub table: Vec<Card>,
    pub hands: Vec<Vec<Card>>,
    pub captured: [Vec<Card>; 2],
    pub escovas: [u32; 2],
    /// Cartas que fizeram escova (ficam viradas para cima no monte).
    pub escova_cards: [Vec<Card>; 2],
    pub last_capturer: Option<usize>,
    pub stats: Vec<PlayerStats>,
    /// Pontos feitos pela dupla em cada rodada (para conquistas).
    pub round_history: Vec<[u32; 2]>,
}

impl Match {
    pub fn new(cfg: MatchConfig, dealer: usize) -> Match {
        let cfg = cfg.sanitized();
        let n = cfg.players;
        Match {
            cfg,
            phase: Phase::WaitingStart,
            scores: [0, 0],
            round: 0,
            dealer: dealer % n,
            turn: (dealer + 1) % n,
            deck: vec![],
            table: vec![],
            hands: vec![vec![]; n],
            captured: [vec![], vec![]],
            escovas: [0, 0],
            escova_cards: [vec![], vec![]],
            last_capturer: None,
            stats: vec![PlayerStats::default(); n],
            round_history: vec![],
        }
    }

    pub fn n(&self) -> usize {
        self.cfg.players
    }

    /// Começa a próxima rodada (a primeira ou depois de `RoundOver`).
    pub fn start_round(&mut self, rng: &mut Rng) -> Vec<Event> {
        let mut ev = Vec::new();
        if self.phase == Phase::GameOver {
            return ev;
        }
        if self.phase == Phase::RoundOver {
            self.dealer = (self.dealer + 1) % self.n();
        }
        self.round += 1;
        let n = self.n();
        let mut deck = new_deck();
        rng.shuffle(&mut deck);
        self.deck = deck;
        self.table.clear();
        self.hands = vec![vec![]; n];
        self.captured = [vec![], vec![]];
        self.escovas = [0, 0];
        self.escova_cards = [vec![], vec![]];
        self.last_capturer = None;
        for s in &mut self.stats {
            s.round_escovas = 0;
        }
        self.turn = (self.dealer + 1) % n;
        self.phase = Phase::Playing;
        ev.push(Event::RoundStart { round: self.round, dealer: self.dealer, scores: self.scores });

        let hands = self.deal();
        let table_cards = if self.cfg.hand_size * n >= 40 { 0 } else { 4 };
        for _ in 0..table_cards {
            let c = self.deck.pop().expect("baralho");
            self.table.push(c);
        }
        ev.push(Event::Deal { hands, table: self.table.clone(), deck_left: self.deck.len() });

        let e = initial_table_escovas(&self.table);
        if e > 0 {
            let team = team_of(self.dealer);
            let cards = std::mem::take(&mut self.table);
            self.escovas[team] += e;
            if let Some(&last) = cards.last() {
                self.escova_cards[team].push(last);
            }
            self.captured[team].extend(cards.iter().copied());
            self.last_capturer = Some(self.dealer);
            let st = &mut self.stats[self.dealer];
            st.escovas += e;
            st.round_escovas += e;
            st.max_escovas_round = st.max_escovas_round.max(st.round_escovas);
            st.cards += cards.len() as u32;
            st.belos += cards.iter().filter(|c| c.is_sete_belo()).count() as u32;
            st.setes += cards.iter().filter(|c| c.rank == 7).count() as u32;
            ev.push(Event::InitialEscova { dealer: self.dealer, count: e, cards });
        }
        ev.push(Event::Turn { player: self.turn });
        ev
    }

    fn deal(&mut self) -> Vec<Vec<Option<Card>>> {
        let n = self.n();
        let mut dealt = vec![vec![]; n];
        for _ in 0..self.cfg.hand_size {
            for j in 1..=n {
                let p = (self.dealer + j) % n;
                if let Some(c) = self.deck.pop() {
                    self.hands[p].push(c);
                    dealt[p].push(Some(c));
                }
            }
        }
        dealt
    }

    /// Valida uma jogada sem aplicá-la.
    pub fn validate(&self, player: usize, card: Card, take: &[Card]) -> Result<(), PlayError> {
        if self.phase != Phase::Playing {
            return Err(PlayError::NotPlaying);
        }
        if player != self.turn {
            return Err(PlayError::NotYourTurn);
        }
        if !self.hands[player].contains(&card) {
            return Err(PlayError::NotInHand);
        }
        for (i, c) in take.iter().enumerate() {
            if !self.table.contains(c) {
                return Err(PlayError::NotOnTable);
            }
            if take[..i].contains(c) {
                return Err(PlayError::Duplicate);
            }
        }
        if !take.is_empty() {
            let sum: u32 = take.iter().map(|c| c.value() as u32).sum::<u32>() + card.value() as u32;
            if sum != 15 {
                return Err(PlayError::BadSum);
            }
        }
        Ok(())
    }

    /// Joga `card` levando `take` da mesa (vazio = deixar a carta na mesa).
    pub fn play(&mut self, player: usize, card: Card, take: &[Card], auto: bool) -> Result<Vec<Event>, PlayError> {
        self.validate(player, card, take)?;
        let mut ev = Vec::new();
        let hi = self.hands[player].iter().position(|c| *c == card).unwrap();
        self.hands[player].remove(hi);
        let mut escova = false;
        if take.is_empty() {
            self.table.push(card);
        } else {
            self.table.retain(|c| !take.contains(c));
            let team = team_of(player);
            escova = self.table.is_empty();
            let st = &mut self.stats[player];
            st.captures += 1;
            st.cards += take.len() as u32 + 1;
            let all: Vec<Card> = take.iter().copied().chain(std::iter::once(card)).collect();
            st.belos += all.iter().filter(|c| c.is_sete_belo()).count() as u32;
            st.setes += all.iter().filter(|c| c.rank == 7).count() as u32;
            if escova {
                self.escovas[team] += 1;
                self.escova_cards[team].push(card);
                st.escovas += 1;
                st.round_escovas += 1;
                st.max_escovas_round = st.max_escovas_round.max(st.round_escovas);
            }
            self.captured[team].extend(all);
            self.last_capturer = Some(player);
        }
        ev.push(Event::Play { player, card, taken: take.to_vec(), escova, auto });

        let n = self.n();
        self.turn = (self.turn + 1) % n;
        if self.hands.iter().all(|h| h.is_empty()) {
            if self.deck.is_empty() {
                self.end_round(&mut ev);
            } else {
                let hands = self.deal();
                ev.push(Event::Deal { hands, table: vec![], deck_left: self.deck.len() });
                ev.push(Event::Turn { player: self.turn });
            }
        } else {
            ev.push(Event::Turn { player: self.turn });
        }
        Ok(ev)
    }

    fn end_round(&mut self, ev: &mut Vec<Event>) {
        if !self.table.is_empty() {
            let who = self.last_capturer.unwrap_or(self.dealer);
            let cards = std::mem::take(&mut self.table);
            self.stats[who].cards += cards.len() as u32;
            self.stats[who].belos += cards.iter().filter(|c| c.is_sete_belo()).count() as u32;
            self.stats[who].setes += cards.iter().filter(|c| c.rank == 7).count() as u32;
            self.captured[team_of(who)].extend(cards.iter().copied());
            ev.push(Event::Leftovers { player: who, cards });
        }
        let lines = score_round(&self.captured, self.escovas, self.cfg.setes);
        let mut pts = [0, 0];
        for l in &lines {
            pts[0] += l.points[0];
            pts[1] += l.points[1];
        }
        self.scores[0] += pts[0];
        self.scores[1] += pts[1];
        self.round_history.push(pts);
        ev.push(Event::RoundEnd { lines, scores: self.scores });
        let [a, b] = self.scores;
        let t = self.cfg.target;
        if (a >= t || b >= t) && a != b {
            self.phase = Phase::GameOver;
            ev.push(Event::GameEnd { winner: if a > b { 0 } else { 1 }, scores: self.scores });
        } else {
            self.phase = Phase::RoundOver;
        }
    }

    /// Cartas que `player` não pode ver (mãos alheias + baralho).
    pub fn unseen_for(&self, player: usize) -> Vec<Card> {
        let mut v: Vec<Card> = self.deck.clone();
        for (p, h) in self.hands.iter().enumerate() {
            if p != player {
                v.extend(h.iter().copied());
            }
        }
        v
    }

    /// Jogada escolhida pela IA para o jogador da vez: (carta, cartas a levar).
    pub fn ai_move(&self, level: Level, rng: &mut Rng) -> (Card, Vec<Card>) {
        let p = self.turn;
        let unseen = self.unseen_for(p);
        let opp = (p + 1) % self.n();
        let know = Knowledge { unseen: &unseen, opp_hand: self.hands[opp].len() };
        let mv = ai::choose(&self.hands[p], &self.table, level, Some(&know), rng);
        let card = self.hands[p][mv.hand_idx];
        let take = mv.capture.map(|idx| idx.iter().map(|&i| self.table[i]).collect()).unwrap_or_default();
        (card, take)
    }

    /// Jogada automática quando o tempo acaba: a melhor captura simples ou a
    /// carta de menor valor na mesa.
    pub fn timeout_move(&self, rng: &mut Rng) -> (Card, Vec<Card>) {
        self.ai_move(Level::Medio, rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_game(cfg: MatchConfig, seed: u64, levels: &[Level]) -> Match {
        let mut rng = Rng::new(seed);
        let mut m = Match::new(cfg, seed as usize);
        let mut guard = 0;
        loop {
            let ev = m.start_round(&mut rng);
            assert!(!ev.is_empty());
            while m.phase == Phase::Playing {
                let lvl = levels[m.turn % levels.len()];
                let (c, t) = m.ai_move(lvl, &mut rng);
                let p = m.turn;
                m.play(p, c, &t, false).expect("jogada válida");
                guard += 1;
                assert!(guard < 100_000);
            }
            let total: usize = m.captured[0].len() + m.captured[1].len();
            assert_eq!(total, 40, "conservação de cartas");
            if m.phase == Phase::GameOver {
                return m;
            }
        }
    }

    #[test]
    fn games_finish() {
        for seed in 0..30 {
            for (players, hs) in [(2, 3), (4, 3), (4, 9), (4, 10)] {
                let cfg = MatchConfig { players, target: 21, setes: seed % 2 == 0, hand_size: hs };
                let m = run_game(cfg, seed, &Level::ALL);
                assert!(m.scores[0] >= 21 || m.scores[1] >= 21);
            }
        }
    }

    #[test]
    fn rejects_bad_moves() {
        let mut rng = Rng::new(7);
        let mut m = Match::new(MatchConfig::default(), 0);
        m.start_round(&mut rng);
        let p = m.turn;
        let other = (p + 1) % 2;
        let c = m.hands[p][0];
        assert_eq!(m.play(other, m.hands[other][0], &[], false), Err(PlayError::NotYourTurn));
        let foreign = m.hands[other][0];
        assert_eq!(m.play(p, foreign, &[], false), Err(PlayError::NotInHand));
        if !m.table.is_empty() {
            // soma errada quase sempre — procura um subconjunto que não dá 15
            let t = m.table[0];
            if t.value() + c.value() != 15 {
                assert_eq!(m.play(p, c, &[t], false), Err(PlayError::BadSum));
            }
        }
    }

    #[test]
    fn stronger_ai_beats_weaker() {
        let mut wins = [0, 0];
        for seed in 0..120 {
            let cfg = MatchConfig { players: 2, target: 11, setes: true, hand_size: 3 };
            let m = run_game(cfg, 1000 + seed, &[Level::Mestre, Level::Facil]);
            wins[if m.scores[0] > m.scores[1] { 0 } else { 1 }] += 1;
        }
        assert!(wins[0] > wins[1] * 2, "mestre {:?}", wins);
    }
}
