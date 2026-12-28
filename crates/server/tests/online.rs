//! End-to-end tests: a real server on 127.0.0.1:0 with a temporary JSON store and short
//! timings, driven by WebSocket clients that speak the protocol.

mod common;

use std::time::Duration;

use common::*;
use escova_core::engine::{MatchConfig, Phase};
use escova_core::protocol::{
    ClientMsg, ErrorCode, MatchKind, PROTOCOL_VERSION, QueueMode, Scope, ServerMsg,
};
use escova_core::ranking::{apply_delta, trophy_delta};
use escova_core::rules::team_of;
use escova_server::start;
use futures_util::SinkExt;

/// Expected (delta, trophies) after a ranked match.
fn expect_trophies(me: i32, best: i32, opp: i32, won: bool, vs_bot: bool) -> (i32, i32) {
    let t = apply_delta(me, best, trophy_delta(me, opp, won, vs_bot));
    (t - me, t)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_two_humans_trophies_and_persistence() {
    let file = temp_file("ranked");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Alice", "BR").await;
    let mut b = Client::login(addr, None, "Bruno", "PT").await;
    assert_eq!(a.me.trophies, 0);
    assert_eq!(a.token.len(), 32);
    assert!(
        a.token
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );

    // Two matches, so that a player with trophies can also lose some.
    for _ in 0..2 {
        let (ta, ba, tb, bb) = (
            a.me.trophies,
            a.me.best_trophies,
            b.me.trophies,
            b.me.best_trophies,
        );
        let (wa, la, streak) = (a.me.wins, a.me.losses, a.me.streak);
        a.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
        b.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
        let (ka, cfg, sa, seats) = a.match_start().await;
        let (kb, _, sb, _) = b.match_start().await;
        assert_eq!((ka, kb), (MatchKind::Ranked, MatchKind::Ranked));
        assert_eq!(cfg.players, 2);
        assert_ne!(sa, sb);
        assert!(seats.iter().all(|s| !s.bot && s.connected));
        assert_eq!(seats[sa].name, "Alice");
        assert_eq!(seats[sb].trophies, tb);

        let (pa, pb) = tokio::join!(
            play_match(&mut a, sa, cfg.target),
            play_match(&mut b, sb, cfg.target)
        );
        let (ra, rb) = (pa.result, pb.result);
        assert_eq!(ra.winner_team, rb.winner_team);
        assert_eq!(ra.scores, rb.scores);
        assert!(!ra.forfeit && !rb.forfeit);
        assert!(ra.scores[ra.winner_team] >= 3 && ra.scores[0] != ra.scores[1]);
        assert!(
            pa.others
                .iter()
                .any(|m| matches!(m, ServerMsg::Clock { player, ms: 5000 } if *player == sa))
        );

        let a_won = ra.winner_team == team_of(sa);
        let (da, na) = expect_trophies(ta, ba, tb, a_won, false);
        let (db, nb) = expect_trophies(tb, bb, ta, !a_won, false);
        assert_eq!((ra.trophy_delta, ra.trophies), (da, na));
        assert_eq!((rb.trophy_delta, rb.trophies), (db, nb));
        let (winner_delta, loser_delta) = if a_won { (da, db) } else { (db, da) };
        assert!(winner_delta > 0 && loser_delta <= 0);

        let me = a.me_update().await;
        assert_eq!(me.trophies, na);
        assert_eq!(me.best_trophies, ba.max(na));
        assert_eq!(
            (me.wins, me.losses),
            if a_won { (wa + 1, la) } else { (wa, la + 1) }
        );
        assert_eq!(me.streak, if a_won { streak + 1 } else { 0 });
        b.me_update().await;
        assert_eq!(b.me.trophies, nb);
    }
    // somebody won something, nobody went below zero
    assert!(a.me.trophies + b.me.trophies > 0);
    assert!(a.me.trophies >= 0 && b.me.trophies >= 0);
    assert_eq!(a.me.wins + a.me.losses, 2);

    // The public leaderboard has both players and never leaks a token.
    let (status, head, body) = http_get(addr, "/api/leaderboard").await;
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("application/json"));
    assert!(!body.contains(&a.token) && !body.contains(&b.token));
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["total"], 2);
    assert_eq!(json["rows"][0]["pos"], 1);
    let (_, _, body) = http_get(addr, "/api/leaderboard?country=br").await;
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        (json["country"].as_str(), json["total"].as_u64()),
        (Some("BR"), Some(1))
    );

    // Restart on the same file: the account and its trophies are still there.
    let (token, final_me) = (a.token.clone(), a.me.clone());
    drop(a);
    drop(b);
    server.shutdown().await.unwrap();
    let server = start(test_config(file.clone())).await.unwrap();
    let a = Client::login(server.addr(), Some(&token), "Someone Else", "AR").await;
    assert_eq!(a.token, token);
    assert_eq!(
        a.me.name, "Alice",
        "the name only changes through SetProfile"
    );
    assert_eq!(a.me.country, "AR", "Hello updates the country");
    assert_eq!(
        (a.me.trophies, a.me.wins, a.me.losses, a.me.escovas),
        (
            final_me.trophies,
            final_me.wins,
            final_me.losses,
            final_me.escovas
        )
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// Waits `wait` and fails if a match starts meanwhile (other messages are skipped).
async fn no_match_within(c: &mut Client, wait: Duration) {
    let deadline = tokio::time::Instant::now() + wait;
    while let Ok(m) = tokio::time::timeout_at(deadline, c.recv()).await {
        assert!(!matches!(m, ServerMsg::MatchStart { .. }), "{}: a match started alone", c.me.name);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queues_only_ever_seat_humans() {
    let file = temp_file("humans");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = None;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    // alone in the ranked queue, and three in the duo queue: nobody is given a bot
    let mut a = Client::login(addr, None, "Alma", "BR").await;
    a.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    assert_eq!(a.recv().await, ServerMsg::Queued { mode: QueueMode::Ranked });
    let mut duo = Vec::new();
    for name in ["Duda", "Edu", "Fabi"] {
        let mut d = Client::login(addr, None, name, "BR").await;
        d.send(&ClientMsg::Queue { mode: QueueMode::Duo }).await;
        assert_eq!(d.recv().await, ServerMsg::Queued { mode: QueueMode::Duo });
        duo.push(d);
    }
    no_match_within(&mut a, Duration::from_millis(2500)).await;
    for d in &mut duo {
        no_match_within(d, Duration::from_millis(100)).await;
    }
    // a second human arrives: the two meet, no bot at the table
    let mut b = Client::login(addr, None, "Bia", "PT").await;
    b.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    let (_, _, _, seats) = a.match_start().await;
    assert!(seats.iter().all(|s| !s.bot), "{seats:?}");
    let (_, _, _, seats) = b.match_start().await;
    assert!(seats.iter().all(|s| !s.bot));
    // the fourth duo player completes the table
    let mut g = Client::login(addr, None, "Gil", "BR").await;
    g.send(&ClientMsg::Queue { mode: QueueMode::Duo }).await;
    let (kind, _, _, seats) = g.match_start().await;
    assert_eq!(kind, MatchKind::Duo);
    assert!(seats.iter().all(|s| !s.bot), "{seats:?}");
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_falls_back_to_a_bot() {
    let file = temp_file("bot");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(200));
    let server = start(cfg).await.unwrap();
    let mut c = Client::login(server.addr(), None, "Carla", "IT").await;
    c.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    assert_eq!(
        c.recv().await,
        ServerMsg::Queued {
            mode: QueueMode::Ranked
        }
    );
    let (kind, cfg, seat, seats) = c.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    let bot = &seats[1 - seat];
    assert!(bot.bot && bot.connected, "bots are always flagged");
    assert!((0..=60).contains(&bot.trophies));
    assert!(escova_core::protocol::sanitize_name(&bot.name).is_some());
    assert!(bot.look.avatar < 40 && bot.look.frame < 4 && bot.look.card_back < 14);
    assert!(!seats[seat].bot);

    let r = play_match(&mut c, seat, cfg.target).await.result;
    let won = r.winner_team == team_of(seat);
    let (d, t) = expect_trophies(0, 0, bot.trophies, won, true);
    assert_eq!((r.trophy_delta, r.trophies), (d, t));
    let me = c.me_update().await;
    assert_eq!(me.trophies, t);
    assert_eq!(me.wins + me.losses, 1);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn duo_with_three_bots_finishes() {
    let file = temp_file("duo");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(200));
    let server = start(cfg).await.unwrap();
    let mut c = Client::login(server.addr(), None, "Dora", "ES").await;
    c.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        c.recv().await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    let (kind, cfg, seat, seats) = c.match_start().await;
    assert_eq!(kind, MatchKind::Duo);
    assert_eq!(cfg.players, 4);
    assert_eq!(seats.iter().filter(|s| s.bot).count(), 3);
    let mut names: Vec<String> = seats.iter().map(|s| s.name.to_lowercase()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 4, "bot names are distinct");

    let r = play_match(&mut c, seat, cfg.target).await.result;
    assert_eq!((r.trophy_delta, r.trophies), (0, 0), "duo is casual");
    let me = c.me_update().await;
    assert_eq!(me.wins + me.losses, 1);
    assert_eq!(me.wins, (r.winner_team == team_of(seat)) as u32);
    // the player is free again
    c.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        c.recv_until(|m| matches!(m, ServerMsg::Queued { .. } | ServerMsg::Error { .. }))
            .await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    // (the rematch offer is off once the player is in the queue)
    c.send(&ClientMsg::CancelQueue).await;
    assert_eq!(
        c.recv_until(|m| !matches!(m, ServerMsg::RematchOff)).await,
        ServerMsg::QueueLeft
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rooms_lobby_match_rematch_and_forfeit() {
    let file = temp_file("rooms");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Ana", "BR").await;
    let mut b = Client::login(addr, None, "Beto", "BR").await;
    let mut e = Client::login(addr, None, "Eva", "UY").await;

    let cfg = MatchConfig {
        players: 4,
        target: 3,
        sevens: false,
        hand_size: 3,
    };
    a.send(&ClientMsg::CreateRoom { cfg }).await;
    let room = a.room().await;
    assert_eq!(
        (room.you, room.host, room.seats.len(), room.cfg),
        (0, 0, 4, cfg)
    );
    assert_eq!(room.code.len(), 5);
    assert_eq!(room.seats[0].as_ref().unwrap().name, "Ana");
    let code = room.code.clone();

    // a busy player cannot queue
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    a.expect_error(ErrorCode::Busy).await;

    // join with a sloppy code
    b.send(&ClientMsg::JoinRoom {
        code: format!(" {} ", code.to_lowercase()),
    })
    .await;
    let rb = b.room().await;
    assert_eq!((rb.you, rb.host), (1, 0));
    let ra = a.room().await;
    assert_eq!(ra.seats[1].as_ref().unwrap().name, "Beto");

    // only the host adds bots
    b.send(&ClientMsg::RoomAddBot).await;
    b.expect_error(ErrorCode::NotHost).await;
    a.send(&ClientMsg::RoomAddBot).await;
    let ra = a.room().await;
    assert!(ra.seats[2].as_ref().unwrap().bot);
    b.room().await;

    e.send(&ClientMsg::JoinRoom {
        code: "0O1I!".into(),
    })
    .await;
    e.expect_error(ErrorCode::RoomNotFound).await;
    let other = if code == "ZZZZZ" { "YYYYY" } else { "ZZZZZ" };
    e.send(&ClientMsg::JoinRoom { code: other.into() }).await;
    e.expect_error(ErrorCode::RoomNotFound).await;

    // host leaves: B becomes host; A comes back into the first free seat
    a.send(&ClientMsg::LeaveRoom).await;
    assert_eq!(
        a.recv_until(|m| *m == ServerMsg::RoomLeft).await,
        ServerMsg::RoomLeft
    );
    let rb = b.room().await;
    assert_eq!((rb.host, rb.you), (1, 1));
    assert!(rb.seats[0].is_none());
    a.send(&ClientMsg::JoinRoom { code: code.clone() }).await;
    let ra = a.room().await;
    assert_eq!((ra.you, ra.host), (0, 1));
    b.room().await;

    // B (host) starts: the empty seat gets a bot too
    b.send(&ClientMsg::RoomStart).await;
    let (ka, mcfg, sa, seats) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!((ka, mcfg, sa, sb), (MatchKind::Friendly, cfg, 0, 1));
    assert!(seats[2].bot && seats[3].bot && !seats[0].bot && !seats[1].bot);
    e.send(&ClientMsg::JoinRoom { code: code.clone() }).await;
    e.expect_error(ErrorCode::RoomPlaying).await;

    let (pa, pb) = tokio::join!(
        play_match(&mut a, sa, cfg.target),
        play_match(&mut b, sb, cfg.target)
    );
    assert_eq!(pa.result.winner_team, pb.result.winner_team);
    assert_eq!(pa.result.trophy_delta, 0);
    // back in the lobby: same seats, bots kept
    let ra = a.room().await;
    let rb = b.room().await;
    assert_eq!(
        (ra.code.as_str(), ra.you, rb.you, ra.host),
        (code.as_str(), 0, 1, 1)
    );
    assert!(ra.seats[2].as_ref().unwrap().bot && ra.seats[3].as_ref().unwrap().bot);
    assert_eq!(
        a.me.wins + a.me.losses,
        1,
        "friendly matches count in the statistics"
    );
    assert_eq!(a.me.trophies, 0);

    // rematch: everybody Ready
    a.send(&ClientMsg::Ready).await;
    b.send(&ClientMsg::Ready).await;
    let (k, _, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!((k, sa, sb), (MatchKind::Friendly, 0, 1));

    // A forfeits: a bot takes A's seat, A leaves with a loss
    a.send(&ClientMsg::Forfeit).await;
    let over = a
        .recv_until(|m| matches!(m, ServerMsg::MatchOver { .. }))
        .await;
    let ServerMsg::MatchOver { result } = over else {
        unreachable!()
    };
    assert!(result.forfeit);
    assert_eq!(result.winner_team, 1 - team_of(sa));
    let me = a.me_update().await;
    assert_eq!(me.losses + me.wins, 2);
    assert_eq!(a.recv().await, ServerMsg::RoomLeft);
    // A is free right away
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        a.recv().await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    a.send(&ClientMsg::CancelQueue).await;
    assert_eq!(a.recv().await, ServerMsg::QueueLeft);

    let pb = play_match(&mut b, sb, cfg.target).await;
    assert!(!pb.result.forfeit);
    let seats_msg = pb.others.iter().find_map(|m| match m {
        ServerMsg::Seats { seats } => Some(seats.clone()),
        _ => None,
    });
    let seats = seats_msg.expect("B is told that a bot took A's seat");
    assert!(seats[0].bot && seats[0].name == "Ana");
    // lobby again without A, B still host
    let rb = b.room().await;
    assert!(rb.seats[0].is_none());
    assert_eq!((rb.host, rb.you), (1, 1));

    // a full room: two humans in a two-seat room
    let mut c = Client::login(addr, None, "Caio", "BR").await;
    let mut d = Client::login(addr, None, "Duda", "BR").await;
    c.send(&ClientMsg::CreateRoom {
        cfg: MatchConfig {
            players: 7,
            target: 500,
            sevens: false,
            hand_size: 9,
        },
    })
    .await;
    let rc = c.room().await;
    assert_eq!(
        rc.cfg,
        MatchConfig {
            players: 2,
            target: 3,
            sevens: false,
            hand_size: 3
        },
        "the config is sanitized, and the target is the server's"
    );
    d.send(&ClientMsg::JoinRoom {
        code: rc.code.clone(),
    })
    .await;
    d.room().await;
    e.send(&ClientMsg::JoinRoom {
        code: rc.code.clone(),
    })
    .await;
    e.expect_error(ErrorCode::RoomFull).await;
    // the last human leaving deletes the room
    c.send(&ClientMsg::LeaveRoom).await;
    assert_eq!(
        c.recv_until(|m| *m == ServerMsg::RoomLeft).await,
        ServerMsg::RoomLeft
    );
    let rd = d.room().await;
    assert_eq!(
        (rd.host, rd.you),
        (1, 1),
        "host passed to the remaining human"
    );
    d.send(&ClientMsg::LeaveRoom).await;
    assert_eq!(
        d.recv_until(|m| *m == ServerMsg::RoomLeft).await,
        ServerMsg::RoomLeft
    );
    e.send(&ClientMsg::JoinRoom {
        code: rc.code.clone(),
    })
    .await;
    e.expect_error(ErrorCode::RoomNotFound).await;
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn disconnect_and_resume_mid_match() {
    let file = temp_file("resume");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Rita", "BR").await;
    let mut b = Client::login(addr, None, "Rui", "PT").await;
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    b.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    let (_, cfg, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    let target = cfg.target;
    let b_task = tokio::spawn(async move {
        let played = play_match(&mut b, sb, target).await;
        (b, played)
    });

    // play a few turns, then vanish exactly when it is our turn
    let mut mirror = Mirror::new(sa, target);
    let mut my_turns = 0;
    loop {
        if let ServerMsg::Game { ev } = a.recv().await {
            mirror.apply(&ev);
            if let escova_core::engine::Event::Turn { player } = ev
                && player == sa
            {
                my_turns += 1;
                if my_turns == 3 {
                    break;
                }
                let (card, take) = mirror.choose();
                a.send(&ClientMsg::Play { card, take }).await;
            }
            if let escova_core::engine::Event::RoundEnd { scores, .. } = ev
                && !mirror.is_final(scores)
            {
                a.send(&ClientMsg::Ready).await;
            }
        }
    }
    let token = a.token.clone();
    a.ws.close(None).await.unwrap();
    drop(a);
    tokio::time::sleep(Duration::from_millis(150)).await;

    let mut a = Client::login(addr, Some(&token), "Rita", "BR").await;
    let resume = a
        .recv_until(|m| matches!(m, ServerMsg::Resume { .. }))
        .await;
    let ServerMsg::Resume {
        kind,
        cfg: rcfg,
        seat,
        seats,
        snap,
        clock,
    } = resume
    else {
        unreachable!()
    };
    assert_eq!((kind, rcfg, seat), (MatchKind::Ranked, cfg, sa));
    assert!(seats[sa].connected && seats[sb].connected);
    assert_eq!(snap.phase, Phase::Playing);
    assert_eq!(snap.turn, sa, "nothing happened while we were away");
    let (mut h1, mut h2) = (snap.hand.clone(), mirror.hand.clone());
    h1.sort();
    h2.sort();
    assert_eq!(h1, h2, "snapshot hand");
    let (mut t1, mut t2) = (snap.table.clone(), mirror.table.clone());
    t1.sort();
    t2.sort();
    assert_eq!(t1, t2, "snapshot table");
    assert_eq!(snap.hand_counts[sa], snap.hand.len());
    let clock = clock.expect("our clock is running");
    assert_eq!(clock.player, sa);
    assert!(clock.ms > 0 && clock.ms <= 5000);

    // continue from the snapshot: it is our turn right now (the Play event updates the mirror)
    let mirror = Mirror::from_snapshot(sa, &snap);
    let (card, take) = mirror.choose();
    a.send(&ClientMsg::Play { card, take }).await;
    let pa = play_from(&mut a, mirror).await;
    let (_, pb) = b_task.await.unwrap();
    assert_eq!(pa.result.winner_team, pb.result.winner_team);
    // B saw A drop and come back
    let conn: Vec<bool> = pb
        .others
        .iter()
        .filter_map(|m| match m {
            ServerMsg::Seats { seats } => Some(seats[sa].connected),
            _ => None,
        })
        .collect();
    assert!(conn.windows(2).any(|w| w == [false, true]), "{conn:?}");
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// Next `MatchOver` (other messages skipped).
async fn match_over(c: &mut Client) -> escova_core::protocol::MatchResult {
    match c
        .recv_until(|m| matches!(m, ServerMsg::MatchOver { .. }))
        .await
    {
        ServerMsg::MatchOver { result } => result,
        _ => unreachable!(),
    }
}

/// Logs in again and returns the messages that arrive right after `Welcome` until the
/// server answers a `Play` (which must fail with `NotInMatch`).
async fn relogin_not_in_match(
    addr: std::net::SocketAddr,
    token: &str,
    name: &str,
) -> (Client, Vec<ServerMsg>) {
    let mut c = Client::login(addr, Some(token), name, "BR").await;
    c.send(&ClientMsg::Play {
        card: escova_core::card::Card::from_id(0).unwrap(),
        take: vec![],
    })
    .await;
    let mut seen = Vec::new();
    loop {
        match c.recv().await {
            ServerMsg::Error { code } => {
                assert_eq!(code, ErrorCode::NotInMatch, "{name}");
                return (c, seen);
            }
            ServerMsg::Online { .. } => {}
            m => seen.push(m),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_abandoned_vs_bot_is_a_forfeit_and_timeouts_autoplay() {
    let file = temp_file("abandon");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(100));
    cfg.turn_time = Duration::from_millis(300);
    let tokens = seed(&cfg, &[("Ivo", 500)]).await;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, Some(&tokens[0]), "Ivo", "BR").await;
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    let (_, _, seat, seats) = a.match_start().await;
    assert!(seats[1 - seat].bot);
    let bot_trophies = seats[1 - seat].trophies;
    // never play: the server must auto-play our turns (auto = true)
    let auto = a
        .recv_until(|m| matches!(m, ServerMsg::Game { ev: escova_core::engine::Event::Play { player, .. } } if *player == seat))
        .await;
    assert!(matches!(
        auto,
        ServerMsg::Game {
            ev: escova_core::engine::Event::Play { auto: true, .. }
        }
    ));
    drop(a);
    // gone for longer than abandon_after (1 s) against a bot: a forfeit loss, reported
    // right after Welcome at the next login
    tokio::time::sleep(Duration::from_millis(1600)).await;
    let (_first, seen) = relogin_not_in_match(addr, &tokens[0], "Ivo").await;
    let (delta, trophies) = expect_trophies(500, 500, bot_trophies, false, true);
    assert!(delta < 0);
    match seen.as_slice() {
        [ServerMsg::MatchOver { result }, ServerMsg::Me { me }] => {
            assert!(result.forfeit);
            assert_eq!(result.winner_team, 1 - team_of(seat));
            assert_eq!((result.trophy_delta, result.trophies), (delta, trophies));
            assert_eq!(
                (me.trophies, me.losses, me.wins, me.streak),
                (trophies, 1, 0, 0)
            );
        }
        other => panic!("expected MatchOver + Me, got {other:?}"),
    }
    // reported once
    let (_, seen) = relogin_not_in_match(addr, &tokens[0], "Ivo").await;
    assert!(seen.is_empty(), "{seen:?}");
    let mut a = Client::login(addr, Some(&tokens[0]), "Ivo", "BR").await;
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        a.recv_until(|m| !matches!(m, ServerMsg::Online { .. }))
            .await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_rage_quit_is_a_forfeit_for_the_quitter() {
    let file = temp_file("ragequit");
    let cfg = test_config(file.clone());
    let tokens = seed(&cfg, &[("Quim", 500), ("Lia", 500)]).await;
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, Some(&tokens[0]), "Quim", "BR").await;
    let mut b = Client::login(addr, Some(&tokens[1]), "Lia", "BR").await;
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    b.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    let (_, _, sa, _) = a.match_start().await;
    let (kind, _, sb, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    // Quim closes the game; Lia stays (without playing: turns last 5 s, the abandon
    // time is 1 s) and wins by forfeit
    drop(a);
    let rb = match_over(&mut b).await;
    assert!(rb.forfeit);
    assert_eq!(rb.winner_team, team_of(sb));
    // quitting before the first round is over pays the winner no trophies (no farming
    // with a second account), but it is still her win
    assert_eq!((rb.trophy_delta, rb.trophies), (0, 500));
    let me_b = b.me_update().await;
    assert_eq!((me_b.wins, me_b.losses, me_b.streak), (1, 0, 1));

    // Quim learns about it when he comes back
    let (_, seen) = relogin_not_in_match(addr, &tokens[0], "Quim").await;
    let (delta, trophies) = expect_trophies(500, 500, 500, false, false);
    assert!(delta < 0);
    match seen.as_slice() {
        [ServerMsg::MatchOver { result }, ServerMsg::Me { me }] => {
            assert!(result.forfeit);
            assert_eq!(result.winner_team, team_of(sb));
            assert_ne!(team_of(sa), team_of(sb));
            assert_eq!((result.trophy_delta, result.trophies), (delta, trophies));
            assert_eq!((me.trophies, me.losses, me.streak), (trophies, 1, 0));
        }
        other => panic!("expected MatchOver + Me, got {other:?}"),
    }
    // Lia is free again
    b.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        b.recv_until(|m| !matches!(m, ServerMsg::Online { .. }))
            .await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    server.shutdown().await.unwrap();
    // persisted
    let rows = stored(&cfg).await;
    let acc = |t: &str| &rows.iter().find(|(k, _)| k == t).unwrap().1;
    assert_eq!(acc(&tokens[0]).profile.trophies, trophies);
    assert_eq!(acc(&tokens[0]).ranked_games, 2);
    assert_eq!(acc(&tokens[1]).profile.trophies, rb.trophies);
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_abandoned_by_both_humans_ends_silently() {
    let file = temp_file("bothgone");
    let cfg = test_config(file.clone());
    let tokens = seed(&cfg, &[("Teo", 500), ("Ana", 500)]).await;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, Some(&tokens[0]), "Teo", "BR").await;
    let mut b = Client::login(addr, Some(&tokens[1]), "Ana", "BR").await;
    for c in [&mut a, &mut b] {
        c.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
    }
    a.match_start().await;
    b.match_start().await;
    drop(a);
    drop(b);
    tokio::time::sleep(Duration::from_millis(1600)).await;
    for (token, name) in [(&tokens[0], "Teo"), (&tokens[1], "Ana")] {
        let (c, seen) = relogin_not_in_match(addr, token, name).await;
        assert!(seen.is_empty(), "{name}: {seen:?}");
        let me = &c.me;
        assert_eq!((me.trophies, me.wins, me.losses), (500, 0, 0), "{name}");
    }
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ranked_forfeit_and_quick_chat() {
    let file = temp_file("forfeit");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Fabio", "BR").await;
    let mut b = Client::login(addr, None, "Gina", "IT").await;
    a.send(&ClientMsg::Forfeit).await;
    a.expect_error(ErrorCode::NotInMatch).await;
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    b.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    let (_, _, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;

    // quick chat: relayed to the others, rate limited, ids < 16
    a.send(&ClientMsg::Chat { id: 3 }).await;
    a.send(&ClientMsg::Chat { id: 4 }).await;
    a.send(&ClientMsg::Chat { id: 99 }).await;
    a.send(&ClientMsg::Forfeit).await;
    let mut chats = Vec::new();
    let rb = loop {
        match b.recv().await {
            ServerMsg::Chat { seat, id } => chats.push((seat, id)),
            ServerMsg::MatchOver { result } => break result,
            _ => {}
        }
    };
    assert_eq!(chats, vec![(sa, 3)]);
    let ra = match a
        .recv_until(|m| matches!(m, ServerMsg::MatchOver { .. }))
        .await
    {
        ServerMsg::MatchOver { result } => result,
        _ => unreachable!(),
    };
    assert!(ra.forfeit && rb.forfeit);
    assert_eq!(ra.winner_team, team_of(sb));
    assert_eq!(rb.winner_team, team_of(sb));
    assert_eq!(
        (ra.trophy_delta, ra.trophies),
        expect_trophies(0, 0, 0, false, false)
    );
    // an early forfeit: the winner gets the win but no trophies
    assert_eq!((rb.trophy_delta, rb.trophies), (0, 0));
    assert_eq!(a.me_update().await.losses, 1);
    assert_eq!(b.me_update().await.wins, 1);
    // both are free again
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    assert_eq!(
        a.recv().await,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn leaderboard_profiles_and_names() {
    let file = temp_file("board");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(100));
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Lia", "BR").await;
    let mut z = Client::login(addr, None, "  zeca  ", "br").await;
    assert_eq!((z.me.name.as_str(), z.me.country.as_str()), ("zeca", "BR"));
    // same name, other case: digits are appended
    let dup = Client::login(addr, None, "LIA", "AR").await;
    assert!(
        dup.me.name.starts_with("LIA") && dup.me.name.len() > 3,
        "{}",
        dup.me.name
    );
    // invalid name: a generated one
    let anon = Client::login(addr, None, "<>", "").await;
    assert!(
        anon.me.name.starts_with("Player") && anon.me.name.len() == 10,
        "{}",
        anon.me.name
    );

    // unranked players are not on the board
    a.send(&ClientMsg::Leaderboard {
        scope: Scope::Global,
    })
    .await;
    assert_eq!(
        a.recv().await,
        ServerMsg::Leaderboard {
            scope: Scope::Global,
            rows: vec![],
            me: None,
            total: 0
        }
    );

    // Lia and Zeca each play one ranked match against a bot
    for c in [&mut a, &mut z] {
        c.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
        let (_, cfg, seat, _) = c.match_start().await;
        play_match(c, seat, cfg.target).await;
        c.me_update().await;
    }
    let mut expected = vec![
        (a.me.name.clone(), a.me.trophies, a.me.wins),
        (z.me.name.clone(), z.me.trophies, z.me.wins),
    ];
    expected.sort_by(|x, y| {
        y.1.cmp(&x.1)
            .then(y.2.cmp(&x.2))
            .then(x.0.to_lowercase().cmp(&y.0.to_lowercase()))
    });

    a.send(&ClientMsg::Leaderboard {
        scope: Scope::Global,
    })
    .await;
    let ServerMsg::Leaderboard {
        scope,
        rows,
        me,
        total,
    } = a
        .recv_until(|m| matches!(m, ServerMsg::Leaderboard { .. }))
        .await
    else {
        panic!()
    };
    assert_eq!((scope, total), (Scope::Global, 2));
    let got: Vec<(String, i32, u32)> = rows
        .iter()
        .map(|r| (r.name.clone(), r.trophies, r.wins))
        .collect();
    assert_eq!(got, expected);
    assert_eq!(rows.iter().map(|r| r.pos).collect::<Vec<_>>(), vec![1, 2]);
    let me = me.expect("my row");
    assert_eq!(me.name, "Lia");
    assert_eq!(rows[me.pos as usize - 1].name, "Lia");

    a.send(&ClientMsg::Leaderboard {
        scope: Scope::Country("br".into()),
    })
    .await;
    let ServerMsg::Leaderboard {
        scope, total, me, ..
    } = a.recv().await
    else {
        panic!()
    };
    assert_eq!((scope, total), (Scope::Country("BR".into()), 2));
    assert!(me.is_some());
    a.send(&ClientMsg::Leaderboard {
        scope: Scope::Country("AR".into()),
    })
    .await;
    let ServerMsg::Leaderboard {
        rows, me, total, ..
    } = a.recv().await
    else {
        panic!()
    };
    assert!(rows.is_empty() && me.is_none() && total == 0);

    // profiles, case-insensitive; unknown names answer BadName
    a.send(&ClientMsg::GetProfile {
        name: "ZECA".into(),
    })
    .await;
    let ServerMsg::Profile { profile } = a.recv().await else {
        panic!()
    };
    assert_eq!(profile, z.me);
    a.send(&ClientMsg::GetProfile {
        name: "nobody-here".into(),
    })
    .await;
    a.expect_error(ErrorCode::BadName).await;

    // SetProfile
    let look = escova_core::protocol::Look {
        avatar: 9,
        frame: 2,
        card_back: 5,
        level: 12,
    };
    a.send(&ClientMsg::SetProfile {
        name: "zeca".into(),
        country: "PT".into(),
        look: look.clone(),
    })
    .await;
    a.expect_error(ErrorCode::NameTaken).await;
    a.send(&ClientMsg::SetProfile {
        name: "x".into(),
        country: "PT".into(),
        look: look.clone(),
    })
    .await;
    a.expect_error(ErrorCode::BadName).await;
    a.send(&ClientMsg::SetProfile {
        name: "Lia Maria".into(),
        country: "pt".into(),
        look: look.clone(),
    })
    .await;
    let me = a.me_update().await;
    assert_eq!(
        (me.name.as_str(), me.country.as_str(), &me.look),
        ("Lia Maria", "PT", &look)
    );
    // case change of one's own name is allowed
    a.send(&ClientMsg::SetProfile {
        name: "LIA MARIA".into(),
        country: "PT".into(),
        look: me.look.clone(),
    })
    .await;
    assert_eq!(a.me_update().await.name, "LIA MARIA");
    // the old name is free now
    z.send(&ClientMsg::SetProfile {
        name: "Lia".into(),
        country: "BR".into(),
        look: z.me.look.clone(),
    })
    .await;
    assert_eq!(z.me_update().await.name, "Lia");

    // HTML pages
    let (status, _, body) = http_get(addr, "/").await;
    assert_eq!(status, 200);
    assert!(
        body.contains("Escova 15") && body.contains("online now") && body.contains("LIA MARIA")
    );
    assert!(!body.contains(&a.token));
    let (status, head, body) = http_get(addr, "/privacy").await;
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("text/html"));
    assert!(
        body.contains("Português")
            && body.contains("Español")
            && body.contains("privacy@example.com")
    );
    assert_eq!(http_get(addr, "/healthz").await.2, "ok");
    assert_eq!(http_get(addr, "/nope").await.0, 404);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn landing_links_the_store_when_configured() {
    let file = temp_file("store");
    let mut cfg = test_config(file.clone());
    cfg.store_url = Some("https://apps.microsoft.com/detail/9TEST?a=1&b=\"2\"".into());
    cfg.contact_email = "help@escova.example".into();
    let server = start(cfg).await.unwrap();
    let (_, _, body) = http_get(server.addr(), "/").await;
    assert!(
        body.contains("href=\"https://apps.microsoft.com/detail/9TEST?a=1&amp;b=&quot;2&quot;\"")
    );
    assert!(body.contains("No ranked matches yet"));
    let (_, _, body) = http_get(server.addr(), "/privacy").await;
    assert!(body.contains("mailto:help@escova.example"));
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_input_rate_limits_and_caps() {
    let file = temp_file("abuse");
    let mut cfg = test_config(file.clone());
    cfg.hello_timeout = Duration::from_millis(500);
    cfg.max_conns_per_ip = 8;
    cfg.msg_rate = 10.0;
    cfg.msg_burst = 30.0;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();

    // anything before Hello
    let mut ws = ws_connect(addr, None).await;
    send_ws(
        &mut ws,
        &ClientMsg::Queue {
            mode: QueueMode::Ranked,
        },
    )
    .await;
    assert_eq!(
        next_msg(&mut ws).await,
        Some(ServerMsg::Error {
            code: ErrorCode::NotLogged
        })
    );
    send_ws(&mut ws, &ClientMsg::Ping { stamp: 1 }).await;
    assert_eq!(next_msg(&mut ws).await, Some(ServerMsg::Pong { stamp: 1 }));
    // no Hello in time: closed
    assert!(closed_within(&mut ws, Duration::from_secs(3)).await);

    // wrong protocol version
    let mut ws = ws_connect(addr, None).await;
    send_ws(
        &mut ws,
        &ClientMsg::Hello {
            version: PROTOCOL_VERSION + 1,
            token: None,
            name: "Old".into(),
            country: "BR".into(),
            look: Default::default(),
        },
    )
    .await;
    assert_eq!(
        next_msg(&mut ws).await,
        Some(ServerMsg::Error {
            code: ErrorCode::Version
        })
    );
    assert!(closed_within(&mut ws, Duration::from_secs(3)).await);

    // garbage is ignored
    let mut c = Client::login(addr, None, "Hacker", "BR").await;
    for junk in [
        "garbage",
        "{}",
        r#"{"t":"Nope"}"#,
        r#"{"t":"Play","card":99,"take":[]}"#,
        r#"{"t":"Hello","version":"x"}"#,
        r#"{"t":"JoinRoom","code":null}"#,
    ] {
        c.send_text(junk).await;
    }
    c.send_text(&format!(
        r#"{{"t":"GetProfile","name":"{}"}}"#,
        "a".repeat(5000)
    ))
    .await;
    c.ws.send(tokio_tungstenite::tungstenite::Message::Binary(
        vec![1u8, 2, 3].into(),
    ))
    .await
    .unwrap();
    c.send(&ClientMsg::Play {
        card: escova_core::card::Card::from_id(5).unwrap(),
        take: vec![],
    })
    .await;
    c.expect_error(ErrorCode::NotInMatch).await;
    c.send(&ClientMsg::Ready).await;
    c.send(&ClientMsg::RoomStart).await;
    c.expect_error(ErrorCode::RoomNotFound).await;
    c.send(&ClientMsg::JoinRoom {
        code: "AAAA".into(),
    })
    .await;
    c.expect_error(ErrorCode::RoomNotFound).await;
    c.send(&ClientMsg::LeaveRoom).await;
    assert_eq!(c.recv().await, ServerMsg::RoomLeft);
    c.send(&ClientMsg::Ping { stamp: 42 }).await;
    assert_eq!(c.recv().await, ServerMsg::Pong { stamp: 42 });

    // a burst above the bucket gets RateLimited but the connection survives
    for i in 0..45 {
        c.send(&ClientMsg::Ping { stamp: i }).await;
    }
    let mut pongs = 0;
    loop {
        match c.recv().await {
            ServerMsg::Error {
                code: ErrorCode::RateLimited,
            } => break,
            ServerMsg::Pong { .. } => pongs += 1,
            m => panic!("{m:?}"),
        }
    }
    // earlier frames (junk included) already used part of the burst
    assert!(pongs > 0 && pongs < 45, "{pongs}");
    tokio::time::sleep(Duration::from_millis(3100)).await;
    c.send(&ClientMsg::Ping { stamp: 7 }).await;
    assert_eq!(
        c.recv_until(|m| matches!(m, ServerMsg::Pong { stamp: 7 }))
            .await,
        ServerMsg::Pong { stamp: 7 }
    );

    // a sustained flood is disconnected
    for i in 0..200 {
        if c.ws
            .send(tokio_tungstenite::tungstenite::Message::Text(
                format!(r#"{{"t":"Ping","stamp":{i}}}"#).into(),
            ))
            .await
            .is_err()
        {
            break;
        }
    }
    assert!(closed_within(&mut c.ws, Duration::from_secs(5)).await);

    // one live session per account
    let mut first = Client::login(addr, None, "Twice", "BR").await;
    let second = Client::login(addr, Some(&first.token.clone()), "Twice", "BR").await;
    assert_eq!(second.me.name, "Twice");
    assert_eq!(
        first
            .recv_until(|m| matches!(m, ServerMsg::Error { .. }))
            .await,
        ServerMsg::Error {
            code: ErrorCode::Replaced
        }
    );
    assert!(closed_within(&mut first.ws, Duration::from_secs(3)).await);

    // per-IP cap: the right-most X-Forwarded-For entry not written by one of our proxies
    // decides the IP (the test client connects from loopback, an internal address)
    let mut held = Vec::new();
    for i in 0..8 {
        // forged entries on the left are ignored, a Cloudflare edge on the right skipped
        let xff = match i % 3 {
            0 => "198.51.100.7",
            1 => "203.0.113.50, 198.51.100.7",
            _ => "203.0.113.51, 198.51.100.7, 104.22.17.40",
        };
        held.push(ws_connect(addr, Some(xff)).await);
    }
    let mut ninth = ws_connect(addr, Some("203.0.113.99, 198.51.100.7")).await;
    assert_eq!(
        next_msg(&mut ninth).await,
        Some(ServerMsg::Error {
            code: ErrorCode::ServerFull
        })
    );
    // another address is still welcome
    let mut other = ws_connect(addr, Some("198.51.100.7, 198.51.100.8")).await;
    send_ws(&mut other, &ClientMsg::Ping { stamp: 9 }).await;
    assert_eq!(
        next_msg(&mut other).await,
        Some(ServerMsg::Pong { stamp: 9 })
    );
    drop(held);

    // still healthy
    let (status, _, body) = http_get(addr, "/healthz").await;
    assert_eq!((status, body.as_str()), (200, "ok"));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn online_count_is_broadcast() {
    let file = temp_file("online");
    let server = start(test_config(file.clone())).await.unwrap();
    let mut a = Client::login(server.addr(), None, "Olga", "BR").await;
    assert_eq!(a.online, 1);
    let _b = Client::login(server.addr(), None, "Otto", "DE").await;
    assert_eq!(
        a.recv_until(|m| matches!(m, ServerMsg::Online { count: 2 }))
            .await,
        ServerMsg::Online { count: 2 }
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// The real server on Postgres (runs only when `TEST_DATABASE_URL` is set; it must allow
/// plain connections, e.g. `postgres://postgres@127.0.0.1:5432/escova_test?sslmode=disable`).
/// Everything happens in a throwaway schema selected through the URL's `options`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_store_end_to_end() {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set; skipping");
        return;
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let schema = format!("escova_it_{nanos}");
    let (admin, conn) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
        .await
        .expect("connect TEST_DATABASE_URL");
    tokio::spawn(conn);
    admin
        .batch_execute(&format!("CREATE SCHEMA {schema}"))
        .await
        .unwrap();
    let sep = if url.contains('?') { '&' } else { '?' };
    let mut cfg = test_config(temp_file("pg-unused"));
    cfg.database_url = Some(format!("{url}{sep}options=-csearch_path%3D{schema}"));
    cfg.queue_bots = Some(Duration::from_millis(100));

    let result = tokio::spawn({
        let cfg = cfg.clone();
        let admin_schema = schema.clone();
        async move {
            let server = start(cfg.clone()).await.unwrap();
            let mut p = Client::login(server.addr(), None, "Paula", "BR").await;
            p.send(&ClientMsg::Queue {
                mode: QueueMode::Ranked,
            })
            .await;
            let (_, mcfg, seat, _) = p.match_start().await;
            play_match(&mut p, seat, mcfg.target).await;
            p.me_update().await;
            p.send(&ClientMsg::SetProfile {
                name: "Paula Pg".into(),
                country: "BR".into(),
                look: p.me.look.clone(),
            })
            .await;
            let me = p.me_update().await;
            // the periodic flush (300 ms in tests) writes the row
            tokio::time::sleep(Duration::from_millis(800)).await;
            let (token, trophies) = (p.token.clone(), me.trophies);
            drop(p);
            server.shutdown().await.unwrap();
            let server = start(cfg).await.unwrap();
            let mut p = Client::login(server.addr(), Some(&token), "ignored", "BR").await;
            assert_eq!(
                (p.me.name.as_str(), p.me.trophies, p.me.wins + p.me.losses),
                ("Paula Pg", trophies, 1)
            );
            // cloud saves: the first upload and a stale one
            let is_cloud =
                |m: &ServerMsg| matches!(m, ServerMsg::Cloud { .. } | ServerMsg::CloudSaved { .. });
            p.send(&ClientMsg::CloudPut { base: 0, data: "s1.AAAA".into() }).await;
            assert!(matches!(p.recv_until(is_cloud).await, ServerMsg::CloudSaved { rev: 1, .. }));
            let mut q = Client::login(server.addr(), Some(&token), "ignored", "BR").await;
            q.send(&ClientMsg::CloudPut { base: 0, data: "s1.BBBB".into() }).await;
            let ServerMsg::Cloud { save: Some(s) } = q.recv_until(is_cloud).await else {
                panic!("stale upload accepted")
            };
            assert_eq!((s.rev, s.data.as_str()), (1, "s1.AAAA"));
            let mut p = Client::login(server.addr(), Some(&token), "ignored", "BR").await;
            p.send(&ClientMsg::CloudPut { base: 1, data: "s1.CCCC".into() }).await;
            assert!(matches!(p.recv_until(is_cloud).await, ServerMsg::CloudSaved { rev: 2, .. }));
            p.send(&ClientMsg::CloudGet).await;
            let ServerMsg::Cloud { save: Some(s) } = p.recv_until(is_cloud).await else {
                panic!("no cloud save")
            };
            assert_eq!((s.rev, s.data.as_str()), (2, "s1.CCCC"));
            server.shutdown().await.unwrap();
            (admin_schema, token, trophies)
        }
    })
    .await;
    let check = match &result {
        Ok((_, token, trophies)) => {
            let rows = admin.query(&format!("SELECT token, name_key, trophies, data->'profile'->>'name' FROM {schema}.accounts"), &[]).await.unwrap();
            assert_eq!(rows.len(), 1);
            let r = &rows[0];
            assert_eq!(r.get::<_, String>(0), *token);
            assert_eq!(r.get::<_, String>(1), "paula pg");
            assert_eq!(r.get::<_, i32>(2), *trophies);
            assert_eq!(r.get::<_, String>(3), "Paula Pg");
            true
        }
        Err(_) => false,
    };
    admin
        .batch_execute(&format!("DROP SCHEMA {schema} CASCADE"))
        .await
        .unwrap();
    assert!(check, "server run failed: {:?}", result.err());
}

/// Waits for the rematch offer sent after a match.
async fn rematch_offer(c: &mut Client) -> escova_core::protocol::RematchOffer {
    match c
        .recv_until(|m| matches!(m, ServerMsg::Rematch { .. } | ServerMsg::RematchOff))
        .await
    {
        ServerMsg::Rematch { offer } => offer,
        m => panic!("{}: expected a rematch offer, got {m:?}", c.me.name),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rematch_and_reactions() {
    let file = temp_file("rematch");
    let mut cfg = test_config(file.clone());
    cfg.rematch_limit = 1;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Rita", "BR").await;
    let mut b = Client::login(addr, None, "Sergio", "IT").await;

    // first match: reactions are relayed with the seat and rate limited; typed text is not
    for c in [&mut a, &mut b] {
        c.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
    }
    let (_, cfg, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    a.send(&ClientMsg::Say {
        text: "  bella   merda \n".into(),
    })
    .await;
    a.send(&ClientMsg::Say {
        text: "\u{1f525}".into(),
    })
    .await;
    a.send(&ClientMsg::Say {
        text: "\u{1f602}".into(),
    })
    .await;
    a.send(&ClientMsg::Say {
        text: " \t ".into(),
    })
    .await;
    let (_, pb) = tokio::join!(
        play_match(&mut a, sa, cfg.target),
        play_match(&mut b, sb, cfg.target)
    );
    let said: Vec<_> = pb
        .others
        .iter()
        .filter(|m| matches!(m, ServerMsg::Said { .. }))
        .collect();
    assert_eq!(
        said,
        vec![&ServerMsg::Said {
            seat: sa,
            text: "\u{1f525}".into()
        }]
    );

    // an offer for both; one declines and it is off for the other too
    let oa = rematch_offer(&mut a).await;
    let ob = rematch_offer(&mut b).await;
    // open for the whole window once the results show: after the last round's summary (given
    // as long as the one between rounds, 2 s here), not counted from the last move
    assert!(oa.accepted.is_empty() && oa.ms > 31_000 && oa.ms <= 32_000, "{}", oa.ms);
    assert_eq!(oa.accepted, ob.accepted);
    a.send(&ClientMsg::Rematch { accept: true }).await;
    assert_eq!(rematch_offer(&mut b).await.accepted, vec![sa]);
    b.send(&ClientMsg::Rematch { accept: false }).await;
    a.recv_until(|m| *m == ServerMsg::RematchOff).await;
    // answering an offer that is gone just says so
    a.send(&ClientMsg::Rematch { accept: true }).await;
    a.recv_until(|m| *m == ServerMsg::RematchOff).await;

    // second match: both agree and play again in the same seats
    for c in [&mut a, &mut b] {
        c.send(&ClientMsg::Queue {
            mode: QueueMode::Ranked,
        })
        .await;
    }
    let (_, cfg, sa, seats) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    tokio::join!(
        play_match(&mut a, sa, cfg.target),
        play_match(&mut b, sb, cfg.target)
    );
    rematch_offer(&mut a).await;
    rematch_offer(&mut b).await;
    a.send(&ClientMsg::Rematch { accept: true }).await;
    b.send(&ClientMsg::Rematch { accept: true }).await;
    let (ka, cfg2, sa2, seats2) = a.match_start().await;
    let (_, _, sb2, _) = b.match_start().await;
    assert_eq!((ka, cfg2, sa2, sb2), (MatchKind::Ranked, cfg, sa, sb));
    assert_eq!(
        seats2.iter().map(|s| &s.name).collect::<Vec<_>>(),
        seats.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let (ra, _) = tokio::join!(
        play_match(&mut a, sa, cfg.target),
        play_match(&mut b, sb, cfg.target)
    );
    assert!(!ra.result.forfeit);

    // the limit of rematches in a row is reached: no new offer, the players are free
    a.send(&ClientMsg::Queue {
        mode: QueueMode::Duo,
    })
    .await;
    let m = a
        .recv_until(|m| matches!(m, ServerMsg::Rematch { .. } | ServerMsg::Queued { .. }))
        .await;
    assert_eq!(
        m,
        ServerMsg::Queued {
            mode: QueueMode::Duo
        }
    );
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rematch_against_a_bot_starts_at_once() {
    let file = temp_file("rematch-bot");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(100));
    let server = start(cfg).await.unwrap();
    let mut c = Client::login(server.addr(), None, "Ugo", "IT").await;
    c.send(&ClientMsg::Queue {
        mode: QueueMode::Ranked,
    })
    .await;
    let (_, cfg, seat, seats) = c.match_start().await;
    play_match(&mut c, seat, cfg.target).await;
    let offer = rematch_offer(&mut c).await;
    assert_eq!(offer.accepted, vec![1 - seat], "the bot always agrees");
    c.send(&ClientMsg::Rematch { accept: true }).await;
    let (kind, _, seat2, seats2) = c.match_start().await;
    assert_eq!((kind, seat2), (MatchKind::Ranked, seat));
    assert_eq!(seats2[1 - seat].name, seats[1 - seat].name);
    assert!(seats2[1 - seat].bot);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_name_and_password() {
    let file = temp_file("login");
    let cfg = test_config(file.clone());
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let set = |user: &str, pass: &str| ClientMsg::SetLogin { user: user.into(), pass: pass.into() };
    let sign_in = |user: &str, pass: &str| ClientMsg::Login { user: user.into(), pass: pass.into() };
    let answer = |m: &ServerMsg| matches!(m, ServerMsg::LoginSet { .. } | ServerMsg::Linked { .. } | ServerMsg::Error { .. });

    // an account starts without a user name and takes one, in lower case
    let mut a = Client::login(addr, None, "Vera", "BR").await;
    assert_eq!(a.login, None);
    a.send(&set("Vera.Lima", "correct horse")).await;
    assert_eq!(a.recv_until(answer).await, ServerMsg::LoginSet { user: "vera.lima".into() });
    // password messages are spaced out per connection
    a.send(&set("vera.lima", "correct horse")).await;
    a.expect_error(ErrorCode::RateLimited).await;
    let mut a = Client::login(addr, Some(&a.token.clone()), "Vera", "BR").await;
    assert_eq!(a.login.as_deref(), Some("vera.lima"));

    // the name is taken for everyone else, and names or passwords out of the rules are refused
    let mut b = Client::login(addr, None, "Rui", "PT").await;
    b.send(&set("VERA.lima", "another password")).await;
    b.expect_error(ErrorCode::LoginTaken).await;
    let mut b = Client::login(addr, Some(&b.token.clone()), "Rui", "PT").await;
    b.send(&set("ab", "another password")).await;
    b.expect_error(ErrorCode::BadLogin).await;
    let mut b = Client::login(addr, Some(&b.token.clone()), "Rui", "PT").await;
    b.send(&set("rui", "short")).await;
    b.expect_error(ErrorCode::BadLogin).await;

    // another device signs in with the name and the password, and only with both right
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    assert_ne!(d.token, a.token);
    d.send(&sign_in("vera.lima", "wrong password")).await;
    d.expect_error(ErrorCode::BadLogin).await;
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    d.send(&sign_in("nobody.here", "correct horse")).await;
    d.expect_error(ErrorCode::BadLogin).await;
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    d.send(&sign_in(" Vera.Lima ", "correct horse")).await;
    assert_eq!(d.recv_until(answer).await, ServerMsg::Linked { token: a.token.clone() });

    // a device of the account changes both; the old name and password stop working
    a.send(&set("vera", "new password 9")).await;
    assert_eq!(a.recv_until(answer).await, ServerMsg::LoginSet { user: "vera".into() });
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    d.send(&sign_in("vera.lima", "correct horse")).await;
    d.expect_error(ErrorCode::BadLogin).await;
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    d.send(&sign_in("vera", "correct horse")).await;
    d.expect_error(ErrorCode::BadLogin).await;
    // the name it left is free again
    let mut b = Client::login(addr, Some(&b.token.clone()), "Rui", "PT").await;
    b.send(&set("vera.lima", "another password")).await;
    assert_eq!(b.recv_until(answer).await, ServerMsg::LoginSet { user: "vera.lima".into() });

    // the store keeps the name and a hash, never the password
    server.shutdown().await.unwrap();
    let rows = stored(&cfg).await;
    let (_, acc) = rows.iter().find(|(t, _)| *t == a.token).expect("the account is stored");
    assert_eq!(acc.login.as_deref(), Some("vera"));
    let phc = acc.pass.clone().expect("a hash is stored");
    assert!(phc.starts_with("$argon2id$"), "{phc}");
    assert!(!std::fs::read_to_string(&file).unwrap().contains("new password 9"));

    // and after a restart the password still opens the account
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let mut d = Client::login(addr, None, "Phone", "BR").await;
    d.send(&sign_in("vera", "new password 9")).await;
    assert_eq!(d.recv_until(answer).await, ServerMsg::Linked { token: a.token.clone() });
    let d = Client::login(addr, Some(&a.token), "Phone", "BR").await;
    assert_eq!((d.me.name.as_str(), d.login.as_deref()), ("Vera", Some("vera")));

    // wrong passwords run out per IP, and then even the right one has to wait
    for _ in 0..10 {
        let mut g = Client::login(addr, None, "Guess", "PT").await;
        g.send(&sign_in("vera", "password guess")).await;
        g.expect_error(ErrorCode::BadLogin).await;
    }
    let mut g = Client::login(addr, None, "Guess", "PT").await;
    g.send(&sign_in("vera", "new password 9")).await;
    g.expect_error(ErrorCode::RateLimited).await;

    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cloud_save_and_device_link() {
    use escova_core::protocol::{CLOUD_MAX, CloudSave};
    let file = temp_file("cloud");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let is_cloud = |m: &ServerMsg| matches!(m, ServerMsg::Cloud { .. } | ServerMsg::CloudSaved { .. });

    let mut a = Client::login(addr, None, "Vera", "BR").await;
    a.send(&ClientMsg::CloudGet).await;
    assert_eq!(a.recv_until(is_cloud).await, ServerMsg::Cloud { save: None });
    a.send(&ClientMsg::CloudPut { base: 0, data: "s1.AAAA".into() }).await;
    let ServerMsg::CloudSaved { rev, at } = a.recv_until(is_cloud).await else {
        panic!("upload refused")
    };
    assert_eq!(rev, 1);
    // uploads are spaced out per connection
    a.send(&ClientMsg::CloudPut { base: 1, data: "s1.BBBB".into() }).await;
    a.expect_error(ErrorCode::RateLimited).await;

    // a second device signs in to the same account with a one-time code
    a.send(&ClientMsg::LinkCode).await;
    let ServerMsg::LinkCode { code, secs } = a.recv_until(|m| matches!(m, ServerMsg::LinkCode { .. })).await
    else {
        unreachable!()
    };
    assert_eq!((code.len(), secs), (8, escova_core::protocol::LINK_SECONDS));
    let mut b = Client::login(addr, None, "Phone", "BR").await;
    assert_ne!(b.token, a.token);
    let typed = format!("{}-{}", code[..4].to_lowercase(), &code[4..]);
    b.send(&ClientMsg::Redeem { code: typed.clone() }).await;
    let linked = b.recv_until(|m| matches!(m, ServerMsg::Linked { .. })).await;
    assert_eq!(linked, ServerMsg::Linked { token: a.token.clone() });
    b.send(&ClientMsg::Redeem { code: typed }).await;
    b.expect_error(ErrorCode::BadLinkCode).await;

    // the new device downloads the save; a stale upload gets the current save back
    let mut b = Client::login(addr, Some(&a.token), "Phone", "BR").await;
    assert_eq!(b.me.name, "Vera");
    b.send(&ClientMsg::CloudGet).await;
    let first = CloudSave { rev: 1, at, data: "s1.AAAA".into() };
    assert_eq!(b.recv_until(is_cloud).await, ServerMsg::Cloud { save: Some(first.clone()) });
    b.send(&ClientMsg::CloudPut { base: 0, data: "s1.CCCC".into() }).await;
    assert_eq!(b.recv_until(is_cloud).await, ServerMsg::Cloud { save: Some(first) });

    let mut c = Client::login(addr, Some(&a.token), "Vera", "BR").await;
    c.send(&ClientMsg::CloudPut { base: 1, data: "s1.DDDD".into() }).await;
    assert!(matches!(c.recv_until(is_cloud).await, ServerMsg::CloudSaved { rev: 2, .. }));

    // wrong guesses run out, per IP (the reused code above was the first)
    let mut d = Client::login(addr, None, "Guess", "PT").await;
    for _ in 0..9 {
        d.send(&ClientMsg::Redeem { code: "AAAA-AAAA".into() }).await;
        d.expect_error(ErrorCode::BadLinkCode).await;
    }
    d.send(&ClientMsg::Redeem { code: "AAAA-AAAA".into() }).await;
    d.expect_error(ErrorCode::RateLimited).await;

    // oversized or malformed uploads are not stored
    let mut e = Client::login(addr, None, "Big", "PT").await;
    e.send(&ClientMsg::CloudPut { base: 0, data: format!("s1.{}", "A".repeat(CLOUD_MAX)) }).await;
    e.send(&ClientMsg::CloudGet).await;
    assert_eq!(e.recv_until(is_cloud).await, ServerMsg::Cloud { save: None });
    let mut e = Client::login(addr, Some(&e.token.clone()), "Big", "PT").await;
    e.send(&ClientMsg::CloudPut { base: 0, data: "s1.not base64!".into() }).await;
    e.send(&ClientMsg::Ping { stamp: 7 }).await;
    e.recv_until(|m| matches!(m, ServerMsg::Pong { .. })).await;
    // nor one the game did not mark as signed (from a client of someone's own)
    let mut e = Client::login(addr, Some(&e.token.clone()), "Big", "PT").await;
    e.send(&ClientMsg::CloudPut { base: 0, data: "AAAA".into() }).await;
    e.send(&ClientMsg::Ping { stamp: 8 }).await;
    e.recv_until(|m| matches!(m, ServerMsg::Pong { .. })).await;
    e.send(&ClientMsg::CloudGet).await;
    assert_eq!(e.recv_until(is_cloud).await, ServerMsg::Cloud { save: None });
    let full = ClientMsg::CloudPut { base: 0, data: format!("s1.{}", "A".repeat(CLOUD_MAX - 3)) };
    let mut f = Client::login(addr, None, "Full", "PT").await;
    f.send(&full).await;
    assert!(matches!(f.recv_until(is_cloud).await, ServerMsg::CloudSaved { rev: 1, .. }));

    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn arena_event_scores_and_standings() {
    let file = temp_file("arena");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(100));
    cfg.arena_offset = escova_server::arena::offset_for(true);
    let server = start(cfg).await.unwrap();
    let mut c = Client::login(server.addr(), None, "Vera", "PT").await;
    // nobody has played yet
    c.send(&ClientMsg::Arena).await;
    let info = match c.recv_until(|m| matches!(m, ServerMsg::Arena { .. })).await {
        ServerMsg::Arena { info } => info,
        m => panic!("{m:?}"),
    };
    assert!(info.start <= info.now && info.now < info.end);
    assert_eq!((info.players, info.top.len()), (0, 0));
    assert!(info.me.is_none());
    // a short match against a bot, no trophies at stake
    c.send(&ClientMsg::Queue { mode: QueueMode::Arena }).await;
    let (kind, mcfg, seat, seats) = c.match_start().await;
    assert_eq!(kind, MatchKind::Arena);
    assert_eq!(mcfg.players, 2);
    assert!(seats[1 - seat].bot);
    let r = play_match(&mut c, seat, mcfg.target).await.result;
    let won = r.winner_team == team_of(seat);
    assert_eq!(r.trophy_delta, 0);
    let gain = r.arena.expect("an Arena result carries its points");
    // a win against a bot is worth half the points
    assert_eq!((gain.gained, gain.points, gain.streak, gain.rank), if won { (1, 1, 1, 1) } else { (0, 0, 0, 1) });
    // no rematch in the Arena: the standings instead
    c.send(&ClientMsg::Arena).await;
    let info = match c.recv_until(|m| matches!(m, ServerMsg::Arena { .. } | ServerMsg::Rematch { .. })).await {
        ServerMsg::Arena { info } => info,
        m => panic!("expected the standings, got {m:?}"),
    };
    assert_eq!(info.players, 1);
    let me = info.me.unwrap();
    assert_eq!((me.rank, me.name.as_str(), me.played, me.points), (1, "Vera", 1, gain.points));
    assert_eq!(info.top, vec![me]);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn arena_is_closed_between_events() {
    let file = temp_file("arena-closed");
    let mut cfg = test_config(file.clone());
    cfg.arena_offset = escova_server::arena::offset_for(false);
    let server = start(cfg).await.unwrap();
    let mut c = Client::login(server.addr(), None, "Walt", "US").await;
    c.send(&ClientMsg::Queue { mode: QueueMode::Arena }).await;
    c.expect_error(ErrorCode::ArenaClosed).await;
    // and the player is free to queue for something else
    c.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    assert_eq!(c.recv().await, ServerMsg::Queued { mode: QueueMode::Ranked });
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// Changes made just before a shutdown are saved even when the background flusher is
/// half-way through a save at that moment.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn shutdown_saves_changes_caught_in_a_running_flush() {
    let file = temp_file("shutdown-flush");
    let mut cfg = test_config(file.clone());
    cfg.flush_interval = Duration::from_millis(1);
    let tokens = seed(&cfg, &[("Ana", 0)]).await;
    for i in 1..=25 {
        let server = start(cfg.clone()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(3)).await;
        {
            let mut st = server.shared().lock();
            st.accounts.get_mut(&tokens[0]).unwrap().profile.trophies = i;
            st.mark_dirty(&tokens[0]);
        }
        // let the flusher take the change and start writing it
        tokio::time::sleep(Duration::from_micros(300)).await;
        server.shutdown().await.unwrap();
        let rows = stored(&cfg).await;
        let t = rows.iter().find(|r| r.0 == tokens[0]).unwrap().1.profile.trophies;
        assert_eq!(t, i, "run {i}: the last change was lost");
    }
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn who_is_online() {
    use escova_core::protocol::Presence;
    let file = temp_file("players");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Alice", "BR").await;
    let mut b = Client::login(addr, None, "Bruno", "PT").await;
    // Bruno looks for a match: Alice sees him searching, and herself in the menus
    b.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    b.recv_until(|m| matches!(m, ServerMsg::Queued { .. })).await;
    a.send(&ClientMsg::Players).await;
    let (players, total) = match a.recv_until(|m| matches!(m, ServerMsg::Players { .. })).await {
        ServerMsg::Players { players, total } => (players, total),
        m => panic!("{m:?}"),
    };
    assert_eq!(total, 2);
    let presence = |name: &str| players.iter().find(|p| p.name == name).map(|p| (p.presence, p.country.clone()));
    assert_eq!(presence("Alice"), Some((Presence::Menu, "BR".to_string())));
    assert_eq!(presence("Bruno"), Some((Presence::Searching, "PT".to_string())));
    // gone once disconnected
    drop(b);
    let mut gone = false;
    for _ in 0..50 {
        a.send(&ClientMsg::Players).await;
        if let ServerMsg::Players { total: 1, players } = a.recv_until(|m| matches!(m, ServerMsg::Players { .. })).await {
            assert_eq!(players[0].name, "Alice");
            gone = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(gone, "a player who left is still listed");
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_table_on_the_local_network() {
    let mut cfg = test_config(temp_file("lan"));
    cfg.lan = true;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut host = Client::login(addr, None, "Ana", "BR").await;
    // a guest arriving before the table exists finds nothing
    let mut guest = Client::login(addr, None, "Ana", "PT").await;
    assert_ne!(guest.me.name, host.me.name, "names stay unique at the table");
    guest.send(&ClientMsg::JoinRoom { code: String::new() }).await;
    guest.expect_error(ErrorCode::RoomNotFound).await;
    let cfg = MatchConfig { players: 4, target: 15, sevens: false, hand_size: 10 };
    host.send(&ClientMsg::CreateRoom { cfg }).await;
    let room = host.room().await;
    assert_eq!(room.cfg.hand_size, 10);
    // no code needed for the one table there is
    guest.send(&ClientMsg::JoinRoom { code: String::new() }).await;
    let joined = guest.room().await;
    assert_eq!(joined.code, room.code);
    assert_eq!(joined.seats.iter().flatten().count(), 2);
    // nothing of the players' progress is kept on the host's machine
    guest.send(&ClientMsg::CloudGet).await;
    guest.expect_error(ErrorCode::CloudUnavailable).await;
    server.shutdown().await.unwrap();
}

/// The next `InviteOff` a client gets: (the other player's name, why).
async fn invite_off(c: &mut Client) -> (String, escova_core::protocol::InviteEnd) {
    match c.recv_until(|m| matches!(m, ServerMsg::InviteOff { .. })).await {
        ServerMsg::InviteOff { name, why } => (name, why),
        m => panic!("{m:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invitations_friendly_and_rated() {
    use escova_core::protocol::InviteEnd;
    let file = temp_file("invite");
    let cfg = escova_server::Config {
        invite_window: Duration::from_millis(600),
        invite_cooldown: Duration::from_millis(300),
        invite_ranked_day: 1,
        ..test_config(file.clone())
    };
    let tokens = seed(&cfg, &[("Alice", 1200), ("Bruno", 1000), ("Carla", 1000)]).await;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, Some(&tokens[0]), "Alice", "BR").await;
    let mut b = Client::login(addr, Some(&tokens[1]), "Bruno", "PT").await;
    let mut c = Client::login(addr, Some(&tokens[2]), "Carla", "IT").await;
    let invite = |name: &str, ranked| ClientMsg::Invite { name: name.to_string(), ranked };

    // nobody by that name online, and nobody invites themselves
    a.send(&invite("Dario", false)).await;
    assert_eq!(invite_off(&mut a).await, ("Dario".to_string(), InviteEnd::Gone));
    a.send(&invite("Alice", false)).await;
    assert_eq!(invite_off(&mut a).await.1, InviteEnd::Gone);

    // Bruno says no: Alice is told, and may not ask him again at once
    a.send(&invite("bruno", false)).await;
    assert!(matches!(a.recv_until(|m| matches!(m, ServerMsg::Inviting { .. })).await, ServerMsg::Inviting { name, ranked: false, .. } if name == "Bruno"));
    match b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await {
        ServerMsg::Invited { from, ranked, secs } => assert_eq!((from.name.as_str(), from.trophies, ranked, secs), ("Alice", 1200, false, 1)),
        m => panic!("{m:?}"),
    }
    // while he holds it nobody else reaches him
    c.send(&invite("Bruno", false)).await;
    assert_eq!(invite_off(&mut c).await, ("Bruno".to_string(), InviteEnd::Busy));
    b.send(&ClientMsg::InviteAnswer { accept: false }).await;
    assert_eq!(invite_off(&mut a).await, ("Bruno".to_string(), InviteEnd::Declined));
    a.send(&invite("Bruno", false)).await;
    assert_eq!(invite_off(&mut a).await.1, InviteEnd::Busy);
    tokio::time::sleep(Duration::from_millis(350)).await;

    // taken back, and left unanswered
    a.send(&invite("Bruno", false)).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    a.send(&ClientMsg::InviteCancel).await;
    assert_eq!(invite_off(&mut b).await, ("Alice".to_string(), InviteEnd::Cancelled));
    a.send(&invite("Bruno", false)).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    assert_eq!(invite_off(&mut a).await.1, InviteEnd::Expired);
    assert_eq!(invite_off(&mut b).await.1, InviteEnd::Expired);
    // an answer that comes too late closes the question
    b.send(&ClientMsg::InviteAnswer { accept: true }).await;
    assert_eq!(invite_off(&mut b).await.1, InviteEnd::Expired);

    // the inviter queues instead: the invitation is off for the invited
    a.send(&invite("Bruno", false)).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    a.send(&ClientMsg::Queue { mode: QueueMode::Duo }).await;
    assert_eq!(invite_off(&mut b).await.1, InviteEnd::Cancelled);
    a.send(&ClientMsg::CancelQueue).await;
    a.recv_until(|m| matches!(m, ServerMsg::QueueLeft)).await;

    // a friendly match: no trophies move, and whoever leaves loses at once
    a.send(&invite("Bruno", false)).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    b.send(&ClientMsg::InviteAnswer { accept: true }).await;
    let (kind, mcfg, seat_a, seats) = a.match_start().await;
    assert_eq!((kind, mcfg.players, seats.len()), (MatchKind::Friendly, 2, 2));
    assert!(seats.iter().all(|s| !s.bot));
    let (kind_b, _, seat_b, _) = b.match_start().await;
    assert_eq!((kind_b, seat_a + seat_b), (MatchKind::Friendly, 1));
    // playing, they cannot be invited
    c.send(&invite("Alice", true)).await;
    assert_eq!(invite_off(&mut c).await, ("Alice".to_string(), InviteEnd::Busy));
    b.send(&ClientMsg::Forfeit).await;
    let (ra, rb) = (match_over(&mut a).await, match_over(&mut b).await);
    assert_eq!((ra.winner_team, rb.winner_team, ra.forfeit), (seat_a, seat_a, true));
    assert_eq!((ra.trophy_delta, ra.trophies, rb.trophy_delta, rb.trophies), (0, 1200, 0, 1000));

    // a rated one: played to the end, trophies move as in ranked
    tokio::time::sleep(Duration::from_millis(350)).await;
    b.send(&invite("Alice", true)).await;
    assert!(matches!(a.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await, ServerMsg::Invited { ranked: true, .. }));
    a.send(&ClientMsg::InviteAnswer { accept: true }).await;
    let (kind, mcfg, seat_a, _) = a.match_start().await;
    let (_, _, seat_b, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    let (pa, pb) = tokio::join!(play_match(&mut a, seat_a, mcfg.target), play_match(&mut b, seat_b, mcfg.target));
    assert_eq!(pa.result.trophy_delta.signum(), -pb.result.trophy_delta.signum());
    assert!(pa.result.trophy_delta != 0 && pb.result.trophy_delta != 0);
    // one rated match a day for these two, by this test's rule (a rematch would be another
    // one: none is offered); friendly ones go on
    let off = |m: &ServerMsg| matches!(m, ServerMsg::InviteOff { .. });
    a.send(&ClientMsg::Rematch { accept: true }).await;
    assert_eq!(a.recv_until(|m| matches!(m, ServerMsg::Rematch { .. } | ServerMsg::RematchOff)).await, ServerMsg::RematchOff);
    a.send(&invite("Bruno", true)).await;
    assert!(matches!(a.recv_until(off).await, ServerMsg::InviteOff { why: InviteEnd::Limit, .. }));
    a.send(&invite("Carla", true)).await;
    assert!(matches!(c.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await, ServerMsg::Invited { ranked: true, .. }));
    // the invited player leaves: the inviter is told
    drop(c);
    assert_eq!(invite_off(&mut a).await, ("Carla".to_string(), InviteEnd::Gone));

    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rated_rematches_count_against_the_daily_limit_of_a_pair() {
    use escova_core::protocol::InviteEnd;
    let file = temp_file("rated-rematch");
    let cfg = escova_server::Config { invite_ranked_day: 2, rematch_limit: 5, ..test_config(file.clone()) };
    let tokens = seed(&cfg, &[("Alice", 1000), ("Bruno", 1000)]).await;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, Some(&tokens[0]), "Alice", "BR").await;
    let mut b = Client::login(addr, Some(&tokens[1]), "Bruno", "PT").await;

    // a rated invitation, then a rematch: the two rated matches these two may play today
    a.send(&ClientMsg::Invite { name: "Bruno".into(), ranked: true }).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    b.send(&ClientMsg::InviteAnswer { accept: true }).await;
    let (kind, mcfg, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    tokio::join!(play_match(&mut a, sa, mcfg.target), play_match(&mut b, sb, mcfg.target));
    rematch_offer(&mut a).await;
    rematch_offer(&mut b).await;
    a.send(&ClientMsg::Rematch { accept: true }).await;
    b.send(&ClientMsg::Rematch { accept: true }).await;
    let (kind, _, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    tokio::join!(play_match(&mut a, sa, mcfg.target), play_match(&mut b, sb, mcfg.target));

    // no third one: neither a rematch nor an invitation
    a.send(&ClientMsg::Rematch { accept: true }).await;
    assert_eq!(a.recv_until(|m| matches!(m, ServerMsg::Rematch { .. } | ServerMsg::RematchOff)).await, ServerMsg::RematchOff);
    a.send(&ClientMsg::Invite { name: "Bruno".into(), ranked: true }).await;
    assert_eq!(invite_off(&mut a).await.1, InviteEnd::Limit);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn right_passwords_do_not_refill_the_guesses_of_an_address() {
    let file = temp_file("spray");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let answer = |m: &ServerMsg| matches!(m, ServerMsg::LoginSet { .. } | ServerMsg::Linked { .. } | ServerMsg::Error { .. });
    let sign_in = |user: &str, pass: &str| ClientMsg::Login { user: user.into(), pass: pass.into() };
    // the guesser's own account, and someone else's
    for (name, user, pass) in [("Own", "own", "own password"), ("Vera", "vera", "vera's secret")] {
        let mut c = Client::login(addr, None, name, "BR").await;
        c.send(&ClientMsg::SetLogin { user: user.into(), pass: pass.into() }).await;
        assert!(matches!(c.recv_until(answer).await, ServerMsg::LoginSet { .. }));
    }
    // each guess at Vera's password followed by a right sign-in to the guesser's own account:
    // the right ones do not buy more guesses: the tenth wrong one is the last
    for i in 0..10 {
        let mut g = Client::login(addr, None, "Guess", "PT").await;
        g.send(&sign_in("vera", &format!("guess {i}"))).await;
        g.expect_error(ErrorCode::BadLogin).await;
        if i == 9 {
            break;
        }
        let mut g = Client::login(addr, None, "Guess", "PT").await;
        g.send(&sign_in("own", "own password")).await;
        assert!(matches!(g.recv_until(answer).await, ServerMsg::Linked { .. }));
    }
    let mut g = Client::login(addr, None, "Guess", "PT").await;
    g.send(&sign_in("vera", "guess 10")).await;
    g.expect_error(ErrorCode::RateLimited).await;
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// A new account from `xff` (as the address the proxy saw): its token, or the error.
async fn sign_up(addr: std::net::SocketAddr, xff: &str) -> Result<String, ErrorCode> {
    let mut ws = ws_connect(addr, Some(xff)).await;
    send_ws(&mut ws, &hello(None, "New", "BR")).await;
    loop {
        match next_msg(&mut ws).await.expect("an answer to the greeting") {
            ServerMsg::Welcome { token, .. } => return Ok(token),
            ServerMsg::Error { code } => return Err(code),
            _ => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn account_creation_is_capped_per_site_and_overall() {
    let file = temp_file("signups");
    let cfg = escova_server::Config { new_accounts_per_ip_hour: 2, new_accounts_per_hour: 11, ..test_config(file.clone()) };
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    // one IPv6 site: each of its networks a few accounts, the site four times one network's
    let mut first = None;
    for net in 0..4 {
        for host in 1..=2 {
            let token = sign_up(addr, &format!("2001:db8:7:{net}::{host}")).await.expect("a new account");
            first.get_or_insert(token);
        }
        assert_eq!(sign_up(addr, &format!("2001:db8:7:{net}::9")).await, Err(ErrorCode::RateLimited), "one network");
    }
    assert_eq!(sign_up(addr, "2001:db8:7:99::1").await, Err(ErrorCode::RateLimited), "the whole site");
    // another site, and an IPv4 address, are welcome until the hour's accounts run out
    assert!(sign_up(addr, "2001:db8:8::1").await.is_ok());
    assert!(sign_up(addr, "198.51.100.20").await.is_ok());
    assert!(sign_up(addr, "198.51.100.21").await.is_ok());
    assert_eq!(sign_up(addr, "198.51.100.22").await, Err(ErrorCode::RateLimited), "every address together");
    // the accounts there still sign in
    let c = Client::login(addr, first.as_deref(), "New", "BR").await;
    assert_eq!(Some(c.token), first);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_table_on_the_local_network_counts_connections_by_their_real_address() {
    let mut cfg = test_config(temp_file("lan-xff"));
    cfg.lan = true;
    cfg.max_conns_per_ip = 2;
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    // no proxy in front of a table at home: a forwarded-for header changes nothing
    let mut held = vec![];
    for xff in ["198.51.100.1", "198.51.100.2"] {
        let mut ws = ws_connect(addr, Some(xff)).await;
        send_ws(&mut ws, &ClientMsg::Ping { stamp: 1 }).await;
        assert_eq!(next_msg(&mut ws).await, Some(ServerMsg::Pong { stamp: 1 }));
        held.push(ws);
    }
    let mut third = ws_connect(addr, Some("198.51.100.3")).await;
    assert_eq!(next_msg(&mut third).await, Some(ServerMsg::Error { code: ErrorCode::ServerFull }));
    server.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_move_brings_the_match_back_at_once() {
    use escova_core::card::{Card, Suit};
    use escova_core::engine::Event;
    let file = temp_file("bad-move");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Ana", "BR").await;
    let mut b = Client::login(addr, None, "Beto", "PT").await;
    for c in [&mut a, &mut b] {
        c.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    }
    let (_, _, sa, seats) = a.match_start().await;
    assert!(seats.iter().all(|s| !s.bot));
    b.match_start().await;
    let turn = match a.recv_until(|m| matches!(m, ServerMsg::Game { ev: Event::Turn { .. } })).await {
        ServerMsg::Game { ev: Event::Turn { player } } => player,
        m => panic!("{m:?}"),
    };
    // the player whose turn it is not plays, then tries a sopro: each refused move is
    // followed by the match as it stands, so the table recovers at once
    let waiting = if turn == sa { &mut b } else { &mut a };
    let moves = [ClientMsg::Play { card: Card::new(1, Suit::Cups), take: vec![] }, ClientMsg::Collect { take: vec![] }];
    for m in &moves {
        waiting.send(m).await;
        waiting.expect_error(ErrorCode::BadMove).await;
        match waiting.recv().await {
            ServerMsg::Resume { seat, snap, .. } => {
                assert_eq!((snap.turn, snap.phase), (turn, Phase::Playing));
                assert_ne!(seat, turn);
            }
            m => panic!("expected the match again, got {m:?}"),
        }
    }
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

/// The answer to the next `Friends`: (friends, players met).
async fn friends(c: &mut Client) -> (Vec<escova_core::protocol::FriendRow>, Vec<escova_core::protocol::RecentRow>) {
    c.send(&ClientMsg::Friends).await;
    friends_answer(c).await
}

/// The next `Friends` a client gets (the answer to `AddFriend` or `RemoveFriend` too).
async fn friends_answer(c: &mut Client) -> (Vec<escova_core::protocol::FriendRow>, Vec<escova_core::protocol::RecentRow>) {
    match c.recv_until(|m| matches!(m, ServerMsg::Friends { .. } | ServerMsg::FriendRefused { .. } | ServerMsg::Error { .. })).await {
        ServerMsg::Friends { friends, recent } => (friends, recent),
        m => panic!("{}: expected Friends, got {m:?}", c.me.name),
    }
}

/// Why the next `AddFriend` was refused.
async fn friend_refused(c: &mut Client, name: &str) -> escova_core::protocol::FriendRefusal {
    c.send(&ClientMsg::AddFriend { name: name.into() }).await;
    match c.recv_until(|m| matches!(m, ServerMsg::Friends { .. } | ServerMsg::FriendRefused { .. })).await {
        ServerMsg::FriendRefused { why, .. } => why,
        m => panic!("{name} was added: {m:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_by_name_across_renames_and_restarts() {
    use escova_core::protocol::{FriendRefusal, Presence};
    let file = temp_file("friends");
    let cfg = test_config(file.clone());
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Alice", "BR").await;
    let mut b = Client::login(addr, None, "Bruno", "PT").await;
    let c = Client::login(addr, None, "Carla", "IT").await;
    assert_eq!(friends(&mut a).await, (vec![], vec![]));

    // by name, however it is typed; the answer says who and what they are doing
    a.send(&ClientMsg::AddFriend { name: "  bruno ".into() }).await;
    let (list, _) = friends_answer(&mut a).await;
    assert_eq!(list.len(), 1);
    let row = &list[0];
    assert_eq!((row.name.as_str(), row.country.as_str(), row.online, row.friend), ("Bruno", "PT", Some(Presence::Menu), true));
    assert_eq!(row.look.avatar, 3);
    // twice is once
    a.send(&ClientMsg::AddFriend { name: "Bruno".into() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), 1);
    // not oneself, nor a bot, nor a name nobody has
    assert_eq!(friend_refused(&mut a, "alice").await, FriendRefusal::Yourself);
    assert_eq!(friend_refused(&mut a, "Lucas").await, FriendRefusal::Bot);
    assert_eq!(friend_refused(&mut a, "Sofia07").await, FriendRefusal::Bot);
    assert_eq!(friend_refused(&mut a, "Nobody Here").await, FriendRefusal::Unknown);
    assert_eq!(friend_refused(&mut a, "").await, FriendRefusal::Unknown);
    // one way: Bruno's own list stays empty, and nobody tells him
    assert_eq!(friends(&mut b).await, (vec![], vec![]));

    // Bruno looks for a match, then takes another name: still Alice's friend
    b.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    b.recv_until(|m| matches!(m, ServerMsg::Queued { .. })).await;
    let (list, _) = friends(&mut a).await;
    assert_eq!(list[0].online, Some(Presence::Searching));
    b.send(&ClientMsg::CancelQueue).await;
    b.recv_until(|m| matches!(m, ServerMsg::QueueLeft)).await;
    let look = escova_core::protocol::Look { avatar: 5, frame: 1, card_back: 2, level: 9 };
    b.send(&ClientMsg::SetProfile { name: "Bruna".into(), country: "PT".into(), look }).await;
    b.me_update().await;
    a.send(&ClientMsg::AddFriend { name: "carla".into() }).await;
    let answer = a.recv_until(|m| matches!(m, ServerMsg::Friends { .. })).await;
    // never a token in what a player is sent about others
    let json = serde_json::to_string(&answer).unwrap();
    assert!(!json.contains(&b.token) && !json.contains(&c.token) && !json.contains(&a.token), "{json}");
    let ServerMsg::Friends { friends: list, .. } = answer else { unreachable!() };
    let names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Bruna", "Carla"], "those in the menus by name");
    assert_eq!(list[0].look.avatar, 5);

    // offline once gone, and after those online
    drop(c);
    let mut offline = false;
    for _ in 0..50 {
        let (list, _) = friends(&mut a).await;
        if list.iter().any(|f| f.name == "Carla" && f.online.is_none()) {
            assert_eq!(list.last().unwrap().name, "Carla");
            offline = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(offline, "a friend who left still shows online");

    // taken off by name; an unknown name takes nothing off
    a.send(&ClientMsg::RemoveFriend { name: "Nobody Here".into() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), 2);
    a.send(&ClientMsg::RemoveFriend { name: "BRUNA".into() }).await;
    let (list, _) = friends_answer(&mut a).await;
    assert_eq!(list.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Carla"]);

    // kept by account, on the server: after a restart, and after Carla's rename while away
    let (ta, tb) = (a.token.clone(), b.token.clone());
    drop(a);
    drop(b);
    server.shutdown().await.unwrap();
    let rows = stored(&cfg).await;
    let alice = &rows.iter().find(|(t, _)| *t == ta).unwrap().1;
    assert_eq!(alice.friends.len(), 1);
    assert!(rows.iter().find(|(t, _)| *t == tb).unwrap().1.friends.is_empty());
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let ct = alice.friends[0].clone();
    let mut c = Client::login(addr, Some(&ct), "Carla", "IT").await;
    c.send(&ClientMsg::SetProfile { name: "Carlota".into(), country: "IT".into(), look: Default::default() }).await;
    c.me_update().await;
    let mut a = Client::login(addr, Some(&ta), "Alice", "BR").await;
    let (list, _) = friends(&mut a).await;
    assert_eq!((list.len(), list[0].name.as_str(), list[0].online), (1, "Carlota", Some(Presence::Menu)));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_are_capped_and_rate_limited() {
    use escova_core::protocol::{FRIENDS_MAX, FriendRefusal};
    let file = temp_file("friends-cap");
    let cfg = test_config(file.clone());
    // one account with a full list, and one more player
    let names: Vec<String> = (0..FRIENDS_MAX + 2).map(|i| format!("Player{i:03}")).collect();
    let players: Vec<(&str, i32)> = names.iter().map(|n| (n.as_str(), 100)).collect();
    let tokens = seed(&cfg, &players).await;
    let store = escova_server::store::Store::open(&cfg).await.unwrap();
    let mut rows = stored(&cfg).await;
    for (t, acc) in &mut rows {
        if *t == tokens[0] {
            acc.friends = tokens[1..=FRIENDS_MAX].to_vec();
            // a friend whose account was deleted since is forgotten
            acc.friends[0] = "f".repeat(32);
        }
    }
    store.save(rows).await.unwrap();
    let server = start(cfg).await.unwrap();
    let mut a = Client::login(server.addr(), Some(&tokens[0]), "x", "BR").await;
    // (the deleted account left a place free)
    let (list, _) = friends(&mut a).await;
    assert_eq!(list.len(), FRIENDS_MAX - 1);
    assert!(list.iter().all(|f| f.online.is_none() && f.friend));
    a.send(&ClientMsg::AddFriend { name: names[1].clone() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), FRIENDS_MAX);
    assert_eq!(friend_refused(&mut a, &names[FRIENDS_MAX + 1]).await, FriendRefusal::Full);
    // one already on it is no trouble, and taking one off makes room
    a.send(&ClientMsg::AddFriend { name: names[2].clone() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), FRIENDS_MAX);
    a.send(&ClientMsg::RemoveFriend { name: names[2].clone() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), FRIENDS_MAX - 1);
    a.send(&ClientMsg::AddFriend { name: names[FRIENDS_MAX + 1].clone() }).await;
    assert_eq!(friends_answer(&mut a).await.0.len(), FRIENDS_MAX);
    // 60 changes in ten minutes, however many connections
    let mut sent = 5;
    loop {
        a.send(&ClientMsg::RemoveFriend { name: "Nobody Here".into() }).await;
        sent += 1;
        match a.recv_until(|m| matches!(m, ServerMsg::Friends { .. } | ServerMsg::Error { .. })).await {
            ServerMsg::Friends { .. } => assert!(sent <= 60, "no limit"),
            m => {
                assert_eq!(m, ServerMsg::Error { code: ErrorCode::RateLimited });
                break;
            }
        }
    }
    assert_eq!(sent, 61);
    // asking for the lists is not limited by that
    assert_eq!(friends(&mut a).await.0.len(), FRIENDS_MAX);
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn humans_met_online_are_remembered_bots_are_not() {
    let file = temp_file("met");
    let mut cfg = test_config(file.clone());
    cfg.queue_bots = Some(Duration::from_millis(200));
    let server = start(cfg).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Alice", "BR").await;
    let mut b = Client::login(addr, None, "Bruno", "PT").await;

    // a ranked match against a bot leaves nobody to remember
    a.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    let (_, mcfg, seat, seats) = a.match_start().await;
    assert!(seats[1 - seat].bot);
    play_match(&mut a, seat, mcfg.target).await;
    assert_eq!(friends(&mut a).await.1, vec![]);

    // a friendly match by invitation: each remembers the other, and who won
    a.send(&ClientMsg::Invite { name: "Bruno".into(), ranked: false }).await;
    b.recv_until(|m| matches!(m, ServerMsg::Invited { .. })).await;
    b.send(&ClientMsg::InviteAnswer { accept: true }).await;
    let (kind, mcfg, sa, _) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Friendly);
    let (pa, _) = tokio::join!(play_match(&mut a, sa, mcfg.target), play_match(&mut b, sb, mcfg.target));
    let a_won = pa.result.winner_team == team_of(sa);
    let (_, recent) = friends(&mut a).await;
    assert_eq!(recent.len(), 1);
    let r = &recent[0];
    assert_eq!((r.player.name.as_str(), r.kind, r.won, r.partner, r.player.friend), ("Bruno", MatchKind::Friendly, a_won, false, false));
    assert!(r.at > 1_700_000_000);
    assert!(r.player.online.is_some());
    let (_, recent) = friends(&mut b).await;
    assert_eq!((recent.len(), recent[0].player.name.as_str(), recent[0].won), (1, "Alice", !a_won));
    let json = serde_json::to_string(&recent).unwrap();
    assert!(!json.contains(&a.token) && !json.contains(&b.token));

    // a player met becomes a friend in one go; the row says so
    b.send(&ClientMsg::AddFriend { name: "Alice".into() }).await;
    let (list, recent) = friends_answer(&mut b).await;
    assert_eq!(list.len(), 1);
    assert!(recent[0].player.friend);

    // a ranked match, then: the same player once, with the latest match
    b.send(&ClientMsg::Rematch { accept: false }).await;
    a.send(&ClientMsg::Rematch { accept: false }).await;
    a.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    b.send(&ClientMsg::Queue { mode: QueueMode::Ranked }).await;
    let (kind, mcfg, sa, seats) = a.match_start().await;
    assert!(seats.iter().all(|s| !s.bot), "{seats:?}");
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!(kind, MatchKind::Ranked);
    tokio::join!(play_match(&mut a, sa, mcfg.target), play_match(&mut b, sb, mcfg.target));
    let (_, recent) = friends(&mut a).await;
    assert_eq!((recent.len(), recent[0].kind), (1, MatchKind::Ranked));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_duo_partner_and_a_player_who_left_are_remembered() {
    let file = temp_file("met-room");
    let server = start(test_config(file.clone())).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Ana", "BR").await;
    let mut b = Client::login(addr, None, "Beto", "BR").await;
    // a room of four: two humans and two bots
    let cfg = MatchConfig { players: 4, target: 3, sevens: false, hand_size: 3 };
    a.send(&ClientMsg::CreateRoom { cfg }).await;
    let code = a.room().await.code;
    b.send(&ClientMsg::JoinRoom { code }).await;
    b.room().await;
    a.room().await;
    a.send(&ClientMsg::RoomStart).await;
    let (_, mcfg, sa, seats) = a.match_start().await;
    let (_, _, sb, _) = b.match_start().await;
    assert_eq!(seats.iter().filter(|s| s.bot).count(), 2);
    let partners = team_of(sa) == team_of(sb);
    // Beto leaves at once: a bot plays on for him, and both still remember the other
    b.send(&ClientMsg::Forfeit).await;
    let r = match_over(&mut b).await;
    assert!(r.forfeit);
    play_match(&mut a, sa, mcfg.target).await;
    let (_, recent) = friends(&mut a).await;
    assert_eq!(recent.len(), 1, "the bots are not remembered");
    assert_eq!((recent[0].player.name.as_str(), recent[0].kind, recent[0].partner), ("Beto", MatchKind::Friendly, partners));
    let (_, recent) = friends(&mut b).await;
    assert_eq!((recent.len(), recent[0].player.name.as_str(), recent[0].won, recent[0].partner), (1, "Ana", false, partners));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_file(file);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_to_the_developers() {
    use escova_core::protocol::FeedbackKind;
    let dir = temp_file("feedback-dir");
    let mut cfg = test_config(dir.join("data.json"));
    let write = |text: &str| ClientMsg::Feedback {
        kind: FeedbackKind::Idea,
        text: text.into(),
        app: "0.4.0".into(),
        platform: "Android".into(),
        lang: "pt".into(),
    };
    let done = |m: &ServerMsg| matches!(m, ServerMsg::FeedbackDone { .. } | ServerMsg::Error { .. });

    // without a password there is no page to read them on, but they are kept
    let server = start(cfg.clone()).await.unwrap();
    assert_eq!(http_get(server.addr(), "/feedback").await.0, 404);
    let mut a = Client::login(server.addr(), None, "Vera", "BR").await;
    a.send(&write("Mais <b>mesas</b>,\n por favor!")).await;
    assert_eq!(a.recv_until(done).await, ServerMsg::FeedbackDone { ok: true });
    a.send(&write(" \n ")).await;
    assert_eq!(a.recv_until(done).await, ServerMsg::FeedbackDone { ok: false });
    // a flood of them stops, for the account and not the connection
    for _ in 0..4 {
        a.send(&write("again")).await;
        assert_eq!(a.recv_until(done).await, ServerMsg::FeedbackDone { ok: true });
    }
    let mut a = Client::login(server.addr(), Some(&a.token.clone()), "Vera", "BR").await;
    a.send(&write("again")).await;
    a.expect_error(ErrorCode::RateLimited).await;
    server.shutdown().await.unwrap();

    // the page asks for the password, and shows the messages as plain text
    cfg.feedback_password = Some("correct horse".into());
    let server = start(cfg).await.unwrap();
    let (status, head, body) = http_get(server.addr(), "/feedback").await;
    assert_eq!(status, 401);
    assert!(head.to_lowercase().contains("www-authenticate: basic") && !body.contains("mesas"));
    let wrong = "Authorization: Basic ZGV2Ondyb25n\r\n";
    assert_eq!(http_get_with(server.addr(), "/feedback", wrong).await.0, 401);
    let right = "Authorization: Basic ZGV2OmNvcnJlY3QgaG9yc2U=\r\n";
    let (status, head, body) = http_get_with(server.addr(), "/feedback", right).await;
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("no-store"));
    assert!(body.contains("Mais &lt;b&gt;mesas&lt;/b&gt;, por favor!") && body.contains("Vera") && body.contains("Android"));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_deleted_by_its_player() {
    let dir = temp_file("delete-dir");
    let cfg = test_config(dir.join("data.json"));
    let server = start(cfg.clone()).await.unwrap();
    let addr = server.addr();
    let mut a = Client::login(addr, None, "Vera", "BR").await;
    let mut b = Client::login(addr, None, "Rui", "PT").await;
    a.send(&ClientMsg::SetLogin { user: "vera.lima".into(), pass: "correct horse".into() }).await;
    a.recv_until(|m| matches!(m, ServerMsg::LoginSet { .. })).await;
    a.send(&ClientMsg::CloudPut { base: 0, data: "s1.AAAA".into() }).await;
    a.recv_until(|m| matches!(m, ServerMsg::CloudSaved { .. })).await;
    b.send(&ClientMsg::AddFriend { name: "Vera".into() }).await;
    assert_eq!(friends_answer(&mut b).await.0.len(), 1);
    let save = dir.join("cloud").join(format!("{}.json", a.token));
    assert!(save.exists());

    // not in the middle of a match
    let cfg_room = escova_core::engine::MatchConfig { players: 2, target: 3, sevens: false, hand_size: 3 };
    a.send(&ClientMsg::CreateRoom { cfg: cfg_room }).await;
    a.room().await;
    a.send(&ClientMsg::RoomAddBot).await;
    a.send(&ClientMsg::RoomStart).await;
    a.match_start().await;
    a.send(&ClientMsg::DeleteAccount).await;
    a.expect_error(ErrorCode::Busy).await;
    a.send(&ClientMsg::Forfeit).await;
    match_over(&mut a).await;
    a.send(&ClientMsg::LeaveRoom).await;

    // then all of it goes: the account, its name and login, the save, and from friends' lists
    a.send(&ClientMsg::DeleteAccount).await;
    a.recv_until(|m| matches!(m, ServerMsg::AccountDeleted)).await;
    a.send(&ClientMsg::Friends).await;
    a.expect_error(ErrorCode::NotLogged).await;
    assert!(!save.exists());
    b.send(&ClientMsg::Friends).await;
    assert!(friends_answer(&mut b).await.0.is_empty());
    let mut c = Client::login(addr, None, "Vera", "BR").await;
    assert_eq!(c.me.name, "Vera", "the name is free again");
    c.send(&ClientMsg::Login { user: "vera.lima".into(), pass: "correct horse".into() }).await;
    c.expect_error(ErrorCode::BadLogin).await;
    server.shutdown().await.unwrap();
    let rows = stored(&cfg).await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(t, _)| *t != a.token));

    // the token opens a new account, not the old one
    let server = start(cfg).await.unwrap();
    let d = Client::login(server.addr(), Some(&a.token), "Vera2", "BR").await;
    assert_ne!(d.token, a.token);
    let (status, _, body) = http_get(server.addr(), "/delete-account").await;
    assert!(status == 200 && body.contains("Escova 15") && body.contains("mailto:"));
    server.shutdown().await.unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
