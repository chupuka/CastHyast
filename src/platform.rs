use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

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

#[derive(Clone, Copy, PartialEq)]
pub enum TrayAction {
    Toggle,
    Settings,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    base: image::RgbaImage,
}

impl Tray {
    pub fn new() -> Result<Self, String> {
        let menu = Menu::new();
        let err = |e: tray_icon::menu::Error| format!("Не удалось создать меню трея: {e}");
        for (id, label) in [
            ("cast_toggle", "Показать / Скрыть виджет"),
            ("cast_settings", "Настройки"),
        ] {
            menu.append(&MenuItem::with_id(id, label, true, None))
                .map_err(err)?;
        }
        menu.append(&PredefinedMenuItem::separator()).map_err(err)?;
        menu.append(&MenuItem::with_id("cast_quit", "Выход", true, None))
            .map_err(err)?;
        let base = image::load_from_memory(BASE_PNG)
            .map_err(|e| format!("Не удалось прочитать базовую иконку: {e}"))?
            .to_rgba8();
        let base = image::imageops::resize(&base, 32, 32, image::imageops::FilterType::Triangle);
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("CastHyast — голосовой ввод")
            .with_icon(make_icon(&base, 0)?)
            .build()
            .map_err(|e| format!("Не удалось создать трей: {e}"))?;
        Ok(Self { icon, base })
    }
    pub fn set_category(&self, category: u8) {
        if let Ok(icon) = make_icon(&self.base, category) {
            let _ = self.icon.set_icon(Some(icon));
        }
    }
    pub fn poll(&self) -> Option<TrayAction> {
        let mut action = None;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == "cast_toggle" {
                action = Some(TrayAction::Toggle);
            } else if event.id == "cast_settings" {
                action = Some(TrayAction::Settings);
            } else if event.id == "cast_quit" {
                action = Some(TrayAction::Quit);
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                action = Some(TrayAction::Toggle);
            }
        }
        action
    }
}

const BASE_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn make_icon(base: &image::RgbaImage, category: u8) -> Result<Icon, String> {
    let mut img = base.clone();
    let color: [u8; 3] = match category {
        1 => [96, 150, 255],
        2 => [244, 63, 94],
        _ => [158, 158, 158],
    };
    for y in 0..32u32 {
        for x in 0..32u32 {
            let dx = x as f32 - 24.0;
            let dy = y as f32 - 24.0;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 5.5 {
                img.put_pixel(x, y, image::Rgba([color[0], color[1], color[2], 255]));
            } else if distance <= 7.0 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 220]));
            }
        }
    }
    Icon::from_rgba(img.into_raw(), 32, 32)
        .map_err(|e| format!("Не удалось создать иконку трея: {e}"))
}
pub struct SingleInstance {
    handle: usize,
}

#[cfg(windows)]
impl Drop for SingleInstance {
    fn drop(&mut self) {
        if self.handle != 0 && self.handle != usize::MAX {
            unsafe {
                win32::CloseHandle(self.handle as *mut std::ffi::c_void);
            }
        }
    }
}

static SHOW_RECEIVER: OnceLock<Mutex<Option<mpsc::Receiver<()>>>> = OnceLock::new();

pub fn acquire_single_instance() -> Option<SingleInstance> {
    #[cfg(windows)]
    {
        let name = wide("Local\\CastHyast.SingleInstance");
        let handle = unsafe { win32::CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Some(SingleInstance { handle: 0 });
        }
        if unsafe { win32::GetLastError() } == 183 {
            signal_existing_instance();
            unsafe {
                win32::CloseHandle(handle);
            }
            return None;
        }
        return Some(SingleInstance {
            handle: handle as usize,
        });
    }
    #[allow(unreachable_code)]
    Some(SingleInstance { handle: 0 })
}

pub fn start_show_pipe_server() {
    let cell = SHOW_RECEIVER.get_or_init(|| Mutex::new(None));
    let (tx, rx) = mpsc::channel();
    {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.is_some() {
            return;
        }
        *guard = Some(rx);
    }
    spawn_show_pipe_server(tx);
}

pub fn take_show_receiver() -> Option<mpsc::Receiver<()>> {
    SHOW_RECEIVER
        .get()?
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn signal_existing_instance() {
    let pipe_name = wide("\\\\.\\pipe\\CastHyast.ShowWindow");
    for _ in 0..20 {
        let handle = unsafe {
            win32::CreateFileW(
                pipe_name.as_ptr(),
                0x4000_0000,
                0,
                std::ptr::null(),
                3,
                0,
                std::ptr::null_mut(),
            )
        };
        if !handle.is_null() && handle as usize != usize::MAX {
            let message = [1u8];
            let mut written = 0u32;
            unsafe {
                win32::WriteFile(
                    handle,
                    message.as_ptr(),
                    1,
                    &mut written,
                    std::ptr::null_mut(),
                );
                win32::CloseHandle(handle);
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    unsafe {
        let title = wide("CastHyast");
        let window = win32::FindWindowW(std::ptr::null(), title.as_ptr());
        if !window.is_null() {
            win32::ShowWindow(window, 9);
            win32::BringWindowToTop(window);
            win32::SetForegroundWindow(window);
        }
    }
}

#[cfg(not(windows))]
fn signal_existing_instance() {}

#[cfg(windows)]
fn spawn_show_pipe_server(tx: mpsc::Sender<()>) {
    std::thread::spawn(move || loop {
        let name = wide("\\\\.\\pipe\\CastHyast.ShowWindow");
        let pipe = unsafe {
            win32::CreateNamedPipeW(name.as_ptr(), 1, 0, 255, 64, 64, 0, std::ptr::null())
        };
        if pipe.is_null() || pipe as usize == usize::MAX {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let connected = unsafe { win32::ConnectNamedPipe(pipe, std::ptr::null_mut()) } != 0
            || unsafe { win32::GetLastError() } == 535;
        if connected {
            let mut buffer = [0u8; 16];
            let mut read = 0u32;
            let ok = unsafe {
                win32::ReadFile(
                    pipe,
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok != 0 && read > 0 {
                let _ = tx.send(());
            }
        }
        unsafe {
            win32::DisconnectNamedPipe(pipe);
            win32::CloseHandle(pipe);
        }
    });
}

#[cfg(not(windows))]
fn spawn_show_pipe_server(_tx: mpsc::Sender<()>) {}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;

    extern "system" {
        pub fn CreateMutexW(
            attributes: *const c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> Handle;
        pub fn GetLastError() -> u32;
        pub fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        pub fn WriteFile(
            file: Handle,
            buffer: *const u8,
            to_write: u32,
            written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        pub fn ReadFile(
            file: Handle,
            buffer: *mut u8,
            to_read: u32,
            read: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        pub fn CloseHandle(handle: Handle) -> i32;
        pub fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            max_instances: u32,
            out_buffer: u32,
            in_buffer: u32,
            timeout: u32,
            security: *const c_void,
        ) -> Handle;
        pub fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
        pub fn DisconnectNamedPipe(pipe: Handle) -> i32;
        pub fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
        pub fn ShowWindow(window: Handle, command: i32) -> i32;
        pub fn BringWindowToTop(window: Handle) -> i32;
        pub fn SetForegroundWindow(window: Handle) -> i32;
    }
}
