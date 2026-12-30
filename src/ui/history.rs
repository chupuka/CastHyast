use super::theme::C_MUTE;
use super::widgets::{glass_rect, text_width};
use super::*;
use egui::Stroke;
use std::time::{Duration, Instant};

const HISTORY_MAX: usize = 5;

impl CastApp {
    pub(crate) fn push_history_item(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        self.history.retain(|item| item != trimmed);
        self.history.insert(0, trimmed.to_string());
        self.history.truncate(HISTORY_MAX);
    }

    pub(crate) fn history_extra_target(&self) -> f32 {
        if self.history_open && !self.show_settings && !self.history.is_empty() {
            self.history.len() as f32 * 25.0 + 9.0
        } else {
            0.0
        }
    }

    pub(crate) fn draw_history_panel(&mut self, ui: &mut egui::Ui) {
        let panel_h = self.history_panel_h;
        if panel_h <= 0.5 || self.show_settings || self.history.is_empty() {
            return;
        }
        if panel_h < 4.0 {
            return;
        }
        ui.add_space(4.0);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, panel_h), Sense::hover());
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            let painter = ui.painter().clone();
            painter.rect_filled(rect, CornerRadius::same(8), Color32::from_black_alpha(110));
            painter.rect_stroke(
                rect.shrink(0.5),
                CornerRadius::same(8),
                Stroke::new(1.0, Color32::from_white_alpha(22)),
                egui::epaint::StrokeKind::Inside,
            );
            let items = self.history.clone();
            for (idx, text) in items.iter().enumerate() {
                let row_top = rect.top() + 2.0 + idx as f32 * 25.0;
                if row_top + 23.0 > rect.bottom() - 1.0 {
                    break;
                }
                let row_rect = Rect::from_min_size(
                    egui::pos2(rect.left() + 4.0, row_top),
                    Vec2::new(rect.width() - 8.0, 23.0),
                );
                let label_rect = Rect::from_min_max(
                    egui::pos2(row_rect.left() + 22.0, row_rect.top()),
                    egui::pos2(row_rect.right() - 8.0, row_rect.bottom()),
                );
                let long_text = text_width(ui, text, 11.5) > label_rect.width();
                let resp = ui
                    .interact(
                        row_rect,
                        ui.make_persistent_id(("history_row", idx)),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let resp = if long_text {
                    resp.on_hover_text(text.clone())
                } else {
                    resp.on_hover_text("Нажмите, чтобы скопировать эту фразу")
                };
                let row_id = ui.make_persistent_id(("history_copied_at", idx));
                let copied_at: Option<Instant> = ui.ctx().data(|data| data.get_temp(row_id));
                let recent_copy =
                    copied_at.is_some_and(|at| at.elapsed() < Duration::from_millis(900));
                if recent_copy {
                    ui.ctx().request_repaint_after(Duration::from_millis(60));
                }
                if resp.hovered() || recent_copy {
                    glass_rect(
                        &painter,
                        row_rect,
                        8,
                        Color32::from_white_alpha(if recent_copy { 22 } else { 10 }),
                        18,
                    );
                }
                painter.text(
                    egui::pos2(row_rect.left() + 11.0, row_rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", idx + 1),
                    egui::FontId::monospace(10.0),
                    C_MUTE,
                );
                let color = if recent_copy {
                    Color32::from_rgb(110, 243, 205)
                } else {
                    Color32::from_gray(212)
                };
                ui.put(
                    label_rect,
                    egui::Label::new(egui::RichText::new(text.as_str()).size(11.5).color(color))
                        .truncate(),
                );
                if resp.clicked() {
                    ui.ctx().copy_text(text.clone());
                    ui.ctx()
                        .data_mut(|data| data.insert_temp(row_id, Instant::now()));
                    self.card_impulse.impulse(6.0);
                }
                if resp.hovered() {
                    crate::perf::request_anim(ui.ctx());
                }
            }
        });
    }
}
