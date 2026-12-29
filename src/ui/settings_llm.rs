use super::anim::reveal;
use super::settings_extra::seg_row;
use super::*;

impl CastApp {
    pub(crate) fn draw_llm_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_card(ui, |ui| {
            *changed |= toggle_row(
                ui,
                "Постобработка",
                &mut self.config.llm_enabled,
                "llm_toggle",
            );
            ui.add_space(6.0);
            *changed |= glass_input(
                ui,
                "Базовый URL",
                &mut self.config.llm_base_url,
                "https://api.groq.com/openai/v1",
                false,
                None,
                &mut self.field_ids[3],
                "llm_url",
                LABEL_W,
            );
            ui.add_space(6.0);
            *changed |= glass_input(
                ui,
                "API-ключ",
                &mut self.config.llm_api_key,
                "пустой — ключ Whisper",
                true,
                Some(&mut self.show_llm_key),
                &mut self.field_ids[4],
                "llm_eye",
                LABEL_W,
            );
            ui.add_space(6.0);
            *changed |= glass_input(
                ui,
                "Модель",
                &mut self.config.llm_model,
                "llama-3.3-70b-versatile",
                false,
                None,
                &mut self.field_ids[5],
                "llm_model",
                LABEL_W,
            );
            let groq = is_groq_base_url(&self.config.llm_base_url);
            reveal(ui, "llm_groq_chips", groq, 68.0, |ui| {
                ui.add_space(8.0);
                let models = [
                    "openai/gpt-oss-120b",
                    "openai/gpt-oss-20b",
                    "qwen/qwen3.8-27b",
                    "llama-3.3-70b-versatile",
                ];
                let salts = ["llm_chip_0", "llm_chip_1", "llm_chip_2", "llm_chip_3"];
                for row in 0..2 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for col in 0..2 {
                            let i = row * 2 + col;
                            let model = models[i];
                            if chip_button(ui, model, self.config.llm_model == model, salts[i])
                                .clicked()
                            {
                                self.config.llm_model = model.to_string();
                                *changed = true;
                            }
                        }
                    });
                }
            });
            ui.add_space(8.0);
            let preset_index = match self.config.llm_preset.as_str() {
                "punct" => 0,
                "clean" => 1,
                "business" => 2,
                _ => 3,
            };
            if let Some(index) = seg_row(
                ui,
                "Стиль",
                LABEL_W,
                &["Знаки", "Стиль", "Деловой", "Список"],
                preset_index,
                "llm_preset_seg",
            ) {
                self.config.llm_preset = match index {
                    0 => "punct",
                    1 => "clean",
                    2 => "business",
                    _ => "list",
                }
                .to_string();
                *changed = true;
            }
            ui.add_space(6.0);
            *changed |= glass_input(
                ui,
                "Промпт",
                &mut self.config.llm_custom_prompt,
                "свой промпт (пусто — выбранный стиль)",
                false,
                None,
                &mut self.field_ids[14],
                "llm_custom_prompt_input",
                LABEL_W,
            );
        });
    }
}
