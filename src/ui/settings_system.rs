use super::settings_extra::advanced_section;
use super::*;
use crate::config::{PasteSuffix, RecordMode};
use egui::{Align2, Color32, CornerRadius, FontId, Stroke};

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
            let slot_w = (total_w - gap * (THEMES.len() as f32 - 1.0)) / THEMES.len() as f32;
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
                        crate::perf::request_anim(ui.ctx());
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
                    match theme.id {
                        "horizon" => {
                            let panel = Rect::from_min_max(
                                egui::pos2(visual.left() + 3.0, visual.top() + 4.0),
                                egui::pos2(visual.right() - 3.0, visual.bottom() - 3.0),
                            );
                            painter.rect_filled(
                                panel,
                                CornerRadius::same(6),
                                Color32::from_rgb(14, 16, 20),
                            );
                            let cols = 12usize;
                            let rows = 4usize;
                            let step_x = (panel.width() - 6.0) / cols as f32;
                            let step_y = 2.8f32;
                            let base_y = panel.bottom() - 3.0;
                            for col in 0..cols {
                                let u = col as f32 / (cols - 1) as f32;
                                let edge = (u - 0.5) * 2.0;
                                let bell = (-edge * edge * 3.0).exp();
                                let wave = (0.22
                                    + 0.72 * bell * (0.5 + 0.5 * (time * 3.0 - u * 7.0).sin()))
                                .clamp(0.0, 1.0);
                                let x = panel.left() + 3.0 + (col as f32 + 0.5) * step_x;
                                for row in 0..rows {
                                    let y = base_y - row as f32 * step_y;
                                    let rect =
                                        Rect::from_center_size(egui::pos2(x, y), Vec2::splat(1.5));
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
                                let wave = (0.22
                                    + 0.72 * bell * (0.5 + 0.5 * (time * 3.0 - u * 7.0).sin()))
                                .clamp(0.0, 1.0);
                                let x = panel.left() + 3.0 + (col as f32 + 0.5) * step_x;
                                let start_y = base_y - wave * rows as f32 * step_y;
                                let top_y = panel.top() + 3.0;
                                let y = start_y + (top_y - start_y) * age;
                                let alpha =
                                    ((age * 6.0).min(1.0) * (1.0 - age) * (1.0 - age) * 230.0)
                                        .clamp(0.0, 255.0)
                                        as u8;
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
                        "arc" => {
                            let panel = Rect::from_min_max(
                                egui::pos2(visual.left() + 3.0, visual.top() + 4.0),
                                egui::pos2(visual.right() - 3.0, visual.bottom() - 3.0),
                            );
                            painter.rect_filled(
                                panel,
                                CornerRadius::same(6),
                                Color32::from_rgb(16, 11, 17),
                            );
                            for band in 0..5 {
                                let k = band as f32 / 4.0;
                                let r = 15.0 - band as f32 * 2.4;
                                let bc = lerp_color(theme.secondary, theme.primary, 1.0 - k * 0.55);
                                let origin = egui::pos2(panel.center().x, panel.bottom() + 7.0);
                                for step in 0..22 {
                                    let a0 = std::f32::consts::PI
                                        + (step as f32 / 22.0) * std::f32::consts::PI;
                                    let a1 = std::f32::consts::PI
                                        + ((step + 1) as f32 / 22.0) * std::f32::consts::PI;
                                    let p0 = origin
                                        + egui::vec2(a0.cos() * r * 1.35, a0.sin() * r * 0.72);
                                    let p1 = origin
                                        + egui::vec2(a1.cos() * r * 1.35, a1.sin() * r * 0.72);
                                    if rounded_contains_local(p0, panel)
                                        && rounded_contains_local(p1, panel)
                                    {
                                        painter.line_segment(
                                            [p0, p1],
                                            egui::Stroke::new(
                                                1.6,
                                                scaled_alpha(bc, 0.45 + 0.45 * (1.0 - k)),
                                            ),
                                        );
                                    }
                                }
                            }
                            let shimmer = 0.5 + 0.5 * (time * 1.8).sin();
                            painter.circle_filled(
                                egui::pos2(panel.center().x, panel.bottom() - 3.0),
                                2.0 + shimmer * 0.8,
                                scaled_alpha(theme.eq, 0.8),
                            );
                        }
                        _ => {
                            let panel = Rect::from_min_max(
                                egui::pos2(visual.left() + 3.0, visual.top() + 4.0),
                                egui::pos2(visual.right() - 3.0, visual.bottom() - 3.0),
                            );
                            painter.rect_filled(
                                panel,
                                CornerRadius::same(6),
                                Color32::from_rgb(6, 10, 20),
                            );
                            for layer in 0..5 {
                                let k = layer as f32 / 4.0;
                                let w = (panel.width() * (0.48 - k * 0.06)).max(8.0);
                                let h = (7.5 - k * 1.2).max(2.0);
                                let r = Rect::from_center_size(
                                    egui::pos2(panel.center().x, panel.bottom() - 3.0 - k * 1.4),
                                    Vec2::new(w, h),
                                );
                                painter.rect_filled(
                                    r,
                                    CornerRadius::same(4),
                                    scaled_alpha(
                                        lerp_color(theme.secondary, theme.primary, k),
                                        0.24 + 0.14 * k,
                                    ),
                                );
                            }
                            painter.rect_filled(
                                Rect::from_center_size(
                                    egui::pos2(panel.center().x, panel.bottom() - 2.5),
                                    Vec2::new(12.0, 2.0),
                                ),
                                CornerRadius::same(2),
                                scaled_alpha(theme.eq, 0.85),
                            );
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
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let total_w = ui.available_width();
                let left_w = (total_w - 6.0) * 0.54;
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
                    8,
                    "hotkey_capture",
                    self.hotkey_capturing,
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
                let display_hotkey = if self.hotkey_capturing {
                    "Нажмите…".to_string()
                } else {
                    self.config.hotkey.clone()
                };
                let short_label: String = if display_hotkey.chars().count() > 15 {
                    display_hotkey.chars().take(14).collect::<String>() + "…"
                } else {
                    display_hotkey.clone()
                };
                let text_clip = Rect::from_min_max(
                    egui::pos2(hotkey_rect.left() + 23.0, hotkey_rect.top()),
                    egui::pos2(hotkey_rect.right() - 3.0, hotkey_rect.bottom()),
                );
                hotkey_painter.with_clip_rect(text_clip).text(
                    egui::pos2(hotkey_rect.left() + 24.0, hotkey_rect.center().y),
                    Align2::LEFT_CENTER,
                    short_label,
                    FontId::proportional(11.0),
                    if self.hotkey_capturing {
                        self.anim_primary
                    } else {
                        C_TEXT
                    },
                );
                if self.hotkey_capturing {
                    let pulse = 0.5 + 0.5 * (ui.ctx().input(|i| i.time as f32) * 6.0).sin();
                    hotkey_painter.rect_stroke(
                        hotkey_rect.shrink(0.5),
                        CornerRadius::same(8),
                        Stroke::new(
                            1.2,
                            Color32::from_rgba_unmultiplied(
                                self.anim_primary.r(),
                                self.anim_primary.g(),
                                self.anim_primary.b(),
                                (120.0 + 110.0 * pulse) as u8,
                            ),
                        ),
                        egui::epaint::StrokeKind::Inside,
                    );
                    ui.ctx().request_repaint();
                }
                let hint = if self.hotkey_capturing {
                    "Зажмите нужные клавиши · Esc — отмена"
                } else {
                    "Нажмите, затем зажмите новое сочетание (Ctrl/Alt + клавиша или F1–F12)"
                };
                if hotkey_resp.on_hover_text(hint).clicked() {
                    let next = !self.hotkey_capturing;
                    self.set_hotkey_capturing(next, ui.ctx());
                }
            });
            if self.hotkey_capturing {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new("Зажмите сочетание · Esc — отмена")
                            .size(10.0)
                            .color(C_MUTE),
                    )
                    .truncate(),
                );
            }
            self.capture_hotkey_events(ui, changed);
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
            advanced_section(ui, "system_adv_extra", 128.0, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let can_test = !matches!(self.status, Status::Recording | Status::Busy(_));
                    let active_test = self.mic_tester.is_active();
                    let label = if active_test { "Стоп" } else { "Тест" };
                    if text_button_enabled(ui, label, "mic_test_btn", active_test || can_test)
                        .clicked()
                    {
                        if active_test {
                            self.mic_tester.stop();
                        } else {
                            self.mic_tester.start(&self.config.mic_device);
                        }
                    }
                    let bar_w = (ui.available_width() - 8.0).max(40.0);
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                    let painter = ui.painter().clone();
                    glass_rect(&painter, bar_rect, 8, Color32::from_white_alpha(14), 20);
                    let lvl = self.mic_tester.level().clamp(0.0, 1.0);
                    if lvl > 0.005 {
                        let fill_w = (bar_rect.width() * lvl).max(4.0).min(bar_rect.width());
                        let fill_rect = Rect::from_min_size(
                            egui::pos2(bar_rect.left(), bar_rect.top()),
                            Vec2::new(fill_w, bar_rect.height()),
                        );
                        painter.rect_filled(fill_rect, CornerRadius::same(8), self.anim_primary);
                    }
                    if active_test || lvl > 0.005 {
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(33));
                    }
                });
                ui.add_space(6.0);
                if toggle_row(
                    ui,
                    "Вернуть буфер",
                    &mut self.config.restore_clipboard,
                    "restore_clipboard_toggle",
                ) {
                    *changed = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    row_label_w(ui, "После вставки", LABEL_W);
                    let suffix_idx = match self.config.paste_suffix {
                        PasteSuffix::None => 0,
                        PasteSuffix::Space => 1,
                        PasteSuffix::Enter => 2,
                    };
                    if let Some(index) = text_segmented(
                        ui,
                        &["Ничего", "Пробел", "Enter"],
                        suffix_idx,
                        "paste_suffix_seg",
                    ) {
                        self.config.paste_suffix = match index {
                            0 => PasteSuffix::None,
                            1 => PasteSuffix::Space,
                            _ => PasteSuffix::Enter,
                        };
                        *changed = true;
                    }
                });
                ui.add_space(6.0);
                if toggle_row(
                    ui,
                    "Экономный фон",
                    &mut self.config.eco_background,
                    "eco_background_toggle",
                ) {
                    *changed = true;
                }
            });
            if !self.hotkey_error.is_empty() {
                let hotkey_error = self.hotkey_error.clone();
                ui.add_space(4.0);
                let _ = error_pill(ui, "system_hotkey_error", &hotkey_error);
            }
            if !self.tray_error.is_empty() {
                let tray_error = format!("Трей: {}", self.tray_error);
                ui.add_space(4.0);
                let _ = error_pill(ui, "system_tray_error", &tray_error);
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

fn rounded_contains_local(p: egui::Pos2, rect: Rect) -> bool {
    p.x >= rect.left() && p.x <= rect.right() && p.y >= rect.top() && p.y <= rect.bottom()
}
