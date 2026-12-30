use crate::api;
use crate::asr::postprocess;
use crate::audio::build_wav_blocking;
use crate::config::RecordMode;
use crate::session::{InsertOutcome, RecordingSession, SessionEngine};
use crate::ui::motion::{CARD_IMPULSE_PRESS, CARD_IMPULSE_RELEASE};
use crate::ui::{CastApp, Status};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::time::{Duration, Instant};

type SharedHotKeyReceiver =
    std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<GlobalHotKeyEvent>>>;

fn shared_hotkey_receiver() -> SharedHotKeyReceiver {
    static CELL: std::sync::OnceLock<SharedHotKeyReceiver> = std::sync::OnceLock::new();
    CELL.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<GlobalHotKeyEvent>();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            let _ = tx.send(event);
            crate::perf::wake_egui();
        }));
        std::sync::Arc::new(std::sync::Mutex::new(rx))
    })
    .clone()
}

pub struct Watcher {
    manager: GlobalHotKeyManager,
    current: HotKey,
    rx: SharedHotKeyReceiver,
}

impl Watcher {
    pub fn new(spec: &str) -> Result<Self, String> {
        let manager =
            GlobalHotKeyManager::new().map_err(|e| format!("Горячая клавиша недоступна: {e}"))?;
        let current = crate::hotkey_capture::parse_checked(spec)?;
        let rx = shared_hotkey_receiver();
        manager
            .register(current)
            .map_err(|e| format!("Не удалось зарегистрировать {}: {e}", spec))?;
        Ok(Self {
            manager,
            current,
            rx,
        })
    }

    pub fn set(&mut self, spec: &str) -> Result<(), String> {
        let next = crate::hotkey_capture::parse_checked(spec)?;
        if next.id == self.current.id {
            return Ok(());
        }
        let old = self.current;
        let _ = self.manager.unregister(old);
        match self.manager.register(next) {
            Ok(()) => {
                self.current = next;
                Ok(())
            }
            Err(error) => {
                let _ = self.manager.unregister(next);
                let _ = self.manager.unregister(old);
                let _ = self.manager.register(old);
                self.current = old;
                Err(format!("Не удалось зарегистрировать {spec}: {error}"))
            }
        }
    }

    pub fn pause_registration(&self) {
        let _ = self.manager.unregister(self.current);
    }

    pub fn resume_registration(&self) {
        let _ = self.manager.register(self.current);
    }

    pub fn poll_all(&self) -> Vec<HotKeyState> {
        let mut states = Vec::new();
        let rx = self.rx.lock().unwrap_or_else(|e| e.into_inner());
        while let Ok(event) = rx.try_recv() {
            if event.id == self.current.id {
                states.push(event.state);
            }
        }
        states
    }
}

pub use crate::paste::{capture_target_window, copy, get_trimmed};

impl CastApp {
    fn enter_recording_state(&mut self) {
        self.status = Status::Recording;
        self.started_at = Some(Instant::now());
        self.done_at = None;
        self.wave_vel = [0.0; 36];
        self.wave_peaks = [0.0; 36];
        self.shock_started_at = Some(Instant::now());
        self.wave_shock_at = Some(Instant::now());
        self.shimmer_started_at = None;
        self.card_impulse.impulse(CARD_IMPULSE_PRESS);
    }

    pub(crate) fn start_recording(&mut self, context: &egui::Context) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        if self.hotkey_capturing {
            self.set_hotkey_capturing(false, context);
        }
        self.history_open = false;
        if self.hidden {
            self.show_window_no_activate(context);
        }
        if self.show_settings {
            self.capture_expand_anchor(context);
            self.show_settings = false;
        }
        let session = RecordingSession::from_config(&self.config);
        self.stream_text.clear();
        self.pause_tracker.reset();
        self.voice_dust.clear();
        self.local_busy_since = None;
        self.cloud_abort = None;
        self.paste_rx = None;
        self.done_at = None;
        self.last_pcm = None;
        self.refine_stage = false;
        self.events = None;
        self.event_tx = None;
        capture_target_window();
        if session.engine != SessionEngine::Cloud {
            if !crate::asr::model_present() {
                self.status = Status::Error(
                    "Модель TinyASR не установлена — скачайте её во вкладке Whisper".to_string(),
                );
                return;
            }
        }
        if let Err(error) = self.recorder.start(&session.config.mic_device) {
            self.status = Status::Error(error);
            return;
        }
        if session.engine != SessionEngine::Cloud {
            if session.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
                self.asr_manager
                    .ensure_lid_background(session.config.clone());
            }
            let (sender, receiver) = tokio::sync::mpsc::channel(32);
            self.events = Some(receiver);
            self.event_tx = Some(sender.clone());
            self.stream_handle = Some(crate::asr::spawn_stream(
                std::sync::Arc::clone(&self.asr_manager),
                session.config.tinyasr_mode,
                session.config.tinyasr_lang,
                session.config.tinyasr_quality,
                session.config.clone(),
                sender,
            ));
        }
        self.recording_session = Some(session);
        self.enter_recording_state();
    }

    pub(crate) fn stop_recording(&mut self) {
        if !matches!(self.status, Status::Recording) {
            return;
        }
        let session = self
            .recording_session
            .clone()
            .unwrap_or_else(|| RecordingSession::from_config(&self.config));
        self.started_at = None;
        self.wave_shock_at = Some(Instant::now());
        self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
        self.status = Status::Busy("Распознаю...".to_string());
        match self.recorder.stop_take() {
            Ok((full_pcm, rate)) => {
                if !full_pcm.is_empty() {
                    self.last_pcm_cloud = session.engine == SessionEngine::Cloud;
                    self.last_pcm = Some((full_pcm, rate));
                }
                match session.engine {
                    SessionEngine::LocalBatch | SessionEngine::LocalStream => {
                        let handle = self.stream_handle.take();
                        match handle {
                            Some(handle) => {
                                let raw_tail = self.recorder.take_delta();
                                self.local_busy_since = Some(Instant::now());
                                handle.finish(&raw_tail, rate);
                            }
                            None => {
                                self.events = None;
                                self.event_tx = None;
                                self.recording_session = None;
                                self.local_busy_since = None;
                                self.stream_text.clear();
                                self.status =
                                    Status::Error("Поток распознавания недоступен".to_string());
                            }
                        }
                    }
                    SessionEngine::Cloud => {
                        if let Some(handle) = self.stream_handle.take() {
                            handle.cancel();
                        }
                        match self.last_pcm.as_ref() {
                            Some((pcm, pcm_rate)) => match build_wav_blocking(pcm, *pcm_rate) {
                                Ok(wav) => self.spawn_cloud_wav(session.config.clone(), wav),
                                Err(error) => {
                                    self.events = None;
                                    self.event_tx = None;
                                    self.recording_session = None;
                                    self.status = Status::Error(error);
                                }
                            },
                            None => {
                                self.events = None;
                                self.event_tx = None;
                                self.recording_session = None;
                                self.status = Status::Error("Аудиопоток недоступен".to_string());
                            }
                        }
                    }
                }
            }
            Err(error) => {
                if let Some(handle) = self.stream_handle.take() {
                    handle.cancel();
                }
                self.events = None;
                self.event_tx = None;
                self.recording_session = None;
                self.local_busy_since = None;
                self.stream_text.clear();
                self.status = Status::Error(error);
            }
        }
    }

    pub(crate) fn cancel_recording(&mut self) {
        if let Some(abort) = self.cloud_abort.take() {
            abort.abort();
        }
        if let Some(handle) = self.stream_handle.take() {
            handle.cancel();
        }
        self.recording_session = None;
        self.refine_stage = false;
        self.stream_text.clear();
        self.voice_dust.clear();
        self.pause_tracker.reset();
        self.events = None;
        self.event_tx = None;
        self.paste_rx = None;
        self.local_busy_since = None;
        self.recorder.discard();
        self.started_at = None;
        self.done_at = None;
        self.status = Status::Idle;
    }

    pub(crate) fn poll_local_stream(&mut self) {
        let local_session = self
            .recording_session
            .as_ref()
            .is_some_and(|session| session.engine != SessionEngine::Cloud);
        if !local_session
            || !matches!(self.status, Status::Recording)
            || self.stream_handle.is_none()
        {
            return;
        }
        let due = self
            .stream_handle
            .as_ref()
            .map(|handle| handle.due())
            .unwrap_or(false);
        if !due {
            return;
        }
        let rate = self.recorder.sample_rate();
        let offered = self.recorder.with_delta(|raw_new| {
            if raw_new.is_empty() {
                return false;
            }
            if let Some(handle) = self.stream_handle.as_mut() {
                handle.offer_raw(raw_new, rate);
            }
            true
        });
        if !offered {
            return;
        }
    }

    pub(crate) fn poll_hotkey(&mut self, context: &egui::Context) {
        if self.hotkey_capturing {
            return;
        }
        let states = match self.watcher.as_ref() {
            Some(watcher) => watcher.poll_all(),
            None => return,
        };
        for state in states {
            match self.config.mode {
                RecordMode::Toggle => {
                    if state == HotKeyState::Pressed {
                        if matches!(self.status, Status::Recording) {
                            self.stop_recording();
                        } else {
                            self.start_recording(context);
                        }
                    }
                }
                RecordMode::PushToTalk => match state {
                    HotKeyState::Pressed => self.start_recording(context),
                    HotKeyState::Released => self.stop_recording(),
                },
            }
        }
    }

    pub(crate) fn poll_events(&mut self) {
        if let Some(started) = self.local_busy_since {
            let limit = Duration::from_secs(crate::asr::tinyasr::FINAL_TIMEOUT_SECS + 5);
            if started.elapsed() >= limit {
                if let Some(abort) = self.cloud_abort.take() {
                    abort.abort();
                }
                self.local_busy_since = None;
                self.stream_handle = None;
                self.events = None;
                self.event_tx = None;
                self.recording_session = None;
                self.refine_stage = false;
                self.stream_text.clear();
                self.status = Status::Error(
                    "Этап «Ожидание результата»: превышен общий таймаут (50 с)".to_string(),
                );
                return;
            }
        }
        let Some(mut receiver) = self.events.take() else {
            return;
        };
        let mut active = true;
        loop {
            let event = match receiver.try_recv() {
                Ok(event) => event,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.local_busy_since = None;
                    self.stream_text.clear();
                    self.refine_stage = false;
                    if matches!(self.status, Status::Recording | Status::Busy(_)) {
                        self.recorder.discard();
                        self.stream_handle = None;
                        self.recording_session = None;
                        self.event_tx = None;
                        self.started_at = None;
                        self.status = Status::Error(
                            "Поток распознавания завершился неожиданно — попробуйте ещё раз"
                                .to_string(),
                        );
                    }
                    active = false;
                    break;
                }
            };
            match event {
                api::WorkerEvent::Stage(stage) => {
                    if matches!(self.status, Status::Busy(_)) {
                        self.status = Status::Busy(stage);
                    }
                }
                api::WorkerEvent::Partial(text) => {
                    let cfg = self
                        .recording_session
                        .as_ref()
                        .map(|session| &session.config)
                        .unwrap_or(&self.config);
                    self.stream_text = postprocess::process_text(
                        &text,
                        cfg.smart_spacing,
                        cfg.voice_punctuation,
                        &cfg.dictation_rules,
                    );
                }
                api::WorkerEvent::Done(text) => {
                    let session_cfg = self
                        .recording_session
                        .as_ref()
                        .map(|session| session.config.clone())
                        .unwrap_or_else(|| self.config.clone());
                    let is_local = self
                        .recording_session
                        .as_ref()
                        .is_some_and(|session| session.engine != SessionEngine::Cloud);
                    let cleaned = postprocess::process_text(
                        &text,
                        session_cfg.smart_spacing,
                        session_cfg.voice_punctuation,
                        &session_cfg.dictation_rules,
                    );
                    if is_local
                        && !self.refine_stage
                        && session_cfg.llm_enabled
                        && !session_cfg.tinyasr_offline_only
                        && !cleaned.is_empty()
                    {
                        if let Some(tx) = self.event_tx.clone() {
                            self.refine_stage = true;
                            let refine_cfg = session_cfg.clone();
                            self.runtime.spawn(async move {
                                let finished = crate::api::refine_text(&refine_cfg, &cleaned)
                                    .await
                                    .unwrap_or_else(|_| cleaned.clone());
                                let _ = tx.send(api::WorkerEvent::Done(finished)).await;
                            });
                            self.status = Status::Busy("Редактирую...".to_string());
                            self.local_busy_since = Some(Instant::now());
                            self.stream_text.clear();
                            break;
                        }
                    }
                    self.refine_stage = false;
                    let session = self.recording_session.take();
                    let auto_insert = session
                        .as_ref()
                        .map(|item| item.auto_insert)
                        .unwrap_or(self.config.auto_insert);
                    self.local_busy_since = None;
                    self.stream_handle = None;
                    self.stream_text.clear();
                    self.cloud_abort = None;
                    self.event_tx = None;
                    self.last_recognized_text = cleaned.clone();
                    self.push_history_item(&cleaned);
                    let want_paste = auto_insert && !self.show_settings;
                    let restore_clip = session_cfg.restore_clipboard;
                    let paste_suffix = session_cfg.paste_suffix;
                    let prev_clipboard = if want_paste && restore_clip {
                        crate::paste::clipboard_text()
                    } else {
                        None
                    };
                    active = false;
                    match crate::hotkey::copy(&cleaned) {
                        Ok(()) => {
                            self.status = Status::Done;
                            self.done_at = Some(Instant::now());
                            self.shimmer_started_at = Some(Instant::now());
                            self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
                            if auto_insert && self.show_settings {
                                self.insert_outcome = InsertOutcome::CopyOnlySettings;
                            } else if auto_insert {
                                self.insert_outcome = InsertOutcome::Copied;
                                let (tx, rx) = std::sync::mpsc::channel();
                                self.paste_rx = Some(rx);
                                std::thread::spawn(move || {
                                    let result = crate::paste::paste_with_behavior(
                                        &cleaned,
                                        paste_suffix,
                                        restore_clip,
                                        prev_clipboard,
                                    );
                                    let _ = tx.send(result);
                                });
                            } else {
                                self.insert_outcome = InsertOutcome::Copied;
                            }
                        }
                        Err(error) => {
                            self.status = Status::Error(error);
                            self.done_at = None;
                        }
                    }
                    break;
                }
                api::WorkerEvent::Failed(error) => {
                    self.refine_stage = false;
                    self.local_busy_since = None;
                    self.stream_text.clear();
                    self.cloud_abort = None;
                    self.event_tx = None;
                    self.stream_handle = None;
                    self.recording_session = None;
                    self.status = Status::Error(error);
                    active = false;
                    break;
                }
            }
        }
        if active {
            self.events = Some(receiver);
        } else {
            self.event_tx = None;
        }
    }
}
