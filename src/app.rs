use crate::api;
use crate::audio::{list_input_devices, Recorder};
use crate::config::{Config, ProxyMode, RecordMode};
use crate::platform::{self, TrayAction};
use crate::ui::*;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use global_hotkey::HotKeyState;
use std::fmt::Write as _;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq)]
enum Status {
    Idle,
    Recording,
    Busy(String),
    Done,
    Error(String),
}

enum UpdateEvent {
    CheckDone(Result<Option<(String, String)>, String>),
    DownloadDone(Result<String, String>),
    DownloadProgress(f32),
}

pub struct CastApp {
    config: Config,
    watcher: Option<platform::Watcher>,
    hotkey_error: String,
    recorder: Recorder,
    runtime: tokio::runtime::Runtime,
    status: Status,
    show_settings: bool,
    started_at: Option<Instant>,
    done_at: Option<Instant>,
    notice: String,
    events: Option<tokio::sync::mpsc::Receiver<api::WorkerEvent>>,
    positioned: bool,
    window_size: Vec2,
    tray: Option<platform::Tray>,
    tray_error: String,
    tray_category: u8,
    hidden: bool,
    exit_requested: bool,
    woke_for_recording: bool,
    show_rx: Option<mpsc::Receiver<()>>,
    instance_rx: Option<mpsc::Receiver<()>>,
    liquid: LiquidBackground,
    anim_primary: Color32,
    anim_secondary: Color32,
    anim_eq: Color32,
    wave_levels: [f32; 36],
    wave_vel: [f32; 36],
    shock_started_at: Option<Instant>,
    shimmer_started_at: Option<Instant>,
    current_level: f32,
    frame_dt: f32,
    last_frame: Option<Instant>,
    bg_phase: f32,
    blob_colors: [Color32; 3],
    blob_strength: [f32; 3],
    last_polled_pos: Option<Pos2>,
    expected_pos: Option<Pos2>,
    pending_pos: Option<Pos2>,
    pending_pos_at: Option<Instant>,
    pos_dragging: bool,
    pos_release_pending: bool,
    morph_quiet_until: Option<Instant>,
    settings_tab: u8,
    show_whisper_key: bool,
    show_llm_key: bool,
    saved_at: Option<Instant>,
    update_rx: Option<tokio::sync::mpsc::Receiver<UpdateEvent>>,
    update_version: Option<String>,
    update_url: Option<String>,
    update_badge_kind: u8,
    update_badge_at: Option<Instant>,
    update_badge_text: String,
    update_progress: f32,
    update_checking: bool,
    update_downloading: bool,
    status_hash: u64,
    status_fade_at: Option<Instant>,
    scratch: String,
    field_ids: [Option<egui::Id>; 13],
    mic_devices: Vec<String>,
    exit_ip: String,
    ssh_notice: String,
    generated_pubkey: String,
    probe_rx: Option<tokio::sync::mpsc::Receiver<Result<String, String>>>,
    keygen_rx: Option<mpsc::Receiver<(Result<String, String>, std::path::PathBuf)>>,
    tunnel_was_connected: bool,
    ssh_port_text: String,
    local_port_text: String,
}

impl CastApp {
    pub fn new(creation: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(17, 17, 19);
        visuals.window_fill = Color32::from_rgb(17, 17, 19);
        visuals.extreme_bg_color = Color32::from_rgb(30, 30, 30);
        visuals.override_text_color = Some(Color32::from_rgb(237, 237, 237));
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        visuals.selection.bg_fill = Color32::from_white_alpha(45);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_white_alpha(80));
        creation.egui_ctx.set_visuals(visuals);
        let config = Config::load();
        let (watcher, hotkey_error) = match platform::Watcher::new(&config.hotkey) {
            Ok(watcher) => (Some(watcher), String::new()),
            Err(error) => (None, error),
        };
        let (tray, tray_error) = match platform::Tray::new() {
            Ok(tray) => (Some(tray), String::new()),
            Err(error) => (None, error),
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Не удалось создать асинхронный рантайм");
        let ssh_port_text = config.ssh.ssh_port.to_string();
        let local_port_text = config.ssh.local_port.to_string();
        let initial_theme = theme_for_id(&config.theme);
        let mut app = Self {
            config,
            watcher,
            hotkey_error,
            recorder: Recorder::new(runtime.handle().clone()),
            runtime,
            status: Status::Idle,
            show_settings: false,
            started_at: None,
            done_at: None,
            notice: String::new(),
            events: None,
            positioned: false,
            window_size: Vec2::new(440.0, 108.0),
            tray,
            tray_error,
            tray_category: 0,
            hidden: false,
            exit_requested: false,
            woke_for_recording: false,
            show_rx: None,
            instance_rx: platform::take_show_receiver(),
            liquid: LiquidBackground::new(&creation.egui_ctx),
            anim_primary: initial_theme.primary,
            anim_secondary: initial_theme.secondary,
            anim_eq: initial_theme.eq,
            wave_levels: [0.08; 36],
            wave_vel: [0.0; 36],
            shock_started_at: None,
            shimmer_started_at: None,
            current_level: 0.0,
            frame_dt: 0.016,
            last_frame: None,
            bg_phase: 0.0,
            blob_colors: [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            blob_strength: [0.55, 0.5, 0.42],
            last_polled_pos: None,
            expected_pos: None,
            pending_pos: None,
            pending_pos_at: None,
            pos_dragging: false,
            pos_release_pending: false,
            morph_quiet_until: None,
            settings_tab: 0,
            show_whisper_key: false,
            show_llm_key: false,
            saved_at: None,
            update_rx: None,
            update_version: None,
            update_url: None,
            update_badge_kind: 0,
            update_badge_at: None,
            update_badge_text: String::new(),
            update_progress: 0.0,
            update_checking: false,
            update_downloading: false,
            status_hash: 0,
            status_fade_at: None,
            scratch: String::new(),
            field_ids: [None; 13],
            mic_devices: list_input_devices(),
            exit_ip: String::new(),
            ssh_notice: String::new(),
            generated_pubkey: String::new(),
            probe_rx: None,
            keygen_rx: None,
            tunnel_was_connected: false,
            ssh_port_text,
            local_port_text,
        };
        if app.config.proxy_mode == ProxyMode::Builtin && app.config.ssh.auto_connect {
            let _ = crate::ssh_tunnel::global_tunnel().start(&app.config.ssh);
        }
        if !app.config.github_repo.trim().is_empty() {
            app.spawn_update_check();
        }
        app
    }

    fn show_window(&mut self, context: &egui::Context) {
        if self.hidden {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.hidden = false;
        }
    }

    fn hide_window(&mut self, context: &egui::Context) {
        if !self.hidden {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        }
    }

    fn request_exit(&mut self, context: &egui::Context) {
        self.exit_requested = true;
        self.config.save();
        context.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn start_recording(&mut self) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        match self.recorder.start(&self.config.mic_device) {
            Ok(()) => {
                self.status = Status::Recording;
                self.started_at = Some(Instant::now());
                self.done_at = None;
                self.notice.clear();
                self.wave_vel = [0.0; 36];
                self.shock_started_at = Some(Instant::now());
                self.shimmer_started_at = None;
            }
            Err(error) => {
                self.status = Status::Error(error);
            }
        }
    }

    fn stop_recording(&mut self) {
        if !matches!(self.status, Status::Recording) {
            return;
        }
        self.started_at = None;
        self.status = Status::Busy("Распознаю...".to_string());
        let (sender, receiver) = tokio::sync::mpsc::channel(16);
        self.events = Some(receiver);
        if self.recorder.stop(self.config.clone(), sender).is_err() {
            self.events = None;
            self.status = Status::Error("Аудиопоток недоступен".to_string());
        }
    }

    fn cancel_recording(&mut self) {
        self.recorder.discard();
        self.started_at = None;
        self.status = Status::Idle;
    }

    fn show_update_badge(&mut self, kind: u8, text: String) {
        self.update_badge_kind = kind;
        self.update_badge_text = text;
        self.update_badge_at = Some(Instant::now());
    }

    fn clear_update_badge(&mut self) {
        self.update_badge_kind = 0;
        self.update_badge_text.clear();
        self.update_badge_at = None;
    }

    fn spawn_update_check(&mut self) {
        if self.update_checking {
            return;
        }
        if self.config.github_repo.trim().is_empty() {
            self.show_update_badge(3, "Задайте репозиторий GitHub".to_string());
            return;
        }
        self.update_checking = true;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            let result = api::fetch_latest_release(&config).await;
            let _ = sender.send(UpdateEvent::CheckDone(result)).await;
        });
    }

    fn start_download(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(url) = self.update_url.clone() else {
            return;
        };
        self.update_downloading = true;
        self.update_progress = 0.0;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        let (progress_tx, mut progress_rx) = tokio::sync::mpsc::channel(16);
        let progress_sender = sender.clone();
        self.runtime.spawn(async move {
            while let Some(progress) = progress_rx.recv().await {
                if progress_sender
                    .send(UpdateEvent::DownloadProgress(progress))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
        self.runtime.spawn(async move {
            let mapped = api::download_release(&config, &url, &progress_tx)
                .await
                .map(|path| path.display().to_string());
            let _ = sender.send(UpdateEvent::DownloadDone(mapped)).await;
        });
    }

    fn poll_updates(&mut self, context: &egui::Context) {
        let Some(mut receiver) = self.update_rx.take() else {
            return;
        };
        while let Ok(event) = receiver.try_recv() {
            match event {
                UpdateEvent::CheckDone(Ok(Some((version, url)))) => {
                    self.update_checking = false;
                    self.update_version = Some(version.clone());
                    self.update_url = Some(url);
                    self.clear_update_badge();
                }
                UpdateEvent::CheckDone(Ok(None)) => {
                    self.update_checking = false;
                    self.show_update_badge(1, "Актуально".to_string());
                }
                UpdateEvent::CheckDone(Err(error)) => {
                    self.update_checking = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, error);
                }
                UpdateEvent::DownloadProgress(progress) => {
                    self.update_progress = progress.clamp(0.0, 1.0);
                }
                UpdateEvent::DownloadDone(Ok(path)) => {
                    self.update_downloading = false;
                    self.update_progress = 0.0;
                    self.install_update(&path, context);
                }
                UpdateEvent::DownloadDone(Err(error)) => {
                    self.update_downloading = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, format!("Ошибка загрузки: {error}"));
                }
            }
        }
        self.update_rx = Some(receiver);
    }

    fn install_update(&mut self, downloaded: &str, context: &egui::Context) {
        self.config.save();
        let Ok(current) = std::env::current_exe() else {
            self.show_update_badge(3, "Не удалось найти исполняемый файл".to_string());
            return;
        };
        let old_path = std::path::PathBuf::from(format!("{}.old", current.display()));
        let _ = std::fs::remove_file(&old_path);
        if let Err(error) = std::fs::rename(&current, &old_path) {
            self.show_update_badge(2, format!("Не удалось заменить файл: {error}"));
            return;
        }
        if let Err(error) = std::fs::copy(downloaded, &current) {
            let _ = std::fs::rename(&old_path, &current);
            self.show_update_badge(2, format!("Не удалось установить обновление: {error}"));
            return;
        }
        let _ = std::fs::remove_file(downloaded);
        match std::process::Command::new(&current).spawn() {
            Ok(_) => {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
                crate::ssh_tunnel::global_tunnel().shutdown();
                std::process::exit(0);
            }
            Err(error) => {
                self.show_update_badge(2, format!("Не удалось запустить обновление: {error}"));
            }
        }
    }

    fn poll_hotkey(&mut self, context: &egui::Context) {
        let Some(state) = self.watcher.as_ref().and_then(|watcher| watcher.poll()) else {
            return;
        };
        match self.config.mode {
            RecordMode::Toggle => {
                if state == HotKeyState::Pressed {
                    if matches!(self.status, Status::Recording) {
                        self.stop_recording();
                    } else {
                        if self.hidden {
                            self.woke_for_recording = true;
                            self.show_window(context);
                        }
                        self.start_recording();
                    }
                }
            }
            RecordMode::PushToTalk => match state {
                HotKeyState::Pressed => {
                    if self.hidden {
                        self.woke_for_recording = true;
                        self.show_window(context);
                    }
                    self.start_recording();
                }
                HotKeyState::Released => self.stop_recording(),
            },
        }
    }

    fn poll_events(&mut self, context: &egui::Context) {
        let Some(mut receiver) = self.events.take() else {
            return;
        };
        let mut active = true;
        while let Ok(event) = receiver.try_recv() {
            match event {
                api::WorkerEvent::Stage(stage) => {
                    self.status = Status::Busy(stage);
                }
                api::WorkerEvent::Done(text) => {
                    self.status = Status::Done;
                    self.done_at = Some(Instant::now());
                    self.shimmer_started_at = Some(Instant::now());
                    active = false;
                    if self.show_settings {
                        self.notice = match platform::copy(&text) {
                            Ok(()) => "Скопировано в буфер обмена".to_string(),
                            Err(error) => error,
                        };
                    } else if self.woke_for_recording {
                        self.woke_for_recording = false;
                        match platform::copy(&text) {
                            Ok(()) => {
                                self.hide_window(context);
                                let auto_insert = self.config.auto_insert;
                                let (sender, rx) = mpsc::channel::<()>();
                                self.show_rx = Some(rx);
                                std::thread::spawn(move || {
                                    std::thread::sleep(Duration::from_millis(180));
                                    if auto_insert {
                                        let _ = platform::paste_only();
                                    }
                                    std::thread::sleep(Duration::from_millis(650));
                                    let _ = sender.send(());
                                });
                                self.notice = if auto_insert {
                                    "Вставлено в активное окно".to_string()
                                } else {
                                    "Скопировано в буфер обмена".to_string()
                                };
                            }
                            Err(error) => {
                                self.notice = error;
                            }
                        }
                    } else {
                        let result = platform::copy(&text).and_then(|()| {
                            if self.config.auto_insert {
                                platform::paste_only()
                            } else {
                                Ok(())
                            }
                        });
                        self.notice = match &result {
                            Ok(()) => {
                                if self.config.auto_insert {
                                    "Вставлено в активное окно".to_string()
                                } else {
                                    "Скопировано в буфер обмена".to_string()
                                }
                            }
                            Err(error) => error.clone(),
                        };
                    }
                }
                api::WorkerEvent::Failed(error) => {
                    self.status = Status::Error(error);
                    self.events = None;
                    active = false;
                }
            }
        }
        if active {
            self.events = Some(receiver);
        }
    }

    fn poll_instance_show(&mut self, context: &egui::Context) {
        let ready = self
            .instance_rx
            .as_ref()
            .map(|receiver| receiver.try_recv().is_ok())
            .unwrap_or(false);
        if ready {
            self.show_window(context);
            context.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    fn poll_show(&mut self, context: &egui::Context) {
        if self
            .show_rx
            .as_ref()
            .map(|receiver| receiver.try_recv().is_ok())
            .unwrap_or(false)
        {
            self.show_rx = None;
            self.show_window(context);
        }
    }

    fn poll_tray(&mut self, context: &egui::Context) {
        match self.tray.as_ref().and_then(|tray| tray.poll()) {
            Some(TrayAction::Toggle) => {
                if self.hidden {
                    self.show_window(context);
                } else {
                    self.hide_window(context);
                }
            }
            Some(TrayAction::Settings) => {
                self.show_window(context);
                self.show_settings = true;
                self.refresh_mics();
            }
            Some(TrayAction::Quit) => {
                self.request_exit(context);
            }
            None => {}
        }
    }

    fn refresh_mics(&mut self) {
        self.mic_devices = list_input_devices();
    }

    fn update_tray_icon(&mut self) {
        let category = match &self.status {
            Status::Recording | Status::Error(_) => 2u8,
            Status::Busy(_) => 1u8,
            _ => 0u8,
        };
        if category != self.tray_category {
            self.tray_category = category;
            if let Some(tray) = &self.tray {
                tray.set_category(category);
            }
        }
    }

    fn track_position(&mut self, context: &egui::Context, frame: &eframe::Frame) {
        let current = context
            .input(|input| input.viewport().outer_rect)
            .map(|rect| rect.min)
            .or_else(|| {
                let window = frame.winit_window()?;
                let position = window.outer_position().ok()?;
                let scale = window.scale_factor() as f32;
                if scale <= 0.0 {
                    return None;
                }
                Some(egui::pos2(
                    position.x as f32 / scale,
                    position.y as f32 / scale,
                ))
            });
        let Some(current) = current else { return };
        let changed = self
            .last_polled_pos
            .map(|previous| (current - previous).length() > 0.5)
            .unwrap_or(false);
        self.last_polled_pos = Some(current);
        if changed {
            let quiet = self
                .morph_quiet_until
                .is_some_and(|until| Instant::now() < until);
            let expected =
                matches!(self.expected_pos, Some(expected) if (current - expected).length() < 3.0);
            if quiet || expected {
                self.pending_pos = None;
                self.pending_pos_at = None;
            } else {
                self.pending_pos = Some(current);
                self.pending_pos_at = Some(Instant::now());
            }
        }
        let debounce_ready = !self.pos_dragging
            && self
                .pending_pos_at
                .map(|at| at.elapsed() >= Duration::from_millis(300))
                .unwrap_or(false);
        if self.pos_release_pending && self.pending_pos.is_none() {
            self.pos_release_pending = false;
        }
        if self.pending_pos.is_some() && (self.pos_release_pending || debounce_ready) {
            if let Some(position) = self.pending_pos.take() {
                self.pending_pos_at = None;
                self.pos_release_pending = false;
                self.config.window_x = Some(position.x);
                self.config.window_y = Some(position.y);
                self.config.save();
                self.expected_pos = Some(position);
            }
        }
    }

    fn monitor(frame: &eframe::Frame) -> Option<(f32, f32, f32, f32)> {
        let window = frame.winit_window()?;
        let monitor = window.current_monitor()?;
        let scale = window.scale_factor() as f32;
        if scale <= 0.0 {
            return None;
        }
        let pos = monitor.position();
        let size = monitor.size();
        Some((
            pos.x as f32 / scale,
            pos.y as f32 / scale,
            size.width as f32 / scale,
            size.height as f32 / scale,
        ))
    }

    fn saved_position(&self, frame: &eframe::Frame) -> Option<Pos2> {
        let (x, y) = (self.config.window_x?, self.config.window_y?);
        let (mx, my, mw, mh) = Self::monitor(frame)?;
        if x >= mx - 100.0 && x <= mx + mw - 60.0 && y >= my - 40.0 && y <= my + mh - 60.0 {
            Some(egui::pos2(x, y))
        } else {
            None
        }
    }

    fn default_position(&self, frame: &eframe::Frame, size: Vec2) -> Option<Pos2> {
        let (mx, my, mw, mh) = Self::monitor(frame)?;
        Some(egui::pos2(
            mx + (mw - size.x) / 2.0,
            my + mh - size.y - 64.0,
        ))
    }

    fn effective_proxy_active(&self) -> bool {
        match self.config.proxy_mode {
            ProxyMode::Off => false,
            ProxyMode::External => !self.config.proxy.trim().is_empty(),
            ProxyMode::Builtin => crate::ssh_tunnel::global_tunnel()
                .connected_port()
                .is_some(),
        }
    }

    fn poll_tunnel(&mut self) {
        if self.config.proxy_mode != ProxyMode::Builtin {
            return;
        }
        let connected = crate::ssh_tunnel::global_tunnel()
            .connected_port()
            .is_some();
        if connected && !self.tunnel_was_connected && self.config.ssh.show_exit_ip {
            self.spawn_exit_ip_check();
        }
        self.tunnel_was_connected = connected;
    }

    fn spawn_exit_ip_check(&mut self) {
        if self.probe_rx.is_some() {
            return;
        }
        self.exit_ip = "проверка…".to_string();
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        self.probe_rx = Some(receiver);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            let _ = sender.send(api::fetch_exit_ip(&config).await).await;
        });
    }

    fn poll_probe(&mut self) {
        let received = match self.probe_rx.as_mut() {
            Some(receiver) => receiver.try_recv(),
            None => return,
        };
        match received {
            Ok(Ok(ip)) => {
                self.probe_rx = None;
                self.exit_ip = format!("внешний IP: {ip}");
            }
            Ok(Err(error)) => {
                self.probe_rx = None;
                self.exit_ip = format!("Ошибка проверки: {error}");
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                self.probe_rx = None;
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {}
        }
    }

    fn poll_keygen(&mut self) {
        let received = self
            .keygen_rx
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok());
        if let Some((result, path)) = received {
            self.keygen_rx = None;
            match result {
                Ok(pubkey) => {
                    self.config.ssh.identity_file = path.display().to_string();
                    self.generated_pubkey = pubkey;
                    self.ssh_notice.clear();
                    self.config.save();
                    self.saved_at = Some(Instant::now());
                }
                Err(error) => {
                    self.ssh_notice = error;
                }
            }
        }
    }

    fn generate_key(&mut self) {
        if self.keygen_rx.is_some() {
            return;
        }
        let Some(parent) = Config::path().parent().map(|path| path.to_path_buf()) else {
            return;
        };
        let dir = parent.join("ssh");
        let path = dir.join("id_ed25519");
        let pub_path = dir.join("id_ed25519.pub");
        if path.exists() {
            self.config.ssh.identity_file = path.display().to_string();
            self.generated_pubkey = std::fs::read_to_string(&pub_path)
                .map(|text| text.trim().to_string())
                .unwrap_or_default();
            self.ssh_notice.clear();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.keygen_rx = Some(receiver);
        std::thread::spawn(move || {
            let result = std::fs::create_dir_all(&dir)
                .map_err(|error| error.to_string())
                .and_then(|()| {
                    let output = std::process::Command::new(crate::ssh_tunnel::ssh_keygen_exe())
                        .arg("-t")
                        .arg("ed25519")
                        .arg("-f")
                        .arg(&path)
                        .arg("-N")
                        .arg("")
                        .arg("-C")
                        .arg("cast-hyast")
                        .output()
                        .map_err(|error| format!("Не найден ssh-keygen: {error}"))?;
                    if !output.status.success() {
                        return Err("ssh-keygen завершился с ошибкой".to_string());
                    }
                    std::fs::read_to_string(&pub_path)
                        .map(|text| text.trim().to_string())
                        .map_err(|error| error.to_string())
                });
            let _ = sender.send((result, path));
        });
    }

    fn is_busy(&self) -> bool {
        matches!(self.status, Status::Recording | Status::Busy(_))
    }

    fn title(&self) -> &str {
        match &self.status {
            Status::Idle => "Готов к записи",
            Status::Recording => "Слушаю...",
            Status::Busy(stage) => stage.as_str(),
            Status::Done => "Готово",
            Status::Error(_) => "Ошибка",
        }
    }

    fn subtitle(&mut self) -> &str {
        match &self.status {
            Status::Recording => {
                let secs = self
                    .started_at
                    .map(|started| started.elapsed().as_secs())
                    .unwrap_or(0);
                self.scratch.clear();
                let _ = write!(
                    self.scratch,
                    "{:02}:{:02} {}",
                    secs / 60,
                    secs % 60,
                    recording_hint(self.config.mode)
                );
                &self.scratch
            }
            Status::Idle => {
                self.scratch.clear();
                let _ = write!(self.scratch, "{} — голосовой ввод", self.config.hotkey);
                &self.scratch
            }
            Status::Busy(_) => "Не закрывайте активное окно",
            Status::Done => {
                if self.notice.is_empty() {
                    "Текст готов"
                } else {
                    &self.notice
                }
            }
            Status::Error(_) => "",
        }
    }

    fn elapsed(&mut self) -> &str {
        let secs = self
            .started_at
            .map(|started| started.elapsed().as_secs())
            .unwrap_or(0);
        self.scratch.clear();
        let _ = write!(self.scratch, "{:02}:{:02}", secs / 60, secs % 60);
        &self.scratch
    }
    fn draw_background(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        if rect.width() < 20.0 || rect.height() < 20.0 {
            return;
        }
        if theme_for_id(&self.config.theme).id == "classic" {
            self.draw_classic_background(ui, rect);
        } else {
            let now = Instant::now();
            let dt = self
                .last_frame
                .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
                .unwrap_or(0.016);
            self.last_frame = Some(now);
            self.frame_dt = dt;
            let level_target = if matches!(self.status, Status::Recording) {
                self.recorder.level()
            } else {
                0.0
            };
            let level_k = if level_target > self.current_level {
                0.35
            } else {
                0.14
            };
            self.current_level += (level_target - self.current_level) * level_k;
            let flash = if matches!(self.status, Status::Done) {
                self.done_at
                    .map(|at| 0.85 * (-2.0 * at.elapsed().as_secs_f32()).exp())
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            let anim_primary = self.anim_primary;
            let anim_secondary = self.anim_secondary;
            self.liquid.draw(
                ui,
                rect,
                anim_primary,
                anim_secondary,
                LiquidFrame {
                    level: self.current_level,
                    recording: matches!(self.status, Status::Recording),
                    recognizing: matches!(self.status, Status::Busy(_)),
                    flash,
                },
            );
        }
        let painter = ui.painter().clone();
        self.draw_shockwave(&painter, rect);
        self.draw_shimmer(&painter, rect, ui.ctx().input(|input| input.time) as f32);
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(CARD_R),
            Stroke::new(1.0, Color32::from_white_alpha(16)),
            egui::epaint::StrokeKind::Inside,
        );
        let top = rect.top() + 0.5;
        let bottom = rect.bottom() - 0.5;
        painter.line_segment(
            [
                egui::pos2(rect.left() + 16.0, top),
                egui::pos2(rect.right() - 16.0, top),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(38)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left() + 16.0, bottom),
                egui::pos2(rect.right() - 16.0, bottom),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(12)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.left() + 0.5, rect.top() + 16.0),
                egui::pos2(rect.left() + 0.5, rect.bottom() - 16.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        painter.line_segment(
            [
                egui::pos2(rect.right() - 0.5, rect.top() + 16.0),
                egui::pos2(rect.right() - 0.5, rect.bottom() - 16.0),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(20)),
        );
        let glow_time = ui.ctx().input(|input| input.time) as f32;
        self.draw_border_glow(&painter, rect, glow_time);
    }

    fn draw_border_glow(&mut self, painter: &egui::Painter, rect: Rect, time: f32) {
        let (rgb, strength) = match &self.status {
            Status::Recording => ((255u8, 105u8, 120u8), 1.0f32),
            Status::Busy(_) => ((140u8, 150u8, 255u8), 0.85f32),
            _ => return,
        };
        let center_t = (time * 0.12).rem_euclid(1.0);
        let glow_rect = rect.shrink(0.5);
        let samples = 140usize;
        for (width, alpha_factor) in [(4.0f32, 0.35f32), (2.0, 1.0)] {
            for index in 0..samples {
                let t0 = index as f32 / samples as f32;
                let t1 = (index + 1) as f32 / samples as f32;
                let mid = (t0 + t1) * 0.5;
                let mut distance = (mid - center_t).abs();
                distance = distance.min(1.0 - distance);
                let intensity = (1.0 - distance / 0.28).clamp(0.0, 1.0);
                if intensity <= 0.02 {
                    continue;
                }
                let alpha = (intensity * 175.0 * strength * alpha_factor).clamp(0.0, 255.0) as u8;
                if alpha < 3 {
                    continue;
                }
                painter.line_segment(
                    [
                        rounded_rect_point(glow_rect, 16.0, t0),
                        rounded_rect_point(glow_rect, 16.0, t1),
                    ],
                    Stroke::new(
                        width,
                        Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha),
                    ),
                );
            }
        }
    }

    fn draw_classic_background(&mut self, ui: &mut egui::Ui, _rect: Rect) {
        let rect = ui.max_rect();
        if rect.width() < 20.0 || rect.height() < 20.0 {
            return;
        }
        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|last| now.duration_since(last).as_secs_f32().clamp(0.0, 0.1))
            .unwrap_or(0.016);
        self.last_frame = Some(now);
        self.frame_dt = dt;
        let speed = match &self.status {
            Status::Busy(_) => 2.1,
            Status::Recording => 1.35,
            _ => 0.65,
        };
        self.bg_phase += dt * speed;
        let level_target = if matches!(self.status, Status::Recording) {
            self.recorder.level()
        } else {
            0.0
        };
        let level_k = if level_target > self.current_level {
            0.35
        } else {
            0.14
        };
        self.current_level += (level_target - self.current_level) * level_k;
        let (target_colors, target_strength) = blob_targets(&self.status, self.current_level);
        let color_k = 1.0 - (-dt * 3.0).exp();
        for index in 0..3 {
            self.blob_colors[index] =
                lerp_color(self.blob_colors[index], target_colors[index], color_k);
            self.blob_strength[index] +=
                (target_strength[index] - self.blob_strength[index]) * color_k;
        }
        let flash = if matches!(self.status, Status::Done) {
            self.done_at
                .map(|at| 0.85 * (-2.0 * at.elapsed().as_secs_f32()).exp())
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let width = rect.width();
        let height = rect.height();
        let center = rect.center();
        let t = self.bg_phase;
        let blobs: [(Pos2, f32, Color32, f32); 4] = [
            (
                center
                    + egui::vec2(
                        (t * 0.21).sin() * width * 0.30,
                        (t * 0.17 + 1.7).cos() * height * 0.34,
                    ),
                width * 0.62 * (1.0 + 0.08 * (t * 0.4).sin()),
                self.blob_colors[0],
                self.blob_strength[0],
            ),
            (
                center
                    + egui::vec2(
                        (t * 0.16 + 2.4).cos() * width * 0.32,
                        (t * 0.24 + 0.6).sin() * height * 0.36,
                    ),
                width * 0.55,
                self.blob_colors[1],
                self.blob_strength[1],
            ),
            (
                center
                    + egui::vec2(
                        (t * 0.12 + 4.2).sin() * width * 0.24,
                        (t * 0.29 + 2.9).cos() * height * 0.28,
                    ),
                width * 0.48,
                self.blob_colors[2],
                self.blob_strength[2],
            ),
            (center, width * 0.72, Color32::from_rgb(16, 185, 129), flash),
        ];
        let step = if rect.area() > 250_000.0 { 12.0 } else { 6.0 };
        let cols = ((width / step).ceil() as usize + 1).max(2);
        let rows = ((height / step).ceil() as usize + 1).max(2);
        let mut mesh = egui::epaint::Mesh {
            indices: Vec::with_capacity((cols - 1) * (rows - 1) * 6),
            vertices: Vec::with_capacity(cols * rows),
            texture_id: egui::TextureId::default(),
        };
        for row in 0..rows {
            let py = if row == rows - 1 {
                rect.bottom()
            } else {
                rect.top() + row as f32 * step
            };
            for col in 0..cols {
                let px = if col == cols - 1 {
                    rect.right()
                } else {
                    rect.left() + col as f32 * step
                };
                let point = egui::pos2(px, py);
                let vertical = 1.0 - ((py - rect.top()) / height.max(1.0)).clamp(0.0, 1.0);
                let mut r = 17.0 + 5.0 * vertical;
                let mut g = 17.0 + 5.0 * vertical;
                let mut b = 19.0 + 7.0 * vertical;
                for (blob_center, radius, color, strength) in &blobs {
                    if *strength <= 0.001 {
                        continue;
                    }
                    let dx = px - blob_center.x;
                    let dy = py - blob_center.y;
                    let d2 = (dx * dx + dy * dy) / (radius * radius).max(1.0);
                    if d2 > 4.0 {
                        continue;
                    }
                    let falloff = (-3.0 * d2).exp() * strength;
                    r += color.r() as f32 * falloff;
                    g += color.g() as f32 * falloff;
                    b += color.b() as f32 * falloff;
                }
                let mask = rounded_mask(point, rect, 16.0);
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: point,
                    uv: Pos2::ZERO,
                    color: Color32::from_rgba_unmultiplied(
                        r.clamp(0.0, 255.0) as u8,
                        g.clamp(0.0, 255.0) as u8,
                        b.clamp(0.0, 255.0) as u8,
                        (255.0 * mask) as u8,
                    ),
                });
            }
        }
        for row in 0..rows - 1 {
            for col in 0..cols - 1 {
                let a = (row * cols + col) as u32;
                let b_index = a + 1;
                let c = a + cols as u32;
                let d = c + 1;
                mesh.indices
                    .extend_from_slice(&[a, b_index, c, b_index, d, c]);
            }
        }
        let painter = ui.painter().clone();
        painter.add(mesh);
        let noise_id = self.liquid.noise_id();
        {
            let uv = Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(rect.width() / 128.0, rect.height() / 128.0),
            );
            let clips = [
                rect.shrink(16.0),
                Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 16.0)),
                Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - 16.0), rect.max),
                Rect::from_min_max(rect.min, egui::pos2(rect.min.x + 16.0, rect.max.y)),
                Rect::from_min_max(egui::pos2(rect.max.x - 16.0, rect.min.y), rect.max),
            ];
            for clip in clips {
                painter
                    .clone()
                    .with_clip_rect(clip)
                    .image(noise_id, rect, uv, Color32::WHITE);
            }
        }
    }

    fn draw_shockwave(&mut self, painter: &egui::Painter, rect: Rect) {
        let Some(started) = self.shock_started_at else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f32();
        if elapsed >= 0.4 {
            self.shock_started_at = None;
            return;
        }
        let progress = elapsed / 0.4;
        let back = progress - 1.0;
        let eased = 1.0 + 2.70158 * back * back * back + 1.70158 * back * back;
        let origin = egui::pos2(rect.left() + 26.0, rect.top() + 30.0);
        let max_radius = rect.width() * 0.95;
        for (scale, alpha_factor, width) in [(1.0f32, 1.0f32, 2.0f32), (0.72, 0.6, 1.5)] {
            let radius = (6.0 + (max_radius - 6.0) * eased) * scale;
            let alpha = ((1.0 - progress) * 105.0 * alpha_factor) as u8;
            if alpha < 2 {
                continue;
            }
            let color = Color32::from_rgba_unmultiplied(255, 110, 125, alpha);
            for step in 0..72usize {
                let angle_a = step as f32 / 72.0 * std::f32::consts::TAU;
                let angle_b = (step + 1) as f32 / 72.0 * std::f32::consts::TAU;
                let point_a = origin + Vec2::new(angle_a.cos() * radius, angle_a.sin() * radius);
                let point_b = origin + Vec2::new(angle_b.cos() * radius, angle_b.sin() * radius);
                if rounded_mask(point_a, rect, 16.0) > 0.05
                    && rounded_mask(point_b, rect, 16.0) > 0.05
                {
                    painter.line_segment([point_a, point_b], Stroke::new(width, color));
                }
            }
        }
    }

    fn draw_shimmer(&mut self, painter: &egui::Painter, rect: Rect, time: f32) {
        if matches!(self.status, Status::Busy(_)) {
            let sweep = (time / 1.3).rem_euclid(1.0);
            let center_x = rect.left() - 80.0 + (rect.width() + 160.0) * sweep;
            let fade = (sweep * std::f32::consts::PI).sin();
            for (offset, width, alpha_max) in [(-18.0f32, 10.0f32, 36.0f32), (0.0, 2.0, 150.0)] {
                let top = egui::pos2(center_x + offset, rect.top());
                let bottom = egui::pos2(center_x + offset - 36.0, rect.bottom());
                if rounded_mask(top, rect, 16.0) > 0.05 && rounded_mask(bottom, rect, 16.0) > 0.05 {
                    let alpha = (alpha_max * fade) as u8;
                    painter.line_segment(
                        [top, bottom],
                        Stroke::new(width, Color32::from_rgba_unmultiplied(170, 200, 255, alpha)),
                    );
                }
            }
            return;
        }
        let Some(started) = self.shimmer_started_at else {
            return;
        };
        let elapsed = started.elapsed().as_secs_f32();
        if elapsed >= 0.6 {
            self.shimmer_started_at = None;
            return;
        }
        let progress = elapsed / 0.6;
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let center_x = rect.left() - 80.0 + (rect.width() + 160.0) * eased;
        let fade = (progress * std::f32::consts::PI).sin();
        for index in 0..13usize {
            let offset = -48.0 + index as f32 * 8.0;
            let intensity = (1.0 - (offset / 48.0).abs()).max(0.0) * fade;
            let alpha = (intensity * 120.0) as u8;
            if alpha < 2 {
                continue;
            }
            let top = egui::pos2(center_x + offset, rect.top());
            let bottom = egui::pos2(center_x + offset - 36.0, rect.bottom());
            if rounded_mask(top, rect, 16.0) > 0.05 && rounded_mask(bottom, rect, 16.0) > 0.05 {
                painter.line_segment(
                    [top, bottom],
                    Stroke::new(7.0, Color32::from_rgba_unmultiplied(52, 224, 170, alpha)),
                );
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let background_drag =
            ui.interact(ui.max_rect(), egui::Id::unique("card_drag"), Sense::drag());
        if background_drag.drag_started() {
            self.pos_dragging = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if background_drag.drag_stopped() {
            self.pos_dragging = false;
            self.pos_release_pending = true;
        }
        let hash = status_hash(&self.status);
        if hash != self.status_hash {
            self.status_hash = hash;
            self.status_fade_at = Some(Instant::now());
        }
        let fade_progress = self
            .status_fade_at
            .map(|at| (at.elapsed().as_secs_f32() / 0.35).clamp(0.0, 1.0))
            .unwrap_or(1.0);
        let fade_factor = fade_progress * fade_progress * (3.0 - 2.0 * fade_progress);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            self.draw_dot(ui);
            ui.add_space(2.0);
            let text_w = (ui.available_width() - (BTN * 4.0 + 6.0 * 12.0 + 8.0)).max(60.0);
            ui.allocate_ui_with_layout(
                Vec2::new(text_w, 32.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let title = self.title();
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .size(14.0)
                                .strong()
                                .color(scaled_alpha(Color32::from_rgb(240, 240, 245), fade_factor)),
                        )
                        .truncate(),
                    );
                    let has_proxy = self.effective_proxy_active();
                    if matches!(self.status, Status::Recording) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let elapsed = self.elapsed();
                            ui.label(
                                RichText::new(elapsed)
                                    .font(FontId::monospace(11.5))
                                    .color(scaled_alpha(Color32::from_gray(165), fade_factor)),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(recording_hint(self.config.mode))
                                        .size(11.5)
                                        .color(scaled_alpha(Color32::from_gray(165), fade_factor)),
                                )
                                .truncate(),
                            );
                            if has_proxy {
                                proxy_badge(ui);
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let sub = self.subtitle();
                            ui.add(
                                egui::Label::new(
                                    RichText::new(sub)
                                        .size(11.5)
                                        .color(scaled_alpha(Color32::from_gray(165), fade_factor)),
                                )
                                .truncate(),
                            );
                            if has_proxy {
                                proxy_badge(ui);
                            }
                        });
                    }
                },
            );
            ui.add_space(8.0);
            match &self.status {
                Status::Recording => {
                    if icon_button(
                        ui,
                        "record_btn",
                        IconKind::Stop,
                        false,
                        Color32::from_rgb(244, 96, 120),
                    )
                    .on_hover_text("Стоп")
                    .clicked()
                    {
                        self.stop_recording();
                    }
                }
                Status::Busy(_) => {
                    let (_, rect) = glass_frame(
                        ui,
                        Vec2::new(BTN, BTN),
                        8,
                        "record_btn",
                        false,
                        12,
                        false,
                        true,
                    );
                    let time = ui.ctx().input(|input| input.time) as f32;
                    let painter = ui.painter().clone();
                    for offset in [-8.0f32, 0.0, 8.0] {
                        let phase = ((time * 4.0) + offset).sin();
                        let alpha = (120.0 + 100.0 * phase).clamp(30.0, 230.0) as u8;
                        painter.circle_filled(
                            rect.center() + Vec2::new(offset, 0.0),
                            2.2,
                            Color32::from_rgba_unmultiplied(160, 140, 255, alpha),
                        );
                    }
                }
                _ => {
                    if icon_button(ui, "record_btn", IconKind::Mic, false, C_ICON)
                        .on_hover_text("Запись")
                        .clicked()
                    {
                        self.start_recording();
                    }
                }
            }
            if icon_button(
                ui,
                "settings_btn",
                IconKind::Gear,
                self.show_settings,
                C_ICON,
            )
            .on_hover_text("Настройки")
            .clicked()
            {
                self.show_settings = !self.show_settings;
                if self.show_settings {
                    self.refresh_mics();
                }
            }
            if icon_button(
                ui,
                "tray_btn",
                IconKind::TrayDown,
                false,
                Color32::from_rgb(200, 200, 210),
            )
            .on_hover_text("Свернуть в трей")
            .clicked()
            {
                let context = ui.ctx().clone();
                self.hide_window(&context);
            }
            if icon_button(
                ui,
                "close_btn",
                IconKind::Close,
                false,
                Color32::from_rgb(200, 200, 210),
            )
            .on_hover_text("Закрыть приложение")
            .clicked()
            {
                let context = ui.ctx().clone();
                self.request_exit(&context);
            }
        });
        ui.add_space(10.0);
        self.draw_wave(ui);
        self.draw_error_plaquette(ui);
        self.draw_copied_badge(ui);
        if self.update_version.is_some() {
            ui.add_space(8.0);
            let downloading = self.update_downloading;
            let label = if downloading {
                "Скачиваю обновление...".to_string()
            } else {
                format!(
                    "Обновить до v{}",
                    self.update_version.as_deref().unwrap_or("")
                )
            };
            ui.horizontal(|ui| {
                if update_action_button(
                    ui,
                    &label,
                    "update_badge",
                    true,
                    downloading,
                    self.update_progress,
                )
                .clicked()
                {
                    self.start_download();
                }
            });
            if downloading {
                ui.ctx().request_repaint();
            }
        }
        if self.show_settings {
            self.draw_settings(ui);
        }
    }

    fn draw_copied_badge(&mut self, ui: &mut egui::Ui) {
        let Some(at) = self.done_at else {
            return;
        };
        let elapsed = at.elapsed().as_secs_f32();
        if elapsed >= 2.3 {
            return;
        }
        let visible = elapsed < 1.75;
        let fade =
            ui.ctx()
                .animate_bool_with_time(egui::Id::unique("copied_badge_fade"), visible, 0.25);
        if fade <= 0.01 {
            return;
        }
        let label = if self.config.auto_insert {
            "Скопировано и вставлено"
        } else {
            "Скопировано"
        };
        let area = ui.max_rect();
        let width = text_width(ui, label, 11.0) + 34.0;
        let base_rect = Rect::from_min_size(
            egui::pos2(area.right() - width - 2.0, area.top() + 42.0),
            Vec2::new(width, 20.0),
        );
        let rect = base_rect.translate(Vec2::new((1.0 - fade) * 6.0, (1.0 - fade) * 2.0));
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(10, 40, 32, (190.0 * fade) as u8),
        );
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(10),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(52, 224, 170, (200.0 * fade) as u8),
            ),
            egui::epaint::StrokeKind::Inside,
        );
        let check_color = Color32::from_rgba_unmultiplied(52, 224, 170, (255.0 * fade) as u8);
        let cy = rect.center().y;
        let left = rect.left() + 7.0;
        let points = [
            egui::pos2(left, cy + 0.5),
            egui::pos2(left + 3.5, cy + 3.5),
            egui::pos2(left + 8.0, cy - 3.0),
        ];
        painter.line_segment([points[0], points[1]], Stroke::new(1.6, check_color));
        painter.line_segment([points[1], points[2]], Stroke::new(1.6, check_color));
        painter.text(
            egui::pos2(rect.left() + 19.0, cy),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            Color32::from_rgba_unmultiplied(110, 243, 205, (255.0 * fade) as u8),
        );
    }

    fn draw_error_plaquette(&mut self, ui: &mut egui::Ui) {
        let Status::Error(error) = &self.status else {
            return;
        };
        let error = error.clone();
        ui.add_space(6.0);
        let width = ui.available_width();
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 22))
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(239, 68, 68, 65),
            ))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width((width - 16.0).max(10.0));
                ui.set_max_width((width - 16.0).max(10.0));
                ui.add(
                    egui::Label::new(
                        RichText::new(error.as_str())
                            .size(11.5)
                            .color(Color32::from_rgb(252, 165, 165)),
                    )
                    .wrap(),
                );
            });
    }

    fn draw_dot(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 32.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let (color, radius) = match &self.status {
            Status::Recording => (
                C_RED,
                5.0 + (time * 4.0).sin() * 0.7 + self.current_level * 2.0,
            ),
            Status::Busy(_) => (C_BLUE, 5.0),
            Status::Done => (C_GREEN, 5.0),
            Status::Error(_) => (C_RED, 5.0),
            Status::Idle => (C_DOT_IDLE, 5.0),
        };
        let painter = ui.painter();
        match &self.status {
            Status::Recording => {
                let lvl = self.current_level;
                let ring_radius = 8.5 + lvl * 4.5 + (time * 3.5).sin() * (0.8 + lvl);
                let alpha =
                    (95.0 + lvl * 120.0 + 25.0 * (time * 3.5).sin()).clamp(30.0, 225.0) as u8;
                painter.circle_stroke(
                    rect.center(),
                    ring_radius,
                    Stroke::new(1.3, Color32::from_rgba_unmultiplied(244, 63, 94, alpha)),
                );
            }
            Status::Busy(_) => {
                let ring_radius = 9.0 + 1.5 * (time * 2.4).sin();
                let alpha = (90.0 + 60.0 * (time * 2.4).sin()).clamp(20.0, 160.0) as u8;
                painter.circle_stroke(
                    rect.center(),
                    ring_radius,
                    Stroke::new(1.3, Color32::from_rgba_unmultiplied(139, 110, 255, alpha)),
                );
            }
            _ => {}
        }
        painter.circle_filled(rect.center(), radius, color);
        if matches!(self.status, Status::Recording) {
            painter.circle_filled(
                rect.center(),
                2.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 230),
            );
        }
    }

    fn draw_wave_classic(&mut self, ui: &mut egui::Ui) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.clamp(0.001, 0.033);
        let bars = 36usize;
        let spacing = rect.width() / bars as f32;
        let bar_width = (spacing * 0.42).max(2.0);
        let center_y = rect.center().y;
        let painter = ui.painter().clone();
        painter.line_segment(
            [
                egui::pos2(rect.left(), center_y),
                egui::pos2(rect.right(), center_y),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(18)),
        );
        for index in 0..bars {
            let edge_pos = (index as f32 - 17.5) / 17.5;
            let target = match &self.status {
                Status::Recording => {
                    let lvl = self.current_level;
                    let edge = edge_pos.abs();
                    let voice = lvl * (0.30 + 0.60 * (1.0 - edge));
                    let phase = 0.07 * (time * 3.1 - index as f32 * 0.6).sin() * edge;
                    let idle =
                        0.05 * (1.0 - lvl) * (0.5 + 0.5 * (time * 1.8 + index as f32 * 0.45).sin());
                    (voice + phase + idle).clamp(0.02, 1.0)
                }
                Status::Busy(_) => {
                    0.30 + 0.30 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin())
                }
                _ => {
                    0.10 + 0.05 * (time * 1.5 + index as f32 * 0.55).sin()
                        + 0.02 * (time * 2.3 - index as f32).sin()
                }
            };
            let envelope = 0.45 + 0.55 * (1.0 - edge_pos * edge_pos);
            let target = (target * envelope).clamp(0.03, 1.0);
            let stiffness = 90.0 + edge_pos.abs() * 90.0;
            let damping = 2.0 * (0.45 + 0.35 * edge_pos.abs()) * stiffness.sqrt();
            if matches!(self.status, Status::Recording) {
                let k = if target > self.wave_levels[index] {
                    0.35
                } else {
                    0.14
                };
                self.wave_levels[index] += (target - self.wave_levels[index]) * k;
            } else {
                let force =
                    (target - self.wave_levels[index]) * stiffness - self.wave_vel[index] * damping;
                self.wave_vel[index] += force * dt;
                self.wave_levels[index] += self.wave_vel[index] * dt;
            }
            if self.wave_levels[index] < 0.0 {
                self.wave_levels[index] = 0.0;
                self.wave_vel[index] = self.wave_vel[index].max(0.0);
            }
            if self.wave_levels[index] > 1.0 {
                self.wave_levels[index] = 1.0;
                self.wave_vel[index] = self.wave_vel[index].min(0.0);
            }
            let level = self.wave_levels[index].clamp(0.03, 1.0);
            let height = (3.0 + level * 30.0).min(rect.height());
            let x = rect.left() + spacing * index as f32 + (spacing - bar_width) / 2.0;
            let center_factor = 1.0 - edge_pos.abs() * 0.45;
            let color = match &self.status {
                Status::Recording => lerp_color(
                    Color32::from_rgb(190, 60, 70),
                    Color32::from_rgb(255, 176, 84),
                    center_factor,
                ),
                Status::Busy(_) => {
                    let shimmer =
                        0.55 + 0.45 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin());
                    scaled_alpha(
                        lerp_color(
                            Color32::from_rgb(70, 60, 190),
                            Color32::from_rgb(80, 190, 235),
                            center_factor,
                        ),
                        shimmer,
                    )
                }
                Status::Done => lerp_color(
                    Color32::from_rgb(24, 120, 96),
                    Color32::from_rgb(80, 220, 180),
                    center_factor,
                ),
                _ => scaled_alpha(
                    lerp_color(
                        Color32::from_rgb(95, 115, 170),
                        Color32::from_rgb(165, 185, 235),
                        center_factor,
                    ),
                    0.45,
                ),
            };
            let glow_alpha = ((color.a() as f32) * (0.11 + 0.09 * level)).clamp(18.0, 30.0) as u8;
            let glow_color =
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), glow_alpha);
            let glow_height = (height + 8.0).min(rect.height());
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x - 2.0, center_y - glow_height / 2.0),
                    egui::pos2(x + bar_width + 2.0, center_y + glow_height / 2.0),
                ),
                CornerRadius::same(4),
                glow_color,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x, center_y - height / 2.0),
                    egui::pos2(x + bar_width, center_y + height / 2.0),
                ),
                CornerRadius::same(2),
                color,
            );
        }
    }
    fn draw_wave(&mut self, ui: &mut egui::Ui) {
        if theme_for_id(&self.config.theme).id == "classic" {
            self.draw_wave_classic(ui);
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.clamp(0.001, 0.033);
        let bars = 32usize;
        let spacing = rect.width() / bars as f32;
        let bar_width = (spacing * 0.42).max(2.0);
        let center_y = rect.center().y;
        let painter = ui.painter().clone();
        painter.line_segment(
            [
                egui::pos2(rect.left(), center_y),
                egui::pos2(rect.right(), center_y),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(18)),
        );
        for index in 0..bars {
            let edge_pos = (index as f32 - 15.5) / 15.5;
            let target = match &self.status {
                Status::Recording => {
                    let lvl = self.current_level;
                    let edge = edge_pos.abs();
                    let voice = lvl * (0.30 + 0.60 * (1.0 - edge));
                    let phase = 0.07 * (time * 3.1 - index as f32 * 0.6).sin() * edge;
                    let idle =
                        0.05 * (1.0 - lvl) * (0.5 + 0.5 * (time * 1.8 + index as f32 * 0.45).sin());
                    (voice + phase + idle).clamp(0.02, 1.0)
                }
                Status::Busy(_) => {
                    0.30 + 0.30 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin())
                }
                _ => {
                    0.10 + 0.05 * (time * 1.5 + index as f32 * 0.55).sin()
                        + 0.02 * (time * 2.3 - index as f32).sin()
                }
            };
            let envelope = 0.45 + 0.55 * (1.0 - edge_pos * edge_pos);
            let target = (target * envelope).clamp(0.03, 1.0);
            let stiffness = 90.0 + edge_pos.abs() * 90.0;
            let damping = 2.0 * (0.45 + 0.35 * edge_pos.abs()) * stiffness.sqrt();
            if matches!(self.status, Status::Recording) {
                let k = if target > self.wave_levels[index] {
                    0.35
                } else {
                    0.14
                };
                self.wave_levels[index] += (target - self.wave_levels[index]) * k;
            } else {
                let force =
                    (target - self.wave_levels[index]) * stiffness - self.wave_vel[index] * damping;
                self.wave_vel[index] += force * dt;
                self.wave_levels[index] += self.wave_vel[index] * dt;
            }
            if self.wave_levels[index] < 0.0 {
                self.wave_levels[index] = 0.0;
                self.wave_vel[index] = self.wave_vel[index].max(0.0);
            }
            if self.wave_levels[index] > 1.0 {
                self.wave_levels[index] = 1.0;
                self.wave_vel[index] = self.wave_vel[index].min(0.0);
            }
            let level = self.wave_levels[index].clamp(0.03, 1.0);
            let height = (3.0 + level * 30.0).min(rect.height());
            let x = rect.left() + spacing * index as f32 + (spacing - bar_width) / 2.0;
            let center_factor = 1.0 - edge_pos.abs() * 0.45;
            let anim_pair = lerp_color(self.anim_secondary, self.anim_eq, center_factor);
            let color = match &self.status {
                Status::Recording => lerp_color(
                    anim_pair,
                    lerp_color(
                        Color32::from_rgb(190, 60, 70),
                        Color32::from_rgb(255, 176, 84),
                        center_factor,
                    ),
                    0.55,
                ),
                Status::Busy(_) => {
                    let sweep = (time * 0.45).rem_euclid(1.0);
                    let sweep_dist = (index as f32 / 31.0 - sweep).abs();
                    let sweep_boost = 1.0 + 0.9 * (-(sweep_dist * sweep_dist) / 0.004).exp();
                    let shimmer =
                        0.45 + 0.35 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin());
                    scaled_alpha(anim_pair, (shimmer * sweep_boost).clamp(0.0, 1.0))
                }
                Status::Done => anim_pair,
                _ => scaled_alpha(anim_pair, 0.45),
            };
            let glow_alpha = ((color.a() as f32) * (0.11 + 0.09 * level)).clamp(18.0, 30.0) as u8;
            let glow_color =
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), glow_alpha);
            let glow_height = (height + 8.0).min(rect.height());
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x - 2.0, center_y - glow_height / 2.0),
                    egui::pos2(x + bar_width + 2.0, center_y + glow_height / 2.0),
                ),
                CornerRadius::same(4),
                glow_color,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(x, center_y - height / 2.0),
                    egui::pos2(x + bar_width, center_y + height / 2.0),
                ),
                CornerRadius::same(2),
                color,
            );
        }
    }
    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        let (sep_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [sep_rect.left_center(), sep_rect.right_center()],
            Stroke::new(1.0, Color32::from_white_alpha(15)),
        );
        ui.add_space(8.0);
        segmented_control(ui, &mut self.settings_tab);
        ui.add_space(10.0);
        let mut changed = false;
        let content_w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            egui::ScrollArea::vertical().max_width(content_w).max_height((ui.available_height() - 50.0).max(120.0)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.set_width(content_w);
                ui.set_max_width(content_w);
        match self.settings_tab {
            0 => {
                section_card(ui, |ui| {
                    changed |= glass_input(ui, "Базовый URL", &mut self.config.whisper_base_url, "https://api.groq.com/openai/v1", false, None, &mut self.field_ids[0], "whisper_url");
                    ui.add_space(6.0);
                    changed |= glass_input(ui, "API-ключ", &mut self.config.whisper_api_key, "ключ от сервиса речи", true, Some(&mut self.show_whisper_key), &mut self.field_ids[1], "whisper_eye");
                    ui.add_space(6.0);
                    changed |= glass_input(ui, "Модель", &mut self.config.whisper_model, "whisper-large-v3-turbo", false, None, &mut self.field_ids[2], "whisper_model");
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (i, model) in ["whisper-large-v3-turbo", "whisper-large-v3", "whisper-base"].iter().enumerate() {
                            if chip_button(ui, model, self.config.whisper_model == *model, ["whisper_chip_0", "whisper_chip_1", "whisper_chip_2"][i]).clicked() {
                                self.config.whisper_model = model.to_string();
                                changed = true;
                            }
                        }
                    });
                });
            }
            1 => {
                section_card(ui, |ui| {
                    changed |= toggle_row(ui, "Постобработка", &mut self.config.llm_enabled, "llm_toggle");
                    ui.add_space(6.0);
                    changed |= glass_input(ui, "Базовый URL", &mut self.config.llm_base_url, "https://api.groq.com/openai/v1", false, None, &mut self.field_ids[3], "llm_url");
                    ui.add_space(6.0);
                    changed |= glass_input(ui, "API-ключ", &mut self.config.llm_api_key, "пустой — ключ Whisper", true, Some(&mut self.show_llm_key), &mut self.field_ids[4], "llm_eye");
                    ui.add_space(6.0);
                    changed |= glass_input(ui, "Модель", &mut self.config.llm_model, "llama-3.3-70b-versatile", false, None, &mut self.field_ids[5], "llm_model");
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (i, model) in ["llama-3.3-70b-versatile", "llama-3.1-8b-instant", "openai/gpt-oss-120b"].iter().enumerate() {
                            if chip_button(ui, model, self.config.llm_model == *model, ["llm_chip_0", "llm_chip_1", "llm_chip_2"][i]).clicked() {
                                self.config.llm_model = model.to_string();
                                changed = true;
                            }
                        }
                    });
                });
            }
            _ => {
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
                                    changed = true;
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        changed |= toggle_row(ui, "Автовставка", &mut self.config.auto_insert, "insert_toggle");
                        ui.add_space(6.0);
                        changed |= toggle_row(ui, "В трей при закрытии окна", &mut self.config.close_to_tray, "close_tray_toggle");
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        row_label(ui, "Микрофон");
                        ui.add_space(6.0);
                        let mut mic_sel = self.mic_devices.iter().position(|name| name == &self.config.mic_device).map(|i| i + 1).unwrap_or(0);
                        let selected: &str = if mic_sel == 0 { "Системный" } else { &self.mic_devices[mic_sel - 1] };
                        egui::ComboBox::from_id_salt("mic_combo").selected_text(selected).width(ui.available_width().max(80.0)).truncate().show_ui(ui, |ui| {
                            ui.selectable_value(&mut mic_sel, 0, "Системный (по умолчанию)");
                            for (i, name) in self.mic_devices.iter().enumerate() {
                                ui.selectable_value(&mut mic_sel, i + 1, short_name(name));
                            }
                        });
                        if mic_sel != self.mic_devices.iter().position(|name| name == &self.config.mic_device).map(|i| i + 1).unwrap_or(0) {
                            self.config.mic_device = if mic_sel == 0 { String::new() } else { self.mic_devices[mic_sel - 1].clone() };
                            changed = true;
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
                            for (i, spec) in ["Alt+V", "Alt+Space", "Ctrl+Alt+V", "Ctrl+Space"].iter().enumerate() {
                                if chip_button(ui, spec, self.config.hotkey == *spec, ["hotkey_chip_0", "hotkey_chip_1", "hotkey_chip_2", "hotkey_chip_3"][i]).clicked() { picked = Some(spec); }
                            }
                        });
                    });
                    if let Some(spec) = picked {
                        if spec != self.config.hotkey {
                            if self.watcher.as_ref().map(|watcher| watcher.is_current(spec)).unwrap_or(false) {
                                self.config.hotkey = spec.to_string();
                                self.hotkey_error.clear();
                                changed = true;
                            } else {
                                let result = match self.watcher.as_mut() { Some(watcher) => watcher.set(spec), None => Err("Горячая клавиша недоступна".to_string()) };
                                match result {
                                    Ok(()) => { self.config.hotkey = spec.to_string(); self.hotkey_error.clear(); changed = true; }
                                    Err(error) => { self.hotkey_error = error; }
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
                            for (label, mode, hover, salt) in [("Переключатель", RecordMode::Toggle, "Нажал — запись, ещё раз — стоп", "mode_toggle"), ("Удерживание", RecordMode::PushToTalk, "Держите клавишу, отпустили — распознать", "mode_ptt")] {
                                if chip_button(ui, label, self.config.mode == mode, salt).on_hover_text(hover).clicked() { self.config.mode = mode; changed = true; }
                            }
                        });
                    });
                    if !self.hotkey_error.is_empty() {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(self.hotkey_error.as_str()).size(12.0).color(Color32::from_rgb(248, 113, 113))).truncate());
                    }
                    if !self.tray_error.is_empty() {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(format!("Трей: {}", self.tray_error)).size(12.0).color(Color32::from_rgb(248, 180, 113))).truncate());
                    }
                });
                ui.add_space(10.0);
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new("Сеть").size(11.0).strong().color(C_FAINT));
                        if matches!(self.config.proxy_mode, ProxyMode::Builtin) {
                            let tunnel = crate::ssh_tunnel::global_tunnel();
                            let state = tunnel.state();
                            let (dot_color, status_text) = match &state {
                                crate::ssh_tunnel::TunnelState::Stopped => (Color32::from_gray(130), "Не подключён".to_string()),
                                crate::ssh_tunnel::TunnelState::Starting => (Color32::from_rgb(248, 180, 113), "Подключается…".to_string()),
                                crate::ssh_tunnel::TunnelState::Connected { port } => (C_GREEN, format!("Подключено · 127.0.0.1:{port}")),
                                crate::ssh_tunnel::TunnelState::Reconnecting { attempt } => (Color32::from_rgb(248, 180, 113), format!("Переподключение · попытка {attempt}")),
                                crate::ssh_tunnel::TunnelState::Failed { message, detail: _ } => (C_RED, format!("Ошибка: {message}")),
                            };
                            let mut text = status_text;
                            if matches!(state, crate::ssh_tunnel::TunnelState::Connected { .. }) && self.config.ssh.show_exit_ip && !self.exit_ip.is_empty() {
                                text = format!("{text} · {}", self.exit_ip);
                            }
                            let text_w = text_width(ui, &text, 12.0);
                            let avail = ui.available_width();
                            if avail > text_w + 16.0 {
                                ui.add_space(avail - text_w - 16.0);
                            }
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 4.0, dot_color);
                            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(Color32::from_gray(205))).truncate());
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (label, mode, salt) in [("Выключен", ProxyMode::Off, "proxy_mode_off"), ("Внешний", ProxyMode::External, "proxy_mode_ext"), ("Встроенный SSH", ProxyMode::Builtin, "proxy_mode_builtin")] {
                            if chip_button(ui, label, self.config.proxy_mode == mode, salt).clicked() {
                                self.config.proxy_mode = mode;
                                changed = true;
                                if mode != ProxyMode::Builtin { crate::ssh_tunnel::global_tunnel().stop(); }
                            }
                        }
                    });
                    ui.add_space(8.0);
                    match self.config.proxy_mode {
                        ProxyMode::Off => {
                            ui.label(RichText::new("Прямое подключение без прокси").size(12.0).color(Color32::from_gray(165)));
                        }
                        ProxyMode::External => {
                            changed |= glass_input(ui, "Прокси", &mut self.config.proxy, "socks5://127.0.0.1:1080 или http://127.0.0.1:8080", false, None, &mut self.field_ids[6], "proxy_field");
                        }
                        ProxyMode::Builtin => {
                            let tunnel = crate::ssh_tunnel::global_tunnel();
                            let state = tunnel.state();
                            if let crate::ssh_tunnel::TunnelState::Failed { detail, .. } = &state {
                                if !detail.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(detail.as_str()).font(FontId::monospace(10.5)).color(Color32::from_gray(165)));
                                }
                            }
                            ui.add_space(6.0);
                            let valid = !self.config.ssh.host.trim().is_empty() && !self.config.ssh.user.trim().is_empty() && !self.config.ssh.host.chars().any(|ch| ch.is_whitespace()) && !self.config.ssh.user.chars().any(|ch| ch.is_whitespace());
                            let connected = matches!(state, crate::ssh_tunnel::TunnelState::Connected { .. });
                            let busy = matches!(state, crate::ssh_tunnel::TunnelState::Starting | crate::ssh_tunnel::TunnelState::Reconnecting { .. });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if text_button_enabled(ui, "Подключить", "ssh_connect", valid && !busy && !connected).clicked() {
                                    let _ = tunnel.start(&self.config.ssh);
                                }
                                if text_button_enabled(ui, "Отключить", "ssh_disconnect", connected || busy).clicked() {
                                    tunnel.stop();
                                    self.exit_ip.clear();
                                }
                                if text_button_enabled(ui, "Проверить", "ssh_check", connected && self.probe_rx.is_none()).clicked() {
                                    self.spawn_exit_ip_check();
                                }
                            });
                            ui.add_space(6.0);
                            changed |= glass_input(ui, "Хост", &mut self.config.ssh.host, "vps.example.com или IP", false, None, &mut self.field_ids[8], "ssh_host");
                            ui.add_space(6.0);
                            changed |= glass_input(ui, "Пользователь", &mut self.config.ssh.user, "имя пользователя на сервере", false, None, &mut self.field_ids[9], "ssh_user");
                            ui.add_space(6.0);
                            changed |= glass_input(ui, "Порт SSH", &mut self.ssh_port_text, "22", false, None, &mut self.field_ids[10], "ssh_port");
                            ui.add_space(6.0);
                            changed |= glass_input(ui, "Ключ", &mut self.config.ssh.identity_file, "Пусто — все ключи из ~/.ssh", false, None, &mut self.field_ids[11], "ssh_identity");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                row_label(ui, "Локальный порт");
                                ui.add_space(6.0);
                                let mut auto_local = self.config.ssh.local_port == 0;
                                if glass_toggle(ui, &mut auto_local, "ssh_local_auto") {
                                    if auto_local {
                                        self.config.ssh.local_port = 0;
                                    } else {
                                        self.config.ssh.local_port = 1080;
                                        self.local_port_text = "1080".to_string();
                                    }
                                    changed = true;
                                }
                                ui.label(RichText::new("Авто").size(12.0).color(Color32::from_gray(175)));
                            });
                            if self.config.ssh.local_port != 0 {
                                ui.add_space(6.0);
                                changed |= glass_input(ui, "Порт", &mut self.local_port_text, "1024-65535", false, None, &mut self.field_ids[12], "ssh_local_port");
                            }
                            if let Ok(value) = self.ssh_port_text.trim().parse::<u16>() {
                                if value != self.config.ssh.ssh_port {
                                    self.config.ssh.ssh_port = value;
                                    changed = true;
                                }
                            }
                            if self.config.ssh.local_port != 0 {
                                if let Ok(value) = self.local_port_text.trim().parse::<u16>() {
                                    if (1024..=65535).contains(&value) && value != self.config.ssh.local_port {
                                        self.config.ssh.local_port = value;
                                        changed = true;
                                    }
                                }
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if text_button(ui, "Сгенерировать ключ", "ssh_gen_key").clicked() {
                                    self.generate_key();
                                    changed = true;
                                }
                            });
                            if !self.generated_pubkey.is_empty() {
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(RichText::new(self.generated_pubkey.as_str()).font(FontId::monospace(10.5)).color(Color32::from_gray(180))).truncate());
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if text_button(ui, "Копировать", "ssh_pub_copy").clicked() {
                                        let _ = platform::copy(self.generated_pubkey.as_str());
                                    }
                                    ui.label(RichText::new("Добавьте эту строку на сервер в ~/.ssh/authorized_keys").size(11.5).color(Color32::from_gray(165)));
                                });
                            }
                            if !valid {
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(RichText::new("Заполните хост и пользователя").size(11.5).color(Color32::from_rgb(248, 113, 113))).truncate());
                            }
                            if !self.ssh_notice.is_empty() {
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(RichText::new(self.ssh_notice.as_str()).size(11.5).color(Color32::from_rgb(248, 113, 113))).truncate());
                            }
                            ui.add_space(6.0);
                            egui::CollapsingHeader::new("Расширенные").default_open(false).show(ui, |ui| {
                                ui.add_space(4.0);
                                changed |= toggle_row(ui, "Автоподключение", &mut self.config.ssh.auto_connect, "ssh_auto_connect");
                                ui.add_space(6.0);
                                changed |= toggle_row(ui, "Переподключать", &mut self.config.ssh.reconnect, "ssh_reconnect");
                                ui.add_space(6.0);
                                changed |= toggle_row(ui, "Внешний IP", &mut self.config.ssh.show_exit_ip, "ssh_show_ip");
                                if std::env::var("CASTHYAST_SSH_VERBOSE").as_deref() == Ok("1") {
                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Лог ssh:").size(11.5).strong().color(Color32::from_gray(140)));
                                    for line in tunnel.recent_log() {
                                        ui.add(egui::Label::new(RichText::new(line).font(FontId::monospace(10.0)).color(Color32::from_gray(165))).truncate());
                                    }
                                }
                            });
                        }
                    }
                });
                ui.add_space(10.0);
                section_card(ui, |ui| {
                    section_caption(ui, "Обновления");
                    changed |= glass_input(ui, "Репозиторий", &mut self.config.github_repo, "username/repo", false, None, &mut self.field_ids[7], "github_repo_field");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(LABEL_W + 6.0);
                        let downloading = self.update_downloading;
                        let checking = self.update_checking;
                        let label = if downloading {
                            "Скачиваю...".to_string()
                        } else if let Some(version) = &self.update_version {
                            format!("Обновить до v{version}")
                        } else if checking {
                            "Проверяю...".to_string()
                        } else {
                            "Проверить обновления".to_string()
                        };
                        let has_version = self.update_version.is_some();
                        let button = update_action_button(ui, &label, "update_check_btn", has_version || downloading, downloading, self.update_progress);
                        let kind = self.update_badge_kind;
                        let duration: f32 = if kind == 1 { 3.5 } else { 4.0 };
                        let elapsed = self.update_badge_at.map(|at| at.elapsed().as_secs_f32()).unwrap_or(f32::MAX);
                        let visible = kind != 0 && elapsed < (duration - 0.25).max(0.0);
                        let fade = ui.ctx().animate_bool_with_time(egui::Id::unique("update_badge_fade"), visible, 0.25);
                        let (slot, slot_response) = ui.allocate_exact_size(Vec2::new(112.0, 26.0), Sense::hover());
                        if fade > 0.01 && kind != 0 {
                            let badge_rect = slot.translate(Vec2::new((1.0 - fade) * 4.0, 0.0)).shrink((1.0 - fade) * 2.0);
                            let (badge_label, ok) = match kind {
                                1 => ("Актуально", true),
                                3 => ("Не найдено", false),
                                _ => ("Ошибка сети", false),
                            };
                            status_badge(ui.painter(), badge_rect, ok, badge_label, fade);
                            if kind != 1 {
                                let _ = slot_response.on_hover_text(self.update_badge_text.as_str());
                            }
                        } else if !checking && fade <= 0.01 {
                            ui.painter().text(
                                egui::pos2(slot.left() + 2.0, slot.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("v{}", env!("CARGO_PKG_VERSION")),
                                FontId::proportional(12.0),
                                Color32::from_gray(130),
                            );
                        }
                        if button.clicked() {
                            if has_version { self.start_download(); } else { self.spawn_update_check(); }
                        }
                        if downloading {
                            ui.ctx().request_repaint();
                        }
                    });
                });
            }
        }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let saved_recent = self
                .saved_at
                .map(|at| at.elapsed() < Duration::from_secs(2))
                .unwrap_or(false);
            if saved_recent {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                draw_icon(
                    ui.painter(),
                    rect,
                    IconKind::Check,
                    Color32::from_rgb(52, 199, 160),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Сохранено")
                        .size(12.0)
                        .color(Color32::from_rgb(120, 200, 175)),
                );
            } else {
                ui.label(
                    RichText::new(format!("CastHyast {}", env!("CARGO_PKG_VERSION")))
                        .size(11.0)
                        .color(Color32::from_gray(130)),
                );
            }
            if self.effective_proxy_active() {
                ui.add_space(6.0);
                proxy_badge(ui);
            }
            let btn_w = text_width(ui, "Сохранить и закрыть", 12.0) + 26.0;
            let available = ui.available_width();
            if available > btn_w {
                ui.add_space(available - btn_w);
            }
            if text_button(ui, "Сохранить и закрыть", "save_btn").clicked() {
                self.config.save();
                self.saved_at = Some(Instant::now());
                self.show_settings = false;
            }
            });
        });
        if changed {
            self.config.save();
            self.saved_at = Some(Instant::now());
        }
    }
}

impl eframe::App for CastApp {
    fn logic(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        if context.input(|input| input.viewport().close_requested()) {
            self.config.save();
            if !self.exit_requested && self.config.close_to_tray {
                context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window(context);
            }
        }
        self.poll_hotkey(context);
        if let Some(Err(error)) = self.recorder.poll_start() {
            if matches!(self.status, Status::Recording) {
                self.status = Status::Error(error);
                self.started_at = None;
            }
        }
        self.poll_events(context);
        self.poll_show(context);
        self.poll_instance_show(context);
        self.poll_tray(context);
        self.poll_updates(context);
        self.poll_tunnel();
        self.poll_probe();
        self.poll_keygen();
        if matches!(self.status, Status::Done) {
            if let Some(done_at) = self.done_at {
                if done_at.elapsed() > Duration::from_secs(3) {
                    self.status = Status::Idle;
                    self.done_at = None;
                }
            }
        }
        self.update_tray_icon();
        self.track_position(context, frame);
        if matches!(self.status, Status::Recording) && !self.hidden {
            context.request_repaint();
        }
        if self.hidden {
            context.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let ctrl_v = context.input(|input| {
            (input.modifiers.command || (input.modifiers.ctrl && !input.modifiers.alt))
                && input.key_pressed(egui::Key::V)
        });
        if ctrl_v {
            if let Some(focused) = context.memory(|memory| memory.focused()) {
                if let Some(index) = self
                    .field_ids
                    .iter()
                    .position(|slot| *slot == Some(focused))
                {
                    if let Some(text) = platform::get_trimmed() {
                        let field = match index {
                            0 => &mut self.config.whisper_base_url,
                            1 => &mut self.config.whisper_api_key,
                            2 => &mut self.config.whisper_model,
                            3 => &mut self.config.llm_base_url,
                            4 => &mut self.config.llm_api_key,
                            5 => &mut self.config.llm_model,
                            6 => &mut self.config.proxy,
                            7 => &mut self.config.github_repo,
                            8 => &mut self.config.ssh.host,
                            9 => &mut self.config.ssh.user,
                            10 => &mut self.ssh_port_text,
                            11 => &mut self.config.ssh.identity_file,
                            _ => &mut self.local_port_text,
                        };
                        *field = text;
                        let char_count = field.chars().count();
                        reset_text_state(&context, focused, char_count);
                        self.config.save();
                        self.saved_at = Some(Instant::now());
                    }
                }
            }
        }
        if context.input(|input| input.key_pressed(egui::Key::Escape)) {
            if matches!(self.status, Status::Recording) {
                self.cancel_recording();
            } else if self.show_settings {
                self.show_settings = false;
            }
        }
        let settings_target = if self.show_settings { 1.0 } else { 0.0 };
        let progress = context.animate_value_with_time(
            egui::Id::unique("settings_morph"),
            settings_target,
            0.28,
        );
        let update_target = if self.update_version.is_some() && !self.show_settings {
            34.0
        } else {
            0.0
        };
        let update_extra =
            context.animate_value_with_time(egui::Id::unique("update_extra"), update_target, 0.3);
        let error_target = if !self.show_settings {
            match &self.status {
                Status::Error(error) => {
                    let chars = error.chars().count() as f32;
                    let lines = (chars / 62.0).ceil().max(1.0);
                    22.0 + lines * 14.0
                }
                _ => 0.0,
            }
        } else {
            0.0
        };
        let error_extra =
            context.animate_value_with_time(egui::Id::unique("error_extra"), error_target, 0.3);
        let tab_target = match self.settings_tab {
            0 => 362.0,
            1 => 404.0,
            _ => 796.0,
        };
        let tab_h = context.animate_value_with_time(egui::Id::unique("tab_h"), tab_target, 0.25);
        let theme_def = theme_for_id(&self.config.theme);
        self.anim_primary = animate_color(
            &context,
            egui::Id::unique("anim_primary"),
            theme_def.primary,
        );
        self.anim_secondary = animate_color(
            &context,
            egui::Id::unique("anim_secondary"),
            theme_def.secondary,
        );
        self.anim_eq = animate_color(&context, egui::Id::unique("anim_eq"), theme_def.eq);
        let theme_animating = self.anim_primary != theme_def.primary
            || self.anim_secondary != theme_def.secondary
            || self.anim_eq != theme_def.eq;
        let size = Vec2::new(
            440.0 + 20.0 * progress,
            108.0
                + (tab_h - 108.0) * progress
                + update_extra * (1.0 - progress)
                + error_extra * (1.0 - progress),
        );
        if !self.positioned {
            if let Some(position) = self
                .saved_position(frame)
                .or_else(|| self.default_position(frame, size))
            {
                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
                self.expected_pos = Some(position);
            }
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            self.window_size = size;
            self.positioned = true;
        } else {
            let actual_size = frame.winit_window().and_then(|window| {
                let scale = window.scale_factor() as f32;
                if scale <= 0.0 {
                    return None;
                }
                let inner = window.inner_size();
                Some(Vec2::new(
                    inner.width as f32 / scale,
                    inner.height as f32 / scale,
                ))
            });
            let size_changed = (size - self.window_size).length() > 0.6;
            let size_desync = actual_size
                .map(|actual| (size - actual).length() > 2.0)
                .unwrap_or(false);
            if size_changed || size_desync {
                if size_changed {
                    if let Some(window) = frame.winit_window() {
                        if let Ok(outer) = window.outer_position() {
                            let outer_size = window.outer_size();
                            let scale = window.scale_factor() as f32;
                            if scale > 0.0 {
                                let position = egui::pos2(
                                    outer.x as f32 / scale,
                                    (outer.y as f32 + outer_size.height as f32) / scale - size.y,
                                );
                                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                                    position,
                                ));
                                self.expected_pos = Some(position);
                            }
                        }
                    }
                } else if let Some(expected) = self.expected_pos {
                    context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(expected));
                }
                context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                self.window_size = size;
            }
        }
        let animating = (progress - settings_target).abs() > 0.002
            || (update_extra - update_target).abs() > 0.5
            || theme_animating
            || (error_extra - error_target).abs() > 0.5;
        if animating {
            self.morph_quiet_until = Some(Instant::now() + Duration::from_millis(600));
        }
        let hovered = context.input(|input| input.pointer.interact_pos().is_some());
        let repaint_ms = if self.is_busy() || animating || hovered {
            16
        } else {
            33
        };
        if matches!(self.status, Status::Recording) {
            context.request_repaint();
        } else {
            context.request_repaint_after(Duration::from_millis(repaint_ms));
        }
        self.draw_background(ui);
        egui::Frame::NONE
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(CARD_R))
            .inner_margin(egui::Margin {
                left: 14,
                right: 14,
                top: 14,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.draw(ui);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.config.save();
        crate::ssh_tunnel::global_tunnel().shutdown();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn update_error_kind(error: &str) -> u8 {
    let lowered = error.to_lowercase();
    if lowered.contains("404")
        || lowered.contains("не найден")
        || lowered.contains("нет файла")
        || lowered.contains("репозитор")
        || lowered.contains("not found")
    {
        3
    } else {
        2
    }
}

fn blob_targets(status: &Status, level: f32) -> ([Color32; 3], [f32; 3]) {
    match status {
        Status::Recording => (
            [
                Color32::from_rgb(159, 24, 52),
                Color32::from_rgb(190, 110, 24),
                Color32::from_rgb(140, 30, 80),
            ],
            [0.5 + level * 1.05, 0.45 + level * 0.85, 0.45 + level * 0.6],
        ),
        Status::Busy(_) => (
            [
                Color32::from_rgb(92, 32, 180),
                Color32::from_rgb(32, 68, 190),
                Color32::from_rgb(16, 120, 150),
            ],
            [0.7, 0.65, 0.55],
        ),
        Status::Done => (
            [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.65, 0.55, 0.45],
        ),
        Status::Error(_) => (
            [
                Color32::from_rgb(120, 30, 40),
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.5, 0.4, 0.35],
        ),
        Status::Idle => (
            [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            [0.55, 0.5, 0.42],
        ),
    }
}

fn status_hash(status: &Status) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let tag: u8 = match status {
        Status::Idle => 0,
        Status::Recording => 1,
        Status::Busy(_) => 2,
        Status::Done => 3,
        Status::Error(_) => 4,
    };
    hash ^= tag as u64;
    hash = hash.wrapping_mul(0x100_0000_01b3);
    let text: &str = match status {
        Status::Busy(text) | Status::Error(text) => text.as_str(),
        _ => "",
    };
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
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

fn recording_hint(mode: RecordMode) -> &'static str {
    match mode {
        RecordMode::Toggle => "— ещё раз, чтобы остановить",
        RecordMode::PushToTalk => "— отпустите, чтобы остановить",
    }
}
