//! Authoritative match engine, shared by the offline game and the online server.
//! Every action yields a list of [`Event`]s for the client to animate;
//! [`Event::for_viewer`] hides the cards a player is not allowed to see.

use serde::{Deserialize, Serialize};

use crate::ai::{self, Knowledge, Level};
use crate::card::{new_deck, Card, Rng};
use crate::rules::{find_captures, initial_table_escovas, score_round, side_of, sides, total_points, PerSide, ScoreLine, MAX_SIDES};

/// Points every match is played to (the tutorial's single round aside).
pub const TARGET: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchConfig {
    /// 2, 3 or 4 players (4 = two teams of two).
    pub players: usize,
    /// Points needed to win.
    pub target: u32,
    /// The "most sevens" point of older versions: no longer scored, always `false` (the
    /// field stays so old saves and messages still load).
    #[serde(default)]
    pub sevens: bool,
    /// Cards per player on each deal (3; with 4 players also 9 or 10).
    pub hand_size: usize,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig { players: 2, target: TARGET, sevens: false, hand_size: 3 }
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
        self.sevens = false;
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
    /// The sopro: `player` collected the 15 the previous player left on the table, `card`
    /// (the one that was laid) with `taken`, before playing a card of their own.
    Collect { player: usize, card: Card, taken: Vec<Card>, escova: bool },
    /// Table leftovers go to whoever captured last.
    Leftovers { player: usize, cards: Vec<Card> },
    /// `primiera`: each side's primiera cards (the best of every suit it captured).
    RoundEnd {
        lines: Vec<ScoreLine>,
        scores: PerSide<u32>,
        #[serde(default)]
        primiera: PerSide<Vec<Card>>,
    },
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
    /// No 15 was left on the table by the previous player.
    NothingForgotten,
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
    /// The card the previous player laid although it made 15 (see [`Match::forgotten`]).
    #[serde(default)]
    pub forgotten: Option<Card>,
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
    /// The sopro: the card the previous player laid on the table although it made 15 with
    /// cards that were there. The player whose turn it is may collect that 15 for free
    /// ([`Match::collect`]) before playing; once they play, the chance is gone.
    #[serde(default)]
    pub forgotten: Option<Card>,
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
            forgotten: None,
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
        self.forgotten = None;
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

    /// Whether a card was played in the match (a deal plays none).
    pub fn begun(&self) -> bool {
        // each card played leaves the deck and the hands, which a new deal of the round
        // only moves between them
        let table = if self.cfg.has_table_cards() { 4 } else { 0 };
        let held = self.deck.len() + self.hands.iter().map(Vec::len).sum::<usize>();
        self.round > 1 || (self.round == 1 && held + table < new_deck().len())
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
        // laid although it made 15: the next player may collect it
        self.forgotten = (take.is_empty() && !find_captures(card, &self.table).is_empty()).then_some(card);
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

    /// Validates a sopro without applying it: `take` are table cards that add up to 15 and
    /// include the forgotten card.
    pub fn validate_collect(&self, player: usize, take: &[Card]) -> Result<(), PlayError> {
        if self.phase != Phase::Playing {
            return Err(PlayError::NotPlaying);
        }
        if player != self.turn {
            return Err(PlayError::NotYourTurn);
        }
        let Some(card) = self.forgotten else {
            return Err(PlayError::NothingForgotten);
        };
        for (i, c) in take.iter().enumerate() {
            if !self.table.contains(c) {
                return Err(PlayError::NotOnTable);
            }
            if take[..i].contains(c) {
                return Err(PlayError::Duplicate);
            }
        }
        if !take.contains(&card) || take.iter().map(|c| c.value() as u32).sum::<u32>() != 15 {
            return Err(PlayError::BadSum);
        }
        Ok(())
    }

    /// The sopro: `player`, whose turn it is, collects for free the 15 the previous player
    /// left on the table (`take`: the forgotten card and table cards adding up to 15 with
    /// it). It counts as a capture, and as an escova when it clears the table. The turn
    /// does not pass: the player still plays a card.
    pub fn collect(&mut self, player: usize, take: &[Card]) -> Result<Vec<Event>, PlayError> {
        self.validate_collect(player, take)?;
        let card = self.forgotten.take().expect("validated");
        self.table.retain(|c| !take.contains(c));
        let team = self.side(player);
        let escova = self.table.is_empty();
        self.note_cards(player, take);
        let st = &mut self.stats[player];
        st.captures += 1;
        if escova {
            self.escovas[team] += 1;
            self.escova_cards[team].push(card);
            st.escovas += 1;
            st.round_escovas += 1;
            st.max_escovas_round = st.max_escovas_round.max(st.round_escovas);
        }
        self.captured[team].extend(take.iter().copied());
        self.last_capturer = Some(player);
        let taken = take.iter().copied().filter(|c| *c != card).collect();
        Ok(vec![Event::Collect { player, card, taken, escova }])
    }

    /// The ways to collect the forgotten 15: each a list of table cards that includes the
    /// forgotten one. Empty when there is nothing to collect.
    pub fn collect_options(&self) -> Vec<Vec<Card>> {
        let Some(card) = self.forgotten.filter(|_| self.phase == Phase::Playing) else {
            return vec![];
        };
        let rest: Vec<Card> = self.table.iter().copied().filter(|c| *c != card).collect();
        find_captures(card, &rest).into_iter().map(|idx| std::iter::once(card).chain(idx.into_iter().map(|i| rest[i])).collect()).collect()
    }

    /// The sopro the computer makes for the player whose turn it is, if any: the richest
    /// of the forgotten 15s. The easy level overlooks it now and then.
    pub fn ai_collect(&self, level: Level, rng: &mut Rng) -> Option<Vec<Card>> {
        let options = self.collect_options();
        if options.is_empty() || (level == Level::Easy && rng.below(100) < 40) {
            return None;
        }
        let worth = |take: &Vec<Card>| ai::haul_worth(take) + if take.len() == self.table.len() { 100.0 } else { 0.0 };
        options.into_iter().max_by(|a, b| worth(a).total_cmp(&worth(b)))
    }

    fn end_round(&mut self, ev: &mut Vec<Event>) {
        self.forgotten = None;
        if !self.table.is_empty() {
            let who = self.last_capturer.unwrap_or(self.dealer);
            let cards = std::mem::take(&mut self.table);
            self.note_cards(who, &cards);
            self.captured[self.side(who)].extend(cards.iter().copied());
            ev.push(Event::Leftovers { player: who, cards });
        }
        let lines = score_round(&self.captured, self.escovas, self.sides());
        let pts = total_points(&lines);
        for (s, p) in self.scores.iter_mut().zip(pts) {
            *s += p;
        }
        self.round_history.push(pts);
        let primiera = std::array::from_fn(|s| if s < self.sides() { crate::rules::primiera_cards(&self.captured[s]) } else { vec![] });
        ev.push(Event::RoundEnd { lines, scores: self.scores, primiera });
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
        self.ai_move_styled(level, &ai::Style::NEUTRAL, rng)
    }

    /// The AI's move, played with a temperament (see [`ai::Style`]).
    pub fn ai_move_styled(&self, level: Level, style: &ai::Style, rng: &mut Rng) -> (Card, Vec<Card>) {
        let p = self.turn;
        let unseen = self.unseen_for(p);
        let opp = (p + 1) % self.n();
        // after the last card of a hand the next player is dealt a fresh one, unless the deck
        // is done: they will have cards to sweep with all the same
        let opp_hand = match self.hands[opp].len() {
            0 if !self.deck.is_empty() => self.cfg.hand_size,
            n => n,
        };
        let know = Knowledge { unseen: &unseen, opp_hand };
        let mv = ai::choose_styled(&self.hands[p], &self.table, level, Some(&know), style, rng);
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
            forgotten: self.forgotten,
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
                let p = m.turn;
                if let Some(take) = m.ai_collect(lvl, &mut rng) {
                    m.collect(p, &take).expect("valid sopro");
                }
                let (c, t) = m.ai_move(lvl, &mut rng);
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
    fn sopro_collects_the_forgotten_fifteen() {
        use crate::card::Suit::*;
        let c = Card::new;
        let mut m = Match::new(MatchConfig::default(), 1);
        m.phase = Phase::Playing;
        m.turn = 0;
        m.table = vec![c(7, Coins), c(3, Cups), c(4, Clubs), c(1, Swords)];
        m.hands = vec![vec![c(5, Cups), c(2, Cups)], vec![c(10, Clubs), c(6, Cups)]];
        m.deck = vec![c(1, Cups); 4];
        // nothing was forgotten yet
        assert_eq!(m.collect(1, &[c(7, Coins)]), Err(PlayError::NotYourTurn));
        assert_eq!(m.collect(0, &[c(7, Coins), c(3, Cups)]), Err(PlayError::NothingForgotten));
        // 5 + 7 + 3 was there for the taking, and the five is laid instead
        m.play(0, c(5, Cups), &[], false).unwrap();
        assert_eq!(m.forgotten, Some(c(5, Cups)));
        assert_eq!(m.snapshot(Some(1)).forgotten, Some(c(5, Cups)));
        let options = m.collect_options();
        assert_eq!(options.len(), 1, "{options:?}");
        // only fifteens that include the laid card, and only for the next player
        assert_eq!(m.collect(1, &[c(7, Coins), c(4, Clubs), c(3, Cups), c(1, Swords)]), Err(PlayError::BadSum));
        assert_eq!(m.collect(1, &[c(5, Cups), c(7, Coins)]), Err(PlayError::BadSum));
        assert_eq!(m.collect(0, &[c(5, Cups), c(7, Coins), c(3, Cups)]), Err(PlayError::NotYourTurn));
        let ev = m.collect(1, &[c(7, Coins), c(5, Cups), c(3, Cups)]).unwrap();
        assert_eq!(ev, vec![Event::Collect { player: 1, card: c(5, Cups), taken: vec![c(7, Coins), c(3, Cups)], escova: false }]);
        assert_eq!((m.turn, m.forgotten, m.last_capturer), (1, None, Some(1)));
        assert_eq!(m.table, vec![c(4, Clubs), c(1, Swords)]);
        assert_eq!((m.captured[1].len(), m.stats[1].captures, m.stats[1].settebello), (3, 1, 1));
        // once is all: then the player plays as usual, here taking the rest for an escova
        assert_eq!(m.collect(1, &[c(4, Clubs), c(1, Swords)]), Err(PlayError::NothingForgotten));
        m.play(1, c(10, Clubs), &[c(4, Clubs), c(1, Swords)], false).unwrap();
        assert_eq!((m.escovas[1], m.forgotten), (1, None));

        // a sopro that clears the table is an escova, and playing instead loses the chance
        m.table = vec![c(9, Cups)];
        m.turn = 0;
        m.hands = vec![vec![c(6, Coins), c(2, Cups)], vec![c(6, Cups), c(1, Clubs)]];
        m.play(0, c(6, Coins), &[], false).unwrap();
        let mut lost = m.clone();
        lost.play(1, c(1, Clubs), &[], false).unwrap();
        assert_eq!(lost.forgotten, None);
        assert_eq!(lost.collect(0, &[c(6, Coins), c(9, Cups)]), Err(PlayError::NothingForgotten));
        let ev = m.collect(1, &[c(6, Coins), c(9, Cups)]).unwrap();
        assert!(matches!(ev[0], Event::Collect { escova: true, .. }));
        assert_eq!((m.escovas[1], m.escova_cards[1].last()), (2, Some(&c(6, Coins))));
        // the computer takes it too, the richest way
        let mut rng = Rng::new(5);
        assert_eq!(lost.ai_collect(Level::Hard, &mut rng), None);
        let mut again = Match::new(MatchConfig::default(), 1);
        again.phase = Phase::Playing;
        again.table = vec![c(7, Coins), c(7, Clubs), c(3, Cups), c(5, Cups)];
        again.forgotten = Some(c(5, Cups));
        let mut take = again.ai_collect(Level::Hard, &mut rng).unwrap();
        take.sort();
        let mut want = vec![c(5, Cups), c(7, Coins), c(3, Cups)];
        want.sort();
        assert_eq!(take, want);
    }

    #[test]
    fn games_finish() {
        for seed in 0..30 {
            for (players, hs) in [(2, 3), (3, 3), (4, 3), (4, 9), (4, 10)] {
                let cfg = MatchConfig { players, target: 21, sevens: false, hand_size: hs };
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
            let cfg = MatchConfig { players: 2, target: 11, sevens: false, hand_size: 3 };
            let m = run_game(cfg, 1000 + seed, &[Level::Master, Level::Easy]);
            wins[if m.scores[0] > m.scores[1] { 0 } else { 1 }] += 1;
        }
        assert!(wins[0] > wins[1] * 2, "master {:?}", wins);
    }
}
