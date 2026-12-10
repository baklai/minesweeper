//! The egui application: menu, header, board and input handling.

use crate::audio::{Sfx, Sounds};
use crate::draw::{Face, Palette, draw_cell, draw_counter, draw_face};
use crate::game::{GameStatus, LEVELS, Level, Minesweeper};
use crate::records::{self, Records, Stats};
use crate::settings::{self, Settings};
use eframe::egui;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CELL_GAP: f32 = 1.0;
const HEADER_H: f32 = 44.0;
const WINDOW_EXTRA: egui::Vec2 = egui::vec2(16.0, 112.0);

fn cell_size_for(width: usize) -> f32 {
    if width >= 30 {
        26.0
    } else if width >= 16 {
        30.0
    } else {
        38.0
    }
}

pub fn window_size_for(level: Level) -> egui::Vec2 {
    let step: f32 = cell_size_for(level.width) + CELL_GAP;
    egui::vec2(
        level.width as f32 * step + CELL_GAP,
        level.height as f32 * step + CELL_GAP,
    ) + WINDOW_EXTRA
}

/// Window title: the app name followed by the selected level.
pub fn window_title(level_index: usize) -> String {
    let level: Level = LEVELS[level_index.min(LEVELS.len() - 1)];
    format!("Сапер | {}", level.name)
}

/// The game is lost when the timer reaches this value (the counter has three digits).
const MAX_TIME: Duration = Duration::from_secs(999);

pub struct App {
    game: Minesweeper,
    level_index: usize,
    started: Option<Instant>,
    elapsed: Duration,
    best: Records,
    stats: [Stats; 3],
    show_stats: bool,
    show_about: bool,
    message: String,
    timed_out: bool,
    resize_window: bool,
    field_pressed: bool,
    sounds: Sounds,
    settings_path: Option<PathBuf>,
    window_pos: Option<(i32, i32)>,
}

impl App {
    pub fn new(settings: Settings, settings_path: Option<PathBuf>) -> Self {
        let level_index: usize = settings.level.min(LEVELS.len() - 1);
        let mut sounds: Sounds = Sounds::new();
        sounds.enabled = settings.sound;
        Self {
            game: Minesweeper::new(LEVELS[level_index]),
            level_index,
            started: None,
            elapsed: Duration::ZERO,
            best: settings.records,
            stats: settings.stats,
            show_stats: false,
            show_about: false,
            message: String::new(),
            timed_out: false,
            resize_window: true,
            field_pressed: false,
            sounds,
            settings_path,
            window_pos: settings.window_pos,
        }
    }

    fn settings(&self) -> Settings {
        Settings {
            level: self.level_index,
            sound: self.sounds.enabled,
            window_pos: self.window_pos,
            records: self.best,
            stats: self.stats,
        }
    }

    /// Best effort: a failed write must never interrupt the game.
    fn save_settings(&self) {
        if let Some(path) = &self.settings_path {
            settings::save_to(path, &self.settings());
        }
    }

    fn new_game(&mut self) {
        self.game.reset(LEVELS[self.level_index]);
        self.started = None;
        self.elapsed = Duration::ZERO;
        self.message.clear();
        self.timed_out = false;
    }

    /// Loses the game once the timer hits `MAX_TIME`.
    fn check_timeout(&mut self) {
        if let Some(start) = self.started
            && start.elapsed() >= MAX_TIME
        {
            let before: GameStatus = self.game.status;
            if self.game.time_out() {
                self.timed_out = true;
                self.settle(before, 0);
            }
        }
    }

    fn act(&mut self, x: usize, y: usize, chord: bool) {
        let before: GameStatus = self.game.status;
        let opened: usize = if chord {
            self.game.chord(x, y)
        } else {
            self.game.reveal(x, y)
        };
        if self.game.status == GameStatus::Playing && self.started.is_none() {
            self.started = Some(Instant::now());
        }
        self.settle(before, opened);
    }

    /// Stops the clock, records the result and plays sounds after the game state changed.
    fn settle(&mut self, before: GameStatus, opened: usize) {
        if let Some(start) = self.started
            && matches!(self.game.status, GameStatus::Won | GameStatus::Lost)
        {
            self.elapsed = start.elapsed().min(MAX_TIME);
            self.started = None;
        }
        if self.game.status != before
            && matches!(self.game.status, GameStatus::Won | GameStatus::Lost)
        {
            let won: bool = self.game.status == GameStatus::Won;
            if won {
                records::update(&mut self.best, self.level_index, self.elapsed);
            }
            records::record_game(&mut self.stats, self.level_index, won, self.elapsed);
            self.save_settings();
        }
        if self.game.status == GameStatus::Won {
            self.message = "Перемога!".to_owned();
        } else if self.game.status == GameStatus::Lost {
            self.message = if self.timed_out {
                "Час вийшов! Гра закінчена".to_owned()
            } else {
                "Міна! Гра закінчена".to_owned()
            };
        } else if opened > 0 {
            self.message.clear();
        }

        match self.game.status {
            GameStatus::Won if before != GameStatus::Won => self.sounds.play(Sfx::Win),
            GameStatus::Lost if before != GameStatus::Lost => self.sounds.play(Sfx::Explosion),
            GameStatus::Playing if opened > 0 => self.sounds.play(Sfx::Reveal),
            _ => {}
        }
    }

    fn flag(&mut self, x: usize, y: usize) {
        if self.game.toggle_flag(x, y) {
            self.sounds.play(Sfx::Flag);
        }
    }

    /// Modal window with the results of every level.
    fn stats_modal(&mut self, ctx: &egui::Context) {
        if !self.show_stats {
            return;
        }
        let (stats, best, current_level) = (self.stats, self.best, self.level_index);
        let response = egui::Modal::new(egui::Id::unique("stats_modal")).show(ctx, |ui| {
            ui.set_width(320.0);
            let (accent, gold) = stats_colors(ui.visuals().dark_mode);

            ui.label(egui::RichText::new("Статистика").heading().strong());
            ui.add_space(6.0);

            // Scrolls only when the window is too low for all three cards.
            let max_height: f32 = (ui.ctx().content_rect().height() - 110.0).max(120.0);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, level) in LEVELS.iter().enumerate() {
                        stats_card(
                            ui,
                            level.name,
                            stats[i],
                            best[i],
                            i == current_level,
                            (accent, gold),
                        );
                        ui.add_space(6.0);
                    }
                });

            ui.add_space(2.0);
            if ui
                .add_sized([ui.available_width(), 28.0], egui::Button::new("Закрити"))
                .clicked()
            {
                ui.close();
            }
        });
        if response.should_close() {
            self.show_stats = false;
        }
    }

    /// Modal window with information about the program.
    fn about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let response = egui::Modal::new(egui::Id::unique("about_modal")).show(ctx, |ui| {
            ui.set_width(320.0);
            let dark: bool = ui.visuals().dark_mode;
            let (accent, _) = stats_colors(dark);
            let pal: Palette = Palette::new(dark);

            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                draw_face(&ui.painter_at(rect), rect, Face::Smile, false, &pal);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Сапер").heading().strong());
                    ui.label(
                        egui::RichText::new(format!("Версія {}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .weak(),
                    );
                });
            });
            ui.add_space(6.0);
            ui.label("Класична логічна гра: відкрийте всі клітинки, не підірвавшись на мінах.");
            ui.add_space(8.0);

            info_card(ui, "Керування", |ui| {
                egui::Grid::new("about_controls")
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (key, action) in CONTROLS {
                            ui.label(egui::RichText::new(key).monospace().strong().color(accent));
                            ui.label(action);
                            ui.end_row();
                        }
                    });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Якщо навколо цифри стільки ж прапорців, скільки вона показує, \
                         клік по ній відкриє решту сусідніх клітинок. \
                         Перший хід завжди безпечний.",
                    )
                    .small()
                    .weak(),
                );
            });
            ui.add_space(8.0);

            if ui
                .add_sized([ui.available_width(), 28.0], egui::Button::new("Закрити"))
                .clicked()
            {
                ui.close();
            }
        });
        if response.should_close() {
            self.show_about = false;
        }
    }

    fn current_elapsed(&self) -> Duration {
        match self.started {
            Some(start) => start.elapsed(),
            None => self.elapsed,
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let pal: Palette = Palette::new(ui.visuals().dark_mode);

        self.check_timeout();
        if self.started.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if ui.input(|i| i.key_pressed(egui::Key::F2)) {
            self.new_game();
        }
        // Remember where the window is; it is written to the ini on exit.
        let outer: Option<egui::Rect> = ui.ctx().input(|i| {
            let vp = i.viewport();
            if vp.minimized == Some(true) {
                None
            } else {
                vp.outer_rect
            }
        });
        if let Some(rect) = outer
            && let Some(pos) =
                settings::valid_position((rect.min.x.round() as i32, rect.min.y.round() as i32))
        {
            self.window_pos = Some(pos);
        }
        if self.resize_window {
            self.resize_window = false;
            let size: egui::Vec2 = window_size_for(LEVELS[self.level_index]);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(window_title(self.level_index)));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("Гра", |ui| {
                    if ui.button("Нова гра  (F2)").clicked() {
                        self.new_game();
                        ui.close();
                    }
                    ui.separator();
                    for (i, level) in LEVELS.iter().enumerate() {
                        if ui
                            .radio_value(&mut self.level_index, i, level.name)
                            .clicked()
                        {
                            self.new_game();
                            self.resize_window = true;
                            self.save_settings();
                            ui.close();
                        }
                    }
                    ui.separator();
                    let record: &str = "Статистика";
                    if ui.button(record).clicked() {
                        self.show_stats = true;
                        ui.close();
                    }
                    ui.separator();
                    if ui.checkbox(&mut self.sounds.enabled, "Звук").changed() {
                        self.save_settings();
                    }
                    ui.separator();
                    if ui.button("Вихід").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                if ui.button("Довідка").clicked() {
                    self.show_about = true;
                }
            });

            ui.separator();

            ui.add_space(2.0);

            let cell_size: f32 = cell_size_for(self.game.width);
            let gap: f32 = CELL_GAP;
            let step: f32 = cell_size + gap;
            let (w, h) = (self.game.width, self.game.height);
            let total: egui::Vec2 = egui::vec2(w as f32 * step + gap, h as f32 * step + gap);

            egui::ScrollArea::both().show(ui, |ui| {
                let side: f32 = ((ui.available_width() - total.x) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        let (hrect, _) = ui.allocate_exact_size(
                            egui::vec2(total.x, HEADER_H),
                            egui::Sense::hover(),
                        );

                        let hp: egui::Painter = ui.painter_at(hrect);

                        ui.separator();

                        let counter_size: egui::Vec2 = egui::vec2(66.0, 36.0);
                        let left: egui::Rect = egui::Rect::from_min_size(
                            egui::pos2(hrect.left() + 8.0, hrect.center().y - counter_size.y / 2.0),
                            counter_size,
                        );
                        let right: egui::Rect = egui::Rect::from_min_size(
                            egui::pos2(hrect.right() - 8.0 - counter_size.x, left.top()),
                            counter_size,
                        );

                        draw_counter(&hp, left, self.game.mines_left() as i32, &pal);
                        draw_counter(
                            &hp,
                            right,
                            self.current_elapsed().as_secs().min(999) as i32,
                            &pal,
                        );

                        let face_rect: egui::Rect =
                            egui::Rect::from_center_size(hrect.center(), egui::vec2(38.0, 38.0));
                        let face_resp: egui::Response = ui.interact(
                            face_rect,
                            ui.make_persistent_id("face_button"),
                            egui::Sense::click(),
                        );
                        let face: Face = match self.game.status {
                            GameStatus::Lost => Face::Dead,
                            GameStatus::Won => Face::Cool,
                            _ if self.field_pressed => Face::Surprised,
                            _ => Face::Smile,
                        };

                        draw_face(
                            &hp,
                            face_rect,
                            face,
                            face_resp.is_pointer_button_down_on(),
                            &pal,
                        );

                        if face_resp.clicked() {
                            self.new_game();
                        }

                        ui.add_space(2.0);

                        let (rect, response) = ui.allocate_exact_size(total, egui::Sense::click());
                        self.field_pressed =
                            response.is_pointer_button_down_on() && self.game.active();
                        let painter: egui::Painter = ui.painter_at(rect);
                        painter.rect_filled(rect, 0.0, pal.grid);

                        let origin: egui::Pos2 = rect.min + egui::vec2(gap, gap);
                        for y in 0..h {
                            for x in 0..w {
                                let min: egui::Pos2 =
                                    origin + egui::vec2(x as f32 * step, y as f32 * step);
                                let cell_rect: egui::Rect = egui::Rect::from_min_size(
                                    min,
                                    egui::vec2(cell_size, cell_size),
                                );
                                draw_cell(&painter, cell_rect, self.game.view(y * w + x), &pal);
                            }
                        }

                        let primary: bool = response.clicked();
                        let secondary: bool = response.secondary_clicked();
                        let middle: bool = response.middle_clicked();
                        if (primary || secondary || middle)
                            && let Some(pos) = response.interact_pointer_pos()
                        {
                            let rel: egui::Vec2 = pos - origin;
                            if rel.x >= 0.0 && rel.y >= 0.0 {
                                let x: usize = (rel.x / step) as usize;
                                let y: usize = (rel.y / step) as usize;
                                if x < w && y < h {
                                    if secondary {
                                        self.flag(x, y);
                                    } else if middle {
                                        self.act(x, y, true);
                                    } else {
                                        let value: u8 = self.game.view(y * w + x);
                                        self.act(x, y, (1..=8).contains(&value));
                                    }
                                }
                            }
                        }
                    });
                });
            });
        });

        self.stats_modal(ui.ctx());
        self.about_modal(ui.ctx());
    }
}

/// Mouse and keyboard controls shown in the about window.
const CONTROLS: [(&str, &str); 4] = [
    ("ЛКМ", "відкрити клітинку"),
    ("ПКМ", "поставити / зняти прапорець"),
    ("СКМ", "відкрити сусідів цифри"),
    ("F2", "нова гра"),
];

/// A titled rounded box used by the about window.
fn info_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(8)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(title).strong());
            ui.add_space(4.0);
            add_contents(ui);
        });
}

/// Accent (wins) and gold (records) colours that stay readable in both themes.
fn stats_colors(dark: bool) -> (egui::Color32, egui::Color32) {
    if dark {
        (
            egui::Color32::from_rgb(70, 170, 105),
            egui::Color32::from_rgb(240, 190, 70),
        )
    } else {
        (
            egui::Color32::from_rgb(30, 140, 80),
            egui::Color32::from_rgb(176, 120, 0),
        )
    }
}

/// One level: name, four key numbers and a win-rate bar.
fn stats_card(
    ui: &mut egui::Ui,
    name: &str,
    stats: Stats,
    best: Option<Duration>,
    current: bool,
    (accent, gold): (egui::Color32, egui::Color32),
) {
    let stroke: egui::Stroke = if current {
        egui::Stroke::new(1.5, accent)
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(stroke)
        .corner_radius(8)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Level name, board size and a badge for the current level.
            ui.horizontal(|ui| {
                let (title, size) = name.split_once(' ').unwrap_or((name, ""));
                ui.label(egui::RichText::new(title).strong().size(15.0));
                ui.label(egui::RichText::new(size).small().weak());
                if current {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(accent)
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(7, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("поточний")
                                        .small()
                                        .color(egui::Color32::WHITE),
                                );
                            });
                    });
                }
            });
            ui.add_space(6.0);

            ui.columns(4, |cols| {
                stat_tile(&mut cols[0], stats.played().to_string(), "ігор", None);
                stat_tile(&mut cols[1], stats.won.to_string(), "перемог", None);
                stat_tile(&mut cols[2], fmt_time(best), "рекорд", best.map(|_| gold));
                stat_tile(
                    &mut cols[3],
                    fmt_time(stats.average_win_time()),
                    "середній",
                    None,
                );
            });
            ui.add_space(6.0);

            match stats.win_percent() {
                Some(p) => {
                    ui.horizontal(|ui| {
                        let bar_width: f32 = (ui.available_width() - 92.0).max(40.0);
                        win_bar(ui, bar_width, p as f32 / 100.0, accent);
                        ui.label(egui::RichText::new(format!("{p}% перемог")).small());
                    });
                }
                None => {
                    ui.label(
                        egui::RichText::new("Ще немає завершених ігор")
                            .small()
                            .weak(),
                    );
                }
            }
        });
}

/// Thin rounded bar: a grey track with a coloured fill for `fraction` of it.
fn win_bar(ui: &mut egui::Ui, width: f32, fraction: f32, fill: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::hover());
    let radius: egui::CornerRadius = egui::CornerRadius::same(4);
    let painter: egui::Painter = ui.painter_at(rect);
    painter.rect_filled(rect, radius, ui.visuals().widgets.inactive.bg_fill);
    if fraction > 0.0 {
        let filled: egui::Rect = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(
                (rect.width() * fraction.clamp(0.0, 1.0)).max(8.0),
                rect.height(),
            ),
        );
        painter.rect_filled(filled, radius, fill);
    }
}

/// A big number with a small caption underneath.
fn stat_tile(ui: &mut egui::Ui, value: String, caption: &str, color: Option<egui::Color32>) {
    ui.vertical_centered(|ui| {
        let mut text: egui::RichText = egui::RichText::new(value).size(18.0).strong();
        if let Some(c) = color {
            text = text.color(c);
        }
        ui.label(text);
        ui.label(egui::RichText::new(caption).small().weak());
    });
}

fn fmt_time(time: Option<Duration>) -> String {
    time.map_or_else(|| "—".to_owned(), |d| format!("{:.1} с", d.as_secs_f64()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_shown_with_one_decimal_or_a_dash() {
        assert_eq!(fmt_time(None), "—");
        assert_eq!(fmt_time(Some(Duration::from_millis(23_450))), "23.4 с");
        assert_eq!(fmt_time(Some(Duration::from_secs(5))), "5.0 с");
    }

    #[test]
    fn every_control_has_a_key_and_a_description() {
        for (key, action) in CONTROLS {
            assert!(!key.is_empty() && !action.is_empty());
        }
    }

    #[test]
    fn the_timer_limit_matches_the_three_digit_counter() {
        assert_eq!(MAX_TIME.as_secs(), 999);
    }

    #[test]
    fn title_names_the_selected_level() {
        for (i, level) in LEVELS.iter().enumerate() {
            let title: String = window_title(i);
            assert!(title.starts_with("Сапер") && title.contains(level.name));
        }
        assert_eq!(window_title(99), window_title(LEVELS.len() - 1));
    }

    #[test]
    fn bigger_boards_get_smaller_cells_but_bigger_windows() {
        assert!(cell_size_for(9) > cell_size_for(16));
        assert!(cell_size_for(16) > cell_size_for(30));
        let small: egui::Vec2 = window_size_for(LEVELS[0]);
        let large: egui::Vec2 = window_size_for(LEVELS[2]);
        assert!(large.x > small.x);
    }
}
