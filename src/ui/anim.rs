use super::spring::spring_value;
use egui::{Rect, Vec2};

pub fn reveal(
    ui: &mut egui::Ui,
    salt: &str,
    open: bool,
    hint_height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    let context = ui.ctx().clone();
    let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
    let target = if open { 1.0 } else { 0.0 };
    let scope = ui.scope_id().with(salt);
    let spring_id = scope.with("reveal_spring");
    let (raw_t, active) = spring_value(&context, spring_id, target, dt, 300.0, 28.0, 0.002, 0.02);
    if active {
        crate::perf::request_anim(&context);
    }
    let t = raw_t.clamp(0.0, 1.0);
    if t <= 0.001 && !open {
        return;
    }
    let width = ui.available_width().max(1.0);
    let height_id = scope.with("reveal_height");
    let stored_h: f32 = context
        .data(|data| data.get_temp(height_id))
        .unwrap_or(hint_height);
    let full_h = stored_h.max(hint_height);
    let vis_h = (full_h * t).max(0.0);
    let (slot, _) = ui.allocate_exact_size(Vec2::new(width, vis_h), egui::Sense::hover());
    let content_rect = Rect::from_min_size(slot.min, Vec2::new(width, full_h + 64.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
    child.set_width(width);
    child.set_max_width(width);
    child.shrink_clip_rect(Rect::from_min_max(slot.min, slot.max));
    child.multiply_opacity(t);
    let framed = egui::Frame::NONE.show(&mut child, add);
    let measured = framed.response.rect.height();
    if measured > 1.0 {
        context.data_mut(|data| data.insert_temp(height_id, measured));
    }
}
