//! HTTP routes: health check, landing page, privacy policy, leaderboard JSON and the
//! WebSocket endpoint. Pages are self-contained (inline CSS, no external assets).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use escova_core::protocol::{FeedbackKind, RankRow, clean_country};

use crate::Shared;

pub fn router(app: Arc<Shared>) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/", get(landing))
        .route("/privacy", get(privacy))
        .route("/delete-account", get(delete_account))
        .route("/feedback", get(feedback))
        .route("/api/leaderboard", get(api_leaderboard))
        .route("/ws", get(crate::ws::ws_route))
        .fallback(|| async { (StatusCode::NOT_FOUND, "not found") })
        .with_state(app)
}

/// Escapes text for HTML content and attribute values.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Flag emoji from an ISO country code (regional indicator symbols).
fn flag(cc: &str) -> String {
    if cc.len() != 2 || !cc.bytes().all(|b| b.is_ascii_uppercase()) {
        return String::new();
    }
    cc.bytes()
        .filter_map(|b| char::from_u32(0x1F1E6 + (b - b'A') as u32))
        .collect()
}

fn html_page(body: String, max_age: u32) -> Response {
    let mut r = Html(body).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; img-src data:"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!("public, max-age={max_age}")) {
        h.insert(header::CACHE_CONTROL, v);
    }
    r
}

const FAVICON: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Crect x='10' y='4' width='44' height='56' rx='7' fill='%230b1a33' stroke='%23e8c35a' stroke-width='4'/%3E%3Ctext x='32' y='42' font-family='Georgia,serif' font-size='26' font-weight='700' fill='%23e8c35a' text-anchor='middle'%3E15%3C/text%3E%3C/svg%3E";

const STYLE: &str = r#"
:root{--bg:#07142b;--bg2:#0d2147;--panel:#11295a;--line:#2a4a86;--gold:#e8c35a;--gold2:#b98d2c;--text:#eef2fb;--muted:#a7b6d3}
*{box-sizing:border-box}
html,body{margin:0}
body{font-family:system-ui,-apple-system,"Segoe UI",Roboto,Ubuntu,sans-serif;color:var(--text);line-height:1.55;
 background:radial-gradient(1200px 600px at 50% -10%,#1b3a78 0%,transparent 60%),linear-gradient(180deg,var(--bg2),var(--bg) 70%);min-height:100vh}
a{color:var(--gold)}
.wrap{max-width:960px;margin:0 auto;padding:0 20px}
header.hero{text-align:center;padding:56px 0 28px}
.logo{display:inline-flex;gap:10px;margin-bottom:18px}
.card{width:58px;height:82px;border-radius:9px;border:2px solid var(--gold);background:linear-gradient(160deg,#16336d,#0a1834);
 display:flex;align-items:center;justify-content:center;font:700 26px Georgia,serif;color:var(--gold);box-shadow:0 8px 24px rgba(0,0,0,.45)}
.card:nth-child(1){transform:rotate(-10deg) translateY(6px)}.card:nth-child(3){transform:rotate(10deg) translateY(6px)}
h1{font:700 clamp(40px,8vw,68px)/1.05 Georgia,"Times New Roman",serif;margin:0;letter-spacing:.5px;
 background:linear-gradient(180deg,#ffe9a8,var(--gold) 45%,var(--gold2));-webkit-background-clip:text;background-clip:text;color:transparent}
.tag{color:var(--muted);font-size:clamp(16px,2.4vw,19px);margin:12px auto 22px;max-width:620px}
.online{display:inline-flex;align-items:center;gap:9px;padding:8px 16px;border:1px solid var(--line);border-radius:999px;background:rgba(17,41,90,.6)}
.dot{width:10px;height:10px;border-radius:50%;background:#4ade80;box-shadow:0 0 10px #4ade80}
.cta{margin-top:24px}
.btn{display:inline-block;padding:13px 26px;border-radius:12px;font-weight:700;text-decoration:none;color:#1a1300;
 background:linear-gradient(180deg,#ffe08a,var(--gold) 50%,var(--gold2));box-shadow:0 6px 18px rgba(232,195,90,.25)}
.btn:hover{filter:brightness(1.06)}
main{display:grid;grid-template-columns:1fr 1fr;gap:20px;padding:20px 0 40px}
@media (max-width:760px){main{grid-template-columns:1fr}}
section.panel{background:linear-gradient(180deg,rgba(17,41,90,.92),rgba(12,30,66,.92));border:1px solid var(--line);border-radius:16px;padding:22px 24px;box-shadow:0 10px 30px rgba(0,0,0,.3)}
section.panel h2{margin:0 0 12px;font:700 22px Georgia,serif;color:var(--gold)}
ul.rules{margin:0;padding-left:20px}ul.rules li{margin:6px 0}
table{width:100%;border-collapse:collapse;font-size:15px}
th{color:var(--muted);font-weight:600;text-align:left;border-bottom:1px solid var(--line);padding:6px 4px}
td{padding:7px 4px;border-bottom:1px solid rgba(42,74,134,.45)}
td.n{width:2.2em;color:var(--muted)}td.t{text-align:right;color:var(--gold);font-weight:700;white-space:nowrap}
tr:nth-child(1) td.n{color:#ffd54a}tr:nth-child(2) td.n{color:#d7dde8}tr:nth-child(3) td.n{color:#e0a46b}
.empty{color:var(--muted)}
footer{border-top:1px solid var(--line);color:var(--muted);text-align:center;padding:22px 0 34px;font-size:14px}
footer a{margin:0 8px}
.doc{max-width:820px}.doc h1{font-size:44px;margin-top:40px}.doc h2{color:var(--gold);font-family:Georgia,serif;margin-top:34px}
.doc h3{margin-bottom:6px}.doc section.panel{margin:18px 0}.lang a{margin-right:14px}
"#;

fn layout(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{title}</title><meta name=\"description\" content=\"Escova 15: the classic card game of adding up to 15, online.\">\
<meta name=\"theme-color\" content=\"#07142b\"><link rel=\"icon\" href=\"{FAVICON}\"><style>{STYLE}</style></head><body>{body}</body></html>"
    )
}

async fn landing(State(app): State<Arc<Shared>>) -> Response {
    let (online, top) = {
        let mut st = app.lock();
        let online = st.online();
        let (rows, _) = st.top_rows(None, 10);
        (online, rows)
    };
    let mut table = String::new();
    if top.is_empty() {
        table.push_str("<p class=\"empty\">No ranked matches yet. Be the first on the board!</p>");
    } else {
        table.push_str("<table><thead><tr><th>#</th><th>Player</th><th style=\"text-align:right\">Trophies</th></tr></thead><tbody>");
        for r in &top {
            let _ = write!(
                table,
                "<tr><td class=\"n\">{}</td><td>{} {}</td><td class=\"t\">{} 🏆</td></tr>",
                r.pos,
                flag(&r.country),
                esc(&r.name),
                r.trophies
            );
        }
        table.push_str("</tbody></table>");
    }
    let store = match &app.cfg.store_url {
        Some(url) => format!(
            "<div class=\"cta\"><a class=\"btn\" href=\"{}\">Get Escova 15 from the Microsoft Store</a></div>",
            esc(url)
        ),
        None => String::new(),
    };
    let players = if online == 1 { "player" } else { "players" };
    let body = format!(
        r#"<div class="wrap"><header class="hero">
<div class="logo" aria-hidden="true"><div class="card">7</div><div class="card">15</div><div class="card">8</div></div>
<h1>Escova 15</h1>
<p class="tag">The classic Italian and Brazilian card game: play a card, capture table cards that add up to exactly 15, and sweep the table for an <em>escova</em>.</p>
<div class="online"><span class="dot"></span><strong>{online}</strong>&nbsp;{players} online now</div>
{store}
</header>
<main>
<section class="panel"><h2>How to play</h2><ul class="rules">
<li>The 40-card Neapolitan deck; Ace = 1 up to King = 10.</li>
<li>Your card plus the cards you take from the table must add up to 15.</li>
<li>Clearing the table is an <em>escova</em>: one point each.</li>
<li>Points for most cards, most coins, the seven of coins and the <em>primiera</em>.</li>
<li>Ranked 1v1 with trophies and leagues, Arena events every three hours, 2v2 with random partners, or private rooms with friends.</li>
</ul></section>
<section class="panel"><h2>Top 10</h2>{table}</section>
</main></div>
<footer><div class="wrap"><a href="/privacy">Privacy policy</a>·<a href="/delete-account">Delete your account</a>·<a href="/api/leaderboard">Leaderboard (JSON)</a></div></footer>"#
    );
    html_page(layout("Escova 15 — play online", &body), 30)
}

/// How to delete an account, with and without the game at hand (the store listing links
/// here, as Google Play asks).
async fn delete_account(State(app): State<Arc<Shared>>) -> Response {
    let email = esc(&app.cfg.contact_email);
    let mail = format!("<a href=\"mailto:{email}?subject=Escova%2015%20-%20delete%20account\">{email}</a>");
    let body = format!(
        r##"<div class="wrap doc">
<h1>Delete your account</h1>
<p class="lang"><a href="#en">English</a><a href="#pt">Português (Brasil)</a><a href="#es">Español</a></p>

<section class="panel" id="en" lang="en">
<h2>Delete your Escova 15 account</h2>
<h3>In the game (at once)</h3>
<ol><li>Open <strong>Settings</strong>, then <strong>Account</strong>.</li><li>Choose <strong>Delete account</strong> and confirm.</li></ol>
<h3>Without the game</h3>
<p>Write to {mail} with your nickname and, if you have one, the user name you sign in with. Never send your password. We may ask something only the owner of the account would know, and we delete it within 30 days.</p>
<h3>What is deleted</h3>
<p>Everything the server keeps about you: nickname, country, statistics, trophies, user name and password, friends, cloud save and the messages you sent us. Nothing is kept, and it cannot be undone. To delete only your messages to us, write to the same address.</p>
</section>

<section class="panel" id="pt" lang="pt-BR">
<h2>Excluir a sua conta do Escova 15</h2>
<h3>No jogo (na hora)</h3>
<ol><li>Abra <strong>Configurações</strong> e depois <strong>Conta</strong>.</li><li>Escolha <strong>Excluir conta</strong> e confirme.</li></ol>
<h3>Sem o jogo</h3>
<p>Escreva para {mail} com o seu apelido e, se tiver, o usuário com que você entra. Nunca envie a sua senha. Podemos perguntar algo que só o dono da conta saberia, e a exclusão é feita em até 30 dias.</p>
<h3>O que é excluído</h3>
<p>Tudo o que o servidor guarda sobre você: apelido, país, estatísticas, troféus, usuário e senha, amigos, salvamento na nuvem e as mensagens que você nos enviou. Nada é mantido, e não há como desfazer. Para excluir apenas as mensagens, escreva para o mesmo endereço.</p>
</section>

<section class="panel" id="es" lang="es">
<h2>Eliminar tu cuenta de Escova 15</h2>
<h3>En el juego (al momento)</h3>
<ol><li>Abre <strong>Ajustes</strong> y luego <strong>Cuenta</strong>.</li><li>Elige <strong>Eliminar cuenta</strong> y confirma.</li></ol>
<h3>Sin el juego</h3>
<p>Escribe a {mail} con tu apodo y, si lo tienes, el usuario con el que entras. No envíes nunca tu contraseña. Podemos preguntarte algo que solo sabría el dueño de la cuenta, y la eliminamos en un plazo de 30 días.</p>
<h3>Qué se elimina</h3>
<p>Todo lo que el servidor guarda sobre ti: apodo, país, estadísticas, trofeos, usuario y contraseña, amigos, guardado en la nube y los mensajes que nos enviaste. No se conserva nada y no se puede deshacer. Para eliminar solo los mensajes, escribe a la misma dirección.</p>
</section>
</div>
<footer><div class="wrap"><a href="/">Escova 15</a>·<a href="/privacy">Privacy policy</a></div></footer>"##
    );
    html_page(layout("Escova 15 — Delete your account", &body), 3600)
}

/// Messages shown on the developers' page.
const FEEDBACK_SHOWN: usize = 500;

/// The players' messages, for the developers: behind a password (`FEEDBACK_PASSWORD`), and
/// not there at all without one.
async fn feedback(State(app): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    let Some(pass) = &app.cfg.feedback_password else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let given = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(basic_password);
    if !given.as_deref().is_some_and(|g| same(g.as_bytes(), pass.as_bytes())) {
        if given.is_some() {
            // slows down whoever guesses
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let ask = [(header::WWW_AUTHENTICATE, "Basic realm=\"Escova 15\", charset=\"UTF-8\"")];
        return (StatusCode::UNAUTHORIZED, ask, "password needed").into_response();
    }
    let list = match app.store.feedback_list(FEEDBACK_SHOWN).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!("reading the messages failed: {e}");
            return (StatusCode::SERVICE_UNAVAILABLE, "the messages cannot be read right now").into_response();
        }
    };
    let now = escova_core::protocol::now_secs();
    let mut rows = String::new();
    for f in &list {
        let kind = match f.kind {
            FeedbackKind::Idea => "💡 Sugestão",
            FeedbackKind::Problem => "🐞 Problema",
            FeedbackKind::Praise => "❤ Elogio",
        };
        let mins = now.saturating_sub(f.at) / 60;
        let ago = match mins {
            0..60 => format!("{mins} min"),
            60..2880 => format!("{} h", mins / 60),
            _ => format!("{} dias", mins / 1440),
        };
        let _ = write!(
            rows,
            "<section class=\"panel\"><h3>{kind} · {}</h3><p>{}</p><p class=\"empty\">há {ago} · {} · {} · {}</p></section>",
            esc(&f.name),
            esc(&f.text),
            esc(&f.app),
            esc(&f.platform),
            esc(&f.lang)
        );
    }
    if list.is_empty() {
        rows.push_str("<p class=\"empty\">Nenhuma mensagem ainda.</p>");
    }
    let body = format!("<div class=\"wrap doc\" lang=\"pt-BR\"><h1>Mensagens dos jogadores</h1>{rows}</div>");
    let mut r = html_page(layout("Escova 15 — Mensagens", &body), 0);
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// The password of an HTTP Basic `Authorization` header (`Basic base64(user:password)`).
fn basic_password(value: &str) -> Option<String> {
    let (scheme, data) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for b in data.trim().trim_end_matches('=').bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6 | u32::from(v)) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    let text = String::from_utf8(out).ok()?;
    text.split_once(':').map(|(_, p)| p.to_string())
}

/// Compares two passwords in a time that does not tell how much of them agrees.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

async fn privacy(State(app): State<Arc<Shared>>) -> Response {
    let email = esc(&app.cfg.contact_email);
    let mail = format!("<a href=\"mailto:{email}\">{email}</a>");
    let body = format!(
        r##"<div class="wrap doc">
<h1>Privacy policy</h1>
<p class="lang"><a href="#en">English</a><a href="#pt">Português (Brasil)</a><a href="#es">Español</a></p>
<p><em>Effective date: December 28, 2026.</em></p>

<section class="panel" id="en" lang="en">
<h2>English</h2>
<p>This policy explains what the Escova 15 online server stores when you play online. Offline play sends nothing to us, apart from the cloud save described below for players who have an online account.</p>
<h3>What we store</h3>
<ul>
<li>The nickname you choose and, if you pick one, your country.</li>
<li>Your cosmetic choices (avatar, frame, card back) and account level.</li>
<li>Match statistics: trophies, best trophies, wins, losses, escovas and win streaks, plus when the account was created and last used.</li>
<li>A random account token generated by the server and kept on your device to recognise you. It is not linked to your identity.</li>
<li>If you create a login (Settings, Account): the user name you choose and a salted hash of your password (Argon2id), which lets the server check the password without knowing it. The password itself is never stored.</li>
<li>Your cloud save, while automatic sync is on (Settings, Account): your game progress (coins, collection, Journey, challenges, statistics and recent matches), so it can be restored on another device. Your settings stay on your device.</li>
<li>The players you add as friends, and the players you met in online matches lately.</li>
<li>The messages you choose to send us (Settings, Send feedback), with your nickname, the version of the game, the system it runs on and its language. Please do not write personal details in them.</li>
</ul>
<p>Typed chat messages are passed on to the other players of the match and are <strong>not</strong> stored. Link codes for another device last ten minutes and are kept only in memory.</p>
<p>We do <strong>not</strong> collect your e-mail address, real name, contacts or location. There are no ads, no analytics or tracking tools, and we do not sell or share your data with third parties. Your IP address is used only in memory to protect the server from abuse and is not stored.</p>
<h3>How we use it</h3>
<p>Only to run online play: matchmaking, matches, private rooms, player profiles, the leaderboards and the cloud save, and your messages to improve the game. Your nickname, country, cosmetics and statistics are visible to other players; your cloud save is not.</p>
<p>Copies of the game downloaded outside the Microsoft Store and Google Play ask GitHub, where the game is published, whether a new version exists, at most every six hours. That request goes to GitHub, not to us, and carries no game data.</p>
<h3>Storage and deletion</h3>
<p>Data is kept on our server provider while your account exists. You can delete it, with everything kept about you, in the game (Settings, Account, Delete account), at once and for good; or write to {mail} with your nickname and we will delete it within 30 days. See <a href="/delete-account">how to delete your account</a>.</p>
<h3>Children</h3>
<p>The game is suitable for all ages and collects no personal information beyond what is listed above. Players should choose a nickname that does not reveal their real name. Parents may ask for deletion at the address above.</p>
<h3>Changes</h3>
<p>If this policy changes, the new version will be published on this page with a new effective date.</p>
</section>

<section class="panel" id="pt" lang="pt-BR">
<h2>Português (Brasil)</h2>
<p>Esta política explica o que o servidor online do Escova 15 guarda quando você joga online. O modo offline não envia nada para nós, exceto o salvamento na nuvem descrito abaixo, para quem tem conta online.</p>
<h3>O que guardamos</h3>
<ul>
<li>O apelido que você escolher e, se você informar, o seu país.</li>
<li>Suas escolhas de visual (avatar, moldura, verso das cartas) e o nível da conta.</li>
<li>Estatísticas das partidas: troféus, recorde de troféus, vitórias, derrotas, escovas e sequências de vitórias, além de quando a conta foi criada e usada pela última vez.</li>
<li>Um código aleatório da conta, gerado pelo servidor e guardado no seu dispositivo para reconhecer você. Ele não está ligado à sua identidade.</li>
<li>Se você criar um login (Configurações, Conta): o usuário que você escolher e um hash com sal da sua senha (Argon2id), que permite ao servidor conferir a senha sem conhecê-la. A senha em si nunca é guardada.</li>
<li>Seu salvamento na nuvem, enquanto a sincronização automática estiver ligada (Configurações, Conta): o progresso do jogo (moedas, coleção, Jornada, desafios, estatísticas e partidas recentes), para ser restaurado em outro aparelho. Suas configurações ficam no seu dispositivo.</li>
<li>Os jogadores que você adicionar como amigos e os que encontrou há pouco em partidas online.</li>
<li>As mensagens que você decidir nos enviar (Configurações, Enviar opinião), com o seu apelido, a versão do jogo, o sistema em que ele roda e o idioma. Por favor, não escreva dados pessoais nelas.</li>
</ul>
<p>As mensagens digitadas no chat são repassadas aos outros jogadores da partida e <strong>não</strong> são armazenadas. Os códigos para vincular outro aparelho valem dez minutos e ficam apenas na memória.</p>
<p><strong>Não</strong> coletamos e-mail, nome real, contatos ou localização. Não há anúncios nem ferramentas de análise ou rastreamento, e não vendemos nem compartilhamos seus dados com terceiros. Seu endereço IP é usado apenas na memória para proteger o servidor contra abusos e não é armazenado.</p>
<h3>Como usamos</h3>
<p>Somente para o jogo online: busca de partidas, partidas, salas privadas, perfis, rankings e o salvamento na nuvem, e as suas mensagens para melhorar o jogo. Seu apelido, país, visual e estatísticas ficam visíveis para outros jogadores; seu salvamento na nuvem, não.</p>
<p>As cópias do jogo baixadas fora da Microsoft Store e do Google Play perguntam ao GitHub, onde o jogo é publicado, se há uma versão nova, no máximo a cada seis horas. Esse pedido vai para o GitHub, não para nós, e não leva dados do jogo.</p>
<h3>Armazenamento e exclusão</h3>
<p>Os dados ficam no nosso provedor de servidor enquanto a conta existir. Você pode excluí-la, com tudo o que guardamos sobre você, no próprio jogo (Configurações, Conta, Excluir conta), na hora e para sempre; ou escreva para {mail} informando o seu apelido, e a exclusão será feita em até 30 dias. Veja <a href="/delete-account#pt">como excluir a sua conta</a>.</p>
<h3>Crianças</h3>
<p>O jogo é adequado para todas as idades e não coleta dados pessoais além dos listados acima. Recomendamos escolher um apelido que não revele o nome real. Pais ou responsáveis podem pedir a exclusão pelo endereço acima.</p>
<h3>Alterações</h3>
<p>Se esta política mudar, a nova versão será publicada nesta página com uma nova data de vigência.</p>
</section>

<section class="panel" id="es" lang="es">
<h2>Español</h2>
<p>Esta política explica qué guarda el servidor en línea de Escova 15 cuando juegas en línea. El modo sin conexión no nos envía nada, salvo el guardado en la nube descrito abajo, para quien tiene cuenta en línea.</p>
<h3>Qué guardamos</h3>
<ul>
<li>El apodo que elijas y, si lo indicas, tu país.</li>
<li>Tus elecciones estéticas (avatar, marco, reverso de las cartas) y el nivel de la cuenta.</li>
<li>Estadísticas de las partidas: trofeos, récord de trofeos, victorias, derrotas, escobas y rachas de victorias, además de cuándo se creó y se usó por última vez la cuenta.</li>
<li>Un código aleatorio de cuenta, generado por el servidor y guardado en tu dispositivo para reconocerte. No está vinculado a tu identidad.</li>
<li>Si creas un acceso (Ajustes, Cuenta): el usuario que elijas y un hash con sal de tu contraseña (Argon2id), que permite al servidor comprobar la contraseña sin conocerla. La contraseña en sí nunca se guarda.</li>
<li>Tu guardado en la nube, mientras la sincronización automática esté activada (Ajustes, Cuenta): el progreso del juego (monedas, colección, Travesía, desafíos, estadísticas y partidas recientes), para restaurarlo en otro dispositivo. Tus ajustes se quedan en tu dispositivo.</li>
<li>Los jugadores que añadas como amigos y los que encontraste hace poco en partidas en línea.</li>
<li>Los mensajes que decidas enviarnos (Ajustes, Enviar opinión), con tu apodo, la versión del juego, el sistema en el que funciona y el idioma. Por favor, no escribas datos personales en ellos.</li>
</ul>
<p>Los mensajes escritos en el chat se envían a los demás jugadores de la partida y <strong>no</strong> se almacenan. Los códigos para vincular otro dispositivo duran diez minutos y solo se guardan en memoria.</p>
<p><strong>No</strong> recopilamos correo electrónico, nombre real, contactos ni ubicación. No hay anuncios ni herramientas de análisis o seguimiento, y no vendemos ni compartimos tus datos con terceros. Tu dirección IP solo se usa en memoria para proteger el servidor contra abusos y no se almacena.</p>
<h3>Cómo los usamos</h3>
<p>Solo para el juego en línea: emparejamiento, partidas, salas privadas, perfiles, clasificaciones y el guardado en la nube, y tus mensajes para mejorar el juego. Tu apodo, país, aspecto y estadísticas son visibles para otros jugadores; tu guardado en la nube, no.</p>
<p>Las copias del juego descargadas fuera de Microsoft Store y Google Play preguntan a GitHub, donde se publica el juego, si hay una versión nueva, como máximo cada seis horas. Esa consulta va a GitHub, no a nosotros, y no lleva datos del juego.</p>
<h3>Almacenamiento y eliminación</h3>
<p>Los datos se guardan en nuestro proveedor de servidores mientras exista la cuenta. Puedes eliminarla, con todo lo que guardamos sobre ti, en el propio juego (Ajustes, Cuenta, Eliminar cuenta), al momento y para siempre; o escribe a {mail} indicando tu apodo y la eliminaremos en un plazo de 30 días. Mira <a href="/delete-account#es">cómo eliminar tu cuenta</a>.</p>
<h3>Menores</h3>
<p>El juego es apto para todas las edades y no recopila datos personales más allá de los indicados. Recomendamos elegir un apodo que no revele el nombre real. Los padres o tutores pueden solicitar la eliminación en la dirección indicada.</p>
<h3>Cambios</h3>
<p>Si esta política cambia, la nueva versión se publicará en esta página con una nueva fecha de vigencia.</p>
</section>
</div>
<footer><div class="wrap"><a href="/">Escova 15</a></div></footer>"##
    );
    html_page(layout("Escova 15 — Privacy policy", &body), 3600)
}

#[derive(serde::Serialize)]
struct ApiBoard {
    /// Country filter, or null for the global board.
    country: Option<String>,
    /// Ranked players in this scope.
    total: u32,
    rows: Vec<RankRow>,
}

async fn api_leaderboard(
    State(app): State<Arc<Shared>>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let country = q
        .get("country")
        .map(|c| clean_country(c))
        .filter(|c| !c.is_empty());
    let (rows, total) = app
        .lock()
        .top_rows(country.as_deref(), crate::leaderboard::TOP);
    let mut r = Json(ApiBoard {
        country,
        total,
        rows,
    })
    .into_response();
    let h = r.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=10"),
    );
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_of_the_messages_page() {
        // "dev:correct horse" and "ã:é:ç"
        assert_eq!(basic_password("Basic ZGV2OmNvcnJlY3QgaG9yc2U=").as_deref(), Some("correct horse"));
        assert_eq!(basic_password("basic w6M6w6k6w6c=").as_deref(), Some("é:ç"));
        assert_eq!(basic_password("Bearer ZGV2OmNvcnJlY3QgaG9yc2U="), None);
        assert_eq!(basic_password("Basic ***"), None);
        assert!(same(b"abc", b"abc") && !same(b"abc", b"abd") && !same(b"abc", b"ab"));
    }

    #[test]
    fn escaping_and_flags() {
        assert_eq!(
            esc(r#"<a href="x">'&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
        assert_eq!(flag("BR"), "🇧🇷");
        assert_eq!(flag(""), "");
        assert_eq!(flag("b1"), "");
    }
}
