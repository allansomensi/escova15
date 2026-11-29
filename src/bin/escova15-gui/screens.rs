//! Telas de menu (offline): início, partida rápida, arenas, torneios, perfil,
//! loja, conquistas, missões, caixa de entrada, mural, configurações, regras.

use escova15::ai::Level;
use escova15::card::Card;
use escova15::card::Suit;
use escova15::protocol::*;
use macroquad::prelude::*;

use crate::app::*;
use crate::audio::Sfx;
use crate::content::*;
use crate::gfx::*;
use crate::gfx::{GOLD, GREEN, RED};
use crate::i18n::{country_name, rules_text, tr, trf};
use crate::save::*;
use crate::widgets::*;

impl App {
    pub fn menu_frame(&mut self, now: f64, _dt: f32) {
        self.draw_bg(now);
        let modal = self.country_open || self.confirm_reset || self.on.viewing.is_some() || self.on.create_open;
        self.ui.input_layer = if modal { 1 } else { 0 };
        self.ui.layer = 0;
        match self.screen {
            Screen::Welcome => self.scr_welcome(),
            Screen::Home => self.scr_home(now),
            Screen::Quick => self.scr_quick(),
            Screen::Arenas => self.scr_arenas(),
            Screen::Tournaments => self.scr_tournaments(),
            Screen::Bracket => self.scr_bracket(),
            Screen::Profile => self.scr_profile(),
            Screen::Shop => self.scr_shop(now),
            Screen::Achievements => self.scr_achievements(),
            Screen::Missions => self.scr_missions(),
            Screen::Inbox => self.scr_inbox(),
            Screen::Mural => self.scr_mural(),
            Screen::Ranking => self.scr_ranking(),
            Screen::Connect => self.scr_connect(),
            Screen::Lobby => self.scr_lobby(now),
            Screen::Settings => self.scr_settings(),
            Screen::Rules => self.scr_rules(),
            Screen::Game | Screen::OnlineTable => {}
        }
        self.ui.layer = 1;
        if self.country_open {
            self.modal_country();
        }
        if self.on.viewing.is_some() {
            self.modal_player();
        }
        if self.on.create_open {
            self.modal_create_table();
        }
        if self.ui.esc && !modal && !matches!(self.screen, Screen::Home | Screen::Welcome) {
            self.back();
        }
    }

    fn draw_bg(&mut self, now: f64) {
        let felt = self.g.felt_tex(self.sf.profile.felt);
        let g = &self.g;
        draw_texture_ex(&felt, g.tx(0.0), g.ty(0.0), WHITE, DrawTextureParams { dest_size: Some(vec2(W * g.s, H * g.s)), ..Default::default() });
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.35));
        if g.quality > Quality::Baixa {
            for (i, (id, x, y, r, s)) in self.bg_cards.iter().enumerate() {
                let t = now as f32 * 0.04 + i as f32;
                let card = Card::new((id % 10 + 1) as u8, Suit::ALL[(*id / 10) as usize % 4]);
                let yy = (y + t * 18.0) % (H + 200.0) - 100.0;
                g.card(Some(card), *x + (t * 0.7).sin() * 20.0, yy, *s * 0.8, *r + t * 0.1, 1.0, 0, None, 0.0);
            }
            g.rect(0.0, 0.0, W, H, rgba(0.02, 0.03, 0.03, 0.55));
        }
        // vinheta
        g.rect_grad_h(0.0, 0.0, 260.0, H, rgba(0.0, 0.0, 0.0, 0.5), rgba(0.0, 0.0, 0.0, 0.0));
        g.rect_grad_h(W - 260.0, 0.0, 260.0, H, rgba(0.0, 0.0, 0.0, 0.0), rgba(0.0, 0.0, 0.0, 0.5));
    }

    /// Barra superior com voltar, título, moedas, caixa de entrada e configurações.
    fn topbar(&mut self, title: &str) -> bool {
        let g = &self.g;
        let ui = &mut self.ui;
        g.rect_grad_h(0.0, 0.0, W, 84.0, rgba(0.0, 0.0, 0.0, 0.7), rgba(0.0, 0.0, 0.0, 0.5));
        g.rect(0.0, 84.0, W, 1.5, alpha(GOLD, 0.35));
        let mut back = false;
        if !title.is_empty() {
            if button_icon(g, ui, 24.0, 18.0, 56.0, 48.0, "", Some(Icon::Back), Style::Secondary, true) {
                back = true;
            }
            g.text_shadow_c(title, W / 2.0, 42.0, 32.0, GOLD, F::Serif);
        }
        coins_badge(g, W - 380.0, 23.0, self.sf.profile.coins);
        let unread = self.sf.profile.unread() + self.on.inbox.iter().filter(|m| !self.sf.profile.claimed_server_mail.contains(&m.id)).count();
        let mut go = None;
        if button_icon(g, ui, W - 190.0, 18.0, 74.0, 48.0, "", Some(Icon::Mail), Style::Secondary, true) {
            go = Some(Screen::Inbox);
        }
        if unread > 0 {
            g.circle(W - 122.0, 22.0, 12.0, RED);
            g.text_c(&unread.min(99).to_string(), W - 122.0, 22.0, 13.0, WHITE, F::Bold);
        }
        if button_icon(g, ui, W - 100.0, 18.0, 74.0, 48.0, "", Some(Icon::Gear), Style::Secondary, true) {
            go = Some(Screen::Settings);
        }
        if let Some(s) = go {
            self.go(s);
        }
        if back {
            self.back();
        }
        back
    }

    // ───────────────────────── boas-vindas ─────────────────────────

    fn scr_welcome(&mut self) {
        let mut start = false;
        let mut lang = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            g.text_shadow_c("ESCOVA 15", W / 2.0, 150.0, 96.0, GOLD, F::Serif);
            g.text_c(&tr("tagline"), W / 2.0, 215.0, 22.0, INK, F::Sans);
            let (px, py, pw, ph) = (W / 2.0 - 330.0, 270.0, 660.0, 520.0);
            g.panel(px, py, pw, ph, 24.0);
            g.text_c(&tr("welcome_title"), W / 2.0, py + 48.0, 26.0, INK, F::Bold);
            g.text(&tr("language"), px + 50.0, py + 110.0, 18.0, MUTED, F::Bold);
            let cur = match self.sf.settings.lang {
                Lang::Pt => 0,
                Lang::Es => 1,
                Lang::En => 2,
            };
            if let Some(i) = segmented(g, ui, px + 220.0, py + 84.0, 390.0, 44.0, &["Português", "Español", "English"], cur) {
                lang = Some(i);
            }
            g.text(&tr("your_name"), px + 50.0, py + 180.0, 18.0, MUTED, F::Bold);
            text_input(g, ui, "wname", px + 220.0, py + 152.0, 390.0, 46.0, &mut self.name_edit, &tr("name_ph"), 16);
            g.text(&tr("country"), px + 50.0, py + 250.0, 18.0, MUTED, F::Bold);
            let cn = country_name(&self.sf.profile.country);
            if button(g, ui, px + 220.0, py + 222.0, 390.0, 46.0, &cn, Style::Secondary, true) {
                self.country_open = true;
            }
            flag(g, &self.sf.profile.country, px + 236.0, py + 236.0, 28.0, 18.0);
            g.text(&tr("avatar"), px + 50.0, py + 320.0, 18.0, MUTED, F::Bold);
            for (k, id) in [2u32, 0, 4, 12, 13, 14, 16, 17].iter().enumerate() {
                let x = px + 250.0 + k as f32 * 46.0;
                let y = py + 314.0;
                let sel = self.sf.profile.avatar == *id;
                g.avatar(*id, x, y, 20.0, if sel { GOLD } else { rgba(1.0, 1.0, 1.0, 0.2) });
                if ui.hit(x - 22.0, y - 22.0, 44.0, 44.0) {
                    self.sf.profile.avatar = *id;
                    ui.sounds.push(Sfx::Select);
                }
            }
            let ok = !self.name_edit.trim().is_empty();
            if button(g, ui, W / 2.0 - 160.0, py + ph - 100.0, 320.0, 62.0, &tr("btn_start"), Style::Primary, ok) || (ui.enter && ok) {
                start = true;
            }
        }
        if let Some(i) = lang {
            self.sf.settings.lang = [Lang::Pt, Lang::Es, Lang::En][i];
            self.apply_settings();
        }
        if start {
            self.sf.profile.name = self.name_edit.trim().to_string();
            self.sf.settings.first_run = false;
            self.sf.profile.feed("feed_joined", vec![]);
            self.save_now();
            self.screen = Screen::Home;
        }
    }

    // ───────────────────────── início ─────────────────────────

    fn scr_home(&mut self, now: f64) {
        self.topbar("");
        let claim_a = self.claimable_achievements() as u32;
        let claim_m = self.claimable_missions() as u32;
        let mut go = None;
        let mut quit = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            // perfil no canto
            let p = &self.sf.profile;
            g.avatar(p.avatar, 62.0, 42.0, 30.0, GOLD);
            g.text(&g.ellipsize(&p.name, 22.0, F::Bold, 260.0), 104.0, 36.0, 22.0, name_color(p.name_color), F::Bold);
            let (lvl, cur, need) = level_for_xp(p.xp);
            g.text(&trf("level_n", &[&lvl.to_string()]), 104.0, 62.0, 14.0, MUTED, F::Bold);
            progress(g, 170.0, 52.0, 160.0, 10.0, cur as f32 / need as f32, hex(0x8fd0ff), hex(0x3f7fd0));
            if ui.hit(20.0, 6.0, 330.0, 72.0) {
                go = Some(Screen::Profile);
            }
            // logo
            let bob = (now as f32 * 1.2).sin() * 4.0;
            for (k, (r, s)) in [(1u8, Suit::Espadas), (9, Suit::Copas), (7, Suit::Ouros), (10, Suit::Paus), (8, Suit::Ouros)].iter().enumerate() {
                let off = k as f32 - 2.0;
                g.card(Some(Card::new(*r, *s)), W / 2.0 + off * 70.0, 196.0 + off.abs() * 10.0 + bob * (k as f32 * 0.3).cos(), 0.78, off * 0.12, 1.0, 0, if *r == 7 { Some(GOLD) } else { None }, 0.3);
            }
            g.text_shadow_c("ESCOVA 15", W / 2.0, 312.0, 84.0, GOLD, F::Serif);
            // blocos principais
            let row1 = [
                ("mode_quick", "mode_quick_sub", Icon::Play, hex(0x2f9e57), Screen::Quick),
                ("mode_online", "mode_online_sub", Icon::Wifi, hex(0x2f6fd0), Screen::Connect),
                ("mode_tourn", "mode_tourn_sub", Icon::Bracket, hex(0xc99a2e), Screen::Tournaments),
                ("mode_arenas", "mode_arenas_sub", Icon::Arena, hex(0xc0433a), Screen::Arenas),
            ];
            let (w1, gap) = (330.0, 20.0);
            let x0 = W / 2.0 - (4.0 * w1 + 3.0 * gap) / 2.0;
            for (i, (t, s, ic, col, scr)) in row1.iter().enumerate() {
                if tile(g, ui, x0 + i as f32 * (w1 + gap), 370.0, w1, 230.0, &tr(t), &tr(s), *ic, *col, 0) {
                    go = Some(*scr);
                }
            }
            let row2 = [
                ("missions", Icon::Target, hex(0x7d55c7), Screen::Missions, claim_m),
                ("achievements", Icon::Trophy, hex(0xc99a2e), Screen::Achievements, claim_a),
                ("shop", Icon::Cart, hex(0x2aa198), Screen::Shop, 0),
                ("ranking", Icon::Globe, hex(0x2f6fd0), Screen::Ranking, 0),
                ("mural", Icon::Board, hex(0xb85c2e), Screen::Mural, 0),
                ("profile", Icon::User, hex(0x5b6b7a), Screen::Profile, 0),
            ];
            let w2 = (4.0 * w1 + 3.0 * gap - 5.0 * 18.0) / 6.0;
            for (i, (t, ic, col, scr, badge)) in row2.iter().enumerate() {
                if tile(g, ui, x0 + i as f32 * (w2 + 18.0), 625.0, w2, 160.0, &tr(t), "", *ic, *col, *badge) {
                    go = Some(*scr);
                }
            }
            if button(g, ui, 24.0, H - 70.0, 150.0, 48.0, &tr("btn_rules"), Style::Ghost, true) {
                go = Some(Screen::Rules);
            }
            if button(g, ui, W - 174.0, H - 70.0, 150.0, 48.0, &tr("btn_exit"), Style::Ghost, true) {
                quit = true;
            }
            g.text_c(&tr("footer"), W / 2.0, H - 30.0, 13.0, alpha(MUTED, 0.6), F::Sans);
        }
        if let Some(s) = go {
            self.go(s);
        }
        if quit {
            self.save_now();
            self.quit = true;
        }
    }

    // ───────────────────────── partida rápida ─────────────────────────

    fn scr_quick(&mut self) {
        self.topbar(&tr("mode_quick"));
        let mut start = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let (px, py, pw, ph) = (W / 2.0 - 420.0, 130.0, 840.0, 680.0);
            g.panel(px, py, pw, ph, 24.0);
            let lx = px + 50.0;
            let cx = px + 300.0;
            let cw = pw - 350.0;
            let mut y = py + 40.0;
            let row = |y: f32, k: &str| g.text_fit(&tr(k), lx, y + 30.0, 19.0, 235.0, INK, F::Bold);
            row(y, "players");
            if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &[&tr("p2"), &tr("p4")], if self.quick.players == 2 { 0 } else { 1 }) {
                self.quick.players = if i == 0 { 2 } else { 4 };
            }
            y += 76.0;
            row(y, "difficulty");
            let lv = [Level::Facil, Level::Medio, Level::Dificil, Level::Mestre];
            let names: Vec<String> = lv.iter().map(|l| tr(level_key(*l))).collect();
            let nref: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &nref, lv.iter().position(|l| *l == self.quick.level).unwrap_or(1)) {
                self.quick.level = lv[i];
            }
            y += 76.0;
            row(y, "target");
            let ts = [11u32, 15, 21, 31];
            if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &["11", "15", "21", "31"], ts.iter().position(|t| *t == self.quick.target).unwrap_or(2)) {
                self.quick.target = ts[i];
            }
            y += 76.0;
            row(y, "hand_size");
            if self.quick.players == 4 {
                let hs = [3usize, 9, 10];
                if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &[&tr("hand3"), &tr("hand9"), &tr("hand10")], hs.iter().position(|h| *h == self.quick.hand).unwrap_or(0)) {
                    self.quick.hand = hs[i];
                }
            } else {
                g.text(&tr("hand_only4"), cx + 10.0, y + 30.0, 16.0, MUTED, F::Sans);
            }
            y += 76.0;
            row(y, "turn_timer");
            let tt = [0u32, 20, 40];
            if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &[&tr("off"), "20 s", "40 s"], tt.iter().position(|t| *t == self.quick.timer).unwrap_or(0)) {
                self.quick.timer = tt[i];
            }
            y += 76.0;
            row(y, "setes_point");
            if let Some(i) = segmented(g, ui, cx, y, cw, 46.0, &[&tr("yes"), &tr("no")], if self.sf.settings.setes { 0 } else { 1 }) {
                self.sf.settings.setes = i == 0;
                self.dirty = true;
            }
            y += 80.0;
            let (cw2, cl2) = match self.quick.level {
                Level::Facil => (40, 15),
                Level::Medio => (80, 25),
                Level::Dificil => (140, 40),
                Level::Mestre => (220, 60),
            };
            g.text_c(&trf("quick_rewards", &[&cw2.to_string(), &cl2.to_string()]), W / 2.0, y, 16.0, MUTED, F::Sans);
            if self.quick.players == 4 {
                g.text_c(&tr("partner_note"), W / 2.0, y + 26.0, 15.0, MUTED, F::Sans);
            }
            if button_icon(g, ui, W / 2.0 - 170.0, py + ph - 92.0, 340.0, 64.0, &tr("btn_play"), Some(Icon::Play), Style::Primary, true) || ui.enter {
                start = true;
            }
        }
        if start {
            self.sf.settings.offline_timer = self.quick.timer;
            self.start_quick();
        }
    }

    // ───────────────────────── arenas ─────────────────────────

    fn scr_arenas(&mut self) {
        self.topbar(&tr("mode_arenas"));
        let felts: Vec<Texture2D> = ARENAS.iter().map(|a| self.g.felt_tex(a.felt)).collect();
        let mut play = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let lvl = self.sf.profile.level();
            let (cw, chh) = (460.0, 330.0);
            let x0 = W / 2.0 - (3.0 * cw + 2.0 * 24.0) / 2.0;
            for (i, a) in ARENAS.iter().enumerate() {
                let x = x0 + (i % 3) as f32 * (cw + 24.0);
                let y = 120.0 + (i / 3) as f32 * (chh + 24.0);
                let locked = lvl < a.level;
                g.shadow(x, y, cw, chh, 20.0, 1.0);
                g.rrect(x, y, cw, chh, 20.0, hex(0x101214));
                draw_texture_ex(&felts[i], g.tx(x + 6.0), g.ty(y + 6.0), WHITE, DrawTextureParams { dest_size: Some(vec2((cw - 12.0) * g.s, 150.0 * g.s)), ..Default::default() });
                g.rect_grad_h(x + 6.0, y + 120.0, cw - 12.0, 36.0, rgba(0.0, 0.0, 0.0, 0.6), rgba(0.0, 0.0, 0.0, 0.1));
                g.text(&tr(a.key), x + 22.0, y + 146.0, 24.0, GOLD, F::Serif);
                g.avatar(a.avatar, x + cw - 70.0, y + 84.0, 46.0, if self.sf.profile.arenas_won.contains(&(i as u32)) { GOLD } else { WHITE });
                g.text(&format!("{} · {}", a.boss, tr(level_key(a.bot))), x + 22.0, y + 190.0, 17.0, INK, F::Bold);
                g.text(&trf("arena_info", &[&a.target.to_string()]), x + 22.0, y + 216.0, 15.0, MUTED, F::Sans);
                g.icon(Icon::Coin, x + 34.0, y + 246.0, 22.0, WHITE);
                g.text(&trf("entry_prize", &[&fmt_num(a.entry as u64), &fmt_num(a.prize as u64)]), x + 52.0, y + 252.0, 16.0, INK, F::Bold);
                if self.sf.profile.arenas_won.contains(&(i as u32)) {
                    g.icon(Icon::Crown, x + cw - 40.0, y + 36.0, 34.0, GOLD);
                }
                if locked {
                    g.rrect(x, y, cw, chh, 20.0, rgba(0.02, 0.02, 0.03, 0.6));
                    g.rrect(x + 22.0, y + chh - 62.0, cw - 44.0, 46.0, 12.0, rgba(0.0, 0.0, 0.0, 0.75));
                    g.rrect_line(x + 22.0, y + chh - 62.0, cw - 44.0, 46.0, 12.0, 1.0, rgba(1.0, 1.0, 1.0, 0.15));
                    let t = trf("need_level", &[&a.level.to_string()]);
                    let tw = g.tw(&t, 17.0, F::Bold);
                    g.icon(Icon::Lock, x + cw / 2.0 - tw / 2.0 - 16.0, y + chh - 39.0, 22.0, INK);
                    g.text(&t, x + cw / 2.0 - tw / 2.0 + 6.0, y + chh - 33.0, 17.0, INK, F::Bold);
                } else if button(g, ui, x + 22.0, y + chh - 62.0, cw - 44.0, 46.0, &tr("btn_challenge"), Style::Primary, true) {
                    play = Some(i);
                }
            }
        }
        if let Some(i) = play {
            self.start_arena(i);
        }
    }

    // ───────────────────────── torneios ─────────────────────────

    fn scr_tournaments(&mut self) {
        self.topbar(&tr("mode_tourn"));
        let mut play = None;
        let mut resume = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let lvl = self.sf.profile.level();
            let (cw, chh) = (340.0, 560.0);
            let x0 = W / 2.0 - (4.0 * cw + 3.0 * 24.0) / 2.0;
            for (i, t) in TOURNAMENTS.iter().enumerate() {
                let x = x0 + i as f32 * (cw + 24.0);
                let y = 130.0;
                let c = hex(t.color);
                g.shadow(x, y, cw, chh, 22.0, 1.0);
                g.rrect_grad(x, y, cw, chh, 22.0, mix(c, hex(0x101214), 0.7), hex(0x0b0c0e));
                g.rrect_line(x, y, cw, chh, 22.0, 1.5, alpha(c, 0.7));
                g.circle(x + cw / 2.0, y + 110.0, 70.0, alpha(c, 0.15));
                g.icon(Icon::Trophy, x + cw / 2.0, y + 110.0, 96.0, c);
                g.text_shadow_c(&tr(t.key), x + cw / 2.0, y + 220.0, 30.0, c, F::Serif);
                let mut yy = y + 270.0;
                for (k, v) in [
                    ("t_entry", fmt_num(t.entry as u64)),
                    ("t_first", fmt_num(t.prize1 as u64)),
                    ("t_second", fmt_num(t.prize2 as u64)),
                    ("target", t.target.to_string()),
                    ("difficulty", format!("{} / {}", tr(level_key(t.bots[0])), tr(level_key(t.bots[1])))),
                ] {
                    g.text(&tr(k), x + 26.0, yy, 16.0, MUTED, F::Sans);
                    g.text_r(&v, x + cw - 26.0, yy, 16.0, INK, F::Bold);
                    yy += 34.0;
                }
                g.text_c(&tr("t_format"), x + cw / 2.0, yy + 10.0, 14.0, MUTED, F::Sans);
                if lvl < t.level {
                    g.icon(Icon::Lock, x + cw / 2.0, y + chh - 70.0, 30.0, MUTED);
                    g.text_c(&trf("need_level", &[&t.level.to_string()]), x + cw / 2.0, y + chh - 36.0, 16.0, MUTED, F::Bold);
                } else if button(g, ui, x + 24.0, y + chh - 82.0, cw - 48.0, 54.0, &tr("btn_join"), Style::Primary, true) {
                    play = Some(i);
                }
            }
            if self.tourn.as_ref().map(|t| !t.finished).unwrap_or(false) && button(g, ui, W / 2.0 - 180.0, H - 80.0, 360.0, 54.0, &tr("btn_resume_tourn"), Style::Green, true) {
                resume = true;
            }
        }
        if let Some(i) = play {
            self.start_tournament(i);
        }
        if resume {
            self.go(Screen::Bracket);
        }
    }

    fn scr_bracket(&mut self) {
        let title = self.tourn.as_ref().map(|t| tr(TOURNAMENTS[t.tier].key)).unwrap_or_default();
        self.topbar(&title);
        let mut play = false;
        let mut done = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let Some(ts) = &self.tourn else { return };
            let cols = [130.0, 470.0, 810.0, 1150.0];
            let stage_keys = ["t_quarter", "t_semi", "t_final", "t_champion"];
            for (r, alive) in ts.rounds.iter().enumerate() {
                let n = alive.len();
                let x = cols[r.min(3)];
                g.text_c(&tr(stage_keys[r.min(3)]), x + 140.0, 130.0, 18.0, GOLD, F::Bold);
                let span = 680.0 / n as f32;
                for (k, &e) in alive.iter().enumerate() {
                    let y = 160.0 + span * (k as f32 + 0.5) - 32.0;
                    let ent = &ts.entrants[e];
                    let me = e == 0;
                    let lost = ts.rounds.get(r + 1).map(|nx| !nx.contains(&e)).unwrap_or(false);
                    g.rrect(x, y, 280.0, 64.0, 14.0, if me { rgba(0.2, 0.35, 0.22, 0.95) } else { rgba(0.0, 0.0, 0.0, 0.6) });
                    g.rrect_line(x, y, 280.0, 64.0, 14.0, 1.2, if me { GOLD } else { rgba(1.0, 1.0, 1.0, 0.1) });
                    g.avatar(ent.avatar, x + 34.0, y + 32.0, 22.0, if me { GOLD } else { WHITE });
                    let nm = g.ellipsize(&ent.name, 17.0, F::Bold, 150.0);
                    g.text(&nm, x + 66.0, y + 30.0, 17.0, if lost { MUTED } else { INK }, F::Bold);
                    let sub = ent.level.map(|l| tr(level_key(l))).unwrap_or_else(|| tr("you"));
                    g.text(&sub, x + 66.0, y + 50.0, 13.0, MUTED, F::Sans);
                    if let Some(sc) = ts.scores.get(r) {
                        let pair = sc[k / 2];
                        let mine = if k % 2 == 0 { pair.0 } else { pair.1 };
                        g.text_r(&mine.to_string(), x + 266.0, y + 40.0, 24.0, if lost { MUTED } else { GOLD }, F::Serif);
                    }
                    if r + 1 < ts.rounds.len() || n == 1 {
                        // linha para a próxima fase
                        if !lost && n > 1 {
                            g.line(vec2(x + 280.0, y + 32.0), vec2(cols[(r + 1).min(3)], y + 32.0 + 0.0), 2.0, alpha(GOLD, 0.35));
                        }
                    }
                    if n == 1 {
                        g.icon(Icon::Crown, x + 140.0, y - 30.0, 40.0, GOLD);
                    }
                }
            }
            let t = &TOURNAMENTS[ts.tier];
            if ts.finished {
                let msg = match ts.my_place {
                    1 => trf("tourn_won_msg", &[&fmt_num(t.prize1 as u64)]),
                    2 => trf("tourn_second_msg", &[&fmt_num(t.prize2 as u64)]),
                    _ => tr("tourn_out_msg"),
                };
                g.text_c(&msg, W / 2.0, H - 110.0, 22.0, if ts.my_place <= 2 { GOLD } else { INK }, F::Bold);
                if button(g, ui, W / 2.0 - 160.0, H - 84.0, 320.0, 56.0, &tr("btn_finish"), Style::Primary, true) {
                    done = true;
                }
            } else if button_icon(g, ui, W / 2.0 - 190.0, H - 84.0, 380.0, 58.0, &tr("btn_next_match"), Some(Icon::Play), Style::Primary, true) {
                play = true;
            }
        }
        if play {
            self.tournament_next_match();
        }
        if done {
            self.tourn = None;
            self.screen = Screen::Tournaments;
            self.back_stack.retain(|s| *s != Screen::Bracket);
        }
    }

    // ───────────────────────── perfil ─────────────────────────

    fn scr_profile(&mut self) {
        self.topbar(&tr("profile"));
        let mut save_name = false;
        let mut set_avatar = None;
        let mut go_shop = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let p = &self.sf.profile;
            let (px, py) = (60.0, 120.0);
            g.panel(px, py, 480.0, 720.0, 24.0);
            g.avatar(p.avatar, px + 240.0, py + 120.0, 84.0, GOLD);
            g.text_shadow_c(&p.name, px + 240.0, py + 240.0, 30.0, name_color(p.name_color), F::Bold);
            flag(g, &p.country, px + 240.0 - 60.0, py + 268.0, 30.0, 20.0);
            g.text(&country_name(&p.country), px + 240.0 - 22.0, py + 284.0, 16.0, MUTED, F::Sans);
            let (lvl, cur, need) = level_for_xp(p.xp);
            g.text_c(&trf("level_n", &[&lvl.to_string()]), px + 240.0, py + 330.0, 22.0, hex(0x8fd0ff), F::Bold);
            progress(g, px + 60.0, py + 350.0, 360.0, 14.0, cur as f32 / need as f32, hex(0x8fd0ff), hex(0x3f7fd0));
            g.text_c(&format!("{} / {} XP", cur, need), px + 240.0, py + 384.0, 14.0, MUTED, F::Sans);
            if let Some(me) = &self.on.me {
                g.text_c(&trf("online_rating", &[&me.rating.to_string()]), px + 240.0, py + 414.0, 17.0, GOLD, F::Bold);
            }
            g.text(&tr("edit_name"), px + 40.0, py + 470.0, 16.0, MUTED, F::Bold);
            text_input(g, ui, "pname", px + 40.0, py + 482.0, 290.0, 46.0, &mut self.name_edit, &tr("name_ph"), 16);
            if button(g, ui, px + 340.0, py + 482.0, 100.0, 46.0, &tr("btn_save"), Style::Primary, !self.name_edit.trim().is_empty() && self.name_edit.trim() != p.name) {
                save_name = true;
            }
            if button(g, ui, px + 40.0, py + 548.0, 400.0, 46.0, &tr("change_country"), Style::Secondary, true) {
                self.country_open = true;
            }
            // estatísticas
            let s = &p.stats;
            let (sx, sy) = (580.0, 120.0);
            g.panel(sx, sy, 960.0, 330.0, 24.0);
            g.text(&tr("stats"), sx + 30.0, sy + 44.0, 22.0, GOLD, F::Bold);
            let wr = if s.games > 0 { s.wins * 100 / s.games } else { 0 };
            let items = [
                ("st_games", s.games.to_string()),
                ("st_wins", s.wins.to_string()),
                ("st_winrate", format!("{}%", wr)),
                ("st_escovas", s.escovas.to_string()),
                ("st_belos", s.belos.to_string()),
                ("st_best_streak", s.best_streak.to_string()),
                ("st_tourn", s.tournaments_won.to_string()),
                ("st_arenas", format!("{}/6", p.arenas_won.len())),
                ("st_online", format!("{} / {}", s.online_wins, s.online_games)),
                ("st_max_round", s.max_escovas_round.to_string()),
                ("st_coins", fmt_num(s.coins_earned)),
                ("st_achievements", format!("{}/{}", p.achievements.len(), ACHIEVEMENTS.len())),
            ];
            for (i, (k, v)) in items.iter().enumerate() {
                let x = sx + 30.0 + (i % 4) as f32 * 232.0;
                let y = sy + 70.0 + (i / 4) as f32 * 82.0;
                g.rrect(x, y, 218.0, 70.0, 12.0, rgba(1.0, 1.0, 1.0, 0.04));
                g.text(&tr(k), x + 14.0, y + 24.0, 14.0, MUTED, F::Sans);
                g.text(v, x + 14.0, y + 56.0, 26.0, INK, F::Bold);
            }
            // avatares
            let (ax, ay) = (580.0, 470.0);
            g.panel(ax, ay, 960.0, 370.0, 24.0);
            g.text(&tr("avatars"), ax + 30.0, ay + 44.0, 22.0, GOLD, F::Bold);
            for id in 0..AVATAR_COUNT {
                let x = ax + 70.0 + (id % 12) as f32 * 76.0;
                let y = ay + 104.0 + (id / 12) as f32 * 86.0;
                let owned = p.owns("avatar", id);
                let sel = p.avatar == id;
                g.avatar(id, x, y, 32.0, if sel { GOLD } else if owned { rgba(1.0, 1.0, 1.0, 0.3) } else { rgba(0.3, 0.3, 0.3, 1.0) });
                if !owned {
                    g.circle(x, y, 32.0, rgba(0.0, 0.0, 0.0, 0.55));
                    g.icon(Icon::Lock, x, y, 22.0, INK);
                }
                if ui.hit(x - 34.0, y - 34.0, 68.0, 68.0) {
                    if owned {
                        set_avatar = Some(id);
                    } else {
                        go_shop = true;
                    }
                }
            }
            g.text_c(&tr("avatar_hint"), ax + 480.0, ay + 345.0, 14.0, MUTED, F::Sans);
        }
        if save_name {
            self.sf.profile.name = self.name_edit.trim().to_string();
            self.dirty = true;
            self.audio.play(Sfx::Coin);
        }
        if let Some(id) = set_avatar {
            self.sf.profile.avatar = id;
            self.dirty = true;
            self.audio.play(Sfx::Select);
            self.sync_profile();
        }
        if go_shop {
            self.shop_cat = 2;
            self.go(Screen::Shop);
        }
    }

    pub fn sync_profile(&self) {
        let cos = self.cosmetics();
        self.net_send(ClientMsg::UpdateProfile { country: self.sf.profile.country.clone(), cos });
    }

    fn modal_country(&mut self) {
        let g = &self.g;
        let ui = &mut self.ui;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
        let (pw, ph) = (1100.0, 640.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.panel(px, py, pw, ph, 22.0);
        g.text_shadow_c(&tr("country"), W / 2.0, py + 42.0, 28.0, GOLD, F::Serif);
        let mut pick = None;
        for (i, c) in COUNTRIES.iter().enumerate() {
            let x = px + 30.0 + (i % 5) as f32 * 210.0;
            let y = py + 80.0 + (i / 5) as f32 * 76.0;
            let sel = self.sf.profile.country == c.0;
            let hov = ui.inside(x, y, 200.0, 64.0);
            g.rrect(x, y, 200.0, 64.0, 12.0, if sel { rgba(0.85, 0.65, 0.2, 0.3) } else if hov { rgba(1.0, 1.0, 1.0, 0.1) } else { rgba(1.0, 1.0, 1.0, 0.04) });
            flag(g, c.0, x + 14.0, y + 21.0, 34.0, 22.0);
            let nm = g.ellipsize(&country_name(c.0), 15.0, F::Bold, 130.0);
            g.text(&nm, x + 58.0, y + 38.0, 15.0, INK, F::Bold);
            if ui.hit(x, y, 200.0, 64.0) {
                pick = Some(c.0);
            }
        }
        if let Some(c) = pick {
            self.sf.profile.country = c.to_string();
            self.country_open = false;
            self.dirty = true;
            ui.sounds.push(Sfx::Select);
            self.sync_profile();
        }
        if self.ui.esc {
            self.country_open = false;
        }
    }

    // ───────────────────────── loja ─────────────────────────

    fn scr_shop(&mut self, now: f64) {
        self.topbar(&tr("shop"));
        let felts: Vec<(u32, Texture2D)> = items_of(Cat::Felt).iter().map(|i| (i.id, self.g.felt_tex(i.id))).collect();
        let mut action: Option<(Cat, u32, u32, bool)> = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let cats: Vec<String> = Cat::ALL.iter().map(|c| tr(c.title())).collect();
            let cref: Vec<&str> = cats.iter().map(|s| s.as_str()).collect();
            if let Some(i) = segmented(g, ui, 120.0, 108.0, W - 240.0, 50.0, &cref, self.shop_cat) {
                self.shop_cat = i;
                self.scroll = 0.0;
            }
            let cat = Cat::ALL[self.shop_cat];
            let p = &self.sf.profile;
            let lvl = p.level();
            // lista de itens
            let mut list: Vec<(u32, String, u32, u32)> = if cat == Cat::Avatar {
                (0..AVATAR_COUNT).map(|id| {
                    let (price, lv) = avatar_price(id);
                    (id, crate::i18n::avatar_name(id), price, lv)
                }).collect()
            } else {
                items_of(cat).iter().map(|i| (i.id, tr(i.name), i.price, i.level)).collect()
            };
            if cat == Cat::Avatar {
                list.sort_by_key(|x| (x.2, x.0));
            }
            let cols = if cat == Cat::Avatar { 6 } else { 4 };
            let (cw, chh) = if cat == Cat::Avatar { (215.0, 250.0) } else { (330.0, 300.0) };
            let gap = 20.0;
            let x0 = W / 2.0 - (cols as f32 * cw + (cols - 1) as f32 * gap) / 2.0;
            let rows = list.len().div_ceil(cols);
            let content_h = rows as f32 * (chh + gap);
            let view_h = H - 190.0;
            // rola uma fileira inteira por vez (nada fica cortado sob as abas)
            let step = chh + gap;
            let max_rows = ((content_h - view_h) / step).ceil().max(0.0);
            if ui.wheel != 0.0 {
                self.scroll = (self.scroll - ui.wheel.signum()).clamp(0.0, max_rows);
            }
            self.scroll = self.scroll.round().clamp(0.0, max_rows);
            if max_rows > 0.0 {
                let frac = self.scroll / max_rows;
                g.rrect(W - 40.0, 180.0, 6.0, view_h - 20.0, 3.0, rgba(1.0, 1.0, 1.0, 0.08));
                g.rrect(W - 40.0, 180.0 + (view_h - 140.0) * frac, 6.0, 120.0, 3.0, alpha(GOLD, 0.7));
            }
            for (k, (id, name, price, lv)) in list.iter().enumerate() {
                let x = x0 + (k % cols) as f32 * (cw + gap);
                let y = 180.0 + (k / cols) as f32 * step - self.scroll * step;
                if y > H || y < 170.0 {
                    continue;
                }
                let owned = p.owns(cat.key(), *id);
                let equipped = match cat {
                    Cat::Felt => p.felt == *id,
                    Cat::Back => p.back == *id,
                    Cat::Color => p.name_color == *id,
                    Cat::Fx => p.victory_fx == *id,
                    Cat::Avatar => p.avatar == *id,
                    Cat::React => owned,
                };
                g.shadow(x, y, cw, chh, 18.0, 1.0);
                g.rrect_grad(x, y, cw, chh, 18.0, hex(0x1b1f24), hex(0x0e1013));
                g.rrect_line(x, y, cw, chh, 18.0, 1.2, if equipped { GOLD } else { rgba(1.0, 1.0, 1.0, 0.08) });
                let (pcx, pcy) = (x + cw / 2.0, y + chh * 0.36);
                match cat {
                    Cat::Felt => {
                        if let Some((_, t)) = felts.iter().find(|(fid, _)| fid == id) {
                            draw_texture_ex(t, g.tx(x + 14.0), g.ty(y + 14.0), WHITE, DrawTextureParams { dest_size: Some(vec2((cw - 28.0) * g.s, 160.0 * g.s)), ..Default::default() });
                            g.rrect_line(x + 14.0, y + 14.0, cw - 28.0, 160.0, 6.0, 4.0, hex(0x4a2c18));
                            g.card(Some(Card::new(7, Suit::Ouros)), pcx, y + 94.0, 0.5, 0.1, 1.0, 0, None, 0.4);
                        }
                    }
                    Cat::Back => {
                        g.card(None, pcx - 30.0, pcy, 0.75, -0.12, 1.0, *id, None, 0.4);
                        g.card(None, pcx + 30.0, pcy, 0.75, 0.12, 1.0, *id, None, 0.4);
                    }
                    Cat::React => {
                        let rs: Vec<&Reaction> = REACTIONS.iter().filter(|r| r.pack == *id).collect();
                        for (j, r) in rs.iter().enumerate() {
                            let ix = x + 50.0 + (j % 3) as f32 * 115.0;
                            let iy = y + 50.0 + (j / 3) as f32 * 64.0;
                            g.circle(ix, iy, 24.0, rgba(1.0, 1.0, 1.0, 0.92));
                            g.icon(r.icon, ix, iy, 30.0, hex(r.color));
                            g.text(&g.ellipsize(&tr(r.key), 12.0, F::Bold, 80.0), ix + 28.0, iy + 4.0, 12.0, INK, F::Bold);
                        }
                    }
                    Cat::Color => {
                        g.avatar(p.avatar, pcx, pcy - 30.0, 36.0, WHITE);
                        g.text_shadow_c(&p.name, pcx, pcy + 30.0, 26.0, name_color(*id), F::Bold);
                    }
                    Cat::Fx => {
                        let ic = [Icon::Star, Icon::Fire, Icon::Coin, Icon::Star, Icon::Cards][*id as usize % 5];
                        let t = now as f32;
                        for j in 0..6 {
                            let a = t * 1.5 + j as f32;
                            g.icon(ic, pcx + a.cos() * 70.0, pcy + (a * 1.3).sin() * 40.0, 22.0, hex(COLORS_FX[j % 6]));
                        }
                        g.icon(Icon::Trophy, pcx, pcy, 54.0, GOLD);
                    }
                    Cat::Avatar => {
                        g.avatar(*id, pcx, pcy - 12.0, 54.0, if equipped { GOLD } else { WHITE });
                    }
                }
                g.text_c(&g.ellipsize(name, 19.0, F::Bold, cw - 20.0), pcx, y + chh - 96.0, 19.0, INK, F::Bold);
                let by = y + chh - 64.0;
                let bw = cw - 40.0;
                if equipped && cat != Cat::React {
                    g.rrect(x + 20.0, by, bw, 46.0, 12.0, rgba(0.85, 0.65, 0.2, 0.25));
                    g.text_c(&tr("equipped"), pcx, by + 23.0, 17.0, GOLD, F::Bold);
                } else if owned {
                    if cat == Cat::React {
                        g.text_c(&tr("owned"), pcx, by + 23.0, 17.0, GREEN, F::Bold);
                    } else if button(g, ui, x + 20.0, by, bw, 46.0, &tr("btn_equip"), Style::Secondary, true) {
                        action = Some((cat, *id, 0, true));
                    }
                } else if lvl < *lv {
                    g.icon(Icon::Lock, pcx - 70.0, by + 23.0, 22.0, MUTED);
                    g.text_c(&trf("need_level", &[&lv.to_string()]), pcx + 10.0, by + 23.0, 16.0, MUTED, F::Bold);
                } else if button_icon(g, ui, x + 20.0, by, bw, 46.0, &fmt_num(*price as u64), Some(Icon::Coin), Style::Primary, true) {
                    action = Some((cat, *id, *price, false));
                }
            }
        }
        if let Some((cat, id, price, equip)) = action {
            if equip || self.buy(cat, id, price) {
                let p = &mut self.sf.profile;
                match cat {
                    Cat::Felt => p.felt = id,
                    Cat::Back => p.back = id,
                    Cat::Color => p.name_color = id,
                    Cat::Fx => p.victory_fx = id,
                    Cat::Avatar => p.avatar = id,
                    Cat::React => {}
                }
                if !equip {
                    self.toast(tr("purchased"), String::new(), Icon::Cart);
                }
                self.dirty = true;
                self.sync_profile();
            }
        }
    }

    // ───────────────────────── conquistas ─────────────────────────

    fn scr_achievements(&mut self) {
        self.topbar(&tr("achievements"));
        let mut claim = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let p = &self.sf.profile;
            let done = p.achievements.len();
            g.text_c(&trf("ach_progress", &[&done.to_string(), &ACHIEVEMENTS.len().to_string()]), W / 2.0, 118.0, 18.0, MUTED, F::Bold);
            let (cw, chh, gap) = (700.0, 96.0, 14.0);
            let x0 = W / 2.0 - (2.0 * cw + gap) / 2.0;
            let rows = ACHIEVEMENTS.len().div_ceil(2);
            let content = rows as f32 * (chh + gap);
            let view = H - 170.0;
            let step = chh + gap;
            let max_rows = ((content - view) / step).ceil().max(0.0);
            if ui.wheel != 0.0 {
                self.scroll = (self.scroll - ui.wheel.signum()).clamp(0.0, max_rows);
            }
            self.scroll = self.scroll.round().clamp(0.0, max_rows);
            if max_rows > 0.0 {
                let frac = self.scroll / max_rows;
                g.rrect(W - 60.0, 150.0, 6.0, view - 20.0, 3.0, rgba(1.0, 1.0, 1.0, 0.08));
                g.rrect(W - 60.0, 150.0 + (view - 140.0) * frac, 6.0, 120.0, 3.0, alpha(GOLD, 0.7));
            }
            // conquistas a resgatar primeiro
            let mut order: Vec<usize> = (0..ACHIEVEMENTS.len()).collect();
            order.sort_by_key(|&i| {
                let a = &ACHIEVEMENTS[i];
                let got = p.achievements.contains(a.key);
                let ready = !got && metric_value(a.metric, p) >= a.goal;
                (if ready { 0 } else if got { 2 } else { 1 }, i)
            });
            for (k, &i) in order.iter().enumerate() {
                let a = &ACHIEVEMENTS[i];
                let x = x0 + (k % 2) as f32 * (cw + gap);
                let y = 150.0 + (k / 2) as f32 * step - self.scroll * step;
                if y > H || y < 140.0 {
                    continue;
                }
                let v = metric_value(a.metric, p);
                let got = p.achievements.contains(a.key);
                let ready = !got && v >= a.goal;
                g.rrect_grad(x, y, cw, chh, 16.0, if got { hex(0x2a2414) } else { hex(0x1a1d21) }, hex(0x0e1013));
                g.rrect_line(x, y, cw, chh, 16.0, 1.2, if ready { GOLD } else if got { alpha(GOLD, 0.4) } else { rgba(1.0, 1.0, 1.0, 0.07) });
                g.circle(x + 50.0, y + chh / 2.0, 32.0, if got || ready { alpha(GOLD, 0.25) } else { rgba(1.0, 1.0, 1.0, 0.06) });
                g.icon(a.icon, x + 50.0, y + chh / 2.0, 34.0, if got || ready { GOLD } else { MUTED });
                g.text(&tr(a.key), x + 98.0, y + 36.0, 19.0, INK, F::Bold);
                g.text(&trf(&format!("{}_d", a.key), &[&a.goal.to_string()]), x + 98.0, y + 60.0, 14.0, MUTED, F::Sans);
                progress(g, x + 98.0, y + 72.0, 360.0, 10.0, v as f32 / a.goal as f32, if got { GOLD } else { hex(0x8fd0ff) }, if got { GOLD_D } else { hex(0x3f7fd0) });
                g.text(&format!("{}/{}", v.min(a.goal), a.goal), x + 470.0, y + 82.0, 13.0, MUTED, F::Bold);
                if got {
                    g.icon(Icon::Check, x + cw - 60.0, y + chh / 2.0, 30.0, GOLD);
                } else if ready {
                    if button_icon(g, ui, x + cw - 170.0, y + 24.0, 150.0, 48.0, &fmt_num(a.reward as u64), Some(Icon::Coin), Style::Primary, true) {
                        claim = Some(i);
                    }
                } else {
                    g.icon(Icon::Coin, x + cw - 120.0, y + chh / 2.0, 22.0, WHITE);
                    g.text(&fmt_num(a.reward as u64), x + cw - 100.0, y + chh / 2.0 + 6.0, 17.0, alpha(GOLD, 0.7), F::Bold);
                }
            }
        }
        if let Some(i) = claim {
            let a = &ACHIEVEMENTS[i];
            self.sf.profile.achievements.insert(a.key.to_string());
            self.add_coins(a.reward as u64);
            self.audio.play(Sfx::Coin);
            self.toast(tr("reward_claimed"), format!("+{}", a.reward), Icon::Coin);
        }
    }

    // ───────────────────────── missões ─────────────────────────

    fn scr_missions(&mut self) {
        self.refresh_missions();
        self.topbar(&tr("missions"));
        let mut claim = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let secs_left = 86_400 - now_secs() % 86_400;
            g.text_c(&trf("missions_reset", &[&format!("{:02}:{:02}", secs_left / 3600, (secs_left % 3600) / 60)]), W / 2.0, 124.0, 18.0, MUTED, F::Bold);
            for (i, m) in self.sf.profile.missions.iter().enumerate() {
                let (x, y, w, h) = (W / 2.0 - 500.0, 160.0 + i as f32 * 150.0, 1000.0, 130.0);
                let ready = !m.claimed && m.progress >= m.goal;
                g.shadow(x, y, w, h, 20.0, 1.0);
                g.rrect_grad(x, y, w, h, 20.0, hex(0x1e1a2a), hex(0x0f0d16));
                g.rrect_line(x, y, w, h, 20.0, 1.3, if ready { GOLD } else { alpha(hex(0x7d55c7), 0.5) });
                g.circle(x + 66.0, y + h / 2.0, 42.0, alpha(hex(0x7d55c7), 0.3));
                g.icon(Icon::Target, x + 66.0, y + h / 2.0, 46.0, hex(0xc9b0ff));
                let key = MISSION_KINDS[m.kind as usize].0;
                g.text(&trf(&format!("{}_d", key), &[&m.goal.to_string()]), x + 130.0, y + 50.0, 22.0, INK, F::Bold);
                progress(g, x + 130.0, y + 72.0, 520.0, 16.0, m.progress as f32 / m.goal as f32, hex(0xc9b0ff), hex(0x7d55c7));
                g.text(&format!("{}/{}", m.progress, m.goal), x + 664.0, y + 86.0, 16.0, MUTED, F::Bold);
                if m.claimed {
                    g.icon(Icon::Check, x + w - 90.0, y + h / 2.0, 36.0, GREEN);
                } else if ready {
                    if button_icon(g, ui, x + w - 230.0, y + 38.0, 200.0, 54.0, &fmt_num(m.reward as u64), Some(Icon::Coin), Style::Primary, true) {
                        claim = Some(i);
                    }
                } else {
                    g.icon(Icon::Coin, x + w - 160.0, y + h / 2.0, 26.0, WHITE);
                    g.text(&fmt_num(m.reward as u64), x + w - 136.0, y + h / 2.0 + 7.0, 20.0, alpha(GOLD, 0.7), F::Bold);
                }
            }
        }
        if let Some(i) = claim {
            let r = self.sf.profile.missions[i].reward;
            self.sf.profile.missions[i].claimed = true;
            self.add_coins(r as u64);
            let _ = self.add_xp(40);
            self.audio.play(Sfx::Coin);
            self.toast(tr("reward_claimed"), format!("+{}", r), Icon::Coin);
        }
    }

    // ───────────────────────── caixa de entrada ─────────────────────────

    fn scr_inbox(&mut self) {
        self.topbar(&tr("inbox"));
        let mut claim: Option<(bool, u64, u32)> = None;
        let mut delete: Option<(bool, u64)> = None;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            // lista combinada: local + servidor
            let mut items: Vec<(bool, u64, String, String, u32, bool, u64)> = vec![];
            for m in &self.sf.profile.inbox {
                let text = if m.text.starts_with("mail_") { trf(&m.text, &m.args.iter().map(|s| s.as_str()).collect::<Vec<_>>()) } else { m.text.clone() };
                let text = text.replace("{t}", &m.args.first().map(|k| tr(k)).unwrap_or_default());
                items.push((false, m.id, m.from.clone(), text, if m.claimed { 0 } else { m.coins }, m.read, m.time));
            }
            for m in &self.on.inbox {
                let claimed = self.sf.profile.claimed_server_mail.contains(&m.id);
                let (text, coins) = match &m.kind {
                    MailKind::Reward(c) => (tr("mail_welcome_online"), if claimed { 0 } else { *c }),
                    MailKind::System if m.text == "wall" => (trf("mail_wall", &[&m.from]), 0),
                    _ => (m.text.clone(), 0),
                };
                items.push((true, m.id, m.from.clone(), text, coins, claimed, m.time));
            }
            items.sort_by(|a, b| b.6.cmp(&a.6));
            let (lx, ly, lw) = (60.0, 120.0, 620.0);
            g.panel(lx, ly, lw, 730.0, 22.0);
            if items.is_empty() {
                g.text_c(&tr("inbox_empty"), lx + lw / 2.0, ly + 360.0, 18.0, MUTED, F::Sans);
            }
            for (k, it) in items.iter().enumerate().take(9) {
                let y = ly + 16.0 + k as f32 * 78.0;
                let sel = self.inbox_sel == Some(k);
                let hov = ui.inside(lx + 12.0, y, lw - 24.0, 70.0);
                g.rrect(lx + 12.0, y, lw - 24.0, 70.0, 12.0, if sel { rgba(0.85, 0.65, 0.2, 0.22) } else if hov { rgba(1.0, 1.0, 1.0, 0.07) } else { rgba(1.0, 1.0, 1.0, 0.03) });
                g.icon(if it.4 > 0 { Icon::Coin } else { Icon::Mail }, lx + 50.0, y + 35.0, 32.0, if it.5 { MUTED } else { GOLD });
                g.text(&g.ellipsize(&it.2, 17.0, F::Bold, 300.0), lx + 84.0, y + 30.0, 17.0, INK, F::Bold);
                g.text(&g.ellipsize(&it.3, 14.0, F::Sans, lw - 130.0), lx + 84.0, y + 54.0, 14.0, MUTED, F::Sans);
                if ui.hit(lx + 12.0, y, lw - 24.0, 70.0) {
                    self.inbox_sel = Some(k);
                    if !it.0 {
                        if let Some(m) = self.sf.profile.inbox.iter_mut().find(|m| m.id == it.1) {
                            m.read = true;
                        }
                    }
                }
            }
            let (dx, dy, dw) = (710.0, 120.0, 830.0);
            g.panel(dx, dy, dw, 730.0, 22.0);
            if let Some(it) = self.inbox_sel.and_then(|k| items.get(k)) {
                g.text(&it.2, dx + 40.0, dy + 60.0, 26.0, GOLD, F::Bold);
                let dt = now_secs().saturating_sub(it.6);
                g.text(&trf("ago", &[&fmt_ago(dt)]), dx + 40.0, dy + 92.0, 14.0, MUTED, F::Sans);
                for (i, l) in g.wrap(&it.3, 19.0, F::Sans, dw - 80.0).iter().enumerate() {
                    g.text(l, dx + 40.0, dy + 150.0 + i as f32 * 28.0, 19.0, INK, F::Sans);
                }
                if it.4 > 0 && button_icon(g, ui, dx + 40.0, dy + 600.0, 260.0, 58.0, &trf("btn_collect", &[&fmt_num(it.4 as u64)]), Some(Icon::Coin), Style::Primary, true) {
                    claim = Some((it.0, it.1, it.4));
                }
                if button(g, ui, dx + dw - 220.0, dy + 600.0, 180.0, 58.0, &tr("btn_delete"), Style::Danger, it.4 == 0) {
                    delete = Some((it.0, it.1));
                }
            } else {
                g.icon(Icon::Mail, dx + dw / 2.0, dy + 330.0, 90.0, alpha(MUTED, 0.3));
                g.text_c(&tr("inbox_pick"), dx + dw / 2.0, dy + 420.0, 18.0, MUTED, F::Sans);
            }
        }
        if let Some((server, id, coins)) = claim {
            if server {
                self.sf.profile.claimed_server_mail.insert(id);
            } else if let Some(m) = self.sf.profile.inbox.iter_mut().find(|m| m.id == id) {
                m.claimed = true;
                m.read = true;
            }
            self.add_coins(coins as u64);
            self.audio.play(Sfx::Coin);
            self.toast(tr("reward_claimed"), format!("+{}", coins), Icon::Coin);
        }
        if let Some((server, id)) = delete {
            if server {
                self.on.inbox.retain(|m| m.id != id);
                self.net_send(ClientMsg::DeleteMail { id });
            } else {
                self.sf.profile.inbox.retain(|m| m.id != id);
            }
            self.inbox_sel = None;
            self.dirty = true;
        }
    }

    // ───────────────────────── mural ─────────────────────────

    fn scr_mural(&mut self) {
        self.topbar(&tr("mural"));
        let mut req_wall = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            if let Some(i) = segmented(g, ui, W / 2.0 - 300.0, 108.0, 600.0, 48.0, &[&tr("mural_activity"), &tr("mural_wall")], self.mural_tab) {
                self.mural_tab = i;
                if i == 1 {
                    req_wall = true;
                }
            }
            let (px, py, pw, ph) = (W / 2.0 - 560.0, 176.0, 1120.0, 680.0);
            g.panel(px, py, pw, ph, 22.0);
            if self.mural_tab == 0 {
                let feed = &self.sf.profile.feed;
                if feed.is_empty() {
                    g.text_c(&tr("mural_empty"), W / 2.0, py + ph / 2.0, 18.0, MUTED, F::Sans);
                }
                for (i, f) in feed.iter().take(10).enumerate() {
                    let y = py + 20.0 + i as f32 * 64.0;
                    g.rrect(px + 20.0, y, pw - 40.0, 56.0, 12.0, rgba(1.0, 1.0, 1.0, 0.04));
                    g.avatar(self.sf.profile.avatar, px + 52.0, y + 28.0, 20.0, GOLD);
                    let args: Vec<String> = f.args.iter().map(|a| if a.contains('_') { tr(a) } else { a.clone() }).collect();
                    let aref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    g.text(&trf(&f.key, &aref), px + 86.0, y + 34.0, 17.0, INK, F::Sans);
                    g.text_r(&fmt_ago(now_secs().saturating_sub(f.time)), px + pw - 40.0, y + 34.0, 14.0, MUTED, F::Sans);
                }
            } else if self.on.me.is_none() {
                g.icon(Icon::Wifi, W / 2.0, py + 260.0, 80.0, alpha(MUTED, 0.4));
                g.text_c(&tr("need_online"), W / 2.0, py + 340.0, 19.0, MUTED, F::Sans);
                if button(g, ui, W / 2.0 - 150.0, py + 380.0, 300.0, 54.0, &tr("btn_connect"), Style::Primary, true) {
                    self.screen = Screen::Connect;
                }
            } else {
                let name = self.on.me.as_ref().unwrap().name.clone();
                match &self.on.viewing {
                    _ => {}
                }
                g.text(&trf("wall_of", &[&name]), px + 30.0, py + 44.0, 20.0, GOLD, F::Bold);
                g.text(&tr("wall_hint"), px + 30.0, py + 72.0, 15.0, MUTED, F::Sans);
                if button(g, ui, px + pw - 230.0, py + 24.0, 200.0, 46.0, &tr("btn_refresh"), Style::Secondary, true) {
                    req_wall = true;
                }
                let wall = self.my_wall.clone();
                for (i, w) in wall.iter().take(8).enumerate() {
                    let y = py + 96.0 + i as f32 * 70.0;
                    g.rrect(px + 20.0, y, pw - 40.0, 62.0, 12.0, rgba(1.0, 1.0, 1.0, 0.04));
                    g.avatar(w.cos.avatar, px + 54.0, y + 31.0, 22.0, WHITE);
                    g.text(&w.from, px + 90.0, y + 26.0, 16.0, name_color(w.cos.name_color), F::Bold);
                    g.text(&g.ellipsize(&w.text, 16.0, F::Sans, pw - 260.0), px + 90.0, y + 50.0, 16.0, INK, F::Sans);
                    g.text_r(&fmt_ago(now_secs().saturating_sub(w.time)), px + pw - 40.0, y + 38.0, 13.0, MUTED, F::Sans);
                }
                if wall.is_empty() {
                    g.text_c(&tr("wall_empty"), W / 2.0, py + 330.0, 17.0, MUTED, F::Sans);
                }
            }
        }
        if req_wall {
            if let Some(me) = &self.on.me {
                let n = me.name.clone();
                self.wall_request_self = true;
                self.net_send(ClientMsg::GetProfile { name: n });
            }
        }
    }

    // ───────────────────────── configurações ─────────────────────────

    fn scr_settings(&mut self) {
        self.topbar(&tr("settings"));
        let mut changed = false;
        let mut fs_toggle = None;
        let mut reset = false;
        {
            let g = &self.g;
            let ui = &mut self.ui;
            let s = &mut self.sf.settings;
            let (px, py, pw, ph) = (W / 2.0 - 620.0, 116.0, 1240.0, 740.0);
            g.panel(px, py, pw, ph, 24.0);
            let col = [px + 40.0, px + 650.0];
            let ctl = [px + 260.0, px + 870.0];
            let cw = 330.0;
            let mut y = [py + 40.0, py + 40.0];
            let label = |c: usize, y: f32, k: &str| g.text_fit(&tr(k), col[c], y + 29.0, 18.0, 205.0, INK, F::Bold);
            // coluna 1: vídeo
            g.text(&tr("video"), col[0], y[0] + 6.0, 15.0, GOLD, F::Bold);
            y[0] += 22.0;
            label(0, y[0], "language");
            let li = match s.lang { Lang::Pt => 0, Lang::Es => 1, Lang::En => 2 };
            if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &["PT-BR", "ES", "EN"], li) {
                s.lang = [Lang::Pt, Lang::Es, Lang::En][i];
                changed = true;
            }
            y[0] += 66.0;
            label(0, y[0], "quality");
            let qn: Vec<String> = Quality::ALL.iter().map(|q| tr(q.key())).collect();
            let qr: Vec<&str> = qn.iter().map(|x| x.as_str()).collect();
            if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &qr, s.quality as usize) {
                s.quality = Quality::ALL[i];
                changed = true;
                self.settings_note = Some(tr("restart_aa"));
            }
            y[0] += 66.0;
            label(0, y[0], "fullscreen");
            if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &[&tr("off"), &tr("on")], s.fullscreen as usize) {
                fs_toggle = Some(i == 1);
            }
            y[0] += 66.0;
            label(0, y[0], "deck");
            if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &[&tr("deck_nap"), &tr("deck_esp")], s.deck) {
                s.deck = i;
                changed = true;
            }
            y[0] += 66.0;
            label(0, y[0], "show_numbers");
            if s.deck == 0 {
                if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &[&tr("yes"), &tr("no")], if s.indices { 0 } else { 1 }) {
                    s.indices = i == 0;
                    changed = true;
                }
            } else {
                g.text(&tr("printed_numbers"), ctl[0] + 8.0, y[0] + 28.0, 15.0, MUTED, F::Sans);
            }
            y[0] += 66.0;
            label(0, y[0], "anim_speed");
            if let Some(i) = segmented(g, ui, ctl[0], y[0], cw, 44.0, &[&tr("normal"), &tr("fast")], s.fast as usize) {
                s.fast = i == 1;
                changed = true;
            }
            // coluna 2: áudio e jogo
            g.text(&tr("audio"), col[1], y[1] + 6.0, 15.0, GOLD, F::Bold);
            y[1] += 22.0;
            label(1, y[1], "vol_master");
            let v = slider(g, ui, "vm", ctl[1], y[1] + 8.0, cw - 60.0, s.vol_master);
            if (v - s.vol_master).abs() > 0.001 {
                s.vol_master = v;
                changed = true;
            }
            y[1] += 66.0;
            label(1, y[1], "vol_sfx");
            let v = slider(g, ui, "vs", ctl[1], y[1] + 8.0, cw - 60.0, s.vol_sfx);
            if (v - s.vol_sfx).abs() > 0.001 {
                s.vol_sfx = v;
                changed = true;
            }
            y[1] += 66.0;
            label(1, y[1], "vol_music");
            let v = slider(g, ui, "vmu", ctl[1], y[1] + 8.0, cw - 60.0, s.vol_music);
            if (v - s.vol_music).abs() > 0.001 {
                s.vol_music = v;
                changed = true;
            }
            y[1] += 80.0;
            g.text(&tr("game"), col[1], y[1] + 6.0, 15.0, GOLD, F::Bold);
            y[1] += 22.0;
            label(1, y[1], "server");
            text_input(g, ui, "srv", ctl[1], y[1], cw, 44.0, &mut s.server, "127.0.0.1:7515", 60);
            y[1] += 66.0;
            label(1, y[1], "reset_progress");
            if button(g, ui, ctl[1], y[1], cw, 44.0, &tr("btn_reset"), Style::Danger, true) {
                self.confirm_reset = true;
            }
            if let Some(n) = &self.settings_note {
                g.text_c(n, W / 2.0, py + ph - 100.0, 16.0, GOLD, F::Bold);
            }
            g.text_c(&tr("settings_hint"), W / 2.0, py + ph - 60.0, 15.0, MUTED, F::Sans);
            if self.confirm_reset {
                ui.layer = 1;
                g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
                let (mw, mh) = (560.0, 260.0);
                let (mx, my) = (W / 2.0 - mw / 2.0, H / 2.0 - mh / 2.0);
                g.panel(mx, my, mw, mh, 22.0);
                g.text_shadow_c(&tr("reset_q"), W / 2.0, my + 60.0, 26.0, GOLD, F::Serif);
                g.text_c(&tr("reset_warn"), W / 2.0, my + 110.0, 16.0, MUTED, F::Sans);
                if button(g, ui, mx + 40.0, my + mh - 84.0, 220.0, 54.0, &tr("btn_back"), Style::Secondary, true) {
                    self.confirm_reset = false;
                }
                if button(g, ui, mx + mw - 260.0, my + mh - 84.0, 220.0, 54.0, &tr("btn_reset"), Style::Danger, true) {
                    reset = true;
                }
            }
        }
        if let Some(f) = fs_toggle {
            self.sf.settings.fullscreen = f;
            set_fullscreen(f);
            changed = true;
        }
        if changed {
            self.apply_settings();
            self.dirty = true;
        }
        if reset {
            let settings = self.sf.settings.clone();
            self.sf = SaveFile::default();
            self.sf.settings = settings;
            self.sf.settings.first_run = true;
            self.confirm_reset = false;
            self.name_edit.clear();
            self.save_now();
            self.screen = Screen::Welcome;
            self.back_stack.clear();
        }
    }

    // ───────────────────────── regras ─────────────────────────

    fn scr_rules(&mut self) {
        let back = self.topbar(&tr("rules"));
        if back {
            return;
        }
        let g = &self.g;
        let ui = &mut self.ui;
        let (px, py, pw, ph) = (W / 2.0 - 600.0, 110.0, 1200.0, 760.0);
        g.panel(px, py, pw, ph, 24.0);
        let mut lines: Vec<(String, bool)> = vec![];
        for (txt, head) in rules_text() {
            if head {
                lines.push((txt, true));
            } else {
                for l in g.wrap(&txt, 18.0, F::Sans, pw - 100.0) {
                    lines.push((l, false));
                }
                lines.push((String::new(), false));
            }
        }
        let lh = 27.0;
        let content = lines.len() as f32 * lh;
        if ui.wheel != 0.0 {
            self.rules_scroll = (self.rules_scroll - ui.wheel.signum() * 60.0).clamp(0.0, (content - ph + 60.0).max(0.0));
        }
        for (i, (l, head)) in lines.iter().enumerate() {
            let y = py + 50.0 + i as f32 * lh - self.rules_scroll;
            if y < py + 20.0 || y > py + ph - 10.0 {
                continue;
            }
            if *head {
                g.text(l, px + 50.0, y, 22.0, GOLD, F::Bold);
            } else {
                g.text(l, px + 50.0, y, 18.0, INK, F::Sans);
            }
        }
        if self.game.is_some() && button(g, ui, W / 2.0 - 150.0, H - 74.0, 300.0, 52.0, &tr("btn_back_game"), Style::Primary, true) {
            self.screen = if self.game_mode == crate::table::Mode::Online { Screen::OnlineTable } else { Screen::Game };
        }
    }
}

const COLORS_FX: [u32; 6] = [0xffd23f, 0xff5a5a, 0x5fd37c, 0x5fb8ff, 0xffffff, 0xc58cff];

pub fn fmt_ago(secs: u64) -> String {
    if secs < 60 {
        tr("just_now")
    } else if secs < 3600 {
        trf("min_ago", &[&(secs / 60).to_string()])
    } else if secs < 86_400 {
        trf("h_ago", &[&(secs / 3600).to_string()])
    } else {
        trf("d_ago", &[&(secs / 86_400).to_string()])
    }
}
