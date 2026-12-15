#![windows_subsystem = "windows"]

mod api;
mod audio;
mod config;
mod hotkey;
mod net;
mod tray;
mod ui;
mod updater;

use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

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

fn load_app_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = (img.width(), img.height());
    Some(std::sync::Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let Some(_single_instance) = acquire_single_instance() else {
        return Ok(());
    };
    start_show_pipe_server();
    if let Ok(exe_path) = std::env::current_exe() {
        let _ = std::fs::remove_file(format!("{}.old", exe_path.display()));
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("CastHyast")
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_transparent(true)
        .with_active(false)
        .with_inner_size(egui::vec2(440.0, 108.0));
    let saved = config::AppConfig::load();
    if let (Some(x), Some(y)) = (saved.window_x, saved.window_y) {
        if x >= -100.0 && y >= -50.0 {
            viewport = viewport.with_position(egui::pos2(x, y));
        }
    }
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "CastHyast",
        options,
        Box::new(|c| Ok(Box::new(ui::CastApp::new(c)))),
    )
}
