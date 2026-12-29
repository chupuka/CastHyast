use super::*;
use egui::{FontId, RichText};
use std::time::{Duration, Instant};

pub fn main_error_extra_target(ctx: &egui::Context, active: bool, has_pcm: bool) -> f32 {
    if !active {
        return 0.0;
    }
    let expanded = expanded_state(ctx, "main_error_pill");
    33.0 + if has_pcm { 28.0 } else { 0.0 } + if expanded { 34.0 } else { 0.0 }
}

fn expand_id(salt: &str) -> egui::Id {
    egui::Id::unique((salt, "error_expanded_state"))
}

fn expanded_state(ctx: &egui::Context, salt: &str) -> bool {
    ctx.data(|data| data.get_temp(expand_id(salt))).unwrap_or(false)
}

pub fn error_pill(ui: &mut egui::Ui, salt: &str, error: &str) -> bool {
    let width = ui.available_width().max(10.0);
    let expanded = expanded_state(ui.ctx(), salt);
    let height = if expanded { 62.0 } else { 28.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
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
    let icon_center = if expanded {
        egui::pos2(rect.left() + 18.0, rect.top() + 14.0)
    } else {
        rect.left_center() + Vec2::new(11.0, 0.0)
    };
    let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(16.0));
    draw_icon(
        &painter,
        icon_rect,
        if copied_t > 0.5 { IconKind::Check } else { IconKind::Clipboard },
        lerp_color(
            Color32::from_rgb(252, 165, 165),
            Color32::from_rgb(110, 231, 183),
            copied_t,
        ),
    );
    let display_color = lerp_color(
        Color32::from_rgb(252, 165, 165),
        Color32::from_rgb(110, 231, 183),
        copied_t,
    );
    let label_rect = if expanded {
        Rect::from_min_max(
            egui::pos2(icon_rect.right() + 6.0, rect.top() + 5.0),
            egui::pos2(rect.right() - 50.0, rect.bottom() - 4.0),
        )
    } else {
        Rect::from_min_max(
            egui::pos2(icon_rect.right() + 6.0, rect.top()),
            egui::pos2(rect.right() - 50.0, rect.bottom()),
        )
    };
    if label_rect.width() > 8.0 {
        if copied_recent {
            ui.put(
                Rect::from_min_size(label_rect.min, Vec2::new(label_rect.width(), 28.0)),
                egui::Label::new(RichText::new("Скопировано").size(11.5).color(display_color)).truncate(),
            );
        } else if expanded {
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(label_rect),
                |ui| {
                    ui.set_clip_rect(label_rect);
                    ui.put(
                        label_rect,
                        egui::Label::new(
                            RichText::new(error).size(11.5).font(FontId::proportional(11.5)).color(display_color),
                        )
                        .wrap(),
                    );
                },
            );
        } else {
            ui.put(
                label_rect,
                egui::Label::new(RichText::new(error).size(11.5).font(FontId::proportional(11.5)).color(display_color))
                    .truncate(),
            );
        }
    }

    let chev_x = rect.right() - 40.0;
    let chev_y = rect.top() + 14.0;
    let c1 = if expanded {
        vec![egui::pos2(chev_x - 3.5, chev_y - 1.5), egui::pos2(chev_x, chev_y + 2.0)]
    } else {
        vec![egui::pos2(chev_x - 3.5, chev_y + 1.5), egui::pos2(chev_x, chev_y - 2.0)]
    };
    let c2 = if expanded {
        egui::pos2(chev_x + 3.5, chev_y - 1.5)
    } else {
        egui::pos2(chev_x + 3.5, chev_y + 1.5)
    };
    painter.line_segment([c1[0], c1[1]], Stroke::new(1.3, display_color));
    painter.line_segment([c1[1], c2], Stroke::new(1.3, display_color));

    let copy_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 15.0, rect.top() + 14.0),
        Vec2::splat(22.0),
    );
    let copy_resp = ui
        .interact(copy_rect, egui::Id::unique((salt, "error_copy_btn")), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Скопировать ошибку целиком");
    if copy_resp.hovered() {
        glass_rect(&painter, copy_rect, 8, Color32::from_white_alpha(12), 26);
        draw_icon(&painter, copy_rect.shrink(3.0), IconKind::Clipboard, display_color);
    }

    let body_rect = Rect::from_min_max(rect.min, egui::pos2(rect.right() - 48.0, rect.bottom()));
    let body_resp = ui
        .interact(body_rect, egui::Id::unique((salt, "error_body_btn")), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if expanded { "Свернуть ошибку" } else { "Развернуть полный текст ошибки" });

    if copy_resp.clicked() {
        context.copy_text(error.to_string());
        context.data_mut(|data| data.insert_temp(id, Instant::now()));
        context.request_repaint();
        return true;
    }
    if body_resp.clicked() {
        let next = !expanded;
        context.data_mut(|data| data.insert_temp(expand_id(salt), next));
        context.request_repaint();
    }
    false
}
