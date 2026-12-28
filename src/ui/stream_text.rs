use super::*;
use egui::FontId;

impl CastApp {
    pub(crate) fn draw_stream_text(&mut self, ui: &mut egui::Ui) {
        if self.config.asr_mode != crate::config::AsrMode::LocalTinyAsr
            || self.config.tinyasr_mode != crate::config::TinyAsrMode::Stream
        {
            return;
        }
        if !matches!(self.status, Status::Recording) {
            return;
        }
        ui.add_space(4.0);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 25.0), Sense::hover());
        if self.stream_text.trim().is_empty() {
            return;
        }
        let painter = ui.painter().clone().with_clip_rect(rect);
        let color = Color32::from_rgb(212, 218, 230);
        let galley = painter.layout(
            self.stream_text.clone(),
            FontId::proportional(11.5),
            color,
            rect.width(),
        );
        let y = rect.bottom() - galley.size().y;
        painter.galley(egui::pos2(rect.left(), y), galley, color);
    }
}
