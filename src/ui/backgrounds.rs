use super::motion::WindowMotion;
use super::nebula::{NebulaBackground, NebulaFrame};
use super::theme::{draw_rounded_image, lerp_color, rounded_mask, CARD_R};
use super::*;
use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};
use std::time::Instant;

pub struct HorizonFrame {
    pub level: f32,
    pub recording: bool,
    pub busy: bool,
    pub flash: f32,
    pub dt: f32,
    pub time: f32,
    pub vel: Vec2,
}

pub struct Backgrounds {
    horizon: HorizonBackground,
    nebula: NebulaBackground,
    pub(crate) motion: WindowMotion,
}

struct HorizonBackground {
    smooth: [f32; 24],
    trail: [f32; 24],
    colors: [Color32; 24],
}

impl Backgrounds {
    pub fn new(context: &egui::Context) -> Self {
        Self {
            horizon: HorizonBackground {
                smooth: [0.14; 24],
                trail: [0.14; 24],
                colors: [Color32::from_rgb(56, 170, 235); 24],
            },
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
        let horizon = &mut self.horizon;
        let level = frame.level.clamp(0.0, 1.0);
        let color_k = 1.0 - (-frame.dt.max(0.001) * 4.5).exp();
        for index in 0..24 {
            let src = index as f32 / 23.0;
            let center_w = 1.0 - (src - 0.5).abs() * 2.0;
            let breath = (0.14
                + 0.02 * (frame.time * 0.7 + index as f32 * 0.55).sin()
                + 0.008 * (frame.time * 1.7 - index as f32 * 0.3).sin())
            .clamp(0.12, 0.16);
            let mut band = sample_bands(bands, src);
            if src > 0.55 {
                let lag = (horizon.trail[index] / 0.85).clamp(0.0, 1.0);
                band = band * 0.62 + lag * 0.38;
            }
            let target = if frame.recording {
                (0.16 + (band * (0.30 + 0.55 * center_w) + level * (0.18 + 0.30 * center_w)) * 0.62)
                    .clamp(0.12, 0.85)
            } else if frame.busy {
                (0.30
                    + 0.10 * (frame.time * 2.0 - index as f32 * 0.5).sin()
                    + 0.06 * (frame.time * 3.3 + index as f32 * 0.25).sin())
                .clamp(0.18, 0.48)
            } else {
                breath
            };
            let slosh = (frame.vel.y * 0.0015).clamp(-0.05, 0.05)
                + (frame.vel.x * 0.001).clamp(-0.04, 0.04) * center_w;
            let target = (target + slosh).clamp(0.05, 0.88);
            let k = if target > horizon.smooth[index] {
                0.35
            } else {
                0.10
            };
            horizon.smooth[index] += (target - horizon.smooth[index]) * k;
            let trail_k = if horizon.smooth[index] > horizon.trail[index] {
                0.16
            } else {
                0.05
            };
            horizon.trail[index] += (horizon.smooth[index] - horizon.trail[index]) * trail_k;
            let idle = lerp_color(primary, secondary, src);
            let target_color = if frame.recording {
                lerp_color(
                    idle,
                    lerp_color(
                        Color32::from_rgb(255, 127, 80),
                        Color32::from_rgb(245, 158, 11),
                        src,
                    ),
                    0.55 + 0.35 * level,
                )
            } else if frame.busy {
                lerp_color(
                    idle,
                    lerp_color(
                        Color32::from_rgb(167, 139, 250),
                        Color32::from_rgb(124, 58, 237),
                        src,
                    ),
                    0.75,
                )
            } else if frame.flash > 0.01 {
                lerp_color(
                    idle,
                    Color32::from_rgb(16, 185, 129),
                    (frame.flash * 0.5).clamp(0.0, 1.0),
                )
            } else {
                idle
            };
            horizon.colors[index] = lerp_color(horizon.colors[index], target_color, color_k);
        }
        let main_alpha = if frame.recording {
            30.0 + 18.0 * level
        } else if frame.busy {
            42.0
        } else {
            34.0
        };
        let mut pale = [Color32::BLACK; 24];
        for index in 0..24 {
            pale[index] = lerp_color(horizon.colors[index], Color32::from_rgb(205, 225, 255), 0.5);
        }
        let painter = ui.painter().clone().with_clip_rect(rect);
        painter.rect_filled(
            rect,
            CornerRadius::same(CARD_R),
            Color32::from_rgb(13, 14, 19),
        );
        painter.add(ribbon(
            rect,
            &horizon.smooth,
            &horizon.colors,
            main_alpha,
            1.0,
        ));
        painter.add(ribbon(rect, &horizon.trail, &pale, main_alpha * 0.45, 1.28));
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
        let time = ui.ctx().input(|input| input.time) as f32;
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
                time,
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

fn ribbon(
    rect: Rect,
    heights: &[f32; 24],
    colors: &[Color32; 24],
    alpha: f32,
    scale: f32,
) -> egui::epaint::Mesh {
    let mut mesh = egui::epaint::Mesh {
        indices: Vec::with_capacity(23 * 6),
        vertices: Vec::with_capacity(48),
        texture_id: egui::TextureId::default(),
    };
    for index in 0..24 {
        let src = index as f32 / 23.0;
        let x = rect.left() + rect.width() * src;
        let h = (heights[index] * scale).clamp(0.04, 0.92) * rect.height();
        let bottom = egui::pos2(x, rect.bottom());
        let top = egui::pos2(x, rect.bottom() - h);
        let mask = rounded_mask(bottom, rect, 16.0);
        let bottom_color = colors[index];
        mesh.vertices.push(egui::epaint::Vertex {
            pos: bottom,
            uv: Pos2::ZERO,
            color: Color32::from_rgba_unmultiplied(
                bottom_color.r(),
                bottom_color.g(),
                bottom_color.b(),
                (alpha * mask).clamp(0.0, 255.0) as u8,
            ),
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: top,
            uv: Pos2::ZERO,
            color: Color32::TRANSPARENT,
        });
    }
    for index in 0..23 {
        let a = (index * 2) as u32;
        mesh.indices
            .extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    mesh
}

pub(crate) fn draw_grain(painter: &egui::Painter, rect: Rect, noise_id: egui::TextureId) {
    let uv = Rect::from_min_size(
        Pos2::ZERO,
        Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
    );
    draw_rounded_image(painter, noise_id, rect, uv, CARD_R as f32, Color32::WHITE);
}
