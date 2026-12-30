use super::*;
use egui::{CornerRadius, FontId, Stroke};
use std::time::Instant;

impl CastApp {
    pub(crate) fn draw_background(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if rect.width() < 26.0 || rect.height() < 26.0 {
            return;
        }
        let dt = ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05));
        let pointer = ui.ctx().input(|input| input.pointer.hover_pos());
        let (spec_x, spec_y) = if self.pos_dragging {
            let center = rect.center();
            let inertia = self.backgrounds.motion.vel * 2.4;
            (
                (center.x - inertia.x).clamp(rect.left() + 12.0, rect.right() - 12.0),
                (center.y - inertia.y).clamp(rect.top() + 12.0, rect.bottom() - 12.0),
            )
        } else if let Some(pos) = pointer.filter(|pos| rect.contains(*pos)) {
            (
                pos.x.clamp(rect.left() + 1.0, rect.right() - 1.0),
                pos.y.clamp(rect.top() + 1.0, rect.bottom() - 1.0),
            )
        } else {
            (rect.center().x, rect.top())
        };
        self.backgrounds.motion.update_spec(spec_x, spec_y, dt);
        let theme_id = theme_for_id(&self.config.theme).id;
        match theme_id {
            "horizon" => self.draw_horizon_background(ui, rect),
            other => self.draw_gpu_themed_background(ui, rect, other),
        }
        let painter = ui.painter().clone().with_clip_rect(rect);
        let now = Instant::now();
        self.backgrounds.motion.draw_wave(&painter, rect, now);
        self.draw_shockwave(&painter, rect);
        self.draw_shimmer(&painter, rect, ui.ctx().input(|input| input.time) as f32);
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(CARD_R),
            Stroke::new(1.0, Color32::from_white_alpha(16)),
            egui::epaint::StrokeKind::Inside,
        );
        let top = rect.top() + 0.5;
        let bottom = rect.bottom() - 0.5;
        painter.line_segment(
            [
                egui::pos2(rect.left() + 16.0, top),
                egui::pos2(rect.right() - 16.0, top),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(38)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left() + 16.0, bottom),
                egui::pos2(rect.right() - 16.0, bottom),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(12)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left() + 0.5, rect.top() + 16.0),
                egui::pos2(rect.left() + 0.5, rect.bottom() - 16.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.right() - 0.5, rect.top() + 16.0),
                egui::pos2(rect.right() - 0.5, rect.bottom() - 16.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        let glow_time = ui.ctx().input(|input| input.time) as f32;
        self.draw_border_glow(&painter, rect, glow_time);
        self.backgrounds
            .motion
            .draw_specular(&painter, rect, &mut self.contour_cache);
        self.backgrounds.motion.draw_ripple(&painter, rect, now);
    }

    pub(crate) fn draw_border_glow(&mut self, painter: &egui::Painter, rect: Rect, time: f32) {
        let (rec_bright, _, _) = record_trio(self.anim_primary, self.anim_eq);
        let (rgb, strength) = match &self.status {
            Status::Recording => ((rec_bright.r(), rec_bright.g(), rec_bright.b()), 1.0f32),
            Status::Busy(_) => ((140u8, 150u8, 255u8), 0.85f32),
            _ => return,
        };
        let center_t = (time * 0.12).rem_euclid(1.0);
        let glow_rect = rect.shrink(0.5);
        let samples = 140usize;
        let origin = glow_rect.min;
        let points = self.contour_cache.points(glow_rect, 16.0, samples);
        for (width, alpha_factor) in [(4.0f32, 0.35f32), (2.0, 1.0)] {
            for index in 0..samples {
                let t0 = index as f32 / samples as f32;
                let t1 = (index + 1) as f32 / samples as f32;
                let mid = (t0 + t1) * 0.5;
                let mut distance = (mid - center_t).abs();
                distance = distance.min(1.0 - distance);
                let intensity = (1.0 - distance / 0.28).clamp(0.0, 1.0);
                if intensity <= 0.02 {
                    continue;
                }
                let alpha = (intensity * 175.0 * strength * alpha_factor).clamp(0.0, 255.0) as u8;
                if alpha < 3 {
                    continue;
                }
                painter.line_segment(
                    [origin + points[index], origin + points[index + 1]],
                    Stroke::new(
                        width,
                        Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha),
                    ),
                );
            }
        }
    }

    pub(crate) fn draw_shockwave(&mut self, painter: &egui::Painter, rect: Rect) {
        let Some(started) = self.shock_started_at else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f32();
        if elapsed >= 0.4 {
            self.shock_started_at = None;
            return;
        }
        let progress = elapsed / 0.4;
        let back = progress - 1.0;
        let eased = 1.0 + 2.70158 * back * back * back + 1.70158 * back * back;
        let origin = egui::pos2(rect.left() + 26.0, rect.top() + 30.0);
        let max_radius = rect.width() * 0.95;
        for (scale, alpha_factor, width) in [(1.0f32, 1.0f32, 2.0f32), (0.72, 0.6, 1.5)] {
            let radius = (6.0 + (max_radius - 6.0) * eased) * scale;
            let alpha = ((1.0 - progress) * 105.0 * alpha_factor) as u8;
            if alpha < 2 {
                continue;
            }
            let shock_col = record_trio(self.anim_primary, self.anim_eq).0;
            let color =
                Color32::from_rgba_unmultiplied(shock_col.r(), shock_col.g(), shock_col.b(), alpha);
            for step in 0..72usize {
                let angle_a = step as f32 / 72.0 * std::f32::consts::TAU;
                let angle_b = (step + 1) as f32 / 72.0 * std::f32::consts::TAU;
                let point_a = origin + Vec2::new(angle_a.cos() * radius, angle_a.sin() * radius);
                let point_b = origin + Vec2::new(angle_b.cos() * radius, angle_b.sin() * radius);
                if rounded_mask(point_a, rect, 16.0) > 0.05
                    && rounded_mask(point_b, rect, 16.0) > 0.05
                {
                    painter.line_segment([point_a, point_b], Stroke::new(width, color));
                }
            }
        }
    }

    pub(crate) fn draw_shimmer(&mut self, painter: &egui::Painter, rect: Rect, time: f32) {
        if matches!(self.status, Status::Busy(_)) {
            let sweep = (time / 1.3).rem_euclid(1.0);
            let center_x = rect.left() - 80.0 + (rect.width() + 160.0) * sweep;
            let fade = (sweep * std::f32::consts::PI).sin();
            for (offset, width, alpha_max) in [(-18.0f32, 10.0f32, 36.0f32), (0.0, 2.0, 150.0)] {
                let top = egui::pos2(center_x + offset, rect.top());
                let bottom = egui::pos2(center_x + offset - 36.0, rect.bottom());
                if rounded_mask(top, rect, 16.0) > 0.05 && rounded_mask(bottom, rect, 16.0) > 0.05 {
                    let alpha = (alpha_max * fade) as u8;
                    painter.line_segment(
                        [top, bottom],
                        Stroke::new(width, Color32::from_rgba_unmultiplied(170, 200, 255, alpha)),
                    );
                }
            }
            return;
        }
        let Some(started) = self.shimmer_started_at else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f32();
        if elapsed >= 0.6 {
            self.shimmer_started_at = None;
            return;
        }
        let progress = elapsed / 0.6;
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let center_x = rect.left() - 80.0 + (rect.width() + 160.0) * eased;
        let fade = (progress * std::f32::consts::PI).sin();
        for index in 0..13usize {
            let offset = -48.0 + index as f32 * 8.0;
            let intensity = (1.0 - (offset / 48.0).abs()).max(0.0) * fade;
            let alpha = (intensity * 120.0) as u8;
            if alpha < 2 {
                continue;
            }
            let top = egui::pos2(center_x + offset, rect.top());
            let bottom = egui::pos2(center_x + offset - 36.0, rect.bottom());
            if rounded_mask(top, rect, 16.0) > 0.05 && rounded_mask(bottom, rect, 16.0) > 0.05 {
                painter.line_segment(
                    [top, bottom],
                    Stroke::new(7.0, Color32::from_rgba_unmultiplied(52, 224, 170, alpha)),
                );
            }
        }
    }

    pub(crate) fn draw_copied_badge(&mut self, ui: &mut egui::Ui) {
        if self.done_at.is_none() && !self.history_open {
            return;
        }
        let outcome = self.insert_outcome;
        let elapsed = self
            .done_at
            .map(|at| at.elapsed().as_secs_f32())
            .unwrap_or(1.0);
        let failed_insert = outcome == crate::session::InsertOutcome::PasteFailedCopied;
        if elapsed >= 2.9 && !self.history_open {
            return;
        }
        let has_history = !self.history.is_empty() && !self.show_settings;
        let visible = self.history_open || elapsed < if failed_insert { 2.4 } else { 1.75 };
        let fade =
            ui.ctx()
                .animate_bool_with_time(egui::Id::unique("copied_badge_fade"), visible, 0.25);
        if fade <= 0.01 {
            return;
        }
        let label = match outcome {
            crate::session::InsertOutcome::Pasted => "Вставлено",
            crate::session::InsertOutcome::CopyOnlySettings => "Скопировано",
            crate::session::InsertOutcome::PasteFailedCopied => "В буфере · вставка не удалась",
            crate::session::InsertOutcome::Copied => "Скопировано",
        };
        let hover_text = match outcome {
            crate::session::InsertOutcome::Pasted => {
                "Вставлено в целевое окно · нажмите, чтобы скопировать ещё раз"
            }
            crate::session::InsertOutcome::CopyOnlySettings => {
                "Скопировано · автовставка отложена, пока открыты настройки"
            }
            crate::session::InsertOutcome::PasteFailedCopied => {
                "Автовставка не удалась — текст сохранён в буфере обмена"
            }
            crate::session::InsertOutcome::Copied => "Нажмите, чтобы скопировать ещё раз",
        };
        let area = ui.max_rect();
        let chev_extra = if has_history { 15.0 } else { 0.0 };
        let width = text_width(ui, label, 11.0) + 34.0 + chev_extra;
        let base_rect = Rect::from_min_size(
            egui::pos2(area.right() - width - 2.0, area.top() + 42.0),
            Vec2::new(width, 20.0),
        );
        let rect = base_rect.translate(Vec2::new((1.0 - fade) * 6.0, (1.0 - fade) * 2.0));
        let (bg_rgb, line_rgb, text_rgb) = if failed_insert {
            ((48, 34, 12), (240, 180, 80), (255, 212, 130))
        } else {
            ((10, 40, 32), (52, 224, 170), (110, 243, 205))
        };
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(bg_rgb.0, bg_rgb.1, bg_rgb.2, (190.0 * fade) as u8),
        );
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(8),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    line_rgb.0,
                    line_rgb.1,
                    line_rgb.2,
                    (200.0 * fade) as u8,
                ),
            ),
            egui::epaint::StrokeKind::Inside,
        );
        let mark_color = Color32::from_rgba_unmultiplied(
            line_rgb.0,
            line_rgb.1,
            line_rgb.2,
            (255.0 * fade) as u8,
        );
        let cy = rect.center().y;
        let left = rect.left() + 7.0;
        if failed_insert {
            painter.text(
                egui::pos2(left + 2.5, cy),
                egui::Align2::CENTER_CENTER,
                "!",
                FontId::proportional(11.0),
                mark_color,
            );
        } else {
            let points = [
                egui::pos2(left, cy + 0.5),
                egui::pos2(left + 3.5, cy + 3.5),
                egui::pos2(left + 8.0, cy - 3.0),
            ];
            for segment in points.windows(2) {
                painter.line_segment([segment[0], segment[1]], Stroke::new(1.6, mark_color));
            }
        }
        painter.text(
            egui::pos2(rect.left() + 19.0, cy),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            Color32::from_rgba_unmultiplied(
                text_rgb.0,
                text_rgb.1,
                text_rgb.2,
                (255.0 * fade) as u8,
            ),
        );
        if has_history {
            let hx = rect.right() - 11.0;
            let hy = rect.center().y;
            let (dy1, dy2) = if self.history_open {
                (-2.0, 1.5)
            } else {
                (2.0, -1.5)
            };
            painter.line_segment(
                [egui::pos2(hx - 3.0, hy + dy1), egui::pos2(hx, hy + dy2)],
                Stroke::new(1.2, mark_color),
            );
            painter.line_segment(
                [egui::pos2(hx, hy + dy2), egui::pos2(hx + 3.0, hy + dy1)],
                Stroke::new(1.2, mark_color),
            );
        }
        let main_right = if has_history {
            rect.right() - 16.0
        } else {
            rect.right()
        };
        let main_rect = Rect::from_min_max(rect.min, egui::pos2(main_right, rect.bottom()));
        let response = ui
            .interact(
                main_rect,
                ui.scope_id().with("copied_badge_click"),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(hover_text);
        if response.clicked() && !self.last_recognized_text.is_empty() {
            let text = self.last_recognized_text.clone();
            ui.ctx().copy_text(text);
            self.done_at = Some(Instant::now());
            self.card_impulse.impulse(8.0);
        }
        if has_history {
            let chev_rect =
                Rect::from_min_max(egui::pos2(rect.right() - 16.0, rect.top()), rect.max);
            let chev_resp = ui
                .interact(
                    chev_rect,
                    ui.scope_id().with("copied_badge_hist_toggle"),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if self.history_open {
                    "Скрыть историю последних фраз"
                } else {
                    "История последних фраз (до 5 штук)"
                });
            if chev_resp.clicked() {
                self.history_open = !self.history_open;
                self.card_impulse.impulse(4.0);
                ui.ctx().request_repaint();
            }
        } else if self.history_open {
            self.history_open = false;
        }
    }
}
