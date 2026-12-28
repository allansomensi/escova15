//! Escova 15: the card game of fifteen, played at a classic table. A journey through ten
//! venues, ranked online play, daily challenges and a collection of decks and tables.

//!
//! The game is this library: the desktop executable (`src/main.rs`) and the Android app
//! (`crates/android`) only start it, with [`run`].

#[cfg(target_os = "android")]
pub mod android;
mod a11y;
mod app;
mod assets;
mod attention;
mod audio;
mod backup;
mod clipboard;
mod clock;
mod cloud;
mod data;
mod debug;
mod desk;
mod emoji;
mod event;
mod fx;
mod gfx;
mod i18n;
#[cfg(not(target_os = "android"))]
mod instance;
mod net;
mod lan;
mod merge;
mod online;
mod overlays;
mod pace;
mod progress;
mod save;
mod scenes;
mod seal;
mod screen;
mod suspend;
mod touch;
mod tour;
mod ui;
mod update;

use macroquad::prelude::*;

use app::{Ctx, Fade};
use gfx::{Fonts, Gfx};
use scenes::Scene;

fn conf() -> macroquad::conf::Conf {
    let (w, h) = debug::window_size().unwrap_or((1600, 900));
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Escova 15".into(),
            window_width: w,
            window_height: h,
            high_dpi: true,
            // smoothed edges, unless the player turned them off (a phone's GPU then shades
            // a quarter of the samples)
            sample_count: if save::antialias_at_start() { 4 } else { 1 },
            window_resizable: true,
            // a phone's screen, all of it (the system's bars hidden)
            fullscreen: cfg!(target_os = "android"),
            icon: assets::window_icon(),
            ..Default::default()
        },
        // Every batch slot keeps a buffer this size, and a frame keeps over a hundred slots
        // (one per material or texture change). Our shapes are quads, so a whole frame is
        // 1–5 thousand vertices: the default 10 000 per slot held ~60 MB for nothing.
        draw_call_vertex_capacity: 4000,
        draw_call_index_capacity: 6000,
        ..Default::default()
    }
}

/// Seconds a phone's app stays connected off the screen (a quick look at another app keeps
/// it), unless a match or a search is on.
const ASLEEP_AFTER: f64 = 120.0;

/// Input layers a scene may stack itself (a dialog with a confirmation on top); overlays go
/// above them.
const SCENE_LAYERS: usize = 4;

/// Invitations to play: the one this player holds is shown on the menus and turned down
/// anywhere else (a match, the first steps), and those that ended are told.
fn invite_events(c: &mut Ctx, on_menu: bool, settled: bool) {
    while let Some((name, why, mine)) = c.online.invite_ends.pop_front() {
        if let Some(text) = online::invite_end_text(&name, why, mine) {
            c.toast(text, ui::ToastKind::Info);
        }
    }
    let Some(inv) = &c.online.invite_in else { return };
    if inv.accepted {
        return;
    }
    let shown = c.overlays.iter().any(|o| matches!(o, overlays::Overlay::Invite(v) if v.is_got()));
    // looking for a match, or in a room: the server turns invitations away by itself
    if !on_menu {
        c.online.invite_answer(false);
    } else if !shown && settled && c.next.is_none() {
        c.sfx(escova_sound::Sfx::MatchFound);
        c.push(overlays::Overlay::Invite(Box::new(overlays::InviteView::got())));
    }
}

/// What the cloud save sync asks of the app: write the save, keep a backup of the progress
/// it replaced or merged and say so, and remind a guest to give the account a password.
fn cloud_events(c: &mut Ctx, on_menu: bool, settled: bool) {
    let sync = &mut c.online.cloud;
    if std::mem::take(&mut sync.changed) {
        c.mark();
    }
    if let Some(news) = c.online.cloud.news.take() {
        // what this device had is kept first (the new progress reaches the disk after)
        let why = if news.replaced { backup::Why::Replaced } else { backup::Why::Merged };
        backup::keep(&news.before, why);
        c.save_now();
        // a paused match belongs to the progress that was replaced; after a merge it stays,
        // unless the Cup or Arena it is part of moved on elsewhere
        let paused = suspend::paused_mode();
        let tour_moved = paused.is_some_and(|m| m.tournament())
            && (serde_json::to_value(&news.before.tour.cup).ok() != serde_json::to_value(&c.save.tour.cup).ok()
                || serde_json::to_value(&news.before.tour.arena).ok() != serde_json::to_value(&c.save.tour.arena).ok());
        if news.replaced || tour_moved {
            c.drop_suspended();
        }
        let t = c.now;
        c.save.refresh_daily(t);
        for it in c.save.check_unlocks() {
            c.toast(i18n::trf("unlocked_item", &[&it.name()]), ui::ToastKind::Reward);
        }
        c.mark();
        if news.replaced {
            c.toast(i18n::tr("cloud_loaded"), ui::ToastKind::Good);
        } else if cloud::Summary::of(&news.before) != cloud::Summary::of(&c.save) {
            c.toast(i18n::tr("cloud_merged"), ui::ToastKind::Good);
        }
        if c.save.coins < 0 && c.save.coins < news.before.coins {
            // (the same coins spent on two devices: a debt the next winnings pay back)
            c.toast(i18n::trf("cloud_debt", &[&ui::widgets::fmt_num(-c.save.coins)]), ui::ToastKind::Bad);
        }
        // the screens are built again when the progress is another one (or lost its paused
        // match); a merge only adds to what they show
        if news.replaced || (tour_moved && on_menu) {
            c.go(scenes::Go::Home);
        }
    }
    if std::mem::take(&mut c.online.cloud.store_now) {
        c.save_now();
    }
    overlays::account_events(c, on_menu && settled);
    overlays::feedback_events(c);
}

/// Starts the game: opens the window (or takes the phone's screen) and runs until the player
/// quits.
pub fn run() {
    // one copy of the game at a time (Android keeps one by itself)
    #[cfg(not(target_os = "android"))]
    if !instance::claim() {
        instance::show_other();
        return;
    }
    macroquad::Window::from_config(conf(), game());
}

async fn game() {
    // Android: the first finger is the mouse (vendor/miniquad does that); macroquad's own
    // emulation would press the button for every finger.
    #[cfg(target_os = "android")]
    simulate_mouse_with_touch(false);
    // TLS for the online server (wss). `ring` keeps the Windows build free of a C/asm
    // toolchain; the server only needs classic key exchange.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    prevent_quit();
    let save = save::load();
    i18n::set_lang(save.settings.lang.unwrap_or_else(i18n::Lang::from_system));
    if save.settings.fullscreen && !cfg!(target_os = "android") {
        screen::set_fullscreen(true);
    }
    let mut c = Ctx::new(Gfx::new(Fonts::load()), save);
    c.fx.reduce_motion = c.save.settings.reduce_motion;
    c.g.contrast = c.save.settings.high_contrast;
    c.g.text_scale = crate::save::text_scale(c.save.settings.text_size);
    let mut dbg = debug::Debug::from_env(&mut c);
    let mut scene = Scene::Boot(Box::new(scenes::boot::Boot::new(&mut c)));
    let mut fade = Fade::new();
    let mut keyboard = touch::Keyboard::default();
    let mut off_screen_since: Option<std::time::Instant> = None;
    // seconds since the player last touched, moved the pointer or pressed a key
    let mut still = 0.0f32;
    // a computer's window minimized or behind another (see `pace::Away`)
    let mut away = pace::Away::default();
    // closing, once the account has the progress made here (or a few seconds have passed)
    let mut closing: Option<std::time::Instant> = None;
    // whether the phone's screen is kept on (it is when the game starts)
    #[cfg(target_os = "android")]
    let mut screen_kept = true;
    loop {
        let dt = debug::frame_time().clamp(0.0, 0.05);
        // a phone's app off the screen: no sound, few frames, and out of the server after a
        // while (the game seems online no longer than it is played)
        let hidden = touch::off_screen();
        c.online.hidden = hidden;
        if hidden {
            if off_screen_since.is_none() {
                // the system may end a background app at any moment: what was just won is
                // written now, not after the usual short wait, and sent to the account
                c.save_now();
                c.online.cloud_flush(&mut c.save);
            }
            let since = *off_screen_since.get_or_insert_with(std::time::Instant::now);
            c.online.asleep = since.elapsed().as_secs_f64() > ASLEEP_AFTER;
            // few frames: fewer still once the game has been away a while
            std::thread::sleep(std::time::Duration::from_millis(if c.online.asleep { 400 } else { 60 }));
        } else {
            // back on the screen after a while: another device may have played meanwhile
            if off_screen_since.take().is_some_and(|t| t.elapsed().as_secs_f64() > 60.0) {
                c.online.cloud_wake(&c.save);
            }
            c.online.asleep = false;
        }
        c.now = progress::now();
        dbg.start();
        c.cards.poll(2);
        dbg.lap("cards");
        c.art.poll(6);
        dbg.lap("art");
        c.audio.pump().await;
        dbg.lap("audio");
        c.g.shake = c.fx.shake_offset(c.g.t);
        // the on-screen keyboard: up while a field has the focus, and the interface slid up to
        // keep that field above it
        if keyboard.update(c.ui.focus_id(), c.ui.field_tapped) {
            c.ui.focus(0);
        }
        let covers = keyboard.covers() / (c.g.s * c.g.dpi).max(0.01);
        let lift = match c.ui.field_rect {
            Some(r) if covers > 0.0 => (r.y + r.h + 24.0 - (c.g.h - covers)).clamp(0.0, covers),
            _ => 0.0,
        };
        // a finger on the screen holds the view where it is: the button it pressed (which
        // put the keyboard away) must still be under it when it lifts
        let held = is_mouse_button_down(MouseButton::Left) || is_mouse_button_released(MouseButton::Left);
        if !held {
            c.ui.lift = ui::anim::approach(c.ui.lift, lift, 16.0, dt);
            if (c.ui.lift - lift).abs() < 0.5 {
                c.ui.lift = lift;
            }
        }
        c.g.lift = c.ui.lift;
        c.g.begin_frame(dt);
        let s = c.g.s;
        c.ui.finger = if touch::on() { touch::finger_units(s, c.g.dpi) } else { 0.0 };
        c.ui.begin(s, dt);

        let busy = scene.online_busy() || c.overlays.iter().any(|o| o.online_busy()) || matches!(&scene, Scene::Table(t) if t.counts_online(&c));
        // progress from the cloud waits for the end of a match, of loading, of a transition
        c.online.cloud.hold = matches!(scene, Scene::Table(_) | Scene::Boot(_)) || fade.t.is_some();
        c.online.update(dt, &mut c.save, busy);
        if let Some(lost) = lan::update(&mut c, dt, matches!(scene, Scene::Table(_))) {
            c.toast(i18n::tr(lost), ui::ToastKind::Bad);
        }
        if c.update.poll(&mut c.save.updates, c.now) {
            c.mark();
        }
        c.audio.music(scene.music());
        c.audio.ambience(scene.ambience());
        let st = &c.save.settings;
        let (sfx, music, amb) = if hidden { (0.0, 0.0, 0.0) } else { (st.sfx, st.music, st.ambience) };
        c.audio.update(dt, sfx, music, amb);

        dbg.lap("online");
        clear_background(Color::new(0.07, 0.055, 0.045, 1.0));
        // the transition blocks input underneath it
        if fade.t.is_some() {
            for _ in 0..c.overlays.len() + SCENE_LAYERS + 2 {
                c.ui.push_layer();
            }
            for _ in 0..c.overlays.len() + SCENE_LAYERS + 2 {
                c.ui.pop_layer();
            }
        }
        let open_before = c.overlays.len();
        scene.update(&mut c);
        dbg.lap("scene");
        // the key that opened a dialog is not also its first input (Esc on the menu asks to
        // quit: the same Esc must not answer "cancel" before the dialog is even seen)
        if c.overlays.len() > open_before {
            c.ui.inp.keys.clear();
            c.ui.inp.right_pressed = false;
        }

        // overlays: each one is a modal layer above the previous
        let list = std::mem::take(&mut c.overlays);
        let n = list.len();
        // above the scene's own dialogs (the match's pause menu), which would otherwise share
        // the overlay's layer and take clicks through it
        let base = if n > 0 { SCENE_LAYERS } else { 0 };
        for _ in 0..base {
            c.ui.push_layer();
        }
        let mut keep = Vec::with_capacity(n);
        for mut o in list {
            c.ui.push_layer();
            c.ui.next_zoom = 1.0;
            if o.update(&mut c) {
                keep.push(o);
            }
        }
        for _ in 0..n + base {
            c.ui.pop_layer();
        }
        keep.append(&mut c.overlays);
        c.overlays = keep;
        dbg.lap("overlays");
        // back from a match at a private table (online or on the local network): the
        // players still seated are in the room again
        if c.online.room.is_some()
            && !c.online.in_match
            && matches!(scene, Scene::Home(_))
            && fade.t.is_none()
            && c.next.is_none()
            && !c.overlays.iter().any(|o| matches!(o, overlays::Overlay::Room(_)))
        {
            let v = overlays::RoomView::new(&mut c);
            c.push(overlays::Overlay::Room(Box::new(v)));
        }

        // the graphics setting: how finely things are drawn, and how many frames a second.
        // Medium (a phone's default) drops to 30 when nothing is moving and nobody touches
        // the screen: most of a frame's cost is shading every pixel again, and a phone
        // that redraws a still table at 120 Hz only gets warm
        let q = save::graphics(&c.save.settings);
        c.g.quality = q;
        c.fx.detail = q;
        let inp = &c.ui.inp;
        let touched = inp.down || inp.pressed || inp.released || inp.wheel != 0.0 || !inp.keys.is_empty() || !inp.text.is_empty() || inp.mouse != inp.prev_mouse;
        still = if touched { 0.0 } else { still + dt };
        let calm = still > 3.0 && fade.t.is_none() && c.next.is_none() && c.fx.parts.is_empty() && c.fx.flyers.is_empty() && scene.calm();
        // the screen stays on while someone plays (a rival's turn is no reason to dim it),
        // and goes dark as usual on a phone left alone for minutes
        #[cfg(target_os = "android")]
        {
            let keep = still < 180.0 || c.online.in_match;
            if keep != screen_kept {
                screen_kept = keep;
                android::keep_screen_on(keep);
            }
        }
        // Low keeps the scenery still (see `Fx::still`), so a calm screen there has nothing
        // to animate: a few frames a second answer a touch at once and cost next to nothing
        let cap = match q {
            0 if calm => 15,
            0 => 30,
            1 if calm => 30,
            1 | 2 => 60,
            _ => 0,
        };
        // a window out of sight, or behind the one the player is using: few frames
        let cap = match (away.update(), calm) {
            (false, _) => cap,
            (true, true) => 10,
            (true, false) => if cap == 0 { 30 } else { cap.min(30) },
        };
        pace::set_cap(cap);

        ui::widgets::draw_focus(&mut c);
        c.g.shake = Vec2::ZERO;
        c.fx.update(dt);
        c.fx.draw(&mut c.g, &mut c.art);
        c.fx.draw_flash(&mut c.g);
        ui::widgets::draw_toasts(&mut c);

        dbg.frame(&mut c, &mut scene);
        let calm_menu = fade.t.is_none() && c.next.is_none() && c.overlays.is_empty();
        cloud_events(&mut c, matches!(scene, Scene::Home(_)), calm_menu);
        invite_events(&mut c, matches!(scene, Scene::Home(_)), fade.t.is_none());

        if fade.update(dt, c.next.is_some())
            && let Some(go) = c.next.take() {
                dbg.lap("effects");
                c.overlays.clear();
                c.fx.clear();
                scene = scenes::build(&mut c, go);
                dbg.lap("new scene");
                dbg.entered(&mut c, &mut scene);
            }
        fade.draw(&mut c);

        c.flush_ui_sounds();
        let (nodes, said) = a11y::end(dt, c.ui.reading_layer());
        if let Some(n) = nodes {
            let list = a11y::encode(&n, c.g.dpi);
            #[cfg(target_os = "android")]
            android::a11y_nodes(&list);
            #[cfg(not(target_os = "android"))]
            println!("a11y nodes:\n{list}");
        }
        for t in said {
            #[cfg(target_os = "android")]
            android::a11y_say(&t);
            #[cfg(not(target_os = "android"))]
            println!("a11y says: {t}");
        }
        c.ui.end();
        dbg.lap("end");
        c.g.end_frame();
        dbg.lap("drawing");
        dbg.capture();
        c.flush_save(dt);
        dbg.lap("save");

        if is_key_pressed(KeyCode::F11) && !cfg!(target_os = "android") {
            c.save.settings.fullscreen = !c.save.settings.fullscreen;
            screen::set_fullscreen(c.save.settings.fullscreen);
            c.mark();
        }
        let mut leave = closing.is_none() && (dbg.done || c.quit || is_quit_requested());
        if leave && !dbg.done && c.online.cloud_flush(&mut c.save) {
            // progress the account does not have yet goes up before the game closes (it is
            // on the disk either way, and goes up at the next start otherwise)
            closing = Some(std::time::Instant::now());
            c.toast(i18n::tr("cloud_closing"), ui::ToastKind::Info);
            leave = false;
        }
        if closing.is_some_and(|t| !c.online.cloud.busy() || t.elapsed().as_secs_f32() > 3.0) {
            leave = true;
        }
        if leave {
            c.save_now();
            // Android: the activity ends, and its end ends this loop and the process (a loop
            // that ended first would leave the game in the recent apps)
            #[cfg(target_os = "android")]
            if c.quit {
                c.quit = false;
                closing = None;
                android::quit();
                next_frame().await;
                continue;
            }
            break;
        }
        next_frame().await;
    }
}
