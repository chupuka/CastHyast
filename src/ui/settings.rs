use super::*;
use egui::Stroke;

impl CastApp {
    pub(crate) fn draw_settings(
        &mut self,
        ui: &mut egui::Ui,
        fade_alpha: f32,
        clip_rect: Rect,
    ) -> f32 {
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
        let content_bottom = if self.settings_tab == 0 {
            egui::Frame::NONE
                .show(ui, |ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);
                    self.draw_whisper_tab(ui, &mut changed);
                })
                .response
                .rect
                .bottom()
        } else {
            let view_top = ui.cursor().min.y;
            let inner = egui::ScrollArea::vertical()
                .max_width(content_w)
                .max_height(ui.available_height().max(0.0))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    let content_top = ui.cursor().min.y;
                    let bottom = egui::Frame::NONE
                        .show(ui, |ui| {
                            ui.set_width(content_w);
                            ui.set_max_width(content_w);
                            match self.settings_tab {
                                0 => self.draw_whisper_tab(ui, &mut changed),
                                1 => self.draw_llm_tab(ui, &mut changed),
                                _ => self.draw_system_tab(ui, &mut changed),
                            }
                        })
                        .response
                        .rect
                        .bottom();
                    bottom - content_top
                })
                .inner;
            view_top + inner
        };
        if changed {
            self.config.save();
            self.saved_at = Some(Instant::now());
        }
        content_bottom
    }
}
