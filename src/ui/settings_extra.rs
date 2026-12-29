
use super::anim::reveal;
use super::*;
use egui::{Align2, Color32, FontId, Sense, Stroke, Vec2};

pub fn draw_chevron(painter: &egui::Painter, cx: f32, cy: f32, t: f32, color: Color32) {
    let end_y = cy - 1.8 + 3.6 * t;
    let mid_y = cy + 1.8 - 3.6 * t;
    let stroke = Stroke::new(1.3, color);
    painter.line_segment([egui::pos2(cx - 3.5, end_y), egui::pos2(cx, mid_y)], stroke);
    painter.line_segment([egui::pos2(cx, mid_y), egui::pos2(cx + 3.5, end_y)], stroke);
}

pub fn seg_row(
    ui: &mut egui::Ui,
    label: &str,
    label_w: f32,
    items: &[&str],
    active: usize,
    salt: &str,
) -> Option<usize> {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (label_rect, _) = ui.allocate_exact_size(Vec2::new(label_w, BTN), Sense::hover());
        ui.painter().text(
            label_rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.5),
            C_MUTE,
        );
        text_segmented(ui, items, active, salt)
    })
    .inner
}

pub fn advanced_section(
    ui: &mut egui::Ui,
    salt: &str,
    hint_height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(salt);
    let mut open: bool = ui.ctx().data(|data| data.get_temp(id)).unwrap_or(false);
    ui.add_space(6.0);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    if response.hovered() {
        glass_rect(ui.painter(), rect, 8, Color32::from_white_alpha(10), 20);
    }
    let color = if response.hovered() { C_TEXT } else { C_MUTE };
    ui.painter().text(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Расширенные",
        FontId::proportional(11.0),
        color,
    );
    let t = ui
        .ctx()
        .animate_bool_with_time(id.with("chevron_t"), open, 0.18);
    draw_chevron(ui.painter(), rect.right() - 14.0, rect.center().y, t, color);
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        open = !open;
        ui.ctx().data_mut(|data| data.insert_temp(id, open));
        ui.ctx().request_repaint();
    }
    reveal(ui, salt, open, hint_height, add);
}
