//! Invitations: a player who is online asks another, by name, for a match of two, rated like
//! a ranked one or friendly. Both must be in the menus; the invited player has
//! `invite_window` to answer. A player has one invitation out and holds one at a time.
//! Queueing, a room, a match or leaving calls it off for the other. The same two players
//! may play `invite_ranked_day` rated matches by invitation a day, which keeps friends from
//! farming the rating between themselves (rematches of a rated match count too, see
//! `rematch.rs`), and a player who said no is left alone by that inviter for
//! `invite_cooldown`.

use std::time::{Duration, Instant};

use escova_core::protocol::{ErrorCode, InviteEnd, MatchKind, OnlinePlayer, Presence, ServerMsg, sanitize_name};

use crate::state::{Budget, State};
use crate::store::name_key;

pub struct Invite {
    from: String,
    to: String,
    ranked: bool,
    expires: Instant,
}

/// The two players of a pair in one order, whoever invited.
fn pair(a: &str, b: &str) -> (String, String) {
    if a <= b { (a.to_string(), b.to_string()) } else { (b.to_string(), a.to_string()) }
}

const DAY: Duration = Duration::from_secs(24 * 3600);

impl State {
    fn name_of(&self, token: &str) -> String {
        self.accounts.get(token).map(|a| a.profile.name.clone()).unwrap_or_default()
    }

    fn invite_off(&mut self, to: &str, other: &str, why: InviteEnd) {
        let name = self.name_of(other);
        self.send_to(to, &ServerMsg::InviteOff { name, why });
    }

    /// Whether the player takes part in an invitation, either way.
    pub(crate) fn in_invite(&self, token: &str) -> bool {
        self.invites.iter().any(|i| i.from == token || i.to == token)
    }

    /// `Invite`: asks the player called `raw` for a match.
    pub(crate) fn invite(&mut self, token: &str, raw: &str, ranked: bool) {
        // a table on the local network has its room for that
        if self.cfg.lan || self.activity.contains_key(token) {
            return self.fail(token, ErrorCode::Busy);
        }
        if self.over_budget(Budget::Invite, token) {
            return self.fail(token, ErrorCode::RateLimited);
        }
        // a new invitation takes the place of the one that was out
        self.invite_cancel(token);
        let key = sanitize_name(raw).map(|n| name_key(&n)).unwrap_or_else(|| name_key(raw));
        let off = |name: &str, why| ServerMsg::InviteOff { name: name.to_string(), why };
        let Some(to) = self.names.get(&key).cloned().filter(|t| t != token && self.is_online(t)) else {
            return self.send_to(token, &off(raw.trim(), InviteEnd::Gone));
        };
        let name = self.name_of(&to);
        let now = Instant::now();
        let snubbed = self.invite_snubs.get(&(token.to_string(), to.clone())).is_some_and(|&until| until > now);
        if snubbed || self.activity.contains_key(&to) || self.in_invite(&to) || self.in_invite(token) || self.rematch_of.contains_key(&to) {
            return self.send_to(token, &off(&name, InviteEnd::Busy));
        }
        if ranked && self.invite_pair_full(token, &to, now) {
            return self.send_to(token, &off(&name, InviteEnd::Limit));
        }
        let Some(a) = self.accounts.get(token) else { return };
        let from = OnlinePlayer {
            name: a.profile.name.clone(),
            country: a.profile.country.clone(),
            look: a.profile.look.clone(),
            trophies: a.profile.trophies,
            presence: Presence::Menu,
        };
        let secs = self.cfg.invite_window.as_secs().max(1) as u32;
        self.invites.push(Invite { from: token.to_string(), to: to.clone(), ranked, expires: now + self.cfg.invite_window });
        self.send_to(&to, &ServerMsg::Invited { from, ranked, secs });
        self.send_to(token, &ServerMsg::Inviting { name, ranked, secs });
    }

    /// Whether `a` and `b` have played all the rated matches they may play together today
    /// by agreement (an invitation, or a rematch of a rated match).
    pub(crate) fn invite_pair_full(&self, a: &str, b: &str, now: Instant) -> bool {
        self.invite_pairs.get(&pair(a, b)).is_some_and(|&(start, n)| now.duration_since(start) < DAY && n >= self.cfg.invite_ranked_day)
    }

    /// Counts one more rated match that `a` and `b` agreed to play together.
    pub(crate) fn count_rated_pair(&mut self, a: &str, b: &str, now: Instant) {
        let e = self.invite_pairs.entry(pair(a, b)).or_insert((now, 0));
        if now.duration_since(e.0) >= DAY {
            *e = (now, 0);
        }
        e.1 += 1;
    }

    /// `InviteCancel`: the inviter takes the invitation back.
    pub(crate) fn invite_cancel(&mut self, token: &str) {
        if let Some(i) = self.invites.iter().position(|i| i.from == token) {
            let inv = self.invites.remove(i);
            self.invite_off(&inv.to, token, InviteEnd::Cancelled);
        }
    }

    /// `InviteAnswer`: the invited player's yes or no.
    pub(crate) fn invite_answer(&mut self, token: &str, accept: bool) {
        let Some(i) = self.invites.iter().position(|i| i.to == token) else {
            // gone already: say so, so the question closes
            return self.send_to(token, &ServerMsg::InviteOff { name: String::new(), why: InviteEnd::Expired });
        };
        let inv = self.invites.remove(i);
        let now = Instant::now();
        if !accept {
            self.invite_snubs.insert((inv.from.clone(), inv.to.clone()), now + self.cfg.invite_cooldown);
            return self.invite_off(&inv.from, token, InviteEnd::Declined);
        }
        // both must still be free to play
        let free = |st: &State, t: &str| st.is_online(t) && !st.activity.contains_key(t);
        if !free(self, &inv.from) || !free(self, token) {
            let why = if self.is_online(&inv.from) { InviteEnd::Busy } else { InviteEnd::Gone };
            self.invite_off(token, &inv.from, why);
            return self.invite_off(&inv.from, token, InviteEnd::Busy);
        }
        if inv.ranked {
            if self.invite_pair_full(&inv.from, token, now) {
                self.invite_off(token, &inv.from, InviteEnd::Limit);
                return self.invite_off(&inv.from, token, InviteEnd::Limit);
            }
            self.count_rated_pair(&inv.from, token, now);
        }
        self.leave_rematch(&inv.from);
        self.leave_rematch(token);
        let mut tokens = vec![inv.from.clone(), token.to_string()];
        self.rng.shuffle(&mut tokens);
        let seats = tokens.iter().map(|t| self.human_seat(t)).collect();
        let kind = if inv.ranked { MatchKind::Ranked } else { MatchKind::Friendly };
        tracing::info!(ranked = inv.ranked, "match by invitation");
        self.start_game(kind, self.cfg.ranked_cfg, seats, None);
    }

    /// Calls off the invitations that ran out and those whose players left or went on to
    /// something else.
    pub(crate) fn tick_invites(&mut self, now: Instant) {
        let mut i = 0;
        while i < self.invites.len() {
            let inv = &self.invites[i];
            let gone = |t: &str| !self.is_online(t);
            let busy = |t: &str| self.activity.contains_key(t);
            // (what the inviter is told, what the invited player is told)
            let end = if gone(&inv.from) || busy(&inv.from) {
                Some((None, Some(InviteEnd::Cancelled)))
            } else if gone(&inv.to) {
                Some((Some(InviteEnd::Gone), None))
            } else if busy(&inv.to) {
                Some((Some(InviteEnd::Busy), Some(InviteEnd::Cancelled)))
            } else if inv.expires <= now {
                Some((Some(InviteEnd::Expired), Some(InviteEnd::Expired)))
            } else {
                None
            };
            let Some((from, to)) = end else {
                i += 1;
                continue;
            };
            let inv = self.invites.remove(i);
            if let Some(why) = from {
                self.invite_off(&inv.from, &inv.to, why);
            }
            if let Some(why) = to {
                self.invite_off(&inv.to, &inv.from, why);
            }
        }
    }

    /// Forgets the counters of pairs and refusals that no longer hold.
    pub(crate) fn invite_housekeeping(&mut self, now: Instant) {
        self.invite_snubs.retain(|_, until| *until > now);
        self.invite_pairs.retain(|_, (start, _)| now.duration_since(*start) < DAY);
    }
}
