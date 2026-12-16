//! Friends: each account keeps a list of other players, to see who of them is online and
//! invite them in one go, and the server remembers the humans each account met in online
//! matches lately. The list goes one way, like favourites: nobody is asked, and nobody is
//! told they were added. Both lists hold account tokens, so they follow a change of name and
//! the account to every device; the players are sent by name, never by token.

use std::collections::HashSet;

use escova_core::protocol::{
    ErrorCode, FRIENDS_MAX, FriendRefusal, FriendRow, MatchKind, NAME_MAX, Presence, RECENT_MAX, RecentRow, ServerMsg,
    now_secs, sanitize_name,
};
use serde::{Deserialize, Serialize};

use crate::bots::BOT_NAMES;
use crate::state::{Budget, ConnId, State, error};
use crate::store::Account;

/// A human an account met in an online match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// The other player's account.
    pub token: String,
    /// When the match ended (unix seconds).
    pub at: u64,
    pub kind: MatchKind,
    /// Whether the account's side won.
    pub won: bool,
    /// Whether they played on the account's side (a Duo partner).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partner: bool,
}

/// Puts the humans of a match that just ended at the top of `acc`'s list of players met:
/// `met` holds their tokens and whether each played on `acc`'s side. Someone already on the
/// list moves up; the oldest fall off past [`RECENT_MAX`].
pub fn remember(acc: &mut Account, met: &[(String, bool)], kind: MatchKind, won: bool) {
    if met.is_empty() {
        return;
    }
    let at = now_secs();
    acc.recent.retain(|r| !met.iter().any(|(t, _)| *t == r.token));
    let new = met.iter().map(|(token, partner)| Recent { token: token.clone(), at, kind, won, partner: *partner });
    acc.recent.splice(0..0, new);
    acc.recent.truncate(RECENT_MAX);
}

/// Whether `name` is one a bot of the server plays under (a name of [`BOT_NAMES`], perhaps
/// with digits after it, as when every name is in use).
fn is_bot_name(name: &str) -> bool {
    let stem = name.trim().trim_end_matches(|c: char| c.is_ascii_digit());
    BOT_NAMES.iter().any(|(n, _)| n.eq_ignore_ascii_case(stem))
}

impl State {
    /// A player as the lists of friends show them, when the account exists.
    fn friend_row(&self, me: &Account, token: &str) -> Option<FriendRow> {
        let p = &self.accounts.get(token)?.profile;
        Some(FriendRow {
            name: p.name.clone(),
            country: p.country.clone(),
            look: p.look.clone(),
            trophies: p.trophies,
            online: self.presence_of(token),
            friend: me.friends.iter().any(|f| f == token),
        })
    }

    /// The answer to `Friends` for the account `token`.
    pub(crate) fn friends_msg(&self, token: &str) -> ServerMsg {
        let Some(me) = self.accounts.get(token) else {
            return ServerMsg::Friends { friends: Vec::new(), recent: Vec::new() };
        };
        let mut friends: Vec<FriendRow> = me.friends.iter().filter_map(|t| self.friend_row(me, t)).collect();
        // those who can be invited now, then the others online, then those offline
        let order = |f: &FriendRow| match f.online {
            Some(Presence::Menu) => 0,
            Some(_) => 1,
            None => 2,
        };
        friends.sort_by_cached_key(|f| (order(f), f.name.to_lowercase()));
        let recent = me
            .recent
            .iter()
            .filter_map(|r| {
                let player = self.friend_row(me, &r.token)?;
                Some(RecentRow { player, at: r.at, kind: r.kind, won: r.won, partner: r.partner })
            })
            .collect();
        ServerMsg::Friends { friends, recent }
    }

    /// `AddFriend`: puts the player called `raw` on the list of `token`'s friends.
    pub(crate) fn add_friend(&mut self, cid: ConnId, token: &str, raw: &str) {
        if self.over_budget(Budget::Friends, token) {
            return self.send(cid, &error(ErrorCode::RateLimited));
        }
        let friend = match self.token_named(raw) {
            Some(t) if t != token => t,
            found => {
                let why = match found {
                    Some(_) => FriendRefusal::Yourself,
                    None if is_bot_name(raw) => FriendRefusal::Bot,
                    None => FriendRefusal::Unknown,
                };
                let name = sanitize_name(raw).unwrap_or_else(|| raw.trim().chars().take(NAME_MAX).collect());
                return self.send(cid, &ServerMsg::FriendRefused { name, why });
            }
        };
        let Some(acc) = self.accounts.get(token) else { return };
        // (an account deleted on request takes no room)
        let mut list: Vec<String> = acc.friends.iter().filter(|t| self.accounts.contains_key(*t)).cloned().collect();
        if !list.contains(&friend) {
            if list.len() >= FRIENDS_MAX {
                let name = self.accounts.get(&friend).map(|a| a.profile.name.clone()).unwrap_or_default();
                return self.send(cid, &ServerMsg::FriendRefused { name, why: FriendRefusal::Full });
            }
            list.push(friend);
        }
        if let Some(acc) = self.accounts.get_mut(token)
            && acc.friends != list
        {
            acc.friends = list;
            self.dirty.insert(token.to_string());
        }
        let m = self.friends_msg(token);
        self.send(cid, &m);
    }

    /// `RemoveFriend`: takes the player called `raw` off the list of `token`'s friends (a
    /// name that is not on it changes nothing).
    pub(crate) fn remove_friend(&mut self, cid: ConnId, token: &str, raw: &str) {
        if self.over_budget(Budget::Friends, token) {
            return self.send(cid, &error(ErrorCode::RateLimited));
        }
        if let Some(friend) = self.token_named(raw)
            && let Some(acc) = self.accounts.get_mut(token)
            && let Some(i) = acc.friends.iter().position(|t| *t == friend)
        {
            acc.friends.remove(i);
            self.dirty.insert(token.to_string());
        }
        let m = self.friends_msg(token);
        self.send(cid, &m);
    }

    /// Forgets the friends and the players met whose account is gone (deleted from the store
    /// on request): run once the accounts are loaded.
    pub(crate) fn forget_missing_friends(&mut self) {
        let known: HashSet<String> = self.accounts.keys().cloned().collect();
        for (token, acc) in &mut self.accounts {
            let before = acc.friends.len() + acc.recent.len();
            acc.friends.retain(|t| known.contains(t));
            acc.recent.retain(|r| known.contains(&r.token));
            if acc.friends.len() + acc.recent.len() != before {
                self.dirty.insert(token.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_met_latest_first_each_once() {
        let mut acc = Account::default();
        let t = |c: char| c.to_string().repeat(32);
        remember(&mut acc, &[(t('a'), false)], MatchKind::Ranked, true);
        remember(&mut acc, &[(t('b'), true), (t('c'), false), (t('d'), false)], MatchKind::Duo, false);
        let order: Vec<String> = acc.recent.iter().map(|r| r.token.clone()).collect();
        assert_eq!(order, [t('b'), t('c'), t('d'), t('a')]);
        assert!(acc.recent[0].partner && !acc.recent[1].partner);
        // a player met again moves to the top, with the latest match
        remember(&mut acc, &[(t('a'), false)], MatchKind::Friendly, false);
        assert_eq!(acc.recent.len(), 4);
        assert_eq!((acc.recent[0].token.clone(), acc.recent[0].kind, acc.recent[0].won), (t('a'), MatchKind::Friendly, false));
        // nobody met (a match against bots) changes nothing
        let before = acc.recent.clone();
        remember(&mut acc, &[], MatchKind::Ranked, true);
        assert_eq!(acc.recent, before);
        // the oldest fall off
        for i in 0..RECENT_MAX + 5 {
            remember(&mut acc, &[(format!("{i:032x}"), false)], MatchKind::Trio, true);
        }
        assert_eq!(acc.recent.len(), RECENT_MAX);
        assert_eq!(acc.recent[0].token, format!("{:032x}", RECENT_MAX + 4));
    }

    #[test]
    fn bot_names() {
        assert!(is_bot_name("Lucas"));
        assert!(is_bot_name(" giulia "));
        assert!(is_bot_name("Sofia42"));
        assert!(!is_bot_name("Lucas Lima"));
        assert!(!is_bot_name("Vera"));
    }
}
