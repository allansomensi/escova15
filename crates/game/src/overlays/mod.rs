//! Dialogs and full-screen layers drawn above any scene.

mod album;
mod arena;
mod cloud;
mod invite;
mod leagues;
mod online;
mod play;
mod players;
mod profile;
mod settings;
mod tour;

use escova_art::Icon;
use escova_sound::Sfx;
use macroquad::prelude::*;

use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, Item, Kind, Rarity};
use crate::gfx::*;
use crate::i18n::tr;
use crate::progress::Reward;
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};

pub use album::Album;
pub use arena::ArenaView;
pub use cloud::{CloudChoice, CloudView};
pub use invite::InviteView;
pub use leagues::LeagueRoad;
pub use online::{connection_status, OnlineMenu, RoomView, Search};
pub use play::{hand_choice, PracticeSetup, StageInfo, VenueUnlock};
pub use players::PlayersView;
pub use profile::{equipped, medal, ItemView, ProfileView};
pub use settings::SettingsView;
pub use tour::table_tag;

pub enum Overlay {
    Rewards(RewardsView),
    Settings(Box<SettingsView>),
    Profile(Box<ProfileView>),
    Item(Box<ItemView>),
    Confirm(Box<Confirm>),
    Online(Box<OnlineMenu>),
    Arena(Box<ArenaView>),
    Search(Box<Search>),
    Room(Box<RoomView>),
    Practice(Box<PracticeSetup>),
    Stage(Box<StageInfo>),
    Venue(Box<VenueUnlock>),
    Info(Box<InfoView>),
    Leagues(Box<LeagueRoad>),
    Album(Box<Album>),
    Cloud(Box<CloudView>),
    CloudChoice(Box<CloudChoice>),
    Players(Box<PlayersView>),
    Invite(Box<InviteView>),
}

impl Overlay {
    pub fn rewards(title: &str, list: Vec<Reward>) -> Overlay {
        Overlay::Rewards(RewardsView { title: title.to_string(), list, t: 0.0 })
    }
    pub fn settings() -> Overlay {
        Overlay::Settings(Box::new(SettingsView::new()))
    }
    pub fn settings_home() -> Overlay {
        Overlay::Settings(Box::new(SettingsView::home()))
    }
    pub fn info(title: &str, text: &str) -> Overlay {
        Overlay::Info(Box::new(InfoView { title: title.to_string(), text: text.to_string(), t: 0.0, scroll: crate::ui::Scroll::new() }))
    }
    pub fn cloud() -> Overlay {
        Overlay::Cloud(Box::new(CloudView::new()))
    }
    /// The account dialog on "sign in".
    pub fn sign_in() -> Overlay {
        Overlay::Cloud(Box::new(CloudView::sign_in()))
    }
    pub fn cloud_choice(remote: escova_core::protocol::CloudSave, local: &crate::save::Save) -> Overlay {
        Overlay::CloudChoice(Box::new(CloudChoice::new(remote, local)))
    }
    pub fn players() -> Overlay {
        Overlay::Players(Box::new(PlayersView::new()))
    }
    pub fn leagues() -> Overlay {
        Overlay::Leagues(Box::new(LeagueRoad::new()))
    }
    pub fn confirm(title: &str, text: &str, action: Action) -> Overlay {
        Overlay::Confirm(Box::new(Confirm { title: title.to_string(), text: text.to_string(), action, t: 0.0 }))
    }

    /// Updates and draws. Returns false when the overlay closes.
    pub fn update(&mut self, c: &mut Ctx) -> bool {
        match self {
            Overlay::Rewards(o) => o.update(c),
            Overlay::Settings(o) => o.update(c),
            Overlay::Profile(o) => o.update(c),
            Overlay::Item(o) => o.update(c),
            Overlay::Confirm(o) => o.update(c),
            Overlay::Online(o) => o.update(c),
            Overlay::Arena(o) => o.update(c),
            Overlay::Search(o) => o.update(c),
            Overlay::Room(o) => o.update(c),
            Overlay::Practice(o) => o.update(c),
            Overlay::Stage(o) => o.update(c),
            Overlay::Album(o) => o.update(c),
            Overlay::Venue(o) => o.update(c),
            Overlay::Info(o) => o.update(c),
            Overlay::Leagues(o) => o.update(c),
            Overlay::Cloud(o) => o.update(c),
            Overlay::CloudChoice(o) => o.update(c),
            Overlay::Players(o) => o.update(c),
            Overlay::Invite(o) => o.update(c),
        }
    }

    pub fn online_busy(&self) -> bool {
        matches!(self, Overlay::Online(_) | Overlay::Arena(_) | Overlay::Search(_) | Overlay::Room(_) | Overlay::Cloud(_) | Overlay::CloudChoice(_) | Overlay::Players(_) | Overlay::Invite(_))
    }
}

// ───────────────────────── item drawing ─────────────────────────

/// Draws an item preview fitted in a box of `size` centered at (cx, cy).
pub fn draw_item(c: &mut Ctx, it: Item, cx: f32, cy: f32, size: f32) {
    match it.kind {
        Kind::Back => {
            let h = size * 0.9;
            let w = h * 0.64;
            let px = c.g.len(h) * c.g.dpi;
            let tex = data::back_art(it.id).and_then(|a| c.art.get(a, px).cloned());
            c.g.soft_rect_rot(cx + 3.0, cy + 6.0, w, h, w * 0.08, 0.0, 10.0, hexa(0x000000, 0.45));
            if let Some(t) = tex {
                c.g.card_quad(&t, cx, cy, w, h, 0.0, 1.0, WHITE);
            }
        }
        Kind::Deck => {
            // three faces fanned: the seven of coins in front
            let h = size * 0.74;
            let w = h * 0.64;
            for (k, slot) in [(-1.0f32, 19u8), (1.0, 20), (0.0, 6)] {
                let (x, y, rot) = (cx + k * w * 0.52, cy + k.abs() * h * 0.07, k * 0.2);
                c.g.soft_rect_rot(x + 2.0, y + 5.0, w, h, w * 0.08, rot, 9.0, hexa(0x000000, 0.4));
                match c.cards.preview(it.id, slot) {
                    Some(t) => c.g.card_quad(&t, x, y, w, h, rot, 1.0, WHITE),
                    None => c.g.rrect_rot(x, y, w, h, w * 0.08, rot, hex(0xe9e2d0)),
                }
            }
        }
        Kind::Table => {
            let t = &data::TABLES[(it.id as usize).min(data::TABLES.len() - 1)];
            let w = size * 0.96;
            let h = size * 0.64;
            let rail = h * 0.09;
            c.g.soft_rect(cx - w * 0.5, cy - h * 0.5 + 6.0, w, h, h * 0.22, 12.0, hexa(0x000000, 0.5));
            c.g.rrect(cx - w * 0.5, cy - h * 0.5, w, h, h * 0.22, Fill::v(lighten(t.rail, 0.12), darken(t.rail, 0.2)));
            c.g.stroke(cx - w * 0.5 + rail * 0.55, cy - h * 0.5 + rail * 0.55, w - rail * 1.1, h - rail * 1.1, h * 0.18, 1.0, alpha(BRASS, 0.7));
            c.g.felt_round(cx - w * 0.5 + rail, cy - h * 0.5 + rail, w - rail * 2.0, h - rail * 2.0, h * 0.15, &t.felt);
            match t.venue {
                Some(v) => c.art.draw(&mut c.g, Art::Venue(v), cx, cy, h * 0.6, alpha(WHITE, 0.85)),
                None => c.art.draw_fit(&mut c.g, Art::Icon(Icon::Cards), cx, cy, h * 0.4, alpha(BRASS_HI, 0.6)),
            }
        }
        Kind::Avatar => {
            c.g.circle(cx, cy + size * 0.03, size * 0.4, hexa(0x000000, 0.4));
            data::draw_avatar(c, it.id, cx, cy, size * 0.76);
            c.g.ring(cx, cy, size * 0.38, 1.5, alpha(BRASS, 0.8));
        }
        Kind::Frame => {
            c.g.circle(cx, cy, size * 0.36, Fill::v(hex(0x3a322a), hex(0x1e1915)));
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::User), cx, cy + size * 0.02, size * 0.4, alpha(TEXT_DIM, 0.45));
            c.art.draw(&mut c.g, Art::Frame(it.id), cx, cy, size * 0.96, WHITE);
        }
        Kind::Fx => {
            let pal = data::fx_palette(it.id);
            let r = size * 0.4;
            c.g.circle(cx, cy, r, Fill::v(hex(0x1f5c43), hex(0x0f3527)));
            c.g.ring(cx, cy, r, 1.5, alpha(BRASS, 0.7));
            for k in 0..12 {
                let a = k as f32 * std::f32::consts::FRAC_PI_6 + c.g.t * 0.35;
                let d = r * (0.48 + 0.28 * ((k * 7) % 3) as f32 / 2.0);
                let col = hex(pal[k % pal.len()]);
                c.g.rrect_rot(cx + a.cos() * d, cy + a.sin() * d, size * 0.06, size * 0.035, 1.5, a * 2.0, col);
            }
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Broom), cx, cy, size * 0.34, BRASS_HI);
        }
    }
}

/// Collection tile: preview, name and its state (equipped, price, lock, new).
pub fn item_tile(c: &mut Ctx, it: Item, r: Rect, hover: f32) {
    let owned = c.save.owns(it);
    let on = owned && equipped(c, it);
    let fresh = c.save.fresh.contains(&it);
    let rar = it.rarity();
    widgets::tile(&mut c.g, r, if on { BRASS_HI } else { alpha(rar.color(), 0.75) }, hover);
    // rarity hairline at the top
    c.g.rrect(r.x + 12.0, r.y + 6.0, r.w - 24.0, 2.0, 1.0, Fill::h(alpha(rar.color(), 0.0), rar.color()));
    c.g.rrect(r.x + r.w * 0.5, r.y + 6.0, r.w * 0.5 - 12.0, 2.0, 1.0, Fill::h(rar.color(), alpha(rar.color(), 0.0)));
    let size = r.w.min(r.h - 52.0) * 0.86;
    if !owned {
        c.g.push_alpha(0.55);
    }
    draw_item(c, it, r.x + r.w * 0.5, r.y + (r.h - 50.0) * 0.5 + 6.0, size);
    if !owned {
        c.g.pop();
    }
    let name = it.name();
    let fs = c.g.fit(&name, 16.0, Style::Bold, r.w - 16.0);
    c.g.text(&name, r.x + r.w * 0.5, r.y + r.h - 38.0, TextOpts::body(fs, TEXT).style(Style::Bold).center());
    let sy = r.y + r.h - 16.0;
    if on {
        let o = TextOpts::caps(12.0, BRASS_HI);
        let w = c.g.measure_o(tr("equipped"), &o);
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), r.x + r.w * 0.5 - w * 0.5 - 10.0, sy, 16.0, BRASS_HI);
        c.g.text(tr("equipped"), r.x + r.w * 0.5 + 8.0, sy, o);
    } else if owned {
        c.g.text(tr("owned"), r.x + r.w * 0.5, sy, TextOpts::caps(12.0, TEXT_FAINT));
    } else if let Some(price) = c.save.price_of(it, c.now) {
        let s = widgets::fmt_num(price);
        let w = c.g.measure(&s, 16.0, Style::Black);
        let x0 = r.x + r.w * 0.5 - (w + 22.0) * 0.5;
        c.art.draw_fit(&mut c.g, Art::Coin, x0 + 8.0, sy, 18.0, WHITE);
        let col = if c.save.coins >= price { BRASS_HI } else { TEXT_DIM };
        c.g.text(&s, x0 + 22.0, sy, TextOpts::body(16.0, col).style(Style::Black).left());
    } else {
        c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), r.x + r.w * 0.5, sy, 16.0, TEXT_FAINT);
    }
    if fresh {
        widgets::tag(&mut c.g, r.x + r.w - 32.0, r.y + 20.0, tr("new"), WINE, 0.0);
    }
}

/// A reward as a tile (reward popups).
pub fn reward_tile(c: &mut Ctx, r: &Reward, cx: f32, cy: f32, size: f32) {
    let rect = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size * 1.12);
    match r {
        Reward::Item { item, dup } => {
            widgets::tile(&mut c.g, rect, item.rarity().color(), 0.0);
            draw_item(c, *item, cx, rect.y + rect.h * 0.42, size * 0.72);
            let name = item.name();
            let fs = c.g.fit(&name, 16.0, Style::Bold, size - 14.0);
            c.g.text(&name, cx, rect.y + rect.h - 22.0, TextOpts::body(fs, TEXT).style(Style::Bold).center());
            if *dup > 0 {
                let s = format!("+{}", widgets::fmt_num(*dup));
                widgets::sheet(&mut c.g, Rect::new(cx - 52.0, rect.y + rect.h + 6.0, 104.0, 30.0), 6.0);
                c.art.draw_fit(&mut c.g, Art::Coin, cx - 30.0, rect.y + rect.h + 21.0, 20.0, WHITE);
                c.g.text(&s, cx + 8.0, rect.y + rect.h + 21.0, TextOpts::body(17.0, TEXT_DARK).style(Style::Black).center());
            }
        }
        Reward::Coins(n) => {
            widgets::tile(&mut c.g, rect, BRASS, 0.0);
            c.art.draw_fit(&mut c.g, Art::Coin, cx, rect.y + rect.h * 0.42, size * 0.5, WHITE);
            c.g.text(&format!("+{}", widgets::fmt_num(*n)), cx, rect.y + rect.h - 22.0, TextOpts::label(20.0).color(BRASS_HI));
        }
        Reward::Xp(n) => {
            widgets::tile(&mut c.g, rect, BRASS, 0.0);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Star), cx, rect.y + rect.h * 0.42, size * 0.42, BRASS_HI);
            c.g.text(&format!("+{n} XP"), cx, rect.y + rect.h - 22.0, TextOpts::label(20.0));
        }
    }
}

// ───────────────────────── rewards popup ─────────────────────────

pub struct RewardsView {
    pub title: String,
    pub list: Vec<Reward>,
    pub t: f32,
}

impl RewardsView {
    fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let list = self.list.clone();
        let n = list.len().max(1);
        let cols = n.min(5);
        let rows = n.div_ceil(cols);
        let cell = 168.0;
        let w = (cols as f32 * cell + 100.0).max(560.0);
        let h = rows as f32 * (cell + 40.0) + 210.0;
        let (r, close) = widgets::modal(c, "rewards", w, h, &self.title, self.t);
        widgets::modal_begin(c, self.t);
        for (i, rw) in list.iter().enumerate() {
            let at = 0.2 + i as f32 * 0.12;
            if self.t < at {
                continue;
            }
            let k = out_cubic((self.t - at) / 0.35);
            let cx = r.x + r.w * 0.5 + ((i % cols) as f32 - (cols as f32 - 1.0) * 0.5) * cell;
            let cy = r.y + 70.0 + (i / cols) as f32 * (cell + 40.0);
            if self.t - c.g.dt < at {
                c.sfx(match rw {
                    Reward::Item { item, .. } => match item.rarity() {
                        Rarity::Common => Sfx::RevealCommon,
                        Rarity::Rare => Sfx::RevealRare,
                        Rarity::Epic => Sfx::RevealEpic,
                        Rarity::Legendary => Sfx::RevealLegendary,
                    },
                    _ => Sfx::Claim,
                });
                if let Reward::Item { item, .. } = rw
                    && item.rarity() >= Rarity::Epic {
                        c.fx.motes(cx, cy, 160.0, 14, alpha(item.rarity().color(), 0.5));
                    }
            }
            c.g.push_alpha(k);
            c.g.push_offset(0.0, (1.0 - k) * 18.0);
            reward_tile(c, rw, cx, cy, 140.0);
            c.g.pop();
            c.g.pop();
        }
        let done = widgets::button(c, "rewards-ok", Rect::new(r.x + r.w * 0.5 - 120.0, r.y + r.h - 64.0, 240.0, 64.0), Btn::new(tr("collect")).brass().size(20.0));
        widgets::modal_end(c);
        !(close || done)
    }
}

// ───────────────────────── confirm ─────────────────────────

#[derive(Clone, Debug)]
pub enum Action {
    /// Replace a daily challenge with another one.
    RerollQuest(usize),
    /// Close the game.
    Quit,
    /// Pick up the paused offline match.
    Resume,
    /// Open the download page of a new version.
    Update(String),
    /// Start another match, giving up the paused tournament match.
    Replace(Box<crate::scenes::Go>),
    /// Leave the account on this device.
    SignOut,
}

impl Action {
    /// Text of the button that carries the action out.
    fn verb(&self) -> &'static str {
        match self {
            Action::Quit => tr("quit"),
            Action::Resume => tr("resume"),
            Action::Update(_) => tr("download"),
            Action::Replace(_) => tr("play"),
            Action::SignOut => tr("sign_out"),
            _ => tr("confirm"),
        }
    }

    /// Text of the button that closes without acting.
    fn dismiss(&self) -> &'static str {
        match self {
            Action::Update(_) => tr("later"),
            _ => tr("cancel"),
        }
    }
}

pub struct Confirm {
    pub title: String,
    pub text: String,
    pub action: Action,
    pub t: f32,
}

impl Confirm {
    fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        // as tall as its text: a short question is not lost in an empty box
        let w = 600.0;
        let lines = c.g.wrap(&self.text, 21.0, Style::Regular, w - 64.0 - 40.0);
        let chrome = if c.g.compact() { 72.0 + 22.0 } else { 96.0 + 28.0 };
        let h = (chrome + 30.0 + lines.len() as f32 * 30.0 + 36.0 + 66.0).clamp(260.0, 340.0);
        let (r, close) = widgets::modal(c, "confirm", w, h, &self.title, self.t);
        widgets::modal_begin(c, self.t);
        for (i, l) in lines.iter().enumerate() {
            c.g.text(l, r.x + r.w * 0.5, r.y + 30.0 + i as f32 * 30.0, TextOpts::body(21.0, TEXT).style(Style::Regular).center());
        }
        let bw = 220.0;
        let no = widgets::button(c, "confirm-no", Rect::new(r.x + r.w * 0.5 - bw - 10.0, r.y + r.h - 64.0, bw, 62.0), Btn::new(self.action.dismiss()).size(18.0));
        let yes = widgets::button(c, "confirm-yes", Rect::new(r.x + r.w * 0.5 + 10.0, r.y + r.h - 64.0, bw, 62.0), Btn::new(self.action.verb()).brass().size(18.0));
        widgets::modal_end(c);
        if yes {
            perform(c, self.action.clone());
            return false;
        }
        !(close || no)
    }
}

/// Executes a confirmed action.
pub fn perform(c: &mut Ctx, a: Action) {
    match a {
        Action::RerollQuest(i) => {
            if c.save.reroll_quest(i) {
                c.sfx(Sfx::Whoosh);
                c.mark();
            }
        }
        Action::Quit => c.quit = true,
        Action::Resume => c.go(crate::scenes::Go::Resume),
        Action::Update(url) => crate::update::open_url(&url),
        Action::Replace(to) => {
            if c.next.is_none() {
                c.next = Some(*to);
            }
        }
        Action::SignOut => cloud::sign_out(c),
    }
}

// ───────────────────────── info ─────────────────────────

pub struct InfoView {
    pub title: String,
    pub text: String,
    pub t: f32,
    pub scroll: crate::ui::Scroll,
}

impl InfoView {
    fn update(&mut self, c: &mut Ctx) -> bool {
        self.t += c.g.dt;
        let w = 860.0;
        // the sheet inside the modal is `w - 64` wide; the text keeps 35 on each side
        let mut lines: Vec<String> = vec![];
        for para in self.text.split('\n') {
            if para.trim().is_empty() {
                lines.push(String::new());
            } else if para.starts_with('#') {
                lines.push(para.to_string());
            } else {
                lines.extend(c.g.wrap(para, 20.0, Style::Regular, w - 64.0 - 70.0));
            }
        }
        let lh = 29.0;
        let content = lines.len() as f32 * lh + 50.0;
        // as tall as the text needs (a short note gets a short sheet), up to the screen
        let h = (content + 130.0).clamp(320.0, (c.g.h - 120.0).min(760.0));
        let (r, close) = widgets::modal(c, "info", w, h, &self.title, self.t);
        widgets::modal_begin(c, self.t);
        let view = Rect::new(r.x, r.y + 4.0, r.w, r.h - 6.0);
        widgets::sheet(&mut c.g, view, 10.0);
        self.scroll.update(&mut c.ui, view, content, true);
        c.g.push_clip(view.x, view.y + 8.0, view.w, view.h - 16.0);
        for (i, l) in lines.iter().enumerate() {
            let y = view.y + 38.0 + i as f32 * lh - self.scroll.off;
            if y < view.y - 40.0 || y > view.y + view.h + 40.0 {
                continue;
            }
            let heading = l.starts_with('#');
            let txt = l.trim_start_matches('#').trim();
            if heading {
                c.g.text(txt, view.x + 35.0, y, TextOpts::body(24.0, hex(0x5a3a14)).style(Style::Display));
            } else {
                c.g.text(txt, view.x + 35.0, y, TextOpts::body(20.0, TEXT_DARK).style(Style::Regular));
            }
        }
        c.g.pop_clip();
        widgets::modal_end(c);
        !close
    }
}

/// Grants rewards for a claim and shows them.
pub fn claim_feedback(c: &mut Ctx, title: &str, from: Vec2, list: Vec<Reward>) {
    if list.is_empty() {
        return;
    }
    c.sfx(Sfx::Claim);
    c.fx.sparks(from.x, from.y, 16, BRASS_HI, 0.8);
    c.show_rewards(title, from, list);
    c.mark();
}
