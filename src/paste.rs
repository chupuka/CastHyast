use std::time::Duration;
#[cfg(not(windows))]
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

pub fn copy(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("Буфер обмена недоступен: {e}"))?;
    clipboard.set_text(text.to_string()).map_err(|e| format!("Не удалось скопировать текст: {e}"))
}

pub fn get_trimmed() -> Option<String> {
    let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok()?;
    let cleaned: String = text.chars().filter(|ch| *ch != '\n' && *ch != '\r').collect();
    let trimmed = cleaned.trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

#[cfg(windows)]
static TARGET_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(windows)]
pub fn capture_target_window() {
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
pub fn capture_target_window() {}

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
    pub union InputData {
        pub ki: KeybdInput,
        pub mi: MouseInput,
    }

    #[repr(C)]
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
        pub fn AttachThreadInput(id_attach: u32, id_attach_to: u32, attach: i32) -> i32;
        pub fn PostMessageW(window: Handle, msg: u32, wparam: usize, lparam: isize) -> i32;
        pub fn IsWindow(window: Handle) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThreadId() -> u32;
    }
}

#[cfg(windows)]
fn key_input(vk: u16, flags: u32) -> win32_paste::Input {
    win32_paste::Input {
        r#type: 1,
        data: win32_paste::InputData {
            ki: win32_paste::KeybdInput { w_vk: vk, w_scan: 0, dw_flags: flags, time: 0, dw_extra_info: 0 },
        },
    }
}

#[cfg(windows)]
fn send_inputs(inputs: &[win32_paste::Input]) -> bool {
    if inputs.is_empty() {
        return true;
    }
    let sent = unsafe {
        win32_paste::SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<win32_paste::Input>() as i32)
    };
    sent == inputs.len() as u32
}

#[cfg(windows)]
fn modifiers_down() -> bool {
    [0x12u16, 0xA4, 0xA5, 0x11, 0xA2, 0xA3, 0x10, 0xA0, 0xA1, 0x5B, 0x5C]
        .iter()
        .any(|vk| unsafe { win32_paste::GetAsyncKeyState(*vk as i32) } as u16 & 0x8000 != 0)
}

#[cfg(windows)]
fn release_modifiers() {
    let ups = [0x12u16, 0x10, 0x11, 0x5B, 0x5C, 0xA4, 0xA5, 0xA2, 0xA3, 0xA0, 0xA1]
        .iter()
        .map(|vk| key_input(*vk, 0x0002))
        .collect::<Vec<_>>();
    send_inputs(&ups);
    for _ in 0..50 {
        if !modifiers_down() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
fn clipboard_matches(text: &str) -> bool {
    match arboard::Clipboard::new() {
        Ok(mut clipboard) => clipboard.get_text().map(|current| current == text).unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn restore_foreground(target_hwnd: usize) -> bool {
    unsafe {
        let target = target_hwnd as win32_paste::Handle;
        let foreground = win32_paste::GetForegroundWindow();
        let current_thread = win32_paste::GetCurrentThreadId();
        let target_thread = win32_paste::GetWindowThreadProcessId(target, std::ptr::null_mut());
        let foreground_thread = if foreground.is_null() { 0 } else { win32_paste::GetWindowThreadProcessId(foreground, std::ptr::null_mut()) };
        let mut attached_target = false;
        let mut attached_foreground = false;
        if foreground_thread != 0 && foreground_thread != current_thread {
            attached_foreground = win32_paste::AttachThreadInput(current_thread, foreground_thread, 1) != 0;
        }
        if target_thread != 0 && target_thread != current_thread && target_thread != foreground_thread {
            attached_target = win32_paste::AttachThreadInput(current_thread, target_thread, 1) != 0;
        }
        let focused = win32_paste::SetForegroundWindow(target) != 0;
        if attached_target {
            win32_paste::AttachThreadInput(current_thread, target_thread, 0);
        }
        if attached_foreground {
            win32_paste::AttachThreadInput(current_thread, foreground_thread, 0);
        }
        focused
    }
}

#[cfg(windows)]
fn target_in_menu_mode(target_hwnd: usize) -> bool {
    unsafe {
        if target_hwnd == 0 {
            return false;
        }
        let hwnd = target_hwnd as win32_paste::Handle;
        let thread_id = win32_paste::GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        if thread_id == 0 {
            return false;
        }
        let mut info = std::mem::zeroed::<win32_paste::GuiThreadInfo>();
        info.cb_size = std::mem::size_of::<win32_paste::GuiThreadInfo>() as u32;
        if win32_paste::GetGUIThreadInfo(thread_id, &mut info) == 0 {
            return false;
        }
        info.flags & 0x0004 != 0 || info.flags & 0x0008 != 0
    }
}

#[cfg(windows)]
fn reset_menu_mode(target_hwnd: usize) {
    unsafe {
        let hwnd = target_hwnd as win32_paste::Handle;
        win32_paste::PostMessageW(hwnd, 0x0319, 0, 0);
    }
    let escape = [key_input(0x1B, 0x0000), key_input(0x1B, 0x0002)];
    send_inputs(&escape);
}

#[cfg(windows)]
pub fn paste_only(text: &str) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let widget_hwnd = crate::MAIN_WINDOW_HWND.load(Ordering::SeqCst);
    let target_hwnd = TARGET_HWND.load(Ordering::SeqCst);
    if target_hwnd == 0 || unsafe { win32_paste::IsWindow(target_hwnd as win32_paste::Handle) } == 0 {
        copy(text)?;
        return Err("Целевое окно не найдено — текст в буфере обмена".to_string());
    }
    if target_in_menu_mode(target_hwnd) {
        reset_menu_mode(target_hwnd);
        std::thread::sleep(Duration::from_millis(35));
    }
    release_modifiers();
    if target_in_menu_mode(target_hwnd) {
        reset_menu_mode(target_hwnd);
        std::thread::sleep(Duration::from_millis(35));
    }
    let foreground = unsafe { win32_paste::GetForegroundWindow() as usize };
    if foreground != target_hwnd && target_hwnd != widget_hwnd {
        let _ = restore_foreground(target_hwnd);
        std::thread::sleep(Duration::from_millis(25));
    }
    if !clipboard_matches(text) {
        copy(text)?;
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
        Err(format!("Вставка не удалась: {}", std::io::Error::last_os_error()))
    }
}

#[cfg(not(windows))]
pub fn paste_only(_text: &str) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(70));
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| format!("Вставка недоступна: {e}"))?;
    enigo.key(Key::Control, Direction::Press).map_err(|e| format!("Вставка не удалась: {e}"))?;
    let result = enigo.key(Key::V, Direction::Click);
    enigo.key(Key::Control, Direction::Release).map_err(|e| format!("Вставка не удалась: {e}"))?;
    result.map_err(|e| format!("Вставка не удалась: {e}"))
}
