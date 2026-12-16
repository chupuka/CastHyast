use super::*;
use egui::{FontId, RichText, Stroke};

impl CastApp {
    pub(crate) fn draw_settings(&mut self, ui: &mut egui::Ui, fade_alpha: f32, clip_rect: Rect) {
        ui.shrink_clip_rect(clip_rect);
        ui.multiply_opacity(fade_alpha.clamp(0.0, 1.0));
        let (sep_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [sep_rect.left_center(), sep_rect.right_center()],
            Stroke::new(1.0, Color32::from_white_alpha(15)),
        );
        ui.add_space(6.0);
        segmented_control(ui, &mut self.settings_tab);
        ui.add_space(8.0);
        let mut changed = false;
        let content_w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            egui::ScrollArea::vertical()
                .max_width(content_w)
                .max_height((ui.available_height() - 36.0).max(0.0))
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
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), BTN),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let save_w = 92.0;
                    let (save_resp, save_rect) = glass_frame(
                        ui,
                        Vec2::new(save_w, BTN),
                        8,
                        "save_btn",
                        false,
                        22,
                        false,
                        true,
                    );
                    let painter = ui.painter().clone();
                    draw_icon(
                        &painter,
                        Rect::from_center_size(
                            egui::pos2(save_rect.left() + 14.0, save_rect.center().y),
                            Vec2::new(16.0, 16.0),
                        ),
                        IconKind::Check,
                        Color32::from_rgb(52, 199, 160),
                    );
                    painter.text(
                        egui::pos2(save_rect.center().x + 6.0, save_rect.center().y),
                        egui::Align2::CENTER_CENTER,
                        "Сохранить",
                        FontId::proportional(12.0),
                        C_TEXT,
                    );
                    if save_resp.clicked() {
                        self.capture_expand_anchor(ui.ctx());
                        self.config.save();
                        self.saved_at = Some(Instant::now());
                        self.show_settings = false;
                    }
                    let saved_recent = self
                        .saved_at
                        .map(|at| at.elapsed() < Duration::from_secs(2))
                        .unwrap_or(false);
                    let left_text = if saved_recent {
                        "Сохранено".to_string()
                    } else {
                        format!("CastHyast {}", env!("CARGO_PKG_VERSION"))
                    };
                    let left_size = if saved_recent { 12.0 } else { 11.0 };
                    let mut left_w = text_width(ui, &left_text, left_size);
                    if saved_recent {
                        left_w += 20.0;
                    }
                    if self.effective_proxy_active() {
                        left_w += 52.0;
                    }
                    let avail = ui.available_width();
                    if avail > left_w {
                        ui.add_space(avail - left_w);
                    }
                    if saved_recent {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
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
                            RichText::new(left_text)
                                .size(left_size)
                                .color(Color32::from_gray(130)),
                        );
                    }
                    if self.effective_proxy_active() {
                        ui.add_space(6.0);
                        proxy_badge(ui);
                    }
                },
            );
        });
        if changed {
            self.config.save();
            self.saved_at = Some(Instant::now());
        }
    }
}
