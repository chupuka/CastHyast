use crate::api;
use crate::config::RecordMode;
use crate::ui::motion::{CARD_IMPULSE_PRESS, CARD_IMPULSE_RELEASE};
use crate::ui::{CastApp, Status};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::time::{Duration, Instant};

pub struct Watcher {
    manager: GlobalHotKeyManager,
    current: HotKey,
}

pub fn parse_hotkey(spec: &str) -> HotKey {
    match spec {
        "Alt+Space" => HotKey::new(Some(Modifiers::ALT), Code::Space),
        "Ctrl+Alt+V" => HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyV),
        "Ctrl+Space" => HotKey::new(Some(Modifiers::CONTROL), Code::Space),
        "F8" => HotKey::new(None, Code::F8),
        _ => HotKey::new(Some(Modifiers::ALT), Code::KeyV),
    }
}

impl Watcher {
    pub fn new(spec: &str) -> Result<Self, String> {
        let manager =
            GlobalHotKeyManager::new().map_err(|e| format!("Горячая клавиша недоступна: {e}"))?;
        let current = parse_hotkey(spec);
        manager
            .register(current)
            .map_err(|e| format!("Не удалось зарегистрировать {}: {e}", spec))?;
        Ok(Self { manager, current })
    }
    pub fn is_current(&self, spec: &str) -> bool {
        parse_hotkey(spec).id == self.current.id
    }
    pub fn set(&mut self, spec: &str) -> Result<(), String> {
        let next = parse_hotkey(spec);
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
    pub fn poll(&self) -> Option<HotKeyState> {
        let mut state = None;
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.current.id {
                state = Some(event.state);
            }
        }
        state
    }
}

pub use crate::paste::{capture_target_window, copy, get_trimmed, paste_only};

impl CastApp {
    pub(crate) fn start_recording(&mut self) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        self.last_audio_wav = None;
        self.stream_text.clear();
        self.pause_tracker.reset();
        self.voice_dust.clear();
        self.local_busy_since = None;
        capture_target_window();
        if self.config.asr_mode == crate::config::AsrMode::LocalTinyAsr {
            if !crate::asr::model_present() {
                self.status = Status::Error(
                    "Модель TinyASR не установлена — скачайте её во вкладке Whisper".to_string(),
                );
                return;
            }
            match self.recorder.start(&self.config.mic_device) {
                Ok(()) => {
                    if self.config.tinyasr_lang == crate::config::TinyAsrLang::Auto {
                        self.asr_manager.ensure_lid_background(self.config.clone());
                    }
                    let (sender, receiver) = tokio::sync::mpsc::channel(32);
                    self.events = Some(receiver);
                    self.stream_handle =
                        Some(crate::asr::spawn_stream(
                            std::sync::Arc::clone(&self.asr_manager),
                            self.config.tinyasr_mode,
                            self.config.tinyasr_lang,
                            self.config.tinyasr_quality,
                            self.config.clone(),
                            sender,
                        ));
                    self.status = Status::Recording;
                    self.started_at = Some(Instant::now());
                    self.done_at = None;
                    self.notice.clear();
                    self.wave_vel = [0.0; 36];
                    self.wave_peaks = [0.0; 36];
                    self.shock_started_at = Some(Instant::now());
                    self.wave_shock_at = Some(Instant::now());
                    self.shimmer_started_at = None;
                    self.card_impulse.impulse(CARD_IMPULSE_PRESS);
                }
                Err(error) => {
                    self.status = Status::Error(error);
                }
            }
            return;
        }
        match self.recorder.start(&self.config.mic_device) {
            Ok(()) => {
                self.status = Status::Recording;
                self.started_at = Some(Instant::now());
                self.done_at = None;
                self.notice.clear();
                self.wave_vel = [0.0; 36];
                self.wave_peaks = [0.0; 36];
                self.shock_started_at = Some(Instant::now());
                self.wave_shock_at = Some(Instant::now());
                self.shimmer_started_at = None;
                self.card_impulse.impulse(CARD_IMPULSE_PRESS);
            }
            Err(error) => {
                self.status = Status::Error(error);
            }
        }
    }

    pub(crate) fn stop_recording(&mut self) {
        if !matches!(self.status, Status::Recording) {
            return;
        }
        if self.config.asr_mode == crate::config::AsrMode::LocalTinyAsr {
            self.started_at = None;
            self.wave_shock_at = Some(Instant::now());
            self.status = Status::Busy("Распознаю...".to_string());
            self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
            let taken = self.recorder.stop_take();
            let handle = self.stream_handle.take();
            match (taken, handle) {
                (Ok(_), Some(handle)) => {
                    let raw_tail = self.recorder.take_delta();
                    let rate = self.recorder.sample_rate();
                    self.local_busy_since = Some(Instant::now());
                    handle.finish(&raw_tail, rate);
                }
                (_, handle_opt) => {
                    if let Some(handle) = handle_opt {
                        handle.cancel();
                    }
                    self.events = None;
                    self.stream_text.clear();
                    self.local_busy_since = None;
                    self.status = Status::Error("Аудиопоток недоступен".to_string());
                }
            }
            return;
        }
        self.started_at = None;
        self.wave_shock_at = Some(Instant::now());
        self.status = Status::Busy("Распознаю...".to_string());
        self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
        let (sender, receiver) = tokio::sync::mpsc::channel(16);
        self.events = Some(receiver);
        if self.recorder.stop(self.config.clone(), sender).is_err() {
            self.events = None;
            self.status = Status::Error("Аудиопоток недоступен".to_string());
        }
    }

    pub(crate) fn cancel_recording(&mut self) {
        if let Some(handle) = self.stream_handle.take() {
            handle.cancel();
        }
        self.stream_text.clear();
        self.pause_tracker.reset();
        self.events = None;
        self.local_busy_since = None;
        self.recorder.discard();
        self.started_at = None;
        self.status = Status::Idle;
    }

    pub(crate) fn poll_local_stream(&mut self) {
        if self.config.asr_mode != crate::config::AsrMode::LocalTinyAsr
            || !matches!(self.status, Status::Recording)
            || self.stream_handle.is_none()
        {
            return;
        }
        let due = self.stream_handle.as_ref().map(|handle| handle.due()).unwrap_or(false);
        if !due {
            return;
        }
        let rate = self.recorder.sample_rate();
        let raw_new = self.recorder.take_delta();
        if raw_new.is_empty() {
            return;
        }
        if let Some(handle) = self.stream_handle.as_mut() {
            handle.offer_raw(&raw_new, rate);
        }
        if self.config.tinyasr_auto_stop {
            let rms = crate::asr::pause::rms_i16(&raw_new);
            let dur_secs = raw_new.len() as f32 / rate.max(1) as f32;
            if self.pause_tracker.feed(rms, dur_secs) {
                self.stop_recording();
            }
        }
    }

    pub(crate) fn poll_hotkey(&mut self) {
        let Some(state) = self.watcher.as_ref().and_then(|watcher| watcher.poll()) else {
            return;
        };
        match self.config.mode {
            RecordMode::Toggle => {
                if state == HotKeyState::Pressed {
                    if matches!(self.status, Status::Recording) {
                        self.stop_recording();
                    } else {
                        self.start_recording();
                    }
                }
            }
            RecordMode::PushToTalk => match state {
                HotKeyState::Pressed => self.start_recording(),
                HotKeyState::Released => self.stop_recording(),
            },
        }
    }

    pub(crate) fn sync_last_audio(&mut self) {
        if let Some(wav) = self.recorder.take_last_wav() {
            self.last_audio_wav = Some(wav);
        }
    }

    pub(crate) fn retry_last_audio(&mut self) {
        if matches!(self.status, Status::Recording | Status::Busy(_)) {
            return;
        }
        let Some(wav) = self.last_audio_wav.clone() else {
            return;
        };
        let (sender, receiver) = tokio::sync::mpsc::channel(16);
        self.events = Some(receiver);
        self.status = Status::Busy("Распознаю...".to_string());
        self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            crate::api::run(config, wav, sender).await;
        });
    }

    pub(crate) fn poll_events(&mut self) {
        if let Some(started) = self.local_busy_since {
            let limit = Duration::from_secs(crate::asr::tinyasr::FINAL_TIMEOUT_SECS + 5);
            if started.elapsed() >= limit {
                self.local_busy_since = None;
                self.stream_handle = None;
                self.events = None;
                self.stream_text.clear();
                self.status = Status::Error(
                    "Этап «Ожидание результата TinyASR»: превышен общий таймаут (50 с)".to_string(),
                );
                return;
            }
        }
        let Some(mut receiver) = self.events.take() else {
            return;
        };
        self.sync_last_audio();
        let mut active = true;
        loop {
            let event = match receiver.try_recv() {
                Ok(event) => event,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.local_busy_since = None;
                    self.stream_text.clear();
                    if matches!(self.status, Status::Recording | Status::Busy(_)) {
                        self.recorder.discard();
                        self.stream_handle = None;
                        self.started_at = None;
                        self.status = Status::Error(
                            "Поток распознавания завершился неожиданно — попробуйте ещё раз".to_string(),
                        );
                    }
                    active = false;
                    break;
                }
            };
            match event {
                api::WorkerEvent::Stage(stage) => {
                    self.status = Status::Busy(stage);
                }
                api::WorkerEvent::Partial(text) => {
                    self.stream_text = text;
                }
                api::WorkerEvent::Done(text) => {
                    self.local_busy_since = None;
                    self.stream_text.clear();
                    self.last_recognized_text = text.clone();
                    active = false;
                    match crate::hotkey::copy(&text) {
                        Ok(()) => {
                            self.last_audio_wav = None;
                            self.status = Status::Done;
                            self.done_at = Some(Instant::now());
                            self.shimmer_started_at = Some(Instant::now());
                            self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
                            let auto_insert = self.config.auto_insert && !self.show_settings;
                            if auto_insert {
                                let paste_text = text.clone();
                                std::thread::spawn(move || {
                                    let _ = crate::hotkey::paste_only(&paste_text);
                                });
                            }
                            self.notice = "Скопировано в буфер обмена".to_string();
                        }
                        Err(error) => {
                            self.status = Status::Error(error.clone());
                            self.notice = error;
                            self.done_at = None;
                        }
                    }
                    break;
                }
                api::WorkerEvent::Failed(error) => {
                    self.local_busy_since = None;
                    self.stream_text.clear();
                    self.sync_last_audio();
                    self.status = Status::Error(error);
                    active = false;
                    break;
                }
            }
        }
        if active {
            self.events = Some(receiver);
        }
    }
}
