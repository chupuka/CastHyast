use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};

pub const C_TEXT: Color32 = Color32::from_rgb(240, 240, 245);
pub const C_MUTE: Color32 = Color32::from_gray(165);
pub const C_FAINT: Color32 = Color32::from_gray(140);
pub const C_ICON: Color32 = Color32::from_rgb(228, 228, 235);
pub const C_RED: Color32 = Color32::from_rgb(244, 63, 94);
pub const C_GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const C_BLUE: Color32 = Color32::from_rgb(139, 110, 255);
pub const C_DOT_IDLE: Color32 = Color32::from_rgb(140, 150, 180);
pub const BTN: f32 = 24.0;
pub const FIELD_H: f32 = 24.0;
pub const LABEL_W: f32 = 76.0;
pub const CARD_R: u8 = 16;
pub const CARD_MARGIN: f32 = 0.0;

#[derive(Clone, Copy, PartialEq)]

pub struct ThemeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub primary: Color32,
    pub secondary: Color32,
    pub eq: Color32,
}

pub const THEMES: [ThemeDef; 3] = [
    ThemeDef {
        id: "horizon",
        name: "Матрица",
        primary: Color32::from_rgb(186, 196, 212),
        secondary: Color32::from_rgb(72, 82, 98),
        eq: Color32::from_rgb(232, 238, 248),
    },
    ThemeDef {
        id: "arc",
        name: "Дуга",
        primary: Color32::from_rgb(224, 38, 82),
        secondary: Color32::from_rgb(96, 18, 44),
        eq: Color32::from_rgb(255, 148, 166),
    },
    ThemeDef {
        id: "glow",
        name: "Свечение",
        primary: Color32::from_rgb(72, 163, 255),
        secondary: Color32::from_rgb(29, 86, 216),
        eq: Color32::from_rgb(223, 244, 255),
    },
];

pub fn record_trio(primary: Color32, eq: Color32) -> (Color32, Color32, Color32) {
    let bright = lerp_color(primary, eq, 0.22);
    let deep = Color32::from_rgb(
        (primary.r() as f32 * 0.72) as u8,
        (primary.g() as f32 * 0.72) as u8,
        (primary.b() as f32 * 0.72) as u8,
    );
    let glint = lerp_color(eq, Color32::WHITE, 0.55);
    (bright, deep, glint)
}

pub fn theme_for_id(id: &str) -> ThemeDef {
    THEMES
        .iter()
        .find(|theme| theme.id == id)
        .copied()
        .unwrap_or(THEMES[0])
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

pub fn draw_rounded_image(
    painter: &egui::Painter,
    texture_id: egui::TextureId,
    rect: Rect,
    uv: Rect,
    radius: f32,
    tint: Color32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let corner = egui::CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
    let shape = egui::epaint::RectShape::filled(rect, corner, tint).with_texture(texture_id, uv);
    painter.with_clip_rect(rect).add(shape);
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
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn scaled_alpha(color: Color32, factor: f32) -> Color32 {
    let alpha = (color.a() as f32 * factor.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}
