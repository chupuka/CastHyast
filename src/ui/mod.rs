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
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        let background_drag =
            ui.interact(ui.max_rect(), egui::Id::unique("card_drag"), Sense::drag());
        if background_drag.drag_started() {
            self.pos_dragging = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if background_drag.drag_stopped() {
            self.pos_dragging = false;
            self.pos_release_pending = true;
        }
        let hash = status_hash(&self.status);
        if hash != self.status_hash {
            self.status_hash = hash;
            self.status_fade_at = Some(Instant::now());
        }
        let fade_progress = self
            .status_fade_at
            .map(|at| (at.elapsed().as_secs_f32() / 0.35).clamp(0.0, 1.0))
            .unwrap_or(1.0);
        let fade_factor = fade_progress * fade_progress * (3.0 - 2.0 * fade_progress);
        self.draw_header(ui, fade_factor);
        ui.add_space(10.0);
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
        if self.show_settings {
            self.draw_settings(ui);
        }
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
        let context = ui.ctx().clone();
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
                self.show_settings = false;
            }
        }
        let settings_target = if self.show_settings { 1.0 } else { 0.0 };
        let progress = context.animate_value_with_time(
            egui::Id::unique("settings_morph"),
            settings_target,
            0.28,
        );
        let update_target = if self.update_version.is_some() && !self.show_settings {
            34.0
        } else {
            0.0
        };
        let update_extra =
            context.animate_value_with_time(egui::Id::unique("update_extra"), update_target, 0.3);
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
        let error_extra =
            context.animate_value_with_time(egui::Id::unique("error_extra"), error_target, 0.3);
        let tab_target = match self.settings_tab {
            0 => 362.0,
            1 => 404.0,
            _ => 680.0,
        };
        let tab_h = context.animate_value_with_time(egui::Id::unique("tab_h"), tab_target, 0.25);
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
        let size = Vec2::new(
            440.0 + 20.0 * progress,
            108.0
                + (tab_h - 108.0) * progress
                + update_extra * (1.0 - progress)
                + error_extra * (1.0 - progress),
        );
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
            if size_changed || size_desync {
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
                                let new_y = if cur_top > monitor.y * 0.5 {
                                    cur_bottom - size.y
                                } else {
                                    cur_top
                                };
                                let position = egui::pos2(
                                    cur_x.clamp(12.0, (monitor.x - size.x - 12.0).max(12.0)),
                                    new_y.clamp(12.0, (monitor.y - size.y - 12.0).max(12.0)),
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
            }
        }
        let animating = (progress - settings_target).abs() > 0.002
            || (update_extra - update_target).abs() > 0.5
            || theme_animating
            || (error_extra - error_target).abs() > 0.5;
        if animating {
            self.morph_quiet_until = Some(Instant::now() + Duration::from_millis(600));
        }
        let hovered = context.input(|input| input.pointer.interact_pos().is_some());
        let repaint_ms = if self.is_busy() || animating || hovered {
            16
        } else {
            33
        };
        if matches!(self.status, Status::Recording) {
            context.request_repaint();
        } else {
            context.request_repaint_after(Duration::from_millis(repaint_ms));
        }
        self.draw_background(ui);
        egui::Frame::NONE
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(CARD_R))
            .inner_margin(egui::Margin {
                left: 14,
                right: 14,
                top: 14,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.draw(ui);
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
