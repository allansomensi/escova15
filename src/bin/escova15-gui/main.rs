//! Escova 15 — versão gráfica completa.
#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod app;
mod audio;
mod avatars;
mod content;
mod fx;
mod gfx;
mod i18n;
mod net;
mod online;
mod save;
mod screens;
mod table;
mod widgets;

use macroquad::prelude::*;

const NAP_IMAGES: [&[u8]; 40] = include!("nap_images.rs");
const ESP_IMAGES: [&[u8]; 40] = include!("esp_images.rs");
const NAP_BACK: &[u8] = include_bytes!("../../../assets/napoletane/retro.jpg");
const ESP_BACK: &[u8] = include_bytes!("../../../assets/espanhol/verso.jpg");

fn load_jpeg(bytes: &[u8]) -> Texture2D {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).expect("imagem de carta").to_rgba8();
    let t = Texture2D::from_rgba8(img.width() as u16, img.height() as u16, img.as_raw());
    t.set_filter(FilterMode::Linear);
    t
}

fn conf() -> Conf {
    let sf = save::load();
    Conf {
        window_title: "Escova 15".to_string(),
        window_width: 1600,
        window_height: 900,
        high_dpi: sf.settings.quality >= save::Quality::Alta,
        sample_count: sf.settings.quality.msaa(),
        fullscreen: sf.settings.fullscreen,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let sf = save::load();
    let sans = load_ttf_font_from_bytes(include_bytes!("../../../assets/DejaVuSans.ttf")).unwrap();
    let bold = load_ttf_font_from_bytes(include_bytes!("../../../assets/DejaVuSans-Bold.ttf")).unwrap();
    let serif = load_ttf_font_from_bytes(include_bytes!("../../../assets/DejaVuSerif-Bold.ttf")).unwrap();
    // tela de carregamento
    clear_background(Color::new(0.03, 0.04, 0.04, 1.0));
    draw_text_ex("ESCOVA 15", screen_width() / 2.0 - 150.0, screen_height() / 2.0, TextParams { font: Some(&serif), font_size: 60, color: Color::new(0.98, 0.8, 0.32, 1.0), ..Default::default() });
    next_frame().await;
    let cards = [NAP_IMAGES.iter().map(|b| load_jpeg(b)).collect(), ESP_IMAGES.iter().map(|b| load_jpeg(b)).collect()];
    let backs = [load_jpeg(NAP_BACK), load_jpeg(ESP_BACK)];
    let g = gfx::Gfx::new(sans, bold, serif, cards, backs, sf.settings.quality);
    let audio_on = std::env::var_os("ESCOVA_NOAUDIO").is_none();
    let audio = audio::Audio::load(audio_on).await;
    let mut app = app::App::new(g, audio, sf);
    prevent_quit();
    loop {
        app.frame();
        if is_quit_requested() || app.quit {
            app.save_now();
            break;
        }
        next_frame().await;
    }
}
