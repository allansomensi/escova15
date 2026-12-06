//! Automation hooks for screenshots and QA, driven by environment variables (all optional):
//!
//! * `ESCOVA_SHOT=path.png` — save a screenshot and quit after `ESCOVA_SHOT_FRAMES` frames
//!   (default 150) in the target screen.
//! * `ESCOVA_GO=home|onboard|tutorial|journey:N|practice|team` — screen to open after loading.
//! * `ESCOVA_PAGE=journey|collection|ranking` — home page.
//! * `ESCOVA_OVERLAY=settings|profile|achievements|stage|practice|online|search|room|venue|item|rules|rewards|leagues`
//!   — dialog to open (`ESCOVA_ITEM=avatar:11` picks the piece shown by `item`).
//! * `ESCOVA_DEMO=1` — a progressed profile (levels, coins, items, stars) for screenshots.
//!   `ESCOVA_CLEARED=n` sets how many Journey stages it has won, `ESCOVA_SEEN=n` the stage
//!   the Journey's map last showed (the portrait walks from there).
//!   Use it with `ESCOVA_DATA_DIR` pointing to a scratch folder.

use escova_core::ai::Level;
use escova_core::engine::MatchConfig;

use crate::app::Ctx;
use crate::data::{Item, Kind};
use crate::progress::Reward;
use crate::scenes::home::Page;
use crate::overlays::*;
use crate::scenes::{Go, Scene};

pub struct Debug {
    shot: Option<String>,
    frames: u32,
    go: Option<Go>,
    page: Option<Page>,
    overlay: Option<String>,
    counting: bool,
    count: u32,
    pub done: bool,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

impl Debug {
    pub fn from_env(c: &mut Ctx) -> Debug {
        let go = var("ESCOVA_GO").map(|v| {
            let mut it = v.split(':');
            match it.next().unwrap_or("") {
                "onboard" => Go::Onboard,
                "tutorial" => Go::Tutorial,
                "journey" => Go::Journey(it.next().and_then(|n| n.parse().ok()).unwrap_or(0)),
                "practice" => Go::Practice(Level::Medium, MatchConfig::default()),
                "team" => Go::Practice(Level::Medium, MatchConfig { players: 4, ..MatchConfig::default() }),
                _ => Go::Home,
            }
        });
        if var("ESCOVA_DEMO").is_some() {
            demo(c);
        }
        let shot = var("ESCOVA_SHOT");
        Debug {
            frames: var("ESCOVA_SHOT_FRAMES").and_then(|v| v.parse().ok()).unwrap_or(150),
            counting: shot.is_some() && go.is_none(),
            shot,
            go,
            page: var("ESCOVA_PAGE").and_then(|v| match v.as_str() {
                "journey" => Some(Page::Journey),
                "collection" => Some(Page::Collection),
                "ranking" => Some(Page::Ranking),
                _ => None,
            }),
            overlay: var("ESCOVA_OVERLAY"),
            count: 0,
            done: false,
        }
    }

    /// Called every frame (after drawing, before the transition).
    pub fn frame(&mut self, c: &mut Ctx, scene: &mut Scene) {
        if matches!(scene, Scene::Boot(_)) && c.next.is_some()
            && let Some(go) = self.go.take() {
                c.next = Some(go);
            }
        if self.counting {
            self.count += 1;
            if self.count == self.frames {
                if let Some(p) = &self.shot {
                    macroquad::prelude::get_screen_data().export_png(p);
                }
                self.done = true;
            }
        }
    }

    /// Called when a new scene starts.
    pub fn entered(&mut self, c: &mut Ctx, scene: &mut Scene) {
        if self.shot.is_some() && self.go.is_none() && !self.counting && !matches!(scene, Scene::Boot(_)) {
            self.counting = true;
            self.count = 0;
        }
        if let Scene::Home(_) = scene
            && let Some(p) = self.page.take() {
                c.goto_page = Some(p);
            }
        if let Some(o) = self.overlay.take() {
            let ov = match o.as_str() {
                "settings" => Overlay::settings_home(),
                "profile" => Overlay::Profile(Box::new(ProfileView::mine())),
                "achievements" => Overlay::Profile(Box::new(ProfileView::achievements())),
                "stage" => Overlay::Stage(Box::new(StageInfo::new(c.save.journey.next_stage()))),
                "practice" => Overlay::Practice(Box::new(PracticeSetup::new())),
                "online" => Overlay::Online(Box::new(OnlineMenu::new(c))),
                "search" => Overlay::Search(Box::new(Search::new(c, escova_core::protocol::QueueMode::Ranked))),
                "room" => Overlay::Room(Box::new(RoomView::new(c))),
                "venue" => Overlay::Venue(Box::new(VenueUnlock::new(4))),
                "item" => {
                    // ESCOVA_ITEM=kind:id (back, table, avatar, frame, fx)
                    let item = var("ESCOVA_ITEM")
                        .and_then(|v| {
                            let (k, id) = v.split_once(':')?;
                            let kind = Kind::ALL.into_iter().find(|k2| format!("{k2:?}").eq_ignore_ascii_case(k))?;
                            Some(Item::new(kind, id.parse().ok()?))
                        })
                        .unwrap_or(Item::new(Kind::Back, 7));
                    Overlay::Item(Box::new(ItemView::new(c, item)))
                }
                "rewards" => Overlay::rewards(crate::i18n::tr("daily_challenges"), vec![Reward::Coins(250), Reward::Xp(40), Reward::Item { item: Item::new(Kind::Frame, 4), dup: 0 }]),
                "leagues" => Overlay::leagues(),
                "rules" => Overlay::info(crate::i18n::tr("how_to_play"), crate::i18n::tr("rules_text")),
                _ => return,
            };
            c.push(ov);
        }
    }
}

/// A progressed profile for screenshots.
fn demo(c: &mut Ctx) {
    let s = &mut c.save;
    s.onboarded = true;
    s.tutorial_done = true;
    if s.profile.name.is_empty() {
        s.profile.name = "Bello15".into();
    }
    s.profile.country = "BR".into();
    s.profile.created = c.now.saturating_sub(40 * 86400);
    s.level = 14;
    s.xp = 180;
    s.coins = 4_850;
    // ESCOVA_CLEARED=n: how many Journey stages are won (18 by default)
    let cleared = var("ESCOVA_CLEARED").and_then(|v| v.parse().ok()).unwrap_or(18usize).min(s.journey.cleared.len());
    for i in 0..cleared {
        s.journey.cleared[i] = true;
        s.journey.stars[i] = [3, 2, 3, 1, 3, 3][i % 6];
    }
    s.journey.seen_stage = var("ESCOVA_SEEN").and_then(|v| v.parse().ok()).unwrap_or(cleared as u16);
    s.online.registered = true;
    s.online.trophies = 1260;
    s.online.best_trophies = 1310;
    s.stats.matches = 212;
    s.stats.wins = 131;
    s.stats.losses = 81;
    s.stats.escovas = 388;
    s.stats.settebello = 97;
    s.stats.best_streak = 9;
    s.stats.online_wins = 58;
    s.stats.seconds_played = 61_000;
    s.stats.coins_earned = 21_400;
    for it in Item::all().into_iter().step_by(3) {
        s.owned.insert(it);
    }
    s.profile.frame = 3;
    s.profile.avatar = 7;
    s.profile.back = 6;
    s.owned.insert(Item::new(Kind::Frame, 3));
    s.owned.insert(Item::new(Kind::Avatar, 7));
    s.owned.insert(Item::new(Kind::Back, 6));
    s.refresh_daily(c.now);
    if let Some(q) = s.daily.quests.get_mut(0) {
        q.progress = q.target;
    }
    if let Some(q) = s.daily.quests.get_mut(1) {
        q.progress = q.target / 2;
    }
    let _ = s.check_leagues();
    s.journey.seen_venue = s.journey.venue();
    s.fresh.insert(Item::new(Kind::Back, 9));
}
