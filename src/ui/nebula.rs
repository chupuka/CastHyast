use super::backgrounds::draw_grain;
use super::theme::{lerp_color, rounded_clips, smooth01};
use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};
use std::time::{Duration, Instant};

pub struct NebulaFrame {
    pub level: f32,
    pub recording: bool,
    pub busy: bool,
    pub flash: f32,
    pub vel: Vec2,
}

pub(crate) struct NebulaBackground {
    texture: TextureHandle,
    pixels: Vec<Color32>,
    flow_time: f32,
    last_draw: Option<Instant>,
    last_set: Option<Instant>,
    envelope: f32,
    was_recording: bool,
    shock_started_at: Option<Instant>,
}

impl NebulaBackground {
    pub(crate) fn new(context: &egui::Context) -> Self {
        let image = egui::ColorImage::filled([64, 48], Color32::from_rgb(13, 14, 19));
        Self {
            texture: context.load_texture("nebula", image, egui::TextureOptions::LINEAR),
            pixels: vec![Color32::from_rgb(13, 14, 19); 64 * 48],
            flow_time: 0.0,
            last_draw: None,
            last_set: None,
            envelope: 0.0,
            was_recording: false,
            shock_started_at: None,
        }
    }

    pub(crate) fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: NebulaFrame,
        noise_id: egui::TextureId,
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
        let target = if frame.recording {
            frame.level.clamp(0.0, 1.0)
        } else if frame.busy {
            0.32
        } else {
            0.0
        };
        let k = if target > self.envelope { 0.35 } else { 0.10 };
        self.envelope += (target - self.envelope) * k;
        if frame.recording && !self.was_recording {
            self.shock_started_at = Some(now);
        }
        self.was_recording = frame.recording;
        let shock_active = self
            .shock_started_at
            .map(|at| at.elapsed().as_secs_f32() < 0.9)
            .unwrap_or(false);
        if !shock_active {
            self.shock_started_at = None;
        }
        let speed = if frame.recording {
            0.65 + self.envelope * 1.5
        } else if frame.busy {
            1.1
        } else {
            0.5
        };
        self.flow_time += dt * speed;
        let interval_ready = self
            .last_set
            .map(|at| now.duration_since(at) >= Duration::from_millis(33))
            .unwrap_or(true);
        if frame.recording || frame.busy || frame.flash > 0.01 || shock_active || interval_ready {
            self.rebuild(&frame);
            let image = egui::ColorImage::new([64, 48], self.pixels.clone());
            self.texture.set(image, egui::TextureOptions::LINEAR);
            self.last_set = Some(now);
        }
        let painter = ui.painter().clone();
        let full_uv = Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0));
        for clip in rounded_clips(rect) {
            painter.clone().with_clip_rect(clip).image(
                self.texture.id(),
                rect,
                full_uv,
                Color32::WHITE,
            );
        }
        draw_grain(&painter, rect, noise_id);
    }

    fn rebuild(&mut self, frame: &NebulaFrame) {
        let env = self.envelope;
        let t = self.flow_time;
        let spread = 0.45 + 0.85 * env;
        let slosh_x = (frame.vel.x * 0.0009).clamp(-0.05, 0.05);
        let slosh_y = (frame.vel.y * 0.0009).clamp(-0.05, 0.05);
        let bright = if frame.recording {
            0.30 + 0.45 * env
        } else if frame.busy {
            0.34
        } else {
            0.22
        };
        let third = if frame.recording {
            lerp_color(
                Color32::from_rgb(124, 58, 237),
                Color32::from_rgb(225, 29, 72),
                (0.35 + 0.65 * env).clamp(0.0, 1.0),
            )
        } else {
            Color32::from_rgb(124, 58, 237)
        };
        let rx = 0.30 + 0.34 * env;
        let ry = rx * 0.78;
        let fields: [(f32, f32, f32, f32, Color32, f32); 3] = [
            (
                0.5 + slosh_x + (t * 0.31).sin() * 0.16 * spread,
                0.5 + slosh_y + (t * 0.23 + 1.3).cos() * 0.13 * spread,
                rx,
                ry,
                Color32::from_rgb(79, 70, 229),
                bright,
            ),
            (
                0.5 + slosh_x + (t * 0.27 + 2.1).cos() * 0.20 * spread,
                0.5 + slosh_y + (t * 0.37 + 0.6).sin() * 0.15 * spread,
                rx * 0.85,
                ry * 0.85,
                Color32::from_rgb(14, 165, 233),
                bright * 0.85,
            ),
            (
                0.5 + slosh_x + (t * 0.19 + 4.0).sin() * 0.18 * spread,
                0.5 + slosh_y + (t * 0.43 + 0.7).sin() * 0.16 * spread,
                rx * 0.72,
                ry * 0.72,
                third,
                bright * (0.70 + 0.30 * env),
            ),
        ];
        let shock_p = self
            .shock_started_at
            .map(|at| (at.elapsed().as_secs_f32() / 0.9).clamp(0.0, 1.0));
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let u = ((index % 64) as f32 + 0.5) / 64.0;
            let v = ((index / 64) as f32 + 0.5) / 48.0;
            let mut r = 13.0f32;
            let mut g = 14.0f32;
            let mut b = 19.0f32;
            let mut total = 0.0f32;
            for (cx, cy, frx, fry, col, strength) in fields {
                let dx = (u - cx) / frx;
                let dy = (v - cy) / fry;
                let f = (-2.0 * (dx * dx + dy * dy)).exp() * strength;
                total += f;
                r += col.r() as f32 * f;
                g += col.g() as f32 * f;
                b += col.b() as f32 * f;
            }
            if let Some(p) = shock_p {
                if p < 1.0 {
                    let dist = ((u - 0.5) * (u - 0.5) + (v - 0.5) * (v - 0.5)).sqrt();
                    let ring_r = 0.08 + p * 0.72;
                    let ring = (-((dist - ring_r) * (dist - ring_r)) / 0.004).exp()
                        * (1.0 - p)
                        * (1.0 - p)
                        * 0.45;
                    r += 255.0 * ring;
                    g += 150.0 * ring;
                    b += 160.0 * ring;
                }
            }
            if frame.flash > 0.01 {
                let m = frame.flash.clamp(0.0, 1.0) * total.min(1.2) * 0.55;
                r += 16.0 * m;
                g += 185.0 * m;
                b += 129.0 * m;
            }
            let dx = u - 0.5;
            let dy = v - 0.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let vignette = 1.0 - 0.45 * smooth01((dist - 0.42) / 0.65);
            *pixel = Color32::from_rgb(
                (r * vignette).clamp(0.0, 255.0) as u8,
                (g * vignette).clamp(0.0, 255.0) as u8,
                (b * vignette).clamp(0.0, 255.0) as u8,
            );
        }
    }
}
