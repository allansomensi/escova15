//! Player profile (own: editable name, country, statistics and achievements; others: public
//! statistics) and the item detail used by the collection, with direct buying.

use escova_art::Icon;
use escova_core::protocol::{sanitize_name, PublicProfile};
use escova_core::ranking::League;
use escova_sound::Sfx;
use macroquad::prelude::*;

use super::{claim_feedback, draw_item, Overlay};
use crate::app::{spinner, Ctx};
use crate::assets::Art;
use crate::data::{self, Item, Kind, Source, ACHIEVEMENTS};
use crate::gfx::*;
use crate::i18n::{tr, trf, trn, up};
use crate::progress::Reward;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, Scroll, ToastKind};

pub struct ProfileView {
    t: f32,
    /// None = my own profile.
    other: Option<String>,
    tab: usize,
    editing: bool,
    name_buf: String,
    picking_country: bool,
    /// Opened only to pick the country (onboarding).
    only_country: bool,
    scroll: Scroll,
}

impl ProfileView {
    pub fn mine() -> ProfileView {
        ProfileView { t: 0.0, other: None, tab: 0, editing: false, name_buf: String::new(), picking_country: false, only_country: false, scroll: Scroll::new() }
    }

    /// My profile opened on the achievements.
    pub fn achievements() -> ProfileView {
        ProfileView { tab: 3, ..ProfileView::mine() }
    }

    /// My profile opened on the trophy cabinet.
    pub fn trophies() -> ProfileView {
        ProfileView { tab: 2, ..ProfileView::mine() }
    }

    /// My profile opened on the personal records.
    pub fn records() -> ProfileView {
        ProfileView { tab: 1, ..ProfileView::mine() }
    }

    pub fn country_only() -> ProfileView {
        ProfileView { picking_country: true, only_country: true, ..ProfileView::mine() }
    }

    pub fn other(c: &mut Ctx, name: &str) -> ProfileView {
        c.online.ensure(&c.save);
        c.online.request_profile(name);
        ProfileView { other: Some(name.to_string()), ..ProfileView::mine() }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        if self.picking_country {
            return self.country_picker(c);
        }
        let title = match &self.other {
            None => tr("profile").to_string(),
            Some(n) => n.clone(),
        };
        let (r, close) = widgets::modal(c, "profile", 1180.0, widgets::on_phone(c, 740.0, 592.0), &title, self.t);
        widgets::modal_begin(c, self.t);
        let card = Rect::new(r.x, r.y, 380.0, r.h);
        let right = Rect::new(r.x + 410.0, r.y, r.w - 410.0, r.h);
        match self.other.clone() {
            None => {
                let me = PublicProfile {
                    name: c.save.profile.name.clone(),
                    country: c.save.profile.country.clone(),
                    look: c.save.look(),
                    trophies: c.save.online.trophies,
                    best_trophies: c.save.online.best_trophies,
                    wins: c.save.stats.wins,
                    losses: c.save.stats.losses,
                    escovas: c.save.stats.escovas,
                    streak: c.save.stats.streak,
                    best_streak: c.save.stats.best_streak,
                    since: c.save.profile.created,
                    arena_podiums: c.save.tour.online_podiums,
                    arena_best: c.save.tour.online_arena_best,
                };
                self.header(c, card, &me, true);
                let tabs = [tr("statistics"), tr("records"), tr("trophies"), tr("achievements")];
                let tw = right.w / tabs.len() as f32;
                for (i, l) in tabs.iter().enumerate() {
                    let badge = if i == 3 { c.save.ach_claimable() } else { 0 };
                    if widgets::text_tab(c, ("profile-tab", i), Rect::new(right.x + i as f32 * tw, right.y, tw, 44.0), l, self.tab == i, badge) {
                        self.tab = i;
                        self.scroll = Scroll::new();
                    }
                }
                widgets::separator(&mut c.g, right.x, right.y + 46.0, right.w);
                let body = Rect::new(right.x, right.y + 62.0, right.w, right.h - 62.0);
                match self.tab {
                    0 => self.my_stats(c, body),
                    1 => self.my_records(c, body),
                    2 => self.my_trophies(c, body),
                    _ => achievements_grid(c, body, &mut self.scroll, true),
                }
            }
            Some(name) => match c.online.profiles.get(&name).cloned() {
                Some(p) => {
                    self.header(c, card, &p, false);
                    self.public_stats(c, right, &p);
                }
                None => {
                    if c.online.status == crate::online::Status::Failed {
                        c.g.text(tr("offline_error"), r.x + r.w * 0.5, r.y + r.h * 0.5, TextOpts::title(26.0));
                    } else {
                        spinner(&mut c.g, r.x + r.w * 0.5, r.y + r.h * 0.5, 26.0, BRASS);
                    }
                }
            },
        }
        widgets::modal_end(c);
        !close
    }

    fn header(&mut self, c: &mut Ctx, r: Rect, p: &PublicProfile, mine: bool) {
        widgets::well(&mut c.g, r, 12.0);
        let cx = r.x + r.w * 0.5;
        // a phone's short screen: the same card, tighter
        let short = c.g.compact();
        let (ay, asz, ny, fgap, sgap, lgap, lh) = if short { (92.0, 140.0, 188.0, 40.0, 32.0, 94.0, 50.0) } else { (122.0, 190.0, 250.0, 46.0, 40.0, 120.0, 60.0) };
        c.g.glow(cx, r.y + ay - 2.0, 180.0 * asz / 190.0, hexa(0xffe0a0, 0.08));
        widgets::avatar(c, cx, r.y + ay, asz, &p.look, true);
        // name
        let ny = r.y + ny;
        if mine && self.editing {
            let fr = Rect::new(r.x + 24.0, ny - 26.0, r.w - 48.0, 54.0);
            let submit = widgets::text_field(c, "name-edit", fr, &mut self.name_buf, escova_core::protocol::NAME_MAX, tr("your_name"), widgets::Accept::Name);
            // every change of name costs coins; keeping the same name costs nothing
            let price = data::RENAME_PRICE;
            let valid = sanitize_name(&self.name_buf);
            let changed = valid.as_ref().is_some_and(|n| *n != c.save.profile.name);
            let afford = c.save.coins >= price;
            let by = ny + 44.0;
            if widgets::button(c, "name-cancel", Rect::new(cx - 156.0, by, 140.0, 66.0), Btn::new(tr("cancel")).size(17.0)) {
                self.editing = false;
            }
            // the server's answer to a change of name
            match c.online.renamed.take() {
                Some(true) => {
                    self.editing = false;
                    c.mark();
                    c.sfx(Sfx::Purchase);
                    c.toast(trf("name_changed", &[&c.save.profile.name]), ToastKind::Reward);
                    return;
                }
                // refused, or no answer: said here, and the name can be sent again
                Some(false) => {
                    let why = c.online.rename_refused.take().unwrap_or(escova_core::protocol::ErrorCode::Internal);
                    c.toast(crate::online::error_text(why), ToastKind::Bad);
                }
                None => {}
            }
            let waiting = c.online.renaming.is_some();
            let save = Btn::new(tr("save")).brass().cost(price).enabled(changed && afford && !waiting).size(17.0);
            let ok = widgets::button(c, "name-ok", Rect::new(cx + 6.0, by, 150.0, 66.0), save);
            if !afford {
                let short = (price - c.save.coins) as u64;
                c.g.text(&trn("need_coins", short, &[&widgets::fmt_num(short as i64)]), cx, by + 92.0, TextOpts::body(16.0, TEXT_FAINT).center());
            }
            if submit || ok {
                match valid {
                    None => c.toast(tr("bad_name"), ToastKind::Bad),
                    Some(_) if !changed => self.editing = false,
                    Some(_) if !afford => c.toast(trn("need_coins", (price - c.save.coins) as u64, &[&widgets::fmt_num(price - c.save.coins)]), ToastKind::Bad),
                    Some(_) if waiting => {}
                    // an online account's name is the server's to give: it is charged when
                    // the server accepts it (a taken name costs nothing)
                    Some(n) if c.online.is_online() => c.online.request_rename(&c.save, n),
                    Some(_) if c.save.online.token.is_some() => {
                        c.online.ensure(&c.save);
                        c.toast(tr("rename_online"), ToastKind::Bad);
                    }
                    Some(n) => {
                        if c.save.rename(n) {
                            self.editing = false;
                            c.online.push_profile(&c.save);
                            c.mark();
                            c.sfx(Sfx::Purchase);
                            c.toast(trf("name_changed", &[&c.save.profile.name]), ToastKind::Reward);
                        }
                    }
                }
            }
            return;
        }
        // player names use the sans face: the serif's old-style figures blur names like "Bello15"
        let fs = c.g.fit(&p.name, 34.0, Style::Black, r.w - 90.0);
        let nw = c.g.measure(&p.name, fs, Style::Black);
        c.g.text(&p.name, cx, ny, TextOpts::label(fs).center());
        if mine && widgets::icon_button(c, "name-pencil", cx + nw * 0.5 + 28.0, ny, 38.0, Icon::Pencil, BtnStyle::Ghost) {
            self.editing = true;
            self.name_buf = c.save.profile.name.clone();
            c.ui.focus(hid(&("field", "name-edit")));
        }
        // country
        let fy = ny + fgap;
        if !p.country.is_empty() {
            widgets::flag(c, &p.country, cx - 26.0, fy, 24.0);
            c.g.text(&p.country, cx + 8.0, fy, TextOpts::body(20.0, TEXT).style(Style::Black).left());
        } else {
            c.g.text(tr("no_country"), cx, fy, TextOpts::body(18.0, TEXT_DIM).style(Style::Italic).center());
        }
        if mine && widgets::icon_button(c, "country-pencil", cx + 84.0, fy, 36.0, Icon::Globe, BtnStyle::Ghost) {
            self.picking_country = true;
            self.t = 0.0;
        }
        widgets::separator(&mut c.g, r.x + 30.0, fy + sgap, r.w - 60.0);
        // league
        let ly = fy + lgap;
        let league = League::of(p.trophies);
        let tier = league.tier.index() as u8;
        let played = p.best_trophies > 0 || p.wins + p.losses > 0 || !mine;
        if mine {
            // my league opens the league road
            let area = Rect::new(r.x + 24.0, ly - lh, r.w - 48.0, lh * 2.0);
            let resp = c.ui.interact(hid("profile-leagues"), area, true);
            c.g.rrect(area.x, area.y, area.w, area.h, 12.0, hexa(0xf3dfa2, resp.hover_t * 0.06));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), area.x + area.w - 24.0, ly, 16.0, alpha(BRASS_HI, 0.35 + resp.hover_t * 0.65));
            if resp.clicked {
                c.ui.sound(crate::ui::UiSound::Tap);
                c.push(Overlay::leagues());
            }
        }
        if played {
            c.art.draw(&mut c.g, Art::League(tier), r.x + 92.0, ly, if short { 96.0 } else { 112.0 }, WHITE);
            c.g.text(&data::league_label(league), r.x + 160.0, ly - 18.0, TextOpts::title(24.0).left());
            widgets::rating(c, r.x + 160.0, ly + 18.0, p.trophies, 22.0, false);
        } else {
            c.art.draw(&mut c.g, Art::League(0), r.x + 92.0, ly, if short { 96.0 } else { 112.0 }, alpha(WHITE, 0.4));
            let lines = c.g.wrap(tr("ranked_unplayed"), 18.0, Style::Regular, r.w - 216.0);
            let y0 = ly - (lines.len() as f32 - 1.0) * 12.0;
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, r.x + 160.0, y0 + i as f32 * 24.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Regular).left());
            }
        }
        // a shortcut to the account (sign in, cloud save, password)
        if mine {
            let br = if short { Rect::new(r.x + 40.0, r.y + r.h - 102.0, r.w - 80.0, 52.0) } else { Rect::new(r.x + 40.0, r.y + r.h - 124.0, r.w - 80.0, 58.0) };
            if widgets::button(c, "profile-account", br, Btn::new(tr("account")).icon(Icon::User).size(17.0)) {
                c.push(Overlay::cloud());
            }
        }
        if p.since > 0 {
            let days = (c.now.saturating_sub(p.since) / 86400).max(1);
            c.g.text(&trn("playing_for", days, &[&days]), cx, r.y + r.h - if short { 24.0 } else { 28.0 }, TextOpts::body(17.0, TEXT_FAINT).style(Style::Italic).center());
        }
    }

    fn my_stats(&mut self, c: &mut Ctx, r: Rect) {
        let s = c.save.stats.clone();
        let rate = if s.matches > 0 { format!("{}%", (s.wins as f32 * 100.0 / s.matches as f32).round()) } else { "–".into() };
        let rows: Vec<(Icon, &str, String)> = vec![
            (Icon::Cards, tr("stat_matches"), widgets::fmt_num(s.matches as i64)),
            (Icon::Trophy, tr("stat_wins"), widgets::fmt_num(s.wins as i64)),
            (Icon::Target, tr("stat_winrate"), rate),
            (Icon::Flame, tr("stat_best_streak"), s.best_streak.to_string()),
            (Icon::Broom, tr("stat_escovas"), widgets::fmt_num(s.escovas as i64)),
            (Icon::SetteBello, tr("stat_settebello"), widgets::fmt_num(s.settebello as i64)),
            (Icon::Star, tr("stat_stars"), format!("{}/{}", c.save.journey.total_stars(), data::JOURNEY.len() * 3)),
            (Icon::Laurel, tr("stat_best_rating"), widgets::fmt_num(c.save.online.best_trophies as i64)),
            (Icon::Swords, tr("stat_online_wins"), widgets::fmt_num(s.online_wins as i64)),
            (Icon::Coin, tr("stat_coins_earned"), widgets::fmt_num(s.coins_earned)),
            (Icon::Album, tr("stat_collection"), format!("{}/{}", c.save.owned.len(), Item::all().len())),
            (Icon::Clock, tr("stat_time"), widgets::fmt_dur(s.seconds_played as i64)),
        ];
        self.grid(c, r, &rows);
    }

    /// The trophy cabinet: Cups won, Arena medals, online Arena podiums.
    fn my_trophies(&mut self, c: &mut Ctx, r: Rect) {
        use crate::tour::*;
        let tour = c.save.tour.clone();
        let fade = |c: &mut Ctx, i: usize, t: f32| {
            let k = out_cubic((t - i as f32 * 0.06) / 0.35).clamp(0.0, 1.0);
            c.g.push_alpha(k);
        };
        // a phone's short screen: the same cabinet, tighter
        let short = c.g.compact();
        let (my, ms, nmy, wy, by, ay_, am, amy, acy, s1, s2, og, hy) = if short {
            (62.0, 66.0, 110.0, 134.0, 156.0, 182.0, 56.0, 54.0, 98.0, 20.0, 76.0, 140.0, 92.0)
        } else {
            (70.0, 78.0, 126.0, 152.0, 176.0, 210.0, 64.0, 62.0, 112.0, 26.0, 84.0, 168.0, 104.0)
        };
        // Cups
        widgets::section(c, r.x, r.y + 6.0, tr("cups"), r.w);
        let cw = r.w / 4.0;
        for tier in 0..4u8 {
            let i = tier as usize;
            fade(c, i, self.t);
            let cx = r.x + cw * (i as f32 + 0.5);
            let won = tour.cups_won[i];
            let icon = if tier >= 3 { Icon::Crown } else { Icon::Trophy };
            if won > 0 {
                c.g.glow(cx, r.y + my, 66.0, hexa(0xffe7a0, 0.07));
            }
            medal(c, cx, r.y + my, ms, icon, (won > 0).then_some(i.min(2)));
            let name = cup_name(tier);
            let fs = c.g.fit(name, 19.0, Style::Bold, cw - 12.0);
            c.g.text(name, cx, r.y + nmy, TextOpts::body(fs, if won > 0 { TEXT } else { TEXT_DIM }).center());
            // how many times it was won, as the Arena medals count theirs
            c.g.text(&format!("× {won}"), cx, r.y + wy, TextOpts::label(18.0).color(if won > 0 { BRASS_HI } else { TEXT_FAINT }));
            let best = match tour.cup_best[i] {
                0 => tr("cup_never").to_string(),
                b => trf("cup_best", &[&tr(["cup_best_r16", "cup_best_0", "cup_best_1", "cup_best_2", "cup_best_3"][(b - 1).min(4) as usize])]),
            };
            let fs = c.g.fit(&best, 14.0, Style::Bold, cw - 12.0);
            c.g.text(&best, cx, r.y + by, TextOpts::body(fs, if won > 0 { BRASS } else { TEXT_FAINT }).center());
            c.g.pop();
        }
        // offline Arena
        let ay = r.y + ay_;
        widgets::section(c, r.x, ay, tr("arena"), r.w);
        let mw = r.w * 0.6 / 3.0;
        for m in 0..3usize {
            fade(c, 4 + m, self.t);
            let cx = r.x + mw * (m as f32 + 0.5);
            let n = tour.arena_medals[m];
            medal(c, cx, ay + amy, am, Icon::Medal, (n > 0).then_some(m));
            c.g.text(&format!("× {n}"), cx, ay + acy, TextOpts::label(18.0).color(if n > 0 { BRASS_HI } else { TEXT_FAINT }));
            c.g.pop();
        }
        let sx = r.x + r.w * 0.62;
        let sw = r.w - (sx - r.x);
        fade(c, 7, self.t);
        let best = if tour.arena_best_place > 0 { trf("arena_place", &[&tour.arena_best_place]) } else { "—".to_string() };
        widgets::stat_row(c, Rect::new(sx, ay + s1, sw, 50.0), Icon::Star, tr("arena_best_place"), &best);
        widgets::stat_row(c, Rect::new(sx, ay + s2, sw, 50.0), Icon::Hourglass, tr("arenas_played"), &tour.arenas.to_string());
        c.g.pop();
        // online Arena
        let oy = ay + og;
        widgets::section(c, r.x, oy, tr("online_arena"), r.w);
        let places = [tr("place_1"), tr("place_2"), tr("place_3")];
        for (p, label) in places.iter().enumerate() {
            fade(c, 8 + p, self.t);
            let cx = r.x + mw * (p as f32 + 0.5);
            let n = tour.online_podiums[p];
            medal(c, cx, oy + amy, am, Icon::Laurel, (n > 0).then_some(2 - p));
            c.g.text(&format!("{label} × {n}"), cx, oy + acy, TextOpts::body(16.0, if n > 0 { BRASS_HI } else { TEXT_FAINT }).center());
            c.g.pop();
        }
        fade(c, 11, self.t);
        widgets::stat_row(c, Rect::new(sx, oy + s1, sw, 50.0), Icon::Star, tr("arena_best_score"), &tour.online_arena_best.to_string());
        c.g.text(tr("online_arena_hint"), sx + sw * 0.5, oy + hy, TextOpts::body(15.0, TEXT_FAINT).style(Style::Italic).center());
        c.g.pop();
    }

    /// Personal bests: five record cards and the fastest win.
    fn my_records(&mut self, c: &mut Ctx, r: Rect) {
        use crate::progress::RecordKind;
        let rec = c.save.records.clone();
        let cards: [(Icon, RecordKind, Option<crate::save::Record>); 5] = [
            (Icon::Broom, RecordKind::EscovasMatch, rec.escovas_match.filter(|r| r.current())),
            (Icon::Sparkle, RecordKind::EscovasRound, rec.escovas_round),
            (Icon::Target, RecordKind::HighScore, rec.high_score.filter(|r| r.current())),
            (Icon::Crown, RecordKind::Margin, rec.margin.filter(|r| r.current())),
            (Icon::Flame, RecordKind::Streak, rec.streak),
        ];
        let gap = 14.0;
        let cw = (r.w - gap) * 0.5;
        let ch = 104.0;
        for (i, (icon, kind, best)) in cards.iter().enumerate() {
            let x = r.x + (i % 2) as f32 * (cw + gap);
            let y = r.y + (i / 2) as f32 * (ch + 12.0);
            let k = out_cubic((self.t - i as f32 * 0.03) / 0.3).clamp(0.0, 1.0);
            c.g.push_alpha(k);
            let cell = Rect::new(x, y + (1.0 - k) * 8.0, cw, ch);
            let value = best.as_ref().map(|b| b.value.to_string());
            let detail = match (kind, best) {
                (RecordKind::Streak, Some(_)) => trf("rec_current_streak", &[&c.save.stats.streak]),
                (_, Some(b)) => record_detail(c, b),
                _ => String::new(),
            };
            record_card(c, cell, *icon, &kind.label(), value.as_deref(), &detail);
            c.g.pop();
        }
        // the sixth slot: the fastest win (wins to other targets, from older versions, stay
        // in the save but are not comparable)
        let i = cards.len();
        let x = r.x + (i % 2) as f32 * (cw + gap);
        let y = r.y + (i / 2) as f32 * (ch + 12.0);
        let k = out_cubic((self.t - i as f32 * 0.03) / 0.3).clamp(0.0, 1.0);
        c.g.push_alpha(k);
        let cell = Rect::new(x, y + (1.0 - k) * 8.0, cw, ch);
        let best = rec.fastest.get(&escova_core::engine::TARGET);
        let value = best.map(|b| widgets::fmt_dur(b.value as i64));
        let detail = best.map(|b| record_detail(c, b)).unwrap_or_default();
        record_card(c, cell, Icon::Hourglass, tr("rec_fastest"), value.as_deref(), &detail);
        c.g.pop();
        let note_y = r.y + 3.0 * (ch + 12.0) + 14.0;
        if note_y < r.y + r.h - 10.0 {
            let note = tr("rec_note");
            let fs = c.g.fit(note, 15.0, Style::Italic, r.w);
            c.g.text(note, r.x + r.w * 0.5, note_y, TextOpts::body(fs, TEXT_FAINT).style(Style::Italic).center());
        }
    }

    fn public_stats(&mut self, c: &mut Ctx, r: Rect, p: &PublicProfile) {
        let total = p.wins + p.losses;
        let rate = if total > 0 { format!("{}%", (p.wins as f32 * 100.0 / total as f32).round()) } else { "–".into() };
        let rows: Vec<(Icon, &str, String)> = vec![
            (Icon::Laurel, tr("rating"), widgets::fmt_num(p.trophies as i64)),
            (Icon::Crown, tr("stat_best_rating"), widgets::fmt_num(p.best_trophies as i64)),
            (Icon::Swords, tr("stat_online_wins"), widgets::fmt_num(p.wins as i64)),
            (Icon::Target, tr("stat_winrate"), rate),
            (Icon::Broom, tr("stat_escovas"), widgets::fmt_num(p.escovas as i64)),
            (Icon::Flame, tr("stat_best_streak"), p.best_streak.to_string()),
            (Icon::Trophy, tr("arena_podiums"), format!("{} · {} · {}", p.arena_podiums[0], p.arena_podiums[1], p.arena_podiums[2])),
            (Icon::Hourglass, tr("arena_best_score"), p.arena_best.to_string()),
        ];
        self.grid(c, r, &rows);
    }

    fn grid(&mut self, c: &mut Ctx, r: Rect, rows: &[(Icon, &str, String)]) {
        let cols = 2;
        let gap = 14.0;
        let cw = (r.w - gap) / cols as f32;
        let (ch, vgap) = if c.g.compact() { (62.0, 8.0) } else { (74.0, 10.0) };
        for (i, (icon, label, value)) in rows.iter().enumerate() {
            let x = r.x + (i % cols) as f32 * (cw + gap);
            let y = r.y + (i / cols) as f32 * (ch + vgap);
            let k = out_cubic((self.t - i as f32 * 0.025) / 0.3);
            c.g.push_alpha(k.clamp(0.0, 1.0));
            widgets::stat_row(c, Rect::new(x, y + (1.0 - k) * 8.0, cw, ch), *icon, label, value);
            c.g.pop();
        }
    }

    fn country_picker(&mut self, c: &mut Ctx) -> bool {
        let (r, close) = widgets::modal(c, "country", 1100.0, widgets::on_phone(c, 720.0, 592.0), tr("country"), self.t);
        widgets::modal_begin(c, self.t);
        let view = Rect::new(r.x, r.y + 4.0, r.w, r.h - 4.0);
        let cols = 7;
        let cw = view.w / cols as f32;
        let ch = 92.0;
        let list = escova_art::COUNTRIES;
        let content = list.len().div_ceil(cols) as f32 * ch + 10.0;
        self.scroll.update(&mut c.ui, view, content, true);
        c.g.push_clip(view.x - 6.0, view.y, view.w + 12.0, view.h);
        let mut picked = None;
        for (i, code) in list.iter().enumerate() {
            let x = view.x + (i % cols) as f32 * cw;
            let y = view.y + (i / cols) as f32 * ch - self.scroll.off;
            if y + ch < view.y || y > view.y + view.h {
                continue;
            }
            let cell = Rect::new(x + 5.0, y + 5.0, cw - 10.0, ch - 10.0);
            let sel = c.save.profile.country == *code;
            let resp = widgets::pressable_begin(c, hid(&("cty", i)), cell, true);
            crate::a11y::role(crate::a11y::Role::Choice(sel));
            c.g.rrect(cell.x, cell.y, cell.w, cell.h, 8.0, hexa(0x000000, if sel { 0.4 } else { 0.18 + resp.hover_t * 0.1 }));
            c.g.stroke(cell.x, cell.y, cell.w, cell.h, 8.0, 1.0, if sel { BRASS } else { alpha(BRASS, 0.12 + resp.hover_t * 0.3) });
            widgets::flag(c, code, cell.x + cell.w * 0.5, cell.y + 32.0, 28.0);
            c.g.text(code, cell.x + cell.w * 0.5, cell.y + 66.0, TextOpts::body(16.0, if sel { BRASS_HI } else { TEXT_DIM }).style(Style::Black).center());
            widgets::pressable_end(c);
            if resp.clicked {
                picked = Some(code.to_string());
            }
        }
        c.g.pop_clip();
        widgets::modal_end(c);
        if let Some(code) = picked {
            c.save.profile.country = code;
            c.online.push_profile(&c.save);
            c.mark();
            self.picking_country = false;
            self.scroll = Scroll::new();
        } else if close {
            self.picking_country = false;
            self.scroll = Scroll::new();
        }
        !(self.only_country && !self.picking_country)
    }
}

/// An engraved medal: metal disc (bronze, silver, gold, or dark iron when not earned) with
/// the achievement's icon struck into it.
pub fn medal(c: &mut Ctx, cx: f32, cy: f32, d: f32, icon: Icon, tier: Option<usize>) {
    let r = d * 0.5;
    let (light, dark) = match tier {
        Some(t) => data::tier_metal(t),
        None => (hex(0x4a443c), hex(0x221e1a)),
    };
    c.g.circle(cx, cy + d * 0.04, r, hexa(0x000000, 0.45));
    c.g.circle(cx, cy, r, Fill::v(light, dark));
    c.g.circle(cx, cy, r * 0.84, Fill::v(mix(dark, light, 0.35), mix(light, dark, 0.25)));
    c.g.ring(cx, cy, r * 0.84, 1.0, alpha(darken(dark, 0.3), 0.8));
    c.g.ring(cx, cy, r - 0.75, 1.2, alpha(lighten(light, 0.2), 0.6));
    // milled edge
    for k in 0..36 {
        let a = k as f32 / 36.0 * std::f32::consts::TAU;
        let (s, co) = a.sin_cos();
        c.g.circle(cx + co * r * 0.92, cy + s * r * 0.92, d * 0.012, alpha(darken(dark, 0.2), 0.45));
    }
    let ink = if tier.is_some() { alpha(darken(dark, 0.45), 0.9) } else { alpha(hex(0x8a8070), 0.7) };
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy + 1.0, d * 0.42, alpha(lighten(light, 0.3), 0.35));
    c.art.draw_fit(&mut c.g, Art::Icon(icon), cx, cy, d * 0.42, ink);
}

/// Achievements as compact rows, two to a line: medal, name, goal, progress and the reward
/// (or its claim button). What can be claimed comes first, then the closest to the next
/// tier, and the finished ones last. With several to claim, a button over the list claims
/// them all at once.
pub fn achievements_grid(c: &mut Ctx, r: Rect, scroll: &mut Scroll, active: bool) {
    // a phone: one column of taller rows, in larger type (the list scrolls)
    let big = c.g.compact();
    let ready = c.save.ach_claimable();
    let r = if ready >= 2 {
        let bh = if big { 58.0 } else { 52.0 };
        let total: i64 = (0..ACHIEVEMENTS.len()).flat_map(|i| (c.save.ach_claimed(i)..c.save.ach_reached(i)).map(data::ach_reward)).sum();
        let label = trf("claim_all", &[&ready]);
        let bw = (c.g.measure_o(&label, &TextOpts::caps(16.0, TEXT).track(0.08)) + 64.0).clamp(260.0, r.w);
        let br = Rect::new(r.x + r.w * 0.5 - bw * 0.5, r.y, bw, bh);
        if widgets::button(c, "ach-claim-all", br, Btn::new(&label).brass().cost(total).size(16.0).pulse(true)) {
            claim_all(c, vec2(br.x + br.w * 0.5, br.y + br.h * 0.5));
        }
        Rect::new(r.x, r.y + bh + 12.0, r.w, r.h - bh - 12.0)
    } else {
        r
    };
    let cols = if r.w >= 620.0 && !big { 2 } else { 1 };
    let gap = 8.0;
    let cw = (r.w - gap * (cols - 1) as f32) / cols as f32;
    // row height, medal, text left, name (y, size), description (y, size), side, claim's text
    let (ch, ms, tl, ny, ns, dy, ds_, right, cs) =
        if big { (76.0, 56.0, 76.0, 21.0, 19.0, 45.0, 16.0, 136.0, 15.0) } else { (60.0, 46.0, 64.0, 17.0, 15.5, 35.0, 13.0, 96.0, 12.0) };
    // (group, -progress): claimable, in progress by how close, complete
    let mut order: Vec<(usize, u8, f32)> = (0..ACHIEVEMENTS.len())
        .map(|i| {
            let (claimed, reached) = (c.save.ach_claimed(i), c.save.ach_reached(i));
            let next = ACHIEVEMENTS[i].tiers[claimed.min(2)];
            let t = (c.save.ach_value(i) as f32 / next.max(1) as f32).min(1.0);
            (i, if reached > claimed { 0 } else if claimed >= 3 { 2 } else { 1 }, t)
        })
        .collect();
    order.sort_by(|a, b| a.1.cmp(&b.1).then(b.2.total_cmp(&a.2)).then(a.0.cmp(&b.0)));
    let rows = order.len().div_ceil(cols);
    let content = rows as f32 * (ch + gap) - gap;
    if active {
        scroll.update(&mut c.ui, r, content, true);
    }
    c.g.push_clip(r.x - 10.0, r.y, r.w + 20.0, r.h);
    let mut claim = None;
    for (k, &(i, group, t)) in order.iter().enumerate() {
        let a = &ACHIEVEMENTS[i];
        let x = r.x + (k % cols) as f32 * (cw + gap);
        let y = r.y + (k / cols) as f32 * (ch + gap) - scroll.off;
        if y > r.y + r.h || y + ch < r.y {
            continue;
        }
        let claimed = c.save.ach_claimed(i);
        let value = c.save.ach_value(i);
        let row = Rect::new(x, y, cw, ch);
        widgets::well(&mut c.g, row, 8.0);
        if group == 0 {
            c.g.stroke(row.x, row.y, row.w, row.h, 8.0, 1.0, alpha(BRASS_HI, 0.75));
        }
        let cy = y + ch * 0.5;
        c.g.push_alpha(if group == 2 { 0.7 } else { 1.0 });
        medal(c, x + tl * 0.5, cy, ms, a.icon, claimed.checked_sub(1));
        let tx = x + tl;
        let tw = cw - tl - right - 8.0;
        let name = tr(a.key);
        let fs = c.g.fit(name, ns, Style::Bold, tw - 54.0);
        c.g.text(name, tx, y + ny, TextOpts::body(fs, TEXT).style(Style::Bold).left());
        // the three tiers, after the name: struck in brass once claimed, lit while waiting to
        // be claimed, an empty socket still to reach
        let nw = c.g.measure(name, fs, Style::Bold);
        let reached = c.save.ach_reached(i);
        let quarter = std::f32::consts::FRAC_PI_4;
        for s in 0..3 {
            let (sx, sy) = (tx + nw + 16.0 + s as f32 * 14.0, y + ny);
            if s < claimed {
                c.g.rrect_rot(sx, sy, 8.0, 8.0, 1.0, quarter, Fill::v(BRASS_HI, BRASS));
            } else if s < reached {
                c.g.glow(sx, sy, 12.0, alpha(BRASS_HI, 0.35));
                c.g.stroke_rot(sx, sy, 7.5, 7.5, 1.0, quarter, 1.6, BRASS_HI);
            } else {
                c.g.rrect_rot(sx, sy, 7.5, 7.5, 1.0, quarter, hexa(0x000000, 0.35));
                c.g.stroke_rot(sx, sy, 7.5, 7.5, 1.0, quarter, 1.2, alpha(BRASS, 0.75));
            }
        }
        let desc = trf(a.desc, &[&widgets::fmt_num(a.tiers[claimed.min(2)] as i64)]);
        let ds = c.g.fit(&desc, ds_, Style::Regular, tw).max(if big { 13.0 } else { 10.5 });
        c.g.text(&desc, tx, y + dy, TextOpts::body(ds, TEXT_DIM).style(Style::Regular).left());
        widgets::bar_brass(&mut c.g, Rect::new(tx, y + ch - 13.0, tw, 5.0), if group == 2 { 1.0 } else { t });
        c.g.pop();
        let rx = x + cw - right * 0.5 - 6.0;
        if group == 0 {
            let br = Rect::new(x + cw - right - 4.0, y + 11.0, right - 6.0, ch - 22.0);
            if widgets::button(c, ("ach-claim", i), br, Btn::new(tr("claim")).brass().cost(data::ach_reward(claimed)).size(cs).pulse(true)) {
                claim = Some((i, vec2(x + tl * 0.5, cy)));
            }
        } else if group == 2 {
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), rx, cy, 22.0, alpha(BRASS, 0.8));
        } else {
            let next = a.tiers[claimed.min(2)];
            let label = format!("{} / {}", widgets::fmt_num(value.min(next) as i64), widgets::fmt_num(next as i64));
            let (ly, lsz, cy2, csz) = if big { (27.0, 18.0, 53.0, 16.0) } else { (22.0, 14.0, 42.0, 13.0) };
            let ls = c.g.fit(&label, lsz, Style::Bold, right - 10.0);
            c.g.text(&label, rx, y + ly, TextOpts::body(ls, TEXT).style(Style::Bold).center());
            let coins = widgets::fmt_num(data::ach_reward(claimed));
            let w = c.g.measure(&coins, csz, Style::Bold);
            c.art.draw_fit(&mut c.g, Art::Coin, rx - w * 0.5 - 4.0, y + cy2, csz + 2.0, WHITE);
            c.g.text(&coins, rx + 9.0, y + cy2, TextOpts::body(csz, TEXT_DIM).style(Style::Bold).center());
        }
    }
    c.g.pop_clip();
    scroll.hints(&mut c.g, Rect::new(r.x - 10.0, r.y, r.w + 20.0, r.h), [hexa(0x241e19, 0.95), hexa(0x1d1915, 0.95)], 2.0);
    if let Some((i, at)) = claim {
        let list = c.save.claim_ach(i);
        claim_feedback(c, tr("achievements"), at, list);
    }
}

/// Claims every achievement tier waiting to be, the way a claim of one is (its coins fly to
/// the counter), with their coins in one flight and one note of what was claimed.
fn claim_all(c: &mut Ctx, at: Vec2) {
    let (mut n, mut coins, mut rest) = (0u32, 0i64, vec![]);
    for i in 0..ACHIEVEMENTS.len() {
        loop {
            let list = c.save.claim_ach(i);
            if list.is_empty() {
                break;
            }
            n += 1;
            for rw in list {
                match rw {
                    Reward::Coins(k) => coins += k,
                    other => rest.push(other),
                }
            }
        }
    }
    if n == 0 {
        return;
    }
    if coins > 0 {
        rest.insert(0, Reward::Coins(coins));
    }
    claim_feedback(c, tr("achievements"), at, rest);
    c.ui.toast(trf("claimed_all", &[&n, &widgets::fmt_num(coins)]), ToastKind::Reward);
}

// ───────────────────────── item detail ─────────────────────────

pub struct ItemView {
    t: f32,
    item: Item,
}

pub fn equipped(c: &Ctx, it: Item) -> bool {
    let p = &c.save.profile;
    match it.kind {
        Kind::Back => p.back == it.id,
        Kind::Table => p.table == Some(it.id),
        Kind::Avatar => p.avatar == it.id,
        Kind::Frame => p.frame == it.id,
        Kind::Fx => p.fx == it.id,
        Kind::Deck => p.deck == it.id,
    }
}

/// Equips an owned item (a table toggles between itself and the venue's own).
pub fn equip(c: &mut Ctx, it: Item) {
    let on = equipped(c, it);
    let p = &mut c.save.profile;
    match it.kind {
        Kind::Back => p.back = it.id,
        Kind::Table => p.table = if on { None } else { Some(it.id) },
        Kind::Avatar => p.avatar = it.id,
        Kind::Frame => p.frame = it.id,
        Kind::Fx => p.fx = it.id,
        Kind::Deck => p.deck = it.id,
    }
    if it.kind == Kind::Deck {
        c.cards.set_deck(it.id);
    }
    c.sfx(Sfx::UiToggle);
    c.online.push_profile(&c.save);
    c.mark();
}

/// The word a deck needs on what its court cards are worth, as a string key: the decks with
/// French suits, and one whose courts the player has numbered 10, 11 and 12 (the modern
/// deck has numerals for courts).
fn court_note(c: &Ctx, id: u16) -> Option<&'static str> {
    if !data::numbers_courts(id) {
        Some("deck_french_note")
    } else if c.save.profile.spanish_decks.contains(&id) {
        Some(if id == 3 { "deck_modern_note" } else { "deck_spanish_note" })
    } else {
        None
    }
}

/// The choice of how `deck` numbers its courts: 8, 9 and 10, what they are worth, or 10, 11
/// and 12, the Spanish way. The deck's faces follow it at once, here and on the table.
fn court_numbers(c: &mut Ctx, deck: u16, r: Rect) {
    let spanish = c.save.profile.spanish_decks.contains(&deck);
    if let Some(i) = widgets::segmented(c, "deck-courts", r, &["8 · 9 · 10", "10 · 11 · 12"], spanish as usize) {
        if i == 1 {
            c.save.profile.spanish_decks.insert(deck);
        } else {
            c.save.profile.spanish_decks.remove(&deck);
        }
        c.cards.set_spanish(deck, i == 1);
        c.mark();
    }
}

/// Every card of a deck, a suit per row; the card under the pointer is shown large.
fn deck_sheet(c: &mut Ctx, deck: u16, r: Rect) {
    let (cols, rows) = (10.0, 4.0);
    let pad = 12.0;
    let ch = ((r.h - pad * 2.0) / rows - 6.0).min(((r.w - pad * 2.0) / cols - 6.0) / 0.64);
    let cw = ch * 0.64;
    let (gx, gy) = ((r.w - pad * 2.0 - cols * cw) / (cols - 1.0), (r.h - pad * 2.0 - rows * ch) / (rows - 1.0));
    let gx = gx.min(14.0);
    let x0 = r.x + (r.w - (cols * cw + (cols - 1.0) * gx)) * 0.5;
    let mut big = None;
    for slot in 0..40u8 {
        let (col, row) = ((slot % 10) as f32, (slot / 10) as f32);
        let (x, y) = (x0 + col * (cw + gx) + cw * 0.5, r.y + pad + row * (ch + gy) + ch * 0.5);
        let over = c.ui.over(Rect::new(x - cw * 0.5 - gx * 0.5, y - ch * 0.5 - gy * 0.5, cw + gx, ch + gy));
        c.g.soft_rect(x - cw * 0.5 + 1.0, y - ch * 0.5 + 3.0, cw, ch, cw * 0.08, 5.0, hexa(0x000000, 0.4));
        match c.cards.preview(deck, slot) {
            Some(t) => c.g.card_quad(&t, x, y, cw, ch, 0.0, 1.0, WHITE),
            None => c.g.rrect(x - cw * 0.5, y - ch * 0.5, cw, ch, cw * 0.08, hex(0xe9e2d0)),
        }
        if over {
            big = Some((slot, x, y));
        }
    }
    if let Some((slot, x, y)) = big
        && let Some(t) = c.cards.preview(deck, slot)
    {
        let h = (r.h - 16.0).min(300.0);
        let w = h * 0.64;
        // beside the small card, on the side with more room, kept inside the sheet
        let bx = if x < r.x + r.w * 0.5 { x + cw * 0.5 + 10.0 + w * 0.5 } else { x - cw * 0.5 - 10.0 - w * 0.5 };
        let by = y.clamp(r.y + 8.0 + h * 0.5, r.y + r.h - 8.0 - h * 0.5);
        c.g.soft_rect(bx - w * 0.5 + 3.0, by - h * 0.5 + 8.0, w, h, w * 0.08, 16.0, hexa(0x000000, 0.6));
        c.g.card_quad(&t, bx, by, w, h, 0.0, 1.0, WHITE);
        c.g.stroke(bx - w * 0.5, by - h * 0.5, w, h, w * 0.07, 1.5, alpha(BRASS_HI, 0.8));
    }
}

impl ItemView {
    pub fn new(c: &mut Ctx, item: Item) -> ItemView {
        if c.save.fresh.remove(&item) {
            c.mark();
        }
        ItemView { t: 0.0, item }
    }

    pub fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let it = self.item;
        let rar = it.rarity();
        // a phone's short screen: a smaller preview
        let short = c.g.compact();
        let deck = it.kind == Kind::Deck;
        let owned = c.save.owns(it);
        // a deck that numbers its courts has a row more, for the choice of their numbers: what
        // is under it comes down by `row`, and the dialog grows by `grow`
        let courts = deck && data::numbers_courts(it.id) && (owned || c.save.price_of(it, c.now).is_some());
        let (row, grow) = match (courts, short) {
            (false, _) => (0.0, 0.0),
            (true, true) => (34.0, 24.0),
            (true, false) => (40.0, 40.0),
        };
        let (r, close) = widgets::modal(c, "item", 720.0, if short { 592.0 } else { 640.0 } + grow, &it.name(), self.t);
        widgets::modal_begin(c, self.t);
        let cx = r.x + r.w * 0.5;
        // preview on the felt of a small table
        let (dh, ph) = if short { (290.0, 272.0) } else { (316.0, 300.0) };
        let pr = if deck { Rect::new(r.x, r.y + 4.0, r.w, dh) } else { Rect::new(cx - 180.0, r.y + 4.0, 360.0, ph) };
        widgets::well(&mut c.g, pr, 12.0);
        c.g.glow(cx, pr.y + pr.h * 0.5, 200.0, alpha(rar.color(), 0.12));
        // the piece shown whole, owned or not: this is where it is looked at before buying (a
        // faded one would show its layers through each other)
        if deck {
            deck_sheet(c, it.id, pr);
        } else {
            draw_item(c, it, cx, pr.y + pr.h * 0.5, if short { 226.0 } else { 250.0 });
        }
        // rarity and kind
        let y = pr.y + pr.h + if short { 30.0 } else { 34.0 };
        let line = format!("{}  ·  {}", up(rar.name()), up(it.kind.name()));
        c.g.text(&line, cx, y, TextOpts::caps(15.0, lighten(rar.color(), 0.2)).track(0.14));
        if courts {
            let h = if short { 34.0 } else { 38.0 };
            court_numbers(c, it.id, Rect::new(cx - 150.0, y + row - h * 0.5, 300.0, h));
        }
        // what is said under them
        let y = y + row;
        let by = r.y + r.h - 70.0;
        if owned {
            let on = equipped(c, it);
            let label = if on { tr("equipped") } else { tr("equip") };
            let btn = Btn::new(label).style(if on { BtnStyle::Dark } else { BtnStyle::Felt }).icon(if on { Icon::Check } else { Icon::Hand }).enabled(!on || it.kind == Kind::Table).size(20.0);
            if widgets::button(c, "item-equip", Rect::new(cx - 140.0, by, 280.0, 66.0), btn) {
                equip(c, it);
            }
            // (how a piece is earned or bought is no news once it is the player's)
            let note = match (it.kind, court_note(c, it.id)) {
                (Kind::Table, _) if !on => tr("table_hint"),
                (Kind::Table, _) => tr("table_unequip_hint"),
                (Kind::Deck, Some(key)) => tr(key),
                _ => tr("item_owned"),
            };
            let lines = c.g.wrap(note, 18.0, Style::Italic, r.w - 120.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, cx, y + 44.0 + i as f32 * 26.0, TextOpts::body(18.0, TEXT_DIM).style(Style::Italic).center());
            }
        } else if let Some(price) = c.save.price_of(it, c.now) {
            let full = it.price().unwrap_or(price);
            if price < full {
                let s = format!("{}  {}", tr("featured_today"), widgets::fmt_num(full));
                c.g.text(&s, cx, y + 44.0, TextOpts::body(18.0, BRASS).style(Style::Italic).center());
                let sw = c.g.measure(&widgets::fmt_num(full), 18.0, Style::Italic);
                let tw = c.g.measure(&s, 18.0, Style::Italic);
                c.g.rrect(cx + tw * 0.5 - sw, y + 44.0, sw, 1.2, 0.6, BRASS);
            } else {
                // the player is in the collection already: say how a piece for sale is had
                let note = tr(court_note(c, it.id).filter(|_| deck).unwrap_or("item_buy_hint"));
                let fs = c.g.fit(note, 18.0, Style::Italic, r.w - 40.0);
                c.g.text(note, cx, y + 44.0, TextOpts::body(fs, TEXT_DIM).style(Style::Italic).center());
            }
            let afford = c.save.coins >= price;
            let btn = Btn::new(tr("buy")).brass().cost(price).enabled(afford).size(18.0);
            if widgets::button(c, "item-buy", Rect::new(cx - 140.0, by - 6.0, 280.0, 74.0), btn)
                && c.save.buy(it, c.now) {
                    c.sfx(Sfx::Purchase);
                    c.fx.motes(cx, pr.y + pr.h * 0.5, 260.0, 18, hexa(0xffe7a0, 0.5));
                    c.fx.sparks(cx, pr.y + pr.h * 0.5, 18, BRASS_HI, 0.8);
                    equip(c, it);
                    c.toast(trf("bought_item", &[&it.name()]), ToastKind::Reward);
                    c.mark();
                }
            if !afford {
                c.g.text(&trn("need_coins", (price - c.save.coins) as u64, &[&widgets::fmt_num(price - c.save.coins)]), cx, by - 22.0, TextOpts::body(17.0, TEXT_FAINT).center());
            }
        } else {
            let src = it.source();
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), cx, y + 48.0, 30.0, TEXT_DIM);
            let lines = c.g.wrap(&src.describe(), 20.0, Style::Bold, r.w - 100.0);
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, cx, y + 88.0 + i as f32 * 28.0, TextOpts::body(20.0, TEXT).style(Style::Bold).center());
            }
            // (pieces won on the Journey: a way there)
            if matches!(src, Source::Venue(_) | Source::Stage(_) | Source::Hidden(_))
                && widgets::button(c, "item-journey", Rect::new(cx - 130.0, by, 260.0, 62.0), Btn::new(tr("journey")).icon(Icon::Map).size(18.0)) {
                    c.goto_page = Some(crate::scenes::home::Page::Journey);
                    widgets::modal_end(c);
                    return false;
                }
        }
        widgets::modal_end(c);
        !close
    }
}

/// "vs Nico · 21 pts · 3 Mar 2026" under a record.
fn record_detail(_c: &Ctx, r: &crate::save::Record) -> String {
    let mut parts = vec![];
    if !r.opponent.is_empty() {
        parts.push(trf("rec_vs", &[&r.opponent]));
    }
    if r.when > 0 {
        parts.push(widgets::fmt_date(r.when));
    }
    parts.join("  ·  ")
}

/// A record: icon, label in small capitals, the value large and where it was set.
fn record_card(c: &mut Ctx, r: Rect, icon: Icon, label: &str, value: Option<&str>, detail: &str) {
    widgets::well(&mut c.g, r, 8.0);
    let set = value.is_some();
    c.g.circle(r.x + 44.0, r.y + r.h * 0.5, 28.0, hexa(0x000000, 0.25));
    c.g.ring(r.x + 44.0, r.y + r.h * 0.5, 28.0, 1.0, alpha(BRASS, if set { 0.55 } else { 0.2 }));
    c.art.draw_fit(&mut c.g, Art::Icon(icon), r.x + 44.0, r.y + r.h * 0.5, 26.0, if set { BRASS_HI } else { alpha(BRASS, 0.45) });
    let lx = r.x + 88.0;
    let lw = r.w - 100.0;
    let lab = up(label);
    let o = TextOpts::caps(12.0, TEXT_DIM).left();
    c.g.text(&lab, lx, r.y + 26.0, o);
    match value {
        Some(v) => {
            c.g.text(v, lx, r.y + 58.0, TextOpts::label(30.0).left().color(BRASS_HI));
            if !detail.is_empty() {
                let fs = c.g.fit(detail, 14.0, Style::Regular, lw);
                c.g.text(detail, lx, r.y + 86.0, TextOpts::body(fs, TEXT_FAINT).style(Style::Regular).left());
            }
        }
        None => {
            c.g.text(tr("rec_none"), lx, r.y + 60.0, TextOpts::body(16.0, TEXT_FAINT).style(Style::Italic).left());
        }
    }
}
