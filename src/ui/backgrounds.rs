use super::motion::WindowMotion;
use super::nebula::{NebulaBackground, NebulaFrame};
use super::theme::{draw_rounded_image, lerp_color, CARD_R};
use super::*;
use egui::{Color32, Pos2, Rect, TextureHandle, Vec2};
use std::time::{Duration, Instant};

pub struct HorizonFrame {
    pub level: f32,
    pub recording: bool,
    pub busy: bool,
    pub flash: f32,
    pub dt: f32,
    pub vel: Vec2,
}

pub struct Backgrounds {
    horizon: HorizonBackground,
    nebula: NebulaBackground,
    pub(crate) motion: WindowMotion,
}

struct HorizonBackground {
    texture: TextureHandle,
    pixels: Vec<Color32>,
    flow_time: f32,
    last_set: Option<Instant>,
    envelope: f32,
}

impl HorizonBackground {
    fn new(context: &egui::Context) -> Self {
        let base = Color32::from_rgb(12, 13, 16);
        let image = egui::ColorImage::filled([64, 48], base);
        Self {
            texture: context.load_texture("matrix", image, egui::TextureOptions::LINEAR),
            pixels: vec![base; 64 * 48],
            flow_time: 0.0,
            last_set: None,
            envelope: 0.0,
        }
    }

    fn rebuild(
        &mut self,
        primary: Color32,
        secondary: Color32,
        frame: &HorizonFrame,
    ) {
        let env = self.envelope;
        let t = self.flow_time;
        let level = frame.level.clamp(0.0, 1.0);
        let breath = 0.5 + 0.5 * (t * 1.4).sin();
        let glow_strength = if frame.recording {
            0.24 + 0.30 * env + 0.12 * level
        } else if frame.busy {
            0.28
        } else {
            0.15 + 0.04 * breath
        };
        let slosh_y = (frame.vel.y * 0.00004).clamp(-0.015, 0.015);
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let u = ((index % 64) as f32 + 0.5) / 64.0;
            let v = ((index / 64) as f32 + 0.5) / 48.0;
            let center_w = (1.0 - (u - 0.5).abs() * 2.0).clamp(0.0, 1.0);
            let shift_v = (v + slosh_y).clamp(0.0, 1.0);
            let base = Color32::from_rgb(
                (12.0 + 8.0 * shift_v) as u8,
                (13.0 + 9.0 * shift_v) as u8,
                (16.0 + 11.0 * shift_v) as u8,
            );
            let bottom_band = (-((1.04 - shift_v) / 0.30).powi(2)).exp();
            let glow = (bottom_band * (0.62 + 0.38 * center_w) * glow_strength).clamp(0.0, 1.0);
            let mut col = lerp_color(base, secondary, (glow * 1.35).clamp(0.0, 1.0));
            col = lerp_color(col, primary, (glow * glow * 0.35).clamp(0.0, 1.0));
            if frame.flash > 0.001 {
                col = lerp_color(
                    col,
                    Color32::from_rgb(232, 238, 248),
                    (frame.flash * 0.18).clamp(0.0, 1.0),
                );
            }
            *pixel = col;
        }
    }
}

impl Backgrounds {
    pub fn new(context: &egui::Context) -> Self {
        Self {
            horizon: HorizonBackground::new(context),
            nebula: NebulaBackground::new(context),
            motion: WindowMotion::new(),
        }
    }

    pub fn draw_horizon(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        primary: Color32,
        secondary: Color32,
        frame: HorizonFrame,
        noise_id: egui::TextureId,
    ) {
        if rect.width() < 20.0 || rect.height() < 20.0 {
            return;
        }
        let now = Instant::now();
        let target = if frame.recording {
            frame.level.clamp(0.0, 1.0)
        } else if frame.busy {
            0.4
        } else {
            0.0
        };
        let k = if target > self.horizon.envelope { 0.35 } else { 0.10 };
        self.horizon.envelope += (target - self.horizon.envelope) * k;
        let speed = if frame.recording {
            0.8 + self.horizon.envelope * 1.2
        } else if frame.busy {
            1.0
        } else {
            0.5
        };
        self.horizon.flow_time += frame.dt.max(0.001) * speed;
        let interval_ready = self
            .horizon
            .last_set
            .map(|at| now.duration_since(at) >= Duration::from_millis(33))
            .unwrap_or(true);
        if frame.recording || frame.busy || frame.flash > 0.01 || interval_ready {
            self.horizon.rebuild(primary, secondary, &frame);
            let image = egui::ColorImage::new([64, 48], self.horizon.pixels.clone());
            self.horizon
                .texture
                .set(image, egui::TextureOptions::LINEAR);
            self.horizon.last_set = Some(now);
        }
        let painter = ui.painter().clone().with_clip_rect(rect);
        let full_uv = Rect::from_min_size(Pos2::ZERO, Vec2::new(1.0, 1.0));
        draw_rounded_image(
            &painter,
            self.horizon.texture.id(),
            rect,
            full_uv,
            CARD_R as f32,
            Color32::WHITE,
        );
        draw_grain(&painter, rect, noise_id);
    }

    pub fn draw_nebula(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        frame: NebulaFrame,
        noise_id: egui::TextureId,
    ) {
        self.nebula.draw(ui, rect, frame, noise_id);
    }
}

impl CastApp {
    pub(crate) fn sync_background_level(&mut self) -> (f32, f32) {
        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(0.016);
        self.last_frame = Some(now);
        self.frame_dt = dt;
        let level_target = if matches!(self.status, Status::Recording) {
            self.recorder.level()
        } else {
            0.0
        };
        let level_k = if level_target > self.current_level {
            0.35
        } else {
            0.14
        };
        self.current_level += (level_target - self.current_level) * level_k;
        let flash = if matches!(self.status, Status::Done) {
            self.done_at
                .map(|at| 0.85 * (-2.0 * at.elapsed().as_secs_f32()).exp())
                .unwrap_or(0.0)
        } else {
            0.0
        };
        (dt, flash)
    }

    pub(crate) fn draw_horizon_background(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let (dt, flash) = self.sync_background_level();
        let primary = self.anim_primary;
        let secondary = self.anim_secondary;
        let noise_id = self.liquid.noise_id();
        let level = self.current_level;
        let vel = self.backgrounds.motion.vel + self.backgrounds.motion.slosh;
        let recording = matches!(self.status, Status::Recording);
        let busy = matches!(self.status, Status::Busy(_));
        self.backgrounds.draw_horizon(
            ui,
            rect,
            primary,
            secondary,
            HorizonFrame {
                level,
                recording,
                busy,
                flash,
                dt,
                vel,
            },
            noise_id,
        );
    }

    pub(crate) fn draw_nebula_background(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.sync_background_level();
        let raw_level = if matches!(self.status, Status::Recording) {
            self.recorder.level()
        } else {
            0.0
        };
        let flash = if matches!(self.status, Status::Done) {
            self.done_at
                .map(|at| {
                    let progress = (at.elapsed().as_secs_f32() / 0.6).clamp(0.0, 1.0);
                    (1.0 - progress) * (1.0 - progress)
                })
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let noise_id = self.liquid.noise_id();
        let vel = self.backgrounds.motion.vel + self.backgrounds.motion.slosh;
        let recording = matches!(self.status, Status::Recording);
        let busy = matches!(self.status, Status::Busy(_));
        self.backgrounds.draw_nebula(
            ui,
            rect,
            NebulaFrame {
                level: raw_level,
                recording,
                busy,
                flash,
                vel,
            },
            noise_id,
        );
    }
}

pub(crate) fn draw_grain(painter: &egui::Painter, rect: Rect, noise_id: egui::TextureId) {
    let uv = Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
    );
    draw_rounded_image(painter, noise_id, rect, uv, CARD_R as f32, Color32::WHITE);
}
