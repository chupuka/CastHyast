use super::icons::{draw_icon, BtnContent, IconKind};
use super::input::row_label_w;
use super::theme::{lerp_color, scaled_alpha, ThemeDef, BTN, C_MUTE, C_TEXT, FIELD_H, LABEL_W};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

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
    if accent {
        let time = context.input(|input| input.time) as f32;
        let breathe = 0.55 + 0.45 * (time * 3.2).sin();
        let painter = ui.painter().clone();
        painter.rect_filled(
            rect,
            CornerRadius::same(radius),
            Color32::from_white_alpha((16.0 + 14.0 * breathe) as u8),
        );
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(radius),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(129, 140, 248, (110.0 + 110.0 * breathe) as u8),
            ),
            egui::epaint::StrokeKind::Inside,
        );
        return (
            response.on_hover_cursor(egui::CursorIcon::PointingHand),
            rect,
        );
    }
    let id = ui.scope_id().with(salt);
    let hover_t =
        context.animate_bool_with_time(id.with("hover"), enabled && response.hovered(), 0.15);
    let press_t = context.animate_bool_with_time(
        id.with("press"),
        enabled && response.is_pointer_button_down_on(),
        0.08,
    );
    let shifted = rect.translate(Vec2::new(0.0, press_t * 0.5));
    let base = if active { 28.0 } else { resting as f32 };
    let press_target = if active { 38.0 } else { 32.0 };
    let alpha = (base + 12.0 * hover_t + ((press_target - (base + 12.0 * hover_t)) * press_t))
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
    glass_rect(
        ui.painter(),
        shifted,
        radius,
        Color32::from_white_alpha(alpha),
        stroke_alpha,
    );
    (
        response.on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        }),
        shifted,
    )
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
        Vec2::new(w, 22.0),
        6,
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
    let t = context.animate_bool_with_time(ui.scope_id().with(salt), *value, 0.18);
    let painter = ui.painter().clone();
    glass_rect(
        &painter,
        rect,
        9,
        lerp_color(
            Color32::from_white_alpha(14),
            Color32::from_white_alpha(64),
            t,
        ),
        (22.0 + 30.0 * t) as u8,
    );
    painter.circle_filled(
        egui::pos2(rect.left() + 9.0 + t * 16.0, rect.center().y),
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
    let current_x =
        ui.ctx()
            .animate_value_with_time(egui::Id::unique("seg_x"), *tab as f32 * seg_w, 0.22);
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 8, Color32::from_white_alpha(8), 14);
    let pill = Rect::from_min_size(
        egui::pos2(rect.left() + current_x + 2.0, rect.top() + 2.0),
        Vec2::new(seg_w - 4.0, 24.0),
    );
    glass_rect(&painter, pill, 6, Color32::from_white_alpha(24), 45);
    for (index, label) in ["Whisper", "Редактор LLM", "Система"].iter().enumerate() {
        let center = egui::pos2(rect.left() + seg_w * (index as f32 + 0.5), rect.center().y);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(12.0),
            if *tab == index as u8 {
                C_TEXT
            } else {
                Color32::from_gray(160)
            },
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

pub fn theme_chip(ui: &mut egui::Ui, theme: &ThemeDef, active: bool) -> egui::Response {
    let width = text_width(ui, theme.name, 11.0) + 28.0;
    let (response, rect) = glass_frame(
        ui,
        Vec2::new(width, 22.0),
        6,
        theme.id,
        active,
        12,
        false,
        true,
    );
    let painter = ui.painter();
    let center = egui::pos2(rect.left() + 11.0, rect.center().y);
    painter.circle_filled(center, 4.0, theme.primary);
    painter.circle_filled(
        center + Vec2::new(-1.2, -1.2),
        1.4,
        Color32::from_white_alpha(130),
    );
    painter.text(
        egui::pos2(rect.left() + 21.0, rect.center().y),
        Align2::LEFT_CENTER,
        theme.name,
        FontId::proportional(11.0),
        if active { C_TEXT } else { C_MUTE },
    );
    response
}
