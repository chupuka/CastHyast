use crate::audio::Recorder;
use crate::config::{Config, RecordMode};
use crate::tray::{self, TrayAction};
use crate::{api, hotkey, inject};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2};
use global_hotkey::HotKeyState;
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

#[derive(Clone, Copy, PartialEq)]
enum PillStyle {
    Ghost,
    Primary,
    Danger,
}

pub struct CastApp {
    config: Config,
    watcher: Option<hotkey::Watcher>,
    hotkey_error: String,
    recorder: Recorder,
    runtime: tokio::runtime::Runtime,
    status: Status,
    show_settings: bool,
    started_at: Option<Instant>,
    done_at: Option<Instant>,
    last_text: String,
    notice: String,
    events: Option<tokio::sync::mpsc::Receiver<api::WorkerEvent>>,
    positioned: bool,
    window_size: Vec2,
    tray: Option<tray::Tray>,
    tray_error: String,
    tray_category: u8,
    hidden: bool,
    woke_for_recording: bool,
    show_rx: Option<mpsc::Receiver<()>>,
    noise: Option<TextureHandle>,
    wave_levels: Vec<f32>,
    current_level: f32,
    bg_phase: f32,
    frame_dt: f32,
    last_frame: Option<Instant>,
    blob_colors: [Color32; 3],
    blob_strength: [f32; 3],
    last_polled_pos: Option<Pos2>,
    expected_pos: Option<Pos2>,
    last_pos_save: Instant,
    morph_quiet_until: Instant,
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
        creation.egui_ctx.set_visuals(visuals);

        let config = Config::load();
        let (watcher, hotkey_error) = match hotkey::Watcher::new(&config.hotkey) {
            Ok(watcher) => (Some(watcher), String::new()),
            Err(error) => (None, error),
        };
        let (tray, tray_error) = match tray::Tray::new() {
            Ok(tray) => (Some(tray), String::new()),
            Err(error) => (None, error),
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Не удалось создать асинхронный рантайм");
        Self {
            config,
            watcher,
            hotkey_error,
            recorder: Recorder::new(),
            runtime,
            status: Status::Idle,
            show_settings: false,
            started_at: None,
            done_at: None,
            last_text: String::new(),
            notice: String::new(),
            events: None,
            positioned: false,
            window_size: Vec2::new(440.0, 132.0),
            tray,
            tray_error,
            tray_category: 0,
            hidden: false,
            woke_for_recording: false,
            show_rx: None,
            noise: Some(make_noise(&creation.egui_ctx)),
            wave_levels: vec![0.08; 24],
            current_level: 0.0,
            bg_phase: 0.0,
            frame_dt: 0.016,
            last_frame: None,
            blob_colors: [
                Color32::from_rgb(59, 47, 99),
                Color32::from_rgb(30, 78, 95),
                Color32::from_rgb(74, 37, 69),
            ],
            blob_strength: [0.55, 0.5, 0.42],
            last_polled_pos: None,
            expected_pos: None,
            last_pos_save: Instant::now(),
            morph_quiet_until: Instant::now(),
        }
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

    fn start_recording(&mut self) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        match self.recorder.start() {
            Ok(()) => {
                self.status = Status::Recording;
                self.started_at = Some(Instant::now());
                self.done_at = None;
                self.notice.clear();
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
        match self.recorder.finish_wav() {
            Ok(wav) => {
                self.status = Status::Busy("Распознаю...".to_string());
                let (sender, receiver) = tokio::sync::mpsc::channel(16);
                self.events = Some(receiver);
                let config = self.config.clone();
                self.runtime.spawn(async move {
                    api::run(config, wav, sender).await;
                });
            }
            Err(error) => {
                self.status = Status::Error(error);
            }
        }
    }

    fn cancel_recording(&mut self) {
        self.recorder.discard();
        self.started_at = None;
        self.status = Status::Idle;
    }

    fn poll_hotkey(&mut self, context: &egui::Context) {
        let state = match self.watcher.as_ref() {
            Some(watcher) => watcher.poll(),
            None => None,
        };
        let Some(state) = state else {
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
        let mut received = Vec::new();
        if let Some(receiver) = self.events.as_mut() {
            loop {
                match receiver.try_recv() {
                    Ok(event) => received.push(event),
                    Err(_) => break,
                }
            }
        }
        for event in received {
            match event {
                api::WorkerEvent::Stage(stage) => {
                    self.status = Status::Busy(stage);
                }
                api::WorkerEvent::Done(text) => {
                    self.last_text = text.clone();
                    self.status = Status::Done;
                    self.done_at = Some(Instant::now());
                    self.events = None;
                    if self.show_settings {
                        self.notice = match inject::copy(&text) {
                            Ok(()) => "Скопировано в буфер обмена".to_string(),
                            Err(error) => error,
                        };
                    } else if self.woke_for_recording {
                        self.woke_for_recording = false;
                        match inject::copy(&text) {
                            Ok(()) => {
                                self.hide_window(context);
                                let auto_insert = self.config.auto_insert;
                                let (sender, receiver) = mpsc::channel::<()>();
                                self.show_rx = Some(receiver);
                                std::thread::spawn(move || {
                                    std::thread::sleep(Duration::from_millis(180));
                                    if auto_insert {
                                        let _ = inject::paste_only();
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
                        let result = inject::copy_and_paste(&text, self.config.auto_insert);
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
                }
            }
        }
    }

    fn poll_show(&mut self, context: &egui::Context) {
        let ready = self
            .show_rx
            .as_ref()
            .map(|receiver| receiver.try_recv().is_ok())
            .unwrap_or(false);
        if ready {
            self.show_rx = None;
            self.show_window(context);
        }
    }

    fn poll_tray(&mut self, context: &egui::Context) {
        let action = self.tray.as_ref().and_then(|tray| tray.poll());
        match action {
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
            }
            Some(TrayAction::Quit) => {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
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

    fn track_position(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        let Ok(position) = window.outer_position() else {
            return;
        };
        let scale = window.scale_factor() as f32;
        if scale <= 0.0 {
            return;
        }
        let logical = egui::pos2(position.x as f32 / scale, position.y as f32 / scale);
        let Some(previous) = self.last_polled_pos else {
            self.last_polled_pos = Some(logical);
            return;
        };
        self.last_polled_pos = Some(logical);
        if (logical - previous).length() < 1.5 {
            return;
        }
        if Instant::now() < self.morph_quiet_until {
            return;
        }
        if let Some(expected) = self.expected_pos {
            if (logical - expected).length() < 3.0 {
                return;
            }
        }
        if self.last_pos_save.elapsed() >= Duration::from_millis(400) {
            self.config.window_x = Some(logical.x);
            self.config.window_y = Some(logical.y);
            self.config.save();
            self.expected_pos = Some(logical);
            self.last_pos_save = Instant::now();
        }
    }

    fn saved_position(&self, frame: &eframe::Frame) -> Option<Pos2> {
        let x = self.config.window_x?;
        let y = self.config.window_y?;
        let window = frame.winit_window()?;
        let monitor = window.current_monitor()?;
        let scale = window.scale_factor() as f32;
        if scale <= 0.0 {
            return None;
        }
        let monitor_position = monitor.position();
        let monitor_size = monitor.size();
        let mon_x = monitor_position.x as f32 / scale;
        let mon_y = monitor_position.y as f32 / scale;
        let mon_w = monitor_size.width as f32 / scale;
        let mon_h = monitor_size.height as f32 / scale;
        if x >= mon_x - 100.0 && x <= mon_x + mon_w - 60.0 && y >= mon_y - 40.0 && y <= mon_y + mon_h - 60.0 {
            Some(egui::pos2(x, y))
        } else {
            None
        }
    }

    fn default_position(&self, frame: &eframe::Frame, size: Vec2) -> Option<Pos2> {
        let window = frame.winit_window()?;
        let monitor = window.current_monitor()?;
        let scale = window.scale_factor() as f32;
        if scale <= 0.0 {
            return None;
        }
        let monitor_position = monitor.position();
        let monitor_size = monitor.size();
        Some(egui::pos2(
            monitor_position.x as f32 / scale
                + (monitor_size.width as f32 / scale - size.x) / 2.0,
            monitor_position.y as f32 / scale
                + monitor_size.height as f32 / scale
                - size.y
                - 64.0,
        ))
    }

    fn is_busy(&self) -> bool {
        matches!(self.status, Status::Recording | Status::Busy(_))
    }

    fn status_title(&self) -> String {
        match &self.status {
            Status::Idle => "Готов к записи".to_string(),
            Status::Recording => "Слушаю...".to_string(),
            Status::Busy(stage) => stage.clone(),
            Status::Done => "Готово".to_string(),
            Status::Error(_) => "Ошибка".to_string(),
        }
    }

    fn status_subtitle(&self) -> String {
        match &self.status {
            Status::Idle => format!("{} — голосовой ввод", self.config.hotkey),
            Status::Recording => {
                let elapsed = self
                    .started_at
                    .map(|started| format_elapsed(started.elapsed()))
                    .unwrap_or_else(|| "00:00".to_string());
                match self.config.mode {
                    RecordMode::Toggle => format!("{elapsed} — ещё раз, чтобы остановить"),
                    RecordMode::PushToTalk => format!("{elapsed} — отпустите, чтобы остановить"),
                }
            }
            Status::Busy(_) => "Не закрывайте активное окно".to_string(),
            Status::Done => {
                if self.notice.is_empty() {
                    "Текст готов".to_string()
                } else {
                    self.notice.clone()
                }
            }
            Status::Error(error) => {
                let short: String = error.chars().take(90).collect();
                if error.chars().count() > 90 {
                    format!("{short}…")
                } else {
                    short
                }
            }
        }
    }

    fn draw_background(&mut self, ui: &mut egui::Ui) {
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

        let levels = self.recorder.levels_snapshot();
        let level_target = if matches!(self.status, Status::Recording) && !levels.is_empty() {
            let tail = &levels[levels.len().saturating_sub(6)..];
            let avg = tail.iter().sum::<f32>() / tail.len() as f32;
            (avg * 1.7).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let level_k = 1.0 - (-dt * 9.0).exp();
        self.current_level += (level_target - self.current_level) * level_k;

        let (target_colors, target_strength) = blob_targets(&self.status, self.current_level);
        let color_k = 1.0 - (-dt * 3.0).exp();
        for index in 0..3 {
            self.blob_colors[index] = lerp_color(self.blob_colors[index], target_colors[index], color_k);
            self.blob_strength[index] += (target_strength[index] - self.blob_strength[index]) * color_k;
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
            (
                center,
                width * 0.72,
                Color32::from_rgb(16, 185, 129),
                flash,
            ),
        ];

        let step = if rect.area() > 250_000.0 { 12.0 } else { 6.0 };
        let mut xs = Vec::new();
        let mut x = rect.left();
        while x < rect.right() {
            xs.push(x);
            x += step;
        }
        xs.push(rect.right());
        let mut ys = Vec::new();
        let mut y = rect.top();
        while y < rect.bottom() {
            ys.push(y);
            y += step;
        }
        ys.push(rect.bottom());

        let mut vertices = Vec::with_capacity(xs.len() * ys.len());
        for &py in &ys {
            for &px in &xs {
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
                    let falloff = (-3.0 * d2).exp() * strength;
                    r += color.r() as f32 * falloff;
                    g += color.g() as f32 * falloff;
                    b += color.b() as f32 * falloff;
                }
                let mask = rounded_mask(point, rect, 16.0);
                vertices.push(egui::epaint::Vertex {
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
        let mut indices = Vec::with_capacity(xs.len() * ys.len() * 6);
        let cols = xs.len();
        for row in 0..ys.len() - 1 {
            for col in 0..cols - 1 {
                let a = (row * cols + col) as u32;
                let b = (row * cols + col + 1) as u32;
                let c = ((row + 1) * cols + col) as u32;
                let d = ((row + 1) * cols + col + 1) as u32;
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        let mesh = egui::epaint::Mesh {
            indices,
            vertices,
            texture_id: egui::TextureId::default(),
        };
        let painter = ui.painter().clone();
        painter.add(mesh);

        if let Some(noise) = &self.noise {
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
                    .image(noise.id(), rect, uv, Color32::WHITE);
            }
        }

        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(16),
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
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let background_drag = ui.interact(ui.max_rect(), egui::Id::unique("card_drag"), Sense::drag());
        if background_drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.horizontal(|ui| {
            self.draw_dot(ui);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(self.status_title())
                        .size(15.0)
                        .strong()
                        .color(Color32::from_rgb(237, 237, 237)),
                );
                ui.label(
                    RichText::new(self.status_subtitle())
                        .size(12.0)
                        .color(Color32::from_rgb(165, 165, 175)),
                );
            });
            ui.add_space(8.0);
            let label = if self.show_settings {
                "Скрыть"
            } else {
                "Настройки"
            };
            if pill_button(ui, label, PillStyle::Ghost, "settings_btn")
                .on_hover_text("Настройки")
                .clicked()
            {
                self.show_settings = !self.show_settings;
            }
            if pill_button(ui, "×", PillStyle::Ghost, "close_btn")
                .on_hover_text("Свернуть в трей")
                .clicked()
            {
                let context = ui.ctx().clone();
                self.hide_window(&context);
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            self.draw_wave(ui);
            ui.add_space(12.0);
            match self.status.clone() {
                Status::Idle | Status::Done => {
                    if pill_button(ui, "Запись", PillStyle::Primary, "record_btn").clicked() {
                        self.start_recording();
                    }
                }
                Status::Recording => {
                    if pill_button(ui, "Отмена", PillStyle::Ghost, "cancel_btn").clicked() {
                        self.cancel_recording();
                    }
                    ui.add_space(6.0);
                    if pill_button(ui, "Стоп", PillStyle::Danger, "stop_btn").clicked() {
                        self.stop_recording();
                    }
                }
                Status::Busy(_) => {
                    ui.spinner();
                }
                Status::Error(_) => {
                    if pill_button(ui, "Настройки", PillStyle::Ghost, "retry_btn").clicked() {
                        self.show_settings = true;
                    }
                }
            }
        });
        if matches!(self.status, Status::Done) && !self.last_text.is_empty() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(self.last_text.clone())
                    .size(12.5)
                    .color(Color32::from_rgb(205, 205, 205)),
            );
        }
        if self.show_settings {
            self.draw_settings(ui);
        }
    }

    fn draw_dot(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
        let time = ui.ctx().input(|input| input.time) as f32;
        let (color, radius) = match &self.status {
            Status::Recording => (Color32::from_rgb(244, 63, 94), 8.0 + (time * 4.0).sin() * 1.0),
            Status::Busy(_) => (Color32::from_rgb(139, 110, 255), 8.5),
            Status::Done => (Color32::from_rgb(16, 185, 129), 9.0),
            Status::Error(_) => (Color32::from_rgb(244, 63, 94), 9.0),
            Status::Idle => (Color32::from_rgb(120, 130, 160), 8.0),
        };
        let painter = ui.painter();
        match &self.status {
            Status::Recording => {
                let ring_radius = 11.0 + 2.5 * (time * 3.5).sin();
                let alpha = (130.0 + 90.0 * (time * 3.5).sin()).clamp(30.0, 220.0) as u8;
                painter.circle_stroke(
                    rect.center(),
                    ring_radius,
                    Stroke::new(
                        1.5,
                        Color32::from_rgba_unmultiplied(244, 63, 94, alpha),
                    ),
                );
            }
            Status::Busy(_) => {
                let ring_radius = 11.0 + 1.5 * (time * 2.4).sin();
                let alpha = (90.0 + 60.0 * (time * 2.4).sin()).clamp(20.0, 160.0) as u8;
                painter.circle_stroke(
                    rect.center(),
                    ring_radius,
                    Stroke::new(
                        1.5,
                        Color32::from_rgba_unmultiplied(139, 110, 255, alpha),
                    ),
                );
            }
            _ => {}
        }
        painter.circle_filled(rect.center(), radius, color);
        if matches!(self.status, Status::Recording) {
            painter.circle_filled(
                rect.center(),
                3.5,
                Color32::from_rgba_unmultiplied(255, 255, 255, 230),
            );
        }
    }

    fn draw_wave(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(170.0, 34.0), egui::Sense::hover());
        let levels = self.recorder.levels_snapshot();
        let time = ui.ctx().input(|input| input.time) as f32;
        let dt = self.frame_dt.max(0.001);
        let smooth_k = 1.0 - (-dt * 14.0).exp();
        let bars = 24usize;
        let spacing = rect.width() / bars as f32;
        let bar_width = (spacing * 0.44).max(2.0);
        let center_y = rect.center().y;
        let painter = ui.painter().clone();
        for index in 0..bars {
            let target = match &self.status {
                Status::Recording => {
                    let base = if levels.is_empty() {
                        0.22 + 0.15 * (time * 3.0 + index as f32 * 0.6).sin().abs()
                    } else {
                        let position = ((index as f32 / 23.0) * (levels.len() - 1) as f32).round() as usize;
                        (levels[position.min(levels.len() - 1)] * 1.9).clamp(0.0, 1.0)
                    };
                    base + 0.03 * (time * 9.0 + index as f32).sin()
                }
                Status::Busy(_) => {
                    0.30 + 0.30 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin())
                }
                _ => 0.10 + 0.05 * (time * 1.5 + index as f32 * 0.55).sin() + 0.02 * (time * 2.3 - index as f32).sin(),
            };
            let target = target.clamp(0.03, 1.0);
            self.wave_levels[index] += (target - self.wave_levels[index]) * smooth_k;
            let level = self.wave_levels[index].clamp(0.03, 1.0);
            let height = (3.0 + level * 27.0).min(rect.height());
            let x = rect.left() + spacing * index as f32 + (spacing - bar_width) / 2.0;
            let center_factor = 1.0 - ((index as f32 - 11.5) / 11.5).abs() * 0.45;
            let color = match &self.status {
                Status::Recording => lerp_color(
                    Color32::from_rgb(190, 60, 70),
                    Color32::from_rgb(255, 176, 84),
                    center_factor,
                ),
                Status::Busy(_) => {
                    let shimmer = 0.55 + 0.45 * (0.5 + 0.5 * (time * 5.5 - index as f32 * 0.75).sin());
                    let base = lerp_color(
                        Color32::from_rgb(70, 60, 190),
                        Color32::from_rgb(80, 190, 235),
                        center_factor,
                    );
                    scaled_alpha(base, shimmer)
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
        ui.separator();
        ui.label(
            RichText::new("Настройки")
                .size(15.0)
                .strong()
                .color(Color32::from_rgb(237, 237, 237)),
        );
        ui.add_space(4.0);
        let mut changed = false;
        egui::ScrollArea::vertical()
            .max_height(452.0)
            .show(ui, |ui| {
                ui.label(section_text("Речь — Whisper"));
                changed |= text_field(
                    ui,
                    "Базовый URL",
                    &mut self.config.whisper_base_url,
                    "https://api.groq.com/openai/v1",
                    false,
                );
                changed |= text_field(
                    ui,
                    "API-ключ",
                    &mut self.config.whisper_api_key,
                    "ключ от сервиса речи",
                    true,
                );
                changed |= text_field(
                    ui,
                    "Модель",
                    &mut self.config.whisper_model,
                    "whisper-large-v3-turbo",
                    false,
                );
                ui.label(caption_text("Пресеты модели"));
                ui.horizontal(|ui| {
                    for model in ["whisper-large-v3-turbo", "whisper-large-v3", "whisper-base"] {
                        if ui
                            .selectable_label(self.config.whisper_model == model, model)
                            .clicked()
                        {
                            self.config.whisper_model = model.to_string();
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(section_text("Редактор текста — LLM"));
                changed |= ui
                    .checkbox(&mut self.config.llm_enabled, "Умная постобработка голосового ввода")
                    .changed();
                changed |= text_field(
                    ui,
                    "Базовый URL",
                    &mut self.config.llm_base_url,
                    "https://api.groq.com/openai/v1",
                    false,
                );
                changed |= text_field(
                    ui,
                    "API-ключ",
                    &mut self.config.llm_api_key,
                    "пустой — ключ Whisper",
                    true,
                );
                changed |= text_field(
                    ui,
                    "Модель",
                    &mut self.config.llm_model,
                    "llama-3.3-70b-versatile",
                    false,
                );
                ui.label(caption_text("Пресеты модели редактора"));
                ui.horizontal(|ui| {
                    for model in [
                        "llama-3.3-70b-versatile",
                        "llama-3.1-8b-instant",
                        "openai/gpt-oss-120b",
                    ] {
                        if ui
                            .selectable_label(self.config.llm_model == model, model)
                            .clicked()
                        {
                            self.config.llm_model = model.to_string();
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(section_text("Сеть и горячая клавиша"));
                changed |= text_field(
                    ui,
                    "Прокси (необязательно)",
                    &mut self.config.proxy,
                    "socks5://127.0.0.1:1080 или http://127.0.0.1:8080",
                    false,
                );
                ui.label(caption_text("Горячая клавиша"));
                let mut hotkey_choice = self.config.hotkey.clone();
                ui.horizontal(|ui| {
                    for spec in ["Alt+V", "Alt+Space", "Ctrl+Alt+V", "Ctrl+Space"] {
                        if ui
                            .selectable_label(hotkey_choice == spec, spec)
                            .clicked()
                        {
                            hotkey_choice = spec.to_string();
                        }
                    }
                });
                if hotkey_choice != self.config.hotkey {
                    let result = match self.watcher.as_mut() {
                        Some(watcher) => watcher.set(&hotkey_choice),
                        None => Err("Горячая клавиша недоступна".to_string()),
                    };
                    match result {
                        Ok(()) => {
                            self.config.hotkey = hotkey_choice;
                            self.hotkey_error.clear();
                            changed = true;
                        }
                        Err(error) => {
                            self.hotkey_error = error;
                        }
                    }
                }
                ui.label(caption_text("Режим записи"));
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            self.config.mode == RecordMode::Toggle,
                            "Переключатель",
                        )
                        .on_hover_text("Нажал — запись, ещё раз — стоп")
                        .clicked()
                    {
                        self.config.mode = RecordMode::Toggle;
                        changed = true;
                    }
                    if ui
                        .selectable_label(
                            self.config.mode == RecordMode::PushToTalk,
                            "Удерживание",
                        )
                        .on_hover_text("Держите клавишу, отпустили — распознать")
                        .clicked()
                    {
                        self.config.mode = RecordMode::PushToTalk;
                        changed = true;
                    }
                });
                changed |= ui
                    .checkbox(&mut self.config.auto_insert, "Автовставка Ctrl+V в активное окно")
                    .changed();
                if !self.hotkey_error.is_empty() {
                    ui.label(
                        RichText::new(self.hotkey_error.clone())
                            .size(12.0)
                            .color(Color32::from_rgb(248, 113, 113)),
                    );
                }
                if !self.tray_error.is_empty() {
                    ui.label(
                        RichText::new(format!("Трей: {}", self.tray_error))
                            .size(12.0)
                            .color(Color32::from_rgb(248, 180, 113)),
                    );
                }
                ui.label(
                    RichText::new("Настройки сохраняются в config.json рядом с программой.")
                        .size(11.0)
                        .color(Color32::from_rgb(130, 130, 140)),
                );
            });
        if pill_button(ui, "Готово", PillStyle::Primary, "done_btn").clicked() {
            self.show_settings = false;
        }
        if changed {
            self.config.save();
        }
    }
}

impl eframe::App for CastApp {
    fn logic(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_hotkey(context);
        self.poll_events(context);
        self.poll_show(context);
        self.poll_tray(context);
        if matches!(self.status, Status::Done) {
            if let Some(done_at) = self.done_at {
                if done_at.elapsed() > Duration::from_secs(3) {
                    self.status = Status::Idle;
                    self.done_at = None;
                }
            }
        }
        self.update_tray_icon();
        self.track_position(frame);
        if self.hidden {
            context.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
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
        let done_target = if matches!(self.status, Status::Done)
            && !self.last_text.is_empty()
            && !self.show_settings
        {
            ((self.last_text.chars().count() / 52 + 1).min(5) * 17) as f32
        } else {
            0.0
        };
        let done_extra =
            context.animate_value_with_time(egui::Id::unique("done_extra"), done_target, 0.3);
        let width = 440.0 + (460.0 - 440.0) * progress;
        let height = 132.0 + (660.0 - 132.0) * progress + done_extra * (1.0 - progress);
        let size = Vec2::new(width, height);
        if !self.positioned {
            let position = self
                .saved_position(frame)
                .or_else(|| self.default_position(frame, size));
            if let Some(position) = position {
                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
                self.expected_pos = Some(position);
            }
            context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            self.window_size = size;
            self.positioned = true;
        } else {
            let actual_size = if let Some(window) = frame.winit_window() {
                let scale = window.scale_factor() as f32;
                if scale > 0.0 {
                    let inner = window.inner_size();
                    Some(Vec2::new(
                        inner.width as f32 / scale,
                        inner.height as f32 / scale,
                    ))
                } else {
                    None
                }
            } else {
                None
            };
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
                                let current_x = outer.x as f32 / scale;
                                let current_bottom =
                                    (outer.y as f32 + outer_size.height as f32) / scale;
                                let position = egui::pos2(current_x, current_bottom - size.y);
                                context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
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
            || (done_extra - done_target).abs() > 0.5;
        if animating {
            self.morph_quiet_until = Instant::now() + Duration::from_millis(600);
        }
        let hovered = context.input(|input| input.pointer.interact_pos().is_some());
        let done_flash = matches!(self.status, Status::Done)
            && self
                .done_at
                .map(|at| at.elapsed() < Duration::from_secs(2))
                .unwrap_or(false);
        let repaint_ms = if self.is_busy() || animating || hovered {
            16
        } else if done_flash {
            33
        } else {
            50
        };
        context.request_repaint_after(Duration::from_millis(repaint_ms));
        self.draw_background(ui);
        let card = egui::Frame::NONE
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(16))
            .inner_margin(14);
        card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.draw(ui);
        });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn pill_button(
    ui: &mut egui::Ui,
    label: &str,
    style: PillStyle,
    salt: &str,
) -> egui::Response {
    let context = ui.ctx().clone();
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let width = galley.size().x + 22.0;
    let height = 26.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let id = ui.scope_id().with(salt);
    let hover_t = context.animate_bool_with_time(id.with("hover"), response.hovered(), 0.18);
    let press_t =
        context.animate_bool_with_time(id.with("press"), response.is_pointer_button_down_on(), 0.08);
    let shifted = rect.translate(Vec2::new(0.0, press_t));
    let (fill, text_color, glow_color) = match style {
        PillStyle::Ghost => (
            lerp_color(
                Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                Color32::from_rgba_unmultiplied(255, 255, 255, 38),
                hover_t,
            ),
            Color32::from_rgb(222, 222, 228),
            Color32::from_rgba_unmultiplied(255, 255, 255, 110),
        ),
        PillStyle::Primary => (
            lerp_color(
                Color32::from_rgb(230, 230, 230),
                Color32::WHITE,
                hover_t,
            ),
            Color32::from_rgb(18, 18, 20),
            Color32::from_rgba_unmultiplied(170, 185, 255, 160),
        ),
        PillStyle::Danger => (
            lerp_color(
                Color32::from_rgb(198, 38, 52),
                Color32::from_rgb(240, 68, 84),
                hover_t,
            ),
            Color32::WHITE,
            Color32::from_rgba_unmultiplied(255, 100, 110, 160),
        ),
    };
    let painter = ui.painter().clone();
    if hover_t > 0.01 {
        painter.rect_stroke(
            shifted.expand(2.0),
            CornerRadius::same(15),
            Stroke::new(1.0, scaled_alpha(glow_color, hover_t)),
            egui::epaint::StrokeKind::Inside,
        );
    }
    painter.rect_filled(shifted, CornerRadius::same(13), fill);
    painter.rect_stroke(
        shifted.shrink(0.5),
        CornerRadius::same(13),
        Stroke::new(1.0, Color32::from_white_alpha(26)),
        egui::epaint::StrokeKind::Inside,
    );
    painter.text(
        shifted.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn blob_targets(status: &Status, level: f32) -> ([Color32; 3], [f32; 3]) {
    match status {
        Status::Recording => (
            [
                Color32::from_rgb(159, 24, 52),
                Color32::from_rgb(190, 110, 24),
                Color32::from_rgb(140, 30, 80),
            ],
            [0.55 + level * 0.85, 0.5 + level * 0.7, 0.5 + level * 0.5],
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

fn make_noise(context: &egui::Context) -> TextureHandle {
    let mut pixels = Vec::with_capacity(128 * 128 * 4);
    let mut state: u32 = 0x2545_F491;
    for _ in 0..128 * 128 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let value = if state % 100 < 55 { 235 } else { 16 };
        let alpha = (6 + (state >> 8) % 5) as u8;
        pixels.extend_from_slice(&[value, value, value, alpha]);
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([128, 128], &pixels);
    context.load_texture(
        "noise",
        image,
        egui::TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            minification: egui::TextureFilter::Nearest,
            wrap_mode: egui::TextureWrapMode::Repeat,
            mipmap_mode: None,
        },
    )
}

fn rounded_mask(point: Pos2, rect: Rect, radius: f32) -> f32 {
    let center = rect.center();
    let half = rect.size() * 0.5 - Vec2::splat(radius);
    let dx = (point.x - center.x).abs() - half.x;
    let dy = (point.y - center.y).abs() - half.y;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    let outside = (ox * ox + oy * oy).sqrt();
    let inside = dx.max(dy).min(0.0);
    let signed_distance = outside + inside - radius;
    ((-signed_distance) / 3.0).clamp(0.0, 1.0)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}

fn scaled_alpha(color: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * factor.clamp(0.0, 1.0)) as u8,
    )
}

fn text_field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
) -> bool {
    ui.label(caption_text(label));
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(402.0)
            .hint_text(hint.to_string())
            .password(password),
    )
    .changed()
}

fn caption_text(text: &str) -> RichText {
    RichText::new(text)
        .size(12.0)
        .color(Color32::from_rgb(165, 165, 175))
}

fn section_text(text: &str) -> RichText {
    RichText::new(text)
        .size(13.0)
        .strong()
        .color(Color32::from_rgb(215, 215, 220))
}

fn format_elapsed(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
