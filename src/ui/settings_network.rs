use super::*;
use crate::config::ProxyMode;
use egui::{Color32, FontId, RichText};

impl CastApp {
    pub(crate) fn draw_network_card(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Сеть").size(11.0).strong().color(C_FAINT));
                if matches!(self.config.proxy_mode, ProxyMode::Builtin) {
                    let tunnel = crate::net::global_tunnel();
                    let state = tunnel.state();
                    let (dot_color, status_text) = match &state {
                        crate::net::TunnelState::Stopped => {
                            (Color32::from_gray(130), "Не подключён".to_string())
                        }
                        crate::net::TunnelState::Starting => (
                            Color32::from_rgb(248, 180, 113),
                            "Подключается…".to_string(),
                        ),
                        crate::net::TunnelState::Connected { port } => {
                            (C_GREEN, format!("Подключено · 127.0.0.1:{port}"))
                        }
                        crate::net::TunnelState::Reconnecting { attempt } => (
                            Color32::from_rgb(248, 180, 113),
                            format!("Переподключение · попытка {attempt}"),
                        ),
                        crate::net::TunnelState::Failed { message, detail: _ } => {
                            (C_RED, format!("Ошибка: {message}"))
                        }
                    };
                    let mut text = status_text;
                    if matches!(state, crate::net::TunnelState::Connected { .. })
                        && self.config.ssh.show_exit_ip
                        && !self.exit_ip.is_empty()
                    {
                        text = format!("{text} · {}", self.exit_ip);
                    }
                    let text_w = text_width(ui, &text, 12.0);
                    let avail = ui.available_width();
                    if avail > text_w + 16.0 {
                        ui.add_space(avail - text_w - 16.0);
                    }
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, dot_color);
                    ui.add(
                        egui::Label::new(
                            RichText::new(text)
                                .size(12.0)
                                .color(Color32::from_gray(205)),
                        )
                        .truncate(),
                    );
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (label, mode, salt) in [
                    ("Выключен", ProxyMode::Off, "proxy_mode_off"),
                    ("Внешний", ProxyMode::External, "proxy_mode_ext"),
                    ("Встроенный SSH", ProxyMode::Builtin, "proxy_mode_builtin"),
                ] {
                    if chip_button(ui, label, self.config.proxy_mode == mode, salt).clicked() {
                        self.config.proxy_mode = mode;
                        *changed = true;
                        if mode != ProxyMode::Builtin {
                            crate::net::global_tunnel().stop();
                        }
                    }
                }
            });
            match self.config.proxy_mode {
                ProxyMode::Off => {
                    ui.label(
                        RichText::new("Прямое подключение без прокси")
                            .size(12.0)
                            .color(Color32::from_gray(165)),
                    );
                }
                ProxyMode::External => {
                    *changed |= glass_input(
                        ui,
                        "Прокси",
                        &mut self.config.proxy,
                        "socks5://127.0.0.1:1080 или http://127.0.0.1:8080",
                        false,
                        None,
                        &mut self.field_ids[6],
                        "proxy_field",
                        LABEL_W,
                    );
                }
                ProxyMode::Builtin => {
                    let tunnel = crate::net::global_tunnel();
                    let state = tunnel.state();
                    if let crate::net::TunnelState::Failed { detail, .. } = &state {
                        if !detail.is_empty() {
                            ui.label(
                                RichText::new(detail.as_str())
                                    .font(FontId::monospace(10.5))
                                    .color(Color32::from_gray(165)),
                            );
                        }
                    }
                    ui.add_space(6.0);
                    let valid = !self.config.ssh.host.trim().is_empty()
                        && !self.config.ssh.user.trim().is_empty()
                        && !self.config.ssh.host.chars().any(|ch| ch.is_whitespace())
                        && !self.config.ssh.user.chars().any(|ch| ch.is_whitespace());
                    let connected = matches!(state, crate::net::TunnelState::Connected { .. });
                    let busy = matches!(
                        state,
                        crate::net::TunnelState::Starting
                            | crate::net::TunnelState::Reconnecting { .. }
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if text_button_enabled(
                            ui,
                            "Подключить",
                            "ssh_connect",
                            valid && !busy && !connected,
                        )
                        .clicked()
                        {
                            let _ = tunnel.start(&self.config.ssh);
                        }
                        if text_button_enabled(ui, "Отключить", "ssh_disconnect", connected || busy)
                            .clicked()
                        {
                            tunnel.stop();
                            self.exit_ip.clear();
                        }
                        if text_button_enabled(
                            ui,
                            "Проверить",
                            "ssh_check",
                            connected && self.probe_rx.is_none(),
                        )
                        .clicked()
                        {
                            self.spawn_exit_ip_check();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let total_w = ui.available_width();
                        ui.allocate_ui(Vec2::new((total_w - 6.0) * 0.72, FIELD_H), |ui| {
                            *changed |= glass_input(
                                ui,
                                "Хост",
                                &mut self.config.ssh.host,
                                "vps.example.com или IP",
                                false,
                                None,
                                &mut self.field_ids[8],
                                "ssh_host",
                                46.0,
                            );
                        });
                        ui.allocate_ui(Vec2::new((total_w - 6.0) * 0.28, FIELD_H), |ui| {
                            *changed |= glass_input(
                                ui,
                                "Порт SSH",
                                &mut self.ssh_port_text,
                                "22",
                                false,
                                None,
                                &mut self.field_ids[10],
                                "ssh_port",
                                58.0,
                            );
                        });
                    });
                    *changed |= glass_input(
                        ui,
                        "Пользователь",
                        &mut self.config.ssh.user,
                        "имя пользователя на сервере",
                        false,
                        None,
                        &mut self.field_ids[9],
                        "ssh_user",
                        LABEL_W,
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let total_w = ui.available_width();
                        ui.allocate_ui(Vec2::new((total_w - 6.0) * 0.72, FIELD_H), |ui| {
                            *changed |= glass_input(
                                ui,
                                "Ключ",
                                &mut self.config.ssh.identity_file,
                                "Пусто — все ключи из ~/.ssh",
                                false,
                                None,
                                &mut self.field_ids[11],
                                "ssh_identity",
                                40.0,
                            );
                        });
                        let mut auto_local = self.config.ssh.local_port == 0;
                        if glass_toggle(ui, &mut auto_local, "ssh_local_auto") {
                            if auto_local {
                                self.config.ssh.local_port = 0;
                            } else {
                                self.config.ssh.local_port = 1080;
                                self.local_port_text = "1080".to_string();
                            }
                            *changed = true;
                        }
                        ui.label(
                            RichText::new("Авто")
                                .size(12.0)
                                .color(Color32::from_gray(175)),
                        );
                    });
                    if self.config.ssh.local_port != 0 {
                        *changed |= glass_input(
                            ui,
                            "Порт",
                            &mut self.local_port_text,
                            "1024-65535",
                            false,
                            None,
                            &mut self.field_ids[12],
                            "ssh_local_port",
                            LABEL_W,
                        );
                    }
                    if let Ok(value) = self.ssh_port_text.trim().parse::<u16>() {
                        if value != self.config.ssh.ssh_port {
                            self.config.ssh.ssh_port = value;
                            *changed = true;
                        }
                    }
                    if self.config.ssh.local_port != 0 {
                        if let Ok(value) = self.local_port_text.trim().parse::<u16>() {
                            if (1024..=65535).contains(&value)
                                && value != self.config.ssh.local_port
                            {
                                self.config.ssh.local_port = value;
                                *changed = true;
                            }
                        }
                    }
                    if text_button(ui, "Сгенерировать ключ", "ssh_gen_key").clicked()
                    {
                        self.generate_key();
                        *changed = true;
                    }
                    if !self.generated_pubkey.is_empty() {
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(self.generated_pubkey.as_str())
                                    .font(FontId::monospace(10.5))
                                    .color(Color32::from_gray(180)),
                            )
                            .truncate(),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if text_button(ui, "Копировать", "ssh_pub_copy").clicked() {
                                let _ = crate::hotkey::copy(self.generated_pubkey.as_str());
                            }
                            ui.label(
                                RichText::new(
                                    "Добавьте эту строку на сервер в ~/.ssh/authorized_keys",
                                )
                                .size(11.5)
                                .color(Color32::from_gray(165)),
                            );
                        });
                    }
                    if !valid {
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("Заполните хост и пользователя")
                                    .size(11.5)
                                    .color(Color32::from_rgb(248, 113, 113)),
                            )
                            .truncate(),
                        );
                    }
                    if !self.ssh_notice.is_empty() {
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(self.ssh_notice.as_str())
                                    .size(11.5)
                                    .color(Color32::from_rgb(248, 113, 113)),
                            )
                            .truncate(),
                        );
                    }
                    egui::CollapsingHeader::new("Расширенные")
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add_space(4.0);
                            *changed |= toggle_row(
                                ui,
                                "Автоподключение",
                                &mut self.config.ssh.auto_connect,
                                "ssh_auto_connect",
                            );
                            *changed |= toggle_row(
                                ui,
                                "Переподключать",
                                &mut self.config.ssh.reconnect,
                                "ssh_reconnect",
                            );
                            *changed |= toggle_row(
                                ui,
                                "Внешний IP",
                                &mut self.config.ssh.show_exit_ip,
                                "ssh_show_ip",
                            );
                            if std::env::var("CASTHYAST_SSH_VERBOSE").as_deref() == Ok("1") {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Лог ssh:")
                                        .size(11.5)
                                        .strong()
                                        .color(Color32::from_gray(140)),
                                );
                                for line in tunnel.recent_log() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line)
                                                .font(FontId::monospace(10.0))
                                                .color(Color32::from_gray(165)),
                                        )
                                        .truncate(),
                                    );
                                }
                            }
                        });
                }
            }
        });
    }
}
