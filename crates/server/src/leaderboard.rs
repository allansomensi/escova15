//! Ranked leaderboard: players with at least one ranked match, sorted by trophies, then
//! wins, then name. The sorted lists are cached and rebuilt at most every
//! `cfg.leaderboard_refresh`, and only when something changed.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::Instant;

use escova_core::protocol::{RankRow, Scope, ServerMsg, clean_country};

use crate::state::State;
use crate::store::{Account, name_key};

/// Rows returned per scope.
pub const TOP: usize = 100;

#[derive(Default)]
pub struct Board {
    /// Accounts changed since the last rebuild.
    pub dirty: bool,
    built_at: Option<Instant>,
    global: Vec<RankRow>,
    global_total: u32,
    /// country → (top rows, ranked players)
    countries: HashMap<String, (Vec<RankRow>, u32)>,
    /// token → (global position, country, position in that country)
    pos: HashMap<String, (u32, String, u32)>,
}

fn row(pos: u32, a: &Account) -> RankRow {
    let p = &a.profile;
    RankRow {
        pos,
        name: p.name.clone(),
        country: p.country.clone(),
        look: p.look.clone(),
        trophies: p.trophies,
        wins: p.wins,
    }
}

impl State {
    fn board_refresh(&mut self) {
        let now = Instant::now();
        let fresh = self
            .board
            .built_at
            .is_some_and(|t| now.duration_since(t) < self.cfg.leaderboard_refresh);
        if self.board.built_at.is_some() && (!self.board.dirty || fresh) {
            return;
        }
        let mut list: Vec<(&String, &Account)> = self
            .accounts
            .iter()
            .filter(|(_, a)| a.ranked_games > 0)
            .collect();
        list.sort_by_cached_key(|(t, a)| {
            (
                Reverse(a.profile.trophies),
                Reverse(a.profile.wins),
                name_key(&a.profile.name),
                (*t).clone(),
            )
        });
        let mut b = Board {
            dirty: false,
            built_at: Some(now),
            global_total: list.len() as u32,
            ..Default::default()
        };
        for (i, (token, acc)) in list.iter().enumerate() {
            let gpos = i as u32 + 1;
            if i < TOP {
                b.global.push(row(gpos, acc));
            }
            let mut cpos = 0;
            if !acc.profile.country.is_empty() {
                let entry = b.countries.entry(acc.profile.country.clone()).or_default();
                entry.1 += 1;
                cpos = entry.1;
                if entry.0.len() < TOP {
                    entry.0.push(row(cpos, acc));
                }
            }
            b.pos
                .insert((*token).clone(), (gpos, acc.profile.country.clone(), cpos));
        }
        self.board = b;
    }

    /// Top rows and the number of ranked players, globally or for one country.
    pub fn top_rows(&mut self, country: Option<&str>, limit: usize) -> (Vec<RankRow>, u32) {
        self.board_refresh();
        match country {
            None => (
                self.board.global.iter().take(limit).cloned().collect(),
                self.board.global_total,
            ),
            Some(cc) => match self.board.countries.get(cc) {
                Some((rows, total)) => (rows.iter().take(limit).cloned().collect(), *total),
                None => (Vec::new(), 0),
            },
        }
    }

    /// `Leaderboard` reply. `me` is the requester's own row (with its real position)
    /// whenever they are ranked in that scope, whether or not they are in the top rows.
    pub fn leaderboard_msg(&mut self, scope: Scope, token: Option<&str>) -> ServerMsg {
        let scope = match scope {
            Scope::Global => Scope::Global,
            Scope::Country(cc) => Scope::Country(clean_country(&cc)),
        };
        let country = match &scope {
            Scope::Global => None,
            Scope::Country(cc) => Some(cc.clone()),
        };
        let (rows, total) = match country.as_deref() {
            Some("") => (Vec::new(), 0),
            c => self.top_rows(c, TOP),
        };
        let me = token.and_then(|t| {
            let (gpos, cc, cpos) = self.board.pos.get(t)?;
            let pos = match country.as_deref() {
                None => *gpos,
                Some(c) if c == cc && *cpos > 0 => *cpos,
                Some(_) => return None,
            };
            self.accounts.get(t).map(|a| row(pos, a))
        });
        ServerMsg::Leaderboard {
            scope,
            rows,
            me,
            total,
        }
    }
}
