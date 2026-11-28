//! Mensagens trocadas entre o jogo e o servidor online (JSON, uma por linha).

use serde::{Deserialize, Serialize};

use crate::card::Card;
use crate::engine::{Event, MatchConfig};

pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_PORT: u16 = 7515;
/// Tempo de cada jogada no online.
pub const TURN_SECONDS: u64 = 15;
pub const MAX_CHAT: usize = 200;

/// Aparência do jogador (escolhida na loja/perfil do jogo).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cosmetics {
    pub avatar: u32,
    pub name_color: u32,
    pub level: u32,
    pub felt: u32,
    pub frame: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PublicProfile {
    pub name: String,
    pub country: String,
    pub cos: Cosmetics,
    pub rating: i32,
    pub games: u32,
    pub wins: u32,
    pub escovas: u32,
    pub best_streak: u32,
    pub streak: u32,
    pub since: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RankScope {
    World,
    Country(String),
    Countries,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RankRow {
    pub pos: u32,
    pub name: String,
    pub country: String,
    pub cos: Cosmetics,
    pub rating: i32,
    pub wins: u32,
    pub games: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CountryRow {
    pub pos: u32,
    pub country: String,
    pub players: u32,
    /// Média do rating dos 10 melhores jogadores do país.
    pub rating: i32,
    pub wins: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub name: String,
    pub country: String,
    pub cos: Cosmetics,
    pub rating: i32,
    /// Mesa em que está (None = no salão).
    pub table: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatInfo {
    pub name: String,
    pub country: String,
    pub cos: Cosmetics,
    pub rating: i32,
    pub bot: bool,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableInfo {
    pub id: u64,
    pub cfg: MatchConfig,
    pub seats: Vec<Option<String>>,
    pub playing: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatMsg {
    pub name: String,
    pub cos: Cosmetics,
    pub country: String,
    pub text: String,
    pub time: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MailKind {
    System,
    Player,
    /// Recompensa em moedas a coletar.
    Reward(u32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mail {
    pub id: u64,
    pub from: String,
    pub text: String,
    pub time: u64,
    pub kind: MailKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WallPost {
    pub from: String,
    pub cos: Cosmetics,
    pub text: String,
    pub time: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClientMsg {
    Hello { version: u32, token: Option<String>, name: String, country: String, cos: Cosmetics },
    UpdateProfile { country: String, cos: Cosmetics },
    LobbyChat { text: String },
    CreateTable { cfg: MatchConfig, bots: bool },
    JoinTable { id: u64 },
    QuickMatch { players: usize },
    LeaveTable,
    AddBot,
    Play { card: Card, take: Vec<Card> },
    TableChat { text: String },
    Reaction { id: u32 },
    /// Pronto para a próxima rodada / revanche.
    Ready,
    Ranking { scope: RankScope },
    GetProfile { name: String },
    PostWall { to: String, text: String },
    SendMail { to: String, text: String },
    DeleteMail { id: u64 },
    Ping,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome { token: String, me: PublicProfile, inbox: Vec<Mail>, chat: Vec<ChatMsg> },
    Error { code: String },
    Lobby { players: Vec<LobbyPlayer>, tables: Vec<TableInfo> },
    LobbyChat { msg: ChatMsg },
    TableJoined { id: u64, seat: usize, cfg: MatchConfig, seats: Vec<Option<SeatInfo>> },
    TableSeats { seats: Vec<Option<SeatInfo>> },
    TableLeft,
    Game { ev: Event },
    /// Relógio da jogada: quem joga e quantos ms restam.
    Clock { player: usize, ms: u64 },
    TableChat { seat: usize, name: String, text: String },
    Reaction { seat: usize, id: u32 },
    Ranking { scope: RankScope, rows: Vec<RankRow>, countries: Vec<CountryRow>, me: Option<RankRow> },
    Profile { profile: PublicProfile, wall: Vec<WallPost> },
    NewMail { mail: Mail },
    Rating { delta: i32, rating: i32 },
    Me { me: PublicProfile },
    Pong,
}

pub fn encode<T: Serialize>(m: &T) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_default();
    s.push('\n');
    s
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Limpa texto vindo de jogadores: sem quebras de linha, tamanho limitado.
pub fn clean_text(s: &str, max: usize) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).take(max).collect();
    t.trim().to_string()
}
