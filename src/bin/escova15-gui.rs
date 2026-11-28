//! Escova 15 — versão com interface gráfica (macroquad).
#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::f32::consts::PI;

use escova15::ai;
use escova15::card::{new_deck, set_deck, Card, Deck, Rng, Suit};
use escova15::rules::{find_captures, initial_table_escovas, score_round, table_sum, team_of, Move, ScoreLine};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

// ───────────────────────── constantes de layout ─────────────────────────

const W: f32 = 1280.0;
const H: f32 = 800.0;
const MAIN_W: f32 = 1000.0;
const CARD_W: f32 = 86.0;
const CARD_H: f32 = 142.0;
const DECK_POS: Vec2 = Vec2::new(70.0, 96.0);
const PILE_SCALE: f32 = 0.55;

const GOLD: Color = Color::new(0.98, 0.80, 0.30, 1.0);
const GOLD_DARK: Color = Color::new(0.62, 0.46, 0.14, 1.0);
const RED_INK: Color = Color::new(0.78, 0.08, 0.12, 1.0);
const GREEN_HL: Color = Color::new(0.35, 0.95, 0.55, 1.0);

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::new(r, g, b, a)
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

// ───────────────────────── gráficos básicos ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum F {
    Sans,
    Bold,
    Serif,
}

struct Gfx {
    s: f32,
    ox: f32,
    oy: f32,
    sans: Font,
    bold: Font,
    serif: Font,
    felt: Texture2D,
    /// Texturas por baralho: 0 = napolitano, 1 = espanhol.
    cards: [Vec<Texture2D>; 2],
    back: [Texture2D; 2],
    deck: usize,
    /// Mostrar o número da carta nos cantos.
    indices: bool,
}

impl Gfx {
    fn font(&self, f: F) -> &Font {
        match f {
            F::Sans => &self.sans,
            F::Bold => &self.bold,
            F::Serif => &self.serif,
        }
    }

    fn view(&mut self) {
        let (sw, sh) = (screen_width(), screen_height());
        self.s = (sw / W).min(sh / H);
        self.ox = (sw - W * self.s) / 2.0;
        self.oy = (sh - H * self.s) / 2.0;
    }

    fn tx(&self, x: f32) -> f32 {
        self.ox + x * self.s
    }
    fn ty(&self, y: f32) -> f32 {
        self.oy + y * self.s
    }

    fn mouse(&self) -> Vec2 {
        let (mx, my) = mouse_position();
        vec2((mx - self.ox) / self.s, (my - self.oy) / self.s)
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(self.tx(x), self.ty(y), w * self.s, h * self.s, c);
    }

    fn perimeter(&self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Vec2> {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let corners = [
            (x + w - r, y + r, -PI / 2.0),
            (x + w - r, y + h - r, 0.0),
            (x + r, y + h - r, PI / 2.0),
            (x + r, y + r, PI),
        ];
        let seg = 7;
        let mut pts = Vec::with_capacity(4 * (seg + 1));
        for (cx, cy, a0) in corners {
            for k in 0..=seg {
                let a = a0 + k as f32 / seg as f32 * PI / 2.0;
                pts.push(vec2(cx + r * a.cos(), cy + r * a.sin()));
            }
        }
        pts
    }

    /// Retângulo arredondado com gradiente vertical (malha única, sem sobreposição).
    fn rrect_grad(&self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bot: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let pts = self.perimeter(x, y, w, h, r);
        let col = |py: f32| mix(top, bot, ((py - y) / h).clamp(0.0, 1.0));
        let mut verts = Vec::with_capacity(pts.len() + 1);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        verts.push(Vertex::new(self.tx(cx), self.ty(cy), 0.0, 0.0, 0.0, col(cy)));
        for p in &pts {
            verts.push(Vertex::new(self.tx(p.x), self.ty(p.y), 0.0, 0.0, 0.0, col(p.y)));
        }
        let n = pts.len() as u16;
        let mut idx = Vec::with_capacity(pts.len() * 3);
        for i in 0..n {
            idx.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
        }
        draw_mesh(&Mesh { vertices: verts, indices: idx, texture: None });
    }

    fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.rrect_grad(x, y, w, h, r, c, c);
    }

    fn rrect_line(&self, x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: Color) {
        let pts = self.perimeter(x, y, w, h, r);
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            draw_line(self.tx(a.x), self.ty(a.y), self.tx(b.x), self.ty(b.y), thick * self.s, c);
        }
    }

    fn circle(&self, x: f32, y: f32, r: f32, c: Color) {
        draw_circle(self.tx(x), self.ty(y), r * self.s, c);
    }

    fn fs(&self, size: f32) -> u16 {
        ((size * self.s).round() as u16).max(2)
    }

    fn measure(&self, t: &str, size: f32, f: F) -> TextDimensions {
        let d = measure_text(t, Some(self.font(f)), self.fs(size), 1.0);
        TextDimensions { width: d.width / self.s, height: d.height / self.s, offset_y: d.offset_y / self.s }
    }

    fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color, f: F) {
        draw_text_ex(
            t,
            self.tx(x),
            self.ty(y),
            TextParams { font: Some(self.font(f)), font_size: self.fs(size), color: c, ..Default::default() },
        );
    }

    /// Texto centrado no ponto (cx, cy), com rotação e achatamento horizontal opcionais.
    fn text_c(&self, t: &str, cx: f32, cy: f32, size: f32, c: Color, f: F, rot: f32, aspect: f32) {
        let d = self.measure(t, size, f);
        let v = vec2(-d.width / 2.0 * aspect, -d.height / 2.0 + d.offset_y);
        let (sn, cs) = rot.sin_cos();
        let rv = vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs);
        draw_text_ex(
            t,
            self.tx(cx + rv.x),
            self.ty(cy + rv.y),
            TextParams {
                font: Some(self.font(f)),
                font_size: self.fs(size),
                font_scale: 1.0,
                font_scale_aspect: aspect.max(0.01),
                rotation: rot,
                color: c,
            },
        );
    }

    fn wrap(&self, t: &str, size: f32, f: F, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in t.split(' ') {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
            if self.measure(&cand, size, f).width > max_w && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = cand;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }
}

fn gen_felt(rng: &mut Rng) -> Texture2D {
    let (w, h) = (500u16, 400u16);
    let mut img = Image::gen_image_color(w, h, BLACK);
    let base = (0.05, 0.36, 0.21);
    for y in 0..h {
        for x in 0..w {
            let nx = x as f32 / w as f32 - 0.5;
            let ny = y as f32 / h as f32 - 0.5;
            let d2 = nx * nx * 2.2 + ny * ny * 2.6;
            let f = (1.12 - 0.85 * d2).clamp(0.35, 1.2);
            let n = (rng.next_u64() % 1000) as f32 / 1000.0 - 0.5;
            let weave = ((x as f32 * 1.7).sin() * (y as f32 * 1.7).cos()) * 0.008;
            let c = Color::new(
                (base.0 * f + n * 0.018 + weave).clamp(0.0, 1.0),
                (base.1 * f + n * 0.03 + weave).clamp(0.0, 1.0),
                (base.2 * f + n * 0.022 + weave).clamp(0.0, 1.0),
                1.0,
            );
            img.set_pixel(x as u32, y as u32, c);
        }
    }
    let t = Texture2D::from_image(&img);
    t.set_filter(FilterMode::Linear);
    t
}

// ───────────────────────── desenho de cartas (imagens reais) ─────────────────────────
// Imagens originais dos baralhos (domínio público, Wikimedia Commons).

/// Napolitano: imagens do baralho napolitano tradicional (domínio público).
const NAP_IMAGES: [&[u8]; 40] = [
    include_bytes!("../../assets/napoletane/denari_01.jpg"),
    include_bytes!("../../assets/napoletane/denari_02.jpg"),
    include_bytes!("../../assets/napoletane/denari_03.jpg"),
    include_bytes!("../../assets/napoletane/denari_04.jpg"),
    include_bytes!("../../assets/napoletane/denari_05.jpg"),
    include_bytes!("../../assets/napoletane/denari_06.jpg"),
    include_bytes!("../../assets/napoletane/denari_07.jpg"),
    include_bytes!("../../assets/napoletane/denari_08.jpg"),
    include_bytes!("../../assets/napoletane/denari_09.jpg"),
    include_bytes!("../../assets/napoletane/denari_10.jpg"),
    include_bytes!("../../assets/napoletane/coppe_01.jpg"),
    include_bytes!("../../assets/napoletane/coppe_02.jpg"),
    include_bytes!("../../assets/napoletane/coppe_03.jpg"),
    include_bytes!("../../assets/napoletane/coppe_04.jpg"),
    include_bytes!("../../assets/napoletane/coppe_05.jpg"),
    include_bytes!("../../assets/napoletane/coppe_06.jpg"),
    include_bytes!("../../assets/napoletane/coppe_07.jpg"),
    include_bytes!("../../assets/napoletane/coppe_08.jpg"),
    include_bytes!("../../assets/napoletane/coppe_09.jpg"),
    include_bytes!("../../assets/napoletane/coppe_10.jpg"),
    include_bytes!("../../assets/napoletane/spade_01.jpg"),
    include_bytes!("../../assets/napoletane/spade_02.jpg"),
    include_bytes!("../../assets/napoletane/spade_03.jpg"),
    include_bytes!("../../assets/napoletane/spade_04.jpg"),
    include_bytes!("../../assets/napoletane/spade_05.jpg"),
    include_bytes!("../../assets/napoletane/spade_06.jpg"),
    include_bytes!("../../assets/napoletane/spade_07.jpg"),
    include_bytes!("../../assets/napoletane/spade_08.jpg"),
    include_bytes!("../../assets/napoletane/spade_09.jpg"),
    include_bytes!("../../assets/napoletane/spade_10.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_01.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_02.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_03.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_04.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_05.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_06.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_07.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_08.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_09.jpg"),
    include_bytes!("../../assets/napoletane/bastoni_10.jpg"),
];
const NAP_BACK: &[u8] = include_bytes!("../../assets/napoletane/retro.jpg");

/// Espanhol: padrão catalão moderno, B. P. Grimaud 1860 (BnF/Gallica, domínio público) —
/// o padrão que originou o baralho espanhol vendido no Brasil.
const ESP_IMAGES: [&[u8]; 40] = [
    include_bytes!("../../assets/espanhol/ouros_01.jpg"),
    include_bytes!("../../assets/espanhol/ouros_02.jpg"),
    include_bytes!("../../assets/espanhol/ouros_03.jpg"),
    include_bytes!("../../assets/espanhol/ouros_04.jpg"),
    include_bytes!("../../assets/espanhol/ouros_05.jpg"),
    include_bytes!("../../assets/espanhol/ouros_06.jpg"),
    include_bytes!("../../assets/espanhol/ouros_07.jpg"),
    include_bytes!("../../assets/espanhol/ouros_08.jpg"),
    include_bytes!("../../assets/espanhol/ouros_09.jpg"),
    include_bytes!("../../assets/espanhol/ouros_10.jpg"),
    include_bytes!("../../assets/espanhol/copas_01.jpg"),
    include_bytes!("../../assets/espanhol/copas_02.jpg"),
    include_bytes!("../../assets/espanhol/copas_03.jpg"),
    include_bytes!("../../assets/espanhol/copas_04.jpg"),
    include_bytes!("../../assets/espanhol/copas_05.jpg"),
    include_bytes!("../../assets/espanhol/copas_06.jpg"),
    include_bytes!("../../assets/espanhol/copas_07.jpg"),
    include_bytes!("../../assets/espanhol/copas_08.jpg"),
    include_bytes!("../../assets/espanhol/copas_09.jpg"),
    include_bytes!("../../assets/espanhol/copas_10.jpg"),
    include_bytes!("../../assets/espanhol/espadas_01.jpg"),
    include_bytes!("../../assets/espanhol/espadas_02.jpg"),
    include_bytes!("../../assets/espanhol/espadas_03.jpg"),
    include_bytes!("../../assets/espanhol/espadas_04.jpg"),
    include_bytes!("../../assets/espanhol/espadas_05.jpg"),
    include_bytes!("../../assets/espanhol/espadas_06.jpg"),
    include_bytes!("../../assets/espanhol/espadas_07.jpg"),
    include_bytes!("../../assets/espanhol/espadas_08.jpg"),
    include_bytes!("../../assets/espanhol/espadas_09.jpg"),
    include_bytes!("../../assets/espanhol/espadas_10.jpg"),
    include_bytes!("../../assets/espanhol/paus_01.jpg"),
    include_bytes!("../../assets/espanhol/paus_02.jpg"),
    include_bytes!("../../assets/espanhol/paus_03.jpg"),
    include_bytes!("../../assets/espanhol/paus_04.jpg"),
    include_bytes!("../../assets/espanhol/paus_05.jpg"),
    include_bytes!("../../assets/espanhol/paus_06.jpg"),
    include_bytes!("../../assets/espanhol/paus_07.jpg"),
    include_bytes!("../../assets/espanhol/paus_08.jpg"),
    include_bytes!("../../assets/espanhol/paus_09.jpg"),
    include_bytes!("../../assets/espanhol/paus_10.jpg"),
];
const ESP_BACK: &[u8] = include_bytes!("../../assets/espanhol/verso.jpg");

fn load_jpeg(bytes: &[u8]) -> Texture2D {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
        .expect("imagem de carta inválida")
        .to_rgba8();
    let t = Texture2D::from_rgba8(img.width() as u16, img.height() as u16, img.as_raw());
    t.set_filter(FilterMode::Linear);
    t
}

fn card_index(c: Card) -> usize {
    let s = match c.suit {
        Suit::Ouros => 0,
        Suit::Copas => 1,
        Suit::Espadas => 2,
        Suit::Paus => 3,
    };
    s * 10 + (c.rank as usize - 1)
}

/// Desenha uma carta centrada em (x, y). `flip` ∈ [0,1]: 1 = largura total.
fn draw_card(g: &Gfx, card: Card, face_up: bool, x: f32, y: f32, scale: f32, flip: f32, glow: Option<Color>) {
    let flip = flip.max(0.02);
    let w = CARD_W * scale * flip;
    let h = CARD_H * scale;
    let (l, t) = (x - w / 2.0, y - h / 2.0);
    let sc = scale;
    let r = 6.0 * sc;
    g.rrect(l + 3.0 * sc, t + 5.0 * sc, w, h, r, rgba(0.0, 0.0, 0.0, 0.33));
    if let Some(c) = glow {
        let pulse = 0.65 + 0.35 * (get_time() as f32 * 6.0).sin();
        g.rrect(l - 6.0 * sc, t - 6.0 * sc, w + 12.0 * sc, h + 12.0 * sc, r + 6.0 * sc, with_alpha(c, 0.30 * pulse));
        g.rrect(l - 3.0 * sc, t - 3.0 * sc, w + 6.0 * sc, h + 6.0 * sc, r + 3.0 * sc, with_alpha(c, 0.85 * pulse));
    }
    let belo = face_up && card.is_sete_belo();
    g.rrect(l, t, w, h, r, if belo { GOLD_DARK } else { rgba(0.50, 0.48, 0.45, 1.0) });
    g.rrect(l + 0.8 * sc * flip, t + 0.8 * sc, w - 1.6 * sc * flip, h - 1.6 * sc, r - 0.8 * sc, WHITE);
    let tex = if face_up { &g.cards[g.deck][card_index(card)] } else { &g.back[g.deck] };
    let m = 2.6 * sc;
    draw_texture_ex(
        tex,
        g.tx(l + m * flip),
        g.ty(t + m),
        WHITE,
        DrawTextureParams { dest_size: Some(vec2((w - 2.0 * m * flip) * g.s, (h - 2.0 * m) * g.s)), ..Default::default() },
    );
    // o baralho espanhol já traz os números impressos; no napolitano são opcionais
    if face_up && g.indices && g.deck == 0 && flip > 0.4 {
        let col = rgba(0.12, 0.12, 0.16, 0.9);
        let lbl = card.label();
        let dx = |v: f32| x + (v - CARD_W / 2.0) * sc * flip;
        g.text_c(&lbl, dx(9.0), t + 11.0 * sc, 12.0 * sc, col, F::Serif, 0.0, flip);
        g.text_c(&lbl, dx(CARD_W - 9.0), t + h - 11.0 * sc, 12.0 * sc, col, F::Serif, PI, flip);
    }
}

// ───────────────────────── estado do jogo ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Seat {
    Bottom,
    Right,
    Top,
    Left,
}

struct Settings {
    players: usize,
    target: u32,
    setes: bool,
    fast: bool,
    /// Cartas por jogador no jogo de 4: 3, 9 ou 10.
    hand4: usize,
}

struct RoundState {
    deck: Vec<Card>,
    table: Vec<Card>,
    hands: Vec<Vec<Card>>,
    captured: [Vec<Card>; 2],
    escovas: [u32; 2],
    last_capturer: Option<usize>,
    turn: usize,
}

#[derive(Clone, Copy)]
enum Next {
    AfterPlay,
    BeginTurn,
    Score,
}

enum Phase {
    Menu,
    Dealing { until: f64, initial: bool },
    Thinking { until: f64 },
    Human,
    Play { player: usize, card: Card, capture: Option<Vec<usize>>, start: f64 },
    Collect { cards: Vec<Card>, team: usize, until: f64, next: Next },
    Summary { lines: Vec<ScoreLine>, winner: Option<usize> },
}

struct Vis {
    pos: Vec2,
    scale: f32,
    face: f32,
    delay_until: f64,
}

struct Target {
    card: Card,
    pos: Vec2,
    scale: f32,
    face_up: bool,
    z: i32,
    glow: Option<Color>,
}

struct Banner {
    text: String,
    sub: String,
    start: f64,
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    color: Color,
    life: f32,
    size: f32,
    rot: f32,
    spin: f32,
}

enum Action {
    SetPlayers(usize),
    SetTarget(u32),
    SetSetes(bool),
    SetFast(bool),
    SetHand(usize),
    SetIndices(bool),
    SetDeck(usize),
    Start,
    Rules(bool),
    ClickHand(usize),
    Choose(Option<Vec<usize>>),
    Cancel,
    NextRound,
    NewGame,
    ToMenu,
}

struct App {
    g: Gfx,
    rng: Rng,
    set: Settings,
    names: Vec<String>,
    scores: [u32; 2],
    round_no: u32,
    dealer: usize,
    r: RoundState,
    phase: Phase,
    vis: HashMap<Card, Vis>,
    targets: Vec<Target>,
    hovered: Option<usize>,
    selected: Option<usize>,
    hover_option: Option<usize>,
    log: Vec<String>,
    banner: Option<Banner>,
    particles: Vec<Particle>,
    show_rules: bool,
    clicked: bool,
}

impl App {
    fn new(g: Gfx, rng: Rng) -> Self {
        App {
            g,
            rng,
            set: Settings { players: 2, target: 21, setes: true, fast: false, hand4: 3 },
            names: vec![],
            scores: [0, 0],
            round_no: 0,
            dealer: 0,
            r: RoundState {
                deck: vec![],
                table: vec![],
                hands: vec![],
                captured: [vec![], vec![]],
                escovas: [0, 0],
                last_capturer: None,
                turn: 0,
            },
            phase: Phase::Menu,
            vis: HashMap::new(),
            targets: vec![],
            hovered: None,
            selected: None,
            hover_option: None,
            log: vec![],
            banner: None,
            particles: vec![],
            show_rules: false,
            clicked: false,
        }
    }

    fn n(&self) -> usize {
        self.set.players
    }

    fn speed(&self) -> f64 {
        if self.set.fast { 0.5 } else { 1.0 }
    }

    fn team_name(&self, t: usize) -> String {
        if self.n() == 2 { self.names[t].clone() } else { format!("{} & {}", self.names[t], self.names[t + 2]) }
    }

    fn seat(&self, p: usize) -> Seat {
        match (self.n(), p) {
            (_, 0) => Seat::Bottom,
            (2, _) => Seat::Top,
            (_, 1) => Seat::Right,
            (_, 2) => Seat::Top,
            _ => Seat::Left,
        }
    }

    fn hand_size(&self) -> usize {
        if self.n() == 4 { self.set.hand4 } else { 3 }
    }

    fn deal_step(&self) -> f64 {
        (if self.hand_size() > 3 { 0.045 } else { 0.085 }) * self.speed()
    }

    fn side_spacing(len: usize) -> f32 {
        if len > 1 { (250.0 / (len - 1) as f32).min(44.0) } else { 44.0 }
    }

    fn hand_pos(&self, p: usize, i: usize, len: usize) -> (Vec2, f32) {
        let off = i as f32 - (len as f32 - 1.0) / 2.0;
        let den = (len.max(2) - 1) as f32;
        match self.seat(p) {
            Seat::Bottom => (vec2(500.0 + off * (600.0 / den).min(108.0), 700.0), 1.12),
            Seat::Top => (vec2(500.0 + off * (420.0 / den).min(50.0), 84.0), 0.72),
            Seat::Left => (vec2(92.0, 400.0 + off * Self::side_spacing(len)), 0.66),
            Seat::Right => (vec2(908.0, 400.0 + off * Self::side_spacing(len)), 0.66),
        }
    }

    fn table_pos(&self, i: usize, len: usize) -> Vec2 {
        let per_row = if self.n() == 4 { 6 } else { 7 };
        let rows = len.div_ceil(per_row).max(1);
        let row = i / per_row;
        let in_row = if row == rows - 1 { len - row * per_row } else { per_row };
        let col = i % per_row;
        let gap_y = if rows > 2 { 112.0 } else { 146.0 };
        let x = 500.0 + (col as f32 - (in_row as f32 - 1.0) / 2.0) * 98.0;
        let y = 378.0 + (row as f32 - (rows as f32 - 1.0) / 2.0) * gap_y;
        vec2(x, y)
    }

    fn pile_pos(&self, team: usize) -> Vec2 {
        if team == 0 { vec2(70.0, 712.0) } else { vec2(930.0, 96.0) }
    }

    fn log(&mut self, s: String) {
        self.log.push(s);
        if self.log.len() > 40 {
            self.log.remove(0);
        }
    }

    // ───────── fluxo ─────────

    fn new_game(&mut self) {
        self.names = if self.n() == 2 {
            vec!["Você".into(), "Computador".into()]
        } else {
            vec!["Você".into(), "Rui".into(), "Lia".into(), "Téo".into()]
        };
        self.scores = [0, 0];
        self.round_no = 0;
        self.dealer = self.rng.below(self.n());
        self.start_round();
    }

    fn start_round(&mut self) {
        let now = get_time();
        self.round_no += 1;
        self.vis.clear();
        self.log.clear();
        self.selected = None;
        let mut deck = new_deck();
        self.rng.shuffle(&mut deck);
        let n = self.n();
        self.r = RoundState {
            deck,
            table: vec![],
            hands: vec![vec![]; n],
            captured: [vec![], vec![]],
            escovas: [0, 0],
            last_capturer: None,
            turn: (self.dealer + 1) % n,
        };
        let d = self.names[self.dealer].clone();
        self.log(format!("Rodada {} — {} dá as cartas.", self.round_no, d));
        let mut k = self.deal_hands(now);
        // Com 10 cartas para cada um dos 4 jogadores o baralho acaba e a mesa começa vazia.
        let table_cards = if self.hand_size() * n >= 40 { 0 } else { 4 };
        for _ in 0..table_cards {
            let c = self.r.deck.pop().unwrap();
            self.r.table.push(c);
            self.spawn_from_deck(c, now + k as f64 * self.deal_step());
            k += 1;
        }
        if table_cards == 0 {
            self.log("Todas as cartas foram distribuídas: a mesa começa vazia.".into());
        }
        self.phase = Phase::Dealing { until: now + k as f64 * self.deal_step() + 0.45 * self.speed(), initial: true };
    }

    fn spawn_from_deck(&mut self, c: Card, delay: f64) {
        self.vis.insert(c, Vis { pos: DECK_POS, scale: 0.72, face: 0.0, delay_until: delay });
    }

    fn deal_hands(&mut self, now: f64) -> usize {
        let n = self.n();
        let mut k = 0;
        for _ in 0..self.hand_size() {
            for j in 1..=n {
                let p = (self.dealer + j) % n;
                if let Some(c) = self.r.deck.pop() {
                    self.r.hands[p].push(c);
                    self.spawn_from_deck(c, now + k as f64 * self.deal_step());
                    k += 1;
                }
            }
        }
        // sua mão fica ordenada por naipe e valor
        self.r.hands[0].sort_by_key(|c| (c.suit, c.rank));
        k
    }

    fn begin_turn(&mut self) {
        let now = get_time();
        if self.r.turn == 0 {
            self.phase = Phase::Human;
        } else {
            self.phase = Phase::Thinking { until: now + 0.75 * self.speed() };
        }
    }

    fn start_play(&mut self, player: usize, mv: Move) {
        let card = self.r.hands[player].remove(mv.hand_idx);
        self.selected = None;
        self.hover_option = None;
        self.phase = Phase::Play { player, card, capture: mv.capture, start: get_time() };
    }

    fn after_play(&mut self) {
        let n = self.n();
        self.r.turn = (self.r.turn + 1) % n;
        if self.r.hands.iter().all(|h| h.is_empty()) {
            if self.r.deck.is_empty() {
                if self.r.table.is_empty() {
                    self.finish_round();
                } else {
                    let who = self.r.last_capturer.unwrap_or(self.dealer);
                    let cards = std::mem::take(&mut self.r.table);
                    let who_name = self.names[who].clone();
                    self.log(format!("Sobras da mesa vão para {} (última captura).", who_name));
                    self.phase = Phase::Collect {
                        cards,
                        team: team_of(who),
                        until: get_time() + 0.9 * self.speed(),
                        next: Next::Score,
                    };
                }
            } else {
                let now = get_time();
                let k = self.deal_hands(now);
                let left = self.r.deck.len();
                self.log(format!("Nova mão — {} cartas no baralho.", left));
                self.phase = Phase::Dealing { until: now + k as f64 * self.deal_step() + 0.45 * self.speed(), initial: false };
            }
        } else {
            self.begin_turn();
        }
    }

    fn finish_round(&mut self) {
        let lines = score_round(&self.r.captured, self.r.escovas, self.set.setes);
        for l in &lines {
            self.scores[0] += l.points[0];
            self.scores[1] += l.points[1];
        }
        let [a, b] = self.scores;
        let t = self.set.target;
        let winner = if (a >= t || b >= t) && a != b { Some(if a > b { 0 } else { 1 }) } else { None };
        self.phase = Phase::Summary { lines, winner };
    }

    fn escova_fx(&mut self, text: &str, sub: String) {
        self.banner = Some(Banner { text: text.into(), sub, start: get_time() });
        let colors = [GOLD, RED_INK, GREEN_HL, WHITE, rgba(0.3, 0.6, 1.0, 1.0)];
        for i in 0..110 {
            let a = (self.rng.below(1000) as f32 / 1000.0) * PI * 2.0;
            let sp = 180.0 + self.rng.below(420) as f32;
            self.particles.push(Particle {
                pos: vec2(500.0, 380.0),
                vel: vec2(a.cos() * sp, a.sin() * sp - 220.0),
                color: colors[i % colors.len()],
                life: 1.4 + self.rng.below(100) as f32 / 100.0,
                size: 4.0 + self.rng.below(5) as f32,
                rot: a,
                spin: (self.rng.below(100) as f32 - 50.0) / 8.0,
            });
        }
    }

    fn tick(&mut self, now: f64) {
        let sp = self.speed();
        let fly = 0.42 * sp;
        let hold = 0.55 * sp;
        match &self.phase {
            Phase::Dealing { until, initial } if now >= *until => {
                let initial = *initial;
                if initial {
                    let e = initial_table_escovas(&self.r.table);
                    if e > 0 {
                        let team = team_of(self.dealer);
                        let cards = std::mem::take(&mut self.r.table);
                        self.r.escovas[team] += e;
                        self.r.last_capturer = Some(self.dealer);
                        let d = self.names[self.dealer].clone();
                        let txt = if e == 1 { "ESCOVA DE MÃO!" } else { "2 ESCOVAS DE MÃO!" };
                        self.log(format!("Mesa inicial soma {}: {} marca {} escova(s)!", e * 15, d, e));
                        self.escova_fx(txt, format!("{} leva a mesa inicial", d));
                        self.phase = Phase::Collect { cards, team, until: now + 1.3 * sp, next: Next::BeginTurn };
                        return;
                    }
                }
                self.begin_turn();
            }
            Phase::Thinking { until } if now >= *until => {
                let p = self.r.turn;
                let mv = ai::choose_move(&self.r.hands[p], &self.r.table);
                self.start_play(p, mv);
            }
            Phase::Play { player, card, capture, start } => {
                let e = now - start;
                let (player, card) = (*player, *card);
                match capture {
                    None if e >= fly => {
                        self.r.table.push(card);
                        let name = self.names[player].clone();
                        self.log(format!("{} jogou {} na mesa.", name, card));
                        self.after_play();
                    }
                    Some(cap) if e >= fly + hold => {
                        let mut idx = cap.clone();
                        idx.sort_unstable_by(|a, b| b.cmp(a));
                        let mut taken: Vec<Card> = idx.iter().map(|&i| self.r.table.remove(i)).collect();
                        taken.reverse();
                        let team = team_of(player);
                        let escova = self.r.table.is_empty();
                        self.r.last_capturer = Some(player);
                        let name = self.names[player].clone();
                        let list = taken.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
                        if escova {
                            self.r.escovas[team] += 1;
                            self.log(format!("{} levou {} com {} — ESCOVA!", name, list, card));
                            self.escova_fx("ESCOVA!", name);
                        } else {
                            self.log(format!("{} levou {} com {}.", name, list, card));
                        }
                        let mut cards = vec![card];
                        cards.extend(taken);
                        self.phase = Phase::Collect { cards, team, until: now + 0.6 * sp, next: Next::AfterPlay };
                    }
                    _ => {}
                }
            }
            Phase::Collect { until, .. } if now >= *until => {
                if let Phase::Collect { cards, team, next, .. } = std::mem::replace(&mut self.phase, Phase::Human) {
                    for c in &cards {
                        self.vis.remove(c);
                    }
                    self.r.captured[team].extend(cards);
                    match next {
                        Next::AfterPlay => self.after_play(),
                        Next::BeginTurn => self.begin_turn(),
                        Next::Score => self.finish_round(),
                    }
                }
            }
            _ => {}
        }
    }

    // ───────── alvos visuais ─────────

    fn captures_of(&self, c: Card) -> Vec<Vec<usize>> {
        find_captures(c, &self.r.table)
    }

    fn compute_targets(&mut self, now: f64) {
        let mut out = Vec::new();
        if matches!(self.phase, Phase::Menu) {
            self.targets = out;
            return;
        }
        // destaque das cartas da mesa
        let mut hl: Vec<(usize, Color)> = vec![];
        match &self.phase {
            Phase::Play { capture: Some(cap), start, .. } if now - start > 0.42 * self.speed() => {
                hl = cap.iter().map(|&i| (i, GOLD)).collect();
            }
            Phase::Human => {
                if let Some(sel) = self.selected {
                    let opts = self.captures_of(self.r.hands[0][sel]);
                    if let Some(k) = self.hover_option {
                        if let Some(o) = opts.get(k) {
                            hl = o.iter().map(|&i| (i, GOLD)).collect();
                        }
                    } else {
                        hl = opts.iter().flatten().map(|&i| (i, GREEN_HL)).collect();
                    }
                } else if let Some(h) = self.hovered {
                    hl = self.captures_of(self.r.hands[0][h]).iter().flatten().map(|&i| (i, GREEN_HL)).collect();
                }
            }
            _ => {}
        }
        let len = self.r.table.len();
        for (i, &c) in self.r.table.iter().enumerate() {
            let glow = hl.iter().find(|(j, _)| *j == i).map(|(_, c)| *c);
            out.push(Target { card: c, pos: self.table_pos(i, len), scale: 1.0, face_up: true, z: 10, glow });
        }
        for p in 0..self.n() {
            let len = self.r.hands[p].len();
            for (i, &c) in self.r.hands[p].iter().enumerate() {
                let (mut pos, scale) = self.hand_pos(p, i, len);
                let mut glow = None;
                if p == 0 {
                    let human_turn = matches!(self.phase, Phase::Human);
                    if self.selected == Some(i) {
                        pos.y -= 34.0;
                        glow = Some(GOLD);
                    } else if human_turn && self.hovered == Some(i) {
                        pos.y -= 20.0;
                    }
                    if human_turn && glow.is_none() && !self.captures_of(c).is_empty() {
                        glow = Some(with_alpha(GREEN_HL, 0.55));
                    }
                }
                out.push(Target { card: c, pos, scale, face_up: p == 0, z: 30 + i as i32, glow });
            }
        }
        match &self.phase {
            Phase::Play { card, capture, .. } => {
                let pos = match capture {
                    Some(cap) => self.table_pos(cap[0], len) + vec2(26.0, 20.0),
                    None => self.table_pos(len, len + 1),
                };
                out.push(Target { card: *card, pos, scale: 1.0, face_up: true, z: 80, glow: None });
            }
            Phase::Collect { cards, team, .. } => {
                let pos = self.pile_pos(*team);
                for (k, &c) in cards.iter().enumerate() {
                    out.push(Target { card: c, pos, scale: PILE_SCALE, face_up: false, z: 90 + k as i32, glow: None });
                }
            }
            _ => {}
        }
        out.sort_by_key(|t| t.z);
        self.targets = out;
    }

    fn update_vis(&mut self, now: f64, dt: f32) {
        let k = 1.0 - (-dt * 11.0 / self.speed() as f32).exp();
        let kf = 1.0 - (-dt * 9.0 / self.speed() as f32).exp();
        for t in &self.targets {
            let v = self.vis.entry(t.card).or_insert(Vis { pos: t.pos, scale: t.scale, face: 1.0, delay_until: 0.0 });
            if now < v.delay_until {
                continue;
            }
            v.pos += (t.pos - v.pos) * k;
            v.scale += (t.scale - v.scale) * k;
            let f = if t.face_up { 1.0 } else { 0.0 };
            v.face += (f - v.face) * kf;
        }
    }

    fn hover_hand(&self) -> Option<usize> {
        if !matches!(self.phase, Phase::Human) || self.show_rules {
            return None;
        }
        let m = self.g.mouse();
        let len = self.r.hands[0].len();
        for i in (0..len).rev() {
            let (pos, sc) = self.hand_pos(0, i, len);
            let (w, h) = (CARD_W * sc, CARD_H * sc);
            let lift = if self.selected == Some(i) { 34.0 } else { 20.0 };
            if m.x >= pos.x - w / 2.0 && m.x <= pos.x + w / 2.0 && m.y >= pos.y - h / 2.0 - lift && m.y <= pos.y + h / 2.0 {
                return Some(i);
            }
        }
        None
    }

    // ───────── UI ─────────

    fn button(&self, x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, active: bool, enabled: bool) -> bool {
        let g = &self.g;
        let m = g.mouse();
        let hover = enabled && m.x >= x && m.x <= x + w && m.y >= y && m.y <= y + h;
        let (top, bot, txt) = if active {
            (rgba(1.0, 0.86, 0.42, 1.0), rgba(0.80, 0.56, 0.16, 1.0), rgba(0.2, 0.1, 0.0, 1.0))
        } else if hover {
            (rgba(0.30, 0.30, 0.34, 0.98), rgba(0.20, 0.20, 0.24, 0.98), WHITE)
        } else {
            (rgba(0.19, 0.19, 0.22, 0.95), rgba(0.11, 0.11, 0.13, 0.95), rgba(0.92, 0.92, 0.92, 1.0))
        };
        g.rrect(x + 2.0, y + 3.0, w, h, 9.0, rgba(0.0, 0.0, 0.0, 0.35));
        g.rrect_grad(x, y, w, h, 9.0, top, bot);
        g.rrect_line(x, y, w, h, 9.0, 1.0, if hover { GOLD } else { rgba(1.0, 1.0, 1.0, 0.12) });
        g.text_c(label, x + w / 2.0, y + h / 2.0, size, txt, F::Bold, 0.0, 1.0);
        hover && self.clicked
    }

    fn modal_open(&self) -> bool {
        self.show_rules || matches!(self.phase, Phase::Summary { .. })
    }

    fn frame(&mut self) {
        self.g.view();
        let now = get_time();
        let dt = get_frame_time().min(0.05);
        self.clicked = is_mouse_button_pressed(MouseButton::Left);
        self.tick(now);
        self.hovered = self.hover_hand();
        self.compute_targets(now);
        self.update_vis(now, dt);
        for p in &mut self.particles {
            p.vel.y += 520.0 * dt;
            p.vel *= 1.0 - 0.9 * dt;
            p.pos += p.vel * dt;
            p.life -= dt;
            p.rot += p.spin * dt;
        }
        self.particles.retain(|p| p.life > 0.0);

        clear_background(rgba(0.05, 0.04, 0.035, 1.0));
        let mut acts = Vec::new();
        if matches!(self.phase, Phase::Menu) {
            self.draw_menu(&mut acts);
        } else {
            self.draw_game(now, &mut acts);
        }
        if self.show_rules {
            self.draw_rules(&mut acts);
        }
        if !self.show_rules {
            self.keyboard(&mut acts);
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.show_rules {
                acts.push(Action::Rules(false));
            } else {
                acts.push(Action::Cancel);
            }
        }
        for a in acts {
            self.handle(a);
        }
    }

    fn keyboard(&self, acts: &mut Vec<Action>) {
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || is_key_pressed(KeyCode::Space);
        match &self.phase {
            Phase::Human => {
                let keys = [
                    (KeyCode::Key1, KeyCode::Kp1),
                    (KeyCode::Key2, KeyCode::Kp2),
                    (KeyCode::Key3, KeyCode::Kp3),
                    (KeyCode::Key4, KeyCode::Kp4),
                    (KeyCode::Key5, KeyCode::Kp5),
                    (KeyCode::Key6, KeyCode::Kp6),
                    (KeyCode::Key7, KeyCode::Kp7),
                    (KeyCode::Key8, KeyCode::Kp8),
                    (KeyCode::Key9, KeyCode::Kp9),
                ];
                let pressed = keys.iter().position(|(k, kp)| is_key_pressed(*k) || is_key_pressed(*kp));
                if let Some(sel) = self.selected {
                    // com uma carta escolhida, os números escolhem a opção de captura
                    let opts = self.captures_of(self.r.hands[0][sel]);
                    if enter {
                        acts.push(Action::Choose(opts.into_iter().next()));
                    } else if is_key_pressed(KeyCode::Key0) || is_key_pressed(KeyCode::Kp0) {
                        acts.push(Action::Choose(None));
                    } else if let Some(k) = pressed.filter(|&k| k < opts.len()) {
                        acts.push(Action::Choose(Some(opts[k].clone())));
                    }
                } else if let Some(i) = pressed.filter(|&i| i < self.r.hands[0].len()) {
                    acts.push(Action::ClickHand(i));
                }
            }
            Phase::Summary { winner, .. } if enter => {
                acts.push(if winner.is_some() { Action::NewGame } else { Action::NextRound });
            }
            Phase::Menu if enter => acts.push(Action::Start),
            _ => {}
        }
    }

    fn handle(&mut self, a: Action) {
        match a {
            Action::SetPlayers(n) => self.set.players = n,
            Action::SetTarget(t) => self.set.target = t,
            Action::SetSetes(b) => self.set.setes = b,
            Action::SetFast(b) => self.set.fast = b,
            Action::SetHand(h) => self.set.hand4 = h,
            Action::SetIndices(b) => self.g.indices = b,
            Action::SetDeck(d) => {
                self.g.deck = d;
                set_deck(if d == 0 { Deck::Napolitano } else { Deck::Espanhol });
            }
            Action::Start | Action::NewGame => {
                self.banner = None;
                self.particles.clear();
                self.new_game();
            }
            Action::Rules(b) => self.show_rules = b,
            Action::ClickHand(i) => {
                if !matches!(self.phase, Phase::Human) {
                    return;
                }
                if self.selected == Some(i) {
                    self.selected = None;
                    return;
                }
                let caps = self.captures_of(self.r.hands[0][i]);
                if caps.is_empty() {
                    self.start_play(0, Move { hand_idx: i, capture: None });
                } else {
                    self.selected = Some(i);
                    self.hover_option = None;
                }
            }
            Action::Choose(cap) => {
                if let (Phase::Human, Some(i)) = (&self.phase, self.selected) {
                    self.start_play(0, Move { hand_idx: i, capture: cap });
                }
            }
            Action::Cancel => {
                self.selected = None;
                self.hover_option = None;
            }
            Action::NextRound => {
                self.dealer = (self.dealer + 1) % self.n();
                self.start_round();
            }
            Action::ToMenu => {
                self.phase = Phase::Menu;
                self.banner = None;
                self.particles.clear();
                self.selected = None;
            }
        }
    }

    fn draw_felt(&self, w: f32) {
        let g = &self.g;
        draw_texture_ex(
            &g.felt,
            g.tx(0.0),
            g.ty(0.0),
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(w * g.s, H * g.s)), ..Default::default() },
        );
    }

    fn draw_menu(&mut self, acts: &mut Vec<Action>) {
        self.draw_felt(W);
        let g = &self.g;
        let t = get_time() as f32;
        // leque de cartas decorativo
        let fan = [
            Card::new(1, Suit::Espadas),
            Card::new(9, Suit::Copas),
            Card::new(7, Suit::Ouros),
            Card::new(10, Suit::Paus),
            Card::new(8, Suit::Ouros),
        ];
        for (i, &c) in fan.iter().enumerate() {
            let off = i as f32 - 2.0;
            let bob = (t * 1.3 + i as f32 * 0.7).sin() * 4.0;
            let y = 128.0 + off.abs() * 12.0 + bob;
            draw_card(g, c, true, W / 2.0 + off * 74.0, y, 1.08, 1.0, if c.is_sete_belo() { Some(GOLD) } else { None });
        }
        g.text_c("ESCOVA 15", W / 2.0 + 3.0, 262.0 + 4.0, 76.0, rgba(0.0, 0.0, 0.0, 0.5), F::Serif, 0.0, 1.0);
        g.text_c("ESCOVA 15", W / 2.0, 262.0, 76.0, GOLD, F::Serif, 0.0, 1.0);
        let sub = if self.g.deck == 1 {
            "baralho espanhol · padrão catalão (Grimaud, 1860) · Sota 8, Cavalo 9, Rei 10"
        } else {
            "baralho napolitano · Fante 8, Cavalo 9, Rei 10"
        };
        g.text_c(sub, W / 2.0, 306.0, 18.0, rgba(1.0, 1.0, 1.0, 0.75), F::Sans, 0.0, 1.0);

        let (px, py, pw, ph) = (W / 2.0 - 300.0, 330.0, 600.0, 458.0);
        g.rrect(px + 4.0, py + 6.0, pw, ph, 18.0, rgba(0.0, 0.0, 0.0, 0.4));
        g.rrect_grad(px, py, pw, ph, 18.0, rgba(0.08, 0.10, 0.09, 0.92), rgba(0.04, 0.05, 0.05, 0.92));
        g.rrect_line(px, py, pw, ph, 18.0, 1.5, with_alpha(GOLD, 0.45));

        let en = !self.show_rules;
        let row = |i: f32| py + 20.0 + i * 53.0;
        let lx = px + 30.0;
        let bx = px + 230.0;
        let label = |s: &str, y: f32| g.text(s, lx, y + 27.0, 19.0, rgba(1.0, 1.0, 1.0, 0.85), F::Bold);

        label("Jogadores", row(0.0));
        if self.button(bx, row(0.0), 160.0, 40.0, "2 (1 × 1)", 17.0, self.set.players == 2, en) {
            acts.push(Action::SetPlayers(2));
        }
        if self.button(bx + 175.0, row(0.0), 175.0, 40.0, "4 (duplas)", 17.0, self.set.players == 4, en) {
            acts.push(Action::SetPlayers(4));
        }
        label("Meta de pontos", row(1.0));
        for (k, v) in [11u32, 15, 21, 31].iter().enumerate() {
            if self.button(bx + k as f32 * 88.0, row(1.0), 78.0, 40.0, &v.to_string(), 17.0, self.set.target == *v, en) {
                acts.push(Action::SetTarget(*v));
            }
        }
        label("Ponto dos setes", row(2.0));
        if self.button(bx, row(2.0), 160.0, 40.0, "Sim", 17.0, self.set.setes, en) {
            acts.push(Action::SetSetes(true));
        }
        if self.button(bx + 175.0, row(2.0), 175.0, 40.0, "Não", 17.0, !self.set.setes, en) {
            acts.push(Action::SetSetes(false));
        }
        label("Velocidade", row(3.0));
        if self.button(bx, row(3.0), 160.0, 40.0, "Normal", 17.0, !self.set.fast, en) {
            acts.push(Action::SetFast(false));
        }
        if self.button(bx + 175.0, row(3.0), 175.0, 40.0, "Rápida", 17.0, self.set.fast, en) {
            acts.push(Action::SetFast(true));
        }
        label("Cartas por jogador", row(4.0));
        if self.set.players == 4 {
            for (k, v) in [3usize, 9, 10].iter().enumerate() {
                if self.button(bx + k as f32 * 118.0, row(4.0), 108.0, 40.0, &v.to_string(), 17.0, self.set.hand4 == *v, en) {
                    acts.push(Action::SetHand(*v));
                }
            }
        } else {
            g.text("3 (com 2 jogadores)", bx + 8.0, row(4.0) + 27.0, 16.0, rgba(1.0, 1.0, 1.0, 0.5), F::Sans);
        }
        label("Baralho", row(5.0));
        if self.button(bx, row(5.0), 160.0, 40.0, "Napolitano", 17.0, self.g.deck == 0, en) {
            acts.push(Action::SetDeck(0));
        }
        if self.button(bx + 175.0, row(5.0), 175.0, 40.0, "Espanhol", 17.0, self.g.deck == 1, en) {
            acts.push(Action::SetDeck(1));
        }
        label("Mostrar números", row(6.0));
        if self.g.deck == 0 {
            if self.button(bx, row(6.0), 160.0, 40.0, "Sim", 17.0, self.g.indices, en) {
                acts.push(Action::SetIndices(true));
            }
            if self.button(bx + 175.0, row(6.0), 175.0, 40.0, "Não", 17.0, !self.g.indices, en) {
                acts.push(Action::SetIndices(false));
            }
        } else {
            g.text("já impressos nas cartas", bx + 8.0, row(6.0) + 27.0, 16.0, rgba(1.0, 1.0, 1.0, 0.5), F::Sans);
        }
        let by = py + ph - 62.0;
        if self.button(px + 30.0, by, 170.0, 48.0, "Regras", 19.0, false, en) {
            acts.push(Action::Rules(true));
        }
        if self.button(px + pw - 290.0, by, 260.0, 48.0, "JOGAR", 24.0, true, en) {
            acts.push(Action::Start);
        }
    }

    fn draw_stack(&self, pos: Vec2, count: usize, scale: f32) {
        let layers = count.div_ceil(5).min(7);
        for i in 0..layers {
            let o = i as f32 * 1.6;
            draw_card(&self.g, Card::new(1, Suit::Paus), false, pos.x - o * 0.5, pos.y - o, scale, 1.0, None);
        }
    }

    fn draw_game(&mut self, now: f64, acts: &mut Vec<Action>) {
        self.draw_felt(MAIN_W);
        let g = &self.g;
        let modal = self.modal_open();

        // marca d'água
        g.text_c("ESCOVA 15", 500.0, 384.0, 96.0, rgba(1.0, 1.0, 1.0, 0.045), F::Serif, 0.0, 1.0);
        g.rrect_line(130.0, 214.0, 740.0, 330.0, 40.0, 2.0, rgba(1.0, 1.0, 1.0, 0.06));

        // baralho
        if !self.r.deck.is_empty() {
            self.draw_stack(DECK_POS, self.r.deck.len(), 0.72);
            g.text_c(&format!("Baralho: {}", self.r.deck.len()), DECK_POS.x, DECK_POS.y + 62.0, 13.0, rgba(1.0, 1.0, 1.0, 0.8), F::Bold, 0.0, 1.0);
        }
        // montes recolhidos
        for team in 0..2 {
            let p = self.pile_pos(team);
            let n = self.r.captured[team].len();
            if n > 0 {
                self.draw_stack(p, n, PILE_SCALE);
            } else {
                g.rrect_line(p.x - 24.0, p.y - 36.0, 48.0, 72.0, 6.0, 1.5, rgba(1.0, 1.0, 1.0, 0.15));
            }
            let lbl_y = if team == 0 { p.y - 50.0 } else { p.y + 52.0 };
            g.text_c(&format!("{} cartas", n), p.x, lbl_y, 13.0, rgba(1.0, 1.0, 1.0, 0.85), F::Bold, 0.0, 1.0);
            let esc = self.r.escovas[team];
            if esc > 0 {
                g.rrect_grad(p.x - 34.0, lbl_y + if team == 0 { -30.0 } else { 9.0 }, 68.0, 20.0, 10.0, GOLD, GOLD_DARK);
                g.text_c(&format!("{} escova{}", esc, if esc > 1 { "s" } else { "" }), p.x, lbl_y + if team == 0 { -20.0 } else { 19.0 }, 11.5, rgba(0.2, 0.1, 0.0, 1.0), F::Bold, 0.0, 1.0);
            }
        }

        // nomes nos assentos
        for p in 0..self.n() {
            let (pos, _) = self.hand_pos(p, 1, 3);
            let hs = self.hand_size();
            let side_y = 400.0 - (hs - 1) as f32 * Self::side_spacing(hs) / 2.0 - 72.0;
            let at = match self.seat(p) {
                Seat::Bottom if hs > 3 => vec2(930.0, 700.0),
                Seat::Bottom => vec2(240.0, 742.0),
                Seat::Top => vec2(500.0, 164.0),
                Seat::Left => vec2(pos.x, side_y),
                Seat::Right => vec2(pos.x, side_y),
            };
            let active = self.r.turn == p && !matches!(self.phase, Phase::Summary { .. } | Phase::Dealing { .. });
            let name = &self.names[p];
            let wn = g.measure(name, 16.0, F::Bold).width + 34.0;
            let pulse = 0.6 + 0.4 * (now as f32 * 5.0).sin();
            if active {
                g.rrect(at.x - wn / 2.0 - 4.0, at.y - 18.0, wn + 8.0, 36.0, 18.0, with_alpha(GOLD, 0.35 * pulse));
            }
            let (top, bot) = if active { (rgba(1.0, 0.86, 0.42, 1.0), rgba(0.8, 0.56, 0.16, 1.0)) } else { (rgba(0.0, 0.0, 0.0, 0.55), rgba(0.0, 0.0, 0.0, 0.45)) };
            g.rrect_grad(at.x - wn / 2.0, at.y - 14.0, wn, 28.0, 14.0, top, bot);
            let tc = if active { rgba(0.2, 0.1, 0.0, 1.0) } else { WHITE };
            g.text_c(name, at.x, at.y, 16.0, tc, F::Bold, 0.0, 1.0);
            if p == self.dealer {
                let dx = at.x + wn / 2.0 + 14.0;
                g.circle(dx, at.y, 11.0, WHITE);
                g.circle(dx, at.y, 9.5, rgba(0.15, 0.3, 0.7, 1.0));
                g.text_c("D", dx, at.y, 12.0, WHITE, F::Bold, 0.0, 1.0);
            }
            if self.n() == 4 && p != 0 {
                let tag = if team_of(p) == 0 { "parceira" } else { "adversário" };
                g.text_c(tag, at.x, at.y + 24.0, 11.0, rgba(1.0, 1.0, 1.0, 0.55), F::Sans, 0.0, 1.0);
            }
            if matches!(self.phase, Phase::Thinking { .. }) && active {
                let dots = ".".repeat(((now * 3.0) as usize % 3) + 1);
                g.text(&format!("pensando{}", dots), at.x + wn / 2.0 + 30.0, at.y + 5.0, 13.0, rgba(1.0, 1.0, 1.0, 0.7), F::Sans);
            }
        }

        // cartas
        for t in &self.targets {
            let Some(v) = self.vis.get(&t.card) else { continue };
            if now < v.delay_until {
                continue;
            }
            let flip = (2.0 * v.face - 1.0).abs();
            let face = v.face > 0.5;
            draw_card(g, t.card, face, v.pos.x, v.pos.y, v.scale, flip, if face || !t.face_up { t.glow } else { None });
        }

        // clique na mão
        if !modal && self.clicked {
            if let Some(h) = self.hovered {
                acts.push(Action::ClickHand(h));
            }
        }

        // opções de captura (cada opção mostra as cartas em miniatura)
        self.hover_option = None;
        if let (Phase::Human, Some(sel)) = (&self.phase, self.selected) {
            let card = self.r.hands[0][sel];
            let opts = self.captures_of(card);
            let bw = 300.0;
            let bh = 56.0;
            let gap = 6.0;
            let n = opts.len();
            let x = 690.0;
            let total = n as f32 * (bh + gap) + 40.0 + 30.0;
            let bottom = if self.r.hands[0].len() > 3 { 556.0 } else { 790.0 };
            let mut y = bottom - total;
            g.rrect(x - 12.0, y - 10.0, bw + 24.0, total + 14.0, 14.0, rgba(0.0, 0.0, 0.0, 0.55));
            g.text(&format!("Com {}:", card), x, y + 14.0, 15.0, WHITE, F::Bold);
            y += 26.0;
            let m = g.mouse();
            for (k, o) in opts.iter().enumerate() {
                let escova = o.len() == self.r.table.len();
                if m.x >= x && m.x <= x + bw && m.y >= y && m.y <= y + bh {
                    self.hover_option = Some(k);
                }
                if self.button(x, y, bw, bh, "", 15.0, escova, !modal) {
                    acts.push(Action::Choose(Some(o.clone())));
                }
                let tc = if escova { rgba(0.2, 0.1, 0.0, 1.0) } else { WHITE };
                g.text(&format!("{}.", k + 1), x + 12.0, y + 33.0, 16.0, tc, F::Bold);
                let mini = 0.33;
                let step = (CARD_W * mini + 5.0).min(150.0 / o.len().max(1) as f32);
                for (j, &i) in o.iter().enumerate() {
                    draw_card(g, self.r.table[i], true, x + 52.0 + j as f32 * step, y + bh / 2.0, mini, 1.0, None);
                }
                let sum: u32 = o.iter().map(|&i| self.r.table[i].value() as u32).sum();
                let info = if escova { "ESCOVA!".to_string() } else { format!("{} + {} = 15", sum, card.value()) };
                let tw = g.measure(&info, 14.0, F::Bold).width;
                g.text(&info, x + bw - 12.0 - tw, y + 33.0, 14.0, tc, F::Bold);
                y += bh + gap;
            }
            if self.button(x, y, bw, 38.0, "Deixar na mesa (0)", 15.0, false, !modal) {
                acts.push(Action::Choose(None));
            }
        }

        // dica
        let hint = match &self.phase {
            Phase::Human => {
                if self.selected.is_some() {
                    "Escolha o que levar (Esc cancela)".to_string()
                } else if let Some(h) = self.hovered {
                    let c = self.r.hands[0][h];
                    if self.captures_of(c).is_empty() {
                        format!("{} não soma 15 — clique para deixá-la na mesa", c)
                    } else {
                        format!("Clique para levar cartas com {}", c)
                    }
                } else {
                    "Sua vez — escolha uma carta".to_string()
                }
            }
            Phase::Thinking { .. } | Phase::Play { .. } => format!("Vez de {}", self.names[self.r.turn]),
            Phase::Dealing { .. } => "Distribuindo...".to_string(),
            _ => String::new(),
        };
        if !hint.is_empty() {
            let sum = table_sum(&self.r.table);
            let wn = g.measure(&hint, 15.0, F::Bold).width + 30.0;
            g.rrect(500.0 - wn / 2.0, 548.0, wn, 26.0, 13.0, rgba(0.0, 0.0, 0.0, 0.45));
            g.text_c(&hint, 500.0, 561.0, 15.0, rgba(1.0, 0.95, 0.8, 1.0), F::Bold, 0.0, 1.0);
            if !self.r.table.is_empty() {
                g.text_c(&format!("soma da mesa: {}", sum), 500.0, 204.0, 13.0, rgba(1.0, 1.0, 1.0, 0.55), F::Bold, 0.0, 1.0);
            }
        }

        self.draw_panel(acts, modal);

        // faixa de escova
        if let Some(b) = &self.banner {
            let e = (now - b.start) as f32;
            if e > 2.0 {
                self.banner = None;
            } else {
                let g = &self.g;
                let alpha = if e < 0.15 { e / 0.15 } else if e > 1.6 { (2.0 - e) / 0.4 } else { 1.0 };
                let pop = 1.0 + 0.5 * (-e * 9.0).exp();
                g.rect(0.0, 318.0, MAIN_W, 124.0, rgba(0.0, 0.0, 0.0, 0.55 * alpha));
                g.rect(0.0, 318.0, MAIN_W, 2.0, with_alpha(GOLD, alpha));
                g.rect(0.0, 440.0, MAIN_W, 2.0, with_alpha(GOLD, alpha));
                g.text_c(&b.text, 503.0, 373.0, 74.0 * pop, rgba(0.0, 0.0, 0.0, 0.6 * alpha), F::Serif, 0.0, 1.0);
                g.text_c(&b.text, 500.0, 369.0, 74.0 * pop, with_alpha(GOLD, alpha), F::Serif, 0.0, 1.0);
                g.text_c(&b.sub, 500.0, 420.0, 20.0, with_alpha(WHITE, alpha), F::Bold, 0.0, 1.0);
            }
        }
        let g = &self.g;
        for p in &self.particles {
            let a = (p.life / 0.6).min(1.0);
            let (sn, cs) = p.rot.sin_cos();
            let w = p.size * cs.abs().max(0.2);
            g.rect(p.pos.x - w / 2.0, p.pos.y - p.size / 2.0, w, p.size * 0.6 + sn.abs() * 2.0, with_alpha(p.color, a));
        }

        if let Phase::Summary { .. } = self.phase {
            self.draw_summary(acts);
        }
    }

    fn draw_panel(&self, acts: &mut Vec<Action>, modal: bool) {
        let g = &self.g;
        let x0 = MAIN_W;
        g.rect(x0, 0.0, W - x0, H, rgba(0.07, 0.055, 0.05, 1.0));
        g.rect(x0, 0.0, 3.0, H, GOLD_DARK);
        let cx = x0 + (W - x0) / 2.0;
        g.text_c("ESCOVA 15", cx, 38.0, 32.0, GOLD, F::Serif, 0.0, 1.0);
        g.text_c(&format!("Rodada {}  ·  meta {} pontos", self.round_no, self.set.target), cx, 68.0, 14.0, rgba(1.0, 1.0, 1.0, 0.6), F::Sans, 0.0, 1.0);

        // placar
        for t in 0..2 {
            let y = 88.0 + t as f32 * 92.0;
            let (top, bot) = if t == 0 { (rgba(0.12, 0.30, 0.20, 1.0), rgba(0.07, 0.18, 0.12, 1.0)) } else { (rgba(0.32, 0.12, 0.12, 1.0), rgba(0.19, 0.07, 0.07, 1.0)) };
            g.rrect_grad(x0 + 16.0, y, 248.0, 82.0, 12.0, top, bot);
            g.text(&self.team_name(t), x0 + 30.0, y + 26.0, 16.0, WHITE, F::Bold);
            let sc = self.scores[t].to_string();
            let wsc = g.measure(&sc, 38.0, F::Serif).width;
            g.text(&sc, x0 + 250.0 - wsc, y + 52.0, 38.0, GOLD, F::Serif);
            let frac = (self.scores[t] as f32 / self.set.target as f32).min(1.0);
            g.rrect(x0 + 30.0, y + 64.0, 220.0, 7.0, 3.5, rgba(0.0, 0.0, 0.0, 0.4));
            if frac > 0.0 {
                g.rrect(x0 + 30.0, y + 64.0, 220.0 * frac, 7.0, 3.5, GOLD);
            }
            let c = &self.r.captured[t];
            let ouros = c.iter().filter(|c| c.suit == Suit::Ouros).count();
            let setes = c.iter().filter(|c| c.rank == 7).count();
            let belo = if c.iter().any(|c| c.is_sete_belo()) { " ★" } else { "" };
            g.text(&format!("{} cartas · {} ouros · {} setes{}", c.len(), ouros, setes, belo), x0 + 30.0, y + 50.0, 12.0, rgba(1.0, 1.0, 1.0, 0.7), F::Sans);
        }

        // registro
        let ly = 290.0;
        g.text("Jogadas", x0 + 20.0, ly, 16.0, GOLD, F::Bold);
        g.rect(x0 + 20.0, ly + 8.0, 240.0, 1.0, rgba(1.0, 1.0, 1.0, 0.15));
        let mut lines: Vec<(String, bool)> = vec![];
        for (i, l) in self.log.iter().enumerate() {
            let last = i + 1 == self.log.len();
            for w in g.wrap(l, 13.5, F::Sans, 236.0) {
                lines.push((w, last));
            }
        }
        let max_lines = 20;
        let start = lines.len().saturating_sub(max_lines);
        for (k, (l, last)) in lines[start..].iter().enumerate() {
            let c = if l.contains("ESCOVA") { GOLD } else if *last { WHITE } else { rgba(1.0, 1.0, 1.0, 0.62) };
            g.text(l, x0 + 20.0, ly + 30.0 + k as f32 * 19.0, 13.5, c, F::Sans);
        }

        if self.button(x0 + 20.0, H - 58.0, 115.0, 40.0, "Regras", 15.0, false, !modal) {
            acts.push(Action::Rules(true));
        }
        if self.button(x0 + 145.0, H - 58.0, 115.0, 40.0, "Menu", 15.0, false, !modal) {
            acts.push(Action::ToMenu);
        }
    }

    fn draw_summary(&self, acts: &mut Vec<Action>) {
        let Phase::Summary { lines, winner } = &self.phase else { return };
        let g = &self.g;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.55));
        let (pw, ph) = (640.0, 520.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.rrect(px + 5.0, py + 8.0, pw, ph, 20.0, rgba(0.0, 0.0, 0.0, 0.5));
        g.rrect_grad(px, py, pw, ph, 20.0, rgba(0.13, 0.11, 0.10, 0.98), rgba(0.07, 0.06, 0.055, 0.98));
        g.rrect_line(px, py, pw, ph, 20.0, 2.0, with_alpha(GOLD, 0.6));

        let title = match winner {
            Some(0) => if self.n() == 2 { "Você venceu!".to_string() } else { "Sua dupla venceu!".to_string() },
            Some(_) => if self.n() == 2 { "Você perdeu...".to_string() } else { "Sua dupla perdeu...".to_string() },
            None => format!("Fim da rodada {}", self.round_no),
        };
        g.text_c(&title, W / 2.0, py + 46.0, 36.0, GOLD, F::Serif, 0.0, 1.0);

        let c1 = px + 380.0;
        let c2 = px + 540.0;
        let mut y = py + 100.0;
        g.text_c(&self.team_name(0), c1, y, 15.0, rgba(0.6, 1.0, 0.7, 1.0), F::Bold, 0.0, 1.0);
        g.text_c(&self.team_name(1), c2, y, 15.0, rgba(1.0, 0.65, 0.6, 1.0), F::Bold, 0.0, 1.0);
        y += 16.0;
        let mut tot = [0, 0];
        for (i, l) in lines.iter().enumerate() {
            if i % 2 == 0 {
                g.rect(px + 30.0, y, pw - 60.0, 38.0, rgba(1.0, 1.0, 1.0, 0.04));
            }
            g.text(l.label, px + 46.0, y + 25.0, 17.0, WHITE, F::Sans);
            for (t, cx) in [(0usize, c1), (1usize, c2)] {
                tot[t] += l.points[t];
                let d = &l.detail[t];
                g.text_c(d, cx - 16.0, y + 19.0, 16.0, rgba(1.0, 1.0, 1.0, 0.75), F::Sans, 0.0, 1.0);
                if l.points[t] > 0 {
                    g.rrect_grad(cx + 22.0, y + 8.0, 34.0, 22.0, 11.0, GOLD, GOLD_DARK);
                    g.text_c(&format!("+{}", l.points[t]), cx + 39.0, y + 19.0, 14.0, rgba(0.2, 0.1, 0.0, 1.0), F::Bold, 0.0, 1.0);
                }
            }
            y += 38.0;
        }
        y += 8.0;
        g.rect(px + 30.0, y, pw - 60.0, 1.5, with_alpha(GOLD, 0.5));
        y += 30.0;
        g.text("Pontos na rodada", px + 46.0, y, 18.0, WHITE, F::Bold);
        g.text_c(&tot[0].to_string(), c1, y - 6.0, 20.0, WHITE, F::Bold, 0.0, 1.0);
        g.text_c(&tot[1].to_string(), c2, y - 6.0, 20.0, WHITE, F::Bold, 0.0, 1.0);
        y += 40.0;
        g.text("PLACAR", px + 46.0, y, 22.0, GOLD, F::Bold);
        g.text_c(&self.scores[0].to_string(), c1, y - 8.0, 32.0, GOLD, F::Serif, 0.0, 1.0);
        g.text_c(&self.scores[1].to_string(), c2, y - 8.0, 32.0, GOLD, F::Serif, 0.0, 1.0);

        let by = py + ph - 68.0;
        let en = !self.show_rules;
        if winner.is_some() {
            if self.button(px + 40.0, by, 250.0, 46.0, "Menu", 18.0, false, en) {
                acts.push(Action::ToMenu);
            }
            if self.button(px + pw - 290.0, by, 250.0, 46.0, "Jogar de novo", 20.0, true, en) {
                acts.push(Action::NewGame);
            }
        } else {
            let [a, b] = self.scores;
            if a == b && a >= self.set.target {
                g.text_c("Empate acima da meta: mais uma rodada!", W / 2.0, by - 14.0, 15.0, WHITE, F::Bold, 0.0, 1.0);
            }
            if self.button(W / 2.0 - 140.0, by, 280.0, 46.0, "Próxima rodada", 20.0, true, en) {
                acts.push(Action::NextRound);
            }
        }
    }

    fn draw_rules(&self, acts: &mut Vec<Action>) {
        let g = &self.g;
        g.rect(0.0, 0.0, W, H, rgba(0.0, 0.0, 0.0, 0.6));
        let (pw, ph) = (900.0, 720.0);
        let (px, py) = (W / 2.0 - pw / 2.0, H / 2.0 - ph / 2.0);
        g.rrect_grad(px, py, pw, ph, 20.0, rgba(0.13, 0.11, 0.10, 0.99), rgba(0.07, 0.06, 0.055, 0.99));
        g.rrect_line(px, py, pw, ph, 20.0, 2.0, with_alpha(GOLD, 0.6));
        g.text_c("Regras da Escova 15", W / 2.0, py + 42.0, 32.0, GOLD, F::Serif, 0.0, 1.0);
        let rules: &[(&str, bool)] = &[
            ("O jogo", true),
            ("Baralho de 40 cartas: Ouros, Copas, Espadas e Paus. Napolitano: Ás=1, 2 a 7 = número, Fante=8, Cavalo=9, Rei=10. Espanhol (sem 8 e 9): Sota (10) vale 8, Cavalo (11) vale 9, Rei (12) vale 10.", false),
            ("Cada jogador recebe 3 cartas e 4 vão para a mesa (com 4 jogadores pode-se dar 9 cartas, numa única mão, ou 10 cartas, todo o baralho, começando com a mesa vazia). Se as 4 da mesa somarem 15, o distribuidor leva e marca uma escova (somando 30 em dois grupos de 15, marca duas).", false),
            ("Na sua vez, jogue uma carta: se ela somar exatamente 15 com uma ou mais cartas da mesa, você leva todas. Senão, ela fica na mesa. Limpar a mesa é ESCOVA (1 ponto).", false),
            ("Quando as mãos acabam, cada um recebe mais 3 cartas. No fim do baralho, as sobras da mesa vão para quem fez a última captura. Com 4 jogadores, as duplas são formadas por quem senta frente a frente.", false),
            ("Pontos no fim de cada rodada (empate: ninguém marca)", true),
            ("• 1 por escova   • Maioria das cartas   • Maioria dos ouros   • Sete Belo (7 de Ouros)   • Maioria dos setes (opcional)", false),
            ("• Primeira: soma da melhor carta de cada naipe — 7=21, 6=18, Ás=16, 5=15, 4=14, 3=13, 2=12, figuras=10. É preciso ter os 4 naipes.", false),
            ("Vence quem alcançar a meta. Empate acima da meta: joga-se mais uma rodada.", false),
            ("Como jogar aqui", true),
            ("Passe o mouse sobre suas cartas: as que brilham em verde podem capturar, e as cartas da mesa envolvidas acendem. Clique para jogar; se houver mais de uma combinação, escolha qual levar.", false),
            ("Teclado: os números escolhem a carta (e depois a opção de captura) · Enter leva a primeira opção · 0 deixa na mesa · Esc cancela.", false),
        ];
        let mut y = py + 92.0;
        for (txt, head) in rules {
            if *head {
                y += 6.0;
                g.text(txt, px + 40.0, y, 19.0, GOLD, F::Bold);
                y += 28.0;
            } else {
                for l in g.wrap(txt, 16.0, F::Sans, pw - 80.0) {
                    g.text(&l, px + 40.0, y, 16.0, rgba(1.0, 1.0, 1.0, 0.88), F::Sans);
                    y += 23.0;
                }
                y += 6.0;
            }
        }
        if self.button(W / 2.0 - 100.0, py + ph - 64.0, 200.0, 44.0, "Fechar", 18.0, true, true) {
            acts.push(Action::Rules(false));
        }
    }
}

fn conf() -> Conf {
    Conf {
        window_title: "Escova 15".to_string(),
        window_width: 1280,
        window_height: 800,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let sans = load_ttf_font_from_bytes(include_bytes!("../../assets/DejaVuSans.ttf")).unwrap();
    let bold = load_ttf_font_from_bytes(include_bytes!("../../assets/DejaVuSans-Bold.ttf")).unwrap();
    let serif = load_ttf_font_from_bytes(include_bytes!("../../assets/DejaVuSerif-Bold.ttf")).unwrap();
    let mut rng = Rng::from_time();
    let felt = gen_felt(&mut rng);
    let cards = [
        NAP_IMAGES.iter().map(|b| load_jpeg(b)).collect(),
        ESP_IMAGES.iter().map(|b| load_jpeg(b)).collect(),
    ];
    let back = [load_jpeg(NAP_BACK), load_jpeg(ESP_BACK)];
    let g = Gfx { s: 1.0, ox: 0.0, oy: 0.0, sans, bold, serif, felt, cards, back, deck: 0, indices: true };
    let mut app = App::new(g, rng);
    if std::env::args().any(|a| a == "--demo") {
        app.new_game();
    }
    loop {
        app.frame();
        next_frame().await;
    }
}
