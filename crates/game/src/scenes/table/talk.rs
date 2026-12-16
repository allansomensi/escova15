//! Table talk: what the computer players say at an offline table. Each one talks in the
//! voice of their persona (the Journey character's own, or one that comes with the name in
//! quick matches, cups and the arena), about what just happened: a hello, their escova or
//! yours, the settebello, a forgotten 15, the score after a round, a word on their turn and
//! a parting line with the result. The texts live in `strings_talk.rs`.
//!
//! The Journey's characters from a place with its own turns of phrase (the Naples café, the
//! Serra Gaúcha, the Rio carnival, Buenos Aires) use them now and then, the easy-going ones
//! more than the formal ones (`strings_region.rs`); the secret masters mostly speak in their
//! own words (`strings_hidden.rs`).
//!
//! So that it sounds like people and not a machine: every persona has several wordings for
//! each moment, dealt like a shuffled deck (none comes back before the others have been said,
//! across matches too), the players do not all speak at once, and small talk waits for a
//! quiet moment.

use std::cell::RefCell;
use std::collections::HashMap;

use escova_core::card::Rng;

use super::{Character, Mode, Table};
use crate::app::Ctx;
use crate::data::{self, Cue, Persona, Region, Voice};

/// Seconds after a line before another one may come (the big moments do not wait).
const PAUSE: f32 = 3.0;
/// Seconds of quiet before a player thinks aloud on their turn.
const SMALL_TALK_PAUSE: f32 = 16.0;

/// How often a secret master says one of their own wordings rather than their persona's.
const OWN_WORDS: f32 = 0.75;

/// The wordings not said yet of a voice's moment, and the last one said.
type Deck = (Vec<usize>, Option<usize>);

thread_local! {
    static DECKS: RefCell<HashMap<(Voice, Cue), Deck>> = RefCell::new(HashMap::new());
}

/// Draws a wording for a voice and moment: all of them, in a shuffled order, before any
/// comes back, and never the same one twice in a row.
fn draw(rng: &mut Rng, v: impl Into<Voice>, cue: Cue) -> &'static str {
    let v = v.into();
    let n = data::line_count(v, cue);
    if n == 0 {
        return "";
    }
    let k = DECKS.with(|d| {
        let mut d = d.borrow_mut();
        let (deck, last) = d.entry((v, cue)).or_default();
        if deck.is_empty() {
            deck.extend(0..n);
            rng.shuffle(deck);
            // the next one drawn is the last of the vector: not the one just said
            if n > 1 && deck.last() == last.as_ref() {
                deck.swap(0, n - 1);
            }
        }
        let k = deck.pop().unwrap_or(0);
        *last = Some(k);
        k
    });
    data::line(v, cue, k)
}

impl Table {
    /// Whether the computer players talk at this table: offline, outside the tutorial.
    pub(super) fn talks(&self) -> bool {
        !self.is_online() && self.mode != Mode::Tutorial
    }

    /// How a seat talks (and plays), if it is a computer player who talks.
    pub(super) fn persona(&self, seat: usize) -> Option<Persona> {
        if !self.talks() || seat == self.me || !self.seats.get(seat).is_some_and(|s| s.bot) {
            return None;
        }
        match self.character() {
            Some(Character::Stage(stage)) if self.character_seats().contains(&seat) => Some(data::stage_persona(stage)),
            Some(Character::Hidden(h)) if self.character_seats().contains(&seat) => Some(h.persona()),
            _ => self.seats.get(seat).map(|s| Persona::of_name(&s.name)),
        }
    }

    /// How a seat plays its cards and how quickly, if it is a computer player who talks.
    pub(super) fn manner(&self, seat: usize) -> Option<(escova_core::ai::Style, f32)> {
        let p = self.persona(seat)?;
        let style = match self.character() {
            Some(Character::Hidden(h)) if self.is_character(seat) => h.style(),
            _ => p.style(),
        };
        Some((style, p.tempo()))
    }

    /// A wording of `seat` for a moment: their persona's, now and then their place's, and
    /// for a secret master mostly their own.
    fn wording(&self, rng: &mut Rng, seat: usize, p: Persona, cue: Cue) -> &'static str {
        let ch = if self.is_character(seat) { self.character() } else { None };
        let (own, region) = match ch {
            Some(Character::Hidden(h)) => (Some(Voice::Hidden(h)), h.region()),
            Some(Character::Stage(i)) => (None, Region::of_venue((i / data::STAGES_PER_VENUE) as u8)),
            None => (None, None),
        };
        if let Some(v) = own
            && data::line_count(v, cue) > 0
            && rng.unit() < OWN_WORDS
        {
            return draw(rng, v, cue);
        }
        if let Some(r) = region
            && data::line_count(Voice::Region(r), cue) > 0
            && rng.unit() < p.regional()
        {
            return draw(rng, Voice::Region(r), cue);
        }
        draw(rng, p, cue)
    }

    /// The computer players against the local player.
    fn rivals(&self) -> Vec<usize> {
        (0..self.n()).filter(|&p| self.side(p) != self.my_team() && self.persona(p).is_some()).collect()
    }

    /// The local player's partner, when it is a computer player.
    fn partner(&self) -> Option<usize> {
        (0..self.n()).find(|&p| p != self.me && self.side(p) == self.my_team() && self.persona(p).is_some())
    }

    /// The rival who answers for their side: the Journey character when there is one.
    fn rival_voice(&self, c: &mut Ctx) -> Option<usize> {
        let chars = self.character_seats();
        let rivals = self.rivals();
        if let Some(&s) = rivals.iter().find(|s| chars.contains(s)) {
            return Some(s);
        }
        (!rivals.is_empty()).then(|| rivals[c.fx.rng.below(rivals.len())])
    }

    /// Whether a seat is the Journey character (who talks more than the others).
    fn is_character(&self, seat: usize) -> bool {
        self.character_seats().contains(&seat)
    }

    /// `seat` says a line for `cue` after `delay` seconds, with probability `chance`, unless
    /// someone has just spoken (small talk waits longer; the hello never waits).
    pub(super) fn speak(&mut self, c: &mut Ctx, seat: usize, cue: Cue, delay: f32, chance: f32) {
        let Some(p) = self.persona(seat) else { return };
        let quiet = self.time - self.talk_last;
        let wait = match cue {
            Cue::Hello | Cue::Revenge | Cue::Again => 0.0,
            Cue::Think => SMALL_TALK_PAUSE,
            Cue::Lead | Cue::Behind => PAUSE * 2.0,
            _ => PAUSE,
        };
        if quiet < wait || c.fx.rng.unit() > chance {
            return;
        }
        let text = self.wording(&mut c.fx.rng, seat, p, cue);
        if text.is_empty() {
            return;
        }
        self.talk_last = self.time + delay.max(0.0);
        self.say_later(seat, text.to_string(), delay.max(0.0));
    }

    /// The match starts: the Journey character always greets, elsewhere often someone does.
    /// Someone met before often remembers how the last match went.
    pub(super) fn talk_hello(&mut self, c: &mut Ctx) {
        let Some(seat) = self.rival_voice(c) else { return };
        let ch = self.is_character(seat);
        let memory = self.seats.get(seat).and_then(|s| c.save.rivals.get(&s.name)).copied();
        if let Some(r) = memory
            && c.fx.rng.unit() < if ch { 0.8 } else { 0.55 }
        {
            self.speak(c, seat, if r.last_won { Cue::Revenge } else { Cue::Again }, 0.0, 1.0);
        } else {
            self.speak(c, seat, Cue::Hello, 0.0, if ch { 1.0 } else { 0.7 });
        }
    }

    /// The match is over: the computer players against the player remember it.
    pub(super) fn remember_rivals(&self, c: &mut Ctx, won: bool) {
        if !self.talks() {
            return;
        }
        for seat in self.rivals() {
            if let Some(s) = self.seats.get(seat) {
                c.save.met_rival(&s.name, won);
            }
        }
    }

    /// A computer player's turn: now and then they think aloud.
    pub(super) fn talk_turn(&mut self, c: &mut Ctx, player: usize) {
        let chance = if self.is_character(player) { 0.12 } else { 0.08 };
        self.speak(c, player, Cue::Think, 0.2, chance);
    }

    /// A capture by `player`, `at` seconds into its animation: an escova, the settebello.
    pub(super) fn talk_capture(&mut self, c: &mut Ctx, player: usize, escova: bool, settebello: bool, at: f32) {
        if !self.talks() || !(escova || settebello) {
            return;
        }
        // the settebello taken in an escova: nobody at the table keeps quiet about that
        let bello = escova && settebello;
        if player != self.me {
            let ch = self.is_character(player);
            if escova {
                self.speak(c, player, Cue::Escova, at, if ch || bello { 0.9 } else { 0.5 });
            } else {
                self.speak(c, player, Cue::Sette, at, if ch { 0.85 } else { 0.45 });
            }
            return;
        }
        // the local player's: the partner applauds, or a rival takes it in their own way
        let partner = self.partner();
        if let Some(pa) = partner
            && c.fx.rng.unit() < if escova { 0.45 } else { 0.6 }
        {
            self.speak(c, pa, Cue::Praise, at, 0.9);
        } else if escova && let Some(r) = self.rival_voice(c) {
            self.speak(c, r, Cue::Hurt, at, if bello { 0.9 } else if self.is_character(r) { 0.75 } else { 0.5 });
        }
    }

    /// The sopro: `player` collected the 15 the player before them forgot to take.
    pub(super) fn talk_sopro(&mut self, c: &mut Ctx, player: usize, at: f32) {
        if !self.talks() {
            return;
        }
        let n = self.n();
        let forgetful = (player + n - 1) % n;
        if forgetful == self.me && player != self.me {
            self.speak(c, player, Cue::Sopro, at, 0.85);
        } else if player == self.me {
            self.speak(c, forgetful, Cue::Caught, at, 0.85);
        }
    }

    /// After a round that does not end the match: someone remarks on the score.
    pub(super) fn talk_round(&mut self, c: &mut Ctx, scores: &[u32]) {
        let Some(seat) = self.rival_voice(c) else { return };
        let (theirs, mine) = (scores[self.side(seat)], scores[self.my_team()]);
        if theirs != mine {
            let cue = if theirs > mine { Cue::Lead } else { Cue::Behind };
            let chance = if self.is_character(seat) { 0.6 } else { 0.4 };
            self.speak(c, seat, cue, 0.0, chance);
        }
    }

    /// The match is over: a rival's parting words, shown with the result.
    pub(super) fn talk_parting(&mut self, c: &mut Ctx, won: bool) {
        let Some(seat) = self.rival_voice(c) else { return };
        let Some(p) = self.persona(seat) else { return };
        let text = self.wording(&mut c.fx.rng, seat, p, if won { Cue::Lose } else { Cue::Win });
        self.parting = Some((seat, text)).filter(|p| !p.1.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every wording of a moment comes once before any comes back, and never twice in a row.
    #[test]
    fn wordings_are_dealt_like_a_deck() {
        let mut rng = Rng::new(7);
        for p in Persona::ALL {
            for cue in [Cue::Hello, Cue::Escova, Cue::Think, Cue::Praise] {
                let n = data::line_count(p, cue);
                let mut last = "";
                for _ in 0..3 {
                    let round: Vec<&str> = (0..n).map(|_| draw(&mut rng, p, cue)).collect();
                    let distinct: std::collections::HashSet<_> = round.iter().collect();
                    assert_eq!(distinct.len(), n, "{p:?} {cue:?} repeated a wording within a round");
                    assert_ne!(round[0], last, "{p:?} {cue:?} said the same wording twice in a row");
                    last = round[n - 1];
                }
            }
        }
    }
}
