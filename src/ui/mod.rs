pub mod backgrounds;
pub mod classic;
pub mod effects;
pub mod header;
pub mod icons;
pub mod input;
pub mod motion;
pub mod nebula;
pub mod settings;
pub mod settings_llm;
pub mod settings_network;
pub mod settings_system;
pub mod settings_updates;
pub mod settings_whisper;
pub mod spring;
pub mod state;
pub mod theme;
pub mod wave;
pub mod widgets;

pub use icons::{draw_icon, IconKind};
pub use input::*;
pub use state::CastApp;
pub use theme::*;
pub use widgets::*;

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, Vec2};
use header::status_hash;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq)]
pub(crate) enum Status {
    Idle,
    Recording,
    Busy(String),
    Done,
    Error(String),
}

pub(crate) fn is_groq_base_url(url: &str) -> bool {
    url.to_ascii_lowercase().contains("groq.com")
}

impl CastApp {
    fn current_tab_height(&self) -> f32 {
        match self.settings_tab {
            0 => {
                if is_groq_base_url(&self.config.whisper_base_url) {
                    320.0
                } else {
                    286.0
                }
            }
            1 => {
                if is_groq_base_url(&self.config.llm_base_url) {
                    380.0
                } else {
                    320.0
                }
            }
            _ => 680.0,
        }
    }

    pub(crate) fn draw(&mut self, ui: &mut egui::Ui, card_rect: Rect) {
        let pointer_local = ui.ctx().input(|input| input.pointer.interact_pos());
        let pointer_moved = ui.ctx().input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerMoved(_)))
        });
        let background_drag =
            ui.interact(ui.max_rect(), egui::Id::unique("card_drag"), Sense::drag());
        if background_drag.is_pointer_button_down_on()
            && self.drag_anchor.is_none()
            && !self.pos_dragging
        {
            self.drag_anchor = pointer_local;
        }
        if background_drag.drag_started() {
            self.pos_dragging = true;
            self.pos_release_pending = false;
            self.base_ready = false;
            self.synced_rect = None;
            self.backgrounds.motion.cancel_snap();
            self.drag_velocity = Vec2::ZERO;
            self.drag_overstretched = false;
            if self.drag_anchor.is_none() {
                self.drag_anchor = pointer_local;
            }
            self.drag_last_pos = self.last_polled_pos.or(self.expected_pos);
            self.drag_last_at = Some(Instant::now());
        }
        if self.pos_dragging {
            self.base_ready = false;
            self.synced_rect = None;
        }
        if self.pos_dragging && background_drag.dragged() && pointer_moved {
            if let (Some(anchor), Some(pointer_local)) = (self.drag_anchor, pointer_local) {
                let current = self
                    .last_polled_pos
                    .or_else(|| {
                        ui.ctx()
                            .input(|input| input.viewport().outer_rect)
                            .map(|rect| rect.min)
                    })
                    .or(self.expected_pos)
                    .unwrap_or(egui::Pos2::ZERO);
                let global_pointer = current + pointer_local.to_vec2();
                let raw = global_pointer - anchor.to_vec2();
                let monitor = ui
                    .ctx()
                    .input(|input| input.viewport().monitor_size)
                    .unwrap_or(Vec2::new(1920.0, 1080.0));
                let (target, stretched) =
                    self.backgrounds
                        .motion
                        .rubber_position(raw, self.window_size, monitor);
                let now = Instant::now();
                let dt_drag = self
                    .drag_last_at
                    .map(|at| now.duration_since(at).as_secs_f32().clamp(0.001, 0.05))
                    .unwrap_or(0.016);
                let previous_raw = self.drag_last_pos.unwrap_or(current);
                let inst_vel = (raw - previous_raw) / dt_drag;
                self.drag_velocity = self.drag_velocity * 0.55 + inst_vel * 0.45;
                let speed = self.drag_velocity.length();
                if speed > 4000.0 {
                    self.drag_velocity *= 4000.0 / speed;
                }
                self.drag_overstretched = stretched;
                self.drag_last_pos = Some(raw);
                self.drag_last_at = Some(now);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::OuterPosition(target));
                self.expected_pos = Some(target);
                ui.ctx().request_repaint();
            }
        }
        if background_drag.drag_stopped() {
            self.pos_dragging = false;
            self.pos_release_pending = true;
            self.drag_anchor = None;
            self.drag_last_at = None;
            self.base_ready = false;
            self.synced_rect = None;
            if let Some(current) = ui
                .ctx()
                .input(|input| input.viewport().outer_rect)
                .map(|rect| rect.min)
                .or(self.last_polled_pos)
            {
                self.expected_pos = Some(current);
                self.last_polled_pos = Some(current);
            }
        }
        if !background_drag.is_pointer_button_down_on() && !self.pos_dragging {
            self.drag_anchor = None;
        }
        let hash = status_hash(&self.status);
        if hash != self.status_hash {
            self.status_hash = hash;
            let now = Instant::now();
            self.status_fade_at = Some(now);
            match &self.status {
                Status::Recording => self.card_impulse.impulse(-12.0),
                Status::Done => {
                    self.card_impulse.impulse(14.0);
                    self.done_glow_at = Some(now);
                }
                Status::Error(_) => self.error_shake_at = Some(now),
                _ => {}
            }
        }
        let fade_progress = self
            .status_fade_at
            .map(|at| (at.elapsed().as_secs_f32() / 0.35).clamp(0.0, 1.0))
            .unwrap_or(1.0);
        let fade_factor = fade_progress * fade_progress * (3.0 - 2.0 * fade_progress);
        self.draw_header(ui, fade_factor);
        ui.add_space(6.0);
        self.draw_wave(ui, card_rect);
        self.draw_error_plaquette(ui);
        self.draw_copied_badge(ui);
        if self.update_version.is_some() {
            ui.add_space(8.0);
            let downloading = self.update_downloading;
            let label = if downloading {
                "Скачиваю обновление...".to_string()
            } else {
                format!(
                    "Обновить до v{}",
                    self.update_version.as_deref().unwrap_or("")
                )
            };
            ui.horizontal(|ui| {
                if update_action_button(
                    ui,
                    &label,
                    "update_badge",
                    true,
                    downloading,
                    self.update_progress,
                )
                .clicked()
                {
                    self.start_download();
                }
            });
            if downloading {
                ui.ctx().request_repaint();
            }
        }
        let closing = !self.show_settings;
        let settings_alpha = if closing {
            ((self.settings_progress - 0.80) / 0.20).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if self.show_settings || (self.settings_progress >= 0.02 && settings_alpha > 0.001) {
            let settings_top = ui.cursor().min.y;
            let inner_top = card_rect.top() + 9.0;
            let offset = (settings_top - inner_top).max(0.0);
            let layout_height = (card_rect.height() - 18.0 - offset).max(0.0);
            let layout_rect = Rect::from_min_size(
                egui::pos2(ui.cursor().min.x, settings_top),
                Vec2::new(ui.available_width(), layout_height),
            );
            let clip_rect = Rect::from_min_max(
                egui::pos2(card_rect.left(), settings_top),
                egui::pos2(card_rect.right(), card_rect.bottom()),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(layout_rect), |ui| {
                self.draw_settings(ui, settings_alpha, clip_rect);
            });
        }
    }
}

impl CastApp {
    pub(crate) fn draw_window(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.001, 0.05))
            .unwrap_or(1.0 / 60.0);
        #[cfg(windows)]
        {
            let text_focused = context.memory(|memory| {
                memory
                    .focused()
                    .is_some_and(|id| self.field_ids.iter().any(|slot| *slot == Some(id)))
            });
            crate::TEXT_INPUT_FOCUSED.store(text_focused, std::sync::atomic::Ordering::SeqCst);
        }
        self.card_impulse.target = 0.0;
        self.card_impulse.step(dt, 210.0, 18.0);
        let ctrl_v = context.input(|input| {
            (input.modifiers.command || (input.modifiers.ctrl && !input.modifiers.alt))
                && input.key_pressed(egui::Key::V)
        });
        if ctrl_v {
            if let Some(focused) = context.memory(|memory| memory.focused()) {
                if let Some(index) = self
                    .field_ids
                    .iter()
                    .position(|slot| *slot == Some(focused))
                {
                    if let Some(text) = crate::hotkey::get_trimmed() {
                        let field = match index {
                            0 => &mut self.config.whisper_base_url,
                            1 => &mut self.config.whisper_api_key,
                            2 => &mut self.config.whisper_model,
                            3 => &mut self.config.llm_base_url,
                            4 => &mut self.config.llm_api_key,
                            5 => &mut self.config.llm_model,
                            6 => &mut self.config.proxy,
                            7 => &mut self.config.github_repo,
                            8 => &mut self.config.ssh.host,
                            9 => &mut self.config.ssh.user,
                            10 => &mut self.ssh_port_text,
                            11 => &mut self.config.ssh.identity_file,
                            _ => &mut self.local_port_text,
                        };
                        *field = text;
                        let char_count = field.chars().count();
                        reset_text_state(&context, focused, char_count);
                        self.config.save();
                        self.saved_at = Some(Instant::now());
                    }
                }
            }
        }
        if context.input(|input| input.key_pressed(egui::Key::Escape)) {
            if matches!(self.status, Status::Recording) {
                self.cancel_recording();
            } else if self.show_settings {
                self.capture_expand_anchor(&context);
                self.show_settings = false;
            }
        }
        let settings_target = if self.show_settings { 1.0 } else { 0.0 };
        let (settings_stiffness, settings_damping) = if settings_target > 0.5 {
            (230.0, 25.0)
        } else {
            (520.0, 34.0)
        };
        let (progress, settings_active) = spring::spring_value(
            &context,
            egui::Id::unique("settings_morph_spring"),
            settings_target,
            dt,
            settings_stiffness,
            settings_damping,
            0.001,
            0.01,
        );
        self.settings_progress = progress;
        let update_target = if self.update_version.is_some() && !self.show_settings {
            34.0
        } else {
            0.0
        };
        let (update_extra_raw, update_active) = spring::spring_value(
            &context,
            egui::Id::unique("update_extra_spring"),
            update_target,
            dt,
            210.0,
            24.0,
            0.05,
            0.2,
        );
        let update_extra = update_extra_raw.max(0.0);
        let error_target = if !self.show_settings {
            match &self.status {
                Status::Error(error) => {
                    let chars = error.chars().count() as f32;
                    let lines = (chars / 62.0).ceil().max(1.0);
                    22.0 + lines * 14.0
                }
                _ => 0.0,
            }
        } else {
            0.0
        };
        let (error_extra_raw, error_active) = spring::spring_value(
            &context,
            egui::Id::unique("error_extra_spring"),
            error_target,
            dt,
            210.0,
            24.0,
            0.05,
            0.2,
        );
        let error_extra = error_extra_raw.max(0.0);
        let tab_target = self.current_tab_height();
        let (tab_h, tab_active) = spring::spring_value(
            &context,
            egui::Id::unique("tab_h_spring"),
            tab_target,
            dt,
            190.0,
            23.0,
            0.1,
            0.5,
        );
        let theme_def = theme_for_id(&self.config.theme);
        self.anim_primary = animate_color(
            &context,
            egui::Id::unique("anim_primary"),
            theme_def.primary,
        );
        self.anim_secondary = animate_color(
            &context,
            egui::Id::unique("anim_secondary"),
            theme_def.secondary,
        );
        self.anim_eq = animate_color(&context, egui::Id::unique("anim_eq"), theme_def.eq);
        let theme_animating = self.anim_primary != theme_def.primary
            || self.anim_secondary != theme_def.secondary
            || self.anim_eq != theme_def.eq;
        let progress_clamped = progress.clamp(0.0, 1.0);
        let card_height = (81.0
            + (tab_h - 81.0) * progress_clamped
            + update_extra * (1.0 - progress_clamped)
            + error_extra * (1.0 - progress_clamped))
        .max(81.0);
        let card_size = Vec2::new(345.0, card_height);
        let size = card_size + Vec2::splat(CARD_MARGIN * 2.0);
        self.settings_morph_active = settings_active;
        if !self.positioned {
            if let Some(position) = self
                .saved_position(frame)
                .or_else(|| self.default_position(frame, size))
            {
                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
                self.expected_pos = Some(position);
            }
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            self.window_size = size;
            self.positioned = true;
        } else {
            let actual_size = frame.winit_window().and_then(|window| {
                let scale = window.scale_factor() as f32;
                if scale <= 0.0 {
                    return None;
                }
                let inner = window.inner_size();
                Some(Vec2::new(
                    inner.width as f32 / scale,
                    inner.height as f32 / scale,
                ))
            });
            let size_changed = (size - self.window_size).length() > 0.6;
            let size_desync = actual_size
                .map(|actual| (size - actual).length() > 2.0)
                .unwrap_or(false);
            if !self.pos_dragging
                && self.base_ready
                && (self.show_settings || settings_active || self.settings_progress > 0.001)
            {
                let monitor = context
                    .input(|input| input.viewport().monitor_size)
                    .unwrap_or(Vec2::new(1920.0, 1080.0));
                let width = self.base_rect.width();
                let new_x = self
                    .base_rect
                    .left()
                    .clamp(14.0, (monitor.x - width - 14.0).max(14.0));
                let new_y = if self.expand_up {
                    (self.base_rect.bottom() - size.y).max(14.0)
                } else {
                    self.base_rect
                        .top()
                        .min((monitor.y - size.y - 14.0).max(14.0))
                };
                let target = Rect::from_min_size(egui::pos2(new_x, new_y), size);
                if self.synced_rect != Some(target) {
                    context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target.min));
                    self.synced_rect = Some(target);
                    self.expected_pos = Some(target.min);
                }
                self.window_size = size;
            } else if (size_changed || size_desync) && !self.pos_dragging {
                if size_changed {
                    if let Some(window) = frame.winit_window() {
                        if let Ok(outer) = window.outer_position() {
                            let outer_size = window.outer_size();
                            let scale = window.scale_factor() as f32;
                            if scale > 0.0 {
                                let cur_x = outer.x as f32 / scale;
                                let cur_top = outer.y as f32 / scale;
                                let cur_bottom = cur_top + outer_size.height as f32 / scale;
                                let monitor = context
                                    .input(|input| input.viewport().monitor_size)
                                    .unwrap_or(Vec2::new(1024.0, 768.0));
                                let edge_pad = 14.0 - CARD_MARGIN;
                                let new_y = if cur_top > monitor.y * 0.5 {
                                    cur_bottom - size.y
                                } else {
                                    cur_top
                                };
                                let position = egui::pos2(
                                    cur_x.clamp(
                                        edge_pad,
                                        (monitor.x - size.x - edge_pad).max(edge_pad),
                                    ),
                                    new_y.clamp(
                                        edge_pad,
                                        (monitor.y - size.y - edge_pad).max(edge_pad),
                                    ),
                                );
                                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                                    position,
                                ));
                                self.expected_pos = Some(position);
                            }
                        }
                    }
                } else if let Some(expected) = self.expected_pos {
                    context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(expected));
                }
                context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                self.window_size = size;
                self.synced_rect = None;
            }
        }
        let animating =
            settings_active || update_active || error_active || tab_active || theme_animating;
        if animating {
            self.morph_quiet_until = Some(Instant::now() + Duration::from_millis(600));
        }
        if self
            .wave_shock_at
            .map(|at| at.elapsed() >= Duration::from_secs_f32(0.45))
            .unwrap_or(false)
        {
            self.wave_shock_at = None;
        }
        let physics_active = !self.card_impulse.settled(0.002, 0.05)
            || self.backgrounds.motion.is_snapping()
            || !self.backgrounds.motion.spec_settled()
            || self.backgrounds.motion.slosh.length() > 0.05
            || self.done_glow_at.is_some()
            || self.error_shake_at.is_some()
            || self.wave_shock_at.is_some()
            || self.backgrounds.motion.edge_fx_active(Instant::now());
        let hovered = context.input(|input| input.pointer.interact_pos().is_some());
        if animating || physics_active || self.pos_dragging || matches!(self.status, Status::Recording) {
            context.request_repaint();
        } else {
            let repaint_ms = if self.is_busy() || hovered { 16 } else { 33 };
            context.request_repaint_after(Duration::from_millis(repaint_ms));
        }
        let viewport_rect = ui.max_rect();
        let window_rect = Rect::from_min_size(viewport_rect.min, size);
        let card_rect = if self.expand_up {
            Rect::from_min_size(
                egui::pos2(
                    window_rect.left() + CARD_MARGIN,
                    window_rect.bottom() - CARD_MARGIN - card_size.y,
                ),
                card_size,
            )
        } else {
            Rect::from_min_size(window_rect.min + Vec2::splat(CARD_MARGIN), card_size)
        };
        let impulse = (self.card_impulse.pos * motion::CARD_IMPULSE_GAIN).clamp(-3.2, 3.2);
        let shake_dx = match self.error_shake_at {
            Some(at) => {
                let elapsed = at.elapsed().as_secs_f32();
                if elapsed < 0.3 {
                    (1.0 - elapsed / 0.3) * 3.5 * (elapsed * 55.0).sin()
                } else {
                    self.error_shake_at = None;
                    0.0
                }
            }
            None => 0.0,
        };
        let visual_card = card_rect
            .shrink(-impulse)
            .translate(Vec2::new(shake_dx, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(window_rect), |ui| {
            ui.set_clip_rect(window_rect);
            self.draw_background(ui, visual_card);
        });
        let fx_painter = ui.painter().clone().with_clip_rect(window_rect);
        if let Some(at) = self.done_glow_at {
            let elapsed = at.elapsed().as_secs_f32();
            if elapsed < 0.45 {
                let fade = 1.0 - elapsed / 0.45;
                let alpha = (fade * fade * 190.0) as u8;
                fx_painter.rect_stroke(
                    visual_card.shrink(0.5),
                    CornerRadius::same(CARD_R),
                    Stroke::new(1.5, Color32::from_rgba_unmultiplied(52, 211, 153, alpha)),
                    egui::epaint::StrokeKind::Inside,
                );
            } else {
                self.done_glow_at = None;
            }
        }
        if matches!(self.status, Status::Recording) {
            let lvl = self.current_level.clamp(0.0, 1.0);
            let time = context.input(|input| input.time) as f32;
            let pulse = 0.5 + 0.5 * (time * 5.0).sin();
            let perim_rect = visual_card.shrink(0.5);
            let radius = CARD_R as f32;
            let segments = 128usize;
            let head = (time * 0.26).rem_euclid(1.0);
            let coral = Color32::from_rgb(250, 110, 108);
            let crimson = Color32::from_rgb(238, 88, 106);
            let glint_white = Color32::from_rgb(255, 238, 232);
            let mut mesh = egui::epaint::Mesh {
                indices: Vec::with_capacity(segments * 18),
                vertices: Vec::with_capacity((segments + 1) * 4),
                texture_id: egui::TextureId::default(),
            };
            for i in 0..=segments {
                let t = (i as f32 / segments as f32).rem_euclid(1.0);
                let point = rounded_rect_point(perim_rect, radius, t);
                let prev = rounded_rect_point(perim_rect, radius, t - 0.0015);
                let next = rounded_rect_point(perim_rect, radius, t + 0.0015);
                let delta = next - prev;
                let tangent = if delta.length() > 0.0001 {
                    delta.normalized()
                } else {
                    Vec2::new(1.0, 0.0)
                };
                let normal = Vec2::new(-tangent.y, tangent.x);
                let phase = t * std::f32::consts::TAU;
                let theme_t = 0.5 + 0.5 * (phase - time * 1.6).sin();
                let theme_col = lerp_color(self.anim_primary, self.anim_secondary, theme_t);
                let warm_t = 0.5 + 0.5 * (phase * 2.0 + time * 2.1).sin();
                let record_col = lerp_color(coral, crimson, warm_t);
                let accent_t = (0.56 + 0.14 * (phase * 2.0 - time * 2.4).sin()).clamp(0.0, 1.0);
                let base_col = lerp_color(theme_col, record_col, accent_t);
                let dist = ((t - head + 0.5).rem_euclid(1.0) - 0.5).abs();
                let glint = (-(dist / 0.055).powi(2)).exp();
                let halo = (-(dist / 0.14).powi(2)).exp();
                let col_t = (0.28 * halo + 0.62 * glint).clamp(0.0, 1.0);
                let color = lerp_color(base_col, glint_white, col_t);
                let alpha = (140.0 + 42.0 * pulse + 34.0 * lvl + 85.0 * halo + 65.0 * glint)
                    .clamp(0.0, 255.0);
                let core_w = 0.65 + 0.35 * lvl + 0.4 * glint;
                let half_w = 2.4 + 0.9 * lvl * pulse + 1.6 * halo + 0.7 * glint;
                let offsets = [-half_w, -core_w, core_w, half_w];
                let alphas = [0.0f32, alpha, alpha, 0.0f32];
                for k in 0..4 {
                    let pos = point + normal * offsets[k];
                    let a = alphas[k].clamp(0.0, 255.0) as u8;
                    let vertex_color =
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
                    mesh.vertices.push(egui::epaint::Vertex::untextured(
                        pos,
                        vertex_color,
                    ));
                }
                if i < segments {
                    let b0 = (i * 4) as u32;
                    let b1 = ((i + 1) * 4) as u32;
                    for s in 0..3u32 {
                        let a = b0 + s;
                        let b = b0 + s + 1;
                        let c = b1 + s;
                        let d = b1 + s + 1;
                        mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
                    }
                }
            }
            fx_painter.add(egui::epaint::Shape::mesh(mesh));
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
            ui.set_clip_rect(card_rect);
            egui::Frame::NONE
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(CARD_R))
                .inner_margin(egui::Margin {
                    left: 10,
                    right: 10,
                    top: 9,
                    bottom: 9,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.draw(ui, card_rect);
                });
        });
    }
}

impl eframe::App for CastApp {
    fn logic(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        if context.input(|input| input.viewport().close_requested()) {
            self.config.save();
            if !self.exit_requested && self.config.close_to_tray {
                context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(context);
            }
        }
        self.poll_hotkey();
        if let Some(Err(error)) = self.recorder.poll_start() {
            if matches!(self.status, Status::Recording) {
                self.status = Status::Error(error);
                self.started_at = None;
            }
        }
        self.poll_events();
        self.poll_instance_show(context);
        self.poll_tray(context);
        self.poll_updates(context);
        self.poll_tunnel();
        self.poll_probe();
        self.poll_keygen();
        if matches!(self.status, Status::Done) {
            if let Some(done_at) = self.done_at {
                if done_at.elapsed() > Duration::from_secs(3) {
                    self.status = Status::Idle;
                    self.done_at = None;
                }
            }
        }
        self.update_tray_icon();
        self.track_position(context, frame);
        if matches!(self.status, Status::Recording) && !self.hidden {
            context.request_repaint();
        }
        if self.hidden {
            context.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            )
            .show(ui, |ui| {
                self.draw_window(ui, frame);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.config.save();
        crate::net::global_tunnel().shutdown();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }
}
