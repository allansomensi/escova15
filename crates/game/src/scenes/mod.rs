//! Scenes (full screens) and how to build them.

pub mod boot;
pub mod home;
pub mod onboard;
pub mod table;

use escova_core::ai::Level;
use escova_core::engine::MatchConfig;
use escova_core::protocol::{Look, SeatInfo};
use escova_sound::Music;

use crate::app::Ctx;
use crate::data::{JOURNEY, STAGES_PER_VENUE, TABLES};
use crate::progress::Mode;
use table::{Driver, Setup, Table};

/// Where to go next.
#[derive(Clone, Debug)]
pub enum Go {
    Home,
    Onboard,
    Tutorial,
    Journey(usize),
    Practice(Level, MatchConfig),
    /// Same mode again.
    Again(Mode, MatchConfig),
    /// An online match that the server started (seat, seats in the online inbox).
    Online,
    /// The paused offline match.
    Resume,
    /// The player's next match in the Cup.
    Cup,
    /// The next match of the Arena.
    Arena,
    /// Back on the menu, looking for an online match at once.
    Search(escova_core::protocol::QueueMode),
    /// The short match of the day's visitor, the character of this Journey stage.
    Visitor(usize),
    /// A secret master's match.
    Hidden(crate::data::Hidden),
}

impl Go {
    /// Starts a new offline match (and so replaces the paused one). Not the tutorial: it is
    /// never paused, so replaying it leaves the paused match waiting.
    pub fn new_offline(&self) -> bool {
        matches!(self, Go::Journey(_) | Go::Practice(..) | Go::Again(..) | Go::Cup | Go::Arena | Go::Visitor(_) | Go::Hidden(_))
    }
}

pub enum Scene {
    Boot(Box<boot::Boot>),
    Onboard(Box<onboard::Onboard>),
    Home(Box<home::Home>),
    Table(Box<Table>),
}

impl Scene {
    pub fn update(&mut self, c: &mut Ctx) {
        match self {
            Scene::Boot(s) => s.update(c),
            Scene::Onboard(s) => s.update(c),
            Scene::Home(s) => s.update(c),
            Scene::Table(s) => s.update(c),
        }
    }

    pub fn music(&self) -> Option<Music> {
        match self {
            Scene::Boot(_) => None,
            Scene::Table(_) => Some(Music::Battle),
            _ => Some(Music::Menu),
        }
    }

    /// The background of the venue on screen: the one the match is played in (each Journey
    /// venue, and its table wherever it is used, has its own; the other tables are quiet), or
    /// the one the Journey's map shows.
    pub fn ambience(&self) -> Option<escova_sound::Ambience> {
        match self {
            Scene::Table(t) => {
                let venue = crate::data::TABLES.get(t.theme as usize)?.venue?;
                escova_sound::Ambience::of_venue(venue)
            }
            Scene::Home(h) => h.ambience(),
            _ => None,
        }
    }

    /// Whether nothing is moving on its own that would look rough at a low frame rate (a
    /// card in flight, the dealing). The menus' slow ambient life is fine at any rate.
    pub fn calm(&self) -> bool {
        match self {
            Scene::Boot(_) => false,
            Scene::Table(t) => t.calm(),
            _ => true,
        }
    }

    /// Whether online features are on screen (keeps the connection alive).
    pub fn online_busy(&self) -> bool {
        match self {
            Scene::Table(t) => t.is_online(),
            Scene::Home(h) => h.online_busy(),
            _ => false,
        }
    }
}

pub const BOT_NAMES: [&str; 24] = [
    "Luca", "Sofia", "Mateo", "Valentina", "Diego", "Giulia", "Rafael", "Camila", "Marco", "Lucía", "Bruno", "Alice", "Tomás", "Bianca", "Hugo", "Martina", "Enzo", "Clara", "Pablo", "Elena", "Gabriel", "Nina", "Leo", "Aurora",
];

fn bot_seat(c: &mut Ctx, name: &str, avatar: u16, frame: u16, level: u16) -> SeatInfo {
    let back = (c.fx.rng.below(crate::data::BACKS.len())) as u16;
    SeatInfo { name: name.to_string(), country: String::new(), look: Look { avatar, frame, card_back: back, level }, trophies: 0, bot: true, connected: true }
}

fn me_seat(c: &Ctx) -> SeatInfo {
    SeatInfo { name: c.save.profile.name.clone(), country: c.save.profile.country.clone(), look: c.save.look(), trophies: c.save.online.trophies, bot: false, connected: true }
}

fn seed(c: &mut Ctx) -> u64 {
    crate::debug::seed().unwrap_or_else(|| c.fx.rng.next_u64() ^ c.now)
}

/// Table theme for offline matches: the player's choice or the venue's own.
fn theme_for(c: &Ctx, venue: u8) -> u16 {
    c.save.profile.table.unwrap_or_else(|| TABLES.iter().position(|t| t.venue == Some(venue)).unwrap_or(0) as u16)
}

pub fn build(c: &mut Ctx, go: Go) -> Scene {
    // a new offline match takes the place of the paused one; a paused tournament match
    // given up that way counts as lost, and any other one begun ends the runs of wins
    if go.new_offline() {
        if let Some(s) = crate::suspend::load() {
            if s.mode.tournament() {
                c.save.tour_forfeit(s.mode, s.score());
                c.mark();
            } else if s.m.begun() {
                c.save.left_match(s.mode);
                c.mark();
            }
        }
        c.drop_suspended();
    }
    match go {
        Go::Resume => {
            let Some(s) = crate::suspend::load() else {
                c.drop_suspended();
                return build(c, Go::Home);
            };
            let setup = Setup { mode: s.mode, cfg: s.cfg, me: s.me, seats: s.seats.clone(), driver: Driver::restore(&s), theme: s.theme };
            let mut t = Table::new(c, setup);
            t.restore(c, &s);
            Scene::Table(Box::new(t))
        }
        Go::Home => Scene::Home(Box::new(home::Home::new(c))),
        Go::Onboard => Scene::Onboard(Box::new(onboard::Onboard::new(c))),
        Go::Tutorial => {
            let seats = vec![me_seat(c), bot_seat(c, "Nino", 3, 0, 1)];
            let s = Setup { mode: Mode::Tutorial, cfg: MatchConfig { players: 2, target: 1, sevens: false, hand_size: 3 }, me: 0, seats, driver: Driver::tutorial(), theme: 0 };
            Scene::Table(Box::new(Table::new(c, s)))
        }
        Go::Journey(i) => {
            let i = i.min(JOURNEY.len() - 1);
            let st = &JOURNEY[i];
            let cfg = MatchConfig { players: st.players, target: st.target, sevens: false, hand_size: 3 };
            let venue = (i / STAGES_PER_VENUE) as u8;
            let lvl = (venue as u16 * 3 + 2).min(60);
            let mut seats = vec![me_seat(c)];
            let mut levels = vec![st.level];
            if st.players == 4 {
                let partner = if st.guest.is_empty() { BOT_NAMES[(i * 7) % BOT_NAMES.len()] } else { st.guest };
                let partner_av = if st.guest.is_empty() { (st.avatar + 5) % crate::data::AVATAR_COUNT } else { crate::data::guest_portrait(i) };
                let name = crate::data::stage_name(i);
                let (a, b) = match name.split_once(" & ") {
                    Some((a, b)) => (a.to_string(), b.to_string()),
                    None => (format!("{name} I"), format!("{name} II")),
                };
                seats.push(bot_seat(c, &a, crate::data::stage_portrait(i), st.frame, lvl));
                seats.push(bot_seat(c, partner, partner_av, 1, lvl));
                seats.push(bot_seat(c, &b, (st.avatar + 1) % crate::data::AVATAR_COUNT, st.frame, lvl));
                levels = vec![st.level, st.level, st.level.max(Level::Medium), st.level];
            } else {
                seats.push(bot_seat(c, crate::data::stage_name(i), crate::data::stage_portrait(i), st.frame, lvl));
                levels.push(st.level);
                if st.players == 3 {
                    // the visitor plays on their own, a little weaker than the host
                    seats.push(bot_seat(c, st.guest, crate::data::guest_portrait(i), st.frame.saturating_sub(1), lvl));
                    levels.push(Level::ALL[st.level.index().saturating_sub(1)]);
                }
            }
            let sd = seed(c);
            let driver = Driver::local(cfg, 0, levels, sd, 1, c.save.settings.offline_timer);
            let theme = theme_for(c, venue);
            Scene::Table(Box::new(Table::new(c, Setup { mode: Mode::Journey(i), cfg, me: 0, seats, driver, theme })))
        }
        Go::Visitor(i) => {
            // the character of a stage already won, on their own, for a short match
            let i = i.min(JOURNEY.len() - 1);
            let st = &JOURNEY[i];
            let cfg = MatchConfig { players: 2, target: crate::progress::Visitor::TARGET, sevens: false, hand_size: 3 };
            let venue = (i / STAGES_PER_VENUE) as u8;
            let lvl = (venue as u16 * 3 + 2).min(60);
            let seats = vec![me_seat(c), bot_seat(c, crate::data::stage_name(i), crate::data::stage_portrait(i), st.frame, lvl)];
            let driver = Driver::local(cfg, 0, vec![st.level, st.level], seed(c), 1, c.save.settings.offline_timer);
            let theme = theme_for(c, venue);
            Scene::Table(Box::new(Table::new(c, Setup { mode: Mode::Visitor(i), cfg, me: 0, seats, driver, theme })))
        }
        Go::Hidden(h) => {
            let cfg = MatchConfig { players: 2, target: 15, sevens: false, hand_size: 3 };
            let seats = vec![me_seat(c), bot_seat(c, h.name(), h.portrait(), h.frame(), 60)];
            let driver = Driver::local(cfg, 0, vec![h.level(), h.level()], seed(c), 1, c.save.settings.offline_timer);
            let theme = theme_for(c, h.venue());
            Scene::Table(Box::new(Table::new(c, Setup { mode: Mode::Hidden(h), cfg, me: 0, seats, driver, theme })))
        }
        Go::Practice(level, cfg) => practice(c, level, cfg),
        Go::Again(mode, cfg) => match mode {
            Mode::Journey(i) => build(c, Go::Journey(i)),
            Mode::Visitor(i) => build(c, Go::Visitor(i)),
            Mode::Hidden(h) => build(c, Go::Hidden(h)),
            Mode::Practice(l) | Mode::Team(l) => practice(c, l, cfg),
            Mode::Cup(_) => build(c, Go::Cup),
            Mode::Arena(_) => build(c, Go::Arena),
            _ => build(c, Go::Home),
        },
        Go::Search(mode) => {
            let home = build(c, Go::Home);
            let s = crate::overlays::Search::new(c, mode);
            c.push(crate::overlays::Overlay::Search(Box::new(s)));
            home
        }
        Go::Cup => cup_match(c),
        Go::Arena => arena_match(c),
        Go::Online => {
            // the server's MatchStart / Resume is at the front of the inbox
            let mut start = None;
            while let Some(m) = c.online.inbox.front().cloned() {
                match m {
                    crate::online::MatchMsg::Start { kind, cfg, seat, seats } => {
                        c.online.inbox.pop_front();
                        start = Some((kind, cfg, seat, seats));
                        break;
                    }
                    crate::online::MatchMsg::Resume { kind, cfg, seat, seats, .. } => {
                        // keep the Resume in the inbox: the table rebuilds from it
                        start = Some((kind, cfg, seat, seats));
                        break;
                    }
                    _ => {
                        c.online.inbox.pop_front();
                    }
                }
            }
            let Some((kind, cfg, seat, seats)) = start else { return build(c, Go::Home) };
            let mode = match kind {
                escova_core::protocol::MatchKind::Ranked => Mode::Ranked,
                escova_core::protocol::MatchKind::Duo => Mode::Duo,
                escova_core::protocol::MatchKind::Trio => Mode::Trio,
                escova_core::protocol::MatchKind::Friendly if c.online.is_lan() => Mode::Lan,
                escova_core::protocol::MatchKind::Friendly => Mode::Friendly,
                escova_core::protocol::MatchKind::Arena => Mode::ArenaOnline,
            };
            let theme = c.save.profile.table.unwrap_or(0);
            Scene::Table(Box::new(Table::new(c, Setup { mode, cfg, me: seat, seats, driver: Driver::online(seat, cfg.players), theme })))
        }
    }
}

fn practice(c: &mut Ctx, level: Level, cfg: MatchConfig) -> Scene {
    let cfg = cfg.sanitized();
    let n = cfg.players;
    if let Some(s) = crate::debug::seed() {
        // the opponents and the dealer too, not only the deal
        c.fx.rng = escova_core::card::Rng::new(s);
    }
    let mut seats = vec![me_seat(c)];
    let mut names: Vec<&str> = BOT_NAMES.to_vec();
    c.fx.rng.shuffle(&mut names);
    for name in names.iter().take(n).skip(1) {
        let av = c.fx.rng.below(crate::data::AVATAR_COUNT as usize) as u16;
        let fr = (level.index() as u16 + c.fx.rng.below(2) as u16).min(escova_art::FRAME_COUNT - 1);
        let lv = (c.save.level as u16 + c.fx.rng.below(5) as u16).saturating_sub(2).max(1);
        seats.push(bot_seat(c, name, av, fr, lv));
    }
    let levels = vec![level; n];
    let sd = seed(c);
    let dealer = c.fx.rng.below(n);
    let driver = Driver::local(cfg, 0, levels, sd, dealer, c.save.settings.offline_timer);
    let venue = c.save.journey.venue();
    let theme = theme_for(c, venue);
    let mode = if n == 4 { Mode::Team(level) } else { Mode::Practice(level) };
    // played for coins: the stake is taken now, and a win returns it with the level's odds
    let want = c.save.practice.stake;
    let stake = c.save.take_stake(want);
    if want > 0 && stake == 0 {
        c.toast(crate::i18n::tr("stake_off"), crate::ui::ToastKind::Info);
    }
    let mut t = Table::new(c, Setup { mode, cfg, me: 0, seats, driver, theme });
    if stake > 0 {
        t.out.stake = stake;
        t.out.stake_level = level.index() as u8;
        t.out.stake_players = n as u8;
        c.mark();
    }
    Scene::Table(Box::new(t))
}

/// The seats of a Cup or Arena match: the player and the opponent the draw gave, and in pairs
/// a partner for each (seats 0 and 2 play together, 1 and 3).
fn tour_seats(c: &mut Ctx, foe: &crate::tour::Entrant, players: usize) -> Vec<SeatInfo> {
    let mut seats = vec![me_seat(c), bot_seat(c, &foe.name, foe.avatar, foe.frame, foe.level)];
    if players == 4 {
        let mut names: Vec<&str> = BOT_NAMES.iter().copied().filter(|n| *n != foe.name && *n != c.save.profile.name).collect();
        c.fx.rng.shuffle(&mut names);
        for (k, name) in names.into_iter().take(2).enumerate() {
            let av = c.fx.rng.below(crate::data::AVATAR_COUNT as usize) as u16;
            // my partner plays at my level, theirs at the opponent's
            let lv = if k == 0 { (c.save.level as u16).max(1) } else { foe.level.max(1) };
            let fr = if k == 0 { c.fx.rng.below(3) as u16 } else { foe.frame };
            seats.push(bot_seat(c, name, av, fr, lv));
        }
    }
    seats
}

/// The player's match in the round of the Cup being played.
fn cup_match(c: &mut Ctx) -> Scene {
    let Some((tier, level, e, team, hand)) = c.save.tour.cup.as_ref().and_then(|cup| cup.opponent().map(|o| (cup.tier, cup.level(), cup.entrants[o as usize].clone(), cup.team, cup.hand))) else {
        return build(c, Go::Home);
    };
    let (players, hand_size) = crate::tour::table_of(team, hand);
    let cfg = MatchConfig { players, target: crate::tour::CUP_TARGET, sevens: false, hand_size };
    let seats = tour_seats(c, &e, players);
    let sd = seed(c);
    let dealer = c.fx.rng.below(players);
    let driver = Driver::local(cfg, 0, vec![level; players], sd, dealer, c.save.settings.offline_timer);
    // each Cup is played on the table of a venue, the higher the tier the grander
    let venue = (tier * 3).min(c.save.journey.venue().max(tier));
    let theme = theme_for(c, venue);
    Scene::Table(Box::new(Table::new(c, Setup { mode: Mode::Cup(level), cfg, me: 0, seats, driver, theme })))
}

/// The next match of the Arena, against the opponent the fixtures give.
fn arena_match(c: &mut Ctx) -> Scene {
    let Some((level, foe, team, hand)) = c.save.tour.arena.as_ref().filter(|a| a.valid()).and_then(|a| Some((a.level(), a.entrants[a.opponent()? as usize].clone(), a.team, a.hand))) else {
        return build(c, Go::Home);
    };
    let (players, hand_size) = crate::tour::table_of(team, hand);
    let cfg = MatchConfig { players, target: crate::tour::ARENA_TARGET, sevens: false, hand_size };
    let seats = tour_seats(c, &foe, players);
    let sd = seed(c);
    let dealer = c.fx.rng.below(players);
    let driver = Driver::local(cfg, 0, vec![level; players], sd, dealer, c.save.settings.offline_timer);
    let theme = theme_for(c, c.save.journey.venue());
    Scene::Table(Box::new(Table::new(c, Setup { mode: Mode::Arena(level), cfg, me: 0, seats, driver, theme })))
}
