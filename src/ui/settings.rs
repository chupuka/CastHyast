use super::*;
use egui::{RichText, Stroke};

impl CastApp {
    pub(crate) fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let (sep_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [sep_rect.left_center(), sep_rect.right_center()],
            Stroke::new(1.0, Color32::from_white_alpha(15)),
        );
        ui.add_space(8.0);
        segmented_control(ui, &mut self.settings_tab);
        ui.add_space(10.0);
        let mut changed = false;
        let content_w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            egui::ScrollArea::vertical()
                .max_width(content_w)
                .max_height((ui.available_height() - 50.0).max(120.0))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);
                    match self.settings_tab {
                        0 => self.draw_whisper_tab(ui, &mut changed),
                        1 => self.draw_llm_tab(ui, &mut changed),
                        _ => self.draw_system_tab(ui, &mut changed),
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let saved_recent = self
                    .saved_at
                    .map(|at| at.elapsed() < Duration::from_secs(2))
                    .unwrap_or(false);
                if saved_recent {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                    draw_icon(
                        ui.painter(),
                        rect,
                        IconKind::Check,
                        Color32::from_rgb(52, 199, 160),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Сохранено")
                            .size(12.0)
                            .color(Color32::from_rgb(120, 200, 175)),
                    );
                } else {
                    ui.label(
                        RichText::new(format!("CastHyast {}", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(Color32::from_gray(130)),
                    );
                }
                if self.effective_proxy_active() {
                    ui.add_space(6.0);
                    proxy_badge(ui);
                }
                let btn_w = text_width(ui, "Сохранить и закрыть", 12.0) + 26.0;
                let available = ui.available_width();
                if available > btn_w {
                    ui.add_space(available - btn_w);
                }
                if text_button(ui, "Сохранить и закрыть", "save_btn").clicked() {
                    self.capture_expand_anchor(ui.ctx());
                    self.config.save();
                    self.saved_at = Some(Instant::now());
                    self.show_settings = false;
                }
            });
        });
        if changed {
            self.config.save();
            self.saved_at = Some(Instant::now());
        }
    }
}
