use super::anim::reveal;
use super::*;

impl CastApp {
    pub(crate) fn draw_whisper_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        let mode_index = match self.config.asr_mode {
            crate::config::AsrMode::LocalTinyAsr => 0,
            crate::config::AsrMode::CloudApi => 1,
        };
        let items = [
            ("Локально (TinyASR)", "Локальная модель на устройстве, интернет не нужен", IconKind::Shield),
            ("Облако (API)", "Распознавание через облачный сервис", IconKind::Globe),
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
        ui.add_space(8.0);
        match self.config.asr_mode {
            crate::config::AsrMode::LocalTinyAsr => {
                self.draw_local_card(ui, changed);
            }
            crate::config::AsrMode::CloudApi => {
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
        }
    }
}
