use super::*;
use crate::config::RecordMode;
use egui::{Color32, RichText};

impl CastApp {
    pub(crate) fn draw_system_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        self.draw_main_card(ui, changed);
        ui.add_space(10.0);
        self.draw_network_card(ui, changed);
        ui.add_space(10.0);
        self.draw_updates_card(ui, changed);
    }

    pub(crate) fn draw_main_card(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_card(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.set_max_width(ui.available_width());
                row_label(ui, "Тема");
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for theme in THEMES {
                        if theme_chip(ui, &theme, self.config.theme == theme.id).clicked() {
                            self.config.theme = theme.id.to_string();
                            *changed = true;
                            ui.ctx().request_repaint();
                        }
                    }
                });
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                *changed |= toggle_row(
                    ui,
                    "Автовставка",
                    &mut self.config.auto_insert,
                    "insert_toggle",
                );
                ui.add_space(6.0);
                *changed |= toggle_row(
                    ui,
                    "В трей при закрытии окна",
                    &mut self.config.close_to_tray,
                    "close_tray_toggle",
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                row_label(ui, "Микрофон");
                ui.add_space(6.0);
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
                    .width(ui.available_width().max(80.0))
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
            });
            ui.add_space(8.0);
            row_label(ui, "Горячая клавиша");
            ui.add_space(4.0);
            let mut picked: Option<&'static str> = None;
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W + 6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (i, spec) in ["Alt+V", "Alt+Space", "Ctrl+Alt+V", "Ctrl+Space"]
                        .iter()
                        .enumerate()
                    {
                        if chip_button(
                            ui,
                            spec,
                            self.config.hotkey == *spec,
                            [
                                "hotkey_chip_0",
                                "hotkey_chip_1",
                                "hotkey_chip_2",
                                "hotkey_chip_3",
                            ][i],
                        )
                        .clicked()
                        {
                            picked = Some(spec);
                        }
                    }
                });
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
            ui.add_space(8.0);
            row_label(ui, "Режим записи");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(LABEL_W + 6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (label, mode, hover, salt) in [
                        (
                            "Переключатель",
                            RecordMode::Toggle,
                            "Нажал — запись, ещё раз — стоп",
                            "mode_toggle",
                        ),
                        (
                            "Удерживание",
                            RecordMode::PushToTalk,
                            "Держите клавишу, отпустили — распознать",
                            "mode_ptt",
                        ),
                    ] {
                        if chip_button(ui, label, self.config.mode == mode, salt)
                            .on_hover_text(hover)
                            .clicked()
                        {
                            self.config.mode = mode;
                            *changed = true;
                        }
                    }
                });
            });
            if !self.hotkey_error.is_empty() {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(self.hotkey_error.as_str())
                            .size(12.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    )
                    .truncate(),
                );
            }
            if !self.tray_error.is_empty() {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Трей: {}", self.tray_error))
                            .size(12.0)
                            .color(Color32::from_rgb(248, 180, 113)),
                    )
                    .truncate(),
                );
            }
        });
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
