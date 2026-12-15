use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};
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
pub const CARD_MARGIN: f32 = 6.0;

#[derive(Clone, Copy, PartialEq)]

pub struct ThemeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub primary: Color32,
    pub secondary: Color32,
    pub eq: Color32,
}

pub const THEMES: [ThemeDef; 4] = [
    ThemeDef {
        id: "classic",
        name: "Классика",
        primary: Color32::from_rgb(59, 47, 99),
        secondary: Color32::from_rgb(30, 78, 95),
        eq: Color32::from_rgb(165, 185, 235),
    },
    ThemeDef {
        id: "liquid",
        name: "Жидкость",
        primary: Color32::from_rgb(124, 158, 255),
        secondary: Color32::from_rgb(79, 70, 229),
        eq: Color32::from_rgb(165, 180, 252),
    },
    ThemeDef {
        id: "horizon",
        name: "Горизонт",
        primary: Color32::from_rgb(34, 211, 238),
        secondary: Color32::from_rgb(99, 102, 241),
        eq: Color32::from_rgb(125, 211, 252),
    },
    ThemeDef {
        id: "nebula",
        name: "Туманность",
        primary: Color32::from_rgb(79, 70, 229),
        secondary: Color32::from_rgb(14, 165, 233),
        eq: Color32::from_rgb(244, 114, 182),
    },
];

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

pub struct LiquidFrame {
    pub level: f32,
    pub recording: bool,
    pub recognizing: bool,
    pub flash: f32,
    pub vel: Vec2,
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
}

impl LiquidBackground {
    pub fn new(context: &egui::Context) -> Self {
        let image = egui::ColorImage::filled([64, 48], Color32::BLACK);
        let texture = context.load_texture("liquid", image, egui::TextureOptions::LINEAR);
        Self {
            texture,
            noise: make_noise(context),
            pixels: vec![Color32::BLACK; 64 * 48],
            flow_time: 0.0,
            last_draw: None,
            last_set: None,
            sent_primary: Color32::BLACK,
            sent_secondary: Color32::BLACK,
        }
    }

    pub fn noise_id(&self) -> egui::TextureId {
        self.noise.id()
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
            self.rebuild(primary, secondary, &frame);
            let image = egui::ColorImage::new([64, 48], self.pixels.clone());
            self.texture.set(image, egui::TextureOptions::LINEAR);
            self.last_set = Some(now);
            self.sent_primary = primary;
            self.sent_secondary = secondary;
        }
        let painter = ui.painter().clone().with_clip_rect(rect);
        let full_uv = Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0));
        draw_rounded_image(
            &painter,
            self.texture.id(),
            rect,
            full_uv,
            CARD_R as f32,
            Color32::WHITE,
        );
        let noise_uv = Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
        );
        draw_rounded_image(
            &painter,
            self.noise.id(),
            rect,
            noise_uv,
            CARD_R as f32,
            Color32::WHITE,
        );
    }

    fn rebuild(&mut self, primary: Color32, secondary: Color32, frame: &LiquidFrame) {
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
        let slosh_x = (frame.vel.x * 0.0012).clamp(-0.10, 0.10);
        let slosh_y = (frame.vel.y * 0.0012).clamp(-0.10, 0.10);
        let base = Color32::from_rgb(13, 14, 19);
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let x = index % 64;
            let y = index / 64;
            let u = (x as f32 + 0.5) / 64.0;
            let v = (y as f32 + 0.5) / 48.0;
            let wx = u
                + slosh_x
                + 0.16 * (v * 9.42 + t * 1.9).sin()
                + 0.10 * ((u + v) * 16.0 - t * 1.3).sin();
            let wy = v
                + slosh_y
                + 0.16 * (u * 8.17 - t * 1.6).cos()
                + 0.10 * ((u - v) * 12.0 + t * 1.1).sin();
            let field1 = (wx * 12.57 + t * 2.3 + 1.7 * (wy * 9.42 - t * 1.4).sin()).sin();
            let field2 = (wy * 10.68 - t * 1.9 + 1.7 * (wx * 8.17 + t * 1.2).cos()).sin();
            let i1 = smooth01(0.5 + 0.5 * field1).powf(1.4);
            let i2 = smooth01(0.5 + 0.5 * field2).powf(1.4);
            let mut col = lerp_color(base, eff_primary, (i1 * 0.30 * boost).clamp(0.0, 1.0));
            col = lerp_color(col, eff_secondary, (i2 * 0.24 * boost).clamp(0.0, 1.0));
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
    }
}

pub(crate) fn smooth01(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn rounded_outline(rect: Rect, radius: f32, segments: usize) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    let mut points = Vec::with_capacity(4 * (segments + 1));
    let corners = [
        (
            egui::pos2(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
        (
            egui::pos2(rect.right() - r, rect.top() + r),
            std::f32::consts::PI * 1.5,
            std::f32::consts::TAU,
        ),
        (
            egui::pos2(rect.right() - r, rect.bottom() - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            egui::pos2(rect.left() + r, rect.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
    ];
    for (center, start, end) in corners {
        for step in 0..=segments {
            let angle = start + (end - start) * step as f32 / segments as f32;
            points.push(center + Vec2::new(angle.cos() * r, angle.sin() * r));
        }
    }
    points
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
    let segments = 10usize;
    let feather = 1.0f32;
    let inner = rounded_outline(rect, radius, segments);
    let outer = rounded_outline(rect.expand(feather), radius + feather, segments);
    let count = inner.len();
    let mut mesh = egui::epaint::Mesh {
        indices: Vec::with_capacity(count * 9),
        vertices: Vec::with_capacity(1 + count * 2),
        texture_id,
    };
    let uv_at = |point: Pos2| {
        let u = ((point.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let v = ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        egui::pos2(uv.left() + uv.width() * u, uv.top() + uv.height() * v)
    };
    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: uv_at(center),
        color: tint,
    });
    for point in &inner {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *point,
            uv: uv_at(*point),
            color: tint,
        });
    }
    let edge = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 0);
    for point in &outer {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: *point,
            uv: uv_at(*point),
            color: edge,
        });
    }
    for index in 0..count {
        let next = (index + 1) % count;
        let a = 1 + index as u32;
        let b = 1 + next as u32;
        let c = 1 + count as u32 + index as u32;
        let d = 1 + count as u32 + next as u32;
        mesh.indices.extend_from_slice(&[0, a, b]);
        mesh.indices.extend_from_slice(&[a, c, d, a, d, b]);
    }
    painter.with_clip_rect(rect).add(mesh);
}

pub fn rounded_contains(point: Pos2, rect: Rect, radius: f32) -> bool {
    let center = rect.center();
    let half = rect.size() * 0.5 - Vec2::splat(radius);
    let dx = (point.x - center.x).abs() - half.x;
    let dy = (point.y - center.y).abs() - half.y;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    let signed_distance = (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - radius;
    signed_distance <= 0.01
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
