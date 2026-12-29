use super::*;

impl CastApp {
    pub(crate) fn voice_dust_active(&self) -> bool {
        self.session_stream_active()
    }

    pub(crate) fn draw_voice_dust_stage(&mut self, ui: &mut egui::Ui, card_rect: Rect, text: &str) {
        let width = ui.available_width();
        let bottom_limit = card_rect.bottom() - 9.5;
        let height = (bottom_limit - ui.cursor().min.y).max(20.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let accent = self.anim_primary;
        let accent2 = self.anim_secondary;
        let eq = self.anim_eq;
        let level = self.current_level;
        let theme_id = theme_for_id(&self.config.theme).id;
        self.voice_dust
            .draw(ui, rect, text, theme_id, accent, accent2, eq, level);
    }
}
