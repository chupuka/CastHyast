use super::icons::{draw_icon, BtnContent, IconKind};
use super::input::row_label_w;
use super::spring::Spring;
use super::theme::{lerp_color, scaled_alpha, BTN, C_MUTE, C_TEXT, FIELD_H, LABEL_W};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::time::Instant;

#[derive(Clone)]
struct PressFx {
    press: Spring,
    was_down: bool,
    ring_at: Option<Instant>,
}

impl PressFx {
    fn new() -> Self {
        Self {
            press: Spring::new(0.0),
            was_down: false,
            ring_at: None,
        }
    }
}

pub(crate) fn glass_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: u8,
    fill: Color32,
    stroke_alpha: u8,
) {
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(radius),
        Stroke::new(1.0, Color32::from_white_alpha(stroke_alpha)),
        egui::epaint::StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn glass_frame(
    ui: &mut egui::Ui,
    size: Vec2,
    radius: u8,
    salt: &str,
    active: bool,
    resting: u8,
    accent: bool,
    enabled: bool,
) -> (egui::Response, Rect) {
    let context = ui.ctx().clone();
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let id = ui.scope_id().with(salt);
    let down = enabled && response.is_pointer_button_down_on();
    let clicked = response.clicked();
    let hovered = response.hovered();
    let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
    let now = Instant::now();
    let fx = context.data_mut(|data| {
        let fx = data.get_temp_mut_or_insert_with(id.with("tactile"), PressFx::new);
        fx.press.target = if down { 1.0 } else { 0.0 };
        fx.press.step(dt, 420.0, 8.6);
        let released = fx.was_down && !down;
        if (released || clicked) && enabled && (hovered || clicked) {
            fx.ring_at = Some(now);
        }
        fx.was_down = down;
        if let Some(at) = fx.ring_at {
            if now.duration_since(at).as_secs_f32() >= 0.46 {
                fx.ring_at = None;
            }
        }
        fx.clone()
    });
    if !fx.press.settled(0.001, 0.02) || fx.ring_at.is_some() {
        crate::perf::request_anim(&context);
    }
    let press = fx.press.pos.clamp(-0.6, 1.0);
    let visual = rect.shrink(press * 1.5);
    let hover_t = context.animate_bool_with_time(id.with("hover"), enabled && hovered, 0.15);
    let (fill, stroke_color) = if accent {
        let time = context.input(|input| input.time) as f32;
        let breathe = 0.55 + 0.45 * (time * 3.2).sin();
        (
            Color32::from_white_alpha((16.0 + 14.0 * breathe) as u8),
            Color32::from_rgba_unmultiplied(129, 140, 248, (110.0 + 110.0 * breathe) as u8),
        )
    } else {
        let base = if active { 28.0 } else { resting as f32 };
        let press_target = if active { 38.0 } else { 32.0 };
        let alpha = (base + 12.0 * hover_t + (press_target - (base + 12.0 * hover_t)) * press)
            .clamp(0.0, 255.0) as u8;
        let alpha = if enabled { alpha } else { (base * 0.45) as u8 };
        let stroke_base = if active { 40.0 } else { 22.0 };
        let stroke_hover = if active { 55.0 } else { 45.0 };
        let stroke_alpha =
            (stroke_base + (stroke_hover - stroke_base) * hover_t).clamp(0.0, 255.0) as u8;
        let stroke_alpha = if enabled {
            stroke_alpha
        } else {
            (stroke_base * 0.5) as u8
        };
        (
            Color32::from_white_alpha(alpha),
            Color32::from_white_alpha(stroke_alpha),
        )
    };
    let painter = ui.painter();
    painter.rect_filled(visual, CornerRadius::same(radius), fill);
    let dark = (press * 44.0).clamp(0.0, 44.0) as u8;
    if dark > 1 {
        painter.rect_filled(
            visual,
            CornerRadius::same(radius),
            Color32::from_black_alpha(dark),
        );
    }
    painter.rect_stroke(
        visual.shrink(0.5),
        CornerRadius::same(radius),
        Stroke::new(1.0, stroke_color),
        egui::epaint::StrokeKind::Inside,
    );
    if let Some(at) = fx.ring_at {
        let elapsed = now.duration_since(at).as_secs_f32();
        let progress = (elapsed / 0.46).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - progress) * (1.0 - progress) * (1.0 - progress);
        let max_radius = (rect.width().max(rect.height()) * 0.62 + 6.0).clamp(12.0, 72.0);
        let radius_now = 4.0 + max_radius * ease;
        let fade = (1.0 - progress) * (1.0 - progress);
        let alpha = (fade * 185.0) as u8;
        if alpha > 2 {
            painter.circle_stroke(
                rect.center(),
                radius_now,
                Stroke::new(
                    4.0,
                    Color32::from_rgba_unmultiplied(170, 225, 255, (alpha as f32 * 0.28) as u8),
                ),
            );
            painter.circle_stroke(
                rect.center(),
                radius_now,
                Stroke::new(1.3, Color32::from_rgba_unmultiplied(235, 248, 255, alpha)),
            );
        }
    }
    let cursor = if accent || enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    };
    (response.on_hover_cursor(cursor), visual)
}

#[allow(clippy::too_many_arguments)]
pub fn glass_button(
    ui: &mut egui::Ui,
    salt: &str,
    content: BtnContent,
    size: Vec2,
    radius: u8,
    active: bool,
    resting: u8,
    accent: bool,
    font_size: f32,
    text_color: Color32,
    enabled: bool,
) -> egui::Response {
    let (response, rect) = glass_frame(ui, size, radius, salt, active, resting, accent, enabled);
    let painter = ui.painter();
    match content {
        BtnContent::Icon(kind, color) => draw_icon(painter, rect, kind, color),
        BtnContent::Text(label) => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(font_size),
                if enabled {
                    text_color
                } else {
                    scaled_alpha(text_color, 0.5)
                },
            );
        }
    }
    response
}

pub fn icon_button(
    ui: &mut egui::Ui,
    salt: &str,
    kind: IconKind,
    active: bool,
    color: Color32,
) -> egui::Response {
    glass_button(
        ui,
        salt,
        BtnContent::Icon(kind, color),
        Vec2::new(BTN, BTN),
        8,
        active,
        12,
        false,
        12.0,
        C_TEXT,
        true,
    )
}

pub fn chip_button(ui: &mut egui::Ui, label: &str, active: bool, salt: &str) -> egui::Response {
    let w = text_width(ui, label, 11.0) + 16.0;
    glass_button(
        ui,
        salt,
        BtnContent::Text(label),
        Vec2::new(w, 24.0),
        8,
        active,
        12,
        false,
        11.0,
        if active { C_TEXT } else { C_MUTE },
        true,
    )
}

pub fn text_button(ui: &mut egui::Ui, label: &str, salt: &str) -> egui::Response {
    text_button_enabled(ui, label, salt, true)
}

pub fn text_button_enabled(
    ui: &mut egui::Ui,
    label: &str,
    salt: &str,
    enabled: bool,
) -> egui::Response {
    let w = text_width(ui, label, 12.0) + 26.0;
    glass_button(
        ui,
        salt,
        BtnContent::Text(label),
        Vec2::new(w, BTN),
        8,
        false,
        22,
        false,
        12.0,
        C_TEXT,
        enabled,
    )
}

pub fn glass_toggle(ui: &mut egui::Ui, value: &mut bool, salt: &str) -> bool {
    let context = ui.ctx().clone();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
    let spring_id = ui.scope_id().with(salt).with("spring");
    let target = if *value { 1.0 } else { 0.0 };
    let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
    let (t_raw, settled) = context.data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(spring_id, || Spring::new(target));
        spring.target = target;
        spring.step(dt, 420.0, 26.0);
        (spring.pos, spring.settled(0.001, 0.02))
    });
    if !settled {
        crate::perf::request_anim(&context);
    }
    let t = t_raw.clamp(0.0, 1.0);
    let knob_t = t_raw.clamp(-0.08, 1.08);
    let painter = ui.painter().clone();
    glass_rect(
        &painter,
        rect,
        8,
        lerp_color(
            Color32::from_white_alpha(14),
            Color32::from_white_alpha(64),
            t,
        ),
        (22.0 + 30.0 * t) as u8,
    );
    painter.circle_filled(
        egui::pos2(rect.left() + 9.0 + knob_t * 16.0, rect.center().y),
        7.0,
        lerp_color(Color32::from_gray(140), Color32::WHITE, t),
    );
    if response.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

pub fn toggle_row(ui: &mut egui::Ui, label: &str, value: &mut bool, salt: &str) -> bool {
    let mut changed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), FIELD_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let label_w = (text_width(ui, label, 12.0) + 10.0).max(LABEL_W);
            row_label_w(ui, label, label_w);
            ui.add_space(6.0);
            changed = glass_toggle(ui, value, salt);
        },
    );
    changed
}

pub fn segmented_control(ui: &mut egui::Ui, tab: &mut u8) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, BTN), Sense::hover());
    let seg_w = width / 3.0;
    let dt = ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05));
    let target_x = *tab as f32 * seg_w;
    let spring_id = egui::Id::unique("segmented_pill_spring");
    let (pos_x, vel_x, settled) = ui.ctx().data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(spring_id, || Spring::new(target_x));
        spring.target = target_x;
        spring.step(dt, 280.0, 22.0);
        (spring.pos, spring.vel, spring.settled(0.01, 0.05))
    });
    if !settled {
        crate::perf::request_anim(ui.ctx());
    }
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 8, Color32::from_white_alpha(8), 14);
    let base_w = seg_w - 4.0;
    let stretch = (vel_x.abs() * 0.04).clamp(0.0, (seg_w * 0.22).max(0.0));
    let pill_w = (base_w + stretch).min(width - 4.0);
    let center_x = (rect.left() + 2.0 + pos_x + base_w * 0.5).clamp(
        rect.left() + 2.0 + pill_w * 0.5,
        rect.right() - 2.0 - pill_w * 0.5,
    );
    let pill = Rect::from_center_size(
        egui::pos2(center_x, rect.center().y),
        Vec2::new(pill_w, BTN - 4.0),
    );
    glass_rect(&painter, pill, 8, Color32::from_white_alpha(24), 45);
    for (index, label) in ["Whisper", "Редактор LLM", "Система"].iter().enumerate() {
        let center = egui::pos2(rect.left() + seg_w * (index as f32 + 0.5), rect.center().y);
        let active_t = ui.ctx().animate_bool_with_time(
            egui::Id::unique(("seg_tab_color", index)),
            *tab == index as u8,
            0.18,
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.0),
            lerp_color(Color32::from_gray(160), C_TEXT, active_t),
        );
        let seg = Rect::from_min_size(
            egui::pos2(rect.left() + seg_w * index as f32, rect.top()),
            Vec2::new(seg_w, BTN),
        );
        if ui
            .interact(seg, egui::Id::unique(("seg_tab", index)), Sense::click())
            .clicked()
        {
            *tab = index as u8;
        }
    }
}

pub fn text_segmented(
    ui: &mut egui::Ui,
    items: &[&str],
    active: usize,
    salt: &str,
) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, BTN), Sense::hover());
    let count = items.len().max(1) as f32;
    let seg_w = width / count;
    let dt = ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05));
    let target_x = active as f32 * seg_w;
    let spring_id = ui.scope_id().with(salt).with("text_seg_pill");
    let (pos_x, vel_x, settled) = ui.ctx().data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(spring_id, || Spring::new(target_x));
        spring.target = target_x;
        spring.step(dt, 280.0, 22.0);
        (spring.pos, spring.vel, spring.settled(0.01, 0.05))
    });
    if !settled {
        crate::perf::request_anim(ui.ctx());
    }
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 8, Color32::from_white_alpha(8), 14);
    let base_w = seg_w - 4.0;
    let stretch = (vel_x.abs() * 0.04).clamp(0.0, (seg_w * 0.22).max(0.0));
    let pill_w = (base_w + stretch).min(width - 4.0);
    let center_x = (rect.left() + 2.0 + pos_x + base_w * 0.5).clamp(
        rect.left() + 2.0 + pill_w * 0.5,
        rect.right() - 2.0 - pill_w * 0.5,
    );
    let pill = Rect::from_center_size(
        egui::pos2(center_x, rect.center().y),
        Vec2::new(pill_w, BTN - 4.0),
    );
    glass_rect(&painter, pill, 8, Color32::from_white_alpha(24), 45);
    let mut clicked = None;
    for (index, label) in items.iter().enumerate() {
        let center = egui::pos2(rect.left() + seg_w * (index as f32 + 0.5), rect.center().y);
        let active_t = ui.ctx().animate_bool_with_time(
            ui.scope_id().with(salt).with(("text_seg_color", index)),
            active == index,
            0.18,
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.0),
            lerp_color(Color32::from_gray(160), C_TEXT, active_t),
        );
        let seg = Rect::from_min_size(
            egui::pos2(rect.left() + seg_w * index as f32, rect.top()),
            Vec2::new(seg_w, BTN),
        );
        if ui
            .interact(
                seg,
                ui.scope_id().with(salt).with(("text_seg_hit", index)),
                Sense::click(),
            )
            .clicked()
        {
            clicked = Some(index);
        }
    }
    clicked
}

pub fn mini_segmented(
    ui: &mut egui::Ui,
    items: &[(&str, &str, IconKind)],
    active: usize,
    salt: &str,
) -> Option<usize> {
    let width = ui.available_width();
    let count = items.len().max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, BTN), Sense::hover());
    let seg_w = width / count;
    let dt = ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05));
    let target_x = active as f32 * seg_w;
    let spring_id = ui.scope_id().with(salt).with("mini_pill");
    let (pos_x, vel_x, settled) = ui.ctx().data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(spring_id, || Spring::new(target_x));
        spring.target = target_x;
        spring.step(dt, 280.0, 22.0);
        (spring.pos, spring.vel, spring.settled(0.01, 0.05))
    });
    if !settled {
        crate::perf::request_anim(ui.ctx());
    }
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 8, Color32::from_white_alpha(8), 14);
    let base_w = seg_w - 4.0;
    let stretch = (vel_x.abs() * 0.04).clamp(0.0, (seg_w * 0.22).max(0.0));
    let pill_w = (base_w + stretch).min(width - 4.0);
    let center_x = (rect.left() + 2.0 + pos_x + base_w * 0.5).clamp(
        rect.left() + 2.0 + pill_w * 0.5,
        rect.right() - 2.0 - pill_w * 0.5,
    );
    let pill = Rect::from_center_size(
        egui::pos2(center_x, rect.center().y),
        Vec2::new(pill_w, BTN - 4.0),
    );
    glass_rect(&painter, pill, 8, Color32::from_white_alpha(24), 45);
    let mut clicked = None;
    for (index, (label, hover, icon)) in items.iter().enumerate() {
        let seg_center = egui::pos2(rect.left() + seg_w * (index as f32 + 0.5), rect.center().y);
        let text_w = text_width(ui, label, 11.0);
        let content_w = 16.0 + 4.0 + text_w;
        let icon_rect = Rect::from_center_size(
            egui::pos2(seg_center.x - content_w * 0.5 + 8.0, seg_center.y),
            Vec2::new(16.0, 16.0),
        );
        let active_t = ui.ctx().animate_bool_with_time(
            ui.scope_id().with(salt).with(("mini_color", index)),
            active == index,
            0.18,
        );
        let color = lerp_color(Color32::from_gray(160), C_TEXT, active_t);
        draw_icon(&painter, icon_rect, *icon, color);
        painter.text(
            egui::pos2(icon_rect.right() + 4.0, seg_center.y),
            Align2::LEFT_CENTER,
            *label,
            FontId::proportional(11.0),
            color,
        );
        let seg = Rect::from_min_size(
            egui::pos2(rect.left() + seg_w * index as f32, rect.top()),
            Vec2::new(seg_w, BTN),
        );
        let response = ui.interact(seg, ui.scope_id().with(salt).with(index), Sense::click());
        let response = if hover.is_empty() {
            response
        } else {
            response.on_hover_text(*hover)
        };
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

pub fn text_width(ui: &egui::Ui, label: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(
            label.to_string(),
            FontId::proportional(size),
            Color32::WHITE,
        )
        .size()
        .x
}

pub fn draw_spinner(painter: &egui::Painter, center: Pos2, radius: f32, time: f32, color: Color32) {
    let steps = 22usize;
    let start = time * 5.0 - std::f32::consts::FRAC_PI_2;
    let span = 4.4f32;
    for index in 0..steps {
        let a0 = start + span * index as f32 / steps as f32;
        let a1 = start + span * (index as f32 + 1.0) / steps as f32;
        let fade = (index as f32 + 1.0) / steps as f32;
        let alpha = (color.a() as f32 * fade) as u8;
        painter.line_segment(
            [
                center + Vec2::new(a0.cos() * radius, a0.sin() * radius),
                center + Vec2::new(a1.cos() * radius, a1.sin() * radius),
            ],
            Stroke::new(
                1.5,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
            ),
        );
    }
}
