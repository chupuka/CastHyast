use super::dust_reveal::{
    ascii_pick, bezier_ctrl, cell_boil, draw_word_reveal, flight_pos, hash2, pool_char, FlightKind,
    GalleyCache, PosAlign, RevealKind, ASCII_DENSE, ASCII_LIGHT, ASCII_MID,
};
use super::theme::lerp_color;
use egui::{Color32, FontId, Pos2, Rect, Vec2};
use std::sync::Arc;
use std::time::Instant;

const FADE_WINDOW: f32 = 0.36;
const GLYPH_POOL: &[u8] = b"z8k#x3m9q2v7w4n6b5t1s0y+";

struct DustParticle {
    birth: Instant,
    life: f32,
    origin: Pos2,
    ctrl: Pos2,
    target: Pos2,
    size: f32,
    glyph: Option<char>,
    target_letter: Option<char>,
    seed: u32,
    color_mix: f32,
    swirl: f32,
    strength: f32,
    flight: FlightKind,
    phase: f32,
}

struct WordLife {
    text: String,
    born: Instant,
    spawned: bool,
    kind: RevealKind,
    tint: f32,
    seed: u32,
}

struct PlacedWord {
    row: usize,
    x: f32,
    width: f32,
    galley: Arc<egui::Galley>,
}

pub struct VoiceDust {
    words: Vec<WordLife>,
    particles: Vec<DustParticle>,
    view_offset: f32,
    cursor: Pos2,
    mound_x: f32,
    envelope: f32,
    focus_frac: f32,
    emit_accum: f32,
    last_word_at: Option<Instant>,
    cursor_ready: bool,
    mound_phase: f32,
    next_gust_at: f32,
    last_frame: Option<Instant>,
    rng: u64,
    cache: GalleyCache,
    mound_chars: Vec<char>,
    particle_chars: Vec<char>,
}

impl Default for VoiceDust {
    fn default() -> Self {
        Self {
            words: Vec::new(),
            particles: Vec::new(),
            view_offset: 0.0,
            cursor: Pos2::ZERO,
            mound_x: 0.0,
            envelope: 0.0,
            focus_frac: 0.5,
            emit_accum: 0.0,
            last_word_at: None,
            cursor_ready: false,
            mound_phase: 0.0,
            next_gust_at: 0.0,
            last_frame: None,
            rng: 0x9E37_79B9_7F4A_7C15,
            cache: GalleyCache::default(),
            mound_chars: ASCII_DENSE
                .iter()
                .chain(ASCII_MID.iter())
                .chain(ASCII_LIGHT.iter())
                .map(|b| *b as char)
                .collect(),
            particle_chars: ASCII_MID
                .iter()
                .chain(ASCII_DENSE.iter())
                .map(|b| *b as char)
                .chain((0..32).map(|i| pool_char(i * 7)))
                .chain(b"z8k#x3m9q2v7w4n6b5t1s0y+".iter().map(|b| *b as char))
                .collect(),
        }
    }
}

impl VoiceDust {
    pub fn clear(&mut self) {
        self.words.clear();
        self.particles.clear();
        self.view_offset = 0.0;
        self.envelope = 0.0;
        self.emit_accum = 0.0;
        self.last_word_at = None;
        self.cursor_ready = false;
        self.last_frame = None;
        self.next_gust_at = 0.0;
        let r = self.next_rand();
        self.mound_phase = r * 120.0;
    }

    pub fn envelope(&self) -> f32 {
        self.envelope
    }

    pub fn focus_x(&self) -> f32 {
        self.focus_frac
    }

    fn next_rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        ((self.rng >> 40) as u32 as f32) / (u32::MAX >> 8) as f32
    }

    fn next_char(&mut self) -> char {
        let idx = (self.next_rand() * GLYPH_POOL.len() as f32) as usize % GLYPH_POOL.len();
        GLYPH_POOL[idx] as char
    }

    fn hash_unit(a: u32, b: u32) -> f32 {
        ((hash2(a, b) % 10_000) as f32) / 10_000.0
    }

    fn mound_height(&self, rect: Rect, u: f32, time: f32) -> f32 {
        let peak = self.focus_frac.clamp(0.08, 0.92);
        let sigma = 0.105 + 0.09 * self.envelope + 0.018 * (time * 1.9 + self.mound_phase).sin();
        let d = u - peak;
        let bell = (-(d * d) / (2.0 * sigma * sigma)).exp();
        let wide_s = sigma * 2.8;
        let base_w = (-(d * d) / (2.0 * wide_s * wide_s)).exp();
        let ph = self.mound_phase;
        let ripple = 0.5 + 0.5 * (time * 4.6 - u * 26.0 + ph).sin();
        let cross = (time * 7.3 + u * 43.0 + ph * 1.7).sin();
        let env = self.envelope;
        let h_max = (rect.height() - 38.0).clamp(8.0, 33.0);
        let shape = bell * (0.26 + 0.74 * env)
            + 0.2 * base_w * (0.5 + 0.5 * env)
            + (0.04 + 0.11 * env) * ripple * bell
            + (0.015 + 0.04 * env) * cross * bell;
        (h_max * shape + 2.0 * base_w).clamp(1.8, h_max)
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        text: &str,
        theme_id: &str,
        accent: Color32,
        accent2: Color32,
        eq: Color32,
        level: f32,
    ) {
        if rect.width() < 40.0 || rect.height() < 18.0 {
            return;
        }
        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|at| now.duration_since(at).as_secs_f32().clamp(0.001, 0.05))
            .unwrap_or(1.0 / 60.0);
        self.last_frame = Some(now);
        let time = ui.ctx().input(|i| i.time) as f32;
        crate::perf::request_anim(ui.ctx());

        let mut painter = ui.painter().clone();
        painter.set_clip_rect(rect);

        let c_a = lerp_color(accent, eq, 0.58);
        let c_b = lerp_color(accent2, eq, 0.42);
        let font = FontId::proportional(12.0);
        let glyph_font = FontId::monospace(7.6);
        let letter_font = FontId::proportional(11.6);
        let mound_font = FontId::monospace(6.9);
        self.cache.ensure_chars(
            &painter,
            0,
            mound_font.clone(),
            self.mound_chars.iter().copied(),
        );
        self.cache.ensure_chars(
            &painter,
            1,
            glyph_font.clone(),
            self.particle_chars.iter().copied(),
        );
        self.cache
            .ensure_chars(&painter, 2, letter_font.clone(), text.chars());
        self.cache
            .ensure_chars(&painter, 3, font.clone(), text.chars());
        let line_h = 14.8f32;
        let max_rows = ((rect.height() - 35.0) / line_h).floor().clamp(1.0, 2.0);
        let text_bottom = (rect.top() + max_rows * line_h + 1.5).min(rect.bottom() - 6.0);

        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            self.words.clear();
            self.view_offset = 0.0;
        } else {
            let mut prefix = 0usize;
            while prefix < words.len()
                && prefix < self.words.len()
                && self.words[prefix].text.as_str() == words[prefix]
            {
                prefix += 1;
            }
            let mut tail_words = Vec::with_capacity(words.len() - prefix);
            let mut fresh_bursts = 0usize;
            let mut saw_new = false;
            for (i, word) in words.iter().enumerate().skip(prefix) {
                let unchanged_old = i < self.words.len() && self.words[i].text.as_str() == *word;
                let mut born = if unchanged_old {
                    self.words[i].born
                } else {
                    now
                };
                let mut spawned = unchanged_old && self.words[i].spawned;
                let kind = if unchanged_old {
                    self.words[i].kind
                } else {
                    let r = self.next_rand();
                    RevealKind::pick(r)
                };
                let tint = if unchanged_old {
                    self.words[i].tint
                } else {
                    self.next_rand()
                };
                let seed = if unchanged_old {
                    self.words[i].seed
                } else {
                    let r = self.next_rand();
                    (r * 4_000_000_000.0) as u32
                };
                if !spawned {
                    saw_new = true;
                    if fresh_bursts >= 6 {
                        born = now - std::time::Duration::from_millis(280);
                        spawned = true;
                    } else {
                        fresh_bursts += 1;
                    }
                }
                tail_words.push(WordLife {
                    text: (*word).to_string(),
                    born,
                    spawned,
                    kind,
                    tint,
                    seed,
                });
            }
            if saw_new {
                self.last_word_at = Some(now);
            }
            self.words.truncate(prefix);
            self.words.extend(tail_words);
        }

        let space_w = painter
            .layout_no_wrap(" ".to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            .max(3.0);
        let mut placed: Vec<PlacedWord> = Vec::with_capacity(words.len());
        let mut cur_row = 0usize;
        let mut cur_x = 0.0f32;
        let mut in_row = 0usize;
        for word in &words {
            let galley = painter.layout_no_wrap((*word).to_string(), font.clone(), Color32::WHITE);
            let width = galley.size().x;
            if in_row > 0 && cur_x + width > rect.width() {
                cur_row += 1;
                cur_x = 0.0;
                in_row = 0;
            }
            if in_row > 0 {
                cur_x += space_w;
            }
            placed.push(PlacedWord {
                row: cur_row,
                x: cur_x,
                width,
                galley,
            });
            cur_x += width;
            in_row += 1;
        }

        let total_lines = (cur_row + 1) as f32;
        let target_offset = (total_lines - max_rows).max(0.0);
        self.view_offset += (target_offset - self.view_offset) * (1.0 - (-dt * 15.0).exp());

        let last_item = placed.last();
        let cursor_target = if let Some(last) = last_item {
            let row_top = rect.top() + 1.0 + (last.row as f32 - self.view_offset) * line_h;
            egui::pos2(
                (rect.left() + last.x + last.width + 2.5).min(rect.right() - 6.0),
                row_top + line_h * 0.5,
            )
        } else {
            egui::pos2(rect.center().x, rect.top() + 9.0)
        };
        let mound_target_x = if words.is_empty() {
            rect.center().x
        } else {
            cursor_target
                .x
                .clamp(rect.left() + 20.0, rect.right() - 20.0)
        };
        if !self.cursor_ready {
            self.cursor = cursor_target;
            self.mound_x = mound_target_x;
            self.cursor_ready = true;
        } else {
            self.cursor = self.cursor + (cursor_target - self.cursor) * (1.0 - (-dt * 20.0).exp());
            self.mound_x += (mound_target_x - self.mound_x) * (1.0 - (-dt * 11.0).exp());
        }
        self.focus_frac = ((self.mound_x - rect.left()) / rect.width()).clamp(0.05, 0.95);

        let recent = self
            .last_word_at
            .map(|at| (1.0 - (now - at).as_secs_f32() / 0.7).max(0.0))
            .unwrap_or(0.0);
        let env_target = (level * 2.4 + recent * 0.22).clamp(0.04, 1.0);
        let env_k = 1.0
            - (-dt
                * if env_target > self.envelope {
                    13.0
                } else {
                    5.5
                })
            .exp();
        self.envelope += (env_target - self.envelope) * env_k;

        self.draw_mound(&painter, &self.cache, rect, time, theme_id, c_a, c_b, eq);

        let text_clip = Rect::from_min_max(
            egui::pos2(rect.left() - 1.0, rect.top() - 1.0),
            egui::pos2(rect.right() + 1.0, text_bottom),
        );
        let text_painter = painter.clone().with_clip_rect(text_clip);
        let text_rgb = lerp_color(Color32::from_rgb(236, 238, 245), eq, 0.12);

        let mut feed_target: Option<(Rect, Vec<char>)> = None;
        let mut pending_bursts: Vec<(Rect, f32, Vec<char>)> = Vec::new();
        for (index, item) in placed.iter().enumerate() {
            let row_top = rect.top() + 1.0 + (item.row as f32 - self.view_offset) * line_h;
            if row_top > text_bottom + 2.0 || row_top + line_h < rect.top() - 2.0 {
                continue;
            }
            let (born, spawned, seed) = {
                let entry = &self.words[index];
                (entry.born, entry.spawned, entry.seed)
            };
            let age = (now - born).as_secs_f32().max(0.0);
            let word_rect = Rect::from_min_size(
                egui::pos2(rect.left() + item.x, row_top),
                Vec2::new(item.width, line_h),
            );
            let wchars: Vec<char> = if age < FADE_WINDOW {
                words[index].chars().collect()
            } else {
                Vec::new()
            };
            if !spawned {
                self.words[index].spawned = true;
                if age < 0.12 {
                    let scale = 0.7 + (seed % 100) as f32 / 100.0 * 0.85;
                    pending_bursts.push((word_rect, scale, wchars.clone()));
                }
            }
            if age < FADE_WINDOW {
                feed_target = Some((word_rect, wchars));
            }
        }

        for (word_rect, scale, wchars) in pending_bursts {
            self.spawn_word_bursts(rect, word_rect, time, scale, &wchars);
        }

        self.spawn_gusts(rect, time);

        let env = self.envelope;
        let speaking = env > 0.07 || feed_target.is_some();
        let stream_rate = if feed_target.is_some() {
            38.0 + 66.0 * env
        } else if speaking {
            22.0 + 36.0 * env
        } else {
            5.0
        };
        self.emit_accum += stream_rate * dt;
        let mut spawn_count = self.emit_accum.floor() as usize;
        self.emit_accum -= spawn_count as f32;
        spawn_count = spawn_count.min(11);

        let cursor = self.cursor;
        let mound_x = self.mound_x;
        let base_y = rect.bottom();
        for _ in 0..spawn_count {
            let ox_spread = (self.next_rand() - 0.5) * (0.28 + 0.34 * env) * rect.width() * 0.52;
            let ox = (mound_x + ox_spread).clamp(rect.left() + 4.0, rect.right() - 4.0);
            let u_ox = ((ox - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let mh = self.mound_height(rect, u_ox, time);
            let depth = 0.22 + self.next_rand() * 0.86;
            let oy = (base_y - mh * depth).min(rect.bottom() - 1.0);
            let mut target_letter = None;
            let mut target = if let Some((wr, wchars)) = &feed_target {
                if !wchars.is_empty() {
                    let ci = (self.next_rand() * wchars.len() as f32) as usize % wchars.len();
                    target_letter = Some(wchars[ci]);
                    let cw = (wr.width() / wchars.len() as f32).max(2.0);
                    egui::pos2(
                        (wr.left() + (ci as f32 + 0.5) * cw).min(wr.right()),
                        wr.top() + wr.height() * (0.25 + 0.5 * self.next_rand()),
                    )
                } else {
                    cursor
                }
            } else if speaking {
                egui::pos2(
                    cursor.x + (self.next_rand() - 0.5) * 7.0,
                    cursor.y + (self.next_rand() - 0.5) * 7.0,
                )
            } else {
                egui::pos2(
                    ox + (self.next_rand() - 0.5) * 12.0,
                    oy - (8.0 + 18.0 * self.next_rand()),
                )
            };
            if target_letter.is_some() {
                target.x = (target.x + (self.next_rand() - 0.5) * 2.4)
                    .clamp(rect.left() + 2.0, rect.right() - 2.0);
            }
            let to_word = feed_target.is_some() || speaking;
            let fr = self.next_rand();
            let flight = FlightKind::pick(fr);
            let cr1 = self.next_rand();
            let cr2 = self.next_rand();
            let ctrl = bezier_ctrl(egui::pos2(ox, oy), target, flight, cr1, cr2);
            let life = if target_letter.is_some() {
                0.42 + self.next_rand() * 0.22
            } else if to_word {
                match flight {
                    FlightKind::Fountain => 0.5 + self.next_rand() * 0.32,
                    FlightKind::Vortex => 0.46 + self.next_rand() * 0.3,
                    FlightKind::Arc => 0.4 + self.next_rand() * 0.3,
                }
            } else {
                0.3 + self.next_rand() * 0.26
            };
            let size = 0.7 + self.next_rand() * 0.7;
            let glyph = if target_letter.is_some() {
                Some(self.next_char())
            } else {
                let glyph_chance = if theme_id == "horizon" {
                    0.55
                } else if theme_id == "arc" {
                    0.26
                } else {
                    0.2
                };
                if self.next_rand() < glyph_chance {
                    Some(self.next_char())
                } else {
                    None
                }
            };
            let seed = (self.next_rand() * 4_000_000_000.0) as u32;
            let color_mix = self.next_rand();
            let swirl = match flight {
                FlightKind::Vortex => 1.3 + self.next_rand() * 2.8,
                _ => (self.next_rand() - 0.5) * 14.0,
            };
            let strength = if target_letter.is_some() {
                0.85 + 0.15 * self.next_rand()
            } else if to_word {
                0.6 + 0.4 * self.next_rand()
            } else {
                0.28 + 0.25 * self.next_rand()
            };
            let phase = self.next_rand() * std::f32::consts::TAU;
            self.particles.push(DustParticle {
                birth: now,
                life,
                origin: egui::pos2(ox, oy),
                ctrl,
                target,
                size,
                glyph,
                target_letter,
                seed,
                color_mix,
                swirl,
                strength,
                flight,
                phase,
            });
        }

        if self.particles.len() > 330 {
            let drop = self.particles.len() - 290;
            self.particles.drain(..drop);
        }
        self.particles
            .retain(|p| (now - p.birth).as_secs_f32() < p.life);

        let matrix_style = theme_id == "horizon";
        for p in &self.particles {
            let born_t = (now - p.birth).as_secs_f32();
            let t = (born_t / p.life).clamp(0.0, 1.0);
            let pos = flight_pos(p.flight, p.origin, p.ctrl, p.target, t, p.swirl, p.phase);
            let fade_in = (t / 0.1).clamp(0.0, 1.0);
            let is_letter_phase = p.target_letter.is_some() && t >= 0.64;
            let fade_out = if p.target_letter.is_some() {
                1.0 - smooth01((t - 0.83) / 0.17)
            } else {
                1.0 - smooth01((t - 0.52) / 0.48)
            };
            let boost = if is_letter_phase { 1.2 } else { 1.0 };
            let alpha = (fade_in * fade_out * p.strength * (0.65 + 0.35 * t) * boost * 245.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            if alpha < 4 {
                continue;
            }
            if let Some(real_ch) = p.target_letter {
                if is_letter_phase {
                    let col = lerp_color_alpha(c_a, text_rgb, 0.85, alpha);
                    self.cache
                        .draw_char(&painter, 2, real_ch, pos, col, PosAlign::Center);
                } else {
                    let tick = (born_t * 34.0) as u32;
                    let ch = pool_char(hash2(p.seed, tick));
                    let col = lerp_color_alpha(c_a, eq, (t * 1.2).clamp(0.0, 1.0), alpha);
                    self.cache
                        .draw_char(&painter, 1, ch, pos, col, PosAlign::Center);
                }
            } else if let Some(ch) = p.glyph {
                let col = lerp_color_alpha(c_a, c_b, p.color_mix, alpha);
                self.cache
                    .draw_char(&painter, 1, ch, pos, col, PosAlign::Center);
            } else if matrix_style {
                let side = (p.size * 1.6).max(1.3);
                let col = lerp_color_alpha(c_a, c_b, p.color_mix, alpha);
                painter.rect_filled(
                    Rect::from_center_size(pos, Vec2::splat(side)),
                    egui::CornerRadius::same(0),
                    col,
                );
            } else {
                let r = p.size * (1.0 - 0.25 * t);
                let col = lerp_color_alpha(c_a, c_b, p.color_mix, alpha);
                painter.circle_filled(
                    pos,
                    r + 1.4,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha / 5),
                );
                painter.circle_filled(pos, r, col);
            }
        }

        for (index, item) in placed.iter().enumerate() {
            let row_top = rect.top() + 1.0 + (item.row as f32 - self.view_offset) * line_h;
            if row_top > text_bottom + 2.0 || row_top + line_h < rect.top() - 2.0 {
                continue;
            }
            let (born, kind, tint, seed) = {
                let entry = &self.words[index];
                (entry.born, entry.kind, entry.tint, entry.seed)
            };
            let age = (now - born).as_secs_f32().max(0.0);
            let start_col = if tint < 0.45 {
                c_a
            } else if tint < 0.8 {
                c_b
            } else {
                eq
            };
            draw_word_reveal(
                &text_painter,
                item.galley.clone(),
                &words[index],
                egui::pos2(rect.left() + item.x, row_top),
                line_h,
                age,
                kind,
                start_col,
                eq,
                text_rgb,
                font.clone(),
                seed,
                &self.cache,
            );
        }
    }

    fn spawn_gusts(&mut self, rect: Rect, time: f32) {
        if self.next_gust_at <= 0.0 {
            self.next_gust_at = time + 0.6 + self.next_rand() * 1.2;
            return;
        }
        if time < self.next_gust_at {
            return;
        }
        self.next_gust_at = time + 1.3 + self.next_rand() * 2.0;
        if self.envelope < 0.08 {
            return;
        }
        let r_count = self.next_rand();
        let count = 6 + (r_count * 10.0) as usize;
        let dir = if self.next_rand() < 0.5 { -1.0 } else { 1.0 };
        let spread = (0.4 + self.next_rand() * 0.6) * dir;
        for _ in 0..count {
            let ox = (self.mound_x + (self.next_rand() - 0.5) * rect.width() * 0.36)
                .clamp(rect.left() + 4.0, rect.right() - 4.0);
            let u_ox = ((ox - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let oy = rect.bottom()
                - self.mound_height(rect, u_ox, time) * (0.6 + 0.4 * self.next_rand());
            let drift_x = ox + spread * (14.0 + self.next_rand() * 34.0);
            let lift = 8.0 + self.next_rand() * (14.0 + 14.0 * self.envelope);
            let target = egui::pos2(
                drift_x.clamp(rect.left() + 4.0, rect.right() - 4.0),
                (oy - lift).max(rect.top() + 34.0),
            );
            let flight = if self.next_rand() < 0.6 {
                FlightKind::Fountain
            } else {
                FlightKind::Vortex
            };
            let cr1 = self.next_rand();
            let cr2 = self.next_rand();
            let ctrl = bezier_ctrl(egui::pos2(ox, oy), target, flight, cr1, cr2);
            let life = 0.55 + self.next_rand() * 0.45;
            let size = 0.65 + self.next_rand() * 0.55;
            let glyph = if self.next_rand() < 0.38 {
                Some(self.next_char())
            } else {
                None
            };
            let seed = (self.next_rand() * 4_000_000_000.0) as u32;
            let color_mix = self.next_rand();
            let swirl = (self.next_rand() - 0.5) * 10.0;
            let strength = 0.28 + self.next_rand() * 0.32;
            let phase = self.next_rand() * std::f32::consts::TAU;
            self.particles.push(DustParticle {
                birth: Instant::now(),
                life,
                origin: egui::pos2(ox, oy),
                ctrl,
                target,
                size,
                glyph,
                target_letter: None,
                seed,
                color_mix,
                swirl,
                strength,
                flight,
                phase,
            });
        }
    }

    fn spawn_word_bursts(
        &mut self,
        rect: Rect,
        word_rect: Rect,
        time: f32,
        scale: f32,
        wchars: &[char],
    ) {
        let count = (((word_rect.width() / 8.5).round() as f32) * scale)
            .round()
            .clamp(4.0, 12.0) as usize;
        let flight = FlightKind::pick(self.next_rand());
        for _ in 0..count {
            let ci = if !wchars.is_empty() {
                (self.next_rand() * wchars.len() as f32) as usize % wchars.len()
            } else {
                0
            };
            let (tx, target_letter) = if !wchars.is_empty() {
                let cw = word_rect.width() / wchars.len() as f32;
                (word_rect.left() + (ci as f32 + 0.5) * cw, Some(wchars[ci]))
            } else {
                (
                    word_rect.left() + 1.0 + self.next_rand() * (word_rect.width() - 2.0).max(1.0),
                    None,
                )
            };
            let ty = word_rect.top() + word_rect.height() * (0.28 + 0.44 * self.next_rand());
            let ox = (self.mound_x + (self.next_rand() - 0.5) * rect.width() * 0.34)
                .clamp(rect.left() + 4.0, rect.right() - 4.0);
            let u_ox = ((ox - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let oy = rect.bottom()
                - self.mound_height(rect, u_ox, time) * (0.4 + 0.6 * self.next_rand());
            let target = egui::pos2(tx, ty);
            let cr1 = self.next_rand();
            let cr2 = self.next_rand();
            let ctrl = bezier_ctrl(egui::pos2(ox, oy), target, flight, cr1, cr2);
            let life = 0.34 + self.next_rand() * 0.2;
            let size = 0.65 + self.next_rand() * 0.65;
            let glyph = if target_letter.is_some() || self.next_rand() < 0.42 {
                Some(self.next_char())
            } else {
                None
            };
            let seed = (self.next_rand() * 4_000_000_000.0) as u32;
            let color_mix = self.next_rand();
            let swirl = match flight {
                FlightKind::Vortex => 1.4 + self.next_rand() * 2.4,
                _ => (self.next_rand() - 0.5) * 11.0,
            };
            let strength = 0.75 + self.next_rand() * 0.25;
            let phase = self.next_rand() * std::f32::consts::TAU;
            self.particles.push(DustParticle {
                birth: Instant::now(),
                life,
                origin: egui::pos2(ox, oy),
                ctrl,
                target,
                size,
                glyph,
                target_letter,
                seed,
                color_mix,
                swirl,
                strength,
                flight,
                phase,
            });
        }
    }

    fn draw_mound(
        &self,
        painter: &egui::Painter,
        cache: &GalleyCache,
        rect: Rect,
        time: f32,
        theme_id: &str,
        c_a: Color32,
        c_b: Color32,
        eq: Color32,
    ) {
        let base_y = rect.bottom() - 0.5;
        let h_foot = self.mound_height(rect, self.focus_frac, time);
        if h_foot <= 0.0 {
            return;
        }
        let row_h = 5.0f32;
        let col_w = 5.6f32;
        let h_max = (rect.height() - 38.0).clamp(8.0, 33.0);
        let max_rows = (h_max / row_h + 1.0).ceil() as usize;
        for row in 0..max_rows {
            let y = base_y - row as f32 * row_h - 2.2;
            let stagger = if row % 2 == 0 { 0.0 } else { col_w * 0.5 };
            let cols = (rect.width() / col_w).floor() as usize;
            for col in 0..cols {
                let x_base = rect.left()
                    + (col as f32 + 0.5) * (rect.width() / cols.max(1) as f32)
                    + stagger
                    - col_w * 0.25;
                let jitter_x = (Self::hash_unit(col as u32, row as u32 ^ 0x1234) - 0.5) * 1.5;
                let x = x_base + jitter_x;
                if x < rect.left() + 2.0 || x > rect.right() - 2.0 {
                    continue;
                }
                let u = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                let h = self.mound_height(rect, u, time);
                let from_top = h - (base_y - y);
                if from_top < -0.8 {
                    continue;
                }
                let keep_r = Self::hash_unit(col as u32 ^ 0x77, row as u32 ^ 0x991);
                let keep_p = if from_top < 4.4 {
                    0.84
                } else {
                    (0.52 - (from_top / 30.0) * 0.3).clamp(0.2, 0.54)
                };
                if keep_r > keep_p {
                    continue;
                }
                let boil = cell_boil(time, col as u32, row as u32, 4.2);
                let rel_core = (1.0 - (u - self.focus_frac).abs() * 2.6).clamp(0.0, 1.0);
                let (ch, base_col, base_a, glint) = match theme_id {
                    "glow" => {
                        let grad = (u * 0.75 + (time * 0.3 + u * 4.0).sin() * 0.15).clamp(0.0, 1.0);
                        let hue = lerp_color(c_a, c_b, grad);
                        let top_col = lerp_color(hue, eq, 0.35 + 0.3 * rel_core);
                        let mid_col = lerp_color(hue, eq, 0.12 + 0.3 * rel_core);
                        let deep_col = lerp_color(hue, c_a, 0.45);
                        if from_top < 4.2 {
                            let c = if boil.tick_seed % 3 == 0 {
                                ascii_pick(ASCII_DENSE, boil.tick_seed)
                            } else {
                                ascii_pick(ASCII_MID, boil.tick_seed)
                            };
                            (c, top_col, 208.0, eq)
                        } else if from_top < 12.0 {
                            let c = ascii_pick(ASCII_MID, boil.tick_seed);
                            (
                                c,
                                mid_col,
                                122.0 + 60.0 * (1.0 - from_top / 16.0),
                                lerp_color(eq, hue, 0.3),
                            )
                        } else {
                            (
                                ascii_pick(ASCII_LIGHT, boil.tick_seed),
                                deep_col,
                                88.0,
                                lerp_color(hue, eq, 0.5),
                            )
                        }
                    }
                    "arc" => {
                        let top_col = lerp_color(c_a, eq, 0.6 + 0.3 * rel_core);
                        let mid_col = lerp_color(c_b, eq, 0.42 + 0.38 * rel_core);
                        let deep_col = lerp_color(c_b, c_a, 0.5);
                        if from_top < 4.2 {
                            let c = if boil.tick_seed % 3 == 0 {
                                ascii_pick(ASCII_DENSE, boil.tick_seed)
                            } else {
                                ascii_pick(ASCII_MID, boil.tick_seed)
                            };
                            (c, top_col, 206.0, eq)
                        } else if from_top < 12.0 {
                            let c = ascii_pick(ASCII_MID, boil.tick_seed);
                            (
                                c,
                                mid_col,
                                116.0 + 62.0 * (1.0 - from_top / 16.0),
                                lerp_color(c_a, eq, 0.7),
                            )
                        } else {
                            (
                                ascii_pick(ASCII_LIGHT, boil.tick_seed),
                                deep_col,
                                86.0,
                                lerp_color(c_a, eq, 0.5),
                            )
                        }
                    }
                    _ => {
                        if from_top < 4.2 {
                            let c = if boil.tick_seed % 3 == 0 {
                                ascii_pick(ASCII_DENSE, boil.tick_seed)
                            } else {
                                ascii_pick(ASCII_MID, boil.tick_seed)
                            };
                            (c, lerp_color(c_b, eq, 0.55 + 0.35 * rel_core), 205.0, eq)
                        } else if from_top < 12.0 {
                            let c = if rel_core > 0.6 && boil.tick_seed % 4 == 0 {
                                ascii_pick(ASCII_DENSE, boil.tick_seed)
                            } else {
                                ascii_pick(ASCII_MID, boil.tick_seed)
                            };
                            let depth_fade = 1.0 - (from_top - 4.2) / 18.0;
                            (
                                c,
                                lerp_color(c_b, eq, 0.25 + 0.45 * rel_core),
                                110.0 + 70.0 * depth_fade,
                                eq,
                            )
                        } else {
                            (
                                ascii_pick(ASCII_LIGHT, boil.tick_seed),
                                lerp_color(c_b, c_a, 0.55),
                                85.0,
                                eq,
                            )
                        }
                    }
                };
                let flare_a = base_a + boil.flare * 75.0;
                let mut colr = lerp_color(base_col, glint, boil.flare * 0.65);
                let mut a = flare_a.clamp(0.0, 255.0) as u8;
                if boil.spark && self.envelope > 0.06 {
                    colr = glint;
                    a = 235;
                }
                cache.draw_char(
                    painter,
                    0,
                    ch,
                    egui::pos2(x, y),
                    Color32::from_rgba_unmultiplied(colr.r(), colr.g(), colr.b(), a),
                    PosAlign::Center,
                );
            }
        }
    }
}

fn smooth01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_color_alpha(a: Color32, b: Color32, t: f32, alpha: u8) -> Color32 {
    let c = lerp_color(a, b, t);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}
