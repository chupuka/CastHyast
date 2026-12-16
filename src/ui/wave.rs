use super::*;
use egui::{Color32, CornerRadius, Stroke, Vec2};

impl CastApp {
    pub(crate) fn draw_wave(&mut self, ui: &mut egui::Ui) {
        if theme_for_id(&self.config.theme).id == "classic" {
            self.draw_wave_classic(ui);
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
