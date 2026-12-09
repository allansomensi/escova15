//! Authoritative match engine, shared by the offline game and the online server.
//! Every action yields a list of [`Event`]s for the client to animate;
//! [`Event::for_viewer`] hides the cards a player is not allowed to see.

use serde::{Deserialize, Serialize};

use crate::ai::{self, Knowledge, Level};
use crate::card::{new_deck, Card, Rng};
use crate::rules::{initial_table_escovas, score_round, side_of, sides, total_points, PerSide, ScoreLine, MAX_SIDES};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchConfig {
    /// 2, 3 or 4 players (4 = two teams of two).
    pub players: usize,
    /// Points needed to win.
    pub target: u32,
    /// Count the "most sevens" point.
    pub sevens: bool,
    /// Cards per player on each deal (3; with 4 players also 9 or 10).
    pub hand_size: usize,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig { players: 2, target: 21, sevens: true, hand_size: 3 }
    }
}

impl MatchConfig {
    pub fn sanitized(mut self) -> Self {
        if !(2..=4).contains(&self.players) {
            self.players = 2;
        }
        if self.players != 4 || ![3, 9, 10].contains(&self.hand_size) {
            self.hand_size = 3;
        }
        self.target = self.target.clamp(1, 99);
        self
    }

    /// Whether the round starts with 4 cards on the table.
    pub fn has_table_cards(&self) -> bool {
        self.hand_size * self.players < 40
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    RoundStart { round: u32, dealer: usize, scores: PerSide<u32> },
    /// Cards dealt in this hand (in each player's dealing order) and the face-up table
    /// cards. `None` = hidden card.
    Deal { hands: Vec<Vec<Option<Card>>>, table: Vec<Card>, deck_left: usize },
    /// The initial table cards added up to 15 (or 30): the dealer's escova.
    InitialEscova { dealer: usize, count: u32, cards: Vec<Card> },
    Turn { player: usize },
    Play { player: usize, card: Card, taken: Vec<Card>, escova: bool, auto: bool },
    /// Table leftovers go to whoever captured last.
    Leftovers { player: usize, cards: Vec<Card> },
    RoundEnd { lines: Vec<ScoreLine>, scores: PerSide<u32> },
    GameEnd { winner: usize, scores: PerSide<u32> },
}

impl Event {
    /// The version of this event that player `viewer` may see (`None` = spectator).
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

/// Per-player statistics of one match (for achievements and quests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats {
    pub escovas: u32,
    pub captures: u32,
    pub cards: u32,
    pub settebello: u32,
    pub sevens: u32,
    pub coins: u32,
    pub max_escovas_round: u32,
    pub round_escovas: u32,
}

/// Everything a player can see of a match in progress. Used to resume after a reconnect.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub cfg: MatchConfig,
    pub phase: Phase,
    pub scores: PerSide<u32>,
    pub round: u32,
    pub dealer: usize,
    pub turn: usize,
    pub deck_left: usize,
    pub table: Vec<Card>,
    /// The viewer's own hand (empty for spectators).
    pub hand: Vec<Card>,
    pub hand_counts: Vec<usize>,
    pub captured_counts: PerSide<usize>,
    pub escovas: PerSide<u32>,
    pub escova_cards: PerSide<Vec<Card>>,
}

/// A match in progress. Serializable so an offline match can be paused across launches.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Match {
    pub cfg: MatchConfig,
    pub phase: Phase,
    pub scores: PerSide<u32>,
    pub round: u32,
    pub dealer: usize,
    pub turn: usize,
    pub deck: Vec<Card>,
    pub table: Vec<Card>,
    pub hands: Vec<Vec<Card>>,
    pub captured: PerSide<Vec<Card>>,
    pub escovas: PerSide<u32>,
    /// Cards that made an escova (they stay face up, sideways under the pile).
    pub escova_cards: PerSide<Vec<Card>>,
    pub last_capturer: Option<usize>,
    pub stats: Vec<PlayerStats>,
    /// Points each team made in each round (for achievements).
    pub round_history: Vec<PerSide<u32>>,
}

impl Match {
    pub fn new(cfg: MatchConfig, dealer: usize) -> Match {
        let cfg = cfg.sanitized();
        let n = cfg.players;
        Match {
            cfg,
            phase: Phase::WaitingStart,
            scores: [0; MAX_SIDES],
            round: 0,
            dealer: dealer % n,
            turn: (dealer + 1) % n,
            deck: vec![],
            table: vec![],
            hands: vec![vec![]; n],
            captured: Default::default(),
            escovas: [0; MAX_SIDES],
            escova_cards: Default::default(),
            last_capturer: None,
            stats: vec![PlayerStats::default(); n],
            round_history: vec![],
        }
    }

    pub fn n(&self) -> usize {
        self.cfg.players
    }

    /// How many sides score: 2 (two players, or two teams of two) or 3.
    pub fn sides(&self) -> usize {
        sides(self.cfg.players)
    }

    /// The side `player` scores for.
    pub fn side(&self, player: usize) -> usize {
        side_of(player, self.cfg.players)
    }

    fn note_cards(&mut self, player: usize, cards: &[Card]) {
        let st = &mut self.stats[player];
        st.cards += cards.len() as u32;
        st.settebello += cards.iter().filter(|c| c.is_settebello()).count() as u32;
        st.sevens += cards.iter().filter(|c| c.rank == 7).count() as u32;
        st.coins += cards.iter().filter(|c| c.suit == crate::card::Suit::Coins).count() as u32;
    }

    /// Starts the next round (the first one or after `RoundOver`).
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
        self.captured = Default::default();
        self.escovas = [0; MAX_SIDES];
        self.escova_cards = Default::default();
        self.last_capturer = None;
        for s in &mut self.stats {
            s.round_escovas = 0;
        }
        self.turn = (self.dealer + 1) % n;
        self.phase = Phase::Playing;
        ev.push(Event::RoundStart { round: self.round, dealer: self.dealer, scores: self.scores });

        let hands = self.deal();
        let table_cards = if self.cfg.has_table_cards() { 4 } else { 0 };
        for _ in 0..table_cards {
            let c = self.deck.pop().expect("deck");
            self.table.push(c);
        }
        ev.push(Event::Deal { hands, table: self.table.clone(), deck_left: self.deck.len() });

        let e = initial_table_escovas(&self.table);
        if e > 0 {
            let team = self.side(self.dealer);
            let cards = std::mem::take(&mut self.table);
            self.escovas[team] += e;
            if let Some(&last) = cards.last() {
                self.escova_cards[team].push(last);
            }
            self.captured[team].extend(cards.iter().copied());
            self.last_capturer = Some(self.dealer);
            self.note_cards(self.dealer, &cards);
            let st = &mut self.stats[self.dealer];
            st.escovas += e;
            st.round_escovas += e;
            st.max_escovas_round = st.max_escovas_round.max(st.round_escovas);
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

    /// Validates a move without applying it.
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

    /// Plays `card` capturing `take` from the table (empty = lay the card on the table).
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
            let team = self.side(player);
            escova = self.table.is_empty();
            let all: Vec<Card> = take.iter().copied().chain(std::iter::once(card)).collect();
            self.note_cards(player, &all);
            let st = &mut self.stats[player];
            st.captures += 1;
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
            self.note_cards(who, &cards);
            self.captured[self.side(who)].extend(cards.iter().copied());
            ev.push(Event::Leftovers { player: who, cards });
        }
        let lines = score_round(&self.captured, self.escovas, self.sides(), self.cfg.sevens);
        let pts = total_points(&lines);
        for (s, p) in self.scores.iter_mut().zip(pts) {
            *s += p;
        }
        self.round_history.push(pts);
        ev.push(Event::RoundEnd { lines, scores: self.scores });
        // over once someone reached the target, unless the lead is shared
        if let Some(winner) = self.leader().filter(|&w| self.scores[w] >= self.cfg.target) {
            self.phase = Phase::GameOver;
            ev.push(Event::GameEnd { winner, scores: self.scores });
        } else {
            self.phase = Phase::RoundOver;
        }
    }

    /// Cards `player` cannot see (other hands + deck).
    pub fn unseen_for(&self, player: usize) -> Vec<Card> {
        let mut v: Vec<Card> = self.deck.clone();
        for (p, h) in self.hands.iter().enumerate() {
            if p != player {
                v.extend(h.iter().copied());
            }
        }
        v
    }

    /// The AI's move for the player whose turn it is: (card, cards to take).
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

    /// Automatic move when a player runs out of time.
    pub fn timeout_move(&self, rng: &mut Rng) -> (Card, Vec<Card>) {
        self.ai_move(Level::Medium, rng)
    }

    /// What `viewer` can see of the match.
    pub fn snapshot(&self, viewer: Option<usize>) -> Snapshot {
        Snapshot {
            cfg: self.cfg,
            phase: self.phase,
            scores: self.scores,
            round: self.round,
            dealer: self.dealer,
            turn: self.turn,
            deck_left: self.deck.len(),
            table: self.table.clone(),
            hand: viewer.map(|v| self.hands[v].clone()).unwrap_or_default(),
            hand_counts: self.hands.iter().map(|h| h.len()).collect(),
            captured_counts: std::array::from_fn(|i| self.captured[i].len()),
            escovas: self.escovas,
            escova_cards: self.escova_cards.clone(),
        }
    }

    /// The side with the most points, if no other side has as many.
    fn leader(&self) -> Option<usize> {
        let s = &self.scores[..self.sides()];
        let top = *s.iter().max()?;
        let mut at = s.iter().enumerate().filter(|(_, v)| **v == top);
        match (at.next(), at.next()) {
            (Some((i, _)), None) => Some(i),
            _ => None,
        }
    }

    /// Winning side once the game is over.
    pub fn winner(&self) -> Option<usize> {
        if self.phase != Phase::GameOver {
            return None;
        }
        self.leader()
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
                m.play(p, c, &t, false).expect("valid move");
                guard += 1;
                assert!(guard < 100_000);
            }
            let total: usize = m.captured.iter().map(|c| c.len()).sum();
            assert_eq!(total, 40, "card conservation");
            if m.phase == Phase::GameOver {
                return m;
            }
        }
    }

    #[test]
    fn games_finish() {
        for seed in 0..30 {
            for (players, hs) in [(2, 3), (3, 3), (4, 3), (4, 9), (4, 10)] {
                let cfg = MatchConfig { players, target: 21, sevens: seed % 2 == 0, hand_size: hs };
                let m = run_game(cfg, seed, &Level::ALL);
                let w = m.winner().expect("a winner");
                assert!(m.scores[w] >= 21);
                assert!((0..m.sides()).all(|s| s == w || m.scores[s] < m.scores[w]));
                assert!(m.scores[m.sides()..].iter().all(|&s| s == 0));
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
            let t = m.table[0];
            if t.value() + c.value() != 15 {
                assert_eq!(m.play(p, c, &[t], false), Err(PlayError::BadSum));
            }
        }
    }

    #[test]
    fn snapshot_hides_other_hands() {
        let mut rng = Rng::new(11);
        let mut m = Match::new(MatchConfig { players: 4, ..Default::default() }, 0);
        m.start_round(&mut rng);
        let s = m.snapshot(Some(2));
        assert_eq!(s.hand, m.hands[2]);
        assert_eq!(s.hand_counts, vec![3, 3, 3, 3]);
        assert!(m.snapshot(None).hand.is_empty());
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), s);
    }

    #[test]
    fn a_match_survives_serialization() {
        let mut rng = Rng::new(42);
        let mut m = Match::new(MatchConfig { players: 3, ..Default::default() }, 1);
        m.start_round(&mut rng);
        for _ in 0..5 {
            let (c, t) = m.ai_move(Level::Hard, &mut rng);
            let p = m.turn;
            m.play(p, c, &t, false).unwrap();
        }
        let json = serde_json::to_string(&(&m, &rng)).unwrap();
        let (mut m2, mut rng2): (Match, Rng) = serde_json::from_str(&json).unwrap();
        assert_eq!(m2.snapshot(Some(0)), m.snapshot(Some(0)));
        assert_eq!(rng2, rng);
        // both copies play on identically
        for _ in 0..8 {
            let a = m.ai_move(Level::Master, &mut rng);
            let b = m2.ai_move(Level::Master, &mut rng2);
            assert_eq!(a, b);
            let p = m.turn;
            assert_eq!(m.play(p, a.0, &a.1, false), m2.play(p, b.0, &b.1, false));
        }
    }

    #[test]
    fn stronger_ai_beats_weaker() {
        let mut wins = [0, 0];
        for seed in 0..120 {
            let cfg = MatchConfig { players: 2, target: 11, sevens: true, hand_size: 3 };
            let m = run_game(cfg, 1000 + seed, &[Level::Master, Level::Easy]);
            wins[if m.scores[0] > m.scores[1] { 0 } else { 1 }] += 1;
        }
        assert!(wins[0] > wins[1] * 2, "master {:?}", wins);
    }
}
