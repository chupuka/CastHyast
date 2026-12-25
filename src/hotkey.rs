use crate::api;
use crate::config::RecordMode;
use crate::ui::motion::{CARD_IMPULSE_PRESS, CARD_IMPULSE_RELEASE};
use crate::ui::{CastApp, Status};
#[cfg(not(windows))]
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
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

pub fn copy(text: &str) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Буфер обмена недоступен: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("Не удалось скопировать текст: {e}"))
}

#[cfg(windows)]
static TARGET_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(windows)]
#[allow(dead_code)]
mod win32_paste {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct KeybdInput {
        pub w_vk: u16,
        pub w_scan: u16,
        pub dw_flags: u32,
        pub time: u32,
        pub dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct MouseInput {
        pub dx: i32,
        pub dy: i32,
        pub mouse_data: u32,
        pub dw_flags: u32,
        pub time: u32,
        pub dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union InputData {
        pub ki: KeybdInput,
        pub mi: MouseInput,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Input {
        pub r#type: u32,
        pub data: InputData,
    }

    #[repr(C)]
    pub struct GuiThreadInfo {
        pub cb_size: u32,
        pub flags: u32,
        pub hwnd_active: Handle,
        pub hwnd_focus: Handle,
        pub hwnd_capture: Handle,
        pub hwnd_menu_owner: Handle,
        pub hwnd_move_size: Handle,
        pub hwnd_caret: Handle,
        pub rc_caret: [i32; 4],
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
        pub fn GetForegroundWindow() -> Handle;
        pub fn SetForegroundWindow(window: Handle) -> i32;
        pub fn GetWindowThreadProcessId(window: Handle, process_id: *mut u32) -> u32;
        pub fn GetGUIThreadInfo(thread_id: u32, info: *mut GuiThreadInfo) -> i32;
        pub fn GetAsyncKeyState(v_key: i32) -> i16;
    }
}

#[cfg(windows)]
fn key_input(vk: u16, flags: u32) -> win32_paste::Input {
    win32_paste::Input {
        r#type: 1,
        data: win32_paste::InputData {
            ki: win32_paste::KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

#[cfg(windows)]
fn send_inputs(inputs: &[win32_paste::Input]) -> bool {
    if inputs.is_empty() {
        return true;
    }
    let sent = unsafe {
        win32_paste::SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<win32_paste::Input>() as i32,
        )
    };
    sent == inputs.len() as u32
}

#[cfg(windows)]
fn target_in_menu_mode() -> bool {
    unsafe {
        let hwnd = win32_paste::GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let thread_id = win32_paste::GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        if thread_id == 0 {
            return false;
        }
        let mut info = std::mem::zeroed::<win32_paste::GuiThreadInfo>();
        info.cb_size = std::mem::size_of::<win32_paste::GuiThreadInfo>() as u32;
        if win32_paste::GetGUIThreadInfo(thread_id, &mut info) == 0 {
            return false;
        }
        info.flags & 4 != 0
    }
}

#[cfg(windows)]
fn remember_target_window() {
    use std::sync::atomic::Ordering;
    unsafe {
        let foreground = win32_paste::GetForegroundWindow() as usize;
        let widget = crate::MAIN_WINDOW_HWND.load(Ordering::SeqCst);
        if foreground != 0 && foreground != widget {
            TARGET_HWND.store(foreground, Ordering::SeqCst);
        }
    }
}

#[cfg(not(windows))]
fn remember_target_window() {}

#[cfg(windows)]
pub fn paste_only() -> Result<(), String> {
    use std::sync::atomic::Ordering;

    let widget_hwnd = crate::MAIN_WINDOW_HWND.load(Ordering::SeqCst);
    let target_hwnd = TARGET_HWND.load(Ordering::SeqCst);
    if target_hwnd == 0 {
        return Err("Целевое окно не найдено — текст в буфере обмена".to_string());
    }
    unsafe {
        if win32_paste::GetForegroundWindow() as usize == widget_hwnd {
            win32_paste::SetForegroundWindow(target_hwnd as win32_paste::Handle);
        }
    }

    for _ in 0..30 {
        let alt_down = unsafe { win32_paste::GetAsyncKeyState(0x12) } as u16 & 0x8000 != 0;
        if !alt_down {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    if target_in_menu_mode() {
        let escape = [key_input(0x1B, 0x0000), key_input(0x1B, 0x0002)];
        send_inputs(&escape);
        std::thread::sleep(Duration::from_millis(30));
    }

    let target_focused = target_hwnd != 0
        && unsafe { win32_paste::GetForegroundWindow() as usize } == target_hwnd;
    if !target_focused {
        return Err("Целевое окно потеряло фокус — текст скопирован в буфер".to_string());
    }

    let paste = [
        key_input(0x11, 0x0000),
        key_input(0x56, 0x0000),
        key_input(0x56, 0x0002),
        key_input(0x11, 0x0002),
    ];
    if send_inputs(&paste) {
        Ok(())
    } else {
        Err(format!(
            "Вставка не удалась: {}",
            std::io::Error::last_os_error()
        ))
    }
}

#[cfg(not(windows))]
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
        remember_target_window();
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

    pub(crate) fn poll_events(&mut self) {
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
                    active = false;
                    match crate::hotkey::copy(&text) {
                        Ok(()) => {
                            self.status = Status::Done;
                            self.done_at = Some(Instant::now());
                            self.shimmer_started_at = Some(Instant::now());
                            self.card_impulse.impulse(CARD_IMPULSE_RELEASE);
                            let auto_insert = self.config.auto_insert && !self.show_settings;
                            if auto_insert {
                                std::thread::spawn(|| {
                                    let _ = crate::hotkey::paste_only();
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
