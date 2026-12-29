use super::error_pill::error_pill;
use super::*;
use egui::{FontId, RichText};
use std::fmt::Write as _;

impl CastApp {
    pub(crate) fn is_busy(&self) -> bool {
        matches!(self.status, Status::Recording | Status::Busy(_))
    }

    pub(crate) fn title(&self) -> &str {
        match &self.status {
            Status::Idle => "Готов к записи",
            Status::Recording => "Слушаю...",
            Status::Busy(stage) => stage.as_str(),
            Status::Done => "Готово",
            Status::Error(_) => "Готов к записи",
        }
    }

    pub(crate) fn elapsed(&mut self) -> &str {
        let secs = self
            .started_at
            .map(|started| started.elapsed().as_secs())
            .unwrap_or(0);
        self.scratch.clear();
        let _ = write!(self.scratch, "{:02}:{:02}", secs / 60, secs % 60);
        &self.scratch
    }

    pub(crate) fn draw_dot(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(20.0, 26.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let recording_t = ui.ctx().animate_bool_with_time(
            ui.make_persistent_id("dot_glow_recording"),
            matches!(self.status, Status::Recording),
            0.22,
        );
        let busy_t = ui.ctx().animate_bool_with_time(
            ui.make_persistent_id("dot_glow_busy"),
            matches!(self.status, Status::Busy(_)),
            0.22,
        );
        let painter = ui.painter();
        let (rec_bright, _, _) = record_trio(self.anim_primary, self.anim_eq);
        if recording_t > 0.01 {
            let lvl = self.current_level.clamp(0.0, 1.0);
            let breath = 0.5 + 0.5 * (time * 4.2).sin();
            let glow = (recording_t * (0.65 + 0.35 * breath + 0.35 * lvl)).clamp(0.0, 1.3);
            for layer in 0..7 {
                let k = layer as f32 / 6.0;
                let r = 6.0 + (1.0 - k) * (9.0 + 3.0 * breath + lvl * 3.0);
                let alpha = ((1.0 - k).powi(2) * 26.0 * glow) as u8;
                painter.circle_filled(
                    rect.center(),
                    r,
                    Color32::from_rgba_unmultiplied(rec_bright.r(), rec_bright.g(), rec_bright.b(), alpha),
                );
            }
        }
        if busy_t > 0.01 {
            let breath = 0.5 + 0.5 * (time * 3.2).sin();
            for layer in 0..7 {
                let k = layer as f32 / 6.0;
                let r = 5.0 + (1.0 - k) * (10.0 + 3.0 * breath);
                let alpha = ((1.0 - k).powi(2) * 24.0 * busy_t) as u8;
                painter.circle_filled(
                    rect.center(),
                    r,
                    Color32::from_rgba_unmultiplied(139, 110, 255, alpha),
                );
            }
        }
        let radius = match &self.status {
            Status::Recording => 4.2 + self.current_level * 1.4 + (time * 4.0).sin() * 0.3,
            _ => 4.0,
        };
        if recording_t > 0.01 {
            let lvl = self.current_level;
            let ring_radius = 6.5 + lvl * 3.5 + (time * 3.5).sin() * (0.6 + lvl);
            let alpha = ((95.0 + lvl * 120.0 + 25.0 * (time * 3.5).sin()) * recording_t)
                .clamp(0.0, 225.0) as u8;
            painter.circle_stroke(
                rect.center(),
                ring_radius,
                Stroke::new(1.3, Color32::from_rgba_unmultiplied(rec_bright.r(), rec_bright.g(), rec_bright.b(), alpha)),
            );
        }
        if busy_t > 0.01 {
            let ring_radius = 7.0 + 1.2 * (time * 2.4).sin();
            let alpha = ((90.0 + 60.0 * (time * 2.4).sin()) * busy_t).clamp(0.0, 160.0) as u8;
            painter.circle_stroke(
                rect.center(),
                ring_radius,
                Stroke::new(1.3, Color32::from_rgba_unmultiplied(139, 110, 255, alpha)),
            );
        }
        let base_color = match &self.status {
            Status::Recording => rec_bright,
            Status::Busy(_) => C_BLUE,
            Status::Done => C_GREEN,
            Status::Error(_) => C_RED,
            Status::Idle => C_DOT_IDLE,
        };
        painter.circle_filled(rect.center(), radius, base_color);
        if matches!(self.status, Status::Recording) {
            painter.circle_filled(
                rect.center(),
                1.6,
                Color32::from_rgba_unmultiplied(255, 255, 255, 230),
            );
        }
    }

    pub(crate) fn draw_error_plaquette(&mut self, ui: &mut egui::Ui) {
        let Status::Error(error) = &self.status else {
            return;
        };
        let error = error.clone();
        let can_retry = self.last_audio_wav.is_some();
        let mut retry_clicked = false;
        ui.add_space(5.0);
        let _ = error_pill(ui, "main_error_pill", &error);
        if can_retry {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if text_button(ui, "Повторить", "error_retry_btn").clicked() {
                    retry_clicked = true;
                }
            });
        }
        if retry_clicked {
            self.retry_last_audio();
        }
    }

    pub(crate) fn draw_header(&mut self, ui: &mut egui::Ui, fade_factor: f32) {
        let full_width = ui.available_width();
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(full_width, 26.0), Sense::hover());
        let buttons_width = BTN * 4.0 + 6.0 * 3.0;
        let right_rect = egui::Rect::from_min_max(
            egui::pos2(row_rect.max.x - buttons_width, row_rect.min.y),
            row_rect.max,
        );
        let left_rect = egui::Rect::from_min_max(
            row_rect.min,
            egui::pos2(
                (right_rect.min.x - 8.0).max(row_rect.min.x + 60.0),
                row_rect.max.y,
            ),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                self.draw_dot(ui);
                ui.add_space(2.0);
                let title_color = scaled_alpha(Color32::from_rgb(240, 240, 245), fade_factor);
                let title = self.title();
                ui.add(
                    egui::Label::new(RichText::new(title).size(14.0).strong().color(title_color))
                        .truncate(),
                );
                if matches!(self.status, Status::Recording) {
                    let elapsed = self.elapsed();
                    ui.label(
                        RichText::new(elapsed)
                            .font(FontId::monospace(11.5))
                            .color(scaled_alpha(Color32::from_gray(165), fade_factor)),
                    );
                }
            },
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icon_button(
                    ui,
                    "close_btn",
                    IconKind::Close,
                    false,
                    Color32::from_rgb(200, 200, 210),
                )
                .on_hover_text("Закрыть приложение")
                .clicked()
                {
                    let context = ui.ctx().clone();
                    self.request_exit(&context);
                }
                if icon_button(
                    ui,
                    "tray_btn",
                    IconKind::TrayDown,
                    false,
                    Color32::from_rgb(200, 200, 210),
                )
                .on_hover_text("Свернуть в трей")
                .clicked()
                {
                    let context = ui.ctx().clone();
                    self.hide_window(&context);
                }
                if icon_button(
                    ui,
                    "settings_btn",
                    IconKind::Gear,
                    self.show_settings,
                    C_ICON,
                )
                .on_hover_text("Настройки")
                .clicked()
                {
                    self.capture_expand_anchor(ui.ctx());
                    self.show_settings = !self.show_settings;
                    if self.show_settings {
                        self.refresh_mics();
                    }
                }
                match &self.status {
                    Status::Recording => {
                        if icon_button(
                            ui,
                            "record_btn",
                            IconKind::Stop,
                            false,
                            Color32::from_rgb(244, 96, 120),
                        )
                        .on_hover_text("Стоп")
                        .clicked()
                        {
                            self.stop_recording();
                        }
                    }
                    Status::Busy(_) => {
                        let (_, rect) = glass_frame(
                            ui,
                            Vec2::new(BTN, BTN),
                            8,
                            "record_btn",
                            false,
                            12,
                            false,
                            true,
                        );
                        let time = ui.ctx().input(|input| input.time) as f32;
                        let painter = ui.painter().clone();
                        for offset in [-8.0f32, 0.0, 8.0] {
                            let phase = ((time * 4.0) + offset).sin();
                            let alpha = (120.0 + 100.0 * phase).clamp(30.0, 230.0) as u8;
                            painter.circle_filled(
                                rect.center() + Vec2::new(offset, 0.0),
                                2.2,
                                Color32::from_rgba_unmultiplied(160, 140, 255, alpha),
                            );
                        }
                    }
                    _ => {
                        if icon_button(ui, "record_btn", IconKind::Mic, false, C_ICON)
                            .on_hover_text("Запись")
                            .clicked()
                        {
                            self.start_recording();
                        }
                    }
                }
            },
        );
    }
}

pub(crate) fn status_hash(status: &Status) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let tag: u8 = match status {
        Status::Idle => 0,
        Status::Recording => 1,
        Status::Busy(_) => 2,
        Status::Done => 3,
        Status::Error(_) => 4,
    };
    hash ^= tag as u64;
    hash = hash.wrapping_mul(0x100_0000_01b3);
    let text: &str = match status {
        Status::Busy(text) | Status::Error(text) => text.as_str(),
        _ => "",
    };
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}
