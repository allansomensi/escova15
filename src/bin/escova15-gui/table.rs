//! Tela da mesa: estado visual montado a partir dos eventos do motor (local) ou
//! do servidor (online), animações, seleção manual de cartas, histórico, chat,
//! reações e relógio.

use std::collections::{HashMap, VecDeque};
use std::f32::consts::PI;

use escova15::ai::Level;
use escova15::card::{Card, Rng, Suit};
use escova15::engine::{Event, Match, MatchConfig, Phase};
use escova15::rules::{team_of, ScoreKind, ScoreLine};
use macroquad::prelude::*;

use crate::audio::Sfx;
use crate::content::{reaction, REACTIONS};
use crate::fx::Fx;
use crate::gfx::*;
use crate::gfx::{GOLD, GREEN, RED};
use crate::i18n::{card_name, tr, trf};
use crate::widgets::*;

pub const TABLE_W: f32 = 1240.0;
const CX: f32 = 620.0;
const DECK: Vec2 = Vec2::new(1080.0, 118.0);

#[derive(Clone)]
pub struct SeatView {
    pub name: String,
    pub avatar: u32,
    pub name_color: u32,
    pub country: String,
    pub sub: String,
    pub bot: bool,
    pub connected: bool,
}

pub struct LocalGame {
    pub m: Match,
    pub rng: Rng,
    /// Nível da IA de cada lugar (None = humano).
    pub levels: Vec<Option<Level>>,
    think_until: f64,
    pub timer: u32,
}

impl LocalGame {
    pub fn new(cfg: MatchConfig, levels: Vec<Option<Level>>, timer: u32, seed: u64) -> LocalGame {
        let mut rng = Rng::new(seed);
        let dealer = rng.below(cfg.players);
        LocalGame { m: Match::new(cfg, dealer), rng, levels, think_until: 0.0, timer }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum VKey {
    C(Card),
    H(u32),
}

struct Vis {
    pos: Vec2,
    rot: f32,
    scale: f32,
    face: f32,
    start: f64,
}

struct Target {
    key: VKey,
    card: Option<Card>,
    pos: Vec2,
    rot: f32,
    scale: f32,
    face_up: bool,
    z: i32,
    glow: Option<Color>,
    lift: f32,
}

struct Flying {
    key: VKey,
    card: Card,
    to: Vec2,
    rot: f32,
    face_up: bool,
    z: i32,
}

#[derive(Clone)]
enum LogLine {
    Round(u32, usize),
    Deal(usize),
    InitEscova(usize, u32),
    Play { p: usize, card: Card, taken: Vec<Card>, escova: bool, auto: bool },
    Leftovers(usize, usize),
    RoundEnd([u32; 2], [u32; 2]),
    GameEnd(usize),
}

struct Popup {
    text: String,
    pos: Vec2,
    t0: f64,
    color: Color,
}

struct Banner {
    text: String,
    sub: String,
    t0: f64,
}

enum Timed {
    Sound(Sfx),
    ToPile { cards: Vec<Card>, team: usize, escova: Option<Card> },
    Land { cards: Vec<Card>, team: usize, escova: Option<Card> },
    EscovaFx(String),
    ShowSummary,
}

pub struct Summary {
    pub lines: Vec<ScoreLine>,
    pub scores: [u32; 2],
    pub round: u32,
    pub t0: f64,
    pub done: bool,
}

pub struct Rewards {
    pub coins: u32,
    pub xp: u32,
    pub level_up: Option<u32>,
    pub rating: Option<(i32, i32)>,
    pub extra: Vec<String>,
}

/// Resultado para estatísticas/conquistas.
#[derive(Clone, Default)]
pub struct MatchResult {
    pub won: bool,
    pub scores: [u32; 2],
    pub my_team: usize,
    pub escovas: u32,
    pub belos: u32,
    pub setes: u32,
    pub cards: u32,
    pub max_escovas_round: u32,
    pub all_points_rounds: u32,
    pub comeback: bool,
    pub abandoned: bool,
}

pub enum Out {
    Play(Card, Vec<Card>),
    Ready,
    Chat(String),
    React(u32),
    Leave,
    Finished(MatchResult),
    PlayAgain,
    ToMenu,
    Continue,
    Rules,
    Sound(Sfx),
    TutorialDone,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Quick,
    Arena(usize),
    Tournament,
    Online,
}

pub struct TableView {
    pub n: usize,
    pub me: usize,
    pub cfg: MatchConfig,
    pub seats: Vec<SeatView>,
    pub felt: u32,
    pub back: u32,
    pub mode: Mode,
    pub local: Option<LocalGame>,
    pub title: String,
    hand: Vec<Card>,
    others: Vec<Vec<u32>>,
    next_hidden: u32,
    table: Vec<Card>,
    in_play: Option<(Card, Vec2)>,
    highlight: Vec<Card>,
    pile: [usize; 2],
    pile_escovas: [Vec<Card>; 2],
    seen: [Vec<Card>; 2],
    escovas: [u32; 2],
    deck_left: usize,
    deck_shown: usize,
    dealer: usize,
    pub turn: Option<usize>,
    pub scores: [u32; 2],
    round: u32,
    queue: VecDeque<Event>,
    busy_until: f64,
    timeline: Vec<(f64, Timed)>,
    vis: HashMap<VKey, Vis>,
    flying: Vec<Flying>,
    targets: Vec<Target>,
    sel_card: Option<Card>,
    sel_table: Vec<Card>,
    shake_t: f64,
    hover_hand: Option<usize>,
    hover_table: Option<usize>,
    log: Vec<LogLine>,
    pub chat: Vec<(String, String, u32)>,
    chat_input: String,
    tab: usize,
    log_scroll: f32,
    react_open: bool,
    reactions: Vec<(usize, u32, f64)>,
    pub clock: Option<(usize, f64, f64)>,
    last_tick: i64,
    pub summary: Option<Summary>,
    pub game_over: Option<(usize, [u32; 2], f64)>,
    pub rewards: Option<Rewards>,
    popups: Vec<Popup>,
    banners: Vec<Banner>,
    pub fx: Fx,
    pub out: Vec<Out>,
    pause: bool,
    confirm_leave: bool,
    my_stats: MatchResult,
    max_deficit: i32,
    waiting_server: bool,
    pub victory_fx: u32,
    pub online_ready_sent: bool,
    rounds_seen: u32,
    error_msg: Option<(String, f64)>,
    pub speed: f64,
    pub can_play_again: bool,
    pub react_packs: Vec<u32>,
    /// Relógio próprio da mesa: para quando o jogo offline está em pausa.
    t: f64,
    drag: Option<Drag>,
    mouse: Vec2,
    tips: u32,
    /// Mostra o "como jogar" antes da primeira partida.
    pub tutorial: bool,
    rng: Rng,
}

struct Drag {
    card: Card,
    offset: Vec2,
    start: Vec2,
    moved: bool,
}

fn autoplay() -> bool {
    cfg!(feature = "testhooks") && std::env::var_os("ESCOVA_AUTOPLAY").is_some()
}

impl TableView {
    pub fn new(cfg: MatchConfig, me: usize, seats: Vec<SeatView>, felt: u32, back: u32, mode: Mode, local: Option<LocalGame>) -> TableView {
        let n = cfg.players;
        TableView {
            n,
            me,
            cfg,
            seats,
            felt,
            back,
            mode,
            local,
            title: String::new(),
            hand: vec![],
            others: vec![vec![]; n],
            next_hidden: 1,
            table: vec![],
            in_play: None,
            highlight: vec![],
            pile: [0, 0],
            pile_escovas: [vec![], vec![]],
            seen: [vec![], vec![]],
            escovas: [0, 0],
            deck_left: 40,
            deck_shown: 40,
            dealer: 0,
            turn: None,
            scores: [0, 0],
            round: 0,
            queue: VecDeque::new(),
            busy_until: 0.0,
            timeline: vec![],
            vis: HashMap::new(),
            flying: vec![],
            targets: vec![],
            sel_card: None,
            sel_table: vec![],
            shake_t: -10.0,
            hover_hand: None,
            hover_table: None,
            log: vec![],
            chat: vec![],
            chat_input: String::new(),
            tab: 0,
            log_scroll: 0.0,
            react_open: false,
            reactions: vec![],
            clock: None,
            last_tick: -1,
            summary: None,
            game_over: None,
            rewards: None,
            popups: vec![],
            banners: vec![],
            fx: Fx::new(),
            out: vec![],
            pause: false,
            confirm_leave: false,
            my_stats: MatchResult::default(),
            max_deficit: 0,
            waiting_server: false,
            victory_fx: 0,
            online_ready_sent: false,
            rounds_seen: 0,
            error_msg: None,
            speed: 1.0,
            can_play_again: true,
            react_packs: vec![],
            t: 0.0,
            drag: None,
            mouse: Vec2::ZERO,
            tips: 2,
            tutorial: false,
            rng: Rng::from_time(),
        }
    }

    pub fn my_team(&self) -> usize {
        team_of(self.me)
    }

    pub fn push_event(&mut self, ev: Event) {
        self.queue.push_back(ev);
    }

    pub fn server_error(&mut self, msg: String) {
        self.waiting_server = false;
        self.error_msg = Some((msg, self.t));
        self.out.push(Out::Sound(Sfx::Error));
    }

    /// Começa uma partida local (primeira rodada).
    pub fn start_local(&mut self) {
        if let Some(lg) = self.local.as_mut() {
            let evs = lg.m.start_round(&mut lg.rng);
            self.queue.extend(evs);
        }
    }

    pub fn add_reaction(&mut self, seat: usize, id: u32) {
        self.reactions.push((seat, id, self.t));
        self.out.push(Out::Sound(Sfx::Pop));
    }

    pub fn add_chat(&mut self, name: String, text: String, color: u32) {
        self.chat.push((name, text, color));
        if self.chat.len() > 100 {
            self.chat.remove(0);
        }
        if self.tab != 1 {
            self.out.push(Out::Sound(Sfx::Message));
        }
    }

    // ───────────────────────── posições ─────────────────────────

    fn rel(&self, seat: usize) -> usize {
        (seat + self.n - self.me) % self.n
    }

    fn seat_side(&self, seat: usize) -> usize {
        // 0 baixo, 1 direita, 2 cima, 3 esquerda
        let r = self.rel(seat);
        if self.n == 2 { if r == 0 { 0 } else { 2 } } else { r }
    }

    fn hand_slot(&self, seat: usize, i: usize, len: usize) -> (Vec2, f32, f32) {
        let off = i as f32 - (len as f32 - 1.0) / 2.0;
        let den = (len.max(2) - 1) as f32;
        match self.seat_side(seat) {
            0 => {
                // leque: mais aberto com poucas cartas, quase reto com muitas
                let sp = (560.0 / den).min(118.0);
                let k = if len > 5 { 0.35 } else { 1.0 };
                let x = CX + off * sp;
                let rot = off * 0.045 * k;
                let y = 782.0 + (off * off) * 2.0 * k;
                (vec2(x, y), rot, 1.0)
            }
            2 => (vec2(CX + off * (300.0 / den).min(44.0), 108.0), off * -0.03 * if len > 5 { 0.3 } else { 1.0 }, 0.6),
            1 => (vec2(1132.0, 420.0 + off * (220.0 / den).min(36.0)), PI / 2.0, 0.58),
            _ => (vec2(108.0, 420.0 + off * (220.0 / den).min(36.0)), -PI / 2.0, 0.58),
        }
    }

    fn plate_pos(&self, seat: usize) -> Vec2 {
        match self.seat_side(seat) {
            0 => vec2(150.0, 812.0),
            2 => vec2(905.0, 100.0),
            1 => vec2(1132.0, 640.0),
            _ => vec2(108.0, 640.0),
        }
    }

    fn pile_pos(&self, team: usize) -> Vec2 {
        if team == self.my_team() { vec2(1090.0, 790.0) } else { vec2(150.0, 112.0) }
    }

    /// Posição da carta que marca uma escova: atravessada e metade para fora,
    /// por baixo do monte (do lado que dá para o centro da mesa).
    fn escova_slot(&self, team: usize, k: usize) -> Vec2 {
        let p = self.pile_pos(team);
        let side = if team == self.my_team() { -1.0 } else { 1.0 };
        vec2(p.x + side * 27.0, p.y - 32.0 + (k % 6) as f32 * 13.0)
    }

    fn table_slot(&self, i: usize, len: usize) -> Vec2 {
        let per_row = if self.n == 4 { 6 } else { 7 };
        let rows = len.div_ceil(per_row).max(1);
        let row = i / per_row;
        let in_row = if row == rows - 1 { len - row * per_row } else { per_row };
        let col = i % per_row;
        let gap_y = if rows > 2 { 128.0 } else { 178.0 };
        vec2(CX + (col as f32 - (in_row as f32 - 1.0) / 2.0) * 112.0, 440.0 + (row as f32 - (rows as f32 - 1.0) / 2.0) * gap_y)
    }

    // ───────────────────────── eventos ─────────────────────────

    fn deal_step(&self) -> f64 {
        (if self.cfg.hand_size > 3 { 0.05 } else { 0.09 }) * self.speed
    }

    fn at(&mut self, t: f64, a: Timed) {
        self.timeline.push((t, a));
    }

    fn apply(&mut self, ev: Event, now: f64) {
        let sp = self.speed;
        match ev {
            Event::RoundStart { round, dealer, scores } => {
                self.round = round;
                self.dealer = dealer;
                self.scores = scores;
                self.table.clear();
                self.hand.clear();
                self.others = vec![vec![]; self.n];
                self.pile = [0, 0];
                self.pile_escovas = [vec![], vec![]];
                self.seen = [vec![], vec![]];
                self.escovas = [0, 0];
                self.vis.clear();
                self.flying.clear();
                self.summary = None;
                self.deck_left = 40;
                self.deck_shown = 40;
                self.sel_card = None;
                self.sel_table.clear();
                self.online_ready_sent = false;
                self.log.push(LogLine::Round(round, dealer));
                self.out.push(Out::Sound(Sfx::Shuffle));
                self.busy_until = now + 0.8 * sp;
            }
            Event::Deal { hands, table, deck_left } => {
                let step = self.deal_step();
                let mut k = 0usize;
                let start = now;
                let per = hands.iter().map(|h| h.len()).max().unwrap_or(0);
                for i in 0..per {
                    for j in 1..=self.n {
                        let p = (self.dealer + j) % self.n;
                        if let Some(c) = hands[p].get(i) {
                            let t = start + k as f64 * step;
                            let key = match c {
                                Some(card) if p == self.me => {
                                    self.hand.push(*card);
                                    VKey::C(*card)
                                }
                                _ => {
                                    let id = self.next_hidden;
                                    self.next_hidden += 1;
                                    self.others[p].push(id);
                                    VKey::H(id)
                                }
                            };
                            self.vis.insert(key, Vis { pos: DECK, rot: 0.0, scale: 0.62, face: 0.0, start: t });
                            self.at(t, Timed::Sound(Sfx::Deal));
                            k += 1;
                        }
                    }
                }
                for c in &table {
                    let t = start + k as f64 * step;
                    self.table.push(*c);
                    self.vis.insert(VKey::C(*c), Vis { pos: DECK, rot: 0.0, scale: 0.62, face: 0.0, start: t });
                    self.at(t, Timed::Sound(Sfx::Deal));
                    k += 1;
                }
                if self.hand.len() > 1 {
                    self.hand.sort_by_key(|c| (c.suit, c.rank));
                }
                self.deck_left = deck_left;
                self.log.push(LogLine::Deal(deck_left));
                self.busy_until = now + k as f64 * step + 0.45 * sp;
            }
            Event::InitialEscova { dealer, count, cards } => {
                let team = team_of(dealer);
                self.highlight = cards.clone();
                let esc = cards.last().copied();
                self.at(now + 0.5 * sp, Timed::EscovaFx(if count > 1 { tr("escova_mao2") } else { tr("escova_mao") }));
                self.at(now + 1.0 * sp, Timed::ToPile { cards: cards.clone(), team, escova: esc });
                self.at(now + 1.55 * sp, Timed::Land { cards, team, escova: esc });
                self.escovas[team] += count;
                if dealer == self.me {
                    self.my_stats.escovas += count;
                }
                self.log.push(LogLine::InitEscova(dealer, count));
                self.busy_until = now + 1.9 * sp;
            }
            Event::Turn { player } => {
                self.turn = Some(player);
                self.waiting_server = false;
                if player == self.me && self.n > 0 {
                    self.out.push(Out::Sound(Sfx::Turn));
                }
                if self.mode == Mode::Online {
                    let t = escova15::protocol::TURN_SECONDS as f64;
                    self.clock = Some((player, now + t, t));
                }
                if let Some(lg) = self.local.as_mut() {
                    if lg.levels[player].is_some() {
                        lg.think_until = now + (0.55 + (lg.rng.below(60) as f64) / 100.0) * sp;
                    } else if lg.timer > 0 {
                        self.clock = Some((player, now + lg.timer as f64, lg.timer as f64));
                    }
                }
                if self.local.is_some() && self.local.as_ref().unwrap().levels[player].is_some() {
                    self.clock = None;
                }
            }
            Event::Play { player, card, taken, escova, auto } => {
                self.clock = None;
                self.turn = None;
                let team = team_of(player);
                // origem da carta
                if player == self.me {
                    self.hand.retain(|c| *c != card);
                    self.sel_card = None;
                    self.sel_table.clear();
                } else {
                    let slots = &mut self.others[player];
                    if !slots.is_empty() {
                        let idx = slots.len() / 2;
                        let hid = slots.remove(idx);
                        let v = self.vis.remove(&VKey::H(hid)).unwrap_or(Vis { pos: self.plate_pos(player), rot: 0.0, scale: 0.6, face: 0.0, start: 0.0 });
                        self.vis.insert(VKey::C(card), v);
                    }
                }
                if player != self.me {
                    self.out.push(Out::Sound(Sfx::Flip));
                } else {
                    self.tips = self.tips.saturating_sub(1);
                    self.drag = None;
                }
                if taken.is_empty() {
                    self.table.push(card);
                    self.at(now + 0.28 * sp, Timed::Sound(Sfx::Place));
                    self.busy_until = now + 0.55 * sp;
                } else {
                    let first = self.table.iter().position(|c| taken.contains(c)).unwrap_or(0);
                    let anchor = self.table_slot(first, self.table.len()) + vec2(28.0, 24.0);
                    self.in_play = Some((card, anchor));
                    self.highlight = taken.clone();
                    self.at(now + 0.3 * sp, Timed::Sound(Sfx::Place));
                    self.at(now + 0.55 * sp, Timed::Sound(Sfx::Capture));
                    let mut cards = taken.clone();
                    cards.push(card);
                    let esc = if escova { Some(card) } else { None };
                    if escova {
                        let name = self.seats[player].name.clone();
                        self.at(now + 0.6 * sp, Timed::EscovaFx(name));
                    }
                    self.at(now + 1.0 * sp, Timed::ToPile { cards: cards.clone(), team, escova: esc });
                    self.at(now + 1.55 * sp, Timed::Land { cards: cards.clone(), team, escova: esc });
                    if escova {
                        self.escovas[team] += 1;
                    }
                    if player == self.me {
                        self.my_stats.cards += cards.len() as u32;
                        self.my_stats.belos += cards.iter().filter(|c| c.is_sete_belo()).count() as u32;
                        self.my_stats.setes += cards.iter().filter(|c| c.rank == 7).count() as u32;
                        if escova {
                            self.my_stats.escovas += 1;
                        }
                    }
                    self.busy_until = now + if escova { 2.3 } else { 1.65 } * sp;
                }
                self.log.push(LogLine::Play { p: player, card, taken, escova, auto });
            }
            Event::Leftovers { player, cards } => {
                let team = team_of(player);
                self.highlight = cards.clone();
                self.at(now + 0.35 * sp, Timed::ToPile { cards: cards.clone(), team, escova: None });
                self.at(now + 0.9 * sp, Timed::Land { cards: cards.clone(), team, escova: None });
                if player == self.me {
                    self.my_stats.cards += cards.len() as u32;
                    self.my_stats.belos += cards.iter().filter(|c| c.is_sete_belo()).count() as u32;
                    self.my_stats.setes += cards.iter().filter(|c| c.rank == 7).count() as u32;
                }
                self.log.push(LogLine::Leftovers(player, cards.len()));
                self.busy_until = now + 1.1 * sp;
            }
            Event::RoundEnd { lines, scores } => {
                let mut pts = [0u32; 2];
                for l in &lines {
                    pts[0] += l.points[0];
                    pts[1] += l.points[1];
                }
                let mt = self.my_team();
                if pts[1 - mt] == 0 && pts[mt] >= 4 {
                    self.my_stats.all_points_rounds += 1;
                }
                self.my_stats.max_escovas_round = self.my_stats.max_escovas_round.max(self.escovas[mt]);
                self.scores = scores;
                let deficit = scores[1 - mt] as i32 - scores[mt] as i32;
                self.max_deficit = self.max_deficit.max(deficit);
                self.rounds_seen += 1;
                self.log.push(LogLine::RoundEnd(pts, scores));
                self.summary = Some(Summary { lines, scores, round: self.round, t0: now + 0.4, done: false });
                self.busy_until = f64::MAX; // espera a confirmação do jogador
            }
            Event::GameEnd { winner, scores } => {
                self.scores = scores;
                self.game_over = Some((winner, scores, now));
                self.log.push(LogLine::GameEnd(winner));
                let mt = self.my_team();
                let won = winner == mt;
                self.my_stats.won = won;
                self.my_stats.scores = scores;
                self.my_stats.my_team = mt;
                self.my_stats.comeback = won && self.max_deficit >= 8;
                self.out.push(Out::Sound(if won { Sfx::Win } else { Sfx::Lose }));
                self.out.push(Out::Finished(self.my_stats.clone()));
                if won {
                    self.fx.victory(self.victory_fx, now);
                }
            }
        }
    }

    fn run_timed(&mut self, a: Timed, now: f64) {
        match a {
            Timed::Sound(s) => self.out.push(Out::Sound(s)),
            Timed::ToPile { cards, team, escova } => {
                self.highlight.clear();
                let to = self.pile_pos(team);
                for (k, c) in cards.iter().enumerate() {
                    self.table.retain(|x| x != c);
                    if self.in_play.map(|(ic, _)| ic == *c).unwrap_or(false) {
                        self.in_play = None;
                    }
                    let is_esc = escova == Some(*c);
                    let slot = self.escova_slot(team, self.pile_escovas[team].len());
                    self.flying.push(Flying {
                        key: VKey::C(*c),
                        card: *c,
                        to: if is_esc { slot } else { to },
                        rot: if is_esc { PI / 2.0 } else { (k as f32 * 0.37).sin() * 0.06 },
                        face_up: is_esc,
                        z: if is_esc { 190 } else { 200 + k as i32 },
                    });
                }
                self.in_play = None;
                self.out.push(Out::Sound(Sfx::Slide));
            }
            Timed::Land { cards, team, escova } => {
                for c in &cards {
                    self.flying.retain(|f| f.card != *c);
                    self.vis.remove(&VKey::C(*c));
                }
                self.pile[team] += cards.len();
                self.seen[team].extend(cards.iter().copied());
                if let Some(e) = escova {
                    self.pile_escovas[team].push(e);
                }
                let p = self.pile_pos(team);
                self.popups.push(Popup { text: format!("+{}", cards.len()), pos: p + vec2(0.0, -70.0), t0: now, color: if team == self.my_team() { GREEN } else { RED } });
            }
            Timed::EscovaFx(who) => {
                self.banners.push(Banner { text: tr("escova"), sub: who, t0: now });
                self.fx.burst(vec2(CX, 440.0), 120, now);
                self.out.push(Out::Sound(Sfx::Escova));
            }
            Timed::ShowSummary => {}
        }
    }

    // ───────────────────────── atualização ─────────────────────────

    pub fn update(&mut self, _real_now: f64, dt: f32) {
        // em partidas offline, a pausa (e o tutorial) congelam o jogo de verdade
        if autoplay() {
            self.tutorial = false;
        }
        let frozen = self.tutorial || (self.pause && self.local.is_some());
        if !frozen {
            self.t += dt as f64;
        }
        let now = self.t;
        // ações agendadas
        let mut due: Vec<(f64, Timed)> = vec![];
        let mut i = 0;
        while i < self.timeline.len() {
            if self.timeline[i].0 <= now {
                due.push(self.timeline.swap_remove(i));
            } else {
                i += 1;
            }
        }
        due.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (_, a) in due {
            self.run_timed(a, now);
        }
        // próximo evento
        while now >= self.busy_until && self.timeline.is_empty() {
            match self.queue.pop_front() {
                Some(ev) => self.apply(ev, now),
                None => break,
            }
        }
        // IA local / tempo
        let idle = now >= self.busy_until && self.queue.is_empty() && self.timeline.is_empty();
        if idle {
            if let Some(lg) = self.local.as_mut() {
                if lg.m.phase == Phase::Playing {
                    let p = lg.m.turn;
                    let auto_me = p == self.me && autoplay();
                    if auto_me && now >= lg.think_until {
                        let (c, take) = lg.m.ai_move(Level::Mestre, &mut lg.rng);
                        if let Ok(evs) = lg.m.play(p, c, &take, false) {
                            self.queue.extend(evs);
                        }
                    } else if let Some(level) = lg.levels[p] {
                        if now >= lg.think_until {
                            let (c, take) = lg.m.ai_move(level, &mut lg.rng);
                            if let Ok(evs) = lg.m.play(p, c, &take, false) {
                                self.queue.extend(evs);
                            }
                        }
                    } else if let Some((cp, deadline, _)) = self.clock {
                        if cp == p && now >= deadline {
                            let (c, take) = lg.m.timeout_move(&mut lg.rng);
                            if let Ok(evs) = lg.m.play(p, c, &take, true) {
                                self.queue.extend(evs);
                            }
                            self.clock = None;
                        }
                    }
                }
            }
        }
        if self.local.is_none() && autoplay() && self.my_turn(now) && self.sel_card.is_none() {
            let mv = escova15::ai::choose(&self.hand, &self.table, Level::Mestre, None, &mut self.rng);
            let card = self.hand[mv.hand_idx];
            let take: Vec<Card> = mv.capture.map(|c| c.iter().map(|&i| self.table[i]).collect()).unwrap_or_default();
            self.submit(card, take);
        }
        // relógio: tique nos últimos 5 s da minha vez
        if let Some((p, deadline, _)) = self.clock {
            let left = (deadline - now).ceil() as i64;
            if p == self.me && left <= 5 && left >= 1 && left != self.last_tick {
                self.last_tick = left;
                self.out.push(Out::Sound(Sfx::Tick));
            }
        }
        self.compute_targets(now);
        let k = 1.0 - (-dt * 10.0 / self.speed as f32).exp();
        let kf = 1.0 - (-dt * 9.0 / self.speed as f32).exp();
        let dragged = self.drag.as_ref().filter(|d| d.moved).map(|d| VKey::C(d.card));
        for t in &self.targets {
            let v = self.vis.entry(t.key).or_insert(Vis { pos: t.pos, rot: t.rot, scale: t.scale, face: if t.face_up { 1.0 } else { 0.0 }, start: 0.0 });
            if now < v.start {
                continue;
            }
            if dragged == Some(t.key) {
                v.pos = t.pos; // a carta arrastada acompanha o mouse sem atraso
            }
            v.pos += (t.pos - v.pos) * k;
            v.rot += (t.rot - v.rot) * k;
            v.scale += (t.scale - v.scale) * k;
            let f = if t.face_up { 1.0 } else { 0.0 };
            v.face += (f - v.face) * kf;
        }
        self.fx.update(dt);
        self.popups.retain(|p| now - p.t0 < 1.4);
        self.banners.retain(|b| now - b.t0 < 2.2);
        self.reactions.retain(|r| now - r.2 < 3.0);
        if let Some((_, t)) = &self.error_msg {
            if now - t > 2.5 {
                self.error_msg = None;
            }
        }
    }

    fn my_turn(&self, now: f64) -> bool {
        self.turn == Some(self.me) && now >= self.busy_until && self.queue.is_empty() && self.timeline.is_empty() && !self.waiting_server && self.game_over.is_none()
    }

    fn compute_targets(&mut self, now: f64) {
        let mut out = Vec::new();
        let len = self.table.len();
        let sel_t = self.sel_table.clone();
        for (i, &c) in self.table.iter().enumerate() {
            let mut pos = self.table_slot(i, len);
            let mut glow = None;
            let mut lift = 0.0;
            if self.highlight.contains(&c) {
                glow = Some(GOLD);
            } else if sel_t.contains(&c) {
                glow = Some(hex(0x5fd3ff));
                pos.y -= 14.0;
                lift = 0.6;
            } else if self.hover_table == Some(i) && self.my_turn(now) {
                pos.y -= 6.0;
                lift = 0.3;
                if self.drag.as_ref().map(|d| d.moved).unwrap_or(false) {
                    glow = Some(alpha(WHITE, 0.8));
                }
            }
            out.push(Target { key: VKey::C(c), card: Some(c), pos, rot: ((i as f32 * 1.7).sin()) * 0.025, scale: 0.95, face_up: true, z: 10, glow, lift });
        }
        let hl = self.hand.len();
        for (i, &c) in self.hand.iter().enumerate() {
            let (mut pos, rot, scale) = self.hand_slot(self.me, i, hl);
            let mut glow = None;
            let mut lift = 0.0;
            let mut rot = rot;
            let mut scale = scale;
            let mut z = 100 + i as i32;
            if let Some(d) = self.drag.as_ref().filter(|d| d.moved && d.card == c) {
                pos = self.mouse + d.offset;
                rot = 0.0;
                scale = 1.08;
                z = 300;
                lift = 2.0;
            } else if self.sel_card == Some(c) {
                pos.y -= 40.0;
                glow = Some(GOLD);
                lift = 1.0;
            } else if self.hover_hand == Some(i) && self.my_turn(now) {
                pos.y -= 24.0;
                lift = 0.6;
            }
            out.push(Target { key: VKey::C(c), card: Some(c), pos, rot, scale, face_up: true, z, glow, lift });
        }
        for seat in 0..self.n {
            if seat == self.me {
                continue;
            }
            let l = self.others[seat].len();
            for (i, &id) in self.others[seat].iter().enumerate() {
                let (pos, rot, scale) = self.hand_slot(seat, i, l);
                out.push(Target { key: VKey::H(id), card: None, pos, rot, scale, face_up: false, z: 50 + i as i32, glow: None, lift: 0.0 });
            }
        }
        if let Some((c, pos)) = self.in_play {
            out.push(Target { key: VKey::C(c), card: Some(c), pos, rot: 0.08, scale: 0.98, face_up: true, z: 150, glow: None, lift: 1.0 });
        }
        for f in &self.flying {
            out.push(Target { key: f.key, card: Some(f.card), pos: f.to, rot: f.rot, scale: 0.55, face_up: f.face_up, z: f.z, glow: None, lift: 0.0 });
        }
        out.sort_by_key(|t| t.z);
        self.targets = out;
    }

    // ───────────────────────── entrada ─────────────────────────

    fn try_capture(&mut self) {
        let Some(card) = self.sel_card else { return };
        let sum: u32 = self.sel_table.iter().map(|c| c.value() as u32).sum::<u32>() + card.value() as u32;
        if self.sel_table.is_empty() || sum != 15 {
            self.shake_t = self.t;
            self.error_msg = Some((tr("err_sum"), self.t));
            self.out.push(Out::Sound(Sfx::Error));
            return;
        }
        let take = self.sel_table.clone();
        self.submit(card, take);
    }

    fn drop_card(&mut self) {
        let Some(card) = self.sel_card else { return };
        if !self.sel_table.is_empty() {
            self.shake_t = self.t;
            self.error_msg = Some((tr("err_drop"), self.t));
            self.out.push(Out::Sound(Sfx::Error));
            return;
        }
        self.submit(card, vec![]);
    }

    fn submit(&mut self, card: Card, take: Vec<Card>) {
        if let Some(lg) = self.local.as_mut() {
            match lg.m.play(self.me, card, &take, false) {
                Ok(evs) => self.queue.extend(evs),
                Err(_) => {
                    self.out.push(Out::Sound(Sfx::Error));
                }
            }
        } else {
            self.waiting_server = true;
            self.out.push(Out::Play(card, take));
        }
    }

    fn toggle_hand(&mut self, c: Card) {
        if self.sel_card == Some(c) {
            self.sel_card = None;
            self.sel_table.clear();
        } else {
            self.sel_card = Some(c);
        }
        self.out.push(Out::Sound(Sfx::Select));
    }

    fn on_felt(m: Vec2) -> bool {
        m.x > 40.0 && m.x < TABLE_W - 40.0 && m.y > 170.0 && m.y < 660.0
    }

    /// Soltou uma carta arrastada: sobre uma carta da mesa junta com ela; no
    /// pano, baixa (ou junta com as cartas já marcadas); fora, volta para a mão.
    fn finish_drag(&mut self, card: Card, m: Vec2) {
        if !Self::on_felt(m) {
            self.out.push(Out::Sound(Sfx::Flip));
            return;
        }
        self.sel_card = Some(card);
        if let Some(i) = self.hover_table {
            let tc = self.table[i];
            if !self.sel_table.contains(&tc) {
                self.sel_table.push(tc);
            }
            let sum: u32 = self.sel_table.iter().map(|c| c.value() as u32).sum::<u32>() + card.value() as u32;
            if sum == 15 {
                let take = self.sel_table.clone();
                self.submit(card, take);
            } else {
                self.out.push(Out::Sound(Sfx::Select));
            }
        } else if self.sel_table.is_empty() {
            self.drop_card();
        } else {
            self.try_capture();
        }
    }

    fn input(&mut self, ui: &mut Ui, now: f64) {
        self.hover_hand = None;
        self.hover_table = None;
        self.mouse = ui.mouse;
        if !ui.active() {
            self.drag = None;
            return;
        }
        let m = ui.mouse;
        let my = self.my_turn(now);
        let dragging = self.drag.as_ref().map(|d| d.moved).unwrap_or(false);
        // mão (de cima para baixo na ordem de desenho)
        let hl = self.hand.len();
        if !dragging {
            for i in (0..hl).rev() {
                let (pos, rot, scale) = self.hand_slot(self.me, i, hl);
                let w = CARD_W * scale;
                let h = CARD_H * scale;
                let lift = if self.sel_card == Some(self.hand[i]) { 40.0 } else { 24.0 };
                let d = m - pos;
                let (sn, cs) = (-rot).sin_cos();
                let local = vec2(d.x * cs - d.y * sn, d.x * sn + d.y * cs);
                if local.x.abs() <= w / 2.0 && local.y >= -h / 2.0 - lift && local.y <= h / 2.0 {
                    self.hover_hand = Some(i);
                    break;
                }
            }
        }
        let tl = self.table.len();
        for i in (0..tl).rev() {
            let pos = self.table_slot(i, tl);
            if (m.x - pos.x).abs() <= CARD_W * 0.95 / 2.0 && (m.y - pos.y).abs() <= CARD_H * 0.95 / 2.0 + 8.0 {
                self.hover_table = Some(i);
                break;
            }
        }
        if !my {
            self.drag = None;
            return;
        }
        if ui.click && !ui.consumed {
            if let Some(i) = self.hover_hand {
                ui.consumed = true;
                let c = self.hand[i];
                let pos = self.vis.get(&VKey::C(c)).map(|v| v.pos).unwrap_or(m);
                self.drag = Some(Drag { card: c, offset: pos - m, start: m, moved: false });
                self.out.push(Out::Sound(Sfx::Pick));
            } else if let Some(i) = self.hover_table {
                ui.consumed = true;
                let c = self.table[i];
                if let Some(p) = self.sel_table.iter().position(|x| *x == c) {
                    self.sel_table.remove(p);
                } else {
                    self.sel_table.push(c);
                }
                self.out.push(Out::Sound(Sfx::Select));
            }
        }
        if let Some(d) = self.drag.as_mut() {
            if !d.moved && (m - d.start).length() > 10.0 {
                d.moved = true;
            }
        }
        if !ui.down {
            if let Some(d) = self.drag.take() {
                if d.moved {
                    self.finish_drag(d.card, m);
                } else {
                    self.toggle_hand(d.card);
                }
            }
        }
        // botão direito numa carta da mão = jogar direto
        if is_mouse_button_pressed(MouseButton::Right) {
            if let Some(i) = self.hover_hand {
                self.sel_card = Some(self.hand[i]);
                if self.sel_table.is_empty() {
                    self.drop_card();
                } else {
                    self.try_capture();
                }
            }
        }
        // teclado
        for (k, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9, KeyCode::Key0].iter().enumerate() {
            if is_key_pressed(*key) && ui.focus == 0 && k < self.hand.len() {
                let c = self.hand[k];
                self.toggle_hand(c);
            }
        }
        if ui.enter && ui.focus == 0 && self.sel_card.is_some() {
            if self.sel_table.is_empty() {
                self.drop_card();
            } else {
                self.try_capture();
            }
        }
    }

    // ───────────────────────── desenho ─────────────────────────

    pub fn draw(&mut self, g: &mut Gfx, ui: &mut Ui, _real_now: f64) {
        let now = self.t;
        let modal = self.tutorial || self.pause || self.summary.as_ref().map(|s| now >= s.t0 && !s.done).unwrap_or(false) || (self.game_over.is_some() && now - self.game_over.unwrap().2 > 1.2);
        ui.input_layer = if modal { 1 } else { 0 };
        ui.layer = 0;
        let felt = g.felt_tex(self.felt);
        self.draw_table_bg(g, &felt);
        self.input(ui, now);
        let g: &Gfx = g;
        // vaga onde a carta arrastada vai cair
        if let Some(d) = self.drag.as_ref().filter(|d| d.moved) {
            if Self::on_felt(self.mouse) && self.hover_table.is_none() && self.sel_table.is_empty() {
                let q = self.table_slot(self.table.len(), self.table.len() + 1);
                let (w, h) = (CARD_W * 0.95, CARD_H * 0.95);
                let a = 0.35 + 0.2 * (now as f32 * 5.0).sin();
                g.rrect(q.x - w / 2.0, q.y - h / 2.0, w, h, 8.0, rgba(1.0, 1.0, 1.0, 0.05));
                g.rrect_line(q.x - w / 2.0, q.y - h / 2.0, w, h, 8.0, 2.0, rgba(1.0, 1.0, 1.0, a));
            }
            let _ = d;
        }
        // baralho
        if self.deck_left > 0 || self.vis.values().any(|v| now < v.start) {
            let pending = self.vis.values().filter(|v| now < v.start).count();
            let n = self.deck_left + pending;
            for i in 0..(n / 4).min(10) {
                let o = i as f32 * 1.4;
                g.card(None, DECK.x - o * 0.4, DECK.y - o, 0.62, 0.0, 1.0, self.back, None, 0.0);
            }
            if n > 0 {
                g.text_c(&trf("deck_n", &[&n.to_string()]), DECK.x, DECK.y + 70.0, 15.0, alpha(INK, 0.85), F::Bold);
            }
        }
        // montes
        for team in 0..2 {
            self.draw_pile(g, team);
        }
        // placas dos jogadores
        for seat in 0..self.n {
            self.draw_plate(g, seat, now);
        }
        // cartas
        for t in &self.targets {
            let Some(v) = self.vis.get(&t.key) else { continue };
            if now < v.start {
                continue;
            }
            let flip = (2.0 * v.face - 1.0).abs();
            let face_vis = v.face > 0.5;
            let shake = if t.key == VKey::C(self.sel_card.unwrap_or(Card::new(1, Suit::Ouros))) && now - self.shake_t < 0.35 {
                ((now - self.shake_t) * 60.0).sin() as f32 * 6.0
            } else {
                0.0
            };
            g.card(if face_vis { t.card } else { None }, v.pos.x + shake, v.pos.y, v.scale, v.rot, flip, self.back, t.glow, t.lift);
        }
        // barra de ação
        self.draw_action_bar(g, ui, now);
        // dica de vez
        self.draw_turn_hint(g, now);
        // reações
        for (seat, id, t0) in &self.reactions {
            let r = reaction(*id);
            let p = self.plate_pos(*seat) + vec2(0.0, if self.seat_side(*seat) == 0 { -110.0 } else { 80.0 });
            let e = (now - t0) as f32;
            let s = ease_back((e / 0.25).min(1.0)) * if e > 2.6 { (3.0 - e) / 0.4 } else { 1.0 };
            let txt = tr(r.key);
            let w = g.tw(&txt, 17.0, F::Bold) + 70.0;
            g.shadow(p.x - w / 2.0 * s, p.y - 26.0 * s, w * s, 52.0 * s, 26.0 * s, 0.8);
            g.rrect(p.x - w / 2.0 * s, p.y - 26.0 * s, w * s, 52.0 * s, 26.0 * s, rgba(1.0, 1.0, 1.0, 0.96));
            if s > 0.6 {
                g.icon(r.icon, p.x - w / 2.0 + 30.0, p.y, 34.0, hex(r.color));
                g.text(&txt, p.x - w / 2.0 + 54.0, p.y + 6.0, 17.0, hex(0x202020), F::Bold);
            }
        }
        // popups
        for p in &self.popups {
            let e = ((now - p.t0) / 1.4) as f32;
            g.text_shadow_c(&p.text, p.pos.x, p.pos.y - e * 40.0, 26.0, alpha(p.color, 1.0 - e), F::Bold);
        }
        // faixa da escova
        for b in &self.banners {
            let e = (now - b.t0) as f32;
            let a = if e < 0.15 { e / 0.15 } else if e > 1.8 { (2.2 - e) / 0.4 } else { 1.0 };
            let pop = 1.0 + 0.45 * (-e * 9.0).exp();
            g.rect_grad_h(0.0, 376.0, TABLE_W / 2.0, 128.0, rgba(0.0, 0.0, 0.0, 0.25 * a), rgba(0.0, 0.0, 0.0, 0.82 * a));
            g.rect_grad_h(TABLE_W / 2.0, 376.0, TABLE_W / 2.0, 128.0, rgba(0.0, 0.0, 0.0, 0.82 * a), rgba(0.0, 0.0, 0.0, 0.25 * a));
            g.rect_grad_h(0.0, 376.0, TABLE_W / 2.0, 2.0, alpha(GOLD, 0.0), alpha(GOLD, a));
            g.rect_grad_h(TABLE_W / 2.0, 376.0, TABLE_W / 2.0, 2.0, alpha(GOLD, a), alpha(GOLD, 0.0));
            g.rect_grad_h(0.0, 502.0, TABLE_W / 2.0, 2.0, alpha(GOLD, 0.0), alpha(GOLD, a));
            g.rect_grad_h(TABLE_W / 2.0, 502.0, TABLE_W / 2.0, 2.0, alpha(GOLD, a), alpha(GOLD, 0.0));
            g.text_shadow_c(&b.text, CX, 430.0, 82.0 * pop, alpha(GOLD, a), F::Serif);
            g.text_c(&b.sub, CX, 482.0, 22.0, alpha(WHITE, a), F::Bold);
        }
        self.fx.draw(g);
        if let Some((msg, _)) = &self.error_msg {
            let w = g.tw(msg, 18.0, F::Bold) + 40.0;
            g.rrect(CX - w / 2.0, 600.0, w, 40.0, 20.0, rgba(0.6, 0.08, 0.08, 0.92));
            g.text_c(msg, CX, 620.0, 18.0, WHITE, F::Bold);
        }
        self.draw_side(g, ui, now);
        // modais
        ui.layer = 1;
        if let Some(s) = &self.summary {
            if now >= s.t0 && !s.done && self.game_over.is_none() {
                self.draw_summary(g, ui, now);
            }
        }
        if let Some((w, sc, t0)) = self.game_over {
            if now - t0 > 1.2 {
                self.draw_game_over(g, ui, w, sc, now);
            }
        }
        if self.pause {
            self.draw_pause(g, ui);
        }
        if self.tutorial {
            self.draw_tutorial(g, ui);
        }
        if ui.esc && !self.pause && !modal {
            if self.sel_card.is_some() {
                self.sel_card = None;
                self.sel_table.clear();
            } else {
                self.pause = true;
            }
        } else if ui.esc && self.pause {
            self.pause = false;
            self.confirm_leave = false;
        }
    }

    fn draw_table_bg(&self, g: &Gfx, felt: &Texture2D) {
        // trilho de madeira + pano
        g.rrect_grad(6.0, 6.0, TABLE_W - 12.0, H - 12.0, 46.0, hex(0x5a3820), hex(0x2c1a0e));
        if g.hi() {
            g.rrect_line(10.0, 10.0, TABLE_W - 20.0, H - 20.0, 42.0, 2.0, rgba(1.0, 0.85, 0.6, 0.18));
        }
        let (x, y, w, h) = (26.0, 26.0, TABLE_W - 52.0, H - 52.0);
        g.rrect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 32.0, rgba(0.0, 0.0, 0.0, 0.6));
        // pano: textura desenhada dentro do retângulo (cantos cobertos pela moldura)
        draw_texture_ex(felt, g.tx(x), g.ty(y), WHITE, DrawTextureParams { dest_size: Some(vec2(w * g.s, h * g.s)), ..Default::default() });
        // cantos arredondados: cobre com a cor do trilho
        for (cx, cy) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
            let r = 30.0;
            let dx = if cx == x { 1.0 } else { -1.0 };
            let dy = if cy == y { 1.0 } else { -1.0 };
            for k in 0..8 {
                let a0 = k as f32 / 8.0 * PI / 2.0;
                let a1 = (k + 1) as f32 / 8.0 * PI / 2.0;
                let p = |a: f32| vec2(cx + dx * (r - r * a.cos()), cy + dy * (r - r * a.sin()));
                g.tri(vec2(cx, cy), p(a0), p(a1), hex(0x3a2414));
            }
        }
        if g.hi() {
            // luz central suave
            g.circle(CX, 430.0, 330.0, rgba(1.0, 1.0, 0.9, 0.025));
            g.circle(CX, 430.0, 220.0, rgba(1.0, 1.0, 0.9, 0.02));
        }
        g.text_c("ESCOVA 15", CX, 440.0, 110.0, rgba(1.0, 1.0, 1.0, 0.035), F::Serif);
    }

    fn draw_pile(&self, g: &Gfx, team: usize) {
        let p = self.pile_pos(team);
        let n = self.pile[team];
        if n == 0 {
            g.rrect_line(p.x - 28.0, p.y - 45.0, 56.0, 90.0, 6.0, 1.5, rgba(1.0, 1.0, 1.0, 0.12));
        }
        // cartas das escovas: viradas para cima e atravessadas, só metade aparece
        for (k, c) in self.pile_escovas[team].iter().enumerate() {
            let q = self.escova_slot(team, k);
            g.card(Some(*c), q.x, q.y, 0.55, PI / 2.0, 1.0, self.back, None, 0.0);
        }
        let layers = n.div_ceil(3).min(12);
        for i in 0..layers {
            let o = i as f32 * 1.2;
            g.card(None, p.x - o * 0.3, p.y - o, 0.55, ((i as f32) * 1.3).sin() * 0.05, 1.0, self.back, None, 0.0);
        }
        if n > 0 {
            g.text_c(&trf("cards_n", &[&n.to_string()]), p.x, p.y + 66.0, 14.0, alpha(INK, 0.85), F::Bold);
        }
    }

    fn draw_plate(&self, g: &Gfx, seat: usize, now: f64) {
        let p = self.plate_pos(seat);
        let s = &self.seats[seat];
        let side = self.seat_side(seat);
        let active = self.turn == Some(seat) && self.game_over.is_none();
        let r = 34.0;
        let w = 190.0;
        let (bx, by) = (p.x - w / 2.0, p.y + r - 4.0);
        // relógio em anel
        let ring = if team_of(seat) == self.my_team() { hex(0x3fbf6a) } else { hex(0xd9534f) };
        g.avatar(s.avatar, p.x, p.y - 6.0, r, if active { GOLD } else { alpha(ring, 0.9) });
        if active {
            let pulse = 0.5 + 0.5 * (now as f32 * 5.0).sin();
            g.circle_line(p.x, p.y - 6.0, r + 8.0, 2.0, alpha(GOLD, 0.4 + 0.4 * pulse));
            if let Some((cp, deadline, total)) = self.clock {
                if cp == seat {
                    let frac = ((deadline - now) / total).clamp(0.0, 1.0) as f32;
                    let col = if frac > 0.5 { GREEN } else if frac > 0.25 { hex(0xffc83f) } else { RED };
                    g.arc(p.x, p.y - 6.0, r + 7.0, 6.0, -PI / 2.0, -PI / 2.0 + 2.0 * PI * frac, col);
                    let secs = (deadline - now).max(0.0).ceil() as i32;
                    g.circle(p.x + r * 0.8, p.y - 6.0 - r * 0.8, 15.0, rgba(0.0, 0.0, 0.0, 0.8));
                    g.text_c(&secs.to_string(), p.x + r * 0.8, p.y - 6.0 - r * 0.8, 15.0, col, F::Bold);
                }
            }
        }
        if !s.connected {
            g.circle(p.x, p.y - 6.0, r, rgba(0.0, 0.0, 0.0, 0.55));
            g.icon(Icon::Robot, p.x, p.y - 6.0, 30.0, WHITE);
        }
        let _ = side;
        g.rrect(bx, by, w, 46.0, 12.0, rgba(0.0, 0.0, 0.0, 0.6));
        if active {
            g.rrect_line(bx, by, w, 46.0, 12.0, 1.5, alpha(GOLD, 0.8));
        }
        let nm = g.ellipsize(&s.name, 17.0, F::Bold, w - 40.0);
        g.text_c(&nm, p.x + if s.country.is_empty() { 0.0 } else { 10.0 }, by + 15.0, 17.0, name_color(s.name_color), F::Bold);
        if !s.country.is_empty() {
            let tw = g.tw(&nm, 17.0, F::Bold);
            flag(g, &s.country, p.x + 10.0 - tw / 2.0 - 28.0, by + 8.0, 22.0, 14.0);
        }
        g.text_c(&s.sub, p.x, by + 34.0, 13.0, MUTED, F::Sans);
        if seat == self.dealer && self.round > 0 {
            g.circle(p.x - r - 4.0, p.y + r * 0.6, 12.0, WHITE);
            g.circle(p.x - r - 4.0, p.y + r * 0.6, 10.0, hex(0x2554b0));
            g.text_c("D", p.x - r - 4.0, p.y + r * 0.6, 12.0, WHITE, F::Bold);
        }
    }

    fn draw_action_bar(&mut self, g: &Gfx, ui: &mut Ui, now: f64) {
        if !self.my_turn(now) || self.drag.as_ref().map(|d| d.moved).unwrap_or(false) {
            return;
        }
        let y = 606.0;
        let Some(card) = self.sel_card else {
            let msg = if self.tips > 0 { tr("hint_select") } else { tr("hint_turn") };
            let w = g.tw(&msg, 17.0, F::Bold) + 36.0;
            g.rrect(CX - w / 2.0, y, w, 38.0, 19.0, rgba(0.0, 0.0, 0.0, 0.55));
            g.text_c(&msg, CX, y + 19.0, 17.0, hex(0xfff2cc), F::Bold);
            return;
        };
        // sem contas nem dicas: só o que está marcado e os botões
        let mut label = card_name(card);
        if !self.sel_table.is_empty() {
            label = format!("{}  {}", label, trf("bar_plus_n", &[&self.sel_table.len().to_string()]));
        }
        let w = 600.0;
        let x = CX - w / 2.0;
        g.shadow(x, y, w, 50.0, 25.0, 1.0);
        g.rrect(x, y, w, 50.0, 25.0, rgba(0.02, 0.03, 0.03, 0.85));
        g.rrect_line(x, y, w, 50.0, 25.0, 1.5, alpha(GOLD, 0.5));
        let label = g.ellipsize(&label, 18.0, F::Bold, w - 330.0);
        g.text(&label, x + 24.0, y + 31.0, 18.0, INK, F::Bold);
        let bx = x + w - 300.0;
        if self.sel_table.is_empty() {
            if button(g, ui, bx + 150.0, y + 7.0, 140.0, 36.0, &tr("btn_drop"), Style::Primary, true) {
                self.drop_card();
            }
        } else if button(g, ui, bx + 150.0, y + 7.0, 140.0, 36.0, &tr("btn_take"), Style::Primary, true) {
            self.try_capture();
        }
        if button(g, ui, bx + 4.0, y + 7.0, 140.0, 36.0, &tr("btn_cancel"), Style::Ghost, true) {
            self.sel_card = None;
            self.sel_table.clear();
        }
    }

    fn draw_turn_hint(&self, g: &Gfx, now: f64) {
        if let Some(t) = self.turn {
            if t != self.me && self.game_over.is_none() {
                let msg = trf("turn_of", &[&self.seats[t].name]);
                let w = g.tw(&msg, 15.0, F::Bold) + 30.0;
                let dots = ".".repeat(((now * 3.0) as usize % 3) + 1);
                g.rrect(CX - w / 2.0, 616.0, w + 14.0, 30.0, 15.0, rgba(0.0, 0.0, 0.0, 0.45));
                g.text(&format!("{}{}", msg, dots), CX - w / 2.0 + 15.0, 636.0, 15.0, alpha(INK, 0.85), F::Bold);
            }
        }
    }

    // ───────────────────────── painel lateral ─────────────────────────

    fn team_label(&self, team: usize) -> String {
        if self.n == 2 {
            self.seats[team].name.clone()
        } else {
            format!("{} & {}", self.seats[team].name, self.seats[team + 2].name)
        }
    }

    fn draw_side(&mut self, g: &Gfx, ui: &mut Ui, now: f64) {
        let x0 = TABLE_W;
        g.rect_grad_h(x0, 0.0, W - x0, H, hex(0x0d1013), hex(0x13171b));
        g.rect(x0, 0.0, 2.0, H, alpha(GOLD, 0.35));
        let cx = x0 + (W - x0) / 2.0;
        g.text_c(&self.title, cx, 20.0, 15.0, GOLD, F::Bold);
        g.text_c(&trf("round_target", &[&self.round.max(1).to_string(), &self.cfg.target.to_string()]), cx, 42.0, 14.0, MUTED, F::Bold);
        let mt = self.my_team();
        for (k, team) in [mt, 1 - mt].iter().enumerate() {
            let y = 58.0 + k as f32 * 102.0;
            let (c1, c2) = if k == 0 { (hex(0x1d4a32), hex(0x10281b)) } else { (hex(0x4a1d1d), hex(0x281010)) };
            g.rrect_grad(x0 + 16.0, y, W - x0 - 32.0, 94.0, 14.0, c1, c2);
            let lbl = g.ellipsize(&self.team_label(*team), 17.0, F::Bold, 200.0);
            g.text(&lbl, x0 + 30.0, y + 28.0, 17.0, INK, F::Bold);
            let lbl_w = g.tw(&lbl, 17.0, F::Bold);
            let sc = self.scores[*team].to_string();
            g.text_r(&sc, W - 30.0, y + 50.0, 44.0, GOLD, F::Serif);
            progress(g, x0 + 30.0, y + 76.0, W - x0 - 60.0, 8.0, self.scores[*team] as f32 / self.cfg.target as f32, GOLD, GOLD_D);
            let seen = &self.seen[*team];
            let ouros = seen.iter().filter(|c| c.suit == Suit::Ouros).count();
            let setes = seen.iter().filter(|c| c.rank == 7).count();
            let belo = seen.iter().any(|c| c.is_sete_belo());
            let st = trf("team_stats", &[&self.pile[*team].to_string(), &ouros.to_string(), &setes.to_string(), &self.escovas[*team].to_string()]);
            let mut fs = 13.0;
            while fs > 10.0 && g.tw(&st, fs, F::Sans) > 232.0 {
                fs -= 0.5;
            }
            g.text(&st, x0 + 30.0, y + 58.0, fs, alpha(INK, 0.75), F::Sans);
            if belo {
                // quem já levou o Sete Belo ganha a estrela ao lado do nome
                g.icon(Icon::Star, x0 + 30.0 + lbl_w + 16.0, y + 22.0, 17.0, GOLD);
            }
        }
        // abas
        let ty = 272.0;
        let online = self.mode == Mode::Online;
        let tabs: Vec<String> = if online { vec![tr("tab_log"), format!("{}{}", tr("tab_chat"), "")] } else { vec![tr("tab_log")] };
        let tabs_ref: Vec<&str> = tabs.iter().map(|s| s.as_str()).collect();
        if let Some(i) = segmented(g, ui, x0 + 16.0, ty, W - x0 - 32.0, 38.0, &tabs_ref, self.tab) {
            self.tab = i;
        }
        let area = (x0 + 16.0, ty + 48.0, W - x0 - 32.0, if online && self.tab == 1 { 420.0 } else { 470.0 });
        g.rrect(area.0, area.1, area.2, area.3, 12.0, rgba(0.0, 0.0, 0.0, 0.3));
        if self.tab == 0 {
            self.draw_log(g, ui, area);
        } else {
            self.draw_chat(g, ui, area);
        }
        // botões
        let by = H - 70.0;
        if online {
            if button_icon(g, ui, x0 + 16.0, by, 156.0, 50.0, &tr("btn_react"), Some(Icon::Laugh), Style::Secondary, true) {
                self.react_open = !self.react_open;
            }
            if button_icon(g, ui, x0 + 188.0, by, 156.0, 50.0, &tr("btn_menu"), Some(Icon::Gear), Style::Secondary, true) {
                self.pause = true;
            }
        } else if button_icon(g, ui, x0 + 16.0, by, W - x0 - 32.0, 50.0, &tr("btn_menu"), Some(Icon::Gear), Style::Secondary, true) {
            self.pause = true;
        }
        if self.react_open && online {
            let owned_packs: Vec<u32> = (0..4).collect();
            let list: Vec<&crate::content::Reaction> = REACTIONS.iter().filter(|r| owned_packs.contains(&r.pack) && self.react_owned(r.pack)).collect();
            let cols = 2;
            let rows = list.len().div_ceil(cols);
            let (pw, ph) = (W - x0 - 32.0, rows as f32 * 58.0 + 16.0);
            let (px, py) = (x0 + 16.0, by - ph - 10.0);
            g.panel(px, py, pw, ph, 14.0);
            for (i, r) in list.iter().enumerate() {
                let bx = px + 8.0 + (i % cols) as f32 * (pw - 16.0) / cols as f32;
                let byy = py + 8.0 + (i / cols) as f32 * 58.0;
                let bw = (pw - 16.0) / cols as f32 - 6.0;
                let hov = ui.inside(bx, byy, bw, 52.0);
                g.rrect(bx, byy, bw, 52.0, 10.0, if hov { rgba(1.0, 1.0, 1.0, 0.12) } else { rgba(1.0, 1.0, 1.0, 0.04) });
                g.icon(r.icon, bx + 22.0, byy + 26.0, 26.0, hex(r.color));
                let t = g.ellipsize(&tr(r.key), 14.0, F::Bold, bw - 48.0);
                g.text(&t, bx + 42.0, byy + 31.0, 14.0, INK, F::Bold);
                if ui.hit(bx, byy, bw, 52.0) {
                    self.out.push(Out::React(r.id));
                    self.react_open = false;
                }
            }
        }
        let _ = now;
    }

    fn react_owned(&self, pack: u32) -> bool {
        pack == 0 || self.react_packs.contains(&pack)
    }

    fn log_text(&self, l: &LogLine) -> (Option<usize>, String, Color) {
        match l {
            LogLine::Round(n, d) => (None, trf("log_round", &[&n.to_string(), &self.seats[*d].name]), GOLD),
            LogLine::Deal(left) => (None, trf("log_deal", &[&left.to_string()]), MUTED),
            LogLine::InitEscova(p, c) => (Some(*p), trf("log_init_escova", &[&c.to_string()]), GOLD),
            LogLine::Play { p, card, taken, escova, auto } => {
                let mut s = if taken.is_empty() {
                    trf("log_drop", &[&card_name(*card)])
                } else {
                    let names: Vec<String> = taken.iter().map(|c| card_name(*c)).collect();
                    trf("log_take", &[&card_name(*card), &names.join(", ")])
                };
                if *escova {
                    s.push_str(&format!(" — {}!", tr("escova")));
                }
                if *auto {
                    s.push_str(&format!(" ({})", tr("log_auto")));
                }
                (Some(*p), s, if *escova { GOLD } else { INK })
            }
            LogLine::Leftovers(p, n) => (Some(*p), trf("log_leftovers", &[&n.to_string()]), MUTED),
            LogLine::RoundEnd(pts, sc) => (None, trf("log_round_end", &[&pts[0].to_string(), &pts[1].to_string(), &sc[0].to_string(), &sc[1].to_string()]), GOLD),
            LogLine::GameEnd(w) => (None, trf("log_game_end", &[&self.team_label(*w)]), GOLD),
        }
    }

    fn draw_log(&mut self, g: &Gfx, ui: &mut Ui, area: (f32, f32, f32, f32)) {
        let (x, y, w, h) = area;
        let size = 14.5;
        let lh = 20.0;
        let mut lines: Vec<(String, Color, Option<(String, u32)>)> = vec![];
        for l in &self.log {
            let (p, txt, col) = self.log_text(l);
            let prefix = p.map(|p| (format!("{}: ", self.seats[p].name), self.seats[p].name_color));
            let pw = prefix.as_ref().map(|(s, _)| g.tw(s, size, F::Bold)).unwrap_or(0.0);
            let wrapped = g.wrap(&txt, size, F::Sans, w - 24.0 - pw);
            for (i, wl) in wrapped.into_iter().enumerate() {
                lines.push((wl, col, if i == 0 { prefix.clone() } else { prefix.as_ref().map(|(s, _)| (" ".repeat(s.len()), u32::MAX)) }));
            }
        }
        let visible = ((h - 16.0) / lh) as usize;
        let max_scroll = lines.len().saturating_sub(visible) as f32;
        if ui.inside(x, y, w, h) && ui.wheel != 0.0 {
            self.log_scroll = (self.log_scroll + ui.wheel.signum() * 3.0).clamp(0.0, max_scroll);
        }
        self.log_scroll = self.log_scroll.clamp(0.0, max_scroll);
        let end = lines.len() - self.log_scroll as usize;
        let start = end.saturating_sub(visible);
        for (k, (txt, col, prefix)) in lines[start..end].iter().enumerate() {
            let ly = y + 22.0 + k as f32 * lh;
            let mut lx = x + 12.0;
            if let Some((pre, nc)) = prefix {
                if *nc != u32::MAX {
                    g.text(pre, lx, ly, size, name_color(*nc), F::Bold);
                }
                lx += g.tw(pre, size, F::Bold);
            }
            g.text(txt, lx, ly, size, *col, F::Sans);
        }
        if self.log_scroll > 0.0 {
            g.text_c(&tr("scroll_more"), x + w / 2.0, y + h - 10.0, 12.0, MUTED, F::Sans);
        }
    }

    fn draw_chat(&mut self, g: &Gfx, ui: &mut Ui, area: (f32, f32, f32, f32)) {
        let (x, y, w, h) = area;
        let size = 14.5;
        let lh = 20.0;
        let mut lines: Vec<(Option<(String, u32)>, String)> = vec![];
        for (name, text, col) in &self.chat {
            let pre = format!("{}: ", name);
            let pw = g.tw(&pre, size, F::Bold);
            for (i, wl) in g.wrap(text, size, F::Sans, w - 24.0 - pw).into_iter().enumerate() {
                lines.push((if i == 0 { Some((pre.clone(), *col)) } else { None }, wl));
            }
        }
        let visible = ((h - 16.0) / lh) as usize;
        let start = lines.len().saturating_sub(visible);
        for (k, (pre, txt)) in lines[start..].iter().enumerate() {
            let ly = y + 22.0 + k as f32 * lh;
            let mut lx = x + 12.0;
            if let Some((p, c)) = pre {
                g.text(p, lx, ly, size, name_color(*c), F::Bold);
                lx += g.tw(p, size, F::Bold);
            } else {
                lx += 24.0;
            }
            g.text(txt, lx, ly, size, INK, F::Sans);
        }
        if self.chat.is_empty() {
            g.text_c(&tr("chat_empty"), x + w / 2.0, y + h / 2.0, 15.0, MUTED, F::Sans);
        }
        let iy = y + h + 8.0;
        if text_input(g, ui, "tchat", x, iy, w - 60.0, 42.0, &mut self.chat_input, &tr("chat_ph"), 200) || (button_icon(g, ui, x + w - 52.0, iy, 52.0, 42.0, "", Some(Icon::Chat), Style::Primary, true)) {
            let t = self.chat_input.trim().to_string();
            if !t.is_empty() {
                self.out.push(Out::Chat(t));
            }
            self.chat_input.clear();
        }
    }

    fn kind_label(k: ScoreKind) -> String {
        tr(match k {
            ScoreKind::Escovas => "sc_escovas",
            ScoreKind::Cartas => "sc_cards",
            ScoreKind::Ouros => "sc_ouros",
            ScoreKind::SeteBelo => "sc_belo",
            ScoreKind::Setes => "sc_setes",
            ScoreKind::Primeira => "sc_primeira",
        })
    }

    fn line_detail(l: &ScoreLine, t: usize) -> String {
        let v = l.values[t];
        match l.kind {
            ScoreKind::SeteBelo => if v > 0 { "✓".into() } else { "–".into() },
            ScoreKind::Primeira if v < 0 => "–".into(),
            _ => v.to_string(),
        }
    }

    fn draw_summary(&mut self, g: &Gfx, ui: &mut Ui, now: f64) {
        let Some(s) = &self.summary else { return };
        let e = ((now - s.t0) / 0.35).min(1.0) as f32;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.55 * e));
        let (pw, ph) = (700.0, 600.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0 + (1.0 - ease_out(e)) * 40.0);
        g.panel(px, py, pw, ph, 22.0);
        g.text_shadow_c(&trf("round_end_title", &[&s.round.to_string()]), W / 2.0, py + 50.0, 38.0, GOLD, F::Serif);
        let mt = self.my_team();
        let cols = [px + 420.0, px + 590.0];
        let names = [self.team_label(mt), self.team_label(1 - mt)];
        for (k, c) in cols.iter().enumerate() {
            let n = g.ellipsize(&names[k], 15.0, F::Bold, 160.0);
            g.text_c(&n, *c, py + 100.0, 15.0, if k == 0 { GREEN } else { hex(0xff8a80) }, F::Bold);
        }
        let mut y = py + 118.0;
        let mut tot = [0u32; 2];
        for (i, l) in s.lines.iter().enumerate() {
            let appear = ((now - s.t0 - 0.15 * i as f64) / 0.3).clamp(0.0, 1.0) as f32;
            if i % 2 == 0 {
                g.rrect(px + 30.0, y, pw - 60.0, 44.0, 8.0, rgba(1.0, 1.0, 1.0, 0.04 * appear));
            }
            g.text(&Self::kind_label(l.kind), px + 50.0, y + 29.0, 19.0, alpha(INK, appear), F::Sans);
            for (k, c) in cols.iter().enumerate() {
                let t = if k == 0 { mt } else { 1 - mt };
                tot[k] += l.points[t];
                g.text_c(&Self::line_detail(l, t), c - 22.0, y + 22.0, 18.0, alpha(MUTED, appear), F::Sans);
                if l.points[t] > 0 {
                    g.rrect_grad(c + 18.0, y + 10.0, 42.0, 26.0, 13.0, alpha(hex(0xffd96a), appear), alpha(hex(0xd49a24), appear));
                    g.text_c(&format!("+{}", l.points[t]), c + 39.0, y + 23.0, 15.0, alpha(hex(0x3a2300), appear), F::Bold);
                }
            }
            y += 46.0;
        }
        y += 10.0;
        g.rect(px + 30.0, y, pw - 60.0, 1.5, alpha(GOLD, 0.5));
        y += 34.0;
        g.text(&tr("round_points"), px + 50.0, y, 20.0, INK, F::Bold);
        for (k, c) in cols.iter().enumerate() {
            g.text_c(&tot[k].to_string(), *c, y - 7.0, 22.0, INK, F::Bold);
        }
        y += 46.0;
        g.text(&tr("score"), px + 50.0, y, 24.0, GOLD, F::Bold);
        for (k, c) in cols.iter().enumerate() {
            let t = if k == 0 { mt } else { 1 - mt };
            g.text_c(&s.scores[t].to_string(), *c, y - 9.0, 36.0, GOLD, F::Serif);
        }
        let by = py + ph - 72.0;
        let auto = autoplay() && now - s.t0 > 3.0;
        let game_ended = matches!(self.queue.front(), Some(Event::GameEnd { .. }));
        if game_ended {
            // última rodada: segue direto para o resultado da partida
            if button(g, ui, W / 2.0 - 150.0, by, 300.0, 52.0, &tr("btn_see_result"), Style::Primary, true) || ui.enter || auto {
                if let Some(s) = self.summary.as_mut() {
                    s.done = true;
                }
                self.busy_until = now;
            }
        } else if self.mode == Mode::Online {
            let label = if self.online_ready_sent { tr("waiting_players") } else { tr("btn_ready") };
            if button(g, ui, W / 2.0 - 150.0, by, 300.0, 52.0, &label, Style::Primary, !self.online_ready_sent) || ((ui.enter || auto) && !self.online_ready_sent) {
                self.online_ready_sent = true;
                self.out.push(Out::Ready);
            }
        } else if button(g, ui, W / 2.0 - 150.0, by, 300.0, 52.0, &tr("btn_next_round"), Style::Primary, true) || ui.enter || auto {
            if let Some(s) = self.summary.as_mut() {
                s.done = true;
            }
            self.busy_until = now;
            if let Some(lg) = self.local.as_mut() {
                if lg.m.phase == Phase::RoundOver {
                    let evs = lg.m.start_round(&mut lg.rng);
                    self.queue.extend(evs);
                }
            }
        }
    }

    /// Chamado pela rede quando a próxima rodada começa (online).
    pub fn close_summary(&mut self) {
        if let Some(s) = self.summary.as_mut() {
            s.done = true;
        }
        self.busy_until = self.t;
    }

    fn draw_game_over(&mut self, g: &Gfx, ui: &mut Ui, winner: usize, scores: [u32; 2], now: f64) {
        let t0 = self.game_over.map(|x| x.2).unwrap_or(now) + 1.2;
        let e = ((now - t0) / 0.4).min(1.0) as f32;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6 * e));
        let won = winner == self.my_team();
        let (pw, ph) = (640.0, 540.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0 + (1.0 - ease_out(e)) * 50.0);
        g.panel(px, py, pw, ph, 24.0);
        let title = if won { tr("victory") } else { tr("defeat") };
        let pop = 1.0 + 0.3 * (-(now - t0) as f32 * 6.0).exp();
        g.text_shadow_c(&title, W / 2.0, py + 70.0, 64.0 * pop, if won { GOLD } else { hex(0xff8a80) }, F::Serif);
        if won {
            g.icon(Icon::Trophy, W / 2.0, py + 150.0, 70.0, GOLD);
        } else {
            g.icon(Icon::Cards, W / 2.0, py + 150.0, 64.0, MUTED);
        }
        let mt = self.my_team();
        g.text_c(&format!("{}  {}  ×  {}  {}", self.team_label(mt), scores[mt], scores[1 - mt], self.team_label(1 - mt)), W / 2.0, py + 220.0, 22.0, INK, F::Bold);
        if let Some(r) = &self.rewards {
            let mut y = py + 270.0;
            let bw = 360.0;
            let bx = W / 2.0 - bw / 2.0;
            g.rrect(bx, y, bw, 52.0, 14.0, rgba(0.0, 0.0, 0.0, 0.35));
            g.icon(Icon::Coin, bx + 34.0, y + 26.0, 30.0, WHITE);
            g.text(&format!("+{}", fmt_num(r.coins as u64)), bx + 60.0, y + 35.0, 24.0, GOLD, F::Bold);
            g.icon(Icon::Star, bx + 210.0, y + 26.0, 28.0, hex(0x8fd0ff));
            g.text(&format!("+{} XP", r.xp), bx + 232.0, y + 35.0, 24.0, hex(0x8fd0ff), F::Bold);
            y += 64.0;
            if let Some((d, rt)) = r.rating {
                let s = format!("{} {}{}  ({})", tr("rating"), if d >= 0 { "+" } else { "" }, d, rt);
                g.text_c(&s, W / 2.0, y + 6.0, 19.0, if d >= 0 { GREEN } else { RED }, F::Bold);
                y += 30.0;
            }
            if let Some(l) = r.level_up {
                g.text_c(&trf("level_up", &[&l.to_string()]), W / 2.0, y + 6.0, 20.0, GOLD, F::Bold);
                y += 30.0;
            }
            for x in r.extra.iter().take(3) {
                g.text_c(x, W / 2.0, y + 6.0, 16.0, INK, F::Sans);
                y += 24.0;
            }
        }
        let by = py + ph - 76.0;
        match self.mode {
            Mode::Online => {
                let label = if self.online_ready_sent { tr("waiting_players") } else { tr("btn_rematch") };
                if button(g, ui, px + 40.0, by, 260.0, 54.0, &label, Style::Primary, !self.online_ready_sent) {
                    self.online_ready_sent = true;
                    self.out.push(Out::Ready);
                }
                if button(g, ui, px + pw - 300.0, by, 260.0, 54.0, &tr("btn_lobby"), Style::Secondary, true) {
                    self.out.push(Out::Leave);
                }
            }
            Mode::Tournament => {
                if button(g, ui, W / 2.0 - 150.0, by, 300.0, 54.0, &tr("btn_continue"), Style::Primary, true) {
                    self.out.push(Out::Continue);
                }
            }
            _ => {
                if self.can_play_again && button(g, ui, px + 40.0, by, 260.0, 54.0, &tr("btn_play_again"), Style::Primary, true) {
                    self.out.push(Out::PlayAgain);
                }
                let (bx, bw) = if self.can_play_again { (px + pw - 300.0, 260.0) } else { (W / 2.0 - 150.0, 300.0) };
                if button(g, ui, bx, by, bw, 54.0, &tr("btn_menu_main"), Style::Secondary, true) {
                    self.out.push(Out::ToMenu);
                }
            }
        }
    }

    fn draw_tutorial(&mut self, g: &Gfx, ui: &mut Ui) {
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.65));
        let (pw, ph) = (820.0, 560.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.panel(px, py, pw, ph, 24.0);
        g.text_shadow_c(&tr("tut_title"), W / 2.0, py + 54.0, 34.0, GOLD, F::Serif);
        let icons = [Icon::Cards, Icon::Target, Icon::Star, Icon::Clock];
        let mut y = py + 110.0;
        for (i, ic) in icons.iter().enumerate() {
            g.circle(px + 70.0, y + 28.0, 28.0, alpha(GOLD, 0.18));
            g.icon(*ic, px + 70.0, y + 28.0, 30.0, GOLD);
            for (k, l) in g.wrap(&tr(&format!("tut_{}", i + 1)), 18.0, F::Sans, pw - 170.0).iter().enumerate() {
                g.text(l, px + 120.0, y + 22.0 + k as f32 * 25.0, 18.0, INK, F::Sans);
            }
            y += 88.0;
        }
        if button(g, ui, W / 2.0 - 150.0, py + ph - 80.0, 300.0, 54.0, &tr("tut_ok"), Style::Primary, true) || ui.enter {
            self.tutorial = false;
            self.out.push(Out::TutorialDone);
        }
    }

    fn draw_pause(&mut self, g: &Gfx, ui: &mut Ui) {
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
        let (pw, ph) = (440.0, if self.confirm_leave { 300.0 } else { 380.0 });
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.panel(px, py, pw, ph, 22.0);
        if self.confirm_leave {
            g.text_shadow_c(&tr("leave_q"), W / 2.0, py + 60.0, 28.0, GOLD, F::Serif);
            for (i, l) in g.wrap(&tr(if self.mode == Mode::Online { "leave_warn_online" } else { "leave_warn" }), 16.0, F::Sans, pw - 60.0).iter().enumerate() {
                g.text_c(l, W / 2.0, py + 110.0 + i as f32 * 22.0, 16.0, MUTED, F::Sans);
            }
            if button(g, ui, px + 30.0, py + ph - 80.0, 180.0, 52.0, &tr("btn_back"), Style::Secondary, true) {
                self.confirm_leave = false;
            }
            if button(g, ui, px + pw - 210.0, py + ph - 80.0, 180.0, 52.0, &tr("btn_leave"), Style::Danger, true) {
                self.pause = false;
                self.confirm_leave = false;
                if self.game_over.is_none() {
                    self.my_stats.abandoned = true;
                }
                self.out.push(Out::Leave);
            }
            return;
        }
        g.text_shadow_c(&tr("paused"), W / 2.0, py + 56.0, 34.0, GOLD, F::Serif);
        let mut y = py + 100.0;
        if button(g, ui, px + 40.0, y, pw - 80.0, 56.0, &tr("btn_resume"), Style::Primary, true) {
            self.pause = false;
        }
        y += 72.0;
        if button(g, ui, px + 40.0, y, pw - 80.0, 56.0, &tr("btn_rules"), Style::Secondary, true) {
            self.out.push(Out::Rules);
        }
        y += 72.0;
        if button(g, ui, px + 40.0, y, pw - 80.0, 56.0, &tr("btn_quit_match"), Style::Danger, true) {
            if self.game_over.is_some() {
                self.out.push(Out::Leave);
                self.pause = false;
            } else {
                self.confirm_leave = true;
            }
        }
    }
}
