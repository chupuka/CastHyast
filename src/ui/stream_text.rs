use super::*;

impl CastApp {
    pub(crate) fn voice_dust_active(&self) -> bool {
        self.session_stream_active()
    }
}

pub(crate) fn draw_voice_dust_stage(
    ui: &mut egui::Ui,
    card_rect: Rect,
    text: &str,
    dust: &mut super::voice_dust::VoiceDust,
    accent: Color32,
    accent2: Color32,
    eq: Color32,
    level: f32,
    theme_id: &str,
) {
    let width = ui.available_width();
    let bottom_limit = card_rect.bottom() - 9.5;
    let height = (bottom_limit - ui.cursor().min.y).max(20.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    dust.draw(ui, rect, text, theme_id, accent, accent2, eq, level);
}
