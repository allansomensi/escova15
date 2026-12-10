//! Escova 15: the card game of fifteen, played at a classic table. A journey through ten
//! venues, ranked online play, daily challenges and a collection of decks and tables.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod attention;
mod audio;
mod clipboard;
mod cloud;
mod data;
mod debug;
mod emoji;
mod fx;
mod gfx;
mod i18n;
mod net;
mod online;
mod overlays;
mod pace;
mod progress;
mod save;
mod scenes;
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
            sample_count: 4,
            window_resizable: true,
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

/// Input layers a scene may stack itself (a dialog with a confirmation on top); overlays go
/// above them.
const SCENE_LAYERS: usize = 4;

/// What the cloud save sync asks of the app: write the save, reload after the progress was
/// replaced, or ask which progress to keep. The choice waits for a settled menu (a scene
/// change would close it).
fn cloud_events(c: &mut Ctx, settled: bool) {
    let sync = &mut c.online.cloud;
    if std::mem::take(&mut sync.changed) {
        c.mark();
    }
    if std::mem::take(&mut c.online.cloud.adopted) {
        // a paused match belongs to the progress that was replaced
        c.drop_suspended();
        c.toast(i18n::tr("cloud_loaded"), ui::ToastKind::Good);
        c.go(scenes::Go::Home);
    }
    if settled
        && c.next.is_none()
        && let Some(remote) = c.online.cloud.conflict.take()
    {
        let o = overlays::Overlay::cloud_choice(remote, &c.save);
        c.push(o);
    }
}

#[macroquad::main(conf)]
async fn main() {
    // TLS for the online server (wss). `ring` keeps the Windows build free of a C/asm
    // toolchain; the server only needs classic key exchange.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    prevent_quit();
    let save = save::load();
    i18n::set_lang(save.settings.lang.unwrap_or_else(i18n::Lang::from_system));
    if save.settings.fullscreen {
        screen::set_fullscreen(true);
    }
    let mut c = Ctx::new(Gfx::new(Fonts::load()), save);
    c.fx.reduce_motion = c.save.settings.reduce_motion;
    c.g.contrast = c.save.settings.high_contrast;
    c.g.text_scale = crate::save::text_scale(c.save.settings.text_size);
    let mut dbg = debug::Debug::from_env(&mut c);
    let mut scene = Scene::Boot(Box::new(scenes::boot::Boot::new(&mut c)));
    let mut fade = Fade::new();
    loop {
        let dt = debug::frame_time().clamp(0.0, 0.05);
        c.now = progress::now();
        c.cards.poll(2);
        c.art.poll(6);
        c.audio.pump().await;
        c.g.shake = c.fx.shake_offset(c.g.t);
        c.g.begin_frame(dt);
        let s = c.g.s;
        c.ui.begin(s, dt);

        let busy = scene.online_busy() || c.overlays.iter().any(|o| o.online_busy());
        // progress from the cloud waits for the end of a match, of loading, of a transition
        c.online.cloud.hold = matches!(scene, Scene::Table(_) | Scene::Boot(_)) || fade.t.is_some();
        c.online.update(dt, &mut c.save, busy);
        if c.update.poll(&mut c.save.updates, c.now) {
            c.mark();
        }
        c.audio.music(scene.music());
        c.audio.ambience(scene.ambience());
        let (sfx, music) = (c.save.settings.sfx, c.save.settings.music);
        c.audio.update(dt, sfx, music);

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
            if o.update(&mut c) {
                keep.push(o);
            }
        }
        for _ in 0..n + base {
            c.ui.pop_layer();
        }
        keep.append(&mut c.overlays);
        c.overlays = keep;

        ui::widgets::draw_focus(&mut c);
        c.g.shake = Vec2::ZERO;
        c.fx.update(dt);
        c.fx.draw(&mut c.g, &mut c.art);
        c.fx.draw_flash(&mut c.g);
        ui::widgets::draw_toasts(&mut c);

        dbg.frame(&mut c, &mut scene);
        cloud_events(&mut c, matches!(scene, Scene::Home(_)) && fade.t.is_none());

        if fade.update(dt, c.next.is_some())
            && let Some(go) = c.next.take() {
                c.overlays.clear();
                c.fx.clear();
                scene = scenes::build(&mut c, go);
                dbg.entered(&mut c, &mut scene);
            }
        fade.draw(&mut c);

        c.flush_ui_sounds();
        c.ui.end();
        c.g.end_frame();
        dbg.capture();
        c.flush_save(dt);

        if is_key_pressed(KeyCode::F11) {
            c.save.settings.fullscreen = !c.save.settings.fullscreen;
            screen::set_fullscreen(c.save.settings.fullscreen);
            c.mark();
        }
        if dbg.done || c.quit || is_quit_requested() {
            c.save_now();
            break;
        }
        next_frame().await;
    }
}
