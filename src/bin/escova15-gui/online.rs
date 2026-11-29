//! Telas e lógica do modo online: conexão, salão, mesa, ranking, perfis.

use escova15::engine::{Event, MatchConfig};
use escova15::protocol::*;
use macroquad::prelude::*;

use crate::app::*;
use crate::audio::Sfx;
use crate::gfx::*;
use crate::gfx::{GOLD, GREEN};
use crate::i18n::{country_name, tr, trf};
use crate::net::{local_ip, Net, NetEvent};
use crate::save::data_dir;
use crate::screens::fmt_ago;
use crate::table::*;
use crate::widgets::*;

impl App {
    pub fn connect(&mut self, addr: &str) {
        if let Some(n) = self.on.net.as_mut() {
            n.close();
        }
        self.on.status = tr("connecting");
        self.on.net = Some(Net::connect(addr));
    }

    pub fn poll_net(&mut self) {
        let evs = match self.on.net.as_mut() {
            Some(n) => n.poll(),
            None => return,
        };
        for e in evs {
            match e {
                NetEvent::Connected => {
                    self.on.status = tr("connected");
                    let hello = ClientMsg::Hello {
                        version: PROTOCOL_VERSION,
                        token: self.sf.profile.online_token.clone(),
                        name: self.sf.profile.name.clone(),
                        country: self.sf.profile.country.clone(),
                        cos: self.cosmetics(),
                    };
                    self.net_send(hello);
                }
                NetEvent::Failed(err) => {
                    self.on.status = trf("conn_failed", &[&err]);
                    self.on.net = None;
                    self.audio.play(Sfx::Error);
                }
                NetEvent::Closed => {
                    self.on.net = None;
                    self.on.me = None;
                    self.on.status = tr("disconnected");
                    if matches!(self.screen, Screen::Lobby | Screen::OnlineTable) {
                        self.toast(tr("disconnected"), String::new(), Icon::Wifi);
                        self.game = None;
                        self.on.table = None;
                        self.screen = Screen::Connect;
                    }
                }
                NetEvent::Msg(m) => self.on_server(m),
            }
        }
    }

    fn seat_view(si: &SeatInfo) -> SeatView {
        SeatView {
            name: si.name.clone(),
            avatar: si.cos.avatar,
            name_color: si.cos.name_color,
            country: si.country.clone(),
            sub: if si.bot { format!("BOT · {}", si.rating) } else { trf("rating_n", &[&si.rating.to_string()]) },
            bot: si.bot,
            connected: si.connected,
        }
    }

    fn on_server(&mut self, m: ServerMsg) {
        match m {
            ServerMsg::Welcome { token, me, inbox, chat } => {
                self.sf.profile.online_token = Some(token);
                self.sf.profile.rating = me.rating;
                self.on.me = Some(me);
                self.on.inbox = inbox;
                self.on.chat = chat;
                self.dirty = true;
                if self.screen == Screen::Connect {
                    self.screen = Screen::Lobby;
                }
                self.audio.play(Sfx::Message);
            }
            ServerMsg::Error { code } => {
                let msg = tr(&format!("err_{}", code));
                if let Some(g) = self.game.as_mut() {
                    g.server_error(msg.clone());
                } else {
                    self.toast(msg, String::new(), Icon::Close);
                    self.audio.play(Sfx::Error);
                }
            }
            ServerMsg::Lobby { players, tables } => {
                self.on.players = players;
                self.on.tables = tables;
            }
            ServerMsg::LobbyChat { msg } => {
                self.on.chat.push(msg);
                if self.on.chat.len() > 120 {
                    self.on.chat.remove(0);
                }
                if self.screen == Screen::Lobby {
                    self.audio.play_v(Sfx::Message, 0.5);
                }
            }
            ServerMsg::TableJoined { id, seat, cfg, seats } => {
                self.on.table = Some((id, seat, cfg, seats));
                self.on.started = false;
                self.game = None;
                self.game_mode = Mode::Online;
                self.screen = Screen::OnlineTable;
            }
            ServerMsg::TableSeats { seats } => {
                if let Some(t) = self.on.table.as_mut() {
                    t.3 = seats.clone();
                }
                if let Some(g) = self.game.as_mut() {
                    for (i, s) in seats.iter().enumerate() {
                        if let (Some(si), Some(sv)) = (s, g.seats.get_mut(i)) {
                            *sv = Self::seat_view(si);
                        }
                    }
                }
            }
            ServerMsg::TableLeft => {
                self.on.table = None;
                self.on.started = false;
                self.game = None;
                if self.screen == Screen::OnlineTable {
                    self.screen = Screen::Lobby;
                }
            }
            ServerMsg::Game { ev } => {
                let new_match = matches!(ev, Event::RoundStart { round: 1, .. });
                if self.game.is_none() || new_match {
                    if let Some((_, seat, cfg, seats)) = &self.on.table {
                        let svs: Vec<SeatView> = seats.iter().map(|s| s.as_ref().map(Self::seat_view).unwrap_or(SeatView { name: "?".into(), avatar: 0, name_color: 0, country: String::new(), sub: String::new(), bot: true, connected: true })).collect();
                        let felt = self.sf.profile.felt;
                        let mut tv = TableView::new(*cfg, *seat, svs, felt, self.sf.profile.back, Mode::Online, None);
                        tv.title = tr("mode_online");
                        tv.victory_fx = self.sf.profile.victory_fx;
                        tv.speed = if self.sf.settings.fast { 0.6 } else { 1.0 };
                        tv.fx.mult = self.sf.settings.quality.particles();
                        tv.tutorial = !self.sf.settings.tutorial_seen;
                        tv.react_packs = self.sf.profile.owned.get("react").map(|s| s.iter().copied().collect()).unwrap_or_default();
                        self.game = Some(tv);
                        self.on.started = true;
                        self.last_level = None;
                    }
                }
                if let Some(g) = self.game.as_mut() {
                    if matches!(ev, Event::RoundStart { .. }) {
                        g.close_summary();
                    }
                    g.push_event(ev);
                }
            }
            ServerMsg::Clock { .. } => {
                // o relógio é iniciado quando a vez aparece na tela (após as animações)
            }
            ServerMsg::TableChat { seat, name, text } => {
                let col = self.game.as_ref().and_then(|g| g.seats.get(seat).map(|s| s.name_color)).unwrap_or(0);
                if let Some(g) = self.game.as_mut() {
                    g.add_chat(name, text, col);
                }
            }
            ServerMsg::Reaction { seat, id } => {
                if let Some(g) = self.game.as_mut() {
                    g.add_reaction(seat, id);
                }
            }
            ServerMsg::Ranking { scope, rows, countries, me } => {
                self.on.ranking = Some((scope, rows, countries, me));
            }
            ServerMsg::Profile { profile, wall } => {
                let mine = self.on.me.as_ref().map(|m| m.name == profile.name).unwrap_or(false);
                if mine && self.wall_request_self {
                    self.my_wall = wall;
                    self.wall_request_self = false;
                } else {
                    self.on.viewing = Some((profile, wall));
                }
            }
            ServerMsg::NewMail { mail } => {
                let from = mail.from.clone();
                self.on.inbox.insert(0, mail);
                self.toast(tr("new_mail"), from, Icon::Mail);
                self.audio.play(Sfx::Message);
            }
            ServerMsg::Rating { delta, rating } => {
                self.on.last_rating = Some((delta, rating));
                self.sf.profile.rating = rating;
                if let Some(g) = self.game.as_mut() {
                    if let Some(r) = g.rewards.as_mut() {
                        r.rating = Some((delta, rating));
                    }
                }
            }
            ServerMsg::Me { me } => self.on.me = Some(me),
            ServerMsg::Pong => {}
        }
    }

    // ───────────────────────── conexão ─────────────────────────

    pub fn scr_connect(&mut self) {
        self.topbar_simple(&tr("mode_online"));
        let mut connect = false;
        let mut host = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let (px, py, pw, ph) = (W / 2.0 - 420.0, 140.0, 840.0, 640.0);
            g.panel(px, py, pw, ph, 24.0);
            g.icon(Icon::Wifi, W / 2.0, py + 80.0, 80.0, hex(0x5fa8ff));
            g.text_c(&tr("online_intro"), W / 2.0, py + 160.0, 20.0, INK, F::Bold);
            g.text(&tr("server"), px + 60.0, py + 230.0, 18.0, MUTED, F::Bold);
            let sub = text_input(g, ui, "srv2", px + 220.0, py + 200.0, 400.0, 50.0, &mut self.sf.settings.server, "127.0.0.1:7515", 60);
            let busy = self.on.net.is_some() && self.on.me.is_none();
            if button(g, ui, px + 640.0, py + 200.0, 140.0, 50.0, &tr("btn_connect"), Style::Primary, !busy) || (sub && !busy) {
                connect = true;
            }
            g.text_c(&self.on.status, W / 2.0, py + 290.0, 17.0, GOLD, F::Bold);
            g.rect(px + 60.0, py + 320.0, pw - 120.0, 1.0, rgba(1.0, 1.0, 1.0, 0.12));
            g.text_c(&tr("host_title"), W / 2.0, py + 360.0, 20.0, INK, F::Bold);
            for (i, l) in g.wrap(&tr("host_desc"), 16.0, F::Sans, pw - 140.0).iter().enumerate() {
                g.text_c(l, W / 2.0, py + 395.0 + i as f32 * 22.0, 16.0, MUTED, F::Sans);
            }
            if let Some(h) = &self.on.hosting {
                g.text_c(&trf("hosting_at", &[h]), W / 2.0, py + 500.0, 19.0, GREEN, F::Bold);
            } else if button_icon(g, ui, W / 2.0 - 190.0, py + 480.0, 380.0, 56.0, &tr("btn_host"), Some(Icon::Globe), Style::Green, true) {
                host = true;
            }
            for (i, l) in g.wrap(&tr("internet_note"), 14.0, F::Sans, pw - 140.0).iter().enumerate() {
                g.text_c(l, W / 2.0, py + 570.0 + i as f32 * 19.0, 14.0, alpha(MUTED, 0.8), F::Sans);
            }
        }
        if connect {
            let a = self.sf.settings.server.clone();
            self.dirty = true;
            self.connect(&a);
        }
        if host {
            let path = data_dir().join("server.json");
            match escova15::server::spawn(&format!("0.0.0.0:{}", DEFAULT_PORT), path) {
                Ok(_) => {
                    let ip = local_ip().unwrap_or_else(|| "127.0.0.1".into());
                    self.on.hosting = Some(format!("{}:{}", ip, DEFAULT_PORT));
                    self.connect(&format!("127.0.0.1:{}", DEFAULT_PORT));
                }
                Err(e) => {
                    self.on.status = trf("host_failed", &[&e.to_string()]);
                    self.audio.play(Sfx::Error);
                }
            }
        }
    }

    pub fn topbar_simple(&mut self, title: &str) {
        let g = &self.g;
        let ui = &mut self.ui;
        g.rect_grad_h(0.0, 0.0, W, 84.0, rgba(0.0, 0.0, 0.0, 0.7), rgba(0.0, 0.0, 0.0, 0.5));
        g.rect(0.0, 84.0, W, 1.5, alpha(GOLD, 0.35));
        g.text_shadow_c(title, W / 2.0, 42.0, 32.0, GOLD, F::Serif);
        coins_badge(g, W - 220.0, 23.0, self.sf.profile.coins);
        let back = button_icon(g, ui, 24.0, 18.0, 56.0, 48.0, "", Some(Icon::Back), Style::Secondary, true);
        if back {
            self.screen = Screen::Home;
            self.back_stack.clear();
        }
    }

    // ───────────────────────── salão ─────────────────────────

    pub fn scr_lobby(&mut self, now: f64) {
        self.topbar_simple(&tr("lobby"));
        let mut send_chat = None;
        let mut actions: Vec<ClientMsg> = vec![];
        let mut open_create = false;
        let mut disconnect = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            // jogadores
            let (lx, ly, lw, lh) = (24.0, 104.0, 400.0, 776.0);
            g.panel(lx, ly, lw, lh, 20.0);
            g.text(&trf("players_online", &[&self.on.players.len().to_string()]), lx + 20.0, ly + 36.0, 18.0, GOLD, F::Bold);
            for (i, p) in self.on.players.iter().take(12).enumerate() {
                let y = ly + 56.0 + i as f32 * 58.0;
                let hov = ui.inside(lx + 10.0, y, lw - 20.0, 52.0);
                g.rrect(lx + 10.0, y, lw - 20.0, 52.0, 10.0, if hov { rgba(1.0, 1.0, 1.0, 0.08) } else { rgba(1.0, 1.0, 1.0, 0.03) });
                g.avatar(p.cos.avatar, lx + 38.0, y + 26.0, 19.0, WHITE);
                flag(g, &p.country, lx + 66.0, y + 12.0, 22.0, 14.0);
                g.text(&g.ellipsize(&p.name, 16.0, F::Bold, 170.0), lx + 94.0, y + 25.0, 16.0, name_color(p.cos.name_color), F::Bold);
                g.text(&trf("level_n", &[&p.cos.level.to_string()]), lx + 66.0, y + 44.0, 12.0, MUTED, F::Sans);
                g.text_r(&p.rating.to_string(), lx + lw - 46.0, y + 33.0, 17.0, GOLD, F::Bold);
                g.circle(lx + lw - 28.0, y + 26.0, 6.0, if p.table.is_some() { hex(0xffa040) } else { GREEN });
                if ui.hit(lx + 10.0, y, lw - 20.0, 52.0) {
                    actions.push(ClientMsg::GetProfile { name: p.name.clone() });
                }
            }
            // centro
            let (cx, cy, cw) = (444.0, 104.0, 640.0);
            g.panel(cx, cy, cw, 200.0, 20.0);
            if let Some(me) = &self.on.me {
                g.avatar(me.cos.avatar, cx + 60.0, cy + 60.0, 36.0, GOLD);
                g.text(&me.name, cx + 110.0, cy + 54.0, 22.0, name_color(me.cos.name_color), F::Bold);
                g.text(&trf("online_rating", &[&me.rating.to_string()]), cx + 110.0, cy + 80.0, 16.0, GOLD, F::Bold);
                g.text(&trf("online_record", &[&me.wins.to_string(), &me.games.to_string()]), cx + 330.0, cy + 80.0, 15.0, MUTED, F::Sans);
            }
            if button_icon(g, ui, cx + 20.0, cy + 120.0, 190.0, 60.0, &tr("quick_1v1"), Some(Icon::Play), Style::Primary, true) {
                actions.push(ClientMsg::QuickMatch { players: 2 });
            }
            if button_icon(g, ui, cx + 225.0, cy + 120.0, 190.0, 60.0, &tr("quick_2v2"), Some(Icon::User), Style::Primary, true) {
                actions.push(ClientMsg::QuickMatch { players: 4 });
            }
            if button_icon(g, ui, cx + 430.0, cy + 120.0, 190.0, 60.0, &tr("btn_create_table"), Some(Icon::Plus), Style::Secondary, true) {
                open_create = true;
            }
            g.panel(cx, cy + 216.0, cw, 560.0, 20.0);
            g.text(&tr("tables"), cx + 20.0, cy + 252.0, 18.0, GOLD, F::Bold);
            if self.on.tables.is_empty() {
                g.text_c(&tr("no_tables"), cx + cw / 2.0, cy + 480.0, 16.0, MUTED, F::Sans);
            }
            for (i, t) in self.on.tables.iter().take(7).enumerate() {
                let y = cy + 270.0 + i as f32 * 70.0;
                g.rrect(cx + 14.0, y, cw - 28.0, 62.0, 12.0, rgba(1.0, 1.0, 1.0, 0.04));
                g.text(&trf("table_n", &[&t.id.to_string()]), cx + 30.0, y + 26.0, 16.0, INK, F::Bold);
                g.text(&trf("table_cfg", &[&t.cfg.players.to_string(), &t.cfg.target.to_string()]), cx + 30.0, y + 48.0, 13.0, MUTED, F::Sans);
                let names: Vec<String> = t.seats.iter().map(|s| s.clone().unwrap_or_else(|| "—".into())).collect();
                g.text(&g.ellipsize(&names.join(" · "), 14.0, F::Sans, 270.0), cx + 180.0, y + 37.0, 14.0, INK, F::Sans);
                let free = t.seats.iter().any(|s| s.is_none());
                if t.playing {
                    g.text_r(&tr("in_game"), cx + cw - 30.0, y + 37.0, 15.0, hex(0xffa040), F::Bold);
                } else if free && button(g, ui, cx + cw - 150.0, y + 11.0, 124.0, 40.0, &tr("btn_join"), Style::Green, true) {
                    actions.push(ClientMsg::JoinTable { id: t.id });
                }
            }
            if button(g, ui, cx + 14.0, cy + 716.0, 200.0, 46.0, &tr("btn_disconnect"), Style::Ghost, true) {
                disconnect = true;
            }
            if button(g, ui, cx + cw - 214.0, cy + 716.0, 200.0, 46.0, &tr("ranking"), Style::Ghost, true) {
                actions.push(ClientMsg::Ranking { scope: RankScope::World });
                self.on.rank_tab = 0;
            }
            // chat
            let (hx, hy, hw, hh) = (1104.0, 104.0, 472.0, 776.0);
            g.panel(hx, hy, hw, hh, 20.0);
            g.text(&tr("lobby_chat"), hx + 20.0, hy + 36.0, 18.0, GOLD, F::Bold);
            let size = 15.0;
            let mut lines: Vec<(Option<(String, u32)>, String)> = vec![];
            for m in &self.on.chat {
                let pre = format!("{}: ", m.name);
                let pw = g.tw(&pre, size, F::Bold);
                for (i, wl) in g.wrap(&m.text, size, F::Sans, hw - 40.0 - pw).into_iter().enumerate() {
                    lines.push((if i == 0 { Some((pre.clone(), m.cos.name_color)) } else { None }, wl));
                }
            }
            let vis = 31;
            let start = lines.len().saturating_sub(vis);
            for (k, (pre, txt)) in lines[start..].iter().enumerate() {
                let y = hy + 66.0 + k as f32 * 21.0;
                let mut x = hx + 20.0;
                if let Some((p, c)) = pre {
                    g.text(p, x, y, size, name_color(*c), F::Bold);
                    x += g.tw(p, size, F::Bold);
                } else {
                    x += 20.0;
                }
                g.text(txt, x, y, size, INK, F::Sans);
            }
            let iy = hy + hh - 62.0;
            let sub = text_input(g, ui, "lchat", hx + 16.0, iy, hw - 92.0, 46.0, &mut self.on.chat_input, &tr("chat_ph"), MAX_CHAT);
            if sub || button_icon(g, ui, hx + hw - 70.0, iy, 54.0, 46.0, "", Some(Icon::Chat), Style::Primary, true) {
                let t = self.on.chat_input.trim().to_string();
                if !t.is_empty() {
                    send_chat = Some(t);
                }
                self.on.chat_input.clear();
            }
        }
        let _ = now;
        for a in actions {
            if matches!(a, ClientMsg::Ranking { .. }) {
                self.go(Screen::Ranking);
            }
            self.net_send(a);
        }
        if let Some(t) = send_chat {
            self.net_send(ClientMsg::LobbyChat { text: t });
        }
        if open_create {
            self.on.create_open = true;
        }
        if disconnect {
            if let Some(n) = self.on.net.as_mut() {
                n.close();
            }
            self.on.net = None;
            self.on.me = None;
            self.on.status = tr("disconnected");
            self.screen = Screen::Connect;
        }
    }

    pub fn modal_create_table(&mut self) {
        let mut create = false;
        let g = &self.g;
        let ui = &mut self.ui;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
        let (pw, ph) = (640.0, 470.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.panel(px, py, pw, ph, 22.0);
        g.text_shadow_c(&tr("btn_create_table"), W / 2.0, py + 44.0, 28.0, GOLD, F::Serif);
        let c = &mut self.on.create_cfg;
        let (lx, cx, cw) = (px + 40.0, px + 230.0, 370.0);
        let mut y = py + 90.0;
        g.text_fit(&tr("players"), lx, y + 28.0, 17.0, 180.0, INK, F::Bold);
        if let Some(i) = segmented(g, ui, cx, y, cw, 44.0, &[&tr("p2"), &tr("p4")], if c.players == 2 { 0 } else { 1 }) {
            c.players = if i == 0 { 2 } else { 4 };
        }
        y += 64.0;
        g.text_fit(&tr("target"), lx, y + 28.0, 17.0, 180.0, INK, F::Bold);
        let ts = [11u32, 15, 21, 31];
        if let Some(i) = segmented(g, ui, cx, y, cw, 44.0, &["11", "15", "21", "31"], ts.iter().position(|t| *t == c.target).unwrap_or(2)) {
            c.target = ts[i];
        }
        y += 64.0;
        g.text_fit(&tr("hand_size"), lx, y + 28.0, 17.0, 180.0, INK, F::Bold);
        if c.players == 4 {
            let hs = [3usize, 9, 10];
            if let Some(i) = segmented(g, ui, cx, y, cw, 44.0, &["3", "9", "10"], hs.iter().position(|h| *h == c.hand_size).unwrap_or(0)) {
                c.hand_size = hs[i];
            }
        } else {
            g.text("3", cx + 10.0, y + 28.0, 16.0, MUTED, F::Sans);
        }
        y += 64.0;
        g.text_fit(&tr("fill_bots"), lx, y + 28.0, 17.0, 180.0, INK, F::Bold);
        if let Some(i) = segmented(g, ui, cx, y, cw, 44.0, &[&tr("no"), &tr("yes")], self.on.create_bots as usize) {
            self.on.create_bots = i == 1;
        }
        if button(g, ui, px + 40.0, py + ph - 84.0, 220.0, 54.0, &tr("btn_back"), Style::Secondary, true) {
            self.on.create_open = false;
        }
        if button(g, ui, px + pw - 260.0, py + ph - 84.0, 220.0, 54.0, &tr("btn_create"), Style::Primary, true) {
            create = true;
        }
        if create {
            let cfg = MatchConfig { setes: true, ..self.on.create_cfg }.sanitized();
            let bots = self.on.create_bots;
            self.net_send(ClientMsg::CreateTable { cfg, bots });
            self.on.create_open = false;
        }
        if self.ui.esc {
            self.on.create_open = false;
        }
    }

    pub fn modal_player(&mut self) {
        let Some((p, wall)) = self.on.viewing.clone() else { return };
        let mut actions = vec![];
        let mut close = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
            let (pw, ph) = (900.0, 680.0);
            let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
            g.panel(px, py, pw, ph, 24.0);
            g.avatar(p.cos.avatar, px + 110.0, py + 110.0, 64.0, GOLD);
            g.text(&p.name, px + 200.0, py + 90.0, 30.0, name_color(p.cos.name_color), F::Bold);
            flag(g, &p.country, px + 200.0, py + 108.0, 30.0, 20.0);
            g.text(&country_name(&p.country), px + 240.0, py + 124.0, 16.0, MUTED, F::Sans);
            g.text(&trf("level_n", &[&p.cos.level.to_string()]), px + 200.0, py + 156.0, 16.0, hex(0x8fd0ff), F::Bold);
            let stats = [
                ("rating", p.rating.to_string()),
                ("st_games", p.games.to_string()),
                ("st_wins", p.wins.to_string()),
                ("st_escovas", p.escovas.to_string()),
                ("st_best_streak", p.best_streak.to_string()),
            ];
            for (i, (k, v)) in stats.iter().enumerate() {
                let x = px + 40.0 + i as f32 * 166.0;
                g.rrect(x, py + 200.0, 156.0, 66.0, 12.0, rgba(1.0, 1.0, 1.0, 0.05));
                g.text(&tr(k), x + 12.0, py + 224.0, 13.0, MUTED, F::Sans);
                g.text(v, x + 12.0, py + 254.0, 24.0, INK, F::Bold);
            }
            g.text(&trf("wall_of", &[&p.name]), px + 40.0, py + 306.0, 18.0, GOLD, F::Bold);
            for (i, w) in wall.iter().take(4).enumerate() {
                let y = py + 320.0 + i as f32 * 58.0;
                g.rrect(px + 40.0, y, pw - 80.0, 52.0, 10.0, rgba(1.0, 1.0, 1.0, 0.04));
                g.avatar(w.cos.avatar, px + 66.0, y + 26.0, 18.0, WHITE);
                g.text(&w.from, px + 94.0, y + 22.0, 14.0, name_color(w.cos.name_color), F::Bold);
                g.text(&g.ellipsize(&w.text, 15.0, F::Sans, pw - 260.0), px + 94.0, y + 42.0, 15.0, INK, F::Sans);
                g.text_r(&fmt_ago(now_secs().saturating_sub(w.time)), px + pw - 56.0, y + 32.0, 12.0, MUTED, F::Sans);
            }
            if wall.is_empty() {
                g.text_c(&tr("wall_empty"), W / 2.0, py + 400.0, 16.0, MUTED, F::Sans);
            }
            let iy = py + ph - 150.0;
            let s1 = text_input(g, ui, "wallin", px + 40.0, iy, pw - 290.0, 46.0, &mut self.on.wall_input, &tr("wall_ph"), MAX_CHAT);
            if s1 || button(g, ui, px + pw - 236.0, iy, 196.0, 46.0, &tr("btn_post"), Style::Primary, !self.on.wall_input.trim().is_empty()) {
                if !self.on.wall_input.trim().is_empty() {
                    actions.push(ClientMsg::PostWall { to: p.name.clone(), text: self.on.wall_input.trim().to_string() });
                    self.on.wall_input.clear();
                }
            }
            let iy2 = iy + 58.0;
            let s2 = text_input(g, ui, "mailin", px + 40.0, iy2, pw - 290.0, 46.0, &mut self.on.mail_input, &tr("mail_ph"), MAX_CHAT * 2);
            if s2 || button_icon(g, ui, px + pw - 236.0, iy2, 196.0, 46.0, &tr("btn_send_mail"), Some(Icon::Mail), Style::Secondary, !self.on.mail_input.trim().is_empty()) {
                if !self.on.mail_input.trim().is_empty() {
                    actions.push(ClientMsg::SendMail { to: p.name.clone(), text: self.on.mail_input.trim().to_string() });
                    self.on.mail_input.clear();
                    ui.sounds.push(Sfx::Message);
                }
            }
            if button_icon(g, ui, px + pw - 70.0, py + 20.0, 50.0, 46.0, "", Some(Icon::Close), Style::Ghost, true) || ui.esc {
                close = true;
            }
        }
        for a in actions {
            self.net_send(a);
        }
        if close {
            self.on.viewing = None;
        }
    }

    // ───────────────────────── ranking ─────────────────────────

    pub fn scr_ranking(&mut self) {
        self.topbar_simple(&tr("ranking"));
        let mut req = None;
        let mut connect = false;
        let mut view = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let (px, py, pw, ph) = (W / 2.0 - 560.0, 110.0, 1120.0, 760.0);
            g.panel(px, py, pw, ph, 24.0);
            if self.on.me.is_none() {
                g.icon(Icon::Globe, W / 2.0, py + 260.0, 90.0, alpha(MUTED, 0.4));
                g.text_c(&tr("need_online"), W / 2.0, py + 350.0, 19.0, MUTED, F::Sans);
                if button(g, ui, W / 2.0 - 150.0, py + 390.0, 300.0, 54.0, &tr("btn_connect"), Style::Primary, true) {
                    connect = true;
                }
            } else {
                let my_country = self.sf.profile.country.clone();
                let tabs = [tr("rank_world"), trf("rank_country", &[&country_name(&my_country)]), tr("rank_countries")];
                let tr_: Vec<&str> = tabs.iter().map(|s| s.as_str()).collect();
                if let Some(i) = segmented(g, ui, px + 30.0, py + 24.0, pw - 60.0, 48.0, &tr_, self.on.rank_tab) {
                    self.on.rank_tab = i;
                    req = Some(match i {
                        0 => RankScope::World,
                        1 => RankScope::Country(my_country.clone()),
                        _ => RankScope::Countries,
                    });
                }
                if self.on.ranking.is_none() && req.is_none() {
                    req = Some(RankScope::World);
                }
                if let Some((scope, rows, countries, me)) = &self.on.ranking {
                    let y0 = py + 96.0;
                    if matches!(scope, RankScope::Countries) {
                        for (i, c) in countries.iter().take(12).enumerate() {
                            let y = y0 + i as f32 * 52.0;
                            g.rrect(px + 30.0, y, pw - 60.0, 46.0, 10.0, rgba(1.0, 1.0, 1.0, if i % 2 == 0 { 0.05 } else { 0.02 }));
                            let medal = [GOLD, hex(0xc9d2dc), hex(0xc8834a)];
                            g.text_c(&c.pos.to_string(), px + 70.0, y + 23.0, 20.0, if i < 3 { medal[i] } else { INK }, F::Bold);
                            flag(g, &c.country, px + 110.0, y + 12.0, 34.0, 22.0);
                            g.text(&country_name(&c.country), px + 160.0, y + 30.0, 18.0, INK, F::Bold);
                            g.text(&trf("n_players", &[&c.players.to_string()]), px + 560.0, y + 30.0, 15.0, MUTED, F::Sans);
                            g.text_r(&c.rating.to_string(), px + pw - 60.0, y + 31.0, 20.0, GOLD, F::Bold);
                        }
                        if countries.is_empty() {
                            g.text_c(&tr("rank_empty"), W / 2.0, py + 380.0, 17.0, MUTED, F::Sans);
                        }
                    } else {
                        g.text(&tr("rk_player"), px + 150.0, y0 - 6.0, 13.0, MUTED, F::Bold);
                        g.text_r(&tr("rk_wins"), px + pw - 220.0, y0 - 6.0, 13.0, MUTED, F::Bold);
                        g.text_r(&tr("rating"), px + pw - 60.0, y0 - 6.0, 13.0, MUTED, F::Bold);
                        for (i, r) in rows.iter().take(11).enumerate() {
                            let y = y0 + i as f32 * 52.0;
                            let mine = me.as_ref().map(|m| m.name == r.name).unwrap_or(false);
                            g.rrect(px + 30.0, y, pw - 60.0, 46.0, 10.0, if mine { rgba(0.85, 0.65, 0.2, 0.2) } else { rgba(1.0, 1.0, 1.0, if i % 2 == 0 { 0.05 } else { 0.02 }) });
                            let medal = [GOLD, hex(0xc9d2dc), hex(0xc8834a)];
                            g.text_c(&r.pos.to_string(), px + 70.0, y + 23.0, 20.0, if i < 3 { medal[i] } else { INK }, F::Bold);
                            g.avatar(r.cos.avatar, px + 124.0, y + 23.0, 18.0, WHITE);
                            flag(g, &r.country, px + 152.0, y + 15.0, 24.0, 16.0);
                            g.text(&r.name, px + 186.0, y + 30.0, 18.0, name_color(r.cos.name_color), F::Bold);
                            g.text_r(&format!("{} / {}", r.wins, r.games), px + pw - 220.0, y + 30.0, 15.0, MUTED, F::Sans);
                            g.text_r(&r.rating.to_string(), px + pw - 60.0, y + 31.0, 20.0, GOLD, F::Bold);
                            if ui.hit(px + 30.0, y, pw - 60.0, 46.0) {
                                view = Some(r.name.clone());
                            }
                        }
                        if rows.is_empty() {
                            g.text_c(&tr("rank_empty"), W / 2.0, py + 380.0, 17.0, MUTED, F::Sans);
                        }
                        if let Some(m) = me {
                            let y = py + ph - 70.0;
                            g.rrect(px + 30.0, y, pw - 60.0, 50.0, 12.0, rgba(0.85, 0.65, 0.2, 0.25));
                            g.text(&trf("your_pos", &[&m.pos.to_string()]), px + 50.0, y + 32.0, 18.0, GOLD, F::Bold);
                            g.text_r(&m.rating.to_string(), px + pw - 60.0, y + 33.0, 20.0, GOLD, F::Bold);
                        }
                    }
                }
            }
        }
        if connect {
            self.screen = Screen::Connect;
        }
        if let Some(s) = req {
            self.net_send(ClientMsg::Ranking { scope: s });
        }
        if let Some(n) = view {
            self.net_send(ClientMsg::GetProfile { name: n });
        }
    }

    // ───────────────────────── sala de espera ─────────────────────────

    pub fn draw_waiting_room(&mut self, now: f64) {
        let felt = self.g.felt_tex(self.sf.profile.felt);
        let mut actions = vec![];
        let mut leave = false;
        {
            let g = &self.g;
            self.ui.input_layer = 0;
            self.ui.layer = 0;
            let ui = &mut self.ui;
            draw_texture_ex(&felt, g.tx(0.0), g.ty(0.0), WHITE, DrawTextureParams { dest_size: Some(vec2(W * g.s, H * g.s)), ..Default::default() });
            g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.45));
            let Some((id, my_seat, cfg, seats)) = &self.on.table else { return };
            let (pw, ph) = (900.0, 600.0);
            let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
            g.panel(px, py, pw, ph, 24.0);
            g.text_shadow_c(&trf("table_n", &[&id.to_string()]), W / 2.0, py + 50.0, 32.0, GOLD, F::Serif);
            g.text_c(&trf("table_cfg", &[&cfg.players.to_string(), &cfg.target.to_string()]), W / 2.0, py + 88.0, 17.0, MUTED, F::Sans);
            let n = seats.len();
            let sw = (pw - 80.0) / n as f32;
            for (i, s) in seats.iter().enumerate() {
                let x = px + 40.0 + i as f32 * sw + sw / 2.0;
                let y = py + 230.0;
                let team = escova15::rules::team_of(i);
                g.rrect(x - sw / 2.0 + 8.0, y - 100.0, sw - 16.0, 250.0, 18.0, if team == escova15::rules::team_of(*my_seat) { rgba(0.2, 0.5, 0.3, 0.2) } else { rgba(0.5, 0.2, 0.2, 0.2) });
                match s {
                    Some(si) => {
                        g.avatar(si.cos.avatar, x, y - 10.0, 52.0, if i == *my_seat { GOLD } else { WHITE });
                        g.text_c(&g.ellipsize(&si.name, 18.0, F::Bold, sw - 30.0), x, y + 70.0, 18.0, name_color(si.cos.name_color), F::Bold);
                        g.text_c(&if si.bot { "BOT".to_string() } else { trf("rating_n", &[&si.rating.to_string()]) }, x, y + 98.0, 14.0, MUTED, F::Sans);
                        flag(g, &si.country, x - 14.0, y + 112.0, 28.0, 18.0);
                    }
                    None => {
                        let a = 0.4 + 0.3 * (now as f32 * 3.0 + i as f32).sin();
                        g.circle_line(x, y - 10.0, 52.0, 2.0, alpha(INK, a));
                        g.text_c("?", x, y - 10.0, 40.0, alpha(INK, a), F::Bold);
                        g.text_c(&tr("waiting"), x, y + 70.0, 16.0, alpha(INK, a), F::Sans);
                    }
                }
            }
            if n == 4 {
                g.text_c(&tr("teams_note"), W / 2.0, py + 420.0, 15.0, MUTED, F::Sans);
            }
            g.text_c(&tr("waiting_desc"), W / 2.0, py + 450.0, 16.0, INK, F::Sans);
            let free = seats.iter().any(|s| s.is_none());
            if free && button_icon(g, ui, px + 40.0, py + ph - 90.0, 300.0, 58.0, &tr("btn_add_bot"), Some(Icon::Robot), Style::Secondary, true) {
                actions.push(ClientMsg::AddBot);
            }
            if button(g, ui, px + pw - 340.0, py + ph - 90.0, 300.0, 58.0, &tr("btn_leave_table"), Style::Danger, true) || ui.esc {
                leave = true;
            }
        }
        for a in actions {
            self.net_send(a);
        }
        if leave {
            self.net_send(ClientMsg::LeaveTable);
            self.on.table = None;
            self.screen = Screen::Lobby;
        }
    }
}
