use super::motion::WindowMotion;
use super::nebula::{NebulaBackground, NebulaFrame};
use super::theme::{draw_rounded_image, lerp_color, rounded_mask, CARD_R};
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
        let image = egui::ColorImage::filled([64, 48], Color32::from_rgb(9, 11, 18));
        Self {
            texture: context.load_texture("horizon", image, egui::TextureOptions::LINEAR),
            pixels: vec![Color32::from_rgb(9, 11, 18); 64 * 48],
            flow_time: 0.0,
            last_set: None,
            envelope: 0.0,
        }
    }

    fn horizon_y(
        u: f32,
        t: f32,
        env: f32,
        level: f32,
        recording: bool,
        busy: bool,
        band: f32,
        slosh_y: f32,
    ) -> f32 {
        let center_w = 1.0 - (u - 0.5).abs() * 2.0;
        let mut y = 0.66 - 0.05 * center_w;
        y += 0.008 * (u * 9.42 + t * 0.7).sin() + 0.005 * (u * 12.0 - t * 1.3).sin();
        if busy {
            y += 0.018 * (u * 9.0 - t * 2.2).sin();
        }
        if recording {
            y += (band - 0.18) * 0.06 * center_w - 0.03 * env - 0.02 * level;
        }
        y + slosh_y
    }

    #[allow(clippy::too_many_arguments)]
    fn rebuild(
        &mut self,
        bands: &[f32; 36],
        primary: Color32,
        secondary: Color32,
        frame: &HorizonFrame,
    ) {
        let env = self.envelope;
        let t = self.flow_time;
        let level = frame.level.clamp(0.0, 1.0);
        let breath = 0.5 + 0.5 * (t * 0.6).sin();
        let halo_strength = if frame.recording {
            0.55 + 0.55 * env
        } else if frame.busy {
            0.7
        } else {
            0.45 + 0.12 * breath
        };
        let below_strength = if frame.recording {
            0.5 + 0.5 * env
        } else if frame.busy {
            0.65
        } else {
            0.45
        };
        let slosh_y = (frame.vel.y * 0.00004).clamp(-0.015, 0.015);
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let u = ((index % 64) as f32 + 0.5) / 64.0;
            let v = ((index / 64) as f32 + 0.5) / 48.0;
            let band = if frame.recording {
                sample_bands(bands, u)
            } else {
                0.0
            };
            let y_h = Self::horizon_y(u, t, env, level, frame.recording, frame.busy, band, slosh_y);
            let d = v - y_h;
            let dist = d.abs();
            let mut col = lerp_color(
                Color32::from_rgb(9, 11, 18),
                Color32::from_rgb(15, 17, 30),
                v,
            );
            let haze = (-(v / 0.4).powi(2)).exp() * 0.10;
            col = lerp_color(col, secondary, haze);
            if d > 0.0 {
                let below = (-(d / 0.30).powi(2)).exp() * below_strength;
                col = lerp_color(col, secondary, (below * 0.85).clamp(0.0, 1.0));
            }
            let sweep = 0.5 + 0.5 * (u * 7.0 - t * 1.1).sin();
            let halo_amp = halo_strength * (0.82 + 0.30 * sweep);
            let halo = (-(dist / 0.11).powi(2)).exp() * halo_amp;
            col = lerp_color(col, primary, (halo * 0.8).clamp(0.0, 1.0));
            if frame.flash > 0.001 {
                col = lerp_color(
                    col,
                    Color32::from_rgb(16, 185, 129),
                    (frame.flash * 0.4).clamp(0.0, 1.0),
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

    #[allow(clippy::too_many_arguments)]
    pub fn draw_horizon(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        bands: &[f32; 36],
        primary: Color32,
        secondary: Color32,
        frame: HorizonFrame,
        noise_id: egui::TextureId,
    ) {
        let now = Instant::now();
        let level = frame.level.clamp(0.0, 1.0);
        let target = if frame.recording {
            level
        } else if frame.busy {
            0.4
        } else {
            0.0
        };
        let k = if target > self.horizon.envelope {
            0.35
        } else {
            0.10
        };
        self.horizon.envelope += (target - self.horizon.envelope) * k;
        let speed = if frame.recording {
            0.65 + self.horizon.envelope * 1.5
        } else if frame.busy {
            1.1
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
            self.horizon.rebuild(bands, primary, secondary, &frame);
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
        let env = self.horizon.envelope;
        let t = self.horizon.flow_time;
        let breath = 0.5 + 0.5 * (t * 0.6).sin();
        let core_strength = if frame.recording {
            0.95 + 0.5 * env
        } else if frame.busy {
            0.9
        } else {
            0.72 + 0.18 * breath
        };
        let core_base = if frame.recording {
            lerp_color(
                primary,
                Color32::from_rgb(255, 166, 88),
                (0.3 + 0.4 * env).clamp(0.0, 1.0),
            )
        } else if frame.busy {
            lerp_color(primary, Color32::from_rgb(167, 139, 250), 0.55)
        } else {
            primary
        };
        let core_color = lerp_color(core_base, Color32::from_rgb(165, 243, 252), 0.55);
        let slosh_y = (frame.vel.y * 0.00004).clamp(-0.015, 0.015);
        let samples = 72usize;
        let point_at = |index: usize| {
            let u = index as f32 / (samples - 1) as f32 * 0.98 + 0.01;
            let band = if frame.recording {
                sample_bands(bands, u)
            } else {
                0.0
            };
            let y_frac = HorizonBackground::horizon_y(
                u,
                t,
                env,
                level,
                frame.recording,
                frame.busy,
                band,
                slosh_y,
            );
            egui::pos2(
                rect.left() + u * rect.width(),
                rect.top() + y_frac * rect.height(),
            )
        };
        for index in 0..samples - 1 {
            let p0 = point_at(index);
            let p1 = point_at(index + 1);
            if rounded_mask(p0, rect, CARD_R as f32) <= 0.02
                || rounded_mask(p1, rect, CARD_R as f32) <= 0.02
            {
                continue;
            }
            let u_mid = (index as f32 + 0.5) / (samples - 1) as f32 * 0.98 + 0.01;
            let sweep = 0.5 + 0.5 * (u_mid * 7.0 - t * 1.1).sin();
            let mut boost = 0.82 + 0.30 * sweep;
            if frame.recording {
                let center_w = 1.0 - (u_mid - 0.5).abs() * 2.0;
                boost *= 0.7 + 0.7 * sample_bands(bands, u_mid) * center_w + 0.3 * env;
            }
            let glow_alpha = (30.0 * core_strength * boost).clamp(0.0, 255.0) as u8;
            let mid_alpha = (110.0 * core_strength * boost).clamp(0.0, 255.0) as u8;
            let core_alpha = (235.0 * core_strength * boost).clamp(0.0, 255.0) as u8;
            painter.line_segment(
                [p0, p1],
                Stroke::new(
                    9.0,
                    Color32::from_rgba_unmultiplied(
                        core_base.r(),
                        core_base.g(),
                        core_base.b(),
                        glow_alpha,
                    ),
                ),
            );
            painter.line_segment(
                [p0, p1],
                Stroke::new(
                    3.5,
                    Color32::from_rgba_unmultiplied(
                        core_base.r(),
                        core_base.g(),
                        core_base.b(),
                        mid_alpha,
                    ),
                ),
            );
            painter.line_segment(
                [p0, p1],
                Stroke::new(
                    1.6,
                    Color32::from_rgba_unmultiplied(
                        core_color.r(),
                        core_color.g(),
                        core_color.b(),
                        core_alpha,
                    ),
                ),
            );
        }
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
        let bands = self.wave_levels;
        let noise_id = self.liquid.noise_id();
        let level = self.current_level;
        let vel = self.backgrounds.motion.vel + self.backgrounds.motion.slosh;
        let recording = matches!(self.status, Status::Recording);
        let busy = matches!(self.status, Status::Busy(_));
        self.backgrounds.draw_horizon(
            ui,
            rect,
            &bands,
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

fn sample_bands(bands: &[f32; 36], src: f32) -> f32 {
    let pos = src.clamp(0.0, 1.0) * 35.0;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(35);
    let frac = pos - lo as f32;
    bands[lo] * (1.0 - frac) + bands[hi] * frac
}

pub(crate) fn draw_grain(painter: &egui::Painter, rect: Rect, noise_id: egui::TextureId) {
    let uv = Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
    );
    draw_rounded_image(painter, noise_id, rect, uv, CARD_R as f32, Color32::WHITE);
}
