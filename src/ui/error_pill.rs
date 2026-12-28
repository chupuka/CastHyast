use super::*;
use egui::{FontId, RichText};
use std::time::{Duration, Instant};

pub fn error_pill(ui: &mut egui::Ui, salt: &str, error: &str) -> bool {
    let width = ui.available_width().max(10.0);
    let height = 28.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let context = ui.ctx().clone();
    let id = ui.make_persistent_id((salt, "error_pill_copied"));
    let copied_at: Option<Instant> = context.data(|data| data.get_temp(id));
    let copied_recent = copied_at
        .map(|at| at.elapsed() < Duration::from_millis(1500))
        .unwrap_or(false);
    let copied_t = context.animate_bool_with_time(id.with("copied_anim"), copied_recent, 0.16);
    if copied_recent {
        context.request_repaint_after(Duration::from_millis(60));
    }
    let painter = ui.painter().clone();
    let fill_red = Color32::from_rgba_unmultiplied(239, 68, 68, 24);
    let fill_green = Color32::from_rgba_unmultiplied(16, 185, 129, 26);
    let stroke_red = Color32::from_rgba_unmultiplied(239, 68, 68, 80);
    let stroke_green = Color32::from_rgba_unmultiplied(16, 185, 129, 80);
    painter.rect_filled(rect, CornerRadius::same(8), lerp_color(fill_red, fill_green, copied_t));
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(8),
        Stroke::new(1.0, lerp_color(stroke_red, stroke_green, copied_t)),
        egui::epaint::StrokeKind::Inside,
    );
    let display = if copied_recent { "Скопировано" } else { error };
    let display_color = lerp_color(
        Color32::from_rgb(252, 165, 165),
        Color32::from_rgb(110, 231, 183),
        copied_t,
    );
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        Vec2::splat(16.0),
    );
    draw_icon(
        &painter,
        icon_rect,
        if copied_t > 0.5 { IconKind::Check } else { IconKind::Clipboard },
        display_color,
    );
    let label_rect = Rect::from_min_max(
        egui::pos2(icon_rect.right() + 6.0, rect.top()),
        egui::pos2(rect.right() - 10.0, rect.bottom()),
    );
    if label_rect.width() > 8.0 {
        ui.put(
            label_rect,
            egui::Label::new(
                RichText::new(display)
                    .size(11.5)
                    .font(FontId::proportional(11.5))
                    .color(display_color),
            )
            .truncate(),
        );
    }
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Нажмите, чтобы скопировать ошибку целиком");
    if response.clicked() {
        context.copy_text(error.to_string());
        context.data_mut(|data| data.insert_temp(id, Instant::now()));
        context.request_repaint();
        true
    } else {
        false
    }
}
