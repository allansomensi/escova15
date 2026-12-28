//! WebSocket connections: admission (IP caps, see [`crate::proxy`]), the Hello deadline, rate limiting,
//! keep-alive pings and the outbound writer task.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Response;
use escova_core::protocol::{
    CLOUD_FRAME, ClientMsg, ErrorCode, MAX_FRAME, ServerMsg, clean_feedback, clean_login, now_secs, valid_cloud_data,
    valid_password,
};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{Notify, mpsc};

use crate::Shared;
use crate::listener::Peer;
use crate::proxy::{client_ip, ip_key};
use crate::state::{Budget, Flow, encode, error};
use crate::store::Feedback;

/// Messages above this size make the WebSocket layer drop the connection; frames between
/// `MAX_FRAME` and this are read and ignored (they count as abuse).
const MAX_MESSAGE: usize = 16 * 1024;
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// Invalid, oversized or rate-limited frames tolerated per minute before closing.
const ABUSE_PER_MIN: u32 = 50;
/// Shortest time between two cloud save uploads, and between two downloads, of a connection.
const CLOUD_PUT_EVERY: Duration = Duration::from_secs(20);
const CLOUD_GET_EVERY: Duration = Duration::from_secs(5);
/// Least time between two password messages (`SetLogin`, `Login`) on a connection.
const LOGIN_EVERY: Duration = Duration::from_secs(2);

pub async fn ws_route(
    State(app): State<Arc<Shared>>,
    ConnectInfo(Peer(peer)): ConnectInfo<Peer>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    // a table on the local network has no proxy in front: there a forwarded address would
    // only be one a player made up to get round the per-IP limits
    let ip = if app.cfg.lan { peer.ip().to_canonical() } else { client_ip(&headers, peer, &app.cfg.trusted_proxies) };
    // per-IP limits count an IPv6 client by its /64
    let ip = ip_key(ip);
    ws.read_buffer_size(4 * 1024)
        .write_buffer_size(0)
        .max_write_buffer_size(256 * 1024)
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_failed_upgrade(|e| tracing::debug!("websocket upgrade failed: {e}"))
        .on_upgrade(move |socket| run(app, socket, ip))
}

/// Token bucket rate limiter.
struct Bucket {
    rate: f32,
    burst: f32,
    tokens: f32,
    at: Instant,
}

impl Bucket {
    fn new(rate: f32, burst: f32) -> Bucket {
        Bucket {
            rate,
            burst,
            tokens: burst,
            at: Instant::now(),
        }
    }

    fn take(&mut self) -> bool {
        let now = Instant::now();
        self.tokens =
            (self.tokens + now.duration_since(self.at).as_secs_f32() * self.rate).min(self.burst);
        self.at = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

struct Abuse {
    since: Instant,
    count: u32,
}

impl Abuse {
    /// Records one bad frame; true when the connection should be closed.
    fn hit(&mut self) -> bool {
        if self.since.elapsed() >= Duration::from_secs(60) {
            self.since = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        self.count > ABUSE_PER_MIN
    }
}

async fn writer(mut sink: SplitSink<WebSocket, Message>, mut rx: mpsc::Receiver<Message>) {
    while let Some(m) = rx.recv().await {
        let close = matches!(m, Message::Close(_));
        match tokio::time::timeout(WRITE_TIMEOUT, sink.send(m)).await {
            Ok(Ok(())) if !close => {}
            _ => return,
        }
    }
    let bye = Message::Close(Some(CloseFrame {
        code: 1000,
        reason: "".into(),
    }));
    let _ = tokio::time::timeout(Duration::from_secs(2), sink.send(bye)).await;
}

async fn run(app: Arc<Shared>, socket: WebSocket, ip: IpAddr) {
    let cfg = app.cfg.clone();
    let (sink, mut stream) = socket.split();
    let (tx, rx) = mpsc::channel::<Message>(cfg.out_buffer.max(1));
    let writer = tokio::spawn(writer(sink, rx));
    let kill = Arc::new(Notify::new());
    let registered = app.lock().register(ip, tx.clone(), kill.clone());
    let cid = match registered {
        Ok(cid) => cid,
        Err(code) => {
            tracing::debug!(?code, "connection refused");
            let _ = tx.try_send(encode(&error(code)));
            drop(tx);
            let _ = tokio::time::timeout(Duration::from_secs(5), writer).await;
            return;
        }
    };
    tracing::debug!(cid, "connected");

    let mut bucket = Bucket::new(cfg.msg_rate, cfg.msg_burst);
    let mut abuse = Abuse {
        since: Instant::now(),
        count: 0,
    };
    let mut rate_notice: Option<Instant> = None;
    let mut cloud_times = CloudTimes::default();
    let mut logged = false;
    let hello_deadline = tokio::time::Instant::now() + cfg.hello_timeout;
    let mut last_rx = Instant::now();
    let mut ping = tokio::time::interval_at(
        tokio::time::Instant::now() + cfg.ping_interval,
        cfg.ping_interval,
    );
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = kill.notified() => break,
            _ = tokio::time::sleep_until(hello_deadline), if !logged => {
                tracing::debug!(cid, "no Hello in time");
                break;
            }
            _ = ping.tick() => {
                if last_rx.elapsed() >= cfg.idle_timeout {
                    tracing::debug!(cid, "silent for too long");
                    break;
                }
                if tx.try_send(Message::Ping(Bytes::new())).is_err() {
                    break;
                }
            }
            frame = stream.next() => {
                let Some(Ok(frame)) = frame else { break };
                last_rx = Instant::now();
                let bad = match frame {
                    Message::Text(text) => {
                        // only cloud uploads may be longer than an ordinary frame
                        let big = text.len() > MAX_FRAME;
                        let parsed = (text.len() <= CLOUD_FRAME)
                            .then(|| serde_json::from_str::<ClientMsg>(text.as_str()).ok())
                            .flatten()
                            .filter(|m| !big || matches!(m, ClientMsg::CloudPut { .. }));
                        if big && parsed.is_none() {
                            true
                        } else if !bucket.take() {
                            if rate_notice.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
                                rate_notice = Some(Instant::now());
                                let _ = tx.try_send(encode(&error(ErrorCode::RateLimited)));
                            }
                            true
                        } else {
                            match parsed {
                                Some(msg @ (ClientMsg::CloudGet | ClientMsg::CloudPut { .. })) => {
                                    !cloud(&app, cid, msg, &mut cloud_times)
                                }
                                Some(msg @ (ClientMsg::SetLogin { .. } | ClientMsg::Login { .. })) => {
                                    login(&app, cid, msg, &mut cloud_times);
                                    false
                                }
                                Some(ClientMsg::DeleteAccount) => {
                                    delete_account(&app, cid);
                                    false
                                }
                                Some(ClientMsg::Feedback { kind, text, app: version, platform, lang }) => {
                                    feedback(&app, cid, Feedback { kind, text, app: version, platform, lang, ..Feedback::default() });
                                    false
                                }
                                Some(msg) => {
                                    match app.lock().handle(cid, msg) {
                                        Flow::Close => break,
                                        Flow::LoggedIn => logged = true,
                                        Flow::Continue => {}
                                    }
                                    false
                                }
                                None => true,
                            }
                        }
                    }
                    Message::Binary(_) => true,
                    Message::Close(_) => break,
                    // each ping is answered: a flood of them counts like any other
                    Message::Ping(_) | Message::Pong(_) => !bucket.take(),
                };
                if bad && abuse.hit() {
                    tracing::debug!(cid, "too many bad frames");
                    break;
                }
            }
        }
    }

    app.lock().disconnect(cid);
    tracing::debug!(cid, "disconnected");
    drop(tx);
    let _ = tokio::time::timeout(Duration::from_secs(5), writer).await;
}

/// When a connection last read and wrote its cloud save.
#[derive(Default)]
struct CloudTimes {
    get: Option<Instant>,
    put: Option<Instant>,
    /// The last password message.
    login: Option<Instant>,
}

/// Answers `CloudGet` and `CloudPut`, which wait on the store and so are kept out of the
/// state lock and off this connection's read loop: the store call runs as its own task, so
/// a slow database (a flush under way) never holds up the player's moves. Returns false
/// when the frame was abusive (invalid data).
fn cloud(app: &Arc<Shared>, cid: u64, msg: ClientMsg, times: &mut CloudTimes) -> bool {
    let (token, tx) = {
        let st = app.lock();
        let Some(conn) = st.conns.get(&cid) else {
            return true;
        };
        (conn.token.clone(), conn.tx.clone())
    };
    let reply = move |m: &ServerMsg| {
        let _ = tx.try_send(encode(m));
    };
    let Some(token) = token else {
        reply(&error(ErrorCode::NotLogged));
        return true;
    };
    let (last, every) = match msg {
        ClientMsg::CloudGet => (&mut times.get, CLOUD_GET_EVERY),
        _ => (&mut times.put, CLOUD_PUT_EVERY),
    };
    // and the account's own budget, which a new connection does not reset
    let budget = if matches!(msg, ClientMsg::CloudGet) { Budget::CloudGet } else { Budget::CloudPut };
    if last.is_some_and(|t| t.elapsed() < every) || app.lock().over_budget(budget, &token) {
        reply(&error(ErrorCode::RateLimited));
        return true;
    }
    *last = Some(Instant::now());
    if let ClientMsg::CloudPut { data, .. } = &msg
        && !valid_cloud_data(data)
    {
        return false;
    }
    let app = app.clone();
    tokio::spawn(async move {
        match msg {
            ClientMsg::CloudGet => match app.store.cloud_get(&token).await {
                Ok(save) => reply(&ServerMsg::Cloud { save }),
                Err(e) => {
                    tracing::warn!("cloud save read failed: {e}");
                    reply(&error(ErrorCode::CloudUnavailable));
                }
            },
            ClientMsg::CloudPut { base, data } => match app.store.cloud_put(&token, base, data, now_secs()).await {
                Ok(Ok(saved)) => reply(&ServerMsg::CloudSaved { rev: saved.rev, at: saved.at }),
                // someone else uploaded first: hand back what is stored now
                Ok(Err(save)) => reply(&ServerMsg::Cloud { save }),
                Err(e) => {
                    tracing::warn!("cloud save write failed: {e}");
                    reply(&error(ErrorCode::CloudUnavailable));
                }
            },
            _ => {}
        }
    });
    true
}

/// Answers `SetLogin` and `Login`. Hashing a password takes a while, so it runs as its own
/// task, off the state lock and off this connection's read loop (see `crate::auth`).
fn login(app: &Arc<Shared>, cid: u64, msg: ClientMsg, times: &mut CloudTimes) {
    let (token, tx, ip) = {
        let st = app.lock();
        let Some(conn) = st.conns.get(&cid) else {
            return;
        };
        (conn.token.clone(), conn.tx.clone(), conn.ip)
    };
    let reply = move |m: &ServerMsg| {
        let _ = tx.try_send(encode(m));
    };
    let Some(token) = token else {
        reply(&error(ErrorCode::NotLogged));
        return;
    };
    if times.login.is_some_and(|t| t.elapsed() < LOGIN_EVERY) || app.lock().over_budget(Budget::Password, &token) {
        reply(&error(ErrorCode::RateLimited));
        return;
    }
    times.login = Some(Instant::now());
    let app = app.clone();
    match msg {
        ClientMsg::SetLogin { user, pass } => {
            let Some(user) = clean_login(&user).filter(|_| valid_password(&pass)) else {
                reply(&error(ErrorCode::BadLogin));
                return;
            };
            if !app.lock().login_free(&user, &token) {
                reply(&error(ErrorCode::LoginTaken));
                return;
            }
            tokio::spawn(async move {
                let Some(phc) = crate::auth::hash(pass).await else {
                    reply(&error(ErrorCode::Internal));
                    return;
                };
                // someone may have taken the name while the hash was computed
                if app.lock().set_login(&token, &user, phc) {
                    reply(&ServerMsg::LoginSet { user });
                } else {
                    reply(&error(ErrorCode::LoginTaken));
                }
            });
        }
        ClientMsg::Login { user, pass } => {
            // a name or a password that could never be set is wrong like any other
            let user = clean_login(&user).filter(|_| valid_password(&pass)).unwrap_or_default();
            let found = app.lock().login_lookup(&user, ip);
            let Some(found) = found else {
                reply(&error(ErrorCode::RateLimited));
                return;
            };
            tokio::spawn(async move {
                let (account, phc) = found.unzip();
                // with no such user name the work is done all the same (see `auth::verify`)
                let Some(right) = crate::auth::verify(pass, phc).await else {
                    // too many hashes under way: not checked, so not counted as wrong
                    app.lock().login_ok(&user, ip);
                    reply(&error(ErrorCode::RateLimited));
                    return;
                };
                match account.filter(|_| right) {
                    Some(account) => {
                        app.lock().login_ok(&user, ip);
                        if account != token {
                            tracing::info!("device signed in to an account with its password");
                        }
                        reply(&ServerMsg::Linked { token: account });
                    }
                    // (counted as wrong already, by `login_lookup`)
                    None => reply(&error(ErrorCode::BadLogin)),
                }
            });
        }
        _ => {}
    }
}

/// Answers `DeleteAccount`: gone from memory at once, then from the store. The player hears
/// of it once the store has done it too; should that fail now, it is tried again with every
/// flush.
fn delete_account(app: &Arc<Shared>, cid: u64) {
    if !app.lock().delete_account(cid) {
        return;
    }
    let app = app.clone();
    tokio::spawn(async move {
        if let Err(e) = app.flush().await {
            tracing::warn!("deleting an account from the store failed (will retry): {e}");
        }
        app.lock().send(cid, &ServerMsg::AccountDeleted);
    });
}

/// Answers `Feedback`: keeps the message in the store for the developers (see `/feedback`).
fn feedback(app: &Arc<Shared>, cid: u64, mut f: Feedback) {
    {
        let mut st = app.lock();
        let Some(token) = st.conns.get(&cid).and_then(|c| c.token.clone()) else {
            st.send(cid, &error(ErrorCode::NotLogged));
            return;
        };
        let Some(text) = clean_feedback(&f.text) else {
            st.send(cid, &ServerMsg::FeedbackDone { ok: false });
            return;
        };
        if st.over_budget(Budget::Feedback, &token) {
            st.send(cid, &error(ErrorCode::RateLimited));
            return;
        }
        let short = |s: &str| s.chars().filter(|c| !c.is_control()).take(40).collect::<String>();
        f.text = text;
        f.app = short(&f.app);
        f.platform = short(&f.platform);
        f.lang = short(&f.lang);
        f.name = st.accounts.get(&token).map(|a| a.profile.name.clone()).unwrap_or_default();
        f.token = token;
        f.at = now_secs();
    }
    let app = app.clone();
    tokio::spawn(async move {
        let kept = app.store.feedback_add(f).await;
        if let Err(e) = &kept {
            tracing::warn!("keeping a player's message failed: {e}");
        }
        app.lock().send(cid, &ServerMsg::FeedbackDone { ok: kept.is_ok() });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_limits_bursts() {
        let mut b = Bucket::new(10.0, 30.0);
        let passed = (0..100).filter(|_| b.take()).count();
        assert!((30..=31).contains(&passed), "{passed}");
    }
}
