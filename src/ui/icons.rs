use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq)]
pub enum IconKind {
    Mic,
    Stop,
    Gear,
    Close,
    TrayDown,
    Eye,
    EyeSlash,
    Clipboard,
    Check,
    Keyboard,
    Insert,
    Click,
    Hold,
    Refresh,
    Key,
    Globe,
    Lock,
    Shield,
    Trash,
}

pub enum BtnContent<'a> {
    Icon(IconKind, Color32),
    Text(&'a str),
}

pub fn draw_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let center = rect.center();
    match kind {
        IconKind::Mic => {
            painter.rect_stroke(
                Rect::from_center_size(center + Vec2::new(0.0, -1.8), Vec2::new(6.0, 9.0)),
                CornerRadius::same(3),
                Stroke::new(1.35, color),
                egui::epaint::StrokeKind::Inside,
            );
            let arc_center = center + Vec2::new(0.0, -0.5);
            let mut previous = None;
            for step in 0..=10 {
                let angle = (15.0 + step as f32 * 15.0).to_radians();
                let point = arc_center + Vec2::new(angle.cos() * 4.8, angle.sin() * 4.8);
                if let Some(prev) = previous {
                    icon_line(painter, prev, point, 1.35, color);
                }
                previous = Some(point);
            }
            icon_line(
                painter,
                center + Vec2::new(0.0, 4.3),
                center + Vec2::new(0.0, 6.2),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-3.6, 6.2),
                center + Vec2::new(3.6, 6.2),
                1.35,
                color,
            );
        }
        IconKind::Stop => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(9.0, 9.0)),
                CornerRadius::same(2),
                color,
            );
        }
        IconKind::Gear => {
            painter.circle_stroke(center, 3.1, Stroke::new(1.35, color));
            for tooth in 0..8 {
                let angle = (tooth as f32 * 45.0 + 22.5).to_radians();
                let dir = Vec2::new(angle.cos(), angle.sin());
                icon_line(painter, center + dir * 4.4, center + dir * 6.0, 1.35, color);
            }
        }
        IconKind::TrayDown => {
            icon_line(
                painter,
                center + Vec2::new(0.0, -5.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-3.5, -1.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(3.5, -1.0),
                center + Vec2::new(0.0, 2.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 2.8),
                center + Vec2::new(-5.0, 5.0),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(5.0, 2.8),
                center + Vec2::new(5.0, 5.0),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 5.0),
                center + Vec2::new(5.0, 5.0),
                1.35,
                color,
            );
        }
        IconKind::Close => {
            icon_line(
                painter,
                center + Vec2::new(-5.0, -5.0),
                center + Vec2::new(5.0, 5.0),
                1.3,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-5.0, 5.0),
                center + Vec2::new(5.0, -5.0),
                1.3,
                color,
            );
        }
        IconKind::Eye | IconKind::EyeSlash => {
            let mut previous_top = None;
            let mut previous_bottom = None;
            for step in 0..=8 {
                let f = step as f32 / 8.0;
                let x = -6.0 + 12.0 * f;
                let bulge = (f * std::f32::consts::PI).sin();
                let top = center + Vec2::new(x, -2.4 * bulge);
                let bottom = center + Vec2::new(x, 2.1 * bulge);
                if let Some(prev) = previous_top {
                    icon_line(painter, prev, top, 1.35, color);
                }
                if let Some(prev) = previous_bottom {
                    icon_line(painter, prev, bottom, 1.35, color);
                }
                previous_top = Some(top);
                previous_bottom = Some(bottom);
            }
            painter.circle_filled(center, 1.9, color);
            if kind == IconKind::EyeSlash {
                icon_line(
                    painter,
                    center + Vec2::new(-5.5, 4.2),
                    center + Vec2::new(5.5, -4.2),
                    1.25,
                    color,
                );
            }
        }
        IconKind::Clipboard => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.0, 11.0)),
                CornerRadius::same(2),
                Stroke::new(1.35, color),
                egui::epaint::StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, -5.0), Vec2::new(5.0, 3.0)),
                CornerRadius::same(1),
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-2.5, -1.0),
                center + Vec2::new(2.5, -1.0),
                1.2,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-2.5, 1.8),
                center + Vec2::new(1.5, 1.8),
                1.2,
                color,
            );
        }
        IconKind::Keyboard => {
            painter.rect_stroke(
                Rect::from_center_size(center, Vec2::new(12.0, 8.0)),
                CornerRadius::same(2),
                Stroke::new(1.3, color),
                egui::epaint::StrokeKind::Inside,
            );
            for row_y in [-2.0f32, 0.8] {
                for key_x in [-3.8f32, 0.0, 3.8] {
                    painter.circle_filled(center + Vec2::new(key_x, row_y), 0.75, color);
                }
            }
            icon_line(
                painter,
                center + Vec2::new(-2.6, 2.8),
                center + Vec2::new(2.6, 2.8),
                1.2,
                color,
            );
        }
        IconKind::Insert => {
            icon_line(
                painter,
                center + Vec2::new(-3.0, -4.5),
                center + Vec2::new(3.0, -4.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(0.0, -4.5),
                center + Vec2::new(0.0, 4.5),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-3.0, 4.5),
                center + Vec2::new(3.0, 4.5),
                1.35,
                color,
            );
        }
        IconKind::Click => {
            painter.circle_stroke(center, 4.4, Stroke::new(1.3, color));
            painter.circle_filled(center, 1.6, color);
            for dir in [
                Vec2::new(0.0, -1.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(-1.0, 0.0),
            ] {
                icon_line(painter, center + dir * 5.4, center + dir * 6.4, 1.2, color);
            }
        }
        IconKind::Hold => {
            painter.circle_stroke(center, 4.4, Stroke::new(2.6, color));
            painter.circle_filled(center, 1.6, color);
        }
        IconKind::Refresh => {
            let mut previous = None;
            for step in 0..=14 {
                let angle = (35.0 + step as f32 * 20.0).to_radians();
                let point = center + Vec2::new(angle.cos() * 4.8, angle.sin() * 4.8);
                if let Some(prev) = previous {
                    icon_line(painter, prev, point, 1.35, color);
                }
                previous = Some(point);
            }
            let end_angle = (35.0_f32 + 14.0 * 20.0).to_radians();
            let end = center + Vec2::new(end_angle.cos() * 4.8, end_angle.sin() * 4.8);
            icon_line(painter, end, end + Vec2::new(-2.4, 0.6), 1.35, color);
            icon_line(painter, end, end + Vec2::new(0.6, -2.4), 1.35, color);
        }
        IconKind::Key => {
            painter.circle_stroke(
                center + Vec2::new(-2.8, -2.8),
                2.9,
                Stroke::new(1.35, color),
            );
            icon_line(
                painter,
                center + Vec2::new(-0.8, -0.8),
                center + Vec2::new(4.2, 4.2),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(2.0, 2.0),
                center + Vec2::new(4.0, 1.0),
                1.35,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(3.4, 3.4),
                center + Vec2::new(5.4, 2.4),
                1.35,
                color,
            );
        }
        IconKind::Globe => {
            painter.circle_stroke(center, 5.2, Stroke::new(1.3, color));
            let mut previous = None;
            for step in 0..=20 {
                let angle = step as f32 / 20.0 * std::f32::consts::TAU;
                let point = center + Vec2::new(angle.cos() * 2.2, angle.sin() * 5.2);
                if let Some(prev) = previous {
                    icon_line(painter, prev, point, 1.15, color);
                }
                previous = Some(point);
            }
            icon_line(
                painter,
                center + Vec2::new(-5.2, 0.0),
                center + Vec2::new(5.2, 0.0),
                1.15,
                color,
            );
        }
        IconKind::Lock => {
            painter.rect_stroke(
                Rect::from_center_size(center + Vec2::new(0.0, 1.6), Vec2::new(8.0, 7.0)),
                CornerRadius::same(2),
                Stroke::new(1.35, color),
                egui::epaint::StrokeKind::Inside,
            );
            let mut previous = None;
            for step in 0..=10 {
                let angle = std::f32::consts::PI * (1.0 - step as f32 / 10.0);
                let point = center + Vec2::new(angle.cos() * 3.0, -1.9 - angle.sin() * 3.4);
                if let Some(prev) = previous {
                    icon_line(painter, prev, point, 1.35, color);
                }
                previous = Some(point);
            }
            painter.circle_filled(center + Vec2::new(0.0, 1.6), 1.4, color);
        }
        IconKind::Shield => {
            icon_line(painter, center + Vec2::new(0.0, -5.5), center + Vec2::new(4.2, -3.8), 1.35, color);
            icon_line(painter, center + Vec2::new(4.2, -3.8), center + Vec2::new(4.2, 0.5), 1.35, color);
            icon_line(painter, center + Vec2::new(4.2, 0.5), center + Vec2::new(0.0, 5.5), 1.35, color);
            icon_line(painter, center + Vec2::new(0.0, 5.5), center + Vec2::new(-4.2, 0.5), 1.35, color);
            icon_line(painter, center + Vec2::new(-4.2, 0.5), center + Vec2::new(-4.2, -3.8), 1.35, color);
            icon_line(painter, center + Vec2::new(-4.2, -3.8), center + Vec2::new(0.0, -5.5), 1.35, color);
            icon_line(painter, center + Vec2::new(-1.8, 0.0), center + Vec2::new(-0.6, 1.4), 1.35, color);
            icon_line(painter, center + Vec2::new(-0.6, 1.4), center + Vec2::new(1.9, -1.4), 1.35, color);
        }
        IconKind::Trash => {
            icon_line(painter, center + Vec2::new(-4.5, -2.5), center + Vec2::new(4.5, -2.5), 1.35, color);
            icon_line(painter, center + Vec2::new(-2.8, -2.5), center + Vec2::new(-2.4, 5.0), 1.35, color);
            icon_line(painter, center + Vec2::new(2.8, -2.5), center + Vec2::new(2.4, 5.0), 1.35, color);
            icon_line(painter, center + Vec2::new(-2.4, 5.0), center + Vec2::new(2.4, 5.0), 1.35, color);
            icon_line(painter, center + Vec2::new(-1.8, -4.8), center + Vec2::new(1.8, -4.8), 1.35, color);
            icon_line(painter, center + Vec2::new(0.0, -4.8), center + Vec2::new(0.0, -2.5), 1.35, color);
        }
        IconKind::Check => {
            icon_line(
                painter,
                center + Vec2::new(-4.2, 0.0),
                center + Vec2::new(-1.2, 2.8),
                1.6,
                color,
            );
            icon_line(
                painter,
                center + Vec2::new(-1.2, 2.8),
                center + Vec2::new(4.2, -3.2),
                1.6,
                color,
            );
        }
    }
}

fn icon_line(painter: &egui::Painter, a: Pos2, b: Pos2, width: f32, color: Color32) {
    painter.line_segment([a, b], Stroke::new(width, color));
    painter.circle_filled(a, width / 2.0, color);
    painter.circle_filled(b, width / 2.0, color);
}
