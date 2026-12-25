use super::*;

impl CastApp {
    pub(crate) fn draw_whisper_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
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
            if is_groq_base_url(&self.config.whisper_base_url) {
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
            }
        });
    }
}
