use crate::api;
use crate::config::RecordMode;
use crate::ui::motion::{CARD_IMPULSE_PRESS, CARD_IMPULSE_RELEASE};
use crate::ui::{CastApp, Status};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::mpsc;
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

pub fn copy(text: &str) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Буфер обмена недоступен: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("Не удалось скопировать текст: {e}"))
}

pub fn paste_only() -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(70));
    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|e| format!("Вставка недоступна: {e}"))?;
    enigo
        .key(Key::Control, Direction::Press)
        .map_err(|e| format!("Вставка не удалась: {e}"))?;
    let result = enigo.key(Key::V, Direction::Click);
    enigo
        .key(Key::Control, Direction::Release)
        .map_err(|e| format!("Вставка не удалась: {e}"))?;
    result.map_err(|e| format!("Вставка не удалась: {e}"))
}

pub fn get_trimmed() -> Option<String> {
    let text = arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok()?;
    let cleaned: String = text
        .chars()
        .filter(|ch| *ch != '\n' && *ch != '\r')
        .collect();
    let trimmed = cleaned.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

impl CastApp {
    pub(crate) fn start_recording(&mut self) {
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
        self.recorder.discard();
        self.started_at = None;
        self.status = Status::Idle;
    }

    pub(crate) fn poll_hotkey(&mut self, context: &egui::Context) {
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

    pub(crate) fn poll_events(&mut self, context: &egui::Context) {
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
                    self.last_recognized_text = text.clone();
                    self.status = Status::Done;
                    self.done_at = Some(Instant::now());
                    self.shimmer_started_at = Some(Instant::now());
                    active = false;
                    if self.show_settings {
                        self.notice = match crate::hotkey::copy(&text) {
                            Ok(()) => {
                                self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
                                "Скопировано в буфер обмена".to_string()
                            }
                            Err(error) => error,
                        };
                    } else if self.woke_for_recording {
                        self.woke_for_recording = false;
                        match crate::hotkey::copy(&text) {
                            Ok(()) => {
                                self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
                                self.hide_window(context);
                                let auto_insert = self.config.auto_insert;
                                let (sender, rx) = mpsc::channel::<()>();
                                self.show_rx = Some(rx);
                                std::thread::spawn(move || {
                                    std::thread::sleep(Duration::from_millis(180));
                                    if auto_insert {
                                        let _ = crate::hotkey::paste_only();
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
                        let result = crate::hotkey::copy(&text).and_then(|()| {
                            if self.config.auto_insert {
                                crate::hotkey::paste_only()
                            } else {
                                Ok(())
                            }
                        });
                        self.notice = match &result {
                            Ok(()) => {
                                self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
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
}
