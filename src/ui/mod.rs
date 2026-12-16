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

impl CastApp {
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
            self.backgrounds.motion.cancel_snap();
            self.drag_velocity = Vec2::ZERO;
            self.drag_overstretched = false;
            if self.drag_anchor.is_none() {
                self.drag_anchor = pointer_local;
            }
            self.drag_last_pos = self.last_polled_pos.or(self.expected_pos);
            self.drag_last_at = Some(Instant::now());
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
        self.draw_wave(ui);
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
            let expanded_height = match self.settings_tab {
                0 => 385.0,
                1 => 415.0,
                _ => 680.0,
            };
            let settings_top = ui.cursor().min.y;
            let inner_top = card_rect.top() + 9.0;
            let offset = (settings_top - inner_top).max(0.0);
            let layout_height = (expanded_height - 18.0 - offset).max(0.0);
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
        let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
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
        let tab_target = match self.settings_tab {
            0 => 385.0,
            1 => 415.0,
            _ => 680.0,
        };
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
        let card_height = 81.0
            + (tab_h - 81.0) * progress
            + update_extra * (1.0 - progress)
            + error_extra * (1.0 - progress);
        let card_size = Vec2::new(345.0, card_height.max(52.0));
        let compact_height = 81.0 + update_extra + error_extra;
        let target_os_height = if tab_active {
            tab_target.max(tab_h)
        } else {
            tab_target
        };
        let os_card_height = if self.show_settings || self.settings_progress > 0.01 {
            if target_os_height >= self.os_card_height || !tab_active {
                target_os_height
            } else {
                self.os_card_height
            }
        } else {
            compact_height
        };
        self.os_card_height = os_card_height;
        let os_card_size = Vec2::new(345.0, os_card_height);
        let size = os_card_size + Vec2::splat(CARD_MARGIN * 2.0);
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
            if self.base_ready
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
                    let scale = frame
                        .winit_window()
                        .map(|window| window.scale_factor() as f32)
                        .filter(|scale| *scale > 0.0)
                        .unwrap_or_else(|| context.pixels_per_point());
                    let applied = crate::set_window_pos_sync(target.min, size, scale);
                    if !applied {
                        context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target.min));
                        context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    }
                    self.synced_rect = Some(target);
                    self.expected_pos = Some(target.min);
                }
                self.window_size = size;
            } else if size_changed || size_desync {
                let mut applied_sync = false;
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
                                applied_sync = crate::set_window_pos_sync(position, size, scale);
                                if !applied_sync {
                                    context.send_viewport_cmd(
                                        egui::ViewportCommand::OuterPosition(position),
                                    );
                                }
                                self.expected_pos = Some(position);
                            }
                        }
                    }
                } else if let Some(expected) = self.expected_pos {
                    context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(expected));
                }
                if !applied_sync {
                    context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                }
                self.window_size = size;
                self.synced_rect = None;
            }
        }
        let animating =
            settings_active || update_active || error_active || tab_active || theme_animating;
        if animating {
            self.morph_quiet_until = Some(Instant::now() + Duration::from_millis(600));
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
        let repaint_ms = if animating {
            8
        } else if self.is_busy() || hovered || physics_active || self.pos_dragging {
            16
        } else {
            33
        };
        if matches!(self.status, Status::Recording) {
            context.request_repaint();
        } else {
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
            let pulse = 0.5 + 0.5 * (time * 6.0).sin();
            let glow_alpha = (36.0 + 44.0 * lvl * pulse) as u8;
            let core_alpha = ((150.0 + 90.0 * lvl) * (0.75 + 0.25 * pulse)).clamp(0.0, 255.0) as u8;
            let stroke_w = 1.2 + 0.7 * lvl * pulse;
            fx_painter.rect_stroke(
                visual_card.shrink(0.5),
                CornerRadius::same(CARD_R),
                Stroke::new(
                    stroke_w + 2.2,
                    Color32::from_rgba_unmultiplied(244, 63, 94, glow_alpha),
                ),
                egui::epaint::StrokeKind::Inside,
            );
            fx_painter.rect_stroke(
                visual_card.shrink(0.5),
                CornerRadius::same(CARD_R),
                Stroke::new(
                    stroke_w,
                    Color32::from_rgba_unmultiplied(244, 63, 94, core_alpha),
                ),
                egui::epaint::StrokeKind::Inside,
            );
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
        self.poll_hotkey(context);
        if let Some(Err(error)) = self.recorder.poll_start() {
            if matches!(self.status, Status::Recording) {
                self.status = Status::Error(error);
                self.started_at = None;
            }
        }
        self.poll_events(context);
        self.poll_show(context);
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
        [0.0, 0.0, 0.0, 0.0]
    }
}
