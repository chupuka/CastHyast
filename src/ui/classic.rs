use super::*;
use crate::ui::Status;
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use std::time::Instant;

impl CastApp {
    pub(crate) fn draw_classic_background(&mut self, ui: &mut egui::Ui, _rect: Rect) {
        let rect = ui.max_rect();
        if rect.width() < 20.0 || rect.height() < 20.0 {
            return;
        }
        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(0.016);
        self.last_frame = Some(now);
        self.frame_dt = dt;
        let speed = match &self.status {
            Status::Busy(_) => 2.1,
            Status::Recording => 1.35,
            _ => 0.65,
        };
        self.bg_phase += dt * speed;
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
        let (target_colors, target_strength) = blob_targets(&self.status, self.current_level);
        let color_k = 1.0 - (-dt * 3.0).exp();
        for index in 0..3 {
            self.blob_colors[index] =
                lerp_color(self.blob_colors[index], target_colors[index], color_k);
            self.blob_strength[index] +=
                (target_strength[index] - self.blob_strength[index]) * color_k;
        }
        let flash = if matches!(self.status, Status::Done) {
            self.done_at
                .map(|at| 0.85 * (-2.0 * at.elapsed().as_secs_f32()).exp())
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let width = rect.width();
        let height = rect.height();
        let center = rect.center();
        let t = self.bg_phase;
        let slosh = self.backgrounds.motion.vel * 1.6;
        let blobs: [(Pos2, f32, Color32, f32); 4] = [
            (
                center
                    + egui::vec2(
                        (t * 0.21).sin() * width * 0.30,
                        (t * 0.17 + 1.7).cos() * height * 0.34,
                    )
                    + slosh * 0.9,
                width * 0.62 * (1.0 + 0.08 * (t * 0.4).sin()),
                self.blob_colors[0],
                self.blob_strength[0],
            ),
            (
                center
                    + egui::vec2(
                        (t * 0.16 + 2.4).cos() * width * 0.32,
                        (t * 0.24 + 0.6).sin() * height * 0.36,
                    )
                    + slosh * 0.65,
                width * 0.55,
                self.blob_colors[1],
                self.blob_strength[1],
            ),
            (
                center
                    + egui::vec2(
                        (t * 0.12 + 4.2).sin() * width * 0.24,
                        (t * 0.29 + 2.9).cos() * height * 0.28,
                    )
                    + slosh * 0.4,
                width * 0.48,
                self.blob_colors[2],
                self.blob_strength[2],
            ),
            (
                center + slosh * 0.5,
                width * 0.72,
                Color32::from_rgb(16, 185, 129),
                flash,
            ),
        ];
        let step = if rect.area() > 250_000.0 { 12.0 } else { 6.0 };
        let cols = ((width / step).ceil() as usize + 1).max(2);
        let rows = ((height / step).ceil() as usize + 1).max(2);
        let mut mesh = egui::epaint::Mesh {
            indices: Vec::with_capacity((cols - 1) * (rows - 1) * 6),
            vertices: Vec::with_capacity(cols * rows),
            texture_id: egui::TextureId::default(),
        };
        for row in 0..rows {
            let py = if row == rows - 1 {
                rect.bottom()
            } else {
                rect.top() + row as f32 * step
            };
            for col in 0..cols {
                let px = if col == cols - 1 {
                    rect.right()
                } else {
                    rect.left() + col as f32 * step
                };
                let point = egui::pos2(px, py);
                let vertical = 1.0 - ((py - rect.top()) / height.max(1.0)).clamp(0.0, 1.0);
                let mut r = 17.0 + 5.0 * vertical;
                let mut g = 17.0 + 5.0 * vertical;
                let mut b = 19.0 + 7.0 * vertical;
                for (blob_center, radius, color, strength) in &blobs {
                    if *strength <= 0.001 {
                        continue;
                    }
                    let dx = px - blob_center.x;
                    let dy = py - blob_center.y;
                    let d2 = (dx * dx + dy * dy) / (radius * radius).max(1.0);
                    if d2 > 4.0 {
                        continue;
                    }
                    let falloff = (-3.0 * d2).exp() * strength;
                    r += color.r() as f32 * falloff;
                    g += color.g() as f32 * falloff;
                    b += color.b() as f32 * falloff;
                }
                let mask = rounded_mask(point, rect, 16.0);
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: point,
                    uv: Pos2::ZERO,
                    color: Color32::from_rgba_unmultiplied(
                        r.clamp(0.0, 255.0) as u8,
                        g.clamp(0.0, 255.0) as u8,
                        b.clamp(0.0, 255.0) as u8,
                        (255.0 * mask) as u8,
                    ),
                });
            }
        }
        for row in 0..rows - 1 {
            for col in 0..cols - 1 {
                let a = (row * cols + col) as u32;
                let b_index = a + 1;
                let c = a + cols as u32;
                let d = c + 1;
                mesh.indices
                    .extend_from_slice(&[a, b_index, c, b_index, d, c]);
            }
        }
        let painter = ui.painter().clone();
        painter.add(mesh);
        let noise_id = self.liquid.noise_id();
        {
            let uv = Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
            );
            let clips = [
                rect.shrink(16.0),
                Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 16.0)),
                Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - 16.0), rect.max),
                Rect::from_min_max(rect.min, egui::pos2(rect.min.x + 16.0, rect.max.y)),
                Rect::from_min_max(egui::pos2(rect.max.x - 16.0, rect.min.y), rect.max),
            ];
            for clip in clips {
                painter
                    .clone()
                    .with_clip_rect(clip)
                    .image(noise_id, rect, uv, Color32::WHITE);
            }
        }
    }

    pub(crate) fn draw_wave_classic(&mut self, ui: &mut egui::Ui) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.clamp(0.001, 0.033);
        let bars = 36usize;
        let spacing = rect.width() / bars as f32;
        let bar_width = (spacing * 0.42).max(2.0);
        let center_y = rect.center().y;
        let painter = ui.painter().clone();
        painter.line_segment(
            [
                egui::pos2(rect.left(), center_y),
                egui::pos2(rect.right(), center_y),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(18)),
        );
        for index in 0..bars {
            let edge_pos = (index as f32 - 17.5) / 17.5;
            let target = match &self.status {
                Status::Recording => {
                    let lvl = self.current_level;
                    let edge = edge_pos.abs();
                    let voice = lvl * (0.30 + 0.60 * (1.0 - edge));
                    let phase = 0.07 * (time * 3.1 - index as f32 * 0.6).sin() * edge;
                    let idle =
                        0.05 * (1.0 - lvl) * (0.5 + 0.5 * (time * 1.8 + index as f32 * 0.45).sin());
                    (voice + phase + idle).clamp(0.02, 1.0)
                }
                Status::Busy(_) => {
                    0.30 + 0.30 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin())
                }
                _ => {
                    0.10 + 0.05 * (time * 1.5 + index as f32 * 0.55).sin()
                        + 0.02 * (time * 2.3 - index as f32).sin()
                }
            };
            let envelope = 0.45 + 0.55 * (1.0 - edge_pos * edge_pos);
            let target = (target * envelope).clamp(0.03, 1.0);
            let stiffness = 90.0 + edge_pos.abs() * 90.0;
            let damping = 2.0 * (0.45 + 0.35 * edge_pos.abs()) * stiffness.sqrt();
            if matches!(self.status, Status::Recording) {
                let k = if target > self.wave_levels[index] {
                    0.35
                } else {
                    0.14
                };
                self.wave_levels[index] += (target - self.wave_levels[index]) * k;
            } else {
                let force =
                    (target - self.wave_levels[index]) * stiffness - self.wave_vel[index] * damping;
                self.wave_vel[index] += force * dt;
                self.wave_levels[index] += self.wave_vel[index] * dt;
            }
            if self.wave_levels[index] < 0.0 {
                self.wave_levels[index] = 0.0;
                self.wave_vel[index] = self.wave_vel[index].max(0.0);
            }
            if self.wave_levels[index] > 1.0 {
                self.wave_levels[index] = 1.0;
                self.wave_vel[index] = self.wave_vel[index].min(0.0);
            }
            let level = self.wave_levels[index].clamp(0.03, 1.0);
            let height = (3.0 + level * 30.0).min(rect.height());
            let x = rect.left() + spacing * index as f32 + (spacing - bar_width) / 2.0;
            let center_factor = 1.0 - edge_pos.abs() * 0.45;
            let color = match &self.status {
                Status::Recording => lerp_color(
                    Color32::from_rgb(190, 60, 70),
                    Color32::from_rgb(255, 176, 84),
                    center_factor,
                ),
                Status::Busy(_) => {
                    let shimmer =
                        0.55 + 0.45 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin());
                    scaled_alpha(
                        lerp_color(
                            Color32::from_rgb(70, 60, 190),
                            Color32::from_rgb(80, 190, 235),
                            center_factor,
                        ),
                        shimmer,
                    )
                }
                Status::Done => lerp_color(
                    Color32::from_rgb(24, 120, 96),
                    Color32::from_rgb(80, 220, 180),
                    center_factor,
                ),
                _ => scaled_alpha(
                    lerp_color(
                        Color32::from_rgb(95, 115, 170),
                        Color32::from_rgb(165, 185, 235),
                        center_factor,
                    ),
                    0.45,
                ),
            };
            let glow_alpha = ((color.a() as f32) * (0.11 + 0.09 * level)).clamp(18.0, 30.0) as u8;
            let glow_color =
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), glow_alpha);
            let glow_height = (height + 8.0).min(rect.height());
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x - 2.0, center_y - glow_height / 2.0),
                    egui::pos2(x + bar_width + 2.0, center_y + glow_height / 2.0),
                ),
                CornerRadius::same(4),
                glow_color,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x, center_y - height / 2.0),
                    egui::pos2(x + bar_width, center_y + height / 2.0),
                ),
                CornerRadius::same(2),
                color,
            );
        }
    }
}

pub(crate) fn blob_targets(status: &Status, level: f32) -> ([Color32; 3], [f32; 3]) {
    match status {
        Status::Recording => (
            [
                Color32::from_rgb(159, 24, 52),
                Color32::from_rgb(190, 110, 24),
                Color32::from_rgb(140, 30, 80),
            ],
            [0.5 + level * 1.05, 0.45 + level * 0.85, 0.45 + level * 0.6],
        ),
        Status::Busy(_) => (
            [
                Color32::from_rgb(92, 32, 180),
                Color32::from_rgb(32, 68, 190),
                Color32::from_rgb(16, 120, 150),
            ],
            [0.7, 0.65, 0.55],
        ),
        Status::Done => (
            [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.65, 0.55, 0.45],
        ),
        Status::Error(_) => (
            [
                Color32::from_rgb(120, 30, 40),
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.5, 0.4, 0.35],
        ),
        Status::Idle => (
            [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.55, 0.5, 0.42],
        ),
    }
}
