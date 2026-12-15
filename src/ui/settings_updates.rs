use super::*;
use egui::{Color32, FontId};

impl CastApp {
    pub(crate) fn draw_updates_card(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_card(ui, |ui| {
            section_caption(ui, "Обновления");
            *changed |= glass_input(
                ui,
                "Репозиторий",
                &mut self.config.github_repo,
                "username/repo",
                false,
                None,
                &mut self.field_ids[7],
                "github_repo_field",
                LABEL_W,
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W + 6.0);
                let downloading = self.update_downloading;
                let checking = self.update_checking;
                let label = if downloading {
                    "Скачиваю...".to_string()
                } else if let Some(version) = &self.update_version {
                    format!("Обновить до v{version}")
                } else if checking {
                    "Проверяю...".to_string()
                } else {
                    "Проверить обновления".to_string()
                };
                let has_version = self.update_version.is_some();
                let button = update_action_button(
                    ui,
                    &label,
                    "update_check_btn",
                    has_version || downloading,
                    downloading,
                    self.update_progress,
                );
                let kind = self.update_badge_kind;
                let duration: f32 = if kind == 1 { 3.5 } else { 4.0 };
                let elapsed = self
                    .update_badge_at
                    .map(|at| at.elapsed().as_secs_f32())
                    .unwrap_or(f32::MAX);
                let visible = kind != 0 && elapsed < (duration - 0.25).max(0.0);
                let fade = ui.ctx().animate_bool_with_time(
                    egui::Id::unique("update_badge_fade"),
                    visible,
                    0.25,
                );
                let (slot, slot_response) =
                    ui.allocate_exact_size(Vec2::new(112.0, 26.0), Sense::hover());
                if fade > 0.01 && kind != 0 {
                    let badge_rect = slot
                        .translate(Vec2::new((1.0 - fade) * 4.0, 0.0))
                        .shrink((1.0 - fade) * 2.0);
                    let (badge_label, ok) = match kind {
                        1 => ("Актуально", true),
                        3 => ("Не найдено", false),
                        _ => ("Ошибка сети", false),
                    };
                    status_badge(ui.painter(), badge_rect, ok, badge_label, fade);
                    if kind != 1 {
                        let _ = slot_response.on_hover_text(self.update_badge_text.as_str());
                    }
                } else if !checking && fade <= 0.01 {
                    ui.painter().text(
                        egui::pos2(slot.left() + 2.0, slot.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("v{}", env!("CARGO_PKG_VERSION")),
                        FontId::proportional(12.0),
                        Color32::from_gray(130),
                    );
                }
                if button.clicked() {
                    if has_version {
                        self.start_download();
                    } else {
                        self.spawn_update_check();
                    }
                }
                if downloading {
                    ui.ctx().request_repaint();
                }
            });
        });
    }
}
