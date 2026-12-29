use super::error_pill::error_pill;
use super::*;
use egui::{Align2, FontId, RichText};

impl CastApp {
    pub(crate) fn draw_local_card(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        let status = self.asr_manager.status();
        let lid_status = self.asr_manager.lid_status();
        let failed = match &status {
            crate::asr::ModelStatus::Failed(message) => Some(message.clone()),
            _ => None,
        };
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 30.0), Sense::hover());
                draw_icon(
                    ui.painter(),
                    icon_rect,
                    IconKind::Shield,
                    Color32::from_rgb(52, 199, 160),
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let status_text = match &status {
                        crate::asr::ModelStatus::Missing => "Не установлена".to_string(),
                        crate::asr::ModelStatus::Downloading { received, total } => {
                            if *total > 0 {
                                let percent = (*received as f64 / *total as f64 * 100.0).min(100.0);
                                format!("Загрузка {percent:.0}%")
                            } else {
                                "Загрузка...".to_string()
                            }
                        }
                        crate::asr::ModelStatus::Ready => "Модель готова".to_string(),
                        crate::asr::ModelStatus::Failed(_) => "Ошибка загрузки".to_string(),
                    };
                    ui.add(
                        egui::Label::new(RichText::new(status_text).size(12.0).strong().color(C_TEXT))
                            .truncate(),
                    );
                    ui.add(
                        egui::Label::new(RichText::new("RU / EN · 31.9 МБ").size(10.0).color(C_MUTE))
                            .truncate(),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match &status {
                        crate::asr::ModelStatus::Ready => {
                            if icon_button(
                                ui,
                                "local_model_delete",
                                IconKind::Trash,
                                false,
                                Color32::from_rgb(244, 96, 120),
                            )
                            .on_hover_text("Удалить локальную модель")
                            .clicked()
                            {
                                self.asr_manager.delete_model();
                            }
                        }
                        crate::asr::ModelStatus::Downloading { .. } => {
                            if text_button(ui, "Отмена", "local_model_cancel").clicked() {
                                self.asr_manager.delete_model();
                            }
                        }
                        _ => {
                            if text_button(ui, "Скачать", "local_model_download").clicked() {
                                let config = self.config.clone();
                                self.asr_manager.start_download(config);
                            }
                        }
                    }
                });
            });
            if let crate::asr::ModelStatus::Downloading { received, total } = &status {
                ui.add_space(6.0);
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
                let fraction = if *total > 0 {
                    (*received as f32 / *total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let id = ui.make_persistent_id("local_model_progress_spring");
                let (progress, _) = super::spring::spring_value(
                    ui.ctx(),
                    id,
                    fraction,
                    ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05)),
                    140.0,
                    22.0,
                    0.0005,
                    0.001,
                );
                ui.ctx().request_repaint();
                let painter = ui.painter().clone();
                painter.rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(14));
                if progress > 0.001 {
                    let filled = Rect::from_min_size(
                        rect.min,
                        Vec2::new(rect.width() * progress.clamp(0.0, 1.0), rect.height()),
                    );
                    painter.rect_filled(
                        filled,
                        CornerRadius::same(8),
                        Color32::from_rgb(129, 140, 248),
                    );
                }
            }
            if let Some(message) = &failed {
                if !message.is_empty() {
                    ui.add_space(6.0);
                    let _ = error_pill(ui, "local_model_error_pill", message);
                }
            }
            if self.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
                match &lid_status {
                    crate::asr::lid::LidStatus::Downloading { received, total } => {
                        ui.add_space(5.0);
                        let text = if *total > 0 {
                            let pct = (*received as f64 / *total as f64 * 100.0).min(100.0);
                            format!("Детектор языка: загрузка {pct:.0}%")
                        } else {
                            "Детектор языка: загрузка...".to_string()
                        };
                        ui.add(
                            egui::Label::new(RichText::new(text).size(10.0).color(C_MUTE)).truncate(),
                        );
                        ui.ctx().request_repaint();
                    }
                    crate::asr::lid::LidStatus::Failed(message) => {
                        if !message.is_empty() {
                            ui.add_space(6.0);
                            let _ = error_pill(ui, "local_lid_error_pill", message);
                        }
                    }
                    crate::asr::lid::LidStatus::Missing => {
                        ui.add_space(5.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("Детектор языка: подготовка...").size(10.0).color(C_MUTE),
                            )
                            .truncate(),
                        );
                        ui.ctx().request_repaint();
                    }
                    crate::asr::lid::LidStatus::Ready => {}
                }
            }
            if matches!(status, crate::asr::ModelStatus::Ready) {
                if let Some(stats) = self.asr_manager.last_rtf_text() {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Последнее: {stats}"))
                                .size(10.0)
                                .color(C_MUTE),
                        )
                        .truncate(),
                    );
                }
            }
        });

        ui.add_space(8.0);
        let mode_index = match self.config.tinyasr_mode {
            crate::config::TinyAsrMode::Batch => 0,
            crate::config::TinyAsrMode::Stream => 1,
        };
        if let Some(index) = labeled_segment(ui, "Режим", &["Целиком", "Поток"], mode_index, "tinyasr_mode_segment") {
            self.config.tinyasr_mode = if index == 0 {
                crate::config::TinyAsrMode::Batch
            } else {
                crate::config::TinyAsrMode::Stream
            };
            *changed = true;
        }
        ui.add_space(6.0);
        let lang_index = match self.config.tinyasr_lang {
            crate::config::TinyAsrLang::Ru => 0,
            crate::config::TinyAsrLang::En => 1,
            crate::config::TinyAsrLang::Auto => 2,
        };
        if let Some(index) = labeled_segment(ui, "Язык", &["RU", "EN", "Авто"], lang_index, "tinyasr_lang_segment") {
            self.config.tinyasr_lang = match index {
                0 => crate::config::TinyAsrLang::Ru,
                1 => crate::config::TinyAsrLang::En,
                _ => crate::config::TinyAsrLang::Auto,
            };
            if self.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
                self.asr_manager.ensure_lid_background(self.config.clone());
            }
            *changed = true;
        }
        ui.add_space(6.0);
        let quality_index = match self.config.tinyasr_quality {
            crate::config::TinyAsrQuality::Fast => 0,
            crate::config::TinyAsrQuality::Accurate => 1,
        };
        if let Some(index) = labeled_segment(ui,
            "Профиль",
            &["Быстро", "Точнее"],
            quality_index,
            "tinyasr_quality_segment",
        ) {
            self.config.tinyasr_quality = if index == 0 {
                crate::config::TinyAsrQuality::Fast
            } else {
                crate::config::TinyAsrQuality::Accurate
            };
            *changed = true;
        }
        ui.add_space(6.0);
        if toggle_row(
            ui,
            "Авто-стоп по паузе",
            &mut self.config.tinyasr_auto_stop,
            "tinyasr_auto_stop",
        ) {
            *changed = true;
        }
        if self.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
            self.asr_manager.ensure_lid_background(self.config.clone());
        }
        if matches!(status, crate::asr::ModelStatus::Ready) && !self.asr_manager.models_cached() {
            self.asr_manager.spawn_preload();
        }
    }
}

fn labeled_segment(
    ui: &mut egui::Ui,
    label: &str,
    items: &[&str],
    active: usize,
    salt: &str,
) -> Option<usize> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (label_rect, _) = ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::hover());
        ui.painter().text(
            label_rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            C_MUTE,
        );
        text_segmented(ui, items, active, salt)
    })
    .inner
}
