use super::*;
use egui::{Color32, CornerRadius, Stroke, Vec2};

impl CastApp {
    pub(crate) fn draw_wave(&mut self, ui: &mut egui::Ui, card_rect: Rect) {
        if theme_for_id(&self.config.theme).id == "classic" {
            self.draw_wave_classic(ui);
            return;
        }
        if theme_for_id(&self.config.theme).id == "horizon" {
            self.draw_wave_matrix(ui, card_rect);
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.clamp(0.001, 0.033);
        let bars = 32usize;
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
            let edge_pos = (index as f32 - 15.5) / 15.5;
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
                    0.07 + 0.045 * (time * 1.4 + index as f32 * 0.35).sin()
                        + 0.02 * (time * 0.9 - index as f32 * 0.2).sin()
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
            self.wave_peaks[index] *= (-dt * 4.0).exp();
            if matches!(self.status, Status::Recording) {
                self.wave_peaks[index] = self.wave_peaks[index].max(level);
            }
            let peak = self.wave_peaks[index];
            let height = (2.5 + level * 24.0).min((rect.height() - 2.0).max(4.0));
            let x = rect.left() + spacing * index as f32 + (spacing - bar_width) / 2.0;
            let center_factor = 1.0 - edge_pos.abs() * 0.45;
            let anim_pair = lerp_color(self.anim_secondary, self.anim_eq, center_factor);
            let color = match &self.status {
                Status::Recording => lerp_color(
                    anim_pair,
                    lerp_color(
                        Color32::from_rgb(190, 60, 70),
                        Color32::from_rgb(255, 176, 84),
                        center_factor,
                    ),
                    0.55,
                ),
                Status::Busy(_) => {
                    let sweep = (time * 0.45).rem_euclid(1.0);
                    let sweep_dist = (index as f32 / 31.0 - sweep).abs();
                    let near = (-(sweep_dist * sweep_dist) / 0.004).exp();
                    let sweep_boost = 1.0 + 0.9 * near;
                    let shimmer =
                        0.45 + 0.35 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin());
                    let scan_color = lerp_color(
                        anim_pair,
                        lerp_color(self.anim_primary, self.anim_eq, near),
                        0.7,
                    );
                    scaled_alpha(scan_color, (shimmer * sweep_boost).clamp(0.0, 1.0))
                }
                Status::Done => anim_pair,
                _ => {
                    let breathe = 0.5 + 0.5 * (time * 0.9 + index as f32 * 0.3).sin();
                    scaled_alpha(
                        lerp_color(self.anim_primary, self.anim_secondary, breathe),
                        0.55,
                    )
                }
            };
            if matches!(self.status, Status::Recording) && peak > level + 0.03 {
                let peak_height = (2.5 + peak * 24.0).min((rect.height() - 2.0).max(4.0));
                let peak_alpha = ((peak - level) * 170.0).clamp(0.0, 110.0) as u8;
                painter.rect_filled(
                    Rect::from_min_max(
                        egui::pos2(x - 1.0, center_y - peak_height / 2.0),
                        egui::pos2(x + bar_width + 1.0, center_y + peak_height / 2.0),
                    ),
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), peak_alpha),
                );
            }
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
            let shock = self.wave_shock_boost(x + bar_width * 0.5, rect);
            if shock > 0.02 {
                let shock_height = height * (1.0 + 0.6 * shock);
                let shock_alpha = (shock * 190.0).clamp(0.0, 255.0) as u8;
                painter.rect_filled(
                    Rect::from_min_max(
                        egui::pos2(x - 1.0, center_y - shock_height / 2.0),
                        egui::pos2(x + bar_width + 1.0, center_y + shock_height / 2.0),
                    ),
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), shock_alpha),
                );
            }
        }
    }

    fn draw_wave_matrix(&mut self, ui: &mut egui::Ui, card_rect: Rect) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.clamp(0.001, 0.05);
        let cols = 36usize;
        let rows = 8usize;
        let level_now = self.current_level.clamp(0.0, 1.0);
        let recording = matches!(self.status, Status::Recording);
        let busy = matches!(self.status, Status::Busy(_));

        for index in 0..cols {
            let u = index as f32 / (cols - 1) as f32;
            let edge = (u - 0.5) * 2.0;
            let bell = (-edge * edge * 3.0).exp();
            let target = if recording {
                let voice = level_now * (0.35 + 0.65 * bell);
                let ripple = 0.10 * level_now * (time * 5.2 - u * 10.0).sin() * bell;
                let floor = 0.04 + 0.04 * (0.5 + 0.5 * (time * 2.0 + index as f32 * 0.3).sin()) * bell;
                (voice + ripple + floor).clamp(0.04, 1.0)
            } else if busy {
                (0.12 + 0.55 * bell * (0.5 + 0.5 * (time * 6.0 - u * 9.0).sin())).clamp(0.05, 1.0)
            } else {
                (0.06 + 0.16 * bell * (0.5 + 0.5 * (time * 1.8 - u * 5.5).sin())).clamp(0.03, 1.0)
            };
            if recording {
                let k = if target > self.wave_levels[index] {
                    0.38
                } else {
                    0.16
                };
                self.wave_levels[index] += (target - self.wave_levels[index]) * k;
            } else {
                let stiffness = 110.0 + 80.0 * bell;
                let damping = 2.0 * 0.52 * stiffness.sqrt();
                let force = (target - self.wave_levels[index]) * stiffness
                    - self.wave_vel[index] * damping;
                self.wave_vel[index] += force * dt;
                self.wave_levels[index] += self.wave_vel[index] * dt;
            }
            self.wave_levels[index] = self.wave_levels[index].clamp(0.0, 1.0);
            self.wave_peaks[index] *= (-dt * 3.5).exp();
            if recording || busy {
                self.wave_peaks[index] = self.wave_peaks[index].max(self.wave_levels[index]);
            }
        }

        let pad_x = 4.0f32;
        let grid_w = (rect.width() - pad_x * 2.0).max(10.0);
        let step_x = grid_w / cols as f32;
        let step_y = 3.1f32;
        let px = (step_x * 0.42).min(2.4).max(1.6);
        let base_y = rect.bottom() - 2.5;
        let clip = Rect::from_min_max(
            egui::pos2(card_rect.left(), card_rect.top() + 2.0),
            egui::pos2(card_rect.right(), rect.bottom() + 2.0),
        );
        let painter = ui.painter().clone().with_clip_rect(clip);

        let base_wave = if recording {
            lerp_color(self.anim_primary, self.anim_eq, 0.55)
        } else if busy {
            lerp_color(self.anim_primary, self.anim_eq, 0.35)
        } else {
            self.anim_primary
        };
        let dim_grid = Color32::from_white_alpha(13);
        for col in 0..cols {
            let x = rect.left() + pad_x + (col as f32 + 0.5) * step_x;
            let lit_rows = self.wave_levels[col] * rows as f32;
            for row in 0..rows {
                let y = base_y - row as f32 * step_y;
                let cell = Rect::from_center_size(egui::pos2(x, y), Vec2::splat(px));
                if !rounded_contains(cell, card_rect, CARD_R as f32) {
                    continue;
                }
                painter.rect_filled(cell, CornerRadius::same(0), dim_grid);
                let fill = (lit_rows - row as f32).clamp(0.0, 1.0);
                if fill > 0.02 {
                    let height_t = row as f32 / (rows - 1) as f32;
                    let col_color = lerp_color(base_wave, self.anim_eq, (height_t * 0.7) * fill);
                    let alpha = ((0.42 + 0.52 * fill) * (0.65 + 0.35 * lit_rows / rows as f32))
                        .clamp(0.0, 1.0);
                    painter.rect_filled(
                        cell,
                        CornerRadius::same(0),
                        scaled_alpha(col_color, alpha),
                    );
                }
            }
            let peak_rows = self.wave_peaks[col].max(self.wave_levels[col]) * rows as f32;
            if peak_rows > 0.25 {
                let py = base_y - (peak_rows - 1.0).max(0.0) * step_y;
                let cell = Rect::from_center_size(egui::pos2(x, py), Vec2::splat(px + 0.3));
                if rounded_contains(cell, card_rect, CARD_R as f32) {
                    painter.rect_filled(
                        cell,
                        CornerRadius::same(0),
                        scaled_alpha(self.anim_eq, if recording { 0.95 } else { 0.55 }),
                    );
                }
            }
        }

        let top_limit = card_rect.top() + 30.0;
        let emit = if recording {
            0.30 + 0.70 * level_now
        } else if busy {
            0.55
        } else {
            0.16
        };
        for i in 0..24usize {
            let sa = ((i * 37 + 11) % 97) as f32 / 97.0;
            let sb = ((i * 53 + 7) % 89) as f32 / 89.0;
            let sc = ((i * 29 + 19) % 83) as f32 / 83.0;
            let life = 1.15 + 0.75 * sa;
            let raw = time / life + sb;
            let age = raw.fract();
            let cycle = raw.floor() as u32;
            let hash = cycle
                .wrapping_mul(2_654_435_761)
                .wrapping_add((i as u32).wrapping_mul(40_503));
            let col = ((hash >> 8) as usize) % cols;
            let col_level = self.wave_levels[col].max(self.wave_peaks[col] * 0.8).clamp(0.0, 1.0);
            let origin_y = base_y - col_level * rows as f32 * step_y;
            let eased = 1.0 - (1.0 - age) * (1.0 - age);
            let y = origin_y + (top_limit - origin_y) * eased;
            let x_base = rect.left() + pad_x + (col as f32 + 0.5) * step_x + (sc - 0.5) * step_x * 0.4;
            let x = x_base + (time * 1.7 + i as f32).sin() * (1.2 + age * 2.6);
            if y > base_y || y < top_limit {
                continue;
            }
            let center = egui::pos2(x, y);
            let psize = 1.5 + 0.6 * sc;
            if !rounded_contains(
                Rect::from_center_size(center, Vec2::splat(psize + 3.0)),
                card_rect,
                CARD_R as f32,
            ) {
                continue;
            }
            let fade_in = (age * 7.0).clamp(0.0, 1.0);
            let fade_out = (1.0 - age) * (1.0 - age);
            let alpha = (fade_in * fade_out * emit * 245.0).clamp(0.0, 255.0) as u8;
            if alpha < 4 {
                continue;
            }
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(psize + 3.0)),
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(
                    self.anim_eq.r(),
                    self.anim_eq.g(),
                    self.anim_eq.b(),
                    alpha / 4,
                ),
            );
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(psize)),
                CornerRadius::same(0),
                Color32::from_rgba_unmultiplied(
                    self.anim_eq.r(),
                    self.anim_eq.g(),
                    self.anim_eq.b(),
                    alpha,
                ),
            );
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }

    pub(crate) fn wave_shock_boost(&self, x: f32, rect: Rect) -> f32 {
        let Some(at) = self.wave_shock_at else {
            return 0.0;
        };
        let elapsed = at.elapsed().as_secs_f32();
        if elapsed >= 0.45 {
            return 0.0;
        }
        let progress = elapsed / 0.45;
        let radius = progress * rect.width() * 0.55;
        let dist = (x - rect.center().x).abs();
        (-((dist - radius) * (dist - radius)) / 324.0).exp() * (1.0 - progress)
    }
}

fn rounded_contains(rect: Rect, outer: Rect, radius: f32) -> bool {
    rounded_mask(rect.min, outer, radius) > 0.05
        && rounded_mask(egui::pos2(rect.max.x, rect.min.y), outer, radius) > 0.05
        && rounded_mask(egui::pos2(rect.min.x, rect.max.y), outer, radius) > 0.05
        && rounded_mask(rect.max, outer, radius) > 0.05
}
