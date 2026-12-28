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
                    let ip_only: Option<String> =
                        if self.config.ssh.show_exit_ip && !self.exit_ip.is_empty() {
                            let raw = self.exit_ip.as_str();
                            if let Some(rest) = raw.strip_prefix("внешний IP: ") {
                                Some(rest.to_string())
                            } else if raw
                                .chars()
                                .next()
                                .map(|ch| ch.is_ascii_digit())
                                .unwrap_or(false)
                            {
                                Some(raw.to_string())
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                    let (dot_color, status_text) = match &state {
                        crate::net::TunnelState::Stopped => {
                            (Color32::from_gray(130), "Не подключён".to_string())
                        }
                        crate::net::TunnelState::Starting => (
                            Color32::from_rgb(248, 180, 113),
                            "Подключается…".to_string(),
                        ),
                        crate::net::TunnelState::Connected { port } => (
                            C_GREEN,
                            match &ip_only {
                                Some(ip) => format!("В сети · {ip}"),
                                None => format!(":{port}"),
                            },
                        ),
                        crate::net::TunnelState::Reconnecting {
                            attempt,
                            last_error,
                        } => (
                            Color32::from_rgb(248, 180, 113),
                            match last_error {
                                Some(reason) if !reason.is_empty() => {
                                    format!("Переподключение ({attempt}): {reason}")
                                }
                                _ => format!("Переподключение · попытка {attempt}"),
                            },
                        ),
                        crate::net::TunnelState::Failed { message, detail: _ } => {
                            (C_RED, format!("Ошибка: {message}"))
                        }
                    };
                    let connected = matches!(state, crate::net::TunnelState::Connected { .. });
                    let busy = matches!(
                        state,
                        crate::net::TunnelState::Starting
                            | crate::net::TunnelState::Reconnecting { .. }
                    );
                    let time = ui.ctx().input(|input| input.time) as f32;
                    let pulse = if connected || busy {
                        0.5 + 0.5 * (time * 4.0).sin()
                    } else {
                        0.0
                    };
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
                    let painter = ui.painter().clone();
                    if connected || busy {
                        painter.circle_stroke(
                            rect.center(),
                            5.5 + 1.8 * pulse,
                            Stroke::new(
                                1.2,
                                Color32::from_rgba_unmultiplied(
                                    dot_color.r(),
                                    dot_color.g(),
                                    dot_color.b(),
                                    (40.0 + 70.0 * pulse) as u8,
                                ),
                            ),
                        );
                    }
                    painter.circle_filled(rect.center(), 3.2 + 0.8 * pulse, dot_color);
                    let flash = self
                        .net_badge_flash_at
                        .map(|at| {
                            let elapsed = at.elapsed().as_secs_f32();
                            if elapsed < 0.45 {
                                1.0 - elapsed / 0.45
                            } else {
                                0.0
                            }
                        })
                        .unwrap_or(0.0);
                    let status_color = lerp_color(
                        Color32::from_gray(205),
                        Color32::from_rgb(52, 211, 153),
                        flash,
                    );
                    let status_resp = ui.add(
                        egui::Label::new(RichText::new(status_text).size(12.0).color(status_color))
                            .truncate()
                            .sense(Sense::click()),
                    );
                    let status_resp = status_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Нажмите, чтобы скопировать внешний IP");
                    if status_resp.clicked() {
                        if let Some(ip) = &ip_only {
                            ui.ctx().copy_text(ip.clone());
                        } else if let crate::net::TunnelState::Connected { port } = &state {
                            ui.ctx().copy_text(format!("127.0.0.1:{port}"));
                        }
                        self.net_badge_flash_at = Some(Instant::now());
                        ui.ctx().request_repaint();
                    }
                }
            });
            ui.add_space(4.0);
            let mode_index = match self.config.proxy_mode {
                ProxyMode::Off => 0,
                ProxyMode::External => 1,
                ProxyMode::Builtin => 2,
            };
            if let Some(index) = mini_segmented(
                ui,
                &[
                    ("Выкл", "", IconKind::Close),
                    ("Прокси", "", IconKind::Globe),
                    ("SSH", "", IconKind::Lock),
                ],
                mode_index,
                "proxy_mode_seg",
            ) {
                let mode = [ProxyMode::Off, ProxyMode::External, ProxyMode::Builtin][index];
                if mode != self.config.proxy_mode {
                    self.config.proxy_mode = mode;
                    *changed = true;
                    if mode != ProxyMode::Builtin {
                        crate::net::global_tunnel().stop();
                    }
                }
            }
            if matches!(self.config.proxy_mode, ProxyMode::Builtin) {
                let tunnel = crate::net::global_tunnel();
                let state = tunnel.state();
                let connected = matches!(state, crate::net::TunnelState::Connected { .. });
                let busy = matches!(
                    state,
                    crate::net::TunnelState::Starting
                        | crate::net::TunnelState::Reconnecting { .. }
                );
                let valid = !self.config.ssh.host.trim().is_empty()
                    && !self.config.ssh.user.trim().is_empty()
                    && !self.config.ssh.host.chars().any(|ch| ch.is_whitespace())
                    && !self.config.ssh.user.chars().any(|ch| ch.is_whitespace());
                let checking = self.probe_rx.is_some();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let total_w = ui.available_width();
                    let btn_w = ((total_w - 12.0) / 3.0).max(10.0);
                    if glass_button(
                        ui,
                        "ssh_connect",
                        crate::ui::icons::BtnContent::Text("Подключить"),
                        Vec2::new(btn_w, BTN),
                        8,
                        false,
                        12,
                        false,
                        12.0,
                        C_TEXT,
                        valid && !busy && !connected,
                    )
                    .clicked()
                    {
                        let _ = tunnel.start(&self.config.ssh);
                    }
                    if glass_button(
                        ui,
                        "ssh_disconnect",
                        crate::ui::icons::BtnContent::Text("Отключить"),
                        Vec2::new(btn_w, BTN),
                        8,
                        false,
                        12,
                        false,
                        12.0,
                        C_TEXT,
                        connected || busy,
                    )
                    .clicked()
                    {
                        tunnel.stop();
                        self.exit_ip.clear();
                    }
                    if glass_button(
                        ui,
                        "ssh_check",
                        crate::ui::icons::BtnContent::Text(if checking {
                            "Проверка…"
                        } else {
                            "Проверить"
                        }),
                        Vec2::new(btn_w, BTN),
                        8,
                        false,
                        12,
                        false,
                        12.0,
                        C_TEXT,
                        connected && !checking,
                    )
                    .clicked()
                    {
                        self.spawn_exit_ip_check();
                    }
                    if checking {
                        ui.ctx().request_repaint();
                    }
                });
                if !connected
                    && !busy
                    && !matches!(state, crate::net::TunnelState::Failed { .. })
                {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Туннель не подключён — при записи запрос будет отправлен напрямую",
                        )
                        .size(11.5)
                        .color(Color32::from_rgb(248, 180, 113)),
                    );
                }
            }
            ui.add_space(4.0);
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
                    if let crate::net::TunnelState::Failed { message, detail } = &state {
                        ui.add_space(4.0);
                        let full = if detail.trim().is_empty() {
                            message.clone()
                        } else {
                            format!("{message}: {detail}")
                        };
                        let _ = error_pill(ui, "ssh_tunnel_failed_pill", &full);
                    }
                    ui.add_space(4.0);
                    let valid = !self.config.ssh.host.trim().is_empty()
                        && !self.config.ssh.user.trim().is_empty()
                        && !self.config.ssh.host.chars().any(|ch| ch.is_whitespace())
                        && !self.config.ssh.user.chars().any(|ch| ch.is_whitespace());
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
                                38.0,
                            );
                        });
                        ui.allocate_ui(Vec2::new((total_w - 6.0) * 0.28, FIELD_H), |ui| {
                            *changed |= glass_input(
                                ui,
                                "Порт",
                                &mut self.ssh_port_text,
                                "22",
                                false,
                                None,
                                &mut self.field_ids[10],
                                "ssh_port",
                                30.0,
                            );
                        });
                    });
                    ui.add_space(4.0);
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
                        let auto_w = 34.0 + 6.0 + text_width(ui, "Авто", 12.0);
                        let field_w = (total_w - 6.0 * 3.0 - BTN - auto_w).max(80.0);
                        ui.allocate_ui(Vec2::new(field_w, FIELD_H), |ui| {
                            *changed |= glass_input(
                                ui,
                                "Ключ",
                                &mut self.config.ssh.identity_file,
                                "Пусто — все ключи из ~/.ssh",
                                false,
                                None,
                                &mut self.field_ids[11],
                                "ssh_identity",
                                36.0,
                            );
                        });
                        let generating = self.keygen_rx.is_some();
                        let (gen_resp, gen_rect) = glass_frame(
                            ui,
                            Vec2::new(BTN, FIELD_H),
                            7,
                            "ssh_gen_key",
                            false,
                            14,
                            false,
                            !generating,
                        );
                        let gen_time = ui.ctx().input(|input| input.time) as f32;
                        let gen_pulse = if generating {
                            0.5 + 0.5 * (gen_time * 10.0).sin()
                        } else {
                            0.0
                        };
                        let gen_size = 15.0 + 3.0 * gen_pulse;
                        draw_icon(
                            ui.painter(),
                            Rect::from_center_size(
                                gen_rect.center(),
                                Vec2::new(gen_size, gen_size),
                            ),
                            IconKind::Key,
                            if generating {
                                Color32::from_gray(140)
                            } else {
                                C_TEXT
                            },
                        );
                        if generating {
                            ui.ctx().request_repaint();
                        }
                        let gen_resp = gen_resp.on_hover_text("Сгенерировать ключ");
                        if gen_resp.clicked() && !generating {
                            self.generate_key();
                            *changed = true;
                        }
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
                        let _ = error_pill(ui, "ssh_invalid_pill", "Заполните хост и пользователя");
                    }
                    if !self.ssh_notice.is_empty() {
                        let ssh_notice = self.ssh_notice.clone();
                        ui.add_space(6.0);
                        let _ = error_pill(ui, "ssh_notice_pill", &ssh_notice);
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
