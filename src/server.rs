//! Servidor online: contas (por token), salão com chat, mesas com relógio de
//! jogada, reações, ranking Elo (mundial / por país / entre países), caixa de
//! entrada e mural. TCP com mensagens JSON (uma por linha).
//!
//! Pode rodar sozinho (`escova15-server`) ou dentro do jogo ("Hospedar servidor").

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ai::Level;
use crate::card::{Card, Rng};
use crate::engine::{Event, Match, MatchConfig, Phase};
use crate::protocol::*;
use crate::rules::team_of;

const BOT_NAMES: [&str; 16] = [
    "Beto", "Lia", "Rui", "Téo", "Nina", "Caio", "Duda", "Gael", "Iris", "Juca", "Lola", "Malu", "Otto", "Pipo", "Rosa", "Zeca",
];
const MAX_LOBBY_CHAT: usize = 60;
const MAX_WALL: usize = 50;
const MAX_INBOX: usize = 100;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Account {
    token: String,
    profile: PublicProfile,
    inbox: Vec<Mail>,
    wall: Vec<WallPost>,
}

#[derive(Default, Serialize, Deserialize)]
struct Store {
    accounts: HashMap<String, Account>,
    next_mail: u64,
}

struct Client {
    tx: Sender<String>,
    token: Option<String>,
    table: Option<u64>,
    last_chat: Instant,
}

#[derive(Clone)]
enum SeatKind {
    Human { cid: u64, token: String },
    Bot { level: Level },
    /// Jogador saiu no meio: um bot assume o lugar.
    Left { token: String, level: Level },
}

#[derive(Clone)]
struct Seat {
    kind: SeatKind,
    info: SeatInfo,
    ready: bool,
}

struct Table {
    id: u64,
    cfg: MatchConfig,
    seats: Vec<Option<Seat>>,
    m: Option<Match>,
    rng: Rng,
    deadline: Option<Instant>,
    bot_at: Option<Instant>,
    next_round_at: Option<Instant>,
    close_at: Option<Instant>,
    created: Instant,
    quick: bool,
    rated_done: bool,
}

struct State {
    store: Store,
    clients: HashMap<u64, Client>,
    tables: HashMap<u64, Table>,
    chat: VecDeque<ChatMsg>,
    next_table: u64,
    dirty: bool,
    lobby_dirty: bool,
    data_path: PathBuf,
    rng: Rng,
}

static NEXT_CID: AtomicU64 = AtomicU64::new(1);

fn send(st: &State, cid: u64, m: &ServerMsg) {
    if let Some(c) = st.clients.get(&cid) {
        let _ = c.tx.send(encode(m));
    }
}

impl State {
    fn profile_mut(&mut self, token: &str) -> Option<&mut PublicProfile> {
        self.store.accounts.get_mut(token).map(|a| &mut a.profile)
    }

    fn token_by_name(&self, name: &str) -> Option<String> {
        let n = name.to_lowercase();
        self.store.accounts.values().find(|a| a.profile.name.to_lowercase() == n).map(|a| a.token.clone())
    }

    fn cid_of_token(&self, token: &str) -> Option<u64> {
        self.clients.iter().find(|(_, c)| c.token.as_deref() == Some(token)).map(|(id, _)| *id)
    }

    fn add_mail(&mut self, token: &str, from: &str, text: String, kind: MailKind) {
        self.store.next_mail += 1;
        let mail = Mail { id: self.store.next_mail, from: from.to_string(), text, time: now_secs(), kind };
        if let Some(acc) = self.store.accounts.get_mut(token) {
            acc.inbox.insert(0, mail.clone());
            acc.inbox.truncate(MAX_INBOX);
        }
        if let Some(cid) = self.cid_of_token(token) {
            send(self, cid, &ServerMsg::NewMail { mail });
        }
        self.dirty = true;
    }

    fn lobby_msg(&self) -> ServerMsg {
        let mut players: Vec<LobbyPlayer> = self
            .clients
            .values()
            .filter_map(|c| {
                let t = c.token.as_ref()?;
                let p = &self.store.accounts.get(t)?.profile;
                Some(LobbyPlayer { name: p.name.clone(), country: p.country.clone(), cos: p.cos.clone(), rating: p.rating, table: c.table })
            })
            .collect();
        players.sort_by(|a, b| b.rating.cmp(&a.rating));
        let mut tables: Vec<TableInfo> = self
            .tables
            .values()
            .map(|t| TableInfo {
                id: t.id,
                cfg: t.cfg,
                seats: t.seats.iter().map(|s| s.as_ref().map(|s| s.info.name.clone())).collect(),
                playing: t.m.is_some(),
            })
            .collect();
        tables.sort_by_key(|t| t.id);
        ServerMsg::Lobby { players, tables }
    }

    fn broadcast_lobby(&mut self) {
        let m = encode(&self.lobby_msg());
        for c in self.clients.values() {
            if c.token.is_some() {
                let _ = c.tx.send(m.clone());
            }
        }
        self.lobby_dirty = false;
    }

    fn seat_infos(t: &Table) -> Vec<Option<SeatInfo>> {
        t.seats.iter().map(|s| s.as_ref().map(|s| s.info.clone())).collect()
    }

    fn table_send_all(&self, t: &Table, m: &ServerMsg) {
        let line = encode(m);
        for s in t.seats.iter().flatten() {
            if let SeatKind::Human { cid, .. } = s.kind {
                if let Some(c) = self.clients.get(&cid) {
                    let _ = c.tx.send(line.clone());
                }
            }
        }
    }

    fn table_events(&self, t: &Table, evs: &[Event]) {
        for (seat, s) in t.seats.iter().enumerate() {
            if let Some(Seat { kind: SeatKind::Human { cid, .. }, .. }) = s {
                for e in evs {
                    send(self, *cid, &ServerMsg::Game { ev: e.for_viewer(Some(seat)) });
                }
            }
        }
    }

    fn new_bot_seat(&mut self, used: &[String]) -> Seat {
        let mut name;
        loop {
            name = BOT_NAMES[self.rng.below(BOT_NAMES.len())].to_string();
            if !used.contains(&name) {
                break;
            }
        }
        let level = [Level::Medio, Level::Dificil, Level::Mestre][self.rng.below(3)];
        let rating = match level {
            Level::Medio => 950,
            Level::Dificil => 1100,
            _ => 1250,
        } + self.rng.below(80) as i32;
        let cos = Cosmetics { avatar: self.rng.below(36) as u32, name_color: 0, level: 5 + self.rng.below(30) as u32, felt: 0, frame: 0 };
        Seat {
            kind: SeatKind::Bot { level },
            info: SeatInfo { name, country: "BR".into(), cos, rating, bot: true, connected: true },
            ready: true,
        }
    }
}

// ───────────────────────── mesas ─────────────────────────

fn start_match(st: &mut State, tid: u64) {
    let Some(mut t) = st.tables.remove(&tid) else { return };
    let dealer = t.rng.below(t.cfg.players);
    let mut m = Match::new(t.cfg, dealer);
    let evs = m.start_round(&mut t.rng);
    t.m = Some(m);
    t.rated_done = false;
    t.close_at = None;
    for s in t.seats.iter_mut().flatten() {
        s.ready = false;
    }
    st.table_send_all(&t, &ServerMsg::TableSeats { seats: State::seat_infos(&t) });
    st.table_events(&t, &evs);
    let g = anim_ms(&evs, t.cfg.players);
    schedule_turn_grace(st, &mut t, g);
    st.tables.insert(tid, t);
    st.lobby_dirty = true;
}

/// Tempo aproximado (ms) que o cliente leva para animar estes eventos.
fn anim_ms(evs: &[Event], players: usize) -> u64 {
    let mut ms = 600u64;
    for e in evs {
        ms += match e {
            Event::RoundStart { .. } => 900,
            Event::Deal { hands, table, .. } => {
                let n: usize = hands.iter().map(|h| h.len()).sum::<usize>() + table.len();
                let step = if n > 12 + players { 50 } else { 90 };
                n as u64 * step + 500
            }
            Event::InitialEscova { .. } => 2000,
            Event::Play { taken, escova, .. } => if *escova { 2400 } else if taken.is_empty() { 600 } else { 1700 },
            Event::Leftovers { .. } => 1200,
            _ => 0,
        };
    }
    ms
}

fn schedule_turn(st: &State, t: &mut Table) {
    schedule_turn_grace(st, t, 1400);
}

/// Agenda a próxima ação com uma margem (ms) para as animações do cliente.
fn schedule_turn_grace(st: &State, t: &mut Table, grace_ms: u64) {
    let Some(m) = &t.m else { return };
    t.deadline = None;
    t.bot_at = None;
    t.next_round_at = None;
    match m.phase {
        Phase::Playing => {
            let p = m.turn;
            let human = matches!(t.seats[p].as_ref().map(|s| &s.kind), Some(SeatKind::Human { .. }));
            // margem para as animações do cliente
            let grace = Duration::from_millis(grace_ms);
            if human {
                t.deadline = Some(Instant::now() + Duration::from_secs(TURN_SECONDS) + grace);
                st.table_send_all(t, &ServerMsg::Clock { player: p, ms: TURN_SECONDS * 1000 });
            } else {
                t.bot_at = Some(Instant::now() + Duration::from_millis(900) + grace);
            }
        }
        Phase::RoundOver => {
            t.next_round_at = Some(Instant::now() + Duration::from_secs(12));
        }
        Phase::GameOver => {
            t.close_at = Some(Instant::now() + Duration::from_secs(120));
        }
        Phase::WaitingStart => {}
    }
}

fn apply_play(st: &mut State, t: &mut Table, player: usize, card: Card, take: &[Card], auto: bool) -> bool {
    let Some(m) = t.m.as_mut() else { return false };
    match m.play(player, card, take, auto) {
        Ok(evs) => {
            st.table_events(t, &evs);
            if evs.iter().any(|e| matches!(e, Event::GameEnd { .. })) {
                finish_rated(st, t);
            }
            schedule_turn_grace(st, t, anim_ms(&evs, t.cfg.players));
            true
        }
        Err(_) => false,
    }
}

fn elo(r: f64, opp: f64, score: f64) -> f64 {
    let exp = 1.0 / (1.0 + 10f64.powf((opp - r) / 400.0));
    32.0 * (score - exp)
}

fn finish_rated(st: &mut State, t: &mut Table) {
    if t.rated_done {
        return;
    }
    t.rated_done = true;
    let Some(m) = &t.m else { return };
    let winner = if m.scores[0] > m.scores[1] { 0 } else { 1 };
    let ratings: Vec<f64> = t.seats.iter().map(|s| s.as_ref().map(|s| s.info.rating as f64).unwrap_or(1000.0)).collect();
    let team_avg = |team: usize| {
        let v: Vec<f64> = ratings.iter().enumerate().filter(|(i, _)| team_of(*i) == team).map(|(_, r)| *r).collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let avg = [team_avg(0), team_avg(1)];
    let stats = m.stats.clone();
    for (seat, s) in t.seats.iter_mut().enumerate() {
        let Some(s) = s else { continue };
        let token = match &s.kind {
            SeatKind::Human { token, .. } | SeatKind::Left { token, .. } => token.clone(),
            SeatKind::Bot { .. } => continue,
        };
        let team = team_of(seat);
        let won = team == winner && !matches!(s.kind, SeatKind::Left { .. });
        let delta = elo(ratings[seat], avg[1 - team], if won { 1.0 } else { 0.0 }).round() as i32;
        let delta = if matches!(s.kind, SeatKind::Left { .. }) { delta.min(-10) } else { delta };
        if let Some(p) = st.profile_mut(&token) {
            p.rating = (p.rating + delta).max(0);
            p.games += 1;
            p.escovas += stats[seat].escovas;
            if won {
                p.wins += 1;
                p.streak += 1;
                p.best_streak = p.best_streak.max(p.streak);
            } else {
                p.streak = 0;
            }
            s.info.rating = p.rating;
            let rating = p.rating;
            let me = p.clone();
            if let SeatKind::Human { cid, .. } = s.kind {
                send(st, cid, &ServerMsg::Rating { delta, rating });
                send(st, cid, &ServerMsg::Me { me });
            }
        }
    }
    st.dirty = true;
}

fn leave_table(st: &mut State, cid: u64, notify: bool) {
    let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
    if let Some(c) = st.clients.get_mut(&cid) {
        c.table = None;
    }
    if notify {
        send(st, cid, &ServerMsg::TableLeft);
    }
    let Some(mut t) = st.tables.remove(&tid) else { return };
    let playing = t.m.as_ref().map(|m| m.phase != Phase::GameOver).unwrap_or(false);
    for s in t.seats.iter_mut() {
        if let Some(seat) = s {
            if let SeatKind::Human { cid: c2, token } = &seat.kind {
                if *c2 == cid {
                    if playing {
                        // um bot assume para a partida continuar; quem saiu perde
                        let token = token.clone();
                        seat.kind = SeatKind::Left { token, level: Level::Dificil };
                        seat.info.connected = false;
                        seat.info.bot = true;
                    } else {
                        *s = None;
                    }
                }
            }
        }
    }
    let humans = t.seats.iter().flatten().filter(|s| matches!(s.kind, SeatKind::Human { .. })).count();
    if humans == 0 {
        if playing {
            finish_rated(st, &mut t);
        }
        st.lobby_dirty = true;
        return; // mesa fecha
    }
    st.table_send_all(&t, &ServerMsg::TableSeats { seats: State::seat_infos(&t) });
    if playing {
        schedule_turn(st, &mut t);
    }
    st.tables.insert(tid, t);
    st.lobby_dirty = true;
}

fn join_table(st: &mut State, cid: u64, tid: u64) -> Result<(), &'static str> {
    let token = st.clients.get(&cid).and_then(|c| c.token.clone()).ok_or("not_logged")?;
    if st.clients.get(&cid).and_then(|c| c.table).is_some() {
        leave_table(st, cid, false);
    }
    let p = st.store.accounts.get(&token).map(|a| a.profile.clone()).ok_or("not_logged")?;
    let mut t = st.tables.remove(&tid).ok_or("no_table")?;
    if t.m.is_some() {
        st.tables.insert(tid, t);
        return Err("table_playing");
    }
    let Some(seat) = t.seats.iter().position(|s| s.is_none()) else {
        st.tables.insert(tid, t);
        return Err("table_full");
    };
    t.seats[seat] = Some(Seat {
        kind: SeatKind::Human { cid, token },
        info: SeatInfo { name: p.name, country: p.country, cos: p.cos, rating: p.rating, bot: false, connected: true },
        ready: false,
    });
    if let Some(c) = st.clients.get_mut(&cid) {
        c.table = Some(tid);
    }
    send(st, cid, &ServerMsg::TableJoined { id: tid, seat, cfg: t.cfg, seats: State::seat_infos(&t) });
    st.table_send_all(&t, &ServerMsg::TableSeats { seats: State::seat_infos(&t) });
    let full = t.seats.iter().all(|s| s.is_some());
    st.tables.insert(tid, t);
    st.lobby_dirty = true;
    if full {
        start_match(st, tid);
    }
    Ok(())
}

fn create_table(st: &mut State, cfg: MatchConfig, bots: bool, quick: bool) -> u64 {
    st.next_table += 1;
    let id = st.next_table;
    let cfg = cfg.sanitized();
    let seed = st.rng.next_u64();
    let mut t = Table {
        id,
        cfg,
        seats: vec![None; cfg.players],
        m: None,
        rng: Rng::new(seed),
        deadline: None,
        bot_at: None,
        next_round_at: None,
        close_at: None,
        created: Instant::now(),
        quick,
        rated_done: false,
    };
    if bots {
        for i in 1..cfg.players {
            let used: Vec<String> = t.seats.iter().flatten().map(|s| s.info.name.clone()).collect();
            t.seats[i] = Some(st.new_bot_seat(&used));
        }
    }
    st.tables.insert(id, t);
    st.lobby_dirty = true;
    id
}

fn tick(st: &mut State) {
    let now = Instant::now();
    let ids: Vec<u64> = st.tables.keys().copied().collect();
    for tid in ids {
        let Some(mut t) = st.tables.remove(&tid) else { continue };
        let mut keep = true;
        // partida rápida: sem adversário humano em 25 s → completa com bots
        if t.m.is_none() && t.quick && now.duration_since(t.created) > Duration::from_secs(25) {
            let used: Vec<String> = t.seats.iter().flatten().map(|s| s.info.name.clone()).collect();
            for i in 0..t.seats.len() {
                if t.seats[i].is_none() {
                    t.seats[i] = Some(st.new_bot_seat(&used));
                }
            }
            st.tables.insert(tid, t);
            start_match(st, tid);
            continue;
        }
        if let Some(m) = t.m.clone() {
            if m.phase == Phase::Playing {
                let p = m.turn;
                let auto_level = match t.seats[p].as_ref().map(|s| &s.kind) {
                    Some(SeatKind::Bot { level }) | Some(SeatKind::Left { level, .. }) => Some(*level),
                    _ => None,
                };
                if let (Some(level), Some(at)) = (auto_level, t.bot_at) {
                    if now >= at {
                        let (c, take) = m.ai_move(level, &mut t.rng);
                        apply_play(st, &mut t, p, c, &take, false);
                    }
                } else if auto_level.is_none() {
                    if let Some(dl) = t.deadline {
                        if now >= dl {
                            let (c, take) = m.timeout_move(&mut t.rng);
                            apply_play(st, &mut t, p, c, &take, true);
                        }
                    }
                }
            } else if m.phase == Phase::RoundOver {
                let all_ready = t.seats.iter().flatten().all(|s| s.ready || !matches!(s.kind, SeatKind::Human { .. }));
                if all_ready || t.next_round_at.map(|x| now >= x).unwrap_or(false) {
                    if let Some(mm) = t.m.as_mut() {
                        let evs = mm.start_round(&mut t.rng);
                        for s in t.seats.iter_mut().flatten() {
                            s.ready = false;
                        }
                        st.table_events(&t, &evs);
                        let g = anim_ms(&evs, t.cfg.players);
                        schedule_turn_grace(st, &mut t, g);
                    }
                }
            } else if m.phase == Phase::GameOver {
                let humans: Vec<&Seat> = t.seats.iter().flatten().filter(|s| matches!(s.kind, SeatKind::Human { .. })).collect();
                let all_ready = !humans.is_empty() && humans.iter().all(|s| s.ready);
                if all_ready {
                    // revanche: tira quem saiu, mantém bots
                    for s in t.seats.iter_mut() {
                        if matches!(s.as_ref().map(|x| &x.kind), Some(SeatKind::Left { .. })) {
                            *s = None;
                        }
                    }
                    t.m = None;
                    if t.seats.iter().all(|s| s.is_some()) {
                        st.tables.insert(tid, t);
                        start_match(st, tid);
                        continue;
                    }
                    st.table_send_all(&t, &ServerMsg::TableSeats { seats: State::seat_infos(&t) });
                    st.lobby_dirty = true;
                } else if t.close_at.map(|x| now >= x).unwrap_or(false) {
                    for s in t.seats.iter().flatten() {
                        if let SeatKind::Human { cid, .. } = s.kind {
                            if let Some(c) = st.clients.get_mut(&cid) {
                                c.table = None;
                            }
                            send(st, cid, &ServerMsg::TableLeft);
                        }
                    }
                    keep = false;
                    st.lobby_dirty = true;
                }
            }
        } else {
            let humans = t.seats.iter().flatten().filter(|s| matches!(s.kind, SeatKind::Human { .. })).count();
            if humans == 0 && now.duration_since(t.created) > Duration::from_secs(5) {
                keep = false;
                st.lobby_dirty = true;
            }
        }
        if keep {
            st.tables.insert(tid, t);
        }
    }
    if st.lobby_dirty {
        st.broadcast_lobby();
    }
}

// ───────────────────────── mensagens ─────────────────────────

fn handle(st: &mut State, cid: u64, msg: ClientMsg) {
    let token = st.clients.get(&cid).and_then(|c| c.token.clone());
    let err = |st: &State, code: &str| send(st, cid, &ServerMsg::Error { code: code.into() });
    match msg {
        ClientMsg::Hello { version, token: tk, name, country, cos } => {
            if version != PROTOCOL_VERSION {
                return err(st, "version");
            }
            let name = clean_text(&name, 16);
            let name = if name.is_empty() { "Jogador".to_string() } else { name };
            let country = clean_text(&country, 2).to_uppercase();
            let token = match tk.filter(|t| st.store.accounts.contains_key(t)) {
                Some(t) => t,
                None => {
                    let t = format!("{:016x}{:016x}", st.rng.next_u64(), st.rng.next_u64());
                    // nome único
                    let mut final_name = name.clone();
                    let mut k = 2;
                    while st.token_by_name(&final_name).is_some() {
                        final_name = format!("{}{}", name, k);
                        k += 1;
                    }
                    let profile = PublicProfile { name: final_name, rating: 1000, since: now_secs(), ..Default::default() };
                    st.store.accounts.insert(t.clone(), Account { token: t.clone(), profile, inbox: vec![], wall: vec![] });
                    st.add_mail(&t, "Escova 15", "welcome".into(), MailKind::Reward(500));
                    t
                }
            };
            // um login por conta: derruba sessão antiga
            if let Some(old) = st.cid_of_token(&token) {
                if old != cid {
                    leave_table(st, old, true);
                    if let Some(c) = st.clients.get_mut(&old) {
                        c.token = None;
                    }
                    send(st, old, &ServerMsg::Error { code: "replaced".into() });
                }
            }
            if let Some(acc) = st.store.accounts.get_mut(&token) {
                if !country.is_empty() {
                    acc.profile.country = country;
                }
                acc.profile.cos = cos;
            }
            if let Some(c) = st.clients.get_mut(&cid) {
                c.token = Some(token.clone());
            }
            let acc = st.store.accounts.get(&token).cloned().unwrap();
            let chat: Vec<ChatMsg> = st.chat.iter().cloned().collect();
            send(st, cid, &ServerMsg::Welcome { token, me: acc.profile, inbox: acc.inbox, chat });
            st.dirty = true;
            st.broadcast_lobby();
        }
        _ if token.is_none() => err(st, "not_logged"),
        ClientMsg::UpdateProfile { country, cos } => {
            let token = token.unwrap();
            if let Some(p) = st.profile_mut(&token) {
                let c = clean_text(&country, 2).to_uppercase();
                if !c.is_empty() {
                    p.country = c;
                }
                p.cos = cos;
                let me = p.clone();
                send(st, cid, &ServerMsg::Me { me });
            }
            st.dirty = true;
            st.lobby_dirty = true;
        }
        ClientMsg::LobbyChat { text } => {
            let text = clean_text(&text, MAX_CHAT);
            let ok = st.clients.get(&cid).map(|c| c.last_chat.elapsed() > Duration::from_millis(700)).unwrap_or(false);
            if text.is_empty() || !ok {
                return;
            }
            if let Some(c) = st.clients.get_mut(&cid) {
                c.last_chat = Instant::now();
            }
            let p = st.store.accounts[&token.unwrap()].profile.clone();
            let msg = ChatMsg { name: p.name, cos: p.cos, country: p.country, text, time: now_secs() };
            st.chat.push_back(msg.clone());
            while st.chat.len() > MAX_LOBBY_CHAT {
                st.chat.pop_front();
            }
            let line = encode(&ServerMsg::LobbyChat { msg });
            for c in st.clients.values() {
                if c.token.is_some() {
                    let _ = c.tx.send(line.clone());
                }
            }
        }
        ClientMsg::CreateTable { cfg, bots } => {
            let id = create_table(st, cfg, bots, false);
            if let Err(e) = join_table(st, cid, id) {
                err(st, e);
            }
        }
        ClientMsg::JoinTable { id } => {
            if let Err(e) = join_table(st, cid, id) {
                err(st, e);
            }
        }
        ClientMsg::QuickMatch { players } => {
            let players = if players == 4 { 4 } else { 2 };
            let found = st
                .tables
                .values()
                .filter(|t| t.quick && t.m.is_none() && t.cfg.players == players && t.seats.iter().any(|s| s.is_none()))
                .map(|t| t.id)
                .min();
            let id = match found {
                Some(id) => id,
                None => create_table(st, MatchConfig { players, target: 21, setes: true, hand_size: 3 }, false, true),
            };
            if let Err(e) = join_table(st, cid, id) {
                err(st, e);
            }
        }
        ClientMsg::AddBot => {
            let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
            let Some(mut t) = st.tables.remove(&tid) else { return };
            if t.m.is_none() {
                if let Some(i) = t.seats.iter().position(|s| s.is_none()) {
                    let used: Vec<String> = t.seats.iter().flatten().map(|s| s.info.name.clone()).collect();
                    t.seats[i] = Some(st.new_bot_seat(&used));
                }
            }
            let full = t.m.is_none() && t.seats.iter().all(|s| s.is_some());
            st.table_send_all(&t, &ServerMsg::TableSeats { seats: State::seat_infos(&t) });
            st.tables.insert(tid, t);
            st.lobby_dirty = true;
            if full {
                start_match(st, tid);
            }
        }
        ClientMsg::LeaveTable => leave_table(st, cid, true),
        ClientMsg::Play { card, take } => {
            let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
            let Some(mut t) = st.tables.remove(&tid) else { return };
            let seat = t.seats.iter().position(|s| matches!(s.as_ref().map(|x| &x.kind), Some(SeatKind::Human { cid: c, .. }) if *c == cid));
            let ok = match seat {
                Some(seat) => apply_play(st, &mut t, seat, card, &take, false),
                None => false,
            };
            st.tables.insert(tid, t);
            if !ok {
                err(st, "bad_move");
            }
        }
        ClientMsg::TableChat { text } => {
            let text = clean_text(&text, MAX_CHAT);
            let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
            if text.is_empty() {
                return;
            }
            if let Some(t) = st.tables.get(&tid) {
                if let Some(seat) = t.seats.iter().position(|s| matches!(s.as_ref().map(|x| &x.kind), Some(SeatKind::Human { cid: c, .. }) if *c == cid)) {
                    let name = t.seats[seat].as_ref().unwrap().info.name.clone();
                    st.table_send_all(t, &ServerMsg::TableChat { seat, name, text });
                }
            }
        }
        ClientMsg::Reaction { id } => {
            let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
            if let Some(t) = st.tables.get(&tid) {
                if let Some(seat) = t.seats.iter().position(|s| matches!(s.as_ref().map(|x| &x.kind), Some(SeatKind::Human { cid: c, .. }) if *c == cid)) {
                    st.table_send_all(t, &ServerMsg::Reaction { seat, id: id.min(999) });
                }
            }
        }
        ClientMsg::Ready => {
            let Some(tid) = st.clients.get(&cid).and_then(|c| c.table) else { return };
            if let Some(t) = st.tables.get_mut(&tid) {
                for s in t.seats.iter_mut().flatten() {
                    if matches!(s.kind, SeatKind::Human { cid: c, .. } if c == cid) {
                        s.ready = true;
                    }
                }
            }
        }
        ClientMsg::Ranking { scope } => {
            let mut all: Vec<&Account> = st.store.accounts.values().filter(|a| a.profile.games > 0 || a.profile.rating != 1000).collect();
            all.sort_by(|a, b| b.profile.rating.cmp(&a.profile.rating).then(b.profile.wins.cmp(&a.profile.wins)));
            let row = |i: usize, a: &Account| RankRow {
                pos: i as u32 + 1,
                name: a.profile.name.clone(),
                country: a.profile.country.clone(),
                cos: a.profile.cos.clone(),
                rating: a.profile.rating,
                wins: a.profile.wins,
                games: a.profile.games,
            };
            let my = token.clone().unwrap();
            let (rows, me, countries) = match &scope {
                RankScope::World | RankScope::Country(_) => {
                    let filtered: Vec<&Account> = match &scope {
                        RankScope::Country(c) => all.into_iter().filter(|a| &a.profile.country == c).collect(),
                        _ => all,
                    };
                    let me = filtered.iter().position(|a| a.token == my).map(|i| row(i, filtered[i]));
                    (filtered.iter().take(100).enumerate().map(|(i, a)| row(i, a)).collect(), me, vec![])
                }
                RankScope::Countries => {
                    let mut by: HashMap<String, Vec<&Account>> = HashMap::new();
                    for a in &all {
                        if !a.profile.country.is_empty() {
                            by.entry(a.profile.country.clone()).or_default().push(a);
                        }
                    }
                    let mut cs: Vec<CountryRow> = by
                        .into_iter()
                        .map(|(c, v)| {
                            let top: Vec<i32> = v.iter().take(10).map(|a| a.profile.rating).collect();
                            CountryRow {
                                pos: 0,
                                country: c,
                                players: v.len() as u32,
                                rating: top.iter().sum::<i32>() / top.len().max(1) as i32,
                                wins: v.iter().map(|a| a.profile.wins).sum(),
                            }
                        })
                        .collect();
                    cs.sort_by(|a, b| b.rating.cmp(&a.rating));
                    for (i, c) in cs.iter_mut().enumerate() {
                        c.pos = i as u32 + 1;
                    }
                    (vec![], None, cs)
                }
            };
            send(st, cid, &ServerMsg::Ranking { scope, rows, countries, me });
        }
        ClientMsg::GetProfile { name } => match st.token_by_name(&name) {
            Some(t) => {
                let a = &st.store.accounts[&t];
                send(st, cid, &ServerMsg::Profile { profile: a.profile.clone(), wall: a.wall.clone() });
            }
            None => err(st, "no_player"),
        },
        ClientMsg::PostWall { to, text } => {
            let text = clean_text(&text, MAX_CHAT);
            let Some(t) = st.token_by_name(&to) else { return err(st, "no_player") };
            if text.is_empty() {
                return;
            }
            let me = st.store.accounts[&token.unwrap()].profile.clone();
            let post = WallPost { from: me.name.clone(), cos: me.cos, text, time: now_secs() };
            if let Some(a) = st.store.accounts.get_mut(&t) {
                a.wall.insert(0, post);
                a.wall.truncate(MAX_WALL);
            }
            st.add_mail(&t, &me.name, "wall".into(), MailKind::System);
            let a = &st.store.accounts[&t];
            send(st, cid, &ServerMsg::Profile { profile: a.profile.clone(), wall: a.wall.clone() });
            st.dirty = true;
        }
        ClientMsg::SendMail { to, text } => {
            let text = clean_text(&text, MAX_CHAT * 2);
            let Some(t) = st.token_by_name(&to) else { return err(st, "no_player") };
            if text.is_empty() {
                return;
            }
            let from = st.store.accounts[&token.unwrap()].profile.name.clone();
            st.add_mail(&t, &from, text, MailKind::Player);
        }
        ClientMsg::DeleteMail { id } => {
            if let Some(a) = st.store.accounts.get_mut(&token.unwrap()) {
                a.inbox.retain(|m| m.id != id);
            }
            st.dirty = true;
        }
        ClientMsg::Ping => send(st, cid, &ServerMsg::Pong),
    }
}

fn save(st: &mut State) {
    if !st.dirty {
        return;
    }
    if let Ok(json) = serde_json::to_string(&st.store) {
        let tmp = st.data_path.with_extension("tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &st.data_path);
        }
    }
    st.dirty = false;
}

fn client_loop(state: Arc<Mutex<State>>, stream: TcpStream) {
    let cid = NEXT_CID.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = channel::<String>();
    let mut wstream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let _ = stream.set_nodelay(true);
    thread::spawn(move || {
        for line in rx {
            if wstream.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
        let _ = wstream.shutdown(std::net::Shutdown::Both);
    });
    {
        let mut st = state.lock().unwrap();
        st.clients.insert(cid, Client { tx, token: None, table: None, last_chat: Instant::now() - Duration::from_secs(5) });
    }
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(n) if n > 64 * 1024 => break,
            Ok(_) => {}
        }
        if let Ok(msg) = serde_json::from_str::<ClientMsg>(line.trim()) {
            let mut st = state.lock().unwrap();
            handle(&mut st, cid, msg);
        }
    }
    let mut st = state.lock().unwrap();
    leave_table(&mut st, cid, false);
    st.clients.remove(&cid);
    st.lobby_dirty = true;
}

/// Inicia o servidor em segundo plano. Retorna o endereço em que escuta.
pub fn spawn(addr: &str, data_path: PathBuf) -> std::io::Result<std::net::SocketAddr> {
    let listener = TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let store: Store = std::fs::read_to_string(&data_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let state = Arc::new(Mutex::new(State {
        store,
        clients: HashMap::new(),
        tables: HashMap::new(),
        chat: VecDeque::new(),
        next_table: 0,
        dirty: false,
        lobby_dirty: false,
        data_path,
        rng: Rng::from_time(),
    }));
    let st2 = state.clone();
    thread::spawn(move || {
        let mut last_save = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(100));
            let mut st = st2.lock().unwrap();
            tick(&mut st);
            if last_save.elapsed() > Duration::from_secs(10) {
                save(&mut st);
                last_save = Instant::now();
            }
        }
    });
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let st = state.clone();
            thread::spawn(move || client_loop(st, stream));
        }
    });
    Ok(local)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::mpsc;

    /// Cliente de teste: joga sozinho o próprio lugar (captura quando dá,
    /// senão baixa a primeira carta) até a partida terminar.
    fn bot(addr: std::net::SocketAddr, name: &str, create: bool, tid_tx: mpsc::Sender<u64>, tid_rx: Option<mpsc::Receiver<u64>>) -> thread::JoinHandle<[u32; 2]> {
        let name = name.to_string();
        thread::spawn(move || {
            let mut w = TcpStream::connect(addr).unwrap();
            w.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
            let mut r = BufReader::new(w.try_clone().unwrap());
            let mut send = |m: &ClientMsg| w.write_all(encode(m).as_bytes()).unwrap();
            send(&ClientMsg::Hello { version: PROTOCOL_VERSION, token: None, name, country: "BR".into(), cos: Cosmetics::default() });
            if create {
                send(&ClientMsg::CreateTable { cfg: MatchConfig { players: 2, target: 5, setes: true, hand_size: 3 }, bots: false });
            } else {
                let id = tid_rx.unwrap().recv().unwrap();
                send(&ClientMsg::JoinTable { id });
            }
            let (mut seat, mut hand, mut table): (usize, Vec<Card>, Vec<Card>) = (0, vec![], vec![]);
            loop {
                let mut l = String::new();
                // sem jogada pendente por mais de 15 s = o servidor travou a vez
                r.read_line(&mut l).expect("servidor demorou demais");
                let Ok(msg) = serde_json::from_str::<ServerMsg>(l.trim()) else { continue };
                match msg {
                    ServerMsg::TableJoined { id, seat: s, .. } => {
                        seat = s;
                        let _ = tid_tx.send(id);
                    }
                    ServerMsg::Error { code } => panic!("erro do servidor: {}", code),
                    ServerMsg::Game { ev } => match ev {
                        Event::RoundStart { .. } => {
                            hand.clear();
                            table.clear();
                        }
                        Event::Deal { hands, table: t, .. } => {
                            hand.extend(hands[seat].iter().flatten().copied());
                            table.extend(t);
                        }
                        Event::InitialEscova { .. } | Event::Leftovers { .. } => table.clear(),
                        Event::Play { card, taken, .. } => {
                            hand.retain(|c| *c != card);
                            if taken.is_empty() {
                                table.push(card);
                            } else {
                                table.retain(|c| !taken.contains(c));
                            }
                        }
                        Event::RoundEnd { .. } => send(&ClientMsg::Ready),
                        Event::GameEnd { scores, .. } => return scores,
                        Event::Turn { player } if player == seat => {
                            let card = hand[0];
                            let caps = crate::rules::find_captures(card, &table);
                            let take: Vec<Card> = caps.first().map(|c| c.iter().map(|&i| table[i]).collect()).unwrap_or_default();
                            send(&ClientMsg::Play { card, take });
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        })
    }

    /// Dois clientes jogam uma partida inteira pelo servidor, sem nenhuma
    /// jogada recusada e sem esperar o relógio.
    #[test]
    fn full_online_match() {
        let dir = std::env::temp_dir().join(format!("escova15-test-{}", std::process::id()));
        let addr = spawn("127.0.0.1:0", dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let (tx2, _rx2) = mpsc::channel();
        let t0 = Instant::now();
        let a = bot(addr, "Ana", true, tx, None);
        let b = bot(addr, "Bia", false, tx2, Some(rx));
        let sa = a.join().unwrap();
        let sb = b.join().unwrap();
        assert_eq!(sa, sb);
        assert!(sa[0] >= 5 || sa[1] >= 5);
        assert!(t0.elapsed() < Duration::from_secs(10), "partida de teste lenta demais: {:?}", t0.elapsed());
    }
}
