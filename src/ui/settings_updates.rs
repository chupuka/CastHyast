use super::*;
use egui::{Color32, FontId};

impl CastApp {
    pub(crate) fn draw_updates_card(&mut self, ui: &mut egui::Ui, _changed: &mut bool) {
        section_card(ui, |ui| {
            let downloading = self.update_downloading;
            let checking = self.update_checking;
            let has_version = self.update_version.is_some();
            let kind = self.update_badge_kind;
            let duration: f32 = if kind == 1 { 3.5 } else { 4.0 };
            let elapsed = self
                .update_badge_at
                .map(|at| at.elapsed().as_secs_f32())
                .unwrap_or(f32::MAX);
            let badge_active = kind != 0 && elapsed < (duration - 0.25).max(0.0);
            let up_to_date = badge_active && kind == 1;
            let failed = badge_active && kind != 1;
            let current = env!("CARGO_PKG_VERSION");
            let (label, icon_kind, icon_color) = if downloading {
                (
                    format!(
                        "Загрузка обновления... {}%",
                        (self.update_progress * 100.0) as u8
                    ),
                    IconKind::TrayDown,
                    C_TEXT,
                )
            } else if checking {
                ("Проверяю...".to_string(), IconKind::Refresh, C_TEXT)
            } else if has_version {
                let version = self.update_version.as_deref().unwrap_or_default();
                (
                    format!("Обновить до v{version}"),
                    IconKind::TrayDown,
                    C_TEXT,
                )
            } else if up_to_date {
                (
                    format!("Установлена актуальная версия · v{current}"),
                    IconKind::Check,
                    C_GREEN,
                )
            } else if failed {
                (
                    "Ошибка проверки · Повторить".to_string(),
                    IconKind::Refresh,
                    Color32::from_rgb(253, 164, 175),
                )
            } else {
                (
                    format!("Проверить обновления · v{current}"),
                    IconKind::Refresh,
                    C_TEXT,
                )
            };
            let width = ui.available_width();
            let height = 30.0;
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(width, height),
                if checking || downloading {
                    Sense::hover()
                } else {
                    Sense::click()
                },
            );
            let painter = ui.painter().clone();
            let (fill, stroke_alpha) = if has_version && !downloading {
                (
                    Color32::from_rgba_unmultiplied(
                        self.anim_primary.r(),
                        self.anim_primary.g(),
                        self.anim_primary.b(),
                        70,
                    ),
                    120,
                )
            } else if failed {
                (Color32::from_rgba_unmultiplied(244, 63, 94, 35), 110)
            } else if up_to_date {
                (Color32::from_rgba_unmultiplied(16, 185, 129, 28), 90)
            } else {
                (Color32::from_white_alpha(12), 36)
            };
            glass_rect(&painter, rect, 8, fill, stroke_alpha);
            if downloading {
                let fill_w = rect.width() * self.update_progress.clamp(0.0, 1.0);
                let fill_rect =
                    Rect::from_min_max(rect.min, egui::pos2(rect.left() + fill_w, rect.bottom()));
                painter.clone().with_clip_rect(rect).rect_filled(
                    fill_rect,
                    CornerRadius::same(8),
                    Color32::from_rgba_unmultiplied(
                        self.anim_primary.r(),
                        self.anim_primary.g(),
                        self.anim_primary.b(),
                        95,
                    ),
                );
                crate::perf::request_anim(ui.ctx());
            }
            let icon_center = egui::pos2(rect.left() + 16.0, rect.center().y);
            let time = ui.ctx().input(|input| input.time) as f32;
            if downloading {
                draw_spinner(&painter, icon_center, 6.5, time, C_TEXT);
            } else if checking {
                let start_angle = time * 5.0;
                let mut previous = None;
                for step in 0..=10 {
                    let angle = start_angle + step as f32 * 0.28;
                    let point = icon_center + Vec2::new(angle.cos() * 6.5, angle.sin() * 6.5);
                    if let Some(prev) = previous {
                        painter.line_segment([prev, point], Stroke::new(1.6, C_TEXT));
                    }
                    previous = Some(point);
                }
                crate::perf::request_anim(ui.ctx());
            } else {
                draw_icon(
                    &painter,
                    Rect::from_center_size(icon_center, Vec2::new(17.0, 17.0)),
                    icon_kind,
                    icon_color,
                );
            }
            let text_color = if failed {
                Color32::from_rgb(253, 164, 175)
            } else if up_to_date {
                Color32::from_rgb(110, 243, 205)
            } else {
                C_TEXT
            };
            painter.text(
                egui::pos2(rect.left() + 28.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label.as_str(),
                FontId::proportional(12.0),
                text_color,
            );
            let response = if failed && !self.update_badge_text.is_empty() {
                response.on_hover_text(self.update_badge_text.as_str())
            } else {
                response
            };
            if response.clicked() {
                if has_version {
                    self.start_download();
                } else {
                    self.spawn_update_check();
                }
            }
        });
    }
}
