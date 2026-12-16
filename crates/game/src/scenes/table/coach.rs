//! Interactive tutorial: paper notes guide the first moves of a stacked deal.

use escova_core::card::{Card, Suit};
use macroquad::prelude::*;

use super::*;
use crate::assets::Art;
use crate::ui::widgets::{self, Btn};
use escova_art::Icon;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Welcome,
    PickEight,
    PickSeven,
    Capture,
    SetteBello,
    WaitOpponent,
    /// The escova, a tap at a time like the first capture: the card of the hand, every card
    /// of the table, the button.
    EscovaHand,
    EscovaTable,
    EscovaTake,
    EscovaDone,
    /// Playing on, until the rival leaves a 15 on the table.
    LastCard,
    Sopro,
    SoproDone,
    Free,
}

pub struct Coach {
    step: Step,
    pub t: f32,
    /// The note shakes (1 → 0) after a tap the lesson turns down.
    nudge: f32,
}

/// What the lesson has the player do.
struct Lesson {
    /// The card played from the hand (none for the sopro, which plays no card).
    hand: Option<Card>,
    /// The table cards taken with it.
    table: &'static [Card],
}

const EIGHT: Card = Card { rank: 8, suit: Suit::Clubs };
const TWO: Card = Card { rank: 2, suit: Suit::Coins };
const CAPTURE: [Card; 1] = [Card { rank: 7, suit: Suit::Coins }];
const ESCOVA: [Card; 4] = [Card { rank: 2, suit: Suit::Cups }, Card { rank: 4, suit: Suit::Swords }, Card { rank: 6, suit: Suit::Clubs }, Card { rank: 1, suit: Suit::Swords }];
const SOPRO: [Card; 3] = [Card { rank: 4, suit: Suit::Cups }, Card { rank: 6, suit: Suit::Swords }, Card { rank: 5, suit: Suit::Cups }];

impl Coach {
    pub fn new() -> Coach {
        Coach { step: Step::Welcome, t: 0.0, nudge: 0.0 }
    }

    fn go(&mut self, s: Step) {
        self.step = s;
        self.t = 0.0;
    }

    /// Info steps stop the game until the player taps OK.
    pub fn blocking(&self) -> bool {
        matches!(self.step, Step::Welcome | Step::SetteBello | Step::EscovaDone | Step::SoproDone)
    }

    /// The move being taught, while one is.
    fn lesson(&self) -> Option<Lesson> {
        match self.step {
            Step::PickEight | Step::PickSeven | Step::Capture => Some(Lesson { hand: Some(EIGHT), table: &CAPTURE }),
            Step::EscovaHand | Step::EscovaTable | Step::EscovaTake => Some(Lesson { hand: Some(TWO), table: &ESCOVA }),
            Step::Sopro => Some(Lesson { hand: None, table: &SOPRO }),
            _ => None,
        }
    }

    /// Cards to point at.
    pub fn highlight(&self) -> Vec<Card> {
        match self.step {
            Step::PickEight => vec![EIGHT],
            Step::PickSeven => CAPTURE.to_vec(),
            _ => self.lesson().map(|l| l.hand.into_iter().chain(l.table.iter().copied()).collect()).unwrap_or_default(),
        }
    }

    /// The lesson of the sopro: the forgotten 15 is there to collect.
    pub fn sopro(&self) -> bool {
        self.step == Step::Sopro
    }

    /// The player collected the forgotten 15.
    pub fn collected(&mut self) {
        if self.step == Step::Sopro {
            self.go(Step::SoproDone);
            self.t = -2.4;
        }
    }

    /// Whether this move is the one being taught.
    pub fn allows(&self, c: Card, take: &[Card]) -> bool {
        match self.lesson() {
            // the 15 on the table first: no card is played
            Some(l) => l.hand == Some(c) && take.len() == l.table.len() && l.table.iter().all(|w| take.contains(w)),
            None => true,
        }
    }

    /// Whether the lesson is a capture with a card of the hand.
    pub fn captures(&self) -> bool {
        self.lesson().is_some_and(|l| l.hand.is_some())
    }

    /// Whether this card of the hand may be picked: during a lesson, only the lesson's (a
    /// card that cannot be played is not left picked, with a button that does nothing).
    pub fn picks_hand(&self, c: Card) -> bool {
        self.lesson().is_none_or(|l| l.hand == Some(c))
    }

    /// Whether this card of the table may be picked: during a lesson, only the lesson's.
    pub fn picks_table(&self, c: Card) -> bool {
        self.lesson().is_none_or(|l| l.table.contains(&c))
    }

    /// A tap the lesson turned down: the note shakes, so the eye goes back to it.
    pub fn refused(&mut self) {
        self.nudge = 1.0;
    }

    /// The cards the lesson still waits for, given what is picked: the hand's card first,
    /// then the table's. Empty once the move is ready for the button.
    fn missing(&self, hand: Option<Card>, table: &[Card]) -> Vec<Card> {
        let Some(l) = self.lesson() else { return vec![] };
        match l.hand {
            Some(h) if hand != Some(h) => vec![h],
            _ => l.table.iter().copied().filter(|c| !table.contains(c)).collect(),
        }
    }

    pub fn played(&mut self, c: Card) {
        if c == EIGHT {
            self.go(Step::SetteBello);
            self.t = -1.6;
        } else if c == TWO {
            self.go(Step::EscovaDone);
            self.t = -2.6;
        }
    }

    fn text(&self) -> Option<&'static str> {
        Some(match self.step {
            Step::Welcome => tr("tut_welcome"),
            Step::PickEight => tr("tut_pick_eight"),
            Step::PickSeven => tr("tut_pick_seven"),
            Step::Capture => tr("tut_capture"),
            Step::SetteBello => tr("tut_settebello"),
            Step::WaitOpponent => tr("tut_wait"),
            Step::EscovaHand => tr("tut_escova"),
            Step::EscovaTable => tr("tut_escova_table"),
            Step::EscovaTake => tr("tut_escova_take"),
            Step::EscovaDone => tr("tut_escova_done"),
            Step::Sopro => tr("tut_sopro"),
            Step::SoproDone => tr("tut_sopro_done"),
            Step::LastCard | Step::Free => return None,
        })
    }
}

impl Table {
    /// The cards picked: the hand's and the table's.
    fn picked(&self) -> (Option<Card>, Vec<Card>) {
        (self.sel_hand.and_then(|i| self.spr[i].card), self.sel_table.iter().filter_map(|&i| self.spr[i].card).collect())
    }

    /// Whether the cards picked are the move the lesson teaches (true outside a lesson).
    pub(super) fn coach_ready(&self) -> bool {
        let (hand, table) = self.picked();
        self.coach.as_ref().is_none_or(|co| hand.is_none_or(|h| co.allows(h, &table)))
    }

    /// The lesson turned a tap or a move down. Nothing is refused in silence: the cards it
    /// still waits for shake under their arrows, and so does the note.
    pub(super) fn coach_refuse(&mut self, c: &mut Ctx, tapped: Option<usize>) {
        let (hand, table) = self.picked();
        let Some(co) = &mut self.coach else { return };
        co.refused();
        let missing = co.missing(hand, &table);
        for s in self.spr.iter_mut().filter(|s| s.card.is_some_and(|cd| missing.contains(&cd))) {
            s.shake = 1.0;
        }
        if let Some(i) = tapped {
            self.spr[i].shake = 1.0;
        }
        c.sfx(Sfx::UiError);
    }

    pub(super) fn coach_update(&mut self, _c: &mut Ctx, dt: f32) {
        let my_turn = self.turn == self.me && self.idle() && self.queue.is_empty();
        let forgotten = self.forgotten.is_some();
        let (hand, table) = self.picked();
        let Some(co) = &mut self.coach else { return };
        co.t += dt;
        co.nudge = (co.nudge - dt * 2.5).max(0.0);
        match co.step {
            Step::WaitOpponent if my_turn => co.go(Step::EscovaHand),
            Step::LastCard if my_turn && forgotten => co.go(Step::Sopro),
            _ => {}
        }
        // a capture is taught a tap at a time, and a tap can be undone: the note follows
        // what is picked
        let steps = match co.step {
            Step::PickEight | Step::PickSeven | Step::Capture => Some([Step::PickEight, Step::PickSeven, Step::Capture]),
            Step::EscovaHand | Step::EscovaTable | Step::EscovaTake => Some([Step::EscovaHand, Step::EscovaTable, Step::EscovaTake]),
            _ => None,
        };
        if let (Some(steps), Some(l)) = (steps, co.lesson()) {
            let at = if hand != l.hand {
                steps[0]
            } else if !l.table.iter().all(|c| table.contains(c)) {
                steps[1]
            } else {
                steps[2]
            };
            if at != co.step {
                co.go(at);
            }
        }
    }

    pub(super) fn draw_coach(&mut self, c: &mut Ctx) {
        let (hand, table) = self.picked();
        let Some(co) = &self.coach else { return };
        if co.t < 0.0 || self.summary.is_some() || self.result.is_some() {
            return;
        }
        let Some(text) = co.text() else { return };
        let blocking = co.blocking();
        let step = co.step;
        let t = co.t;
        let nudge = co.nudge;
        let (w, h) = (c.g.w, c.g.h);
        let k = out_cubic(t / 0.35);
        if blocking {
            c.ui.push_layer();
            widgets::dim(&mut c.g, out_cubic(t / 0.3) * 0.7);
        }
        // what the lesson waits for: every card still to tap, or the button once they all are
        let missing = co.missing(hand, &table);
        let card_targets: Vec<Vec2> = missing
            .iter()
            .filter_map(|cd| self.spr.iter().find(|s| s.card == Some(*cd)).map(|s| s.cur))
            .map(|p| vec2(p.pos.x, p.pos.y - p.w / RATIO * 0.5 - 18.0))
            .collect();
        let ready = co.lesson().is_some() && missing.is_empty();
        let button_target = (ready && (step != Step::Sopro || self.sopro_take().is_some()))
            .then(|| if self.compact() { vec2(w - 165.0, h - 114.0) } else { vec2(w - 184.0, h - 132.0 - 14.0) });
        let point = if blocking { None } else { button_target.or(card_targets.first().copied()) };
        c.g.push_alpha(k);
        c.g.push_offset((nudge * 38.0).sin() * nudge * 9.0, (1.0 - k) * 12.0);
        // on a phone the note covers the rival's hand at the top, above the table cards (and
        // clear of the score panel)
        // (between the rival's name plate on the left and the score panel on the right)
        let note = if self.compact() {
            let (left, right) = (400.0, w - 300.0);
            let bw = (right - left).clamp(420.0, 720.0);
            self.draw_tip_w(c, text, vec2((left + right) * 0.5, 14.0), point, bw)
        } else {
            self.draw_tip(c, text, vec2(w * 0.5, 160.0), point)
        };
        c.g.pop();
        c.g.pop();
        // a small brass arrow resting over each target
        if !blocking {
            let bob = (c.g.t * 3.0).sin() * 5.0;
            for p in card_targets.into_iter().chain(button_target) {
                // (never over the note: a card right under it keeps its arrow below the edge)
                let y = (p.y - 26.0).max(note.y + note.h + 16.0) - bob;
                c.g.push_alpha(k);
                c.art.draw_rot(&mut c.g, Art::Icon(Icon::ArrowRight), p.x + 1.5, y + 2.5, 44.0, std::f32::consts::FRAC_PI_2, hexa(0x000000, 0.45));
                c.art.draw_rot(&mut c.g, Art::Icon(Icon::ArrowRight), p.x, y, 44.0, std::f32::consts::FRAC_PI_2, BRASS_HI);
                c.g.pop();
            }
        }
        if blocking {
            let ok = tr("ok");
            // between the note and the table cards, covering neither
            let r = Rect::new(note.x + note.w * 0.5 - 100.0, note.y + note.h + 12.0, 200.0, 46.0);
            c.g.push_alpha(k);
            let clicked = widgets::button(c, "coach-ok", r, Btn::new(ok).brass().size(19.0).pulse(t > 1.2)) || (t > 0.4 && c.ui.key(KeyCode::Enter));
            c.g.pop();
            c.ui.pop_layer();
            if clicked && let Some(co) = &mut self.coach {
                match co.step {
                    Step::Welcome => co.go(Step::PickEight),
                    Step::SetteBello => co.go(Step::WaitOpponent),
                    Step::EscovaDone => co.go(Step::LastCard),
                    Step::SoproDone => co.go(Step::Free),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(step: Step) -> Coach {
        Coach { step, t: 0.0, nudge: 0.0 }
    }

    const FIVE: Card = Card { rank: 5, suit: Suit::Cups };

    #[test]
    fn the_lessons_are_moves_of_the_tutorial_deal() {
        let value = |cards: &[Card]| cards.iter().map(|c| c.value() as u32).sum::<u32>();
        assert_eq!(value(&[EIGHT]) + value(&CAPTURE), 15);
        assert_eq!(value(&[TWO]) + value(&ESCOVA), 15);
        assert_eq!(value(&SOPRO), 15);
        // the stacked deal holds them: the capture at once, the escova once the rival has laid
        // its ace, the sopro once the 6, the player's 5 and the rival's 4 are down
        let Driver::Local(l) = Driver::tutorial() else { panic!("a local match") };
        assert!(l.m.hands[0].contains(&EIGHT) && l.m.hands[0].contains(&TWO) && l.m.hands[0].contains(&FIVE));
        assert!(CAPTURE.iter().all(|c| l.m.table.contains(c)));
        let seen = |c: &Card| l.m.table.contains(c) || l.m.hands[1].contains(c);
        assert!(ESCOVA.iter().all(seen));
        assert!(SOPRO.iter().all(|c| seen(c) || *c == FIVE));
        assert!(l.m.validate(0, EIGHT, &CAPTURE).is_ok());
    }

    #[test]
    fn a_lesson_takes_its_move_and_no_other() {
        for step in [Step::EscovaHand, Step::EscovaTable, Step::EscovaTake] {
            let co = at(step);
            assert!(co.allows(TWO, &ESCOVA));
            // any order of the table cards
            let mut back = ESCOVA;
            back.reverse();
            assert!(co.allows(TWO, &back));
            // not a card short, not laid, not the other capture the hand has (5 + 4 + 6)
            assert!(!co.allows(TWO, &ESCOVA[..3]));
            assert!(!co.allows(TWO, &[]));
            assert!(!co.allows(FIVE, &[ESCOVA[1], ESCOVA[2]]));
            // and only its cards can be picked, so nothing that cannot be played stays picked
            assert!(co.picks_hand(TWO) && !co.picks_hand(FIVE));
            assert!(ESCOVA.iter().all(|c| co.picks_table(*c)));
        }
        let co = at(Step::Capture);
        assert!(co.allows(EIGHT, &CAPTURE) && !co.allows(EIGHT, &[]) && !co.allows(TWO, &CAPTURE));
        assert!(co.picks_table(CAPTURE[0]) && !co.picks_table(ESCOVA[0]));
        // the sopro plays no card: none of the hand is picked, the three of the table are
        let co = at(Step::Sopro);
        assert!(!co.picks_hand(FIVE) && !co.allows(FIVE, &SOPRO));
        assert!(SOPRO.iter().all(|c| co.picks_table(*c)));
        // outside the lessons, anything goes
        for step in [Step::LastCard, Step::Free] {
            let co = at(step);
            assert!(co.allows(FIVE, &[]) && co.picks_hand(FIVE) && co.picks_table(ESCOVA[0]));
        }
    }

    #[test]
    fn what_the_lesson_waits_for_follows_the_picks() {
        let co = at(Step::EscovaHand);
        // the card of the hand first, then every table card not picked yet, then nothing
        assert_eq!(co.missing(None, &[]), vec![TWO]);
        assert_eq!(co.missing(Some(TWO), &[]), ESCOVA.to_vec());
        assert_eq!(co.missing(Some(TWO), &[ESCOVA[0], ESCOVA[2]]), vec![ESCOVA[1], ESCOVA[3]]);
        assert!(co.missing(Some(TWO), &ESCOVA).is_empty());
        let co = at(Step::Sopro);
        assert_eq!(co.missing(None, &[SOPRO[1]]), vec![SOPRO[0], SOPRO[2]]);
        assert!(at(Step::Free).missing(None, &[]).is_empty());
    }
}
