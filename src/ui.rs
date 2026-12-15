use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};
use std::time::{Duration, Instant};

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

#[derive(Clone, Copy)]
pub struct AnimDef {
    pub id: &'static str,
    pub name: &'static str,
    pub primary: Color32,
    pub secondary: Color32,
    pub eq: Color32,
}

pub const ANIMS: [AnimDef; 4] = [
    AnimDef {
        id: "liquid",
        name: "Жидкость",
        primary: Color32::from_rgb(124, 158, 255),
        secondary: Color32::from_rgb(79, 70, 229),
        eq: Color32::from_rgb(165, 180, 252),
    },
    AnimDef {
        id: "ripples",
        name: "Квантовая рябь",
        primary: Color32::from_rgb(56, 189, 248),
        secondary: Color32::from_rgb(3, 105, 161),
        eq: Color32::from_rgb(125, 211, 252),
    },
    AnimDef {
        id: "aurora",
        name: "Северное сияние",
        primary: Color32::from_rgb(52, 211, 153),
        secondary: Color32::from_rgb(139, 92, 246),
        eq: Color32::from_rgb(167, 243, 208),
    },
    AnimDef {
        id: "grid",
        name: "Кибер-матрица",
        primary: Color32::from_rgb(34, 197, 94),
        secondary: Color32::from_rgb(21, 128, 61),
        eq: Color32::from_rgb(134, 239, 172),
    },
];

pub fn anim_for_id(id: &str) -> AnimDef {
    ANIMS
        .iter()
        .find(|anim| anim.id == id)
        .copied()
        .unwrap_or(ANIMS[0])
}

pub fn animate_color(context: &egui::Context, id: egui::Id, target: Color32) -> Color32 {
    let r = context.animate_value_with_time(id.with("r"), target.r() as f32, 0.4);
    let g = context.animate_value_with_time(id.with("g"), target.g() as f32, 0.4);
    let b = context.animate_value_with_time(id.with("b"), target.b() as f32, 0.4);
    Color32::from_rgb(
        r.clamp(0.0, 255.0) as u8,
        g.clamp(0.0, 255.0) as u8,
        b.clamp(0.0, 255.0) as u8,
    )
}

pub fn anim_chip(ui: &mut egui::Ui, anim: &AnimDef, active: bool) -> egui::Response {
    let width = text_width(ui, anim.name, 11.0) + 34.0;
    let (response, rect) = glass_frame(
        ui,
        Vec2::new(width, 22.0),
        6,
        anim.id,
        active,
        12,
        false,
        true,
    );
    let painter = ui.painter();
    let center = egui::pos2(rect.left() + 11.0, rect.center().y);
    painter.circle_filled(center, 4.0, anim.primary);
    painter.circle_filled(
        center + Vec2::new(-1.2, -1.2),
        1.4,
        Color32::from_white_alpha(130),
    );
    painter.text(
        egui::pos2(rect.left() + 19.0, rect.center().y),
        Align2::LEFT_CENTER,
        anim.name,
        FontId::proportional(11.0),
        if active { C_TEXT } else { C_MUTE },
    );
    response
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

pub fn update_action_button(
    ui: &mut egui::Ui,
    label: &str,
    salt: &str,
    accent: bool,
    downloading: bool,
    progress: f32,
) -> egui::Response {
    let width = text_width(ui, label, 12.0) + 42.0;
    let (response, rect) =
        glass_frame(ui, Vec2::new(width, 26.0), 8, salt, false, 22, accent, true);
    let painter = ui.painter().clone();
    if downloading {
        let fill_w = rect.width() * progress.clamp(0.0, 1.0);
        let fill_rect =
            Rect::from_min_max(rect.min, egui::pos2(rect.left() + fill_w, rect.bottom()));
        painter.clone().with_clip_rect(rect).rect_filled(
            fill_rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(129, 140, 248, 55),
        );
    }
    let icon_center = egui::pos2(rect.left() + 14.0, rect.center().y);
    let time = ui.ctx().input(|input| input.time) as f32;
    if downloading {
        draw_spinner(
            &painter,
            icon_center,
            6.0,
            time,
            Color32::from_rgb(235, 238, 255),
        );
    } else {
        draw_icon(
            &painter,
            Rect::from_center_size(icon_center, Vec2::new(16.0, 16.0)),
            IconKind::TrayDown,
            Color32::from_rgb(235, 238, 255),
        );
    }
    painter.text(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        Color32::from_rgb(235, 238, 255),
    );
    response
}

pub fn status_badge(painter: &egui::Painter, rect: Rect, ok: bool, label: &str, fade: f32) {
    let fade = fade.clamp(0.0, 1.0);
    let (fill, stroke_color, text_color) = if ok {
        (
            Color32::from_rgba_unmultiplied(16, 185, 129, (30.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(16, 185, 129, (175.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(52, 224, 170, (255.0 * fade) as u8),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(244, 63, 94, (28.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(244, 63, 94, (170.0 * fade) as u8),
            Color32::from_rgba_unmultiplied(253, 164, 175, (255.0 * fade) as u8),
        )
    };
    painter.rect_filled(rect, CornerRadius::same(8), fill);
    painter.rect_stroke(
        rect.shrink(0.5),
        CornerRadius::same(8),
        Stroke::new(1.0, stroke_color),
        egui::epaint::StrokeKind::Inside,
    );
    let center_y = rect.center().y;
    let text_x = if ok {
        let left = rect.left() + 8.0;
        let points = [
            egui::pos2(left, center_y + 0.5),
            egui::pos2(left + 3.5, center_y + 3.5),
            egui::pos2(left + 8.0, center_y - 3.0),
        ];
        painter.line_segment([points[0], points[1]], Stroke::new(1.6, text_color));
        painter.line_segment([points[1], points[2]], Stroke::new(1.6, text_color));
        rect.center().x + 6.0
    } else {
        rect.center().x
    };
    painter.text(
        egui::pos2(text_x, center_y),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        text_color,
    );
}

pub struct LiquidFrame {
    pub anim: AnimDef,
    pub level: f32,
    pub recording: bool,
    pub recognizing: bool,
    pub flash: f32,
}

pub struct AuroraParticle {
    x: f32,
    speed: f32,
    size: f32,
    phase: f32,
}

pub struct LiquidBackground {
    texture: TextureHandle,
    noise: TextureHandle,
    pixels: Vec<Color32>,
    flow_time: f32,
    last_draw: Option<Instant>,
    last_set: Option<Instant>,
    sent_primary: Color32,
    sent_secondary: Color32,
    pulses: Vec<[f32; 3]>,
    particles: Vec<AuroraParticle>,
    particle_time: f32,
    last_pulse_flow: f32,
}

impl LiquidBackground {
    pub fn new(context: &egui::Context) -> Self {
        let image = egui::ColorImage::filled([64, 48], Color32::BLACK);
        let texture = context.load_texture("liquid", image, egui::TextureOptions::LINEAR);
        let mut seed: u32 = 0x2545_F491;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut particles: Vec<AuroraParticle> = Vec::with_capacity(36);
        for _ in 0..36 {
            particles.push(AuroraParticle {
                x: rnd(),
                speed: 0.05 + rnd() * 0.10,
                size: 0.6 + rnd() * 1.4,
                phase: rnd(),
            });
        }
        Self {
            texture,
            noise: make_noise(context),
            pixels: vec![Color32::BLACK; 64 * 48],
            flow_time: 0.0,
            last_draw: None,
            last_set: None,
            sent_primary: Color32::BLACK,
            sent_secondary: Color32::BLACK,
            pulses: Vec::new(),
            particles,
            particle_time: 0.0,
            last_pulse_flow: -10.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        primary: Color32,
        secondary: Color32,
        frame: LiquidFrame,
    ) {
        if rect.width() < 20.0 || rect.height() < 20.0 {
            return;
        }
        let now = Instant::now();
        let dt = self
            .last_draw
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(0.016);
        self.last_draw = Some(now);
        let level = frame.level.clamp(0.0, 1.0);
        let speed = if frame.recording {
            1.0 + level * 2.2
        } else if frame.recognizing {
            1.35
        } else {
            1.0
        };
        self.flow_time += dt * speed;
        let particle_speed = if frame.recording {
            0.25 + 1.8 * level
        } else if frame.recognizing {
            0.6
        } else {
            0.10
        };
        self.particle_time += dt * particle_speed;
        if frame.recording && level > 0.20 && self.flow_time - self.last_pulse_flow > 0.45 {
            self.last_pulse_flow = self.flow_time;
            let jitter = (self.pulses.len() as f32 * 0.618).fract();
            self.pulses.push([
                (jitter - 0.5) * 0.6,
                ((jitter * 1.7).fract() - 0.5) * 0.4,
                self.flow_time,
            ]);
            if self.pulses.len() > 14 {
                self.pulses.remove(0);
            }
        }
        self.pulses.retain(|pulse| self.flow_time - pulse[2] < 2.8);
        let anim_changed = primary != self.sent_primary || secondary != self.sent_secondary;
        let interval_ready = self
            .last_set
            .map(|at| now.duration_since(at) >= Duration::from_millis(33))
            .unwrap_or(true);
        if frame.recording
            || frame.recognizing
            || frame.flash > 0.01
            || anim_changed
            || interval_ready
        {
            self.rebuild(
                primary,
                secondary,
                &frame,
                rect.width() / rect.height().max(1.0),
            );
            let image = egui::ColorImage::new([64, 48], self.pixels.clone());
            self.texture.set(image, egui::TextureOptions::LINEAR);
            self.last_set = Some(now);
            self.sent_primary = primary;
            self.sent_secondary = secondary;
        }
        let painter = ui.painter().clone();
        let clips = rounded_clips(rect);
        let full_uv = Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0));
        for clip in clips {
            painter.clone().with_clip_rect(clip).image(
                self.texture.id(),
                rect,
                full_uv,
                Color32::WHITE,
            );
        }
        let noise_uv = Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
        );
        for clip in clips {
            painter.clone().with_clip_rect(clip).image(
                self.noise.id(),
                rect,
                noise_uv,
                Color32::WHITE,
            );
        }
    }

    fn rebuild(&mut self, primary: Color32, secondary: Color32, frame: &LiquidFrame, aspect: f32) {
        let level = frame.level.clamp(0.0, 1.0);
        let mut eff_primary = primary;
        let mut eff_secondary = secondary;
        if frame.recording {
            let k = 0.30 + 0.35 * level;
            eff_primary = lerp_color(primary, Color32::from_rgb(244, 63, 94), k);
            eff_secondary = lerp_color(secondary, Color32::from_rgb(245, 158, 11), k);
        }
        let boost = if frame.recognizing { 1.3 } else { 1.0 };
        let t = self.flow_time * 0.14;
        let base = Color32::from_rgb(13, 14, 19);
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let x = index % 64;
            let y = index / 64;
            let u = (x as f32 + 0.5) / 64.0;
            let v = (y as f32 + 0.5) / 48.0;
            let corrected_x = (u - 0.5) * aspect;
            let corrected_y = v - 0.5;
            let center_dist = (corrected_x * corrected_x + corrected_y * corrected_y).sqrt();
            let mut col = match frame.anim.id {
                "ripples" => {
                    let mut ring = 0.0f32;
                    for pulse in &self.pulses {
                        let age = self.flow_time - pulse[2];
                        let radius = age * 0.45;
                        let pdx = corrected_x - pulse[0];
                        let pdy = corrected_y - pulse[1];
                        let pdist = (pdx * pdx + pdy * pdy).sqrt();
                        let band = (pdist - radius) * (pdist - radius) / 0.0018;
                        ring += (-band).exp() * (-age * 1.1).exp();
                    }
                    let lattice = (0.5
                        + 0.5 * (u * 42.0 + 1.5 * (v * 20.0 - self.flow_time * 1.3).sin()).sin())
                        * (0.5 + 0.5 * (v * 36.0 - self.flow_time * 1.1).cos().sin());
                    let glow = (-(center_dist * center_dist) / 0.02).exp() * (0.35 + 0.65 * level);
                    let mut mixed =
                        lerp_color(base, eff_primary, (ring * 0.55 * boost).clamp(0.0, 1.0));
                    mixed = lerp_color(
                        mixed,
                        eff_secondary,
                        (lattice * 0.16 * boost).clamp(0.0, 1.0),
                    );
                    lerp_color(mixed, eff_primary, (glow * 0.30).clamp(0.0, 1.0))
                }
                "aurora" => {
                    let mut mixed = base;
                    for band in 0..3usize {
                        let k = band as f32;
                        let cy = 0.28
                            + 0.18 * k
                            + 0.07 * (u * 3.0 + self.flow_time * (0.35 + 0.15 * k) + k * 2.1).sin();
                        let dyv = v - cy;
                        let band_i = (-(dyv * dyv) / 0.0035).exp()
                            * (0.55
                                + 0.45
                                    * (u * 8.0 - self.flow_time * (0.8 + 0.3 * k) + k * 1.7).sin());
                        let band_color = if band == 0 {
                            eff_primary
                        } else if band == 1 {
                            eff_secondary
                        } else {
                            lerp_color(eff_primary, eff_secondary, 0.5)
                        };
                        mixed =
                            lerp_color(mixed, band_color, (band_i * 0.45 * boost).clamp(0.0, 1.0));
                    }
                    mixed
                }
                "grid" => {
                    let fx = (x % 4) as f32 / 4.0 - 0.5;
                    let fy = (y % 4) as f32 / 4.0 - 0.5;
                    let dot_dist = (fx * fx + fy * fy).sqrt();
                    let dot = ((0.42 - dot_dist) / 0.42).clamp(0.0, 1.0);
                    let ring_r = (self.flow_time * 0.45).rem_euclid(2.2);
                    let ring_band = center_dist - ring_r;
                    let ring = (-(ring_band * ring_band) / 0.02).exp();
                    let brightness = dot * (0.18 + ring * (0.8 + 1.2 * level) * boost);
                    let mixed = lerp_color(base, eff_primary, (brightness * 0.55).clamp(0.0, 1.0));
                    lerp_color(
                        mixed,
                        eff_secondary,
                        (ring * dot * 0.45 * boost).clamp(0.0, 1.0),
                    )
                }
                _ => {
                    let wx = u
                        + 0.16 * (v * 9.42 + t * 1.9).sin()
                        + 0.10 * ((u + v) * 16.0 - t * 1.3).sin();
                    let wy = v
                        + 0.16 * (u * 8.17 - t * 1.6).cos()
                        + 0.10 * ((u - v) * 12.0 + t * 1.1).sin();
                    let field1 = (wx * 12.57 + t * 2.3 + 1.7 * (wy * 9.42 - t * 1.4).sin()).sin();
                    let field2 = (wy * 10.68 - t * 1.9 + 1.7 * (wx * 8.17 + t * 1.2).cos()).sin();
                    let i1 = smooth01(0.5 + 0.5 * field1).powf(1.4);
                    let i2 = smooth01(0.5 + 0.5 * field2).powf(1.4);
                    let mut mixed =
                        lerp_color(base, eff_primary, (i1 * 0.30 * boost).clamp(0.0, 1.0));
                    mixed = lerp_color(mixed, eff_secondary, (i2 * 0.24 * boost).clamp(0.0, 1.0));
                    mixed
                }
            };
            if frame.flash > 0.001 {
                col = lerp_color(
                    col,
                    Color32::from_rgb(16, 185, 129),
                    (frame.flash * 0.4).clamp(0.0, 1.0),
                );
            }
            let dx = u - 0.5;
            let dy = v - 0.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let vignette = 1.0 - 0.45 * smooth01((dist - 0.42) / 0.65);
            *pixel = Color32::from_rgb(
                (col.r() as f32 * vignette).clamp(0.0, 255.0) as u8,
                (col.g() as f32 * vignette).clamp(0.0, 255.0) as u8,
                (col.b() as f32 * vignette).clamp(0.0, 255.0) as u8,
            );
        }
        if frame.anim.id == "aurora" {
            for particle in &self.particles {
                let cycle = (particle.phase + self.particle_time * particle.speed).fract();
                let py = (1.0 - cycle) * 47.0;
                let px = (particle.x
                    + 0.03 * (self.particle_time * 0.7 + particle.phase * 40.0).sin())
                .clamp(0.0, 1.0)
                    * 63.0;
                let cx = px.round() as i32;
                let cy = py.round() as i32;
                for oy in -1..=1 {
                    for ox in -1..=1 {
                        let tx = cx + ox;
                        let ty = cy + oy;
                        if !(0..64).contains(&tx) || !(0..48).contains(&ty) {
                            continue;
                        }
                        let falloff = (1.0 - ((ox * ox + oy * oy) as f32).sqrt() / 1.8).max(0.0);
                        let strength = (falloff * particle.size * 0.35).clamp(0.0, 1.0);
                        let idx = (ty * 64 + tx) as usize;
                        self.pixels[idx] = lerp_color(
                            self.pixels[idx],
                            Color32::from_rgb(220, 255, 240),
                            strength,
                        );
                    }
                }
            }
        }
    }
}

fn smooth01(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn rounded_clips(rect: Rect) -> [Rect; 5] {
    [
        rect.shrink(16.0),
        Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 16.0)),
        Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - 16.0), rect.max),
        Rect::from_min_max(rect.min, egui::pos2(rect.min.x + 16.0, rect.max.y)),
        Rect::from_min_max(egui::pos2(rect.max.x - 16.0, rect.min.y), rect.max),
    ]
}

pub fn make_noise(context: &egui::Context) -> TextureHandle {
    let mut pixels = Vec::with_capacity(128 * 128 * 4);
    let mut state: u32 = 0x2545_F491;
    for _ in 0..128 * 128 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let value = if state % 100 < 55 { 235 } else { 16 };
        let alpha = (8 + (state >> 8) % 3) as u8;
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
    let width = ui.available_width() - 4.0;
    let response = ui.horizontal(|ui| {
        ui.add_space(2.0);
        egui::Frame::NONE
            .fill(Color32::from_black_alpha(85))
            .stroke(Stroke::new(1.0, Color32::from_black_alpha(110)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width((width - 20.0).max(10.0));
                add(ui)
            })
    });
    let rect = response.inner.response.rect;
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 12.0, rect.top() + 0.5),
            egui::pos2(rect.right() - 12.0, rect.top() + 0.5),
        ],
        Stroke::new(1.0, Color32::from_white_alpha(20)),
    );
    response.inner.inner
}

pub fn section_caption(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(11.0).strong().color(C_FAINT));
    ui.add_space(6.0);
}
