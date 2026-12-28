//! Server configuration. Production values come from the environment
//! ([`Config::from_env`]); tests build a [`Config`] directly with short timings.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::time::Duration;

use escova_core::engine::MatchConfig;
use escova_core::protocol::TURN_SECONDS;

use crate::proxy::IpNet;

pub const DEFAULT_PORT: u16 = 7515;
pub const DEFAULT_DATA_FILE: &str = "escova-data.json";
/// Placeholder shown in the privacy policy until `CONTACT_EMAIL` is configured.
pub const DEFAULT_CONTACT_EMAIL: &str = "privacy@example.com";

/// Shortest password accepted for the `/feedback` page.
pub const FEEDBACK_PASSWORD_MIN: usize = 12;

#[derive(Clone, Debug)]
pub struct Config {
    /// Address to bind (0.0.0.0 in production, 127.0.0.1 in tests).
    pub bind: IpAddr,
    /// TCP port; 0 picks a free port (tests).
    pub port: u16,
    /// Postgres connection URL. `None` = JSON file store at `data_file`.
    pub database_url: Option<String>,
    pub data_file: PathBuf,
    /// Microsoft Store listing, linked from the landing page.
    pub store_url: Option<String>,
    /// Shown in the privacy policy.
    pub contact_email: String,
    /// Password of the page where the developers read the players' messages (`/feedback`,
    /// any user name). `None`: there is no such page.
    pub feedback_password: Option<String>,

    /// Matchmaking only ever seats humans: a player waits in the queue as long as it takes.
    /// `Some(t)` lets bots fill a match after `t` alone; it exists for the tests, which
    /// need a match without a second client, and is never set by `from_env`.
    pub queue_bots: Option<Duration>,
    /// Thinking time of a human per move (the animation grace is added on top).
    pub turn_time: Duration,
    /// After a round ends, how long to wait for every connected human to send `Ready`.
    pub round_ready_timeout: Duration,
    /// How often dirty accounts are written to the store.
    pub flush_interval: Duration,
    /// A match whose humans are all disconnected for this long is ended silently; in a
    /// ranked match, a human gone this long while the opponent stays (or against a bot)
    /// loses by forfeit.
    pub abandon_after: Duration,
    /// The first message (`Hello`) must arrive within this time.
    pub hello_timeout: Duration,
    /// WebSocket ping period.
    pub ping_interval: Duration,
    /// Connections silent for this long are dropped.
    pub idle_timeout: Duration,
    /// How often the online player count is broadcast (only when it changed).
    pub online_interval: Duration,
    /// Minimum time between leaderboard rebuilds.
    pub leaderboard_refresh: Duration,
    /// Period of the timer task (bots, clocks, matchmaking).
    pub tick: Duration,
    /// Multiplier for the client animation grace (1.0 in production, 0.0 in tests).
    pub anim_scale: f32,
    /// Bots "think" for a random time in this range before moving.
    pub bot_think: (Duration, Duration),
    /// Minimum time between two chat messages (quick phrases or typed) of the same player.
    pub chat_interval: Duration,
    /// How long the players of a finished ranked, duo or trio match have to agree on a
    /// rematch, once the results show (after the last moves and the last round's summary,
    /// allowed `round_ready_timeout`).
    pub rematch_window: Duration,
    /// Rematches in a row the same players may play (keeps ranked from being farmed
    /// between friends).
    pub rematch_limit: u32,
    /// How long an invited player has to answer.
    pub invite_window: Duration,
    /// After a "no", how long that inviter cannot invite that player again.
    pub invite_cooldown: Duration,
    /// Rated matches by invitation the same two players may play in a day.
    pub invite_ranked_day: u32,

    pub ranked_cfg: MatchConfig,
    pub duo_cfg: MatchConfig,
    pub trio_cfg: MatchConfig,

    /// Client messages per second per connection (token bucket refill) and burst size.
    pub msg_rate: f32,
    pub msg_burst: f32,
    pub max_conns_per_ip: usize,
    pub max_conns: usize,
    /// Reverse proxies whose `X-Forwarded-For` entries are skipped when looking for the
    /// client address, besides internal addresses and Cloudflare (see [`crate::proxy`]).
    pub trusted_proxies: Vec<IpNet>,
    /// New accounts one IP address may create per hour.
    pub new_accounts_per_ip_hour: u32,
    /// New accounts every address together may create per hour (accounts are only deleted
    /// by their players: many addresses must not fill the memory and the store with them).
    pub new_accounts_per_hour: u32,
    /// Outbound queue length per connection; a client that lets it fill up is dropped.
    pub out_buffer: usize,
    /// Online Arena matches.
    pub arena_cfg: MatchConfig,
    /// Seconds added to the clock the Arena events follow (tests open or close an event).
    pub arena_offset: i64,
    /// A table on the local network, run by the game itself (see [`crate::lan`]): accounts
    /// only in memory, no cloud saves, and joining with an empty room code takes the one
    /// room there is.
    pub lan: bool,
}

impl Config {
    /// The server of a table on the local network, listening on every interface.
    pub fn lan(port: u16) -> Config {
        Config {
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port,
            lan: true,
            // the count of players at the table moves quickly
            online_interval: Duration::from_secs(3),
            ..Config::default()
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: DEFAULT_PORT,
            database_url: None,
            data_file: PathBuf::from(DEFAULT_DATA_FILE),
            store_url: None,
            contact_email: DEFAULT_CONTACT_EMAIL.to_string(),
            feedback_password: None,
            queue_bots: None,
            turn_time: Duration::from_secs(TURN_SECONDS as u64),
            round_ready_timeout: Duration::from_secs(12),
            flush_interval: Duration::from_secs(15),
            abandon_after: Duration::from_secs(60),
            hello_timeout: Duration::from_secs(10),
            ping_interval: Duration::from_secs(25),
            idle_timeout: Duration::from_secs(70),
            online_interval: Duration::from_secs(30),
            leaderboard_refresh: Duration::from_secs(10),
            tick: Duration::from_millis(50),
            anim_scale: 1.0,
            bot_think: (Duration::from_millis(900), Duration::from_millis(1800)),
            chat_interval: Duration::from_millis(1500),
            rematch_window: Duration::from_secs(escova_core::protocol::REMATCH_SECONDS as u64),
            rematch_limit: 3,
            invite_window: Duration::from_secs(escova_core::protocol::INVITE_SECONDS as u64),
            invite_cooldown: Duration::from_secs(120),
            invite_ranked_day: 5,
            ranked_cfg: MatchConfig {
                players: 2,
                target: escova_core::engine::TARGET,
                sevens: false,
                hand_size: 3,
            },
            duo_cfg: MatchConfig {
                players: 4,
                target: escova_core::engine::TARGET,
                sevens: false,
                hand_size: 3,
            },
            trio_cfg: MatchConfig {
                players: 3,
                target: escova_core::engine::TARGET,
                sevens: false,
                hand_size: 3,
            },
            msg_rate: 10.0,
            msg_burst: 30.0,
            max_conns_per_ip: 8,
            max_conns: 2000,
            trusted_proxies: Vec::new(),
            new_accounts_per_ip_hour: 30,
            new_accounts_per_hour: 3000,
            out_buffer: 256,
            arena_cfg: MatchConfig {
                players: 2,
                target: escova_core::engine::TARGET,
                sevens: false,
                hand_size: 3,
            },
            arena_offset: 0,
            lan: false,
        }
    }
}

impl Config {
    /// Reads `PORT`, `DATABASE_URL`, `DATA_FILE`, `STORE_URL`, `CONTACT_EMAIL`,
    /// `FEEDBACK_PASSWORD` and `TRUSTED_PROXIES`.
    pub fn from_env() -> Config {
        let var = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let mut cfg = Config::default();
        if let Some(p) = var("PORT") {
            match p.parse() {
                Ok(p) => cfg.port = p,
                Err(_) => tracing::warn!("invalid PORT {p:?}, using {DEFAULT_PORT}"),
            }
        }
        cfg.database_url = var("DATABASE_URL");
        if let Some(f) = var("DATA_FILE") {
            cfg.data_file = PathBuf::from(f);
        }
        cfg.store_url = var("STORE_URL").filter(|u| {
            let ok = u.starts_with("https://")
                || u.starts_with("http://")
                || u.starts_with("ms-windows-store://");
            if !ok {
                tracing::warn!(
                    "ignoring STORE_URL: it must be an http(s) or ms-windows-store link"
                );
            }
            ok
        });
        if let Some(e) = var("CONTACT_EMAIL") {
            cfg.contact_email = e;
        }
        cfg.feedback_password = var("FEEDBACK_PASSWORD").filter(|p| {
            let ok = p.chars().count() >= FEEDBACK_PASSWORD_MIN;
            if !ok {
                tracing::warn!("ignoring FEEDBACK_PASSWORD: it needs at least {FEEDBACK_PASSWORD_MIN} characters");
            }
            ok
        });
        if let Some(list) = var("TRUSTED_PROXIES") {
            for item in list.split([',', ' ']).filter(|s| !s.trim().is_empty()) {
                match IpNet::parse(item) {
                    Some(net) => cfg.trusted_proxies.push(net),
                    None => tracing::warn!("ignoring invalid TRUSTED_PROXIES entry {item:?}"),
                }
            }
        }
        cfg
    }
}
