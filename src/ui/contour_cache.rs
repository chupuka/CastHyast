use super::theme::rounded_rect_point;
use egui::{Pos2, Rect, Vec2};

struct ContourEntry {
    size: [u32; 2],
    radius: u32,
    samples: usize,
    points: Vec<Vec2>,
    normals: Vec<Vec2>,
}

pub(crate) struct ContourCache {
    entries: Vec<ContourEntry>,
}

impl ContourCache {
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::with_capacity(6),
        }
    }

    fn entry_index(&mut self, rect: Rect, radius: f32, samples: usize) -> usize {
        let size = [rect.width().to_bits(), rect.height().to_bits()];
        let radius_bits = radius.to_bits();
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.size == size && entry.radius == radius_bits && entry.samples == samples
        }) {
            return index;
        }
        let base = Rect::from_min_size(Pos2::ZERO, rect.size());
        let mut points = Vec::with_capacity(samples + 1);
        let mut normals = Vec::with_capacity(samples + 1);
        for i in 0..=samples {
            let t = (i as f32 / samples as f32).rem_euclid(1.0);
            let point = rounded_rect_point(base, radius, t);
            let prev = rounded_rect_point(base, radius, t - 0.0015);
            let next = rounded_rect_point(base, radius, t + 0.0015);
            let delta = next - prev;
            let tangent = if delta.length() > 0.0001 {
                delta.normalized()
            } else {
                Vec2::new(1.0, 0.0)
            };
            points.push(Vec2::new(point.x, point.y));
            normals.push(Vec2::new(-tangent.y, tangent.x));
        }
        if self.entries.len() >= 6 {
            self.entries.remove(0);
        }
        self.entries.push(ContourEntry {
            size,
            radius: radius_bits,
            samples,
            points,
            normals,
        });
        self.entries.len() - 1
    }

    pub(crate) fn points(&mut self, rect: Rect, radius: f32, samples: usize) -> &[Vec2] {
        let index = self.entry_index(rect, radius, samples);
        &self.entries[index].points
    }

    pub(crate) fn points_and_normals(
        &mut self,
        rect: Rect,
        radius: f32,
        samples: usize,
    ) -> (&[Vec2], &[Vec2]) {
        let index = self.entry_index(rect, radius, samples);
        let entry = &self.entries[index];
        (&entry.points, &entry.normals)
    }
}
