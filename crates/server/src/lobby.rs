//! Matchmaking queues (Ranked 1v1, Duo 2v2) and private rooms (friendly matches).

use std::collections::HashSet;
use std::time::Instant;

use escova_core::ai::Level;
use escova_core::engine::MatchConfig;
use escova_core::protocol::{
    ErrorCode, MatchKind, QueueMode, ROOM_CODE_LEN, RoomInfo, SeatInfo, ServerMsg,
    clean_room_code,
};

use crate::bots;
use crate::game::GSeat;
use crate::state::{Activity, State};
use crate::store::name_key;

pub struct QueueEntry {
    pub token: String,
    pub since: Instant,
}

/// Level of the bots added to private rooms.
pub const ROOM_BOT_LEVEL: Level = Level::Hard;

pub struct RoomSeat {
    pub info: SeatInfo,
    /// `None` = bot.
    pub token: Option<String>,
    pub level: Level,
    /// Rematch vote (humans only).
    pub ready: bool,
}

pub struct Room {
    pub code: String,
    pub cfg: MatchConfig,
    pub seats: Vec<Option<RoomSeat>>,
    pub host: usize,
    /// The friendly match being played, if any.
    pub game: Option<u64>,
}

impl Room {
    pub fn seat_of(&self, token: &str) -> Option<usize> {
        self.seats
            .iter()
            .position(|s| s.as_ref().and_then(|s| s.token.as_deref()) == Some(token))
    }

    fn humans(&self) -> impl Iterator<Item = (usize, &String)> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().and_then(|s| s.token.as_ref()).map(|t| (i, t)))
    }

    fn is_human(&self, seat: usize) -> bool {
        self.seats
            .get(seat)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| s.token.is_some())
    }

    /// Makes sure the host is a human; returns false when no human is left.
    fn fix_host(&mut self) -> bool {
        if self.is_human(self.host) {
            return true;
        }
        let n = self.seats.len();
        match (1..=n)
            .map(|k| (self.host + k) % n)
            .find(|&i| self.is_human(i))
        {
            Some(i) => {
                self.host = i;
                true
            }
            None => false,
        }
    }
}

impl State {
    // ───────────────────────── queues ─────────────────────────

    pub fn queue_join(&mut self, token: &str, mode: QueueMode) {
        match self.activity.get(token) {
            Some(Activity::Queue(m)) if *m == mode => {
                self.send_to(token, &ServerMsg::Queued { mode });
                return;
            }
            Some(_) => return self.fail(token, ErrorCode::Busy),
            None => {}
        }
        if mode == QueueMode::Arena && !self.arena_open() {
            return self.fail(token, ErrorCode::ArenaClosed);
        }
        let entry = QueueEntry {
            token: token.to_string(),
            since: Instant::now(),
        };
        match mode {
            QueueMode::Ranked => self.ranked_queue.push(entry),
            QueueMode::Duo => self.duo_queue.push(entry),
            QueueMode::Trio => self.trio_queue.push(entry),
            QueueMode::Arena => self.arena_queue.push(entry),
        }
        self.activity
            .insert(token.to_string(), Activity::Queue(mode));
        self.send_to(token, &ServerMsg::Queued { mode });
    }

    pub fn queue_cancel(&mut self, token: &str) {
        if let Some(Activity::Queue(_)) = self.activity.get(token) {
            self.queue_remove(token);
            self.activity.remove(token);
        }
        self.send_to(token, &ServerMsg::QueueLeft);
    }

    pub fn queue_remove(&mut self, token: &str) {
        self.ranked_queue.retain(|e| e.token != token);
        self.duo_queue.retain(|e| e.token != token);
        self.trio_queue.retain(|e| e.token != token);
        self.arena_queue.retain(|e| e.token != token);
    }

    fn trophies(&self, token: &str) -> i32 {
        self.accounts
            .get(token)
            .map(|a| a.profile.trophies)
            .unwrap_or(0)
    }

    fn look_level(&self, token: &str) -> u16 {
        self.accounts
            .get(token)
            .map(|a| a.profile.look.level)
            .unwrap_or(1)
    }

    pub fn tick_queues(&mut self, now: Instant) {
        self.match_pairs(now, MatchKind::Ranked);
        self.match_duo(now);
        if self.arena_open() {
            self.match_pairs(now, MatchKind::Arena);
        } else if !self.arena_queue.is_empty() {
            // the event closed while they waited
            for e in std::mem::take(&mut self.arena_queue) {
                self.activity.remove(&e.token);
                self.send_to(&e.token, &ServerMsg::QueueLeft);
                self.fail(&e.token, ErrorCode::ArenaClosed);
            }
        }
    }

    fn pair_queue(&mut self, kind: MatchKind) -> &mut Vec<QueueEntry> {
        if kind == MatchKind::Arena { &mut self.arena_queue } else { &mut self.ranked_queue }
    }

    /// Pairs ranked (or Arena) players whose trophy difference is at most 100 + 25 per
    /// second waited (by the longer-waiting of the two), so anyone is paired in the end. Only
    /// humans meet: a player alone waits (bots only with the tests' `queue_bots`).
    fn match_pairs(&mut self, now: Instant, kind: MatchKind) {
        enum Action {
            Pair(usize, usize),
            Bot(usize),
        }
        loop {
            let q = if kind == MatchKind::Arena { &self.arena_queue } else { &self.ranked_queue };
            // where each queued player connects from (see `Config::pair_same_address`)
            let addr: Vec<Option<std::net::IpAddr>> = q
                .iter()
                .map(|e| {
                    self.conns
                        .values()
                        .find(|c| c.token.as_deref() == Some(e.token.as_str()))
                        .map(|c| crate::proxy::ip_key(c.ip))
                })
                .collect();
            let mut action = None;
            for i in 0..q.len() {
                let wait_i = now.duration_since(q[i].since);
                let ti = self.trophies(&q[i].token);
                let mut best: Option<(usize, i32)> = None;
                for (j, other) in q.iter().enumerate() {
                    if j == i || (!self.cfg.pair_same_address && addr[i].is_some() && addr[i] == addr[j]) {
                        continue;
                    }
                    let wait = wait_i.max(now.duration_since(other.since));
                    let allowed = 100.0 + 25.0 * wait.as_secs_f32();
                    let diff = (ti - self.trophies(&other.token)).abs();
                    if diff as f32 <= allowed && best.is_none_or(|(_, d)| diff < d) {
                        best = Some((j, diff));
                    }
                }
                if let Some((j, _)) = best {
                    action = Some(Action::Pair(i, j));
                    break;
                }
                if self.cfg.queue_bots.is_some_and(|d| wait_i >= d) {
                    action = Some(Action::Bot(i));
                    break;
                }
            }
            match action {
                None => break,
                Some(Action::Pair(i, j)) => {
                    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                    let a = self.pair_queue(kind).remove(hi).token;
                    let b = self.pair_queue(kind).remove(lo).token;
                    let mut tokens = vec![a, b];
                    self.rng.shuffle(&mut tokens);
                    let seats = tokens.iter().map(|t| self.human_seat(t)).collect();
                    let cfg = if kind == MatchKind::Arena { self.cfg.arena_cfg } else { self.cfg.ranked_cfg };
                    self.start_game(kind, cfg, seats, None);
                }
                Some(Action::Bot(i)) => {
                    let token = self.pair_queue(kind).remove(i).token;
                    let trophies = self.trophies(&token);
                    let level = bots::level_for(trophies, &mut self.rng);
                    let human = self.human_seat(&token);
                    let mut avoid = self.online_names();
                    avoid.insert(name_key(&human.info.name));
                    let look_level = self.look_level(&token);
                    let info = bots::seat_info(&mut self.rng, &avoid, trophies, look_level);
                    let bot = GSeat::bot(info, level);
                    let seats = if self.rng.below(2) == 0 {
                        vec![human, bot]
                    } else {
                        vec![bot, human]
                    };
                    let cfg = if kind == MatchKind::Arena { self.cfg.arena_cfg } else { self.cfg.ranked_cfg };
                    self.start_game(kind, cfg, seats, None);
                }
            }
        }
    }

    /// Groups of four (duo) or three (trio) humans, started once the queue holds enough of them
    /// (bots fill the missing seats only with the tests' `queue_bots`).
    /// Players queue alone, so their seats (and therefore teams 0+2 / 1+3) are random.
    fn match_duo(&mut self, now: Instant) {
        self.match_group(now, MatchKind::Duo);
        self.match_group(now, MatchKind::Trio);
    }

    fn match_group(&mut self, now: Instant, kind: MatchKind) {
        let n = if kind == MatchKind::Trio { 3 } else { 4 };
        let delay = self.cfg.queue_bots;
        loop {
            let take = if self.queue_of(kind).len() >= n {
                n
            } else if self
                .queue_of(kind)
                .first()
                .is_some_and(|e| delay.is_some_and(|d| now.duration_since(e.since) >= d))
            {
                self.queue_of(kind).len()
            } else {
                break;
            };
            let humans: Vec<String> = self.queue_of(kind).drain(..take).map(|e| e.token).collect();
            let avg_trophies =
                humans.iter().map(|t| self.trophies(t)).sum::<i32>() / humans.len().max(1) as i32;
            let avg_level = (humans
                .iter()
                .map(|t| self.look_level(t) as u32)
                .sum::<u32>()
                / humans.len().max(1) as u32) as u16;
            let mut slots: Vec<usize> = (0..n).collect();
            self.rng.shuffle(&mut slots);
            let mut seats: Vec<Option<GSeat>> = (0..n).map(|_| None).collect();
            let mut avoid = self.online_names();
            for (i, t) in humans.iter().enumerate() {
                let s = self.human_seat(t);
                avoid.insert(name_key(&s.info.name));
                seats[slots[i]] = Some(s);
            }
            let seats = seats
                .into_iter()
                .map(|s| match s {
                    Some(s) => s,
                    None => {
                        let level = bots::level_for(avg_trophies, &mut self.rng);
                        let info = bots::seat_info(&mut self.rng, &avoid, avg_trophies, avg_level);
                        avoid.insert(name_key(&info.name));
                        GSeat::bot(info, level)
                    }
                })
                .collect();
            let cfg = if kind == MatchKind::Trio { self.cfg.trio_cfg } else { self.cfg.duo_cfg };
            self.start_game(kind, cfg, seats, None);
        }
    }

    fn queue_of(&mut self, kind: MatchKind) -> &mut Vec<QueueEntry> {
        if kind == MatchKind::Trio { &mut self.trio_queue } else { &mut self.duo_queue }
    }

    // ───────────────────────── rooms ─────────────────────────

    fn new_room_code(&mut self) -> String {
        loop {
            let code = crate::state::secure_code(ROOM_CODE_LEN);
            if !self.rooms.contains_key(&code) {
                return code;
            }
        }
    }

    fn room_human_seat(&self, token: &str) -> RoomSeat {
        RoomSeat {
            info: self.human_info(token),
            token: Some(token.to_string()),
            level: ROOM_BOT_LEVEL,
            ready: false,
        }
    }

    fn room_bot_seat(&mut self, code: &str) -> Option<RoomSeat> {
        let room = self.rooms.get(code)?;
        let mut avoid: HashSet<String> = self.online_names();
        avoid.extend(room.seats.iter().flatten().map(|s| name_key(&s.info.name)));
        let humans: Vec<&String> = room.humans().map(|(_, t)| t).collect();
        let trophies =
            humans.iter().map(|t| self.trophies(t)).sum::<i32>() / humans.len().max(1) as i32;
        let level = room
            .seats
            .get(room.host)
            .and_then(|s| s.as_ref())
            .map(|s| s.info.look.level)
            .unwrap_or(1);
        let info = bots::seat_info(&mut self.rng, &avoid, trophies, level);
        Some(RoomSeat {
            info,
            token: None,
            level: ROOM_BOT_LEVEL,
            ready: true,
        })
    }

    fn room_info(&self, room: &Room, you: usize) -> RoomInfo {
        RoomInfo {
            code: room.code.clone(),
            cfg: room.cfg,
            seats: room
                .seats
                .iter()
                .map(|s| {
                    s.as_ref().map(|s| {
                        let mut info = s.info.clone();
                        info.connected = s.token.as_deref().is_none_or(|t| self.is_online(t));
                        info
                    })
                })
                .collect(),
            host: room.host,
            you,
        }
    }

    /// Sends the room to one member.
    pub fn room_send(&mut self, code: &str, token: &str) {
        let Some(room) = self.rooms.get(code) else {
            return;
        };
        let Some(seat) = room.seat_of(token) else {
            return;
        };
        let msg = ServerMsg::Room {
            room: self.room_info(room, seat),
        };
        self.send_to(token, &msg);
    }

    /// Sends the room to every human in it (`you` set per recipient).
    pub fn room_broadcast(&mut self, code: &str) {
        let Some(room) = self.rooms.get(code) else {
            return;
        };
        let msgs: Vec<(String, ServerMsg)> = room
            .humans()
            .map(|(i, t)| {
                (
                    t.clone(),
                    ServerMsg::Room {
                        room: self.room_info(room, i),
                    },
                )
            })
            .collect();
        for (t, m) in msgs {
            self.send_to(&t, &m);
        }
    }

    fn reset_votes(room: &mut Room) {
        for s in room.seats.iter_mut().flatten() {
            s.ready = s.token.is_none();
        }
    }

    pub fn room_create(&mut self, token: &str, cfg: MatchConfig) {
        if self.activity.contains_key(token) {
            return self.fail(token, ErrorCode::Busy);
        }
        // one target for every match: the server's (15 points)
        let cfg = MatchConfig { target: self.cfg.ranked_cfg.target, ..cfg.sanitized() };
        let code = self.new_room_code();
        let mut seats: Vec<Option<RoomSeat>> = (0..cfg.players).map(|_| None).collect();
        seats[0] = Some(self.room_human_seat(token));
        self.rooms.insert(
            code.clone(),
            Room {
                code: code.clone(),
                cfg,
                seats,
                host: 0,
                game: None,
            },
        );
        self.activity
            .insert(token.to_string(), Activity::Room(code.clone()));
        tracing::debug!(%code, "room created");
        self.room_broadcast(&code);
    }

    pub fn room_join(&mut self, token: &str, raw: &str) {
        // on the local network the one table there is needs no code
        let code = if self.cfg.lan && raw.trim().is_empty() {
            (self.rooms.len() == 1).then(|| self.rooms.keys().next().cloned()).flatten()
        } else {
            clean_room_code(raw)
        };
        match self.activity.get(token) {
            Some(Activity::Room(c)) if Some(c) == code.as_ref() => {
                let c = c.clone();
                return self.room_send(&c, token);
            }
            Some(_) => return self.fail(token, ErrorCode::Busy),
            None => {}
        }
        // wrong codes are limited per IP, so open rooms cannot be found by guessing
        let now = std::time::Instant::now();
        let ip = self.sessions.get(token).and_then(|cid| self.conns.get(cid)).map(|c| c.ip);
        if let Some(ip) = ip
            && crate::state::fails_in_hour(&self.room_fails, ip, now) >= crate::state::ROOM_FAILS_PER_HOUR
        {
            return self.fail(token, ErrorCode::RateLimited);
        }
        let Some(code) = code.filter(|c| self.rooms.contains_key(c)) else {
            if let Some(ip) = ip {
                crate::state::count_fail(&mut self.room_fails, ip, now);
            }
            return self.fail(token, ErrorCode::RoomNotFound);
        };
        let seat = self.room_human_seat(token);
        let Some(room) = self.rooms.get_mut(&code) else {
            return self.fail(token, ErrorCode::RoomNotFound);
        };
        if room.game.is_some() {
            return self.fail(token, ErrorCode::RoomPlaying);
        }
        // an empty seat, else a bot's seat
        let idx = room.seats.iter().position(|s| s.is_none()).or_else(|| {
            room.seats
                .iter()
                .position(|s| s.as_ref().is_some_and(|s| s.token.is_none()))
        });
        let Some(idx) = idx else {
            return self.fail(token, ErrorCode::RoomFull);
        };
        room.seats[idx] = Some(seat);
        Self::reset_votes(room);
        self.activity
            .insert(token.to_string(), Activity::Room(code.clone()));
        self.room_broadcast(&code);
    }

    /// The lobby of the room `token` is in, checking that it is the host.
    fn hosted_room(&mut self, token: &str) -> Option<String> {
        let code = match self.activity.get(token) {
            Some(Activity::Room(c)) => c.clone(),
            Some(Activity::Match(id)) if self.games.get(id).is_some_and(|g| g.room.is_some()) => {
                self.fail(token, ErrorCode::RoomPlaying);
                return None;
            }
            _ => {
                self.fail(token, ErrorCode::RoomNotFound);
                return None;
            }
        };
        let Some(room) = self.rooms.get(&code) else {
            self.activity.remove(token);
            self.fail(token, ErrorCode::RoomNotFound);
            return None;
        };
        if room.seat_of(token) != Some(room.host) {
            self.fail(token, ErrorCode::NotHost);
            return None;
        }
        if room.game.is_some() {
            self.fail(token, ErrorCode::RoomPlaying);
            return None;
        }
        Some(code)
    }

    pub fn room_add_bot(&mut self, token: &str) {
        let Some(code) = self.hosted_room(token) else {
            return;
        };
        let Some(idx) = self
            .rooms
            .get(&code)
            .and_then(|r| r.seats.iter().position(|s| s.is_none()))
        else {
            return self.fail(token, ErrorCode::RoomFull);
        };
        let Some(bot) = self.room_bot_seat(&code) else {
            return;
        };
        if let Some(room) = self.rooms.get_mut(&code) {
            room.seats[idx] = Some(bot);
        }
        self.room_broadcast(&code);
    }

    pub fn room_start(&mut self, token: &str) {
        let Some(code) = self.hosted_room(token) else {
            return;
        };
        self.room_start_match(&code);
    }

    /// Fills the empty seats with bots and starts the friendly match.
    fn room_start_match(&mut self, code: &str) {
        let Some(n) = self.rooms.get(code).map(|r| r.seats.len()) else {
            return;
        };
        for i in 0..n {
            if self.rooms.get(code).is_some_and(|r| r.seats[i].is_none())
                && let Some(bot) = self.room_bot_seat(code)
                && let Some(room) = self.rooms.get_mut(code)
            {
                room.seats[i] = Some(bot);
            }
        }
        let Some(room) = self.rooms.get(code) else {
            return;
        };
        let cfg = room.cfg;
        let seats: Option<Vec<GSeat>> = room
            .seats
            .iter()
            .map(|s| match s {
                Some(RoomSeat { token: Some(t), .. }) => Some(self.human_seat(t)),
                Some(RoomSeat { info, level, .. }) => Some(GSeat::bot(info.clone(), *level)),
                None => None,
            })
            .collect();
        let Some(seats) = seats else {
            tracing::error!(%code, "room has an empty seat after filling it with bots");
            return;
        };
        let id = self.start_game(MatchKind::Friendly, cfg, seats, Some(code.to_string()));
        if let Some(room) = self.rooms.get_mut(code) {
            room.game = Some(id);
            Self::reset_votes(room);
        }
    }

    /// `LeaveRoom`: leaves the lobby; during a friendly match it counts as a forfeit.
    pub fn room_leave_request(&mut self, token: &str) {
        match self.activity.get(token).cloned() {
            Some(Activity::Room(code)) => self.room_leave(token, &code, true),
            Some(Activity::Match(id)) if self.games.get(&id).is_some_and(|g| g.room.is_some()) => {
                self.game_forfeit(token)
            }
            Some(_) => self.fail(token, ErrorCode::Busy),
            None => self.send_to(token, &ServerMsg::RoomLeft),
        }
    }

    /// Removes a human from a room lobby (host passes to the next human; an empty room is deleted).
    pub fn room_leave(&mut self, token: &str, code: &str, notify: bool) {
        if self.activity.get(token) == Some(&Activity::Room(code.to_string())) {
            self.activity.remove(token);
        }
        if notify {
            self.send_to(token, &ServerMsg::RoomLeft);
        }
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        if let Some(i) = room.seat_of(token) {
            room.seats[i] = None;
        }
        Self::reset_votes(room);
        if !room.fix_host() {
            tracing::debug!(%code, "room closed");
            self.rooms.remove(code);
            return;
        }
        self.room_broadcast(code);
    }

    /// Rematch vote in a room lobby: when every human is ready the match starts.
    pub fn room_ready(&mut self, token: &str, code: &str) {
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        if room.game.is_some() {
            return;
        }
        if let Some(i) = room.seat_of(token)
            && let Some(s) = room.seats[i].as_mut()
        {
            s.ready = true;
        }
        if room.seats.iter().flatten().all(|s| s.ready) {
            self.room_start_match(code);
        }
    }

    /// A member changed their profile while in the lobby.
    pub fn room_refresh_human(&mut self, code: &str, token: &str) {
        let info = self.human_info(token);
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        if room.game.is_some() {
            return;
        }
        if let Some(i) = room.seat_of(token)
            && let Some(s) = room.seats[i].as_mut()
        {
            s.info = info;
        }
        self.room_broadcast(code);
    }

    /// A friendly match ended (or was abandoned): back to the lobby with the same seats.
    /// Bots stay; humans who left or are disconnected are removed.
    pub fn room_after_game(&mut self, code: &str, game_id: u64, still_seated: &HashSet<String>) {
        let Some(room) = self.rooms.get(code) else {
            return;
        };
        let humans: Vec<(usize, String)> = room.humans().map(|(i, t)| (i, t.clone())).collect();
        let mut kept: Vec<(usize, SeatInfo)> = Vec::new();
        let mut gone: Vec<usize> = Vec::new();
        for (i, t) in humans {
            if still_seated.contains(&t) && self.is_online(&t) {
                self.activity
                    .insert(t.clone(), Activity::Room(code.to_string()));
                kept.push((i, self.human_info(&t)));
            } else {
                if self.activity.get(&t) == Some(&Activity::Match(game_id)) {
                    self.activity.remove(&t);
                }
                gone.push(i);
            }
        }
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        room.game = None;
        for i in gone {
            room.seats[i] = None;
        }
        for (i, info) in kept {
            if let Some(s) = room.seats[i].as_mut() {
                s.info = info;
            }
        }
        Self::reset_votes(room);
        if !room.fix_host() {
            tracing::debug!(%code, "room closed");
            self.rooms.remove(code);
            return;
        }
        self.room_broadcast(code);
    }
}
