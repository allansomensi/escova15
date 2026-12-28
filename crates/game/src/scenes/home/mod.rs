//! The home screen: the player's own card table. A fan of menu cards on the felt leads to
//! the Journey, quick matches, online play, the collection and the ranking; the day's
//! challenges are pinned below it. Journey, Collection and Ranking open as pages.

mod air;
mod alive;
mod collection;
mod guide;
mod journey;
mod ranking;
mod route;
mod table;

use escova_art::Icon;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::gfx::*;
use crate::i18n::{tr, trf};
use crate::online::MatchMsg;
use crate::overlays::{Overlay, ProfileView, VenueUnlock};
use crate::scenes::Go;
use crate::ui::anim::*;
use crate::ui::hid;
use crate::ui::widgets::{self, BtnStyle};
use crate::ui::ToastKind;

/// Height of the bar at the top of every page.
pub const TOP: f32 = 92.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Table,
    Journey,
    Collection,
    Ranking,
}

pub struct Home {
    page: Page,
    /// Page switch in progress: (target, 0..1 out, 1..2 in).
    switching: Option<(Page, f32)>,
    t: f32,
    refresh_t: f32,
    table: table::TablePage,
    journey: journey::JourneyPage,
    coll: collection::CollectionPage,
    rank: ranking::RankingPage,
    /// The guided tour of the menu, while it goes.
    guide: Option<guide::Guide>,
    /// The paused offline match: opponent and score [me, them].
    paused: Option<(String, [u32; 2])>,
}

impl Home {
    pub fn new(c: &mut Ctx) -> Home {
        let t = c.now;
        c.save.refresh_daily(t);
        for it in c.save.check_unlocks() {
            c.toast(trf("unlocked_item", &[&it.name()]), ToastKind::Reward);
        }
        c.mark();
        let page = c.goto_page.take().unwrap_or(Page::Table);
        let mut h = Home {
            page,
            switching: None,
            t: 0.0,
            refresh_t: 0.0,
            table: table::TablePage::new(),
            journey: journey::JourneyPage::new(),
            coll: collection::CollectionPage::new(),
            rank: ranking::RankingPage::new(),
            guide: None,
            paused: crate::suspend::load().map(|s| (s.out.opponent.clone(), s.score())),
        };
        if let Some((who, sc)) = &h.paused
            && !c.resume_offered
        {
            c.push(Overlay::confirm(tr("paused_match"), &trf("resume_q", &[who, &sc[0], &sc[1]]), crate::overlays::Action::Resume));
        }
        c.resume_offered = true;
        if page == Page::Ranking {
            h.rank.opened(c);
        }
        h
    }

    /// Whether this screen needs the online connection (ranking page open).
    pub fn online_busy(&self) -> bool {
        self.page == Page::Ranking
    }

    /// The sound of the place on screen: on the Journey's map, the venue in view.
    pub fn ambience(&self) -> Option<escova_sound::Ambience> {
        if self.page == Page::Journey { self.journey.ambience() } else { None }
    }

    /// Switches page with a short fade.
    pub fn open(&mut self, page: Page) {
        if page != self.page && self.switching.is_none() {
            self.switching = Some((page, 0.0));
        }
    }

    pub fn update(&mut self, c: &mut Ctx) {
        let dt = c.g.dt;
        self.t += dt;
        self.refresh_t += dt;
        // a new version came out (builds outside the Store): say so once, when nothing else is open
        if c.overlays.is_empty()
            && self.t > 1.0
            && let Some((v, url)) = c.save.updates.newer().map(|(v, u)| (v.to_string(), u.to_string()))
            && c.save.updates.seen != v
        {
            c.save.updates.seen = v.clone();
            c.mark();
            let text = trf("update_text", &[&v, &crate::app::version()]);
            c.push(Overlay::confirm(tr("update_title"), &text, crate::overlays::Action::Update(url)));
        }
        if self.refresh_t > 20.0 {
            self.refresh_t = 0.0;
            let t = c.now;
            c.save.refresh_daily(t);
        }
        if let Some(p) = c.goto_page.take() {
            self.open(p);
        }
        self.events(c);
        // page fade
        let mut alpha_k = 1.0;
        if let Some((to, k)) = self.switching {
            let nk = k + dt / 0.16;
            if k < 1.0 && nk >= 1.0 {
                self.page = to;
                if to == Page::Ranking {
                    self.rank.opened(c);
                }
                if to == Page::Journey {
                    self.journey.opened();
                }
            }
            self.switching = if nk >= 2.0 { None } else { Some((to, nk)) };
            alpha_k = if nk < 1.0 { 1.0 - in_out_cubic(nk) } else { in_out_cubic(nk - 1.0) };
        }
        let busy = self.switching.is_some();
        if busy {
            c.ui.push_layer();
            c.ui.pop_layer();
        }
        let nav = match self.page {
            Page::Table => self.table.update(c, alpha_k),
            Page::Journey => self.journey.update(c, alpha_k),
            Page::Collection => self.coll.update(c, alpha_k),
            Page::Ranking => self.rank.update(c, alpha_k),
        };
        // the pages do not share a background (felt, map, shelves): a veil of the table's
        // dark wood closes over one and opens on the other, so the swap is never a cut
        if busy && alpha_k < 1.0 {
            let (w, h) = (c.g.w, c.g.h);
            c.g.rrect(-20.0, -20.0, w + 40.0, h + 40.0, 0.0, Color::new(0.055, 0.043, 0.035, 1.0 - alpha_k));
        }
        if let Some(p) = nav {
            self.open(p);
        }
        // the paused match may be gone (given up from the tournament page): no pill for it
        if self.paused.is_some() && crate::suspend::paused_mode().is_none() {
            self.paused = None;
        }
        if self.page == Page::Table && self.switching.is_none() {
            self.paused_pill(c, alpha_k);
            if self.guide.is_none() && self.t > 0.9 && c.overlays.is_empty() && c.next.is_none() {
                self.guide = guide::Guide::due(c);
            }
            if let Some(g) = &mut self.guide
                && !g.update(c, &self.table.spots)
            {
                self.guide = None;
            }
        }
        // arrivals bump the coin counter
        for a in std::mem::take(&mut c.fx.arrivals) {
            if a == Art::Coin {
                c.ui.kick(hid(&("coins", "top")) ^ 2, 3.0);
            }
        }
    }

    /// The paused match waits in the middle of the top bar.
    fn paused_pill(&mut self, c: &mut Ctx, a: f32) {
        let Some((who, sc)) = self.paused.clone() else { return };
        let k = out_cubic((self.t - 0.3) / 0.4) * a;
        if k <= 0.0 {
            return;
        }
        let label = tr("resume_match");
        let detail = format!("{}  {}–{}", trf("rec_vs", &[&who]), sc[0], sc[1]);
        let lw = c.g.measure_o(&crate::i18n::up(label), &TextOpts::caps(14.0, BRASS_HI));
        let dw = c.g.measure(&detail, 15.0, Style::Bold).min(220.0);
        let w = 76.0 + lw.max(dw);
        let r = Rect::new(c.g.w * 0.5 - w * 0.5, TOP * 0.5 - 30.0, w, 60.0);
        c.g.push_alpha(k);
        let resp = widgets::pressable_begin(c, hid("paused-pill"), r, true);
        let pulse = 0.5 + 0.5 * (self.t * 2.4).sin();
        c.g.glow(r.x + r.w * 0.5, r.y + r.h * 0.5, w * 0.7, hexa(0xffe0a0, 0.04 + 0.04 * pulse));
        c.g.rrect(r.x, r.y, r.w, r.h, 30.0, Fill::v(hex(0x245c43), hex(0x133827)));
        c.g.stroke(r.x, r.y, r.w, r.h, 30.0, 1.2, alpha(BRASS, 0.55 + 0.3 * resp.hover_t));
        c.g.circle(r.x + 30.0, r.y + 30.0, 19.0, hexa(0x000000, 0.25));
        c.art.draw_fit(&mut c.g, Art::Icon(escova_art::Icon::Play), r.x + 31.0, r.y + 30.0, 18.0, BRASS_HI);
        c.g.text(&crate::i18n::up(label), r.x + 60.0, r.y + 20.0, TextOpts::caps(14.0, BRASS_HI).left());
        let fs = c.g.fit(&detail, 15.0, Style::Bold, w - 76.0);
        c.g.text(&detail, r.x + 60.0, r.y + 41.0, TextOpts::body(fs, TEXT_DIM).left());
        widgets::pressable_end(c);
        c.g.pop();
        if resp.clicked {
            c.ui.sound(crate::ui::UiSound::Tap);
            c.go(Go::Resume);
        }
    }

    /// Online messages and celebrations that arrive while on the menu.
    fn events(&mut self, c: &mut Ctx) {
        // a match resumed after reconnecting, or started from a room
        let start = c.online.inbox.iter().any(|m| matches!(m, MatchMsg::Start { .. } | MatchMsg::Resume { .. }));
        let searching = c.overlays.iter().any(|o| o.online_busy());
        if start && !searching {
            c.go(Go::Online);
        }
        // a result for a match that ended while we were away
        while let Some(pos) = c.online.inbox.iter().position(|m| matches!(m, MatchMsg::Over(_))) {
            if start {
                break;
            }
            if let Some(MatchMsg::Over(r)) = c.online.inbox.remove(pos) {
                if r.trophy_delta < 0 {
                    c.toast(trf("abandoned_result", &[&(-r.trophy_delta)]), ToastKind::Bad);
                } else if r.trophy_delta > 0 {
                    c.toast(trf("away_win", &[&r.trophy_delta]), ToastKind::Good);
                }
                c.save.online.trophies = r.trophies;
                c.mark();
            }
        }
        // drop stale game events (match over / left)
        if !start && !c.online.in_match {
            c.online.inbox.retain(|m| matches!(m, MatchMsg::Over(_)));
        }
        // a podium in an online Arena event that ended
        while let Some((place, points)) = c.online.podiums.pop_front() {
            c.toast(trf("arena_podium_toast", &[&place, &points]), ToastKind::Reward);
            c.sfx(escova_sound::Sfx::LevelUp);
            c.fx.confetti(c.g.w * 0.5, c.g.h * 0.3, 60, crate::data::fx_palette(0), 0.8);
        }
        // a new league pays its reward once
        for (tier, coins) in c.save.check_leagues() {
            c.toast(trf("league_reward", &[&crate::data::league_name(tier), &widgets::fmt_num(coins)]), ToastKind::Reward);
            let from = vec2(c.g.w * 0.5, c.g.h * 0.5);
            c.fx.fly(from, c.coins_pos, 10, Art::Coin, 40.0);
            c.mark();
        }
        if c.overlays.is_empty() {
            while let Some(e) = c.online.take_error() {
                c.toast(crate::online::error_text(e), ToastKind::Bad);
            }
            if c.online.replaced {
                c.online.replaced = false;
                c.toast(tr("err_replaced"), ToastKind::Bad);
            }
            // The Legend's exclusive card back, presented once
            let legend = crate::data::Item::new(crate::data::Kind::Back, crate::data::LEGEND_BACK);
            if c.save.owns(legend) && c.save.hints.insert("legend_gift".into()) {
                c.mark();
                c.push(Overlay::rewards(tr("legend_gift"), vec![crate::progress::Reward::Item { item: legend, dup: 0 }]));
            }
            // the end of a Cup or an Arena, shown once
            let cup_end = c.save.tour.cup.as_ref().is_some_and(|x| x.unseen);
            let arena_end = c.save.tour.arena.as_ref().is_some_and(|a| a.over && !a.shown);
            if (cup_end || arena_end) && self.t > 0.5 {
                c.push(Overlay::Practice(Box::new(crate::overlays::PracticeSetup::at(if cup_end { 1 } else { 2 }))));
                return;
            }
            // a new Journey venue opened
            let venue = c.save.journey.venue();
            if venue > c.save.journey.seen_venue {
                c.save.journey.seen_venue = venue;
                c.mark();
                c.push(Overlay::Venue(Box::new(VenueUnlock::new(venue))));
            }
        }
    }
}

// ───────────────────────── shared pieces ─────────────────────────

/// Coin counter in a recessed pill whose right edge is at `right`. Returns true if clicked.
pub fn coin_pill(c: &mut Ctx, right: f32, cy: f32) -> bool {
    let tw = c.g.measure(&widgets::fmt_num(c.save.coins), 22.0, Style::Black);
    let w = (tw + 72.0).max(132.0);
    let r = Rect::new(right - w, cy - 22.0, w, 44.0);
    let resp = c.ui.interact(hid("coin-pill"), r, true);
    if crate::a11y::on() {
        crate::a11y::name(&trf("a11y_coins_have", &[&widgets::fmt_num(c.save.coins)]));
    }
    c.g.rrect(r.x, r.y, r.w, r.h, 22.0, hexa(0x000000, 0.35 + resp.hover_t * 0.1));
    c.g.stroke(r.x, r.y, r.w, r.h, 22.0, 1.0, alpha(BRASS, 0.35 + resp.hover_t * 0.35));
    widgets::coins(c, "top", r.x + 10.0, cy, c.save.coins, 22.0);
    c.coins_pos = vec2(r.x + 24.0, cy);
    if resp.clicked {
        c.ui.sound(crate::ui::UiSound::Tap);
    }
    resp.clicked
}

/// Top bar of a page: back button, serif title, optional right-side text. Returns true when
/// going back.
pub fn page_bar(c: &mut Ctx, title: &str) -> bool {
    let w = c.g.w;
    c.g.rrect(-10.0, -10.0, w + 20.0, TOP + 10.0, 0.0, Fill::v(hexa(0x0c0907, 0.75), hexa(0x0c0907, 0.35)));
    c.g.rrect(-10.0, TOP, w + 20.0, 1.0, 0.0, Fill::h(alpha(BRASS, 0.0), alpha(BRASS, 0.35)));
    c.g.rrect(w * 0.5, TOP, w * 0.5 + 10.0, 1.0, 0.0, Fill::h(alpha(BRASS, 0.35), alpha(BRASS, 0.0)));
    let back = crate::app::back_button(c, "page-back");
    c.g.text(title, w * 0.5, TOP * 0.5, TextOpts::title(36.0));
    back || c.ui.back_pressed()
}

/// Settings and achievements buttons plus the coin pill, top right. Returns true when the
/// coins were clicked.
pub fn top_right(c: &mut Ctx) -> bool {
    let w = c.g.w;
    if widgets::icon_button(c, "home-quit", w - 46.0, TOP * 0.5, 50.0, Icon::Exit, BtnStyle::Dark) {
        ask_quit(c);
    }
    if widgets::icon_button(c, "home-settings", w - 106.0, TOP * 0.5, 50.0, Icon::Gear, BtnStyle::Dark) {
        c.push(Overlay::settings_home());
    }
    if widgets::icon_button(c, "home-ach", w - 166.0, TOP * 0.5, 50.0, Icon::Medal, BtnStyle::Dark) {
        c.push(Overlay::Profile(Box::new(ProfileView::achievements())));
    }
    let n = c.save.ach_claimable();
    if n > 0 {
        widgets::dot(&mut c.g, w - 148.0, TOP * 0.5 - 20.0, n);
    }
    coin_pill(c, w - 206.0, TOP * 0.5)
}

/// Closes the game (the save is written on the way out), asking first unless the player
/// turned the question off in the settings.
pub fn ask_quit(c: &mut Ctx) {
    if !c.save.settings.confirm_exit {
        c.quit = true;
    } else if !c.overlays.iter().any(|o| matches!(o, Overlay::Confirm(_))) {
        c.push(Overlay::confirm(tr("quit_game"), tr("quit_q"), crate::overlays::Action::Quit));
    }
}
