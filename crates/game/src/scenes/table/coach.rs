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
    Escova,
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
}

fn card(rank: u8, suit: Suit) -> Card {
    Card { rank, suit }
}

impl Coach {
    pub fn new() -> Coach {
        Coach { step: Step::Welcome, t: 0.0 }
    }

    fn go(&mut self, s: Step) {
        self.step = s;
        self.t = 0.0;
    }

    /// Info steps stop the game until the player taps OK.
    pub fn blocking(&self) -> bool {
        matches!(self.step, Step::Welcome | Step::SetteBello | Step::EscovaDone | Step::SoproDone)
    }

    /// Cards to point at.
    pub fn highlight(&self) -> Vec<Card> {
        match self.step {
            Step::PickEight => vec![card(8, Suit::Clubs)],
            Step::PickSeven => vec![card(7, Suit::Coins)],
            Step::Escova => vec![card(2, Suit::Coins), card(2, Suit::Cups), card(4, Suit::Swords), card(6, Suit::Clubs), card(1, Suit::Swords)],
            Step::Sopro => vec![card(4, Suit::Cups), card(6, Suit::Swords), card(5, Suit::Cups)],
            _ => vec![],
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
        match self.step {
            Step::PickEight | Step::PickSeven | Step::Capture => c == card(8, Suit::Clubs) && take == [card(7, Suit::Coins)],
            Step::Escova => {
                let want = [card(2, Suit::Cups), card(4, Suit::Swords), card(6, Suit::Clubs), card(1, Suit::Swords)];
                c == card(2, Suit::Coins) && take.len() == 4 && want.iter().all(|w| take.contains(w))
            }
            // the 15 on the table first
            Step::Sopro => false,
            _ => true,
        }
    }

    pub fn selected_hand(&mut self) {
        if self.step == Step::PickEight {
            self.go(Step::PickSeven);
        }
    }

    pub fn selected_table(&mut self) {
        if self.step == Step::PickSeven {
            self.go(Step::Capture);
        }
    }

    pub fn played(&mut self, c: Card) {
        if c == card(8, Suit::Clubs) {
            self.go(Step::SetteBello);
            self.t = -1.6;
        } else if c == card(2, Suit::Coins) {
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
            Step::Escova => tr("tut_escova"),
            Step::EscovaDone => tr("tut_escova_done"),
            Step::Sopro => tr("tut_sopro"),
            Step::SoproDone => tr("tut_sopro_done"),
            Step::LastCard | Step::Free => return None,
        })
    }
}

impl Table {
    pub(super) fn coach_update(&mut self, _c: &mut Ctx, dt: f32) {
        let my_turn = self.turn == self.me && self.idle() && self.queue.is_empty();
        let forgotten = self.forgotten.is_some();
        let Some(co) = &mut self.coach else { return };
        co.t += dt;
        match co.step {
            Step::WaitOpponent if my_turn => co.go(Step::Escova),
            Step::LastCard if my_turn && forgotten => co.go(Step::Sopro),
            _ => {}
        }
        // after a selection the player can still undo: keep the steps in sync
        if co.step == Step::Capture && self.sel_table.is_empty() {
            co.go(Step::PickSeven);
        }
        if (co.step == Step::PickSeven || co.step == Step::Capture) && self.sel_hand.is_none() {
            co.go(Step::PickEight);
        }
    }

    pub(super) fn draw_coach(&mut self, c: &mut Ctx) {
        let Some(co) = &self.coach else { return };
        if co.t < 0.0 || self.summary.is_some() || self.result.is_some() {
            return;
        }
        let Some(text) = co.text() else { return };
        let blocking = co.blocking();
        let step = co.step;
        let t = co.t;
        let (w, h) = (c.g.w, c.g.h);
        let k = out_cubic(t / 0.35);
        if blocking {
            c.ui.push_layer();
            widgets::dim(&mut c.g, out_cubic(t / 0.3) * 0.7);
        }
        // what the lesson is about: the first highlighted card, or the capture button
        let targets = co.highlight();
        let first = targets.first().and_then(|cd| self.spr.iter().find(|s| s.card == Some(*cd)).map(|s| s.cur));
        let card_target = first.filter(|_| step != Step::Escova || self.sel_hand.is_none()).map(|p| vec2(p.pos.x, p.pos.y - p.w / RATIO * 0.5 - 18.0));
        let button_target = (step == Step::Capture || (step == Step::Sopro && self.sopro_take().is_some()))
            .then(|| if self.compact() { vec2(w - 165.0, h - 114.0) } else { vec2(w - 184.0, h - 132.0 - 14.0) });
        let point = if blocking { None } else { button_target.or(card_target) };
        c.g.push_alpha(k);
        c.g.push_offset(0.0, (1.0 - k) * 12.0);
        // on a phone the note covers the rival's hand at the top, above the table cards (and
        // clear of the score panel)
        let at = if self.compact() { vec2((w - 260.0) * 0.5, 14.0) } else { vec2(w * 0.5, 160.0) };
        let note = self.draw_tip(c, text, at, point);
        c.g.pop();
        c.g.pop();
        // a small brass arrow resting over each target
        if !blocking {
            let bob = (c.g.t * 3.0).sin() * 5.0;
            for p in [card_target, button_target].into_iter().flatten() {
                let y = p.y - 26.0 - bob;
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
