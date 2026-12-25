use super::*;
use crate::config::RecordMode;
use egui::{Align2, Color32, FontId, RichText};

impl CastApp {
    pub(crate) fn draw_system_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        self.draw_main_card(ui, changed);
        ui.add_space(7.0);
        self.draw_network_card(ui, changed);
        ui.add_space(7.0);
        self.draw_updates_card(ui, changed);
    }

    pub(crate) fn draw_main_card(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_card(ui, |ui| {
            let total_w = ui.available_width();
            let gap = 6.0;
            let slot_w = (total_w - gap * 3.0) / 4.0;
            let slot_h = 44.0;
            let time = ui.ctx().input(|input| input.time) as f32;
            let dt = ui.ctx().input(|input| input.stable_dt.clamp(0.001, 0.05));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for theme in THEMES {
                    let active = self.config.theme == theme.id;
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(slot_w, slot_h), Sense::click());
                    let spring_id = ui.scope_id().with("theme_swatch").with(theme.id);
                    let (t, settled) = ui.ctx().data_mut(|data| {
                        let spring = data.get_temp_mut_or_insert_with(spring_id, || {
                            crate::ui::spring::Spring::new(if active { 1.0 } else { 0.0 })
                        });
                        spring.target = if active { 1.0 } else { 0.0 };
                        spring.step(dt, 260.0, 20.0);
                        (spring.pos, spring.settled(0.01, 0.05))
                    });
                    if !settled {
                        ui.ctx().request_repaint();
                    }
                    let t_clamped = t.clamp(0.0, 1.0);
                    let visual = rect.shrink((1.0 - t_clamped) * 2.0);
                    let painter = ui.painter().clone().with_clip_rect(visual);
                    glass_rect(
                        &painter,
                        visual,
                        8,
                        Color32::from_white_alpha((10.0 + 16.0 * t_clamped) as u8),
                        (26.0 + 110.0 * t_clamped) as u8,
                    );
                    let center = visual.center();
                    match theme.id {
                        "classic" => {
                            painter.circle_filled(
                                center,
                                11.0,
                                scaled_alpha(theme.secondary, 0.85),
                            );
                            painter.circle_filled(center, 6.5, scaled_alpha(theme.primary, 0.95));
                            painter.circle_filled(center, 2.4, theme.eq);
                        }
                        "liquid" => {
                            for pass in 0..2 {
                                let mut previous = None;
                                for step in 0..=16 {
                                    let u = step as f32 / 16.0;
                                    let x = visual.left() + 4.0 + u * (visual.width() - 8.0);
                                    let wave_phase =
                                        if pass == 0 { time * 2.0 } else { -time * 1.4 };
                                    let wave_freq = if pass == 0 { 9.0 } else { 7.0 };
                                    let y_offset = if pass == 0 { -2.0 } else { 3.0 };
                                    let y = center.y
                                        + y_offset
                                        + (u * wave_freq + wave_phase).sin() * 3.2;
                                    let point = egui::pos2(x, y);
                                    if let Some(prev) = previous {
                                        let (color, width) = if pass == 0 {
                                            (theme.primary, 2.0)
                                        } else {
                                            (scaled_alpha(theme.secondary, 0.75), 1.5)
                                        };
                                        painter
                                            .line_segment([prev, point], Stroke::new(width, color));
                                    }
                                    previous = Some(point);
                                }
                            }
                        }
                        "horizon" => {
                            let panel = Rect::from_min_max(
                                egui::pos2(visual.left() + 3.0, visual.top() + 4.0),
                                egui::pos2(visual.right() - 3.0, visual.bottom() - 3.0),
                            );
                            painter.rect_filled(panel, CornerRadius::same(6), Color32::from_rgb(14, 16, 20));
                            let cols = 12usize;
                            let rows = 4usize;
                            let step_x = (panel.width() - 6.0) / cols as f32;
                            let step_y = 2.8f32;
                            let base_y = panel.bottom() - 3.0;
                            for col in 0..cols {
                                let u = col as f32 / (cols - 1) as f32;
                                let edge = (u - 0.5) * 2.0;
                                let bell = (-edge * edge * 3.0).exp();
                                let wave = (0.22 + 0.72 * bell * (0.5 + 0.5 * (time * 3.0 - u * 7.0).sin()))
                                    .clamp(0.0, 1.0);
                                let x = panel.left() + 3.0 + (col as f32 + 0.5) * step_x;
                                for row in 0..rows {
                                    let y = base_y - row as f32 * step_y;
                                    let rect = Rect::from_center_size(
                                        egui::pos2(x, y),
                                        Vec2::splat(1.5),
                                    );
                                    if wave * rows as f32 > row as f32 + 0.35 {
                                        let c = lerp_color(
                                            theme.primary,
                                            theme.eq,
                                            row as f32 / (rows - 1) as f32,
                                        );
                                        painter.rect_filled(
                                            rect,
                                            CornerRadius::same(0),
                                            scaled_alpha(c, 0.55 + 0.40 * wave),
                                        );
                                    } else {
                                        painter.rect_filled(
                                            rect,
                                            CornerRadius::same(0),
                                            Color32::from_white_alpha(20),
                                        );
                                    }
                                }
                            }
                            for p in 0..8usize {
                                let age = (time * 1.1 + p as f32 * 0.37).fract();
                                let col = (p * 3 + 2) % cols;
                                let u = col as f32 / (cols - 1) as f32;
                                let edge = (u - 0.5) * 2.0;
                                let bell = (-edge * edge * 3.0).exp();
                                let wave = (0.22 + 0.72 * bell * (0.5 + 0.5 * (time * 3.0 - u * 7.0).sin()))
                                    .clamp(0.0, 1.0);
                                let x = panel.left() + 3.0 + (col as f32 + 0.5) * step_x;
                                let start_y = base_y - wave * rows as f32 * step_y;
                                let top_y = panel.top() + 3.0;
                                let y = start_y + (top_y - start_y) * age;
                                let alpha = ((age * 6.0).min(1.0) * (1.0 - age) * (1.0 - age) * 230.0)
                                    .clamp(0.0, 255.0) as u8;
                                if alpha > 3 {
                                    painter.rect_filled(
                                        Rect::from_center_size(egui::pos2(x, y), Vec2::splat(1.4)),
                                        CornerRadius::same(0),
                                        Color32::from_rgba_unmultiplied(
                                            theme.eq.r(),
                                            theme.eq.g(),
                                            theme.eq.b(),
                                            alpha,
                                        ),
                                    );
                                }
                            }
                        }
                        _ => {
                            painter.circle_filled(
                                center + Vec2::new(-8.0, -3.0),
                                7.0,
                                scaled_alpha(theme.primary, 0.65),
                            );
                            painter.circle_filled(
                                center + Vec2::new(8.0, 4.0),
                                6.0,
                                scaled_alpha(theme.secondary, 0.65),
                            );
                            painter.circle_filled(
                                center + Vec2::new(2.0, -7.0),
                                4.0,
                                scaled_alpha(theme.eq, 0.8),
                            );
                            for index in 0..14 {
                                let fx = ((index * 37 + 11) % 97) as f32 / 97.0;
                                let fy = ((index * 53 + 7) % 89) as f32 / 89.0;
                                let point = egui::pos2(
                                    visual.left() + 4.0 + fx * (visual.width() - 8.0),
                                    visual.top() + 4.0 + fy * (visual.height() - 8.0),
                                );
                                let twinkle = 0.6 + 0.4 * (time * 2.0 + index as f32).sin();
                                painter.circle_filled(
                                    point,
                                    0.9,
                                    Color32::from_white_alpha(
                                        (140.0 * twinkle).clamp(0.0, 220.0) as u8
                                    ),
                                );
                            }
                        }
                    }
                    let response = response.on_hover_text(theme.name);
                    if response.clicked() {
                        self.config.theme = theme.id.to_string();
                        *changed = true;
                        ui.ctx().request_repaint();
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let total_w = ui.available_width();
                let cap_w = (total_w - 6.0) * 0.5;
                if toggle_capsule(
                    ui,
                    cap_w,
                    &mut self.config.auto_insert,
                    IconKind::Insert,
                    "Автовставка",
                    "insert_capsule",
                ) {
                    *changed = true;
                }
                if toggle_capsule(
                    ui,
                    cap_w,
                    &mut self.config.close_to_tray,
                    IconKind::TrayDown,
                    "В трей",
                    "close_tray_capsule",
                ) {
                    *changed = true;
                }
            });
            ui.add_space(6.0);
            let mut picked: Option<&'static str> = None;
            let specs = ["Alt+V", "F8", "Alt+Space", "Ctrl+Alt+V", "Ctrl+Space"];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let total_w = ui.available_width();
                let left_w = (total_w - 6.0) * 0.58;
                let right_w = total_w - 6.0 - left_w;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, FIELD_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::new(20.0, FIELD_H), Sense::hover());
                        draw_icon(
                            ui.painter(),
                            icon_rect,
                            IconKind::Mic,
                            Color32::from_gray(205),
                        );
                        let mut mic_sel = self
                            .mic_devices
                            .iter()
                            .position(|name| name == &self.config.mic_device)
                            .map(|i| i + 1)
                            .unwrap_or(0);
                        let selected: &str = if mic_sel == 0 {
                            "Системный"
                        } else {
                            &self.mic_devices[mic_sel - 1]
                        };
                        egui::ComboBox::from_id_salt("mic_combo")
                            .selected_text(selected)
                            .width((ui.available_width() - 4.0).max(60.0))
                            .truncate()
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut mic_sel, 0, "Системный (по умолчанию)");
                                for (i, name) in self.mic_devices.iter().enumerate() {
                                    ui.selectable_value(&mut mic_sel, i + 1, short_name(name));
                                }
                            });
                        if mic_sel
                            != self
                                .mic_devices
                                .iter()
                                .position(|name| name == &self.config.mic_device)
                                .map(|i| i + 1)
                                .unwrap_or(0)
                        {
                            self.config.mic_device = if mic_sel == 0 {
                                String::new()
                            } else {
                                self.mic_devices[mic_sel - 1].clone()
                            };
                            *changed = true;
                        }
                    },
                );
                let (hotkey_resp, hotkey_rect) = glass_frame(
                    ui,
                    Vec2::new(right_w, FIELD_H),
                    7,
                    "hotkey_cycle",
                    false,
                    14,
                    false,
                    true,
                );
                let hotkey_painter = ui.painter().clone();
                draw_icon(
                    &hotkey_painter,
                    Rect::from_center_size(
                        egui::pos2(hotkey_rect.left() + 13.0, hotkey_rect.center().y),
                        Vec2::new(16.0, 16.0),
                    ),
                    IconKind::Keyboard,
                    Color32::from_gray(205),
                );
                hotkey_painter.text(
                    egui::pos2(hotkey_rect.left() + 24.0, hotkey_rect.center().y),
                    Align2::LEFT_CENTER,
                    self.config.hotkey.as_str(),
                    FontId::proportional(11.5),
                    C_TEXT,
                );
                let hotkey_resp =
                    hotkey_resp.on_hover_text("Нажмите, чтобы сменить горячую клавишу");
                if hotkey_resp.clicked() {
                    let current = specs
                        .iter()
                        .position(|spec| *spec == self.config.hotkey.as_str())
                        .unwrap_or(0);
                    picked = Some(specs[(current + 1) % specs.len()]);
                }
            });
            if let Some(spec) = picked {
                if spec != self.config.hotkey {
                    if self
                        .watcher
                        .as_ref()
                        .map(|watcher| watcher.is_current(spec))
                        .unwrap_or(false)
                    {
                        self.config.hotkey = spec.to_string();
                        self.hotkey_error.clear();
                        *changed = true;
                    } else {
                        let result = match self.watcher.as_mut() {
                            Some(watcher) => watcher.set(spec),
                            None => Err("Горячая клавиша недоступна".to_string()),
                        };
                        match result {
                            Ok(()) => {
                                self.config.hotkey = spec.to_string();
                                self.hotkey_error.clear();
                                *changed = true;
                            }
                            Err(error) => {
                                self.hotkey_error = error;
                            }
                        }
                    }
                }
            }
            ui.add_space(6.0);
            let mode_index = match self.config.mode {
                RecordMode::Toggle => 0,
                RecordMode::PushToTalk => 1,
            };
            if let Some(index) = mini_segmented(
                ui,
                &[
                    ("Клик", "Нажал — запись, ещё раз — стоп", IconKind::Click),
                    (
                        "Удержание",
                        "Держите клавишу, отпустили — распознать",
                        IconKind::Hold,
                    ),
                ],
                mode_index,
                "record_mode_seg",
            ) {
                let mode = if index == 0 {
                    RecordMode::Toggle
                } else {
                    RecordMode::PushToTalk
                };
                if mode != self.config.mode {
                    self.config.mode = mode;
                    *changed = true;
                }
            }
            if !self.hotkey_error.is_empty() {
                let hotkey_error = self.hotkey_error.clone();
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(hotkey_error)
                            .size(12.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    )
                    .wrap(),
                );
            }
            if !self.tray_error.is_empty() {
                let tray_error = format!("Трей: {}", self.tray_error);
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(tray_error)
                            .size(12.0)
                            .color(Color32::from_rgb(248, 180, 113)),
                    )
                    .wrap(),
                );
            }
        });
    }
}

fn toggle_capsule(
    ui: &mut egui::Ui,
    width: f32,
    value: &mut bool,
    icon: IconKind,
    label: &str,
    salt: &str,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(salt).with("capsule_anim"),
        *value,
        0.25,
    );
    let painter = ui.painter().clone();
    glass_rect(
        &painter,
        rect,
        8,
        Color32::from_white_alpha((10.0 + 16.0 * t) as u8),
        (24.0 + 90.0 * t) as u8,
    );
    let icon_color = lerp_color(Color32::from_gray(160), C_TEXT, t);
    let icon_size = 15.0 + 3.0 * t;
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 13.0, rect.center().y + (1.0 - t) * 1.5),
        Vec2::new(icon_size, icon_size),
    );
    draw_icon(&painter, icon_rect, icon, icon_color);
    painter.text(
        egui::pos2(icon_rect.right() + 5.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        icon_color,
    );
    let track = Rect::from_center_size(
        egui::pos2(rect.right() - 24.0, rect.center().y),
        Vec2::new(30.0, 16.0),
    );
    glass_rect(
        &painter,
        track,
        8,
        lerp_color(
            Color32::from_white_alpha(14),
            Color32::from_white_alpha(64),
            t,
        ),
        (22.0 + 60.0 * t) as u8,
    );
    painter.circle_filled(
        egui::pos2(track.left() + 8.0 + t * 14.0, track.center().y),
        6.0,
        lerp_color(Color32::from_gray(140), Color32::WHITE, t),
    );
    if response.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

fn short_name(name: &str) -> String {
    if name.chars().count() > 36 {
        let mut shortened: String = name.chars().take(36).collect();
        shortened.push('…');
        shortened
    } else {
        name.to_string()
    }
}
