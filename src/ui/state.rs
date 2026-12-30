use crate::api;
use crate::audio::{list_input_devices, Recorder};
use crate::config::{AppConfig, ProxyMode};
use crate::ui::backgrounds::Backgrounds;
use crate::ui::spring::Spring;
use crate::ui::theme::{theme_for_id, CARD_MARGIN};
use crate::ui::Status;
use crate::updater::UpdateEvent;
use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub struct CastApp {
    pub(crate) config: AppConfig,
    pub(crate) watcher: Option<crate::hotkey::Watcher>,
    pub(crate) hotkey_error: String,
    pub(crate) recorder: Recorder,
    pub(crate) runtime: tokio::runtime::Runtime,
    pub(crate) status: Status,
    pub(crate) show_settings: bool,
    pub(crate) started_at: Option<Instant>,
    pub(crate) done_at: Option<Instant>,
    pub(crate) events: Option<tokio::sync::mpsc::Receiver<api::WorkerEvent>>,
    pub(crate) last_pcm: Option<(Vec<i16>, u32)>,
    pub(crate) last_pcm_cloud: bool,
    pub(crate) recording_session: Option<crate::session::RecordingSession>,
    pub(crate) refine_stage: bool,
    pub(crate) insert_outcome: crate::session::InsertOutcome,
    pub(crate) paste_rx: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    pub(crate) error_revealed: bool,
    pub(crate) event_tx: Option<tokio::sync::mpsc::Sender<crate::api::WorkerEvent>>,
    pub(crate) cloud_abort: Option<tokio::task::AbortHandle>,
    pub(crate) mic_tester: crate::mic_test::MicTester,
    pub(crate) positioned: bool,
    pub(crate) window_size: Vec2,
    pub(crate) tray: Option<crate::tray::Tray>,
    pub(crate) tray_error: String,
    pub(crate) tray_category: u8,
    pub(crate) hidden: bool,
    pub(crate) exit_requested: bool,
    pub(crate) instance_rx: Option<mpsc::Receiver<()>>,
    pub(crate) backgrounds: Backgrounds,
    pub(crate) anim_primary: Color32,
    pub(crate) anim_secondary: Color32,
    pub(crate) anim_eq: Color32,
    pub(crate) wave_levels: [f32; 36],
    pub(crate) wave_vel: [f32; 36],
    pub(crate) wave_peaks: [f32; 36],
    pub(crate) done_glow_at: Option<Instant>,
    pub(crate) error_shake_at: Option<Instant>,
    pub(crate) wave_shock_at: Option<Instant>,
    pub(crate) last_recognized_text: String,
    pub(crate) shock_started_at: Option<Instant>,
    pub(crate) shimmer_started_at: Option<Instant>,
    pub(crate) current_level: f32,
    pub(crate) frame_dt: f32,
    pub(crate) last_frame: Option<Instant>,
    pub(crate) last_polled_pos: Option<Pos2>,
    pub(crate) expected_pos: Option<Pos2>,
    pub(crate) pending_pos: Option<Pos2>,
    pub(crate) pending_pos_at: Option<Instant>,
    pub(crate) pos_dragging: bool,
    pub(crate) pos_release_pending: bool,
    pub(crate) drag_anchor: Option<Pos2>,
    pub(crate) drag_last_pos: Option<Pos2>,
    pub(crate) drag_last_at: Option<Instant>,
    pub(crate) drag_velocity: Vec2,
    pub(crate) drag_overstretched: bool,
    pub(crate) morph_quiet_until: Option<Instant>,
    pub(crate) expand_up: bool,
    pub(crate) base_rect: Rect,
    pub(crate) collapsed_height: f32,
    pub(crate) base_ready: bool,
    pub(crate) settings_morph_active: bool,
    pub(crate) settings_progress: f32,
    pub(crate) synced_rect: Option<Rect>,
    pub(crate) settings_tab: u8,
    pub(crate) show_whisper_key: bool,
    pub(crate) show_llm_key: bool,
    pub(crate) saved_at: Option<Instant>,
    pub(crate) update_rx: Option<tokio::sync::mpsc::Receiver<UpdateEvent>>,
    pub(crate) update_version: Option<String>,
    pub(crate) update_url: Option<String>,
    pub(crate) update_sha256: Option<String>,
    pub(crate) update_size: u64,
    pub(crate) update_badge_kind: u8,
    pub(crate) update_badge_at: Option<Instant>,
    pub(crate) update_badge_text: String,
    pub(crate) update_progress: f32,
    pub(crate) update_checking: bool,
    pub(crate) update_downloading: bool,
    pub(crate) status_hash: u64,
    pub(crate) scratch: String,
    pub(crate) field_ids: [Option<egui::Id>; 15],
    pub(crate) mic_devices: Vec<String>,
    pub(crate) last_mic_refresh: Option<Instant>,
    pub(crate) exit_ip: String,
    pub(crate) ssh_notice: String,
    pub(crate) generated_pubkey: String,
    pub(crate) probe_rx: Option<tokio::sync::mpsc::Receiver<Result<String, String>>>,
    pub(crate) keygen_rx: Option<mpsc::Receiver<(Result<String, String>, std::path::PathBuf)>>,
    pub(crate) tunnel_was_connected: bool,
    pub(crate) ssh_port_text: String,
    pub(crate) local_port_text: String,
    pub(crate) card_impulse: Spring,
    pub(crate) housekeeper: crate::perf::MemoryHousekeeper,
    pub(crate) contour_cache: crate::ui::contour_cache::ContourCache,
    pub(crate) asr_manager: Arc<crate::asr::ModelManager>,
    pub(crate) stream_handle: Option<crate::asr::StreamHandle>,
    pub(crate) stream_text: String,
    pub(crate) local_busy_since: Option<Instant>,
    pub(crate) measured_card_height: f32,
    pub(crate) pause_tracker: crate::asr::pause::PauseTracker,
    pub(crate) voice_dust: crate::ui::voice_dust::VoiceDust,
    pub(crate) stage_fx: crate::ui::stage_fx::StageFx,
    pub(crate) history: Vec<String>,
    pub(crate) history_open: bool,
    pub(crate) history_panel_h: f32,
    pub(crate) autosave_at: Option<Instant>,
    pub(crate) hotkey_capturing: bool,
}

impl CastApp {
    pub fn new(creation: &eframe::CreationContext<'_>) -> Self {
        crate::perf::register_wake_context(&creation.egui_ctx);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = Color32::TRANSPARENT;
        visuals.extreme_bg_color = Color32::TRANSPARENT;
        visuals.override_text_color = Some(Color32::from_rgb(237, 237, 237));
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        visuals.selection.bg_fill = Color32::from_white_alpha(45);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_white_alpha(80));
        creation.egui_ctx.set_visuals(visuals);
        let mut config = AppConfig::load();
        if !matches!(config.theme.as_str(), "horizon" | "arc" | "glow") {
            config.theme = "horizon".to_string();
        }
        let (watcher, hotkey_error) = match crate::hotkey::Watcher::new(&config.hotkey) {
            Ok(watcher) => (Some(watcher), String::new()),
            Err(error) => (None, error),
        };
        let (tray, tray_error) = match crate::tray::Tray::new() {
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
        let asr_handle = runtime.handle().clone();
        let mut app = Self {
            config,
            watcher,
            hotkey_error,
            recorder: Recorder::new(),
            runtime,
            asr_manager: Arc::new(crate::asr::ModelManager::new(asr_handle)),
            stream_handle: None,
            stream_text: String::new(),
            local_busy_since: None,
            measured_card_height: 280.0,
            pause_tracker: crate::asr::pause::PauseTracker::default(),
            voice_dust: crate::ui::voice_dust::VoiceDust::default(),
            stage_fx: crate::ui::stage_fx::StageFx::default(),
            history: Vec::new(),
            history_open: false,
            history_panel_h: 0.0,
            autosave_at: None,
            hotkey_capturing: false,
            status: Status::Idle,
            show_settings: false,
            started_at: None,
            done_at: None,
            events: None,
            last_pcm: None,
            last_pcm_cloud: false,
            recording_session: None,
            refine_stage: false,
            insert_outcome: crate::session::InsertOutcome::Copied,
            paste_rx: None,
            error_revealed: false,
            event_tx: None,
            cloud_abort: None,
            mic_tester: crate::mic_test::MicTester::default(),
            positioned: false,
            window_size: Vec2::new(345.0 + CARD_MARGIN * 2.0, 81.0 + CARD_MARGIN * 2.0),
            tray,
            tray_error,
            tray_category: 0,
            hidden: false,
            exit_requested: false,
            instance_rx: crate::take_show_receiver(),
            backgrounds: Backgrounds::new(&creation.egui_ctx, creation.gl.clone()),
            anim_primary: initial_theme.primary,
            anim_secondary: initial_theme.secondary,
            anim_eq: initial_theme.eq,
            wave_levels: [0.08; 36],
            wave_vel: [0.0; 36],
            wave_peaks: [0.0; 36],
            done_glow_at: None,
            error_shake_at: None,
            wave_shock_at: None,
            last_recognized_text: String::new(),
            shock_started_at: None,
            shimmer_started_at: None,
            current_level: 0.0,
            frame_dt: 0.016,
            last_frame: None,
            last_polled_pos: None,
            expected_pos: None,
            pending_pos: None,
            pending_pos_at: None,
            pos_dragging: false,
            pos_release_pending: false,
            drag_anchor: None,
            drag_last_pos: None,
            drag_last_at: None,
            drag_velocity: Vec2::ZERO,
            drag_overstretched: false,
            morph_quiet_until: None,
            expand_up: false,
            base_rect: Rect::from_min_size(Pos2::ZERO, Vec2::ZERO),
            collapsed_height: 81.0 + CARD_MARGIN * 2.0,
            base_ready: false,
            settings_morph_active: false,
            settings_progress: 0.0,
            synced_rect: None,
            settings_tab: 0,
            show_whisper_key: false,
            show_llm_key: false,
            saved_at: None,
            update_rx: None,
            update_version: None,
            update_url: None,
            update_sha256: None,
            update_size: 0,
            update_badge_kind: 0,
            update_badge_at: None,
            update_badge_text: String::new(),
            update_progress: 0.0,
            update_checking: false,
            update_downloading: false,
            status_hash: 0,
            scratch: String::new(),
            field_ids: [None; 15],
            mic_devices: list_input_devices(),
            last_mic_refresh: None,
            exit_ip: String::new(),
            ssh_notice: String::new(),
            generated_pubkey: String::new(),
            probe_rx: None,
            keygen_rx: None,
            tunnel_was_connected: false,
            ssh_port_text,
            local_port_text,
            card_impulse: Spring::new(0.0),
            housekeeper: crate::perf::MemoryHousekeeper::new(),
            contour_cache: crate::ui::contour_cache::ContourCache::new(),
        };
        if app.config.asr_mode == crate::config::AsrMode::LocalTinyAsr {
            app.asr_manager.spawn_preload();
        }
        if app.config.proxy_mode == ProxyMode::Builtin && app.config.ssh.auto_connect {
            let _ = crate::net::global_tunnel().start(&app.config.ssh);
        }
        app.spawn_update_check();
        app
    }

    pub(crate) fn capture_expand_anchor(&mut self, context: &egui::Context) {
        let current = context
            .input(|input| input.viewport().outer_rect)
            .map(|rect| rect.min)
            .or(self.expected_pos)
            .or(self.last_polled_pos);
        let Some(current) = current else { return };
        let monitor_h = context
            .input(|input| input.viewport().monitor_size)
            .map(|monitor| monitor.y)
            .unwrap_or(768.0);
        let width = if self.window_size.x.is_finite() && self.window_size.x > 0.0 {
            self.window_size.x
        } else {
            345.0 + CARD_MARGIN * 2.0
        };
        let current_h = if self.window_size.y.is_finite() && self.window_size.y > 0.0 {
            self.window_size.y
        } else {
            81.0 + CARD_MARGIN * 2.0
        };
        let preserve = self.base_ready && (self.show_settings || self.settings_morph_active);
        let collapsed_raw = if preserve {
            self.collapsed_height
        } else {
            current_h
        };
        let collapsed_h = if collapsed_raw.is_finite() && collapsed_raw > 0.0 {
            collapsed_raw
        } else {
            81.0 + CARD_MARGIN * 2.0
        };
        let top = if preserve && self.expand_up {
            current.y + current_h - collapsed_h
        } else {
            current.y
        };
        self.base_rect =
            Rect::from_min_size(egui::pos2(current.x, top), Vec2::new(width, collapsed_h));
        self.collapsed_height = collapsed_h;
        self.expand_up = if preserve {
            self.expand_up
        } else {
            current.y + collapsed_h * 0.5 > monitor_h * 0.5
        };
        self.base_ready = true;
        self.synced_rect = None;
        self.backgrounds.motion.suspend_snap(current);
    }

    pub(crate) fn show_window(&mut self, context: &egui::Context) {
        if self.hidden {
            context.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.hidden = false;
            context.request_repaint();
        }
    }

    pub(crate) fn hide_window(&mut self, context: &egui::Context) {
        if !self.hidden {
            if self.autosave_at.take().is_some() {
                self.config.save();
            }
            context.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
            context.request_repaint();
        }
    }

    pub(crate) fn request_exit(&mut self, context: &egui::Context) {
        self.exit_requested = true;
        self.config.save();
        context.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub(crate) fn poll_instance_show(&mut self, context: &egui::Context) {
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

    pub(crate) fn refresh_mics(&mut self) {
        if self
            .last_mic_refresh
            .map(|at| at.elapsed() < Duration::from_millis(750))
            .unwrap_or(false)
        {
            return;
        }
        self.last_mic_refresh = Some(Instant::now());
        self.mic_devices = list_input_devices();
    }

    pub(crate) fn track_position(&mut self, context: &egui::Context, frame: &eframe::Frame) {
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
        let actual = frame
            .winit_window()
            .and_then(|window| {
                let position = window.outer_position().ok()?;
                let scale = window.scale_factor() as f32;
                if scale <= 0.0 {
                    return None;
                }
                Some(egui::pos2(
                    position.x as f32 / scale,
                    position.y as f32 / scale,
                ))
            })
            .unwrap_or(current);
        let dt = context.input(|input| input.stable_dt.clamp(0.001, 0.05));
        let suppress_snap = self.show_settings || self.settings_morph_active;
        self.backgrounds
            .motion
            .update(current, self.pos_dragging, dt, suppress_snap);
        if self.pos_dragging {
            self.base_ready = false;
            self.synced_rect = None;
            self.pending_pos = None;
            self.pending_pos_at = None;
        }
        let release_now = self.pos_release_pending;
        self.step_window_snap(context, current);
        let changed = self
            .last_polled_pos
            .map(|previous| (current - previous).length() > 0.5)
            .unwrap_or(false);
        self.last_polled_pos = Some(current);
        if self.pos_dragging || (release_now && !self.backgrounds.motion.is_snapping()) {
            self.expected_pos = Some(actual);
            self.last_polled_pos = Some(actual);
            self.pending_pos = None;
            self.pending_pos_at = None;
        } else if changed {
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

    pub(crate) fn monitor(frame: &eframe::Frame) -> Option<(f32, f32, f32, f32)> {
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

    pub(crate) fn saved_position(&self, frame: &eframe::Frame) -> Option<Pos2> {
        let (x, y) = (self.config.window_x?, self.config.window_y?);
        let (mx, my, mw, mh) = Self::monitor(frame)?;
        if x >= mx - 100.0 && x <= mx + mw - 60.0 && y >= my - 40.0 && y <= my + mh - 60.0 {
            Some(egui::pos2(x, y))
        } else {
            None
        }
    }

    pub(crate) fn default_position(&self, frame: &eframe::Frame, size: Vec2) -> Option<Pos2> {
        let (mx, my, mw, mh) = Self::monitor(frame)?;
        Some(egui::pos2(
            mx + (mw - size.x) / 2.0,
            my + mh - size.y - 64.0,
        ))
    }
}
