use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};

pub const C_TEXT: Color32 = Color32::from_rgb(240, 240, 245);
pub const C_MUTE: Color32 = Color32::from_gray(165);
pub const C_FAINT: Color32 = Color32::from_gray(140);
pub const C_ICON: Color32 = Color32::from_rgb(228, 228, 235);
pub const C_RED: Color32 = Color32::from_rgb(244, 63, 94);
pub const C_GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const C_BLUE: Color32 = Color32::from_rgb(139, 110, 255);
pub const C_DOT_IDLE: Color32 = Color32::from_rgb(140, 150, 180);
pub const BTN: f32 = 28.0;
pub const FIELD_H: f32 = 28.0;
pub const LABEL_W: f32 = 100.0;
pub const CARD_R: u8 = 16;

#[derive(Clone, Copy, PartialEq)]
pub enum IconKind {
    Mic,
    Stop,
    Gear,
    Close,
    TrayDown,
    Eye,
    EyeSlash,
    Clipboard,
    Check,
}

pub enum BtnContent<'a> {
    Icon(IconKind, Color32),
    Text(&'a str),
}

fn glass_rect(painter: &egui::Painter, rect: Rect, radius: u8, fill: Color32, stroke_alpha: u8) {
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

pub fn update_button(ui: &mut egui::Ui, label: &str, salt: &str) -> egui::Response {
    let w = text_width(ui, label, 12.0) + 26.0;
    glass_button(
        ui,
        salt,
        BtnContent::Text(label),
        Vec2::new(w, 26.0),
        8,
        false,
        12,
        true,
        12.0,
        Color32::from_rgb(235, 238, 255),
        true,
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
            row_label(ui, label);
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

pub fn draw_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let center = rect.center();
    match kind {
        IconKind::Mic => {
            painter.rect_stroke(
                Rect::from_center_size(center + Vec2::new(0.0, -1.8), Vec2::new(6.0, 9.0)),
                CornerRadius::same(3),
                Stroke::new(1.35, color),
                egui::epaint::StrokeKind::Inside,
            );
            let arc_center = center + Vec2::new(0.0, -0.5);
            let mut previous = None;
            for step in 0..=10 {
                let angle = (15.0 + step as f32 * 15.0).to_radians();
                let point = arc_center + Vec2::new(angle.cos() * 4.8, angle.sin() * 4.8);
                if let Some(prev) = previous {
                    icon_line(painter, prev, point, 1.35, color);
                }
                previous = Some(point);
            }
            icon_line(
                painter,
                center + Vec2::new(0.0, 4.3),
                center + Vec2::new(0.0, 6.2),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-3.6, 6.2),
                center + Vec2::new(3.6, 6.2),
                1.35,
                color,
            );
        }
        IconKind::Stop => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(9.0, 9.0)),
                CornerRadius::same(2),
                color,
            );
        }
        IconKind::Gear => {
            painter.circle_stroke(center, 3.1, Stroke::new(1.35, color));
            for tooth in 0..8 {
                let angle = (tooth as f32 * 45.0 + 22.5).to_radians();
                let dir = Vec2::new(angle.cos(), angle.sin());
                icon_line(painter, center + dir * 4.4, center + dir * 6.0, 1.35, color);
            }
        }
        IconKind::TrayDown => {
            icon_line(
                painter,
                center + Vec2::new(0.0, -5.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-3.5, -1.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(3.5, -1.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 2.8),
                center + Vec2::new(-5.0, 5.0),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(5.0, 2.8),
                center + Vec2::new(5.0, 5.0),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 5.0),
                center + Vec2::new(5.0, 5.0),
                1.35,
                color,
            );
        }
        IconKind::Close => {
            icon_line(
                painter,
                center + Vec2::new(-5.0, -5.0),
                center + Vec2::new(5.0, 5.0),
                1.3,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 5.0),
                center + Vec2::new(5.0, -5.0),
                1.3,
                color,
            );
        }
        IconKind::Eye | IconKind::EyeSlash => {
            let mut previous_top = None;
            let mut previous_bottom = None;
            for step in 0..=8 {
                let f = step as f32 / 8.0;
                let x = -6.0 + 12.0 * f;
                let bulge = (f * std::f32::consts::PI).sin();
                let top = center + Vec2::new(x, -2.4 * bulge);
                let bottom = center + Vec2::new(x, 2.1 * bulge);
                if let Some(prev) = previous_top {
                    icon_line(painter, prev, top, 1.35, color);
                }
                if let Some(prev) = previous_bottom {
                    icon_line(painter, prev, bottom, 1.35, color);
                }
                previous_top = Some(top);
                previous_bottom = Some(bottom);
            }
            painter.circle_filled(center, 1.9, color);
            if kind == IconKind::EyeSlash {
                icon_line(
                    painter,
                    center + Vec2::new(-5.5, 4.2),
                    center + Vec2::new(5.5, -4.2),
                    1.25,
                    color,
                );
            }
        }
        IconKind::Clipboard => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.0, 11.0)),
                CornerRadius::same(2),
                Stroke::new(1.35, color),
                egui::epaint::StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, -5.0), Vec2::new(5.0, 3.0)),
                CornerRadius::same(1),
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-2.5, -1.0),
                center + Vec2::new(2.5, -1.0),
                1.2,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-2.5, 1.8),
                center + Vec2::new(1.5, 1.8),
                1.2,
                color,
            );
        }
        IconKind::Check => {
            icon_line(
                painter,
                center + Vec2::new(-4.2, 0.0),
                center + Vec2::new(-1.2, 2.8),
                1.6,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-1.2, 2.8),
                center + Vec2::new(4.2, -3.2),
                1.6,
                color,
            );
        }
    }
}

fn icon_line(painter: &egui::Painter, a: Pos2, b: Pos2, width: f32, color: Color32) {
    painter.line_segment([a, b], Stroke::new(width, color));
    painter.circle_filled(a, width / 2.0, color);
    painter.circle_filled(b, width / 2.0, color);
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

pub fn make_noise(context: &egui::Context) -> TextureHandle {
    let mut pixels = Vec::with_capacity(128 * 128 * 4);
    let mut state: u32 = 0x2545_F491;
    for _ in 0..128 * 128 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let value = if state % 100 < 55 { 235 } else { 16 };
        let alpha = (6 + (state >> 8) % 5) as u8;
        pixels.extend_from_slice(&[value, value, value, alpha]);
    }
    context.load_texture(
        "noise",
        egui::ColorImage::from_rgba_unmultiplied([128, 128], &pixels),
        egui::TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            minification: egui::TextureFilter::Nearest,
            wrap_mode: egui::TextureWrapMode::Repeat,
            mipmap_mode: None,
        },
    )
}

pub fn rounded_rect_point(rect: Rect, radius: f32, t: f32) -> Pos2 {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let hw = (rect.width() - 2.0 * r).max(0.0);
    let hv = (rect.height() - 2.0 * r).max(0.0);
    let qa = std::f32::consts::FRAC_PI_2 * r;
    let total = 2.0 * hw + 2.0 * hv + 4.0 * qa;
    if total <= 0.0 {
        return rect.center();
    }
    let mut d = t.rem_euclid(1.0) * total;
    if d < hw {
        return egui::pos2(rect.left() + r + d, rect.top());
    }
    d -= hw;
    if d < qa {
        let a = -std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return egui::pos2(rect.right() - r, rect.top() + r) + Vec2::new(a.cos() * r, a.sin() * r);
    }
    d -= qa;
    if d < hv {
        return egui::pos2(rect.right(), rect.top() + r + d);
    }
    d -= hv;
    if d < qa {
        let a = d / r.max(0.001);
        return egui::pos2(rect.right() - r, rect.bottom() - r)
            + Vec2::new(a.cos() * r, a.sin() * r);
    }
    d -= qa;
    if d < hw {
        return egui::pos2(rect.right() - r - d, rect.bottom());
    }
    d -= hw;
    if d < qa {
        let a = std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return egui::pos2(rect.left() + r, rect.bottom() - r)
            + Vec2::new(a.cos() * r, a.sin() * r);
    }
    d -= qa;
    if d < hv {
        return egui::pos2(rect.left(), rect.bottom() - r - d);
    }
    d -= hv;
    let a = std::f32::consts::PI + d / r.max(0.001);
    egui::pos2(rect.left() + r, rect.top() + r) + Vec2::new(a.cos() * r, a.sin() * r)
}

pub fn rounded_mask(point: Pos2, rect: Rect, radius: f32) -> f32 {
    let center = rect.center();
    let half = rect.size() * 0.5 - Vec2::splat(radius);
    let dx = (point.x - center.x).abs() - half.x;
    let dy = (point.y - center.y).abs() - half.y;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    let signed_distance = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - radius;
    ((-signed_distance) / 3.0).clamp(0.0, 1.0)
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

pub fn scaled_alpha(color: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * factor.clamp(0.0, 1.0)) as u8,
    )
}

pub fn proxy_badge(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 15.0), Sense::hover());
    let painter = ui.painter().clone();
    glass_rect(&painter, rect, 7, Color32::from_white_alpha(13), 32);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "PROXY",
        FontId::monospace(8.5),
        Color32::from_rgba_unmultiplied(190, 200, 220, 205),
    );
}

pub fn row_label(ui: &mut egui::Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_W, FIELD_H), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::from_gray(175),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn glass_input(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
    mut show: Option<&mut bool>,
    slot: &mut Option<egui::Id>,
    salt: &str,
) -> bool {
    let mut changed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), FIELD_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            row_label(ui, label);
            ui.add_space(6.0);
            let visible_now = show.as_ref().map(|flag| **flag).unwrap_or(false);
            let right_pad = if show.is_some() { 50.0 } else { 28.0 };
            let field_w = ui.available_width().max(60.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(field_w, FIELD_H), Sense::hover());
            let painter = ui.painter().clone();
            painter.rect_filled(rect, CornerRadius::same(7), Color32::from_black_alpha(75));
            let paste_event_text = ui.ctx().input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            });
            let ctrl_v_pressed = ui.ctx().input(|input| {
                (input.modifiers.command || (input.modifiers.ctrl && !input.modifiers.alt))
                    && input.key_pressed(egui::Key::V)
            });
            let field_id = ui.make_persistent_id(salt);
            let inner = Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, rect.top() + 5.0),
                egui::pos2(rect.right() - right_pad, rect.bottom() - 5.0),
            );
            let secondary_released = ui.ctx().input(|input| {
                input
                    .pointer
                    .button_released(egui::PointerButton::Secondary)
                    && input
                        .pointer
                        .interact_pos()
                        .map(|pos| inner.contains(pos))
                        .unwrap_or(false)
            });
            let response = ui.put(
                inner,
                egui::TextEdit::singleline(value)
                    .id(field_id)
                    .font(FontId::proportional(12.0))
                    .hint_text(hint.to_string())
                    .password(password && !visible_now)
                    .frame(egui::Frame::NONE)
                    .align(Align2::LEFT_CENTER),
            );
            *slot = Some(response.id);
            changed = response.changed();
            if response.clicked() || response.secondary_clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                response.request_focus();
            }
            let secondary_clicked = response.secondary_clicked() || secondary_released;
            let focused = response.has_focus() || response.clicked();
            let want_clipboard = (focused || secondary_clicked)
                && (ctrl_v_pressed
                    || secondary_clicked
                    || (paste_event_text.is_some() && !changed));
            if want_clipboard {
                if let Some(text) = crate::platform::get_trimmed() {
                    *value = text;
                    reset_text_state(ui.ctx(), response.id, value.chars().count());
                    changed = true;
                }
            } else if focused && paste_event_text.is_some() && changed {
                let trimmed = value.trim().to_string();
                if trimmed != *value {
                    *value = trimmed;
                    reset_text_state(ui.ctx(), response.id, value.chars().count());
                }
            }
            let focus_t = ui.ctx().animate_bool_with_time(
                ui.scope_id().with(salt).with("focus"),
                response.has_focus(),
                0.15,
            );
            painter.rect_stroke(
                rect.shrink(0.5),
                CornerRadius::same(7),
                Stroke::new(
                    1.0,
                    Color32::from_white_alpha((24.0 + 46.0 * focus_t) as u8),
                ),
                egui::epaint::StrokeKind::Inside,
            );
            let buttons: &[(f32, bool)] = if show.is_some() {
                &[(12.0, true), (34.0, false)]
            } else {
                &[(12.0, false)]
            };
            for &(offset, is_eye) in buttons {
                let btn_rect = Rect::from_center_size(
                    egui::pos2(rect.right() - offset, rect.center().y),
                    Vec2::new(18.0, 18.0),
                );
                let btn_resp = ui.interact(
                    btn_rect,
                    ui.scope_id()
                        .with(salt)
                        .with(if is_eye { "eye" } else { "paste" }),
                    Sense::click(),
                );
                let hover_t = ui.ctx().animate_bool_with_time(
                    ui.scope_id()
                        .with(salt)
                        .with(if is_eye { "eye_hover" } else { "paste_hover" }),
                    btn_resp.hovered(),
                    0.15,
                );
                glass_rect(
                    &painter,
                    btn_rect,
                    6,
                    Color32::from_white_alpha((12.0 + 14.0 * hover_t) as u8),
                    (22.0 + 23.0 * hover_t) as u8,
                );
                let kind = if is_eye {
                    if show.as_ref().map(|flag| **flag).unwrap_or(false) {
                        IconKind::Eye
                    } else {
                        IconKind::EyeSlash
                    }
                } else {
                    IconKind::Clipboard
                };
                draw_icon(&painter, btn_rect, kind, Color32::from_rgb(205, 205, 215));
                if btn_resp.clicked() {
                    if is_eye {
                        if let Some(flag) = show.as_mut() {
                            **flag = !**flag;
                        }
                    } else {
                        if let Some(text) = crate::platform::get_trimmed() {
                            *value = text;
                            reset_text_state(ui.ctx(), response.id, value.chars().count());
                            changed = true;
                        }
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                        response.request_focus();
                    }
                }
            }
        },
    );
    changed
}

pub fn reset_text_state(context: &egui::Context, id: egui::Id, char_count: usize) {
    let mut state = egui::widgets::text_edit::TextEditState::default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(char_count),
        )));
    state.store(context, id);
}

pub fn section_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width();
    let response = egui::Frame::NONE
        .fill(Color32::from_black_alpha(85))
        .stroke(Stroke::new(1.0, Color32::from_black_alpha(110)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(10.0));
            add(ui)
        });
    let rect = response.response.rect;
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 12.0, rect.top() + 0.5),
            egui::pos2(rect.right() - 12.0, rect.top() + 0.5),
        ],
        Stroke::new(1.0, Color32::from_white_alpha(20)),
    );
    response.inner
}

pub fn section_caption(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).strong().color(C_FAINT));
    ui.add_space(6.0);
}
