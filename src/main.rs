#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod draw;
mod game;
mod records;
mod settings;

use eframe::egui;
use game::LEVELS;

fn main() -> eframe::Result<()> {
    let icon: egui::IconData =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png"))
            .expect("failed to read the icon");

    // Reads minesweeper.ini, or creates it with defaults on the first run.
    let (settings, settings_path) = settings::load();

    let mut viewport: egui::ViewportBuilder = egui::ViewportBuilder::default()
        .with_inner_size(app::window_size_for(LEVELS[settings.level]))
        .with_resizable(false)
        .with_maximize_button(false)
        .with_title(app::window_title(settings.level))
        .with_icon(icon);
    if let Some((x, y)) = settings.window_pos {
        viewport = viewport.with_position(egui::pos2(x as f32, y as f32));
    }

    let options: eframe::NativeOptions = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Сапер",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::ThemePreference::System);
            Ok(Box::new(app::App::new(settings, settings_path)))
        }),
    )
}
