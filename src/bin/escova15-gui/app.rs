//! Estado do aplicativo, navegação, progresso (moedas, XP, conquistas, missões).

use escova15::ai::Level;
use escova15::card::{set_deck, Deck, Rng};
use escova15::engine::MatchConfig;
use escova15::protocol::*;
use macroquad::prelude::*;

use crate::audio::{Audio, Sfx};
use crate::content::*;
use crate::gfx::*;
use crate::gfx::GOLD;
use crate::i18n::{set_lang, tr, trf};
use crate::net::Net;
use crate::save::*;
use crate::table::*;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Welcome,
    Home,
    Quick,
    Arenas,
    Tournaments,
    Bracket,
    Game,
    Profile,
    Shop,
    Achievements,
    Missions,
    Inbox,
    Mural,
    Ranking,
    Connect,
    Lobby,
    OnlineTable,
    Settings,
    Rules,
}

pub struct Toast {
    pub text: String,
    pub sub: String,
    pub icon: Icon,
    pub t0: f64,
}

#[derive(Clone)]
pub struct Entrant {
    pub name: String,
    pub avatar: u32,
    pub level: Option<Level>,
}

pub struct TournState {
    pub tier: usize,
    pub entrants: Vec<Entrant>,
    /// Índices dos vivos em cada fase (8 → 4 → 2 → 1).
    pub rounds: Vec<Vec<usize>>,
    pub scores: Vec<Vec<(u32, u32)>>,
    pub finished: bool,
    pub my_place: u32,
}

#[derive(Clone)]
pub struct QuickCfg {
    pub players: usize,
    pub level: Level,
    pub target: u32,
    pub hand: usize,
    pub timer: u32,
}

pub struct OnlineState {
    pub net: Option<Net>,
    pub status: String,
    pub me: Option<PublicProfile>,
    pub players: Vec<LobbyPlayer>,
    pub tables: Vec<TableInfo>,
    pub chat: Vec<ChatMsg>,
    pub chat_input: String,
    pub ranking: Option<(RankScope, Vec<RankRow>, Vec<CountryRow>, Option<RankRow>)>,
    pub rank_tab: usize,
    pub viewing: Option<(PublicProfile, Vec<WallPost>)>,
    pub wall_input: String,
    pub mail_input: String,
    pub inbox: Vec<Mail>,
    pub hosting: Option<String>,
    pub table: Option<(u64, usize, MatchConfig, Vec<Option<SeatInfo>>)>,
    pub started: bool,
    pub create_open: bool,
    pub create_cfg: MatchConfig,
    pub create_bots: bool,
    pub last_rating: Option<(i32, i32)>,
}

pub struct App {
    pub g: Gfx,
    pub ui: Ui,
    pub audio: Audio,
    pub sf: SaveFile,
    pub screen: Screen,
    pub back_stack: Vec<Screen>,
    pub rng: Rng,
    pub game: Option<TableView>,
    pub game_mode: Mode,
    pub quick: QuickCfg,
    pub tourn: Option<TournState>,
    pub on: OnlineState,
    pub toasts: Vec<Toast>,
    pub dirty: bool,
    pub save_timer: f64,
    pub shop_cat: usize,
    pub inbox_sel: Option<usize>,
    pub mural_tab: usize,
    pub name_edit: String,
    pub country_open: bool,
    pub confirm_reset: bool,
    pub settings_note: Option<String>,
    pub scroll: f32,
    pub rules_scroll: f32,
    pub quit: bool,
    pub bg_cards: Vec<(u32, f32, f32, f32, f32)>,
    pub current_arena: Option<usize>,
    pub last_level: Option<Level>,
    pub my_wall: Vec<WallPost>,
    pub wall_request_self: bool,
    /// Instante da última troca de tela (para a transição suave).
    pub fade_t: f64,
    last_screen: Screen,
}

impl App {
    pub fn new(g: Gfx, audio: Audio, sf: SaveFile) -> App {
        let mut rng = Rng::from_time();
        let bg_cards = (0..14)
            .map(|_| {
                let id = rng.below(40) as u32;
                let x = rng.below(1600) as f32;
                let y = rng.below(900) as f32;
                let r = (rng.below(628) as f32) / 100.0;
                let s = 0.5 + rng.below(40) as f32 / 100.0;
                (id, x, y, r, s)
            })
            .collect();
        let first = sf.settings.first_run || sf.profile.name.is_empty();
        let mut app = App {
            g,
            ui: Ui::new(),
            audio,
            sf,
            screen: if first { Screen::Welcome } else { Screen::Home },
            back_stack: vec![],
            rng,
            game: None,
            game_mode: Mode::Quick,
            quick: QuickCfg { players: 2, level: Level::Medio, target: 21, hand: 3, timer: 0 },
            tourn: None,
            on: OnlineState {
                net: None,
                status: String::new(),
                me: None,
                players: vec![],
                tables: vec![],
                chat: vec![],
                chat_input: String::new(),
                ranking: None,
                rank_tab: 0,
                viewing: None,
                wall_input: String::new(),
                mail_input: String::new(),
                inbox: vec![],
                hosting: None,
                table: None,
                started: false,
                create_open: false,
                create_cfg: MatchConfig::default(),
                create_bots: false,
                last_rating: None,
            },
            toasts: vec![],
            dirty: false,
            save_timer: 0.0,
            shop_cat: 0,
            inbox_sel: None,
            mural_tab: 0,
            name_edit: String::new(),
            country_open: false,
            confirm_reset: false,
            settings_note: None,
            scroll: 0.0,
            rules_scroll: 0.0,
            quit: false,
            bg_cards,
            current_arena: None,
            last_level: None,
            my_wall: vec![],
            wall_request_self: false,
            fade_t: 0.0,
            last_screen: Screen::Welcome,
        };
        app.name_edit = app.sf.profile.name.clone();
        app.quick.timer = app.sf.settings.offline_timer;
        app.apply_settings();
        app.refresh_missions();
        if app.sf.profile.inbox.is_empty() {
            app.sf.profile.mail("Escova 15", "mail_welcome", vec![], 500);
        }
        app
    }

    pub fn apply_settings(&mut self) {
        let s = &self.sf.settings;
        set_lang(s.lang);
        self.g.deck = s.deck;
        self.g.indices = s.indices;
        set_deck(if s.deck == 1 { Deck::Espanhol } else { Deck::Napolitano });
        self.audio.master = s.vol_master;
        self.audio.sfx = s.vol_sfx;
        self.audio.music_vol = s.vol_music;
        if self.g.quality != s.quality {
            self.g.quality = s.quality;
            self.g.clear_felts();
        }
    }

    pub fn go(&mut self, s: Screen) {
        if s != self.screen {
            if !matches!(self.screen, Screen::Game | Screen::Welcome | Screen::OnlineTable) {
                self.back_stack.push(self.screen);
            }
            self.screen = s;
            self.scroll = 0.0;
            self.ui.focus = 0;
        }
    }

    pub fn back(&mut self) {
        self.screen = self.back_stack.pop().unwrap_or(Screen::Home);
        self.scroll = 0.0;
        self.ui.focus = 0;
    }

    pub fn toast(&mut self, text: String, sub: String, icon: Icon) {
        self.toasts.push(Toast { text, sub, icon, t0: get_time() });
    }

    pub fn save_now(&mut self) {
        store(&self.sf);
        self.dirty = false;
    }

    // ───────────────────────── progresso ─────────────────────────

    pub fn add_coins(&mut self, c: u64) {
        self.sf.profile.coins += c;
        self.sf.profile.stats.coins_earned += c;
        self.dirty = true;
    }

    /// Adiciona XP e trata subida de nível. Retorna o novo nível, se subiu.
    pub fn add_xp(&mut self, xp: u64) -> Option<u32> {
        let before = self.sf.profile.level();
        self.sf.profile.xp += xp;
        let after = self.sf.profile.level();
        if after > before {
            let reward = 100 * after;
            self.sf.profile.mail("Escova 15", "mail_level", vec![after.to_string()], reward);
            self.sf.profile.feed("feed_level", vec![after.to_string()]);
            self.toast(trf("level_up", &[&after.to_string()]), trf("reward_in_inbox", &[&reward.to_string()]), Icon::Medal);
            self.audio.play(Sfx::Achievement);
            Some(after)
        } else {
            None
        }
    }

    pub fn refresh_missions(&mut self) {
        let d = today();
        if self.sf.profile.mission_day != d || self.sf.profile.missions.is_empty() {
            self.sf.profile.mission_day = d;
            self.sf.profile.missions = new_missions(d);
            self.dirty = true;
        }
    }

    pub fn mission_progress(&mut self, kind: &str, amount: u32) {
        self.refresh_missions();
        let idx = MISSION_KINDS.iter().position(|m| m.0 == kind);
        let Some(idx) = idx else { return };
        let mut done = vec![];
        for m in self.sf.profile.missions.iter_mut() {
            if m.kind as usize == idx && m.progress < m.goal {
                m.progress = (m.progress + amount).min(m.goal);
                if m.progress >= m.goal {
                    done.push(m.kind);
                }
            }
        }
        for k in done {
            let key = MISSION_KINDS[k as usize].0;
            self.toast(tr("mission_done"), tr(key), Icon::Target);
            self.audio.play(Sfx::Achievement);
        }
        self.dirty = true;
    }

    pub fn claimable_achievements(&self) -> usize {
        ACHIEVEMENTS.iter().filter(|a| !self.sf.profile.achievements.contains(a.key) && metric_value(a.metric, &self.sf.profile) >= a.goal).count()
    }

    pub fn claimable_missions(&self) -> usize {
        self.sf.profile.missions.iter().filter(|m| !m.claimed && m.progress >= m.goal).count()
    }

    /// Avisa novas conquistas completas (ainda não resgatadas e não avisadas).
    pub fn check_achievements(&mut self, before: &[bool]) {
        for (i, a) in ACHIEVEMENTS.iter().enumerate() {
            let now_done = metric_value(a.metric, &self.sf.profile) >= a.goal;
            if now_done && !before[i] && !self.sf.profile.achievements.contains(a.key) {
                self.toast(tr("achievement_unlocked"), tr(a.key), a.icon);
                self.sf.profile.feed("feed_achievement", vec![a.key.to_string()]);
                self.audio.play(Sfx::Achievement);
            }
        }
    }

    pub fn ach_snapshot(&self) -> Vec<bool> {
        ACHIEVEMENTS.iter().map(|a| metric_value(a.metric, &self.sf.profile) >= a.goal).collect()
    }

    /// Contabiliza o fim de uma partida e devolve as recompensas mostradas.
    pub fn finish_match(&mut self, r: &MatchResult, mode: Mode, opp_levels: &[Level], players: usize) -> Rewards {
        let snap = self.ach_snapshot();
        let mt = r.my_team;
        let (my, opp) = (r.scores[mt], r.scores[1 - mt]);
        {
            let st = &mut self.sf.profile.stats;
            st.games += 1;
            st.escovas += r.escovas;
            st.belos += r.belos;
            st.setes += r.setes;
            st.cards += r.cards;
            st.max_escovas_round = st.max_escovas_round.max(r.max_escovas_round);
            st.rounds_all_points += r.all_points_rounds;
            if r.won {
                st.wins += 1;
                st.streak += 1;
                st.best_streak = st.best_streak.max(st.streak);
                if opp == 0 {
                    st.shutouts += 1;
                }
                if r.comeback {
                    st.comebacks += 1;
                }
                if my >= opp + 10 {
                    st.big_wins += 1;
                }
                if opp_levels.contains(&Level::Mestre) {
                    st.master_wins += 1;
                }
                if players == 4 {
                    st.four_player_wins += 1;
                }
            } else {
                st.losses += 1;
                st.streak = 0;
            }
            if mode == Mode::Online {
                st.online_games += 1;
                if r.won {
                    st.online_wins += 1;
                }
            }
        }
        let hardest = opp_levels.iter().copied().max_by_key(|l| *l as u8).unwrap_or(Level::Medio);
        let (cw, cl) = match hardest {
            Level::Facil => (40, 15),
            Level::Medio => (80, 25),
            Level::Dificil => (140, 40),
            Level::Mestre => (220, 60),
        };
        let mut coins = match mode {
            Mode::Online => if r.won { 150 } else { 50 },
            Mode::Tournament => 0,
            Mode::Arena(i) => if r.won { ARENAS[i].prize } else { 0 },
            Mode::Quick => if r.won { cw } else { cl },
        } + 10 * r.escovas;
        if r.abandoned {
            coins = 0;
        }
        let xp = if r.abandoned { 0 } else { 60 + if r.won { 40 } else { 0 } + 8 * r.escovas };
        let mut extra = vec![];
        if let Mode::Arena(i) = mode {
            if r.won && self.sf.profile.arenas_won.insert(i as u32) {
                extra.push(trf("arena_conquered", &[&tr(ARENAS[i].key)]));
                self.sf.profile.feed("feed_arena", vec![ARENAS[i].key.to_string()]);
            }
            if r.won {
                self.mission_progress("m_arena", 1);
            }
        }
        self.add_coins(coins as u64);
        let level_up = self.add_xp(xp as u64);
        // missões
        self.mission_progress("m_play", 1);
        if r.won {
            self.mission_progress("m_win", 1);
            if matches!(hardest, Level::Dificil | Level::Mestre) && mode != Mode::Online {
                self.mission_progress("m_hard", 1);
            }
        }
        self.mission_progress("m_escovas", r.escovas);
        self.mission_progress("m_belo", r.belos);
        self.mission_progress("m_setes", r.setes);
        self.mission_progress("m_cards", r.cards);
        if mode == Mode::Online {
            self.mission_progress("m_online", 1);
        }
        if r.won && r.escovas >= 3 {
            self.sf.profile.feed("feed_escovas", vec![r.escovas.to_string()]);
        }
        self.check_achievements(&snap);
        self.dirty = true;
        Rewards { coins, xp, level_up, rating: None, extra }
    }

    pub fn buy(&mut self, cat: Cat, id: u32, price: u32) -> bool {
        if self.sf.profile.coins < price as u64 {
            self.audio.play(Sfx::Error);
            self.toast(tr("no_coins"), String::new(), Icon::Coin);
            return false;
        }
        let snap = self.ach_snapshot();
        self.sf.profile.coins -= price as u64;
        self.sf.profile.grant(cat.key(), id);
        self.sf.profile.stats.items_bought += 1;
        self.audio.play(Sfx::Coin);
        self.check_achievements(&snap);
        self.dirty = true;
        true
    }

    pub fn cosmetics(&self) -> Cosmetics {
        let p = &self.sf.profile;
        Cosmetics { avatar: p.avatar, name_color: p.name_color, level: p.level(), felt: p.felt, frame: 0 }
    }

    pub fn my_seat_view(&self, sub: String) -> SeatView {
        let p = &self.sf.profile;
        SeatView { name: p.name.clone(), avatar: p.avatar, name_color: p.name_color, country: p.country.clone(), sub, bot: false, connected: true }
    }

    pub fn bot_seat(&mut self, name: &str, avatar: u32, level: Level) -> SeatView {
        SeatView { name: name.to_string(), avatar, name_color: 0, country: String::new(), sub: tr(level_key(level)), bot: true, connected: true }
    }

    pub fn pick_bot_names(&mut self, k: usize) -> Vec<(String, u32)> {
        let mut names: Vec<&str> = BOT_NAMES.to_vec();
        self.rng.shuffle(&mut names);
        names.into_iter().take(k).map(|n| (n.to_string(), self.rng.below(AVATAR_COUNT as usize) as u32)).collect()
    }

    // ───────────────────────── início de partidas ─────────────────────────

    pub fn start_local(&mut self, cfg: MatchConfig, opponents: Vec<(String, u32, Level)>, mode: Mode, felt: u32, title: String) {
        let n = cfg.players;
        let mut seats = vec![self.my_seat_view(trf("level_n", &[&self.sf.profile.level().to_string()]))];
        let mut levels = vec![None];
        for (name, av, lvl) in &opponents {
            let s = self.bot_seat(name, *av, *lvl);
            seats.push(s);
            levels.push(Some(*lvl));
        }
        seats.truncate(n);
        levels.truncate(n);
        let seed = self.rng.next_u64();
        let timer = if mode == Mode::Quick { self.quick.timer } else { 0 };
        let local = LocalGame::new(cfg, levels, timer, seed);
        let mut tv = TableView::new(cfg, 0, seats, felt, self.sf.profile.back, mode, Some(local));
        tv.title = title;
        tv.victory_fx = self.sf.profile.victory_fx;
        tv.speed = if self.sf.settings.fast { 0.6 } else { 1.0 };
        tv.fx.mult = self.sf.settings.quality.particles();
        tv.can_play_again = matches!(mode, Mode::Quick);
        tv.tutorial = !self.sf.settings.tutorial_seen;
        tv.start_local();
        self.game = Some(tv);
        self.game_mode = mode;
        self.screen = Screen::Game;
        self.last_level = opponents.iter().map(|o| o.2).max_by_key(|l| *l as u8);
    }

    pub fn start_quick(&mut self) {
        let q = self.quick.clone();
        let cfg = MatchConfig { players: q.players, target: q.target, setes: self.sf.settings.setes, hand_size: if q.players == 4 { q.hand } else { 3 } };
        let names = self.pick_bot_names(q.players - 1);
        let opps: Vec<(String, u32, Level)> = names.into_iter().map(|(n, a)| (n, a, q.level)).collect();
        let felt = self.sf.profile.felt;
        self.start_local(cfg, opps, Mode::Quick, felt, tr("mode_quick"));
    }

    pub fn start_arena(&mut self, i: usize) {
        let a = &ARENAS[i];
        if self.sf.profile.coins < a.entry as u64 {
            self.audio.play(Sfx::Error);
            self.toast(tr("no_coins"), String::new(), Icon::Coin);
            return;
        }
        self.sf.profile.coins -= a.entry as u64;
        self.dirty = true;
        let cfg = MatchConfig { players: 2, target: a.target, setes: true, hand_size: 3 };
        self.current_arena = Some(i);
        let title = tr(a.key);
        self.start_local(cfg, vec![(a.boss.to_string(), a.avatar, a.bot)], Mode::Arena(i), a.felt, title);
    }

    pub fn start_tournament(&mut self, tier: usize) {
        let t = &TOURNAMENTS[tier];
        if self.sf.profile.coins < t.entry as u64 {
            self.audio.play(Sfx::Error);
            self.toast(tr("no_coins"), String::new(), Icon::Coin);
            return;
        }
        self.sf.profile.coins -= t.entry as u64;
        self.sf.profile.stats.tournaments_played += 1;
        let snap = self.ach_snapshot();
        self.check_achievements(&snap);
        self.mission_progress("m_tourn", 0);
        let mut entrants = vec![Entrant { name: self.sf.profile.name.clone(), avatar: self.sf.profile.avatar, level: None }];
        for (n, a) in self.pick_bot_names(7) {
            let lvl = t.bots[self.rng.below(2)];
            entrants.push(Entrant { name: n, avatar: a, level: Some(lvl) });
        }
        let mut order: Vec<usize> = (0..8).collect();
        self.rng.shuffle(&mut order);
        self.tourn = Some(TournState { tier, entrants, rounds: vec![order], scores: vec![], finished: false, my_place: 0 });
        self.dirty = true;
        self.go(Screen::Bracket);
    }

    /// Joga a próxima partida do torneio (ou simula as dos bots).
    pub fn tournament_next_match(&mut self) {
        let Some(ts) = &self.tourn else { return };
        let cur = ts.rounds.last().unwrap().clone();
        let me_pos = cur.iter().position(|&e| e == 0);
        let tier = ts.tier;
        let Some(mp) = me_pos else { return };
        let opp = cur[mp ^ 1];
        let e = ts.entrants[opp].clone();
        let t = &TOURNAMENTS[tier];
        let cfg = MatchConfig { players: 2, target: t.target, setes: true, hand_size: 3 };
        let stage = ["t_quarter", "t_semi", "t_final"][(ts.rounds.len() - 1).min(2)];
        let title = format!("{} — {}", tr(t.key), tr(stage));
        self.start_local(cfg, vec![(e.name.clone(), e.avatar, e.level.unwrap_or(Level::Medio))], Mode::Tournament, 3, title);
    }

    /// Resultado da minha partida no torneio + simulação das demais.
    pub fn tournament_result(&mut self, won: bool, my_score: (u32, u32)) {
        let mut rng = Rng::new(self.rng.next_u64());
        let Some(ts) = self.tourn.as_mut() else { return };
        let cur = ts.rounds.last().unwrap().clone();
        let mut next = vec![];
        let mut sc = vec![];
        for pair in cur.chunks(2) {
            let (a, b) = (pair[0], pair[1]);
            if a == 0 || b == 0 {
                let me_first = a == 0;
                let winner = if won { 0 } else if me_first { b } else { a };
                next.push(winner);
                sc.push(if me_first { my_score } else { (my_score.1, my_score.0) });
            } else {
                // simula com o motor
                let la = ts.entrants[a].level.unwrap_or(Level::Medio);
                let lb = ts.entrants[b].level.unwrap_or(Level::Medio);
                let cfg = MatchConfig { players: 2, target: TOURNAMENTS[ts.tier].target, setes: true, hand_size: 3 };
                let mut m = escova15::engine::Match::new(cfg, rng.below(2));
                loop {
                    m.start_round(&mut rng);
                    while m.phase == escova15::engine::Phase::Playing {
                        let lvl = if m.turn == 0 { la } else { lb };
                        let (c, t) = m.ai_move(lvl, &mut rng);
                        let p = m.turn;
                        let _ = m.play(p, c, &t, false);
                    }
                    if m.phase == escova15::engine::Phase::GameOver {
                        break;
                    }
                }
                next.push(if m.scores[0] > m.scores[1] { a } else { b });
                sc.push((m.scores[0], m.scores[1]));
            }
        }
        ts.scores.push(sc);
        let alive = next.contains(&0);
        let stage = ts.rounds.len();
        ts.rounds.push(next.clone());
        if !alive || next.len() == 1 {
            ts.finished = true;
            ts.my_place = if next == vec![0] { 1 } else if !alive && stage == 3 { 2 } else { (8 >> (stage - 1)) as u32 / 2 + 1 };
            if !alive {
                // simula o resto para mostrar o campeão
                while ts.rounds.last().unwrap().len() > 1 {
                    let cur = ts.rounds.last().unwrap().clone();
                    let mut nx = vec![];
                    let mut sc = vec![];
                    for pair in cur.chunks(2) {
                        let w = if rng.below(2) == 0 { pair[0] } else { pair[1] };
                        nx.push(w);
                        let l = TOURNAMENTS[ts.tier].target;
                        sc.push(if w == pair[0] { (l + rng.below(4) as u32, rng.below(l as usize) as u32) } else { (rng.below(l as usize) as u32, l + rng.below(4) as u32) });
                    }
                    ts.scores.push(sc);
                    ts.rounds.push(nx);
                }
            }
        }
        if ts.finished {
            let t = &TOURNAMENTS[ts.tier];
            let place = ts.my_place;
            let key = t.key;
            let (p1, p2) = (t.prize1, t.prize2);
            let snap = self.ach_snapshot();
            if place == 1 {
                self.sf.profile.stats.tournaments_won += 1;
                self.sf.profile.mail("Escova 15", "mail_tourn_win", vec![key.to_string()], p1);
                self.sf.profile.feed("feed_tourn", vec![key.to_string()]);
                self.toast(tr("tourn_champion"), trf("reward_in_inbox", &[&p1.to_string()]), Icon::Trophy);
            } else if place == 2 {
                self.sf.profile.mail("Escova 15", "mail_tourn_second", vec![key.to_string()], p2);
                self.toast(tr("tourn_second"), trf("reward_in_inbox", &[&p2.to_string()]), Icon::Medal);
            }
            self.mission_progress("m_tourn", 1);
            self.check_achievements(&snap);
        }
        self.dirty = true;
    }

    // ───────────────────────── laço por quadro ─────────────────────────

    pub fn frame(&mut self) {
        self.g.view();
        let now = get_time();
        let dt = get_frame_time().min(0.05);
        self.ui.begin(&self.g);
        if is_key_pressed(KeyCode::F11) {
            self.sf.settings.fullscreen = !self.sf.settings.fullscreen;
            set_fullscreen(self.sf.settings.fullscreen);
            self.dirty = true;
        }
        self.poll_net();
        clear_background(hex(0x07090a));
        match self.screen {
            Screen::Game | Screen::OnlineTable => self.game_frame(now, dt),
            _ => self.menu_frame(now, dt),
        }
        // transição suave entre telas
        if self.screen != self.last_screen {
            self.last_screen = self.screen;
            self.fade_t = now;
        }
        let f = 1.0 - ((now - self.fade_t) / 0.22).clamp(0.0, 1.0) as f32;
        if f > 0.0 {
            self.g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, f * f * 0.85));
        }
        self.draw_toasts(now);
        self.ui.end();
        for s in std::mem::take(&mut self.ui.sounds) {
            self.audio.play(s);
        }
        self.audio.duck = matches!(self.screen, Screen::Game | Screen::OnlineTable);
        self.audio.update_music(dt);
        self.save_timer += dt as f64;
        if self.dirty && self.save_timer > 2.0 {
            self.save_timer = 0.0;
            self.save_now();
        }
    }

    fn game_frame(&mut self, now: f64, dt: f32) {
        if self.screen == Screen::OnlineTable && !self.on.started {
            self.draw_waiting_room(now);
            return;
        }
        let Some(mut tv) = self.game.take() else {
            self.screen = Screen::Home;
            return;
        };
        tv.update(now, dt);
        tv.draw(&mut self.g, &mut self.ui, now);
        let outs = std::mem::take(&mut tv.out);
        self.game = Some(tv);
        for o in outs {
            self.handle_out(o);
        }
        if self.screen == Screen::Rules {
            // regras abertas a partir da partida
        }
    }

    fn handle_out(&mut self, o: Out) {
        match o {
            Out::Sound(s) => self.audio.play(s),
            Out::TutorialDone => {
                self.sf.settings.tutorial_seen = true;
                self.dirty = true;
            }
            Out::Play(card, take) => self.net_send(ClientMsg::Play { card, take }),
            Out::Ready => self.net_send(ClientMsg::Ready),
            Out::Chat(t) => self.net_send(ClientMsg::TableChat { text: t }),
            Out::React(id) => self.net_send(ClientMsg::Reaction { id }),
            Out::Rules => {
                self.back_stack.push(self.screen);
                self.screen = Screen::Rules;
            }
            Out::Finished(r) => {
                let mode = self.game_mode;
                let players = self.game.as_ref().map(|g| g.n).unwrap_or(2);
                let opp: Vec<Level> = self.last_level.into_iter().collect();
                let mut rewards = self.finish_match(&r, mode, &opp, players);
                if mode == Mode::Online {
                    rewards.rating = self.on.last_rating.take();
                }
                if mode == Mode::Tournament {
                    let mt = r.my_team;
                    self.tournament_result(r.won, (r.scores[mt], r.scores[1 - mt]));
                }
                if let Some(g) = self.game.as_mut() {
                    g.rewards = Some(rewards);
                }
            }
            Out::PlayAgain => {
                if let Mode::Arena(i) = self.game_mode {
                    self.start_arena(i);
                } else {
                    self.start_quick();
                }
            }
            Out::ToMenu => {
                self.game = None;
                self.screen = Screen::Home;
                self.back_stack.clear();
            }
            Out::Continue => {
                self.game = None;
                self.screen = Screen::Bracket;
            }
            Out::Leave => {
                if self.game_mode == Mode::Online {
                    self.net_send(ClientMsg::LeaveTable);
                    self.game = None;
                    self.on.table = None;
                    self.on.started = false;
                    self.screen = Screen::Lobby;
                } else {
                    let abandoned = self.game.as_ref().map(|g| g.game_over.is_none()).unwrap_or(false);
                    if abandoned {
                        let r = MatchResult { abandoned: true, ..Default::default() };
                        let players = self.game.as_ref().map(|g| g.n).unwrap_or(2);
                        let opp: Vec<Level> = self.last_level.into_iter().collect();
                        let _ = self.finish_match(&r, self.game_mode, &opp, players);
                    }
                    let mode = self.game_mode;
                    self.game = None;
                    if mode == Mode::Tournament {
                        if abandoned {
                            self.tournament_result(false, (0, 0));
                        }
                        self.screen = Screen::Bracket;
                    } else {
                        self.screen = Screen::Home;
                    }
                    self.back_stack.clear();
                }
            }
        }
    }

    fn draw_toasts(&mut self, now: f64) {
        self.toasts.retain(|t| now - t.t0 < 4.0);
        let g = &self.g;
        for (i, t) in self.toasts.iter().enumerate() {
            let e = (now - t.t0) as f32;
            let slide = if e < 0.3 { ease_out(e / 0.3) } else if e > 3.6 { 1.0 - (e - 3.6) / 0.4 } else { 1.0 };
            let w = 420.0;
            let x = W - (w + 20.0) * slide;
            let y = 90.0 + i as f32 * 92.0;
            g.shadow(x, y, w, 80.0, 16.0, 1.0);
            g.rrect_grad(x, y, w, 80.0, 16.0, hex(0x2b2416), hex(0x17130b));
            g.rrect_line(x, y, w, 80.0, 16.0, 1.5, alpha(GOLD, 0.8));
            g.circle(x + 42.0, y + 40.0, 28.0, alpha(GOLD, 0.2));
            g.icon(t.icon, x + 42.0, y + 40.0, 34.0, GOLD);
            g.text(&g.ellipsize(&t.text, 19.0, F::Bold, w - 100.0), x + 82.0, y + 34.0, 19.0, GOLD, F::Bold);
            g.text(&g.ellipsize(&t.sub, 15.0, F::Sans, w - 100.0), x + 82.0, y + 58.0, 15.0, INK, F::Sans);
        }
    }

    pub fn net_send(&self, m: ClientMsg) {
        if let Some(n) = &self.on.net {
            n.send(&m);
        }
    }
}
