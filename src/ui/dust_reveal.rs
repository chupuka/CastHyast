use super::theme::lerp_color;
use egui::{Color32, FontId, Painter, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

const SCRAMBLE: &[u8] = b"azkxz8m3q9#2v7w4n6b5t1s0y+*";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RevealKind {
    StreamMelt,
    GlyphDecode,
    LetterWave,
    ElasticPop,
    SmokeGhost,
}

impl RevealKind {
    pub fn pick(r: f32) -> Self {
        match (r * 5.0).floor() as usize % 5 {
            0 => Self::StreamMelt,
            1 => Self::GlyphDecode,
            2 => Self::LetterWave,
            3 => Self::ElasticPop,
            _ => Self::SmokeGhost,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FlightKind {
    Arc,
    Fountain,
    Vortex,
}

impl FlightKind {
    pub fn pick(r: f32) -> Self {
        match (r * 10.0).floor() as usize {
            0..=4 => Self::Arc,
            5..=7 => Self::Fountain,
            _ => Self::Vortex,
        }
    }
}

pub fn flight_pos(
    kind: FlightKind,
    origin: Pos2,
    ctrl: Pos2,
    target: Pos2,
    t: f32,
    swirl_amp: f32,
    phase: f32,
) -> Pos2 {
    let s = match kind {
        FlightKind::Fountain => 1.0 - (1.0 - t).powf(2.1),
        FlightKind::Arc | FlightKind::Vortex => 1.0 - (1.0 - t).powf(1.55),
    };
    let inv = 1.0 - s;
    let mut x = inv * inv * origin.x + 2.0 * inv * s * ctrl.x + s * s * target.x;
    let mut y = inv * inv * origin.y + 2.0 * inv * s * ctrl.y + s * s * target.y;
    if kind == FlightKind::Vortex {
        let angle = phase + t * 9.0;
        let radius = (1.0 - t) * swirl_amp * 2.2 * (t / 0.14).clamp(0.0, 1.0);
        x += angle.cos() * radius;
        y += angle.sin() * radius * 0.75;
    } else {
        let arc = (t * std::f32::consts::PI).sin();
        x += arc * swirl_amp;
    }
    egui::pos2(x, y)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_word_reveal(
    painter: &Painter,
    galley: Arc<egui::Galley>,
    word: &str,
    pos: Pos2,
    line_h: f32,
    age: f32,
    kind: RevealKind,
    start_color: Color32,
    highlight: Color32,
    text_color: Color32,
    font: FontId,
    seed: u32,
    cache: &GalleyCache,
) {
    match kind {
        RevealKind::StreamMelt => {
            let wt = (age / 0.2).clamp(0.0, 1.0);
            let alpha_t = wt * wt * (3.0 - 2.0 * wt);
            let ease = 1.0 - (1.0 - wt).powi(3);
            let col = mix_alpha(start_color, text_color, (0.3 + 0.7 * alpha_t).clamp(0.0, 1.0), alpha_t);
            painter.galley_with_override_text_color(egui::pos2(pos.x, pos.y + (1.0 - ease) * 1.6), galley, col);
        }
        RevealKind::GlyphDecode => {
            if age < 0.17 {
                let chars: Vec<char> = word.chars().collect();
                let progress = (age / 0.17).clamp(0.0, 1.0);
                let locked = (progress * chars.len() as f32).floor() as usize;
                let tick = (age * 30.0) as u32;
                let mut s = String::with_capacity(word.len());
                for (idx, ch) in chars.iter().enumerate() {
                    if idx < locked {
                        s.push(*ch);
                    } else {
                        let h = hash32(seed ^ (idx as u32).wrapping_mul(97), tick);
                        s.push(SCRAMBLE[(h as usize) % SCRAMBLE.len()] as char);
                    }
                }
                let flicker = 0.78 + 0.22 * ((age * 90.0).sin());
                let a = (0.4 + 0.6 * progress) * flicker;
                let col = mix_alpha(highlight, start_color, 0.5, a.clamp(0.0, 1.0));
                painter.galley_with_override_text_color(pos, painter.layout_no_wrap(s, font, Color32::WHITE), col);
            } else {
                let wt = ((age - 0.17) / 0.08).clamp(0.0, 1.0);
                painter.galley_with_override_text_color(pos, galley, mix_alpha(start_color, text_color, wt, wt));
            }
        }
        RevealKind::LetterWave => {
            if age < 0.34 {
                let chars: Vec<char> = word.chars().collect();
                let n = chars.len().max(1) as f32;
                let step = 0.16 / n;
                let mut x = pos.x;
                for (idx, ch) in chars.iter().enumerate() {
                    let cw = cache.char_width(3, *ch, 6.5);
                    let local_t = ((age - idx as f32 * step) / 0.14).clamp(0.0, 1.0);
                    if local_t > 0.01 {
                        let a = local_t * local_t * (3.0 - 2.0 * local_t);
                        let y_off = (1.0 - local_t).powi(2) * (line_h * 0.45);
                        let col = mix_alpha(highlight, text_color, local_t, a);
                        cache.draw_char(painter, 3, *ch, egui::pos2(x, pos.y + y_off + line_h * 0.5), col, PosAlign::LeftCenter);
                    }
                    x += cw;
                }
            } else {
                painter.galley_with_override_text_color(pos, galley, Color32::from_rgb(text_color.r(), text_color.g(), text_color.b()));
            }
        }
        RevealKind::ElasticPop => {
            let t = (age / 0.3).clamp(0.0, 1.0);
            let back = t - 1.0;
            let overshoot = 1.0 + 2.1 * back * back * back + 1.1 * back * back;
            let y_off = -12.0 * (1.0 - overshoot);
            let a = (age / 0.13).clamp(0.0, 1.0);
            let col = mix_alpha(lerp_color(start_color, highlight, 0.65), text_color, t, a);
            painter.galley_with_override_text_color(egui::pos2(pos.x, pos.y + y_off), galley, col);
        }
        RevealKind::SmokeGhost => {
            let t = (age / 0.28).clamp(0.0, 1.0);
            let inv = 1.0 - t;
            if t < 1.0 {
                let g1 = mix_alpha(start_color, highlight, 0.4, 0.36 * inv * inv);
                let g2 = mix_alpha(highlight, start_color, 0.5, 0.22 * inv * inv);
                painter.galley_with_override_text_color(
                    egui::pos2(pos.x - 5.5 * inv, pos.y - 6.5 * inv),
                    galley.clone(),
                    g1,
                );
                painter.galley_with_override_text_color(
                    egui::pos2(pos.x + 4.5 * inv, pos.y - 11.0 * inv),
                    galley.clone(),
                    g2,
                );
            }
            let ease = 1.0 - inv.powi(3);
            let a = (t / 0.85).clamp(0.0, 1.0).powf(1.3);
            let col = mix_alpha(start_color, text_color, ease, a);
            painter.galley_with_override_text_color(
                egui::pos2(pos.x, pos.y + (1.0 - ease) * 4.5),
                galley,
                col,
            );
        }
    }
}

fn mix_alpha(a: Color32, b: Color32, t: f32, alpha: f32) -> Color32 {
    let c = lerp_color(a, b, t.clamp(0.0, 1.0));
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn hash32(a: u32, b: u32) -> u32 {
    let h = a.wrapping_mul(374_761_393).wrapping_add(b.wrapping_mul(668_265_263)) ^ 0x9E37_79B9;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

pub fn bezier_ctrl(origin: Pos2, target: Pos2, kind: FlightKind, r1: f32, r2: f32) -> Pos2 {
    let bend = (r1 - 0.5) * 52.0 + (target.x - origin.x) * (r2 - 0.3) * 0.55;
    let lift = match kind {
        FlightKind::Fountain => 22.0 + r1 * 26.0,
        FlightKind::Vortex => -2.0 - r2 * 8.0,
        FlightKind::Arc => 3.0 + r2 * 14.0,
    };
    let base_y = (origin.y + target.y) * 0.5 - lift;
    egui::pos2((origin.x + target.x) * 0.5 + bend, base_y)
}

pub const ASCII_DENSE: &[u8] = b"@#%&W8B$0XOQ*";
pub const ASCII_MID: &[u8] = b"+*=?~^/|xzkvuoy73;";
pub const ASCII_LIGHT: &[u8] = b".,:;^~-iIl1";

pub fn pool_char(seed: u32) -> char {
    const POOL: &[u8] = b"z8k#x3m9q2v7w4n6b5t1s0y+%*";
    POOL[(seed % POOL.len() as u32) as usize] as char
}

pub fn ascii_pick(ramp: &[u8], seed: u32) -> char {
    ramp[(seed % ramp.len() as u32) as usize] as char
}

pub fn hash2(a: u32, b: u32) -> u32 {
    let h = a
        .wrapping_mul(374_761_393)
        .wrapping_add(b.wrapping_mul(668_265_263))
        ^ 0x27D4_EB2D;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

pub struct CellBoil {
    pub tick_seed: u32,
    pub flare: f32,
    pub spark: bool,
}

pub fn cell_boil(time: f32, col: u32, row: u32, base_speed: f32) -> CellBoil {
    let ph = (hash2(col, row ^ 0xA511) % 1000) as f32 / 1000.0;
    let speed = base_speed * (0.55 + 1.1 * ph);
    let local = time * speed + ph * 37.0;
    let tick = local.floor() as u32;
    let frac = local.fract();
    let flare = (1.0 - frac).powi(4);
    let tick_seed = hash2(col ^ 0xBEEF, row.wrapping_mul(31).wrapping_add(tick));
    CellBoil {
        tick_seed,
        flare,
        spark: tick_seed % 89 == 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PosAlign {
    Center,
    LeftCenter,
}

pub struct GalleyCache {
    map: HashMap<(u8, char), Arc<egui::Galley>>,
}

impl Default for GalleyCache {
    fn default() -> Self {
        Self {
            map: HashMap::with_capacity(256),
        }
    }
}

impl GalleyCache {
    pub fn ensure_chars<I: IntoIterator<Item = char>>(
        &mut self,
        painter: &Painter,
        slot: u8,
        font: FontId,
        chars: I,
    ) {
        for ch in chars {
            if ch == ' ' {
                continue;
            }
            let key = (slot, ch);
            if !self.map.contains_key(&key) {
                let g = painter.layout_no_wrap(ch.to_string(), font.clone(), Color32::WHITE);
                self.map.insert(key, g);
            }
        }
    }

    pub fn char_width(&self, slot: u8, ch: char, fallback: f32) -> f32 {
        self.map
            .get(&(slot, ch))
            .map(|g| g.size().x)
            .unwrap_or(fallback)
    }

    pub fn draw_char(
        &self,
        painter: &Painter,
        slot: u8,
        ch: char,
        pos: Pos2,
        col: Color32,
        align: PosAlign,
    ) -> bool {
        if let Some(g) = self.map.get(&(slot, ch)) {
            let p = match align {
                PosAlign::Center => egui::pos2(pos.x - g.size().x * 0.5, pos.y - g.size().y * 0.5),
                PosAlign::LeftCenter => egui::pos2(pos.x, pos.y - g.size().y * 0.5),
            };
            painter.galley_with_override_text_color(p, g.clone(), col);
            true
        } else {
            false
        }
    }
}
