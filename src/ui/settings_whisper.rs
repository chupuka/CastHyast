
use super::anim::reveal;
use super::settings_extra::{advanced_section, seg_row};
use super::*;
use egui::RichText;

impl CastApp {
    pub(crate) fn draw_whisper_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        let mode_index = match self.config.asr_mode {
            crate::config::AsrMode::LocalTinyAsr => 0,
            crate::config::AsrMode::CloudApi => 1,
        };
        let items = [
            (
                "Локально (TinyASR)",
                "Локальная модель на устройстве, интернет не нужен",
                IconKind::Shield,
            ),
            (
                "Облако (API)",
                "Распознавание через облачный сервис",
                IconKind::Globe,
            ),
        ];
        if let Some(index) = mini_segmented(ui, &items, mode_index, "asr_mode_segment") {
            self.config.asr_mode = if index == 0 {
                crate::config::AsrMode::LocalTinyAsr
            } else {
                crate::config::AsrMode::CloudApi
            };
            *changed = true;
            if index == 0 {
                self.asr_manager.spawn_preload();
            }
        }
        if self.session_settings_locked() {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new("Новые настройки распознавания применятся со следующей записи")
                        .size(10.0)
                        .color(C_MUTE),
                )
                .truncate(),
            );
        }
        ui.add_space(8.0);
        let is_local = self.config.asr_mode == crate::config::AsrMode::LocalTinyAsr;
        if is_local {
            self.draw_local_card(ui);
        } else {
            section_card(ui, |ui| {
                *changed |= glass_input(
                    ui,
                    "Базовый URL",
                    &mut self.config.whisper_base_url,
                    "https://api.groq.com/openai/v1",
                    false,
                    None,
                    &mut self.field_ids[0],
                    "whisper_url",
                    LABEL_W,
                );
                ui.add_space(6.0);
                *changed |= glass_input(
                    ui,
                    "API-ключ",
                    &mut self.config.whisper_api_key,
                    "ключ от сервиса речи",
                    true,
                    Some(&mut self.show_whisper_key),
                    &mut self.field_ids[1],
                    "whisper_eye",
                    LABEL_W,
                );
                ui.add_space(6.0);
                *changed |= glass_input(
                    ui,
                    "Модель",
                    &mut self.config.whisper_model,
                    "whisper-large-v3-turbo",
                    false,
                    None,
                    &mut self.field_ids[2],
                    "whisper_model",
                    LABEL_W,
                );
                let groq = is_groq_base_url(&self.config.whisper_base_url);
                reveal(ui, "whisper_groq_chips", groq, 32.0, |ui| {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (i, model) in ["whisper-large-v3-turbo", "whisper-large-v3"]
                            .iter()
                            .enumerate()
                        {
                            if chip_button(
                                ui,
                                model,
                                self.config.whisper_model == *model,
                                ["whisper_chip_0", "whisper_chip_1"][i],
                            )
                            .clicked()
                            {
                                self.config.whisper_model = model.to_string();
                                *changed = true;
                            }
                        }
                    });
                });
            });
        }

        if is_local {
            ui.add_space(8.0);
            let run_active = match self.config.tinyasr_mode {
                crate::config::TinyAsrMode::Stream => 0,
                crate::config::TinyAsrMode::Batch => 1,
            };
            if let Some(index) = seg_row(
                ui,
                "Режим",
                70.0,
                &["Поток", "Целиком"],
                run_active,
                "tinyasr_mode_segment",
            ) {
                self.config.tinyasr_mode = if index == 0 {
                    crate::config::TinyAsrMode::Stream
                } else {
                    crate::config::TinyAsrMode::Batch
                };
                *changed = true;
            }
        }

        ui.add_space(6.0);
        let lang_active = if is_local {
            match self.config.tinyasr_lang {
                crate::config::TinyAsrLang::Auto => 0,
                crate::config::TinyAsrLang::Ru => 1,
                crate::config::TinyAsrLang::En => 2,
            }
        } else {
            match self.config.cloud_lang {
                crate::config::CloudLang::Auto => 0,
                crate::config::CloudLang::Ru => 1,
                crate::config::CloudLang::En => 2,
            }
        };
        if let Some(index) = seg_row(
            ui,
            "Язык",
            70.0,
            &["Авто", "RU", "EN"],
            lang_active,
            "asr_lang_seg",
        ) {
            if is_local {
                self.config.tinyasr_lang = match index {
                    0 => crate::config::TinyAsrLang::Auto,
                    1 => crate::config::TinyAsrLang::Ru,
                    _ => crate::config::TinyAsrLang::En,
                };
                if self.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
                    self.asr_manager.ensure_lid_background(self.config.clone());
                }
            } else {
                self.config.cloud_lang = match index {
                    0 => crate::config::CloudLang::Auto,
                    1 => crate::config::CloudLang::Ru,
                    _ => crate::config::CloudLang::En,
                };
            }
            *changed = true;
        }
        ui.add_space(6.0);
        if let Some(index) = seg_row(
            ui,
            "Авто-стоп",
            70.0,
            &["Выкл", "Вкл"],
            usize::from(self.config.tinyasr_auto_stop),
            "asr_auto_stop_seg",
        ) {
            let next = index == 1;
            if next != self.config.tinyasr_auto_stop {
                self.config.tinyasr_auto_stop = next;
                if next {
                    self.config.auto_stop_silence_ms = 1200;
                }
                *changed = true;
            }
        }

        advanced_section(ui, "whisper_adv_extra", 120.0, |ui| {
            ui.add_space(6.0);
            if is_local {
                let quality_active = match self.config.tinyasr_quality {
                    crate::config::TinyAsrQuality::Fast => 0,
                    crate::config::TinyAsrQuality::Accurate => 1,
                };
                if let Some(index) = seg_row(
                    ui,
                    "Качество",
                    70.0,
                    &["Быстро", "Точнее"],
                    quality_active,
                    "tinyasr_quality_seg",
                ) {
                    self.config.tinyasr_quality = if index == 0 {
                        crate::config::TinyAsrQuality::Fast
                    } else {
                        crate::config::TinyAsrQuality::Accurate
                    };
                    *changed = true;
                }
                if self.config.tinyasr_auto_stop {
                    ui.add_space(6.0);
                    draw_pause_row(ui, &mut self.config.auto_stop_silence_ms, changed);
                }
            } else if self.config.tinyasr_auto_stop {
                draw_pause_row(ui, &mut self.config.auto_stop_silence_ms, changed);
            }
            ui.add_space(6.0);
            if toggle_row(
                ui,
                "Пробелы и регистр",
                &mut self.config.smart_spacing,
                "smart_spacing_adv",
            ) {
                *changed = true;
            }
            ui.add_space(6.0);
            if toggle_row(
                ui,
                "Голос. команды",
                &mut self.config.voice_punctuation,
                "voice_punct_adv",
            ) {
                *changed = true;
            }
            if is_local {
                ui.add_space(6.0);
                if toggle_row(
                    ui,
                    "Строго офлайн",
                    &mut self.config.tinyasr_offline_only,
                    "tinyasr_offline_adv",
                ) {
                    *changed = true;
                }
                if !self.config.tinyasr_offline_only {
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Для локального текста используется облачный LLM («Редактор LLM»)",
                            )
                            .size(10.0)
                            .color(C_MUTE),
                        )
                        .truncate(),
                    );
                }
            }
            ui.add_space(6.0);
            *changed |= glass_input(
                ui,
                "Словарь",
                &mut self.config.dictation_rules,
                "фраза=замена; ещё=вариант",
                false,
                None,
                &mut self.field_ids[13],
                "dict_rules_input",
                LABEL_W,
            );
        });
    }
}

fn draw_pause_row(ui: &mut egui::Ui, ms: &mut u32, changed: &mut bool) {
    let active = match *ms {
        0..=800 => 0,
        801..=1600 => 1,
        _ => 2,
    };
    if let Some(index) = seg_row(
        ui,
        "Пауза",
        70.0,
        &["0.6 с", "1.2 с", "2.0 с"],
        active,
        "adv_pause_ms_seg",
    ) {
        let next = [600, 1200, 2000][index];
        if next != *ms {
            *ms = next;
            *changed = true;
        }
    }
}
