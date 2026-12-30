use super::theme::lerp_color;
use super::Status;
use super::*;
use std::time::{Duration, Instant};

pub struct StageFx {
    pub dust_mix: f32,
    was_stream_active: bool,
    dust_hold_until: Option<Instant>,
    stop_at: Option<Instant>,
    last_dust_text: String,
    busy_since: Option<Instant>,
    title: String,
    prev_title: String,
    title_at: Option<Instant>,
}

impl Default for StageFx {
    fn default() -> Self {
        Self {
            dust_mix: 0.0,
            was_stream_active: false,
            dust_hold_until: None,
            stop_at: None,
            last_dust_text: String::new(),
            busy_since: None,
            title: String::new(),
            prev_title: String::new(),
            title_at: None,
        }
    }
}

impl StageFx {
    pub(crate) fn busy_since(&self) -> Option<Instant> {
        self.busy_since
    }

    pub(crate) fn title_slide(&self, now: Instant) -> (String, String, f32) {
        match self.title_at {
            Some(at) => {
                let t = (now.duration_since(at).as_secs_f32() / 0.24).clamp(0.0, 1.0);
                (self.prev_title.clone(), self.title.clone(), t)
            }
            None => (String::new(), self.title.clone(), 1.0),
        }
    }
}

impl CastApp {
    pub(crate) fn stage_hold_active(&self) -> bool {
        self.stage_fx
            .dust_hold_until
            .is_some_and(|until| Instant::now() < until)
            && !self.voice_dust_active()
            && matches!(self.status, Status::Busy(_))
    }

    pub(crate) fn track_stage_title(&mut self, title: &str) {
        if self.stage_fx.title != title {
            if self.stage_fx.title.is_empty() {
                self.stage_fx.title = title.to_string();
            } else {
                self.stage_fx.prev_title =
                    std::mem::replace(&mut self.stage_fx.title, title.to_string());
                self.stage_fx.title_at = Some(Instant::now());
            }
        }
    }

    fn update_stage_timers(&mut self) {
        let now = Instant::now();
        if matches!(self.status, Status::Busy(_)) {
            if self.stage_fx.busy_since.is_none() {
                self.stage_fx.busy_since = Some(now);
            }
        } else {
            self.stage_fx.busy_since = None;
        }
        if self.voice_dust_active() {
            self.stage_fx.was_stream_active = true;
            self.stage_fx.dust_hold_until = None;
            self.stage_fx.stop_at = None;
            if self.stage_fx.last_dust_text != self.stream_text {
                self.stage_fx.last_dust_text.clear();
                self.stage_fx.last_dust_text.push_str(&self.stream_text);
            }
        } else if self.stage_fx.was_stream_active {
            self.stage_fx.was_stream_active = false;
            self.stage_fx.dust_hold_until = Some(now + Duration::from_millis(240));
            self.stage_fx.stop_at = Some(now);
        }
    }

    pub(crate) fn draw_stage_area(&mut self, ui: &mut egui::Ui, card_rect: Rect) {
        self.update_stage_timers();
        let dt = self.frame_dt.clamp(0.001, 0.05);
        let active = self.voice_dust_active();
        let holding = self.stage_hold_active();
        let target = if active || holding { 1.0 } else { 0.0 };
        let (mix_raw, mix_anim) = super::spring::spring_value(
            ui.ctx(),
            ui.make_persistent_id("stage_dust_mix_spring"),
            target,
            dt,
            250.0,
            26.0,
            0.002,
            0.01,
        );
        self.stage_fx.dust_mix = mix_raw.clamp(0.0, 1.0);
        if mix_anim {
            crate::perf::request_anim(ui.ctx());
        }

        let collapse_p = self
            .stage_fx
            .stop_at
            .map(|at| (at.elapsed().as_secs_f32() / 0.62).clamp(0.0, 1.0))
            .unwrap_or(1.0);

        let width = ui.available_width();
        let bottom_limit = card_rect.bottom() - 9.5;
        let height = (bottom_limit - ui.cursor().min.y).max(20.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

        let mix = self.stage_fx.dust_mix;
        let wave_alpha = if active || holding {
            (1.0 - mix).clamp(0.0, 1.0)
        } else {
            let busy_fade = if matches!(self.status, Status::Busy(_)) {
                smoothstep01((collapse_p - 0.25) / 0.6)
            } else {
                1.0
            };
            ((1.0 - mix) * busy_fade).clamp(0.0, 1.0)
        };
        let dust_alpha = if active || holding {
            mix
        } else {
            let decay = 1.0 - smoothstep01((collapse_p - 0.18) / 0.7);
            (mix * decay).clamp(0.0, 1.0)
        };

        let is_busy = matches!(self.status, Status::Busy(_));
        let busy_alpha = if is_busy {
            if self.stage_fx.stop_at.is_some() {
                ((collapse_p - 0.3) / 0.55).clamp(0.0, 1.0)
            } else {
                1.0
            }
        } else {
            0.0
        };

        if wave_alpha > 0.01 {
            let wave_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 30.0));
            let card = card_rect;
            ui.scope_builder(egui::UiBuilder::new().max_rect(wave_rect), |ui| {
                ui.set_clip_rect(wave_rect);
                ui.multiply_opacity(wave_alpha);
                self.draw_wave(ui, card);
            });
        }

        if busy_alpha > 0.01 {
            let painter = ui.painter().clone().with_clip_rect(rect);
            let time = ui.ctx().input(|input| input.time) as f32;
            draw_busy_orbit(
                &painter,
                rect,
                time,
                busy_alpha,
                self.anim_primary,
                self.anim_secondary,
                self.anim_eq,
            );
        }

        if dust_alpha > 0.01 {
            let theme_id = super::theme::theme_for_id(&self.config.theme).id;
            let accent = self.anim_primary;
            let accent2 = self.anim_secondary;
            let eq = self.anim_eq;
            let level = self.current_level;
            let dust = &mut self.voice_dust;
            let stream_text = self.stream_text.as_str();
            let last_dust_text = self.stage_fx.last_dust_text.as_str();
            let text: &str = if stream_text.is_empty() {
                last_dust_text
            } else {
                stream_text
            };
            let card = card_rect;
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(rect);
                ui.multiply_opacity(dust_alpha);
                super::stream_text::draw_voice_dust_stage(
                    ui, card, text, dust, accent, accent2, eq, level, theme_id,
                );
            });
        }

        if !active && collapse_p < 1.0 {
            let painter = ui.painter().clone().with_clip_rect(card_rect);
            let (bright, deep, _) = super::theme::record_trio(self.anim_primary, self.anim_eq);
            draw_collapse_streak(&painter, card_rect, rect, collapse_p, bright, deep);
            crate::perf::request_anim(ui.ctx());
        }
    }
}

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn draw_collapse_streak(
    painter: &egui::Painter,
    card_rect: Rect,
    rect: Rect,
    p: f32,
    bright: egui::Color32,
    deep: egui::Color32,
) {
    let e = smoothstep01(p / 0.85);
    let fade = (1.0 - p).powf(1.4);
    let start_y = rect.bottom() - 18.0;
    let target = egui::pos2(card_rect.left() + 20.0, card_rect.top() - 42.0);
    let center = egui::pos2(
        rect.center().x + (target.x - rect.center().x) * e,
        start_y + (target.y - start_y) * e,
    );
    let half_w = (rect.width() * 0.34 * (1.0 - e) + 2.0) * fade.max(0.15);
    let y_jitter = (p * 18.0).sin() * 1.5 * (1.0 - e);
    for layer in 0..3 {
        let mult = [2.4, 1.5, 0.75][layer];
        let alpha = [22.0, 65.0, 210.0][layer] * fade;
        let col = lerp_color(bright, deep, layer as f32 * 0.3);
        let col = egui::Color32::from_rgba_unmultiplied(
            col.r(),
            col.g(),
            col.b(),
            (alpha as u8).min(235),
        );
        painter.line_segment(
            [
                egui::pos2(center.x - half_w * mult * 0.55, center.y + y_jitter),
                egui::pos2(center.x + half_w * mult * 0.55, center.y + y_jitter),
            ],
            egui::Stroke::new([4.2, 2.4, 1.2][layer], col),
        );
    }
    if p > 0.7 {
        let rp = (p - 0.7) / 0.3;
        let r = 2.0 + rp * 13.0;
        let a = ((1.0 - rp) * 120.0) as u8;
        painter.circle_stroke(
            target,
            r,
            egui::Stroke::new(
                1.2,
                egui::Color32::from_rgba_unmultiplied(bright.r(), bright.g(), bright.b(), a),
            ),
        );
    }
}

fn draw_busy_orbit(
    painter: &egui::Painter,
    rect: Rect,
    time: f32,
    alpha: f32,
    primary: egui::Color32,
    secondary: egui::Color32,
    eq: egui::Color32,
) {
    let center = egui::pos2(rect.center().x, rect.center().y + 3.0);
    let font = egui::FontId::monospace(10.5);
    let glyphs = ['.', ':', '+', '*', '#', 'o'];
    for ring in 0..3usize {
        let rf = ring as f32;
        let rx = 44.0 + rf * 34.0;
        let ry = 7.5 + rf * 3.8;
        let tilt = (ring as f32 - 1.0) * 0.12 + (time * 0.4).sin() * 0.04;
        let speed = 1.1 - rf * 0.24;
        let dir = if ring % 2 == 0 { 1.0 } else { -1.0 };
        let count = 10 + ring * 2;
        for i in 0..count {
            let base = i as f32 / count as f32 * std::f32::consts::TAU;
            let angle = base + time * speed * dir;
            let lx = angle.cos() * rx;
            let ly = angle.sin() * ry;
            let x = lx * tilt.cos() - ly * tilt.sin();
            let y = lx * tilt.sin() + ly * tilt.cos();
            let depth = 0.5 + 0.5 * (angle.sin() + 0.3 * (time + i as f32).sin());
            let col = lerp_color(secondary, primary, depth);
            let col = lerp_color(col, eq, depth * 0.35);
            let a = (alpha * (0.18 + 0.72 * depth)).clamp(0.0, 1.0);
            let ch = glyphs[(i + ring * 2) % glyphs.len()];
            painter.text(
                center + egui::vec2(x, y),
                egui::Align2::CENTER_CENTER,
                ch.to_string(),
                font.clone(),
                egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (a * 235.0) as u8),
            );
        }
    }
    for layer in 0..3 {
        let r = 3.0 + layer as f32 * 4.5 + (time * 3.0).sin() * 0.8;
        let a = (alpha * [55.0, 30.0, 16.0][layer]) as u8;
        painter.circle_filled(
            center,
            r,
            egui::Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), a),
        );
    }
}
