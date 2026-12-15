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
