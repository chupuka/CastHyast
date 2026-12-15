use super::CastApp;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::time::Instant;

pub struct WindowMotion {
    pub vel: Vec2,
    prev_pos: Option<Pos2>,
    snap_from: Option<Pos2>,
    snap_to: Option<Pos2>,
    snap_at: Option<Instant>,
    pub ripple_at: Option<Instant>,
    ripple_edge: u8,
}

impl WindowMotion {
    pub fn new() -> Self {
        Self {
            vel: Vec2::ZERO,
            prev_pos: None,
            snap_from: None,
            snap_to: None,
            snap_at: None,
            ripple_at: None,
            ripple_edge: 0,
        }
    }

    pub fn update(&mut self, pos: Pos2, dragging: bool) {
        let delta = pos - self.prev_pos.unwrap_or(pos);
        if dragging {
            self.vel = self.vel * 0.4 + delta * 0.6;
        } else {
            self.vel *= 0.88;
        }
        self.prev_pos = Some(pos);
    }

    pub fn clamp_and_snap_target(&self, pos: Pos2, size: Vec2, monitor: Vec2) -> (Pos2, u8) {
        let max_x = (monitor.x - size.x - 12.0).max(12.0);
        let max_y = (monitor.y - size.y - 12.0).max(12.0);
        let clamped = egui::pos2(pos.x.clamp(12.0, max_x), pos.y.clamp(12.0, max_y));
        let candidates = [
            (pos.x, 1u8, egui::pos2(14.0, clamped.y)),
            (
                monitor.x - (pos.x + size.x),
                2u8,
                egui::pos2(monitor.x - size.x - 14.0, clamped.y),
            ),
            (pos.y, 3u8, egui::pos2(clamped.x, 14.0)),
            (
                monitor.y - (pos.y + size.y),
                4u8,
                egui::pos2(clamped.x, monitor.y - size.y - 14.0),
            ),
        ];
        let mut best: Option<(f32, u8, Pos2)> = None;
        for (distance, edge, target) in candidates {
            if distance < 28.0 && best.map(|(d, _, _)| distance < d).unwrap_or(true) {
                best = Some((distance, edge, target));
            }
        }
        match best {
            Some((_, edge, target)) => (
                egui::pos2(target.x.clamp(12.0, max_x), target.y.clamp(12.0, max_y)),
                edge,
            ),
            None => (clamped, 0),
        }
    }

    pub fn start_snap(&mut self, from: Pos2, to: Pos2, edge: u8, now: Instant) {
        self.snap_from = Some(from);
        self.snap_to = Some(to);
        self.snap_at = Some(now);
        if edge > 0 {
            self.ripple_at = Some(now);
            self.ripple_edge = edge;
        }
    }

    pub fn cancel_snap(&mut self) {
        self.snap_from = None;
        self.snap_to = None;
        self.snap_at = None;
    }

    pub fn snap_position(&mut self, now: Instant) -> Option<Pos2> {
        let from = self.snap_from?;
        let to = self.snap_to?;
        let at = self.snap_at?;
        let t = (now.duration_since(at).as_secs_f32() / 0.25).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.snap_from = None;
            self.snap_to = None;
            self.snap_at = None;
            return Some(to);
        }
        let eased = t * t * (3.0 - 2.0 * t);
        Some(from + (to - from) * eased)
    }

    pub fn draw_ripple(&self, painter: &egui::Painter, rect: Rect, now: Instant) {
        let Some(at) = self.ripple_at else { return };
        let elapsed = now.duration_since(at).as_secs_f32();
        if elapsed >= 0.6 {
            return;
        }
        let progress = elapsed / 0.6;
        let fade = (1.0 - progress) * (1.0 - progress);
        let alpha = (fade * 85.0) as u8;
        if alpha < 2 {
            return;
        }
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
        let soft = Color32::from_rgba_unmultiplied(165, 243, 252, alpha / 2);
        let bright = Color32::from_rgba_unmultiplied(165, 243, 252, alpha);
        painter.line_segment([start, end], Stroke::new(3.5, soft));
        painter.line_segment([start, end], Stroke::new(1.5, bright));
    }
}

impl CastApp {
    pub(crate) fn step_window_snap(&mut self, context: &egui::Context, current: Pos2) {
        if self.pos_dragging {
            self.backgrounds.motion.cancel_snap();
            return;
        }
        if let Some(pos) = self.backgrounds.motion.snap_position(Instant::now()) {
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            self.expected_pos = Some(pos);
        }
        if self.pos_release_pending {
            if let Some(monitor) = context.input(|input| input.viewport().monitor_size) {
                let (target, edge) = self.backgrounds.motion.clamp_and_snap_target(
                    current,
                    self.window_size,
                    monitor,
                );
                if (target - current).length() > 0.5 {
                    self.backgrounds
                        .motion
                        .start_snap(current, target, edge, Instant::now());
                    self.pending_pos = Some(target);
                }
            }
        }
    }
}
