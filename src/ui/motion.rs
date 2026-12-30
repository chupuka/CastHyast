use super::spring::Spring;
use super::theme::{rounded_mask, CARD_MARGIN, CARD_R};
use super::CastApp;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::time::Instant;

pub(crate) const CARD_IMPULSE_PRESS: f32 = -14.0;
pub(crate) const CARD_IMPULSE_RELEASE: f32 = 16.0;
pub(crate) const CARD_IMPULSE_GAIN: f32 = 3.6;
const SNAP_STIFFNESS: f32 = 260.0;
const SNAP_DAMPING: f32 = 19.0;
const SNAP_REST: f32 = 0.15;
const SPEC_STIFFNESS: f32 = 150.0;
const SPEC_DAMPING: f32 = 21.0;
const EDGE_INSET: f32 = 14.0;
const SNAP_DISTANCE: f32 = 32.0;
const RUBBER_FACTOR: f32 = 0.22;
const MAX_OVERDRAG: f32 = 18.0;
const SNAP_HOLD_SECS: f32 = 0.4;

pub struct WindowMotion {
    pub vel: Vec2,
    pub slosh: Vec2,
    prev_pos: Option<Pos2>,
    pos_x_spring: Spring,
    pos_y_spring: Spring,
    snapping: bool,
    snap_timer: f32,
    pub ripple_at: Option<Instant>,
    ripple_edge: u8,
    pub wave_at: Option<Instant>,
    wave_edge: u8,
    spec_x: Spring,
    spec_y: Spring,
    spec_ready: bool,
}

impl WindowMotion {
    pub fn new() -> Self {
        Self {
            vel: Vec2::ZERO,
            slosh: Vec2::ZERO,
            prev_pos: None,
            pos_x_spring: Spring::new(0.0),
            pos_y_spring: Spring::new(0.0),
            snapping: false,
            snap_timer: 0.0,
            ripple_at: None,
            ripple_edge: 0,
            wave_at: None,
            wave_edge: 0,
            spec_x: Spring::new(0.0),
            spec_y: Spring::new(0.0),
            spec_ready: false,
        }
    }

    pub fn update(&mut self, pos: Pos2, dragging: bool, dt: f32, suppress: bool) {
        let delta = pos - self.prev_pos.unwrap_or(pos);
        if dragging {
            self.vel = self.vel * 0.4 + delta * 0.6;
        } else {
            self.vel *= 0.88;
        }
        self.slosh *= 0.90;
        self.prev_pos = Some(pos);
        self.snap_timer = if suppress {
            0.0
        } else if dragging {
            SNAP_HOLD_SECS
        } else {
            (self.snap_timer - dt).max(0.0)
        };
        let snap_active = !suppress && (dragging || self.snap_timer > 0.0);
        if dragging && !suppress {
            self.pos_x_spring = Spring {
                pos: pos.x,
                vel: 0.0,
                target: pos.x,
            };
            self.pos_y_spring = Spring {
                pos: pos.y,
                vel: 0.0,
                target: pos.y,
            };
            self.snapping = false;
        }
        if !snap_active {
            self.sync_snap(pos);
        }
    }

    fn sync_snap(&mut self, pos: Pos2) {
        self.pos_x_spring = Spring {
            pos: pos.x,
            vel: 0.0,
            target: pos.x,
        };
        self.pos_y_spring = Spring {
            pos: pos.y,
            vel: 0.0,
            target: pos.y,
        };
        self.snapping = false;
    }

    pub fn suspend_snap(&mut self, pos: Pos2) {
        self.snap_timer = 0.0;
        self.sync_snap(pos);
    }

    pub fn rubber_position(&self, raw: Pos2, size: Vec2, monitor: Vec2) -> (Pos2, bool) {
        let margin = CARD_MARGIN;
        let card_w = (size.x - margin * 2.0).max(1.0);
        let card_h = (size.y - margin * 2.0).max(1.0);
        let min_x = EDGE_INSET;
        let max_x = (monitor.x - card_w - EDGE_INSET).max(min_x);
        let min_y = EDGE_INSET;
        let max_y = (monitor.y - card_h - EDGE_INSET).max(min_y);
        let mut card_x = raw.x + margin;
        let mut card_y = raw.y + margin;
        let mut stretched = false;
        if card_x < min_x {
            card_x = min_x + (card_x - min_x) * RUBBER_FACTOR;
            stretched = true;
        } else if card_x > max_x {
            card_x = max_x + (card_x - max_x) * RUBBER_FACTOR;
            stretched = true;
        }
        if card_y < min_y {
            card_y = min_y + (card_y - min_y) * RUBBER_FACTOR;
            stretched = true;
        } else if card_y > max_y {
            card_y = max_y + (card_y - max_y) * RUBBER_FACTOR;
            stretched = true;
        }
        card_x = card_x.clamp(min_x - MAX_OVERDRAG, max_x + MAX_OVERDRAG);
        card_y = card_y.clamp(min_y - MAX_OVERDRAG, max_y + MAX_OVERDRAG);
        (egui::pos2(card_x - margin, card_y - margin), stretched)
    }

    pub fn snap_target(&self, current: Pos2, size: Vec2, monitor: Vec2) -> (Pos2, u8, bool) {
        let margin = CARD_MARGIN;
        let card_w = (size.x - margin * 2.0).max(1.0);
        let card_h = (size.y - margin * 2.0).max(1.0);
        let min_x = EDGE_INSET;
        let max_x = (monitor.x - card_w - EDGE_INSET).max(min_x);
        let min_y = EDGE_INSET;
        let max_y = (monitor.y - card_h - EDGE_INSET).max(min_y);
        let card_x = current.x + margin;
        let card_y = current.y + margin;
        let left = card_x - min_x;
        let right = max_x - card_x;
        let top = card_y - min_y;
        let bottom = max_y - card_y;
        let target_x;
        let target_y;
        let mut snap_x = false;
        let mut snap_y = false;
        let mut dist_x = SNAP_DISTANCE;
        let mut dist_y = SNAP_DISTANCE;
        let mut edge_x = 0u8;
        let mut edge_y = 0u8;
        if left < SNAP_DISTANCE && left <= right {
            snap_x = true;
            target_x = min_x;
            dist_x = left;
            edge_x = 1;
        } else if right < SNAP_DISTANCE {
            snap_x = true;
            target_x = max_x;
            dist_x = right;
            edge_x = 2;
        } else {
            target_x = card_x.clamp(min_x, max_x);
        }
        if top < SNAP_DISTANCE && top <= bottom {
            snap_y = true;
            target_y = min_y;
            dist_y = top;
            edge_y = 3;
        } else if bottom < SNAP_DISTANCE {
            snap_y = true;
            target_y = max_y;
            dist_y = bottom;
            edge_y = 4;
        } else {
            target_y = card_y.clamp(min_y, max_y);
        }
        let should_snap = snap_x || snap_y;
        let edge = if snap_x && snap_y {
            if dist_x <= dist_y {
                edge_x
            } else {
                edge_y
            }
        } else if snap_x {
            edge_x
        } else if snap_y {
            edge_y
        } else {
            0
        };
        (
            egui::pos2(target_x - margin, target_y - margin),
            edge,
            should_snap,
        )
    }

    pub fn start_snap(&mut self, from: Pos2, to: Pos2, edge: u8, now: Instant) {
        self.pos_x_spring = Spring {
            pos: from.x,
            vel: 0.0,
            target: to.x,
        };
        self.pos_y_spring = Spring {
            pos: from.y,
            vel: 0.0,
            target: to.y,
        };
        self.snapping = true;
        if edge > 0 {
            self.ripple_at = Some(now);
            self.ripple_edge = edge;
            self.wave_at = Some(now);
            self.wave_edge = edge;
        }
    }

    pub fn cancel_snap(&mut self) {
        self.snapping = false;
    }

    pub fn is_snapping(&self) -> bool {
        self.snapping
    }

    pub fn snap_position(&mut self, dt: f32) -> Option<Pos2> {
        if !self.snapping || self.snap_timer <= 0.0 {
            self.snapping = false;
            return None;
        }
        self.pos_x_spring.step(dt, SNAP_STIFFNESS, SNAP_DAMPING);
        self.pos_y_spring.step(dt, SNAP_STIFFNESS, SNAP_DAMPING);
        if self.pos_x_spring.settled(SNAP_REST, 1.0) && self.pos_y_spring.settled(SNAP_REST, 1.0) {
            self.pos_x_spring.pos = self.pos_x_spring.target;
            self.pos_y_spring.pos = self.pos_y_spring.target;
            self.pos_x_spring.vel = 0.0;
            self.pos_y_spring.vel = 0.0;
            self.snapping = false;
        }
        Some(egui::pos2(self.pos_x_spring.pos, self.pos_y_spring.pos))
    }

    pub fn update_spec(&mut self, x: f32, y: f32, dt: f32) {
        if !self.spec_ready {
            self.spec_x = Spring::new(x);
            self.spec_y = Spring::new(y);
            self.spec_ready = true;
        }
        self.spec_x.target = x;
        self.spec_y.target = y;
        self.spec_x.step(dt, SPEC_STIFFNESS, SPEC_DAMPING);
        self.spec_y.step(dt, SPEC_STIFFNESS, SPEC_DAMPING);
    }

    pub fn spec_settled(&self) -> bool {
        self.spec_x.settled(0.2, 0.5) && self.spec_y.settled(0.2, 0.5)
    }

    pub fn edge_fx_active(&self, now: Instant) -> bool {
        let ripple = self
            .ripple_at
            .map(|at| now.duration_since(at).as_secs_f32() < 0.72)
            .unwrap_or(false);
        let wave = self
            .wave_at
            .map(|at| now.duration_since(at).as_secs_f32() < 0.85)
            .unwrap_or(false);
        ripple || wave
    }

    pub fn draw_specular(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        contour_cache: &mut super::contour_cache::ContourCache,
    ) {
        let spec = egui::pos2(self.spec_x.pos, self.spec_y.pos);
        let inset = rect.shrink(0.5);
        let radius = CARD_R as f32;
        let samples = 180usize;
        let glow_radius = 80.0f32;
        let bottom_limit = inset.bottom() - 1.5;
        let origin = inset.min;
        let points = contour_cache.points(inset, radius, samples);
        for index in 0..samples {
            let p0 = origin + points[index];
            let p1 = origin + points[index + 1];
            let mid = p0.lerp(p1, 0.5);
            if mid.y > bottom_limit
                && mid.x > inset.left() + radius
                && mid.x < inset.right() - radius
            {
                continue;
            }
            let dist = (mid - spec).length();
            if dist > glow_radius {
                continue;
            }
            let falloff = 1.0 - dist / glow_radius;
            let hot = falloff * falloff;
            let base = if mid.y <= inset.top() + 2.0 {
                34.0
            } else {
                18.0
            };
            let alpha = (base + hot * 195.0).clamp(0.0, 240.0) as u8;
            if hot > 0.04 {
                painter.line_segment(
                    [p0, p1],
                    Stroke::new(
                        4.5,
                        Color32::from_rgba_unmultiplied(185, 225, 255, (hot * hot * 48.0) as u8),
                    ),
                );
            }
            painter.line_segment(
                [p0, p1],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
            );
        }
    }

    pub fn draw_ripple(&self, painter: &egui::Painter, rect: Rect, now: Instant) {
        let Some(at) = self.ripple_at else {
            return;
        };
        let elapsed = now.duration_since(at).as_secs_f32();
        if elapsed >= 0.72 {
            return;
        }
        let progress = (elapsed / 0.72).clamp(0.0, 1.0);
        let fade = (1.0 - progress) * (1.0 - progress);
        let (start, end) = match self.ripple_edge {
            1 => (
                egui::pos2(rect.left() + 1.5, rect.top() + 16.0),
                egui::pos2(rect.left() + 1.5, rect.bottom() - 16.0),
            ),
            2 => (
                egui::pos2(rect.right() - 1.5, rect.top() + 16.0),
                egui::pos2(rect.right() - 1.5, rect.bottom() - 16.0),
            ),
            3 => (
                egui::pos2(rect.left() + 16.0, rect.top() + 1.5),
                egui::pos2(rect.right() - 16.0, rect.top() + 1.5),
            ),
            4 => (
                egui::pos2(rect.left() + 16.0, rect.bottom() - 1.5),
                egui::pos2(rect.right() - 16.0, rect.bottom() - 1.5),
            ),
            _ => return,
        };
        let base_alpha = (fade * 78.0) as u8;
        if base_alpha > 2 {
            painter.line_segment(
                [start, end],
                Stroke::new(
                    3.2,
                    Color32::from_rgba_unmultiplied(165, 243, 252, base_alpha / 2),
                ),
            );
            painter.line_segment(
                [start, end],
                Stroke::new(
                    1.2,
                    Color32::from_rgba_unmultiplied(210, 245, 255, base_alpha),
                ),
            );
        }
        let span = end - start;
        let length = span.length().max(1.0);
        let dir = span / length;
        let travel = (progress * 1.16 - 0.08).clamp(0.0, 1.0);
        let head = start + span * travel;
        let glint_half = (length * 0.18).clamp(18.0, 68.0);
        let tail = head - dir * glint_half * 1.5;
        let tip = head + dir * glint_half * 0.35;
        let core_alpha = ((1.0 - progress).powf(0.7) * 238.0) as u8;
        if core_alpha > 3 {
            painter.line_segment(
                [tail, tip],
                Stroke::new(
                    6.5,
                    Color32::from_rgba_unmultiplied(
                        165,
                        243,
                        252,
                        (core_alpha as f32 * 0.22) as u8,
                    ),
                ),
            );
            painter.line_segment(
                [tail, tip],
                Stroke::new(
                    2.8,
                    Color32::from_rgba_unmultiplied(
                        210,
                        245,
                        255,
                        (core_alpha as f32 * 0.55) as u8,
                    ),
                ),
            );
            painter.line_segment(
                [
                    head - dir * glint_half * 0.65,
                    head + dir * glint_half * 0.28,
                ],
                Stroke::new(
                    1.6,
                    Color32::from_rgba_unmultiplied(255, 255, 255, core_alpha),
                ),
            );
        }
    }

    pub fn draw_wave(&self, painter: &egui::Painter, rect: Rect, now: Instant) {
        let Some(at) = self.wave_at else {
            return;
        };
        let elapsed = now.duration_since(at).as_secs_f32();
        if elapsed >= 0.85 {
            return;
        }
        let progress = (elapsed / 0.85).clamp(0.0, 1.0);
        let fade = (1.0 - progress) * (1.0 - progress);
        let (origin, center_angle) = match self.wave_edge {
            1 => (egui::pos2(rect.left(), rect.center().y), 0.0f32),
            2 => (
                egui::pos2(rect.right(), rect.center().y),
                std::f32::consts::PI,
            ),
            3 => (
                egui::pos2(rect.center().x, rect.top()),
                std::f32::consts::FRAC_PI_2,
            ),
            4 => (
                egui::pos2(rect.center().x, rect.bottom()),
                -std::f32::consts::FRAC_PI_2,
            ),
            _ => return,
        };
        let max_radius = rect.width().max(rect.height()) * 1.2;
        let radius = 8.0 + progress * max_radius;
        let steps = 52usize;
        let span = std::f32::consts::PI * 0.95;
        for (ring_scale, alpha_scale, width) in [(1.0f32, 1.0f32, 2.0f32), (0.72, 0.55, 1.4)] {
            let r = radius * ring_scale;
            let alpha = (fade * 95.0 * alpha_scale) as u8;
            if alpha < 2 {
                continue;
            }
            let color = Color32::from_rgba_unmultiplied(165, 243, 252, alpha);
            let mut prev: Option<Pos2> = None;
            for index in 0..=steps {
                let angle = center_angle - span * 0.5 + span * index as f32 / steps as f32;
                let point = origin + Vec2::new(angle.cos() * r, angle.sin() * r);
                if rounded_mask(point, rect, CARD_R as f32) > 0.05 {
                    if let Some(previous) = prev {
                        if rounded_mask(previous, rect, CARD_R as f32) > 0.05 {
                            painter.line_segment([previous, point], Stroke::new(width, color));
                        }
                    }
                }
                prev = Some(point);
            }
        }
    }
}

impl CastApp {
    pub(crate) fn step_window_snap(&mut self, context: &egui::Context, current: Pos2) {
        let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
        if self.pos_dragging {
            self.backgrounds.motion.cancel_snap();
            return;
        }
        let was_snapping = self.backgrounds.motion.is_snapping();
        if let Some(pos) = self.backgrounds.motion.snap_position(dt) {
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            self.expected_pos = Some(pos);
            crate::perf::request_anim(context);
            if was_snapping && !self.backgrounds.motion.is_snapping() {
                self.config.window_x = Some(pos.x);
                self.config.window_y = Some(pos.y);
                self.config.save();
                self.pending_pos = None;
                self.pending_pos_at = None;
                self.pos_release_pending = false;
            }
        }
        if self.pos_release_pending {
            if let Some(monitor) = context.input(|input| input.viewport().monitor_size) {
                let stretched = self.drag_overstretched;
                let (target, edge, should_snap) =
                    self.backgrounds
                        .motion
                        .snap_target(current, self.window_size, monitor);
                if (should_snap || stretched) && (target - current).length() > 0.1 {
                    let speed = self.drag_velocity.length();
                    let hit = (speed / 1100.0).clamp(0.0, 1.6) * if stretched { 1.2 } else { 1.0 };
                    let now = Instant::now();
                    self.backgrounds
                        .motion
                        .start_snap(current, target, edge, now);
                    self.pending_pos = Some(target);
                    self.pos_release_pending = false;
                    if edge > 0 {
                        self.card_impulse.impulse(-(12.0 + hit * 16.0));
                        let slosh_gain = 0.006 + 0.004 * hit;
                        self.backgrounds.motion.slosh += self.drag_velocity * slosh_gain;
                        let slosh_len = self.backgrounds.motion.slosh.length();
                        if slosh_len > 80.0 {
                            self.backgrounds.motion.slosh *= 80.0 / slosh_len;
                        }
                    }
                    self.drag_velocity = Vec2::ZERO;
                    self.drag_overstretched = false;
                    context.request_repaint();
                } else {
                    self.pos_release_pending = false;
                    self.pending_pos = None;
                    self.pending_pos_at = None;
                    self.drag_velocity = Vec2::ZERO;
                    self.drag_overstretched = false;
                    self.config.window_x = Some(current.x);
                    self.config.window_y = Some(current.y);
                    self.config.save();
                    self.expected_pos = Some(current);
                }
            }
        }
    }
}
