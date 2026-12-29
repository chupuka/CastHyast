use super::*;

impl CastApp {
    pub(crate) fn voice_dust_active(&self) -> bool {
        self.config.asr_mode == crate::config::AsrMode::LocalTinyAsr
            && self.config.tinyasr_mode == crate::config::TinyAsrMode::Stream
            && matches!(self.status, Status::Recording)
            && !self.show_settings
    }

    pub(crate) fn draw_voice_dust_stage(&mut self, ui: &mut egui::Ui, card_rect: Rect) {
        let width = ui.available_width();
        let bottom_limit = card_rect.bottom() - 9.5;
        let height = (bottom_limit - ui.cursor().min.y).max(20.0);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let accent = self.anim_primary;
        let accent2 = self.anim_secondary;
        let eq = self.anim_eq;
        let level = self.current_level;
        let theme_id = theme_for_id(&self.config.theme).id;
        let text = self.stream_text.clone();
        self.voice_dust
            .draw(ui, rect, &text, theme_id, accent, accent2, eq, level);
    }
}
