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
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, model) in [
                    "llama-3.3-70b-versatile",
                    "llama-3.1-8b-instant",
                    "openai/gpt-oss-120b",
                ]
                .iter()
                .enumerate()
                {
                    if chip_button(
                        ui,
                        model,
                        self.config.llm_model == *model,
                        ["llm_chip_0", "llm_chip_1", "llm_chip_2"][i],
                    )
                    .clicked()
                    {
                        self.config.llm_model = model.to_string();
                        *changed = true;
                    }
                }
            });
        });
    }
}
