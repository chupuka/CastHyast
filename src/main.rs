#![windows_subsystem = "windows"]

mod api;
mod asr;
mod audio;
mod config;
mod hotkey;
mod hotkey_capture;
mod mic_test;
mod net;
mod paste;
mod perf;
mod retry;
mod session;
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

#[cfg(windows)]
static ORIGINAL_WNDPROC: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[cfg(windows)]
pub(crate) static TEXT_INPUT_FOCUSED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
unsafe extern "system" fn card_wnd_proc(
    hwnd: win32::Handle,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match msg {
        0x0086 => return 1,
        0x0021 if !TEXT_INPUT_FOCUSED.load(std::sync::atomic::Ordering::SeqCst) => return 3,
        _ => {}
    }
    let original = ORIGINAL_WNDPROC.load(std::sync::atomic::Ordering::SeqCst);
    if original.is_null() {
        return 0;
    }
    win32::CallWindowProcW(original, hwnd, msg, wparam, lparam)
}

#[cfg(windows)]
pub static MAIN_WINDOW_HWND: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(windows)]
fn disable_dwm_window_frame(window: win32::Handle) {
    MAIN_WINDOW_HWND.store(window as usize, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        let mut style = win32::GetWindowLongPtrW(window, -16) as u32;
        style &= !0x00cf_0000u32;
        style |= 0x8000_0000u32 | 0x1000_0000u32;
        let _ = win32::SetWindowLongPtrW(window, -16, style as isize);
        let margins = [-1i32; 4];
        let _ = win32::DwmExtendFrameIntoClientArea(window, margins.as_ptr());
        let rgn = win32::CreateRectRgn(0, 0, 0, 0);
        if !rgn.is_null() {
            let blur = win32::DwmBlurBehind {
                dw_flags: 0x3,
                f_enable: 1,
                h_rgn_blur: rgn,
                f_transition_on_maximized: 0,
            };
            let _ = win32::DwmEnableBlurBehindWindow(window, &blur);
            let _ = win32::DeleteObject(rgn);
        }
        let border: u32 = 0xffff_fffe;
        let _ = win32::DwmSetWindowAttribute(
            window,
            34,
            &border as *const u32 as *const std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let corners: i32 = 2;
        let _ = win32::DwmSetWindowAttribute(
            window,
            33,
            &corners as *const i32 as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if ORIGINAL_WNDPROC
            .load(std::sync::atomic::Ordering::SeqCst)
            .is_null()
        {
            let replacement: win32::WndProc = card_wnd_proc;
            let previous = win32::SetWindowLongPtrW(window, -4, replacement as isize);
            if previous != 0 {
                ORIGINAL_WNDPROC.store(
                    previous as *mut std::ffi::c_void,
                    std::sync::atomic::Ordering::SeqCst,
                );
            }
        }
        let _ = win32::SetWindowPos(window, std::ptr::null_mut(), 0, 0, 0, 0, 0x0027);
    }
}

#[cfg(windows)]
pub(crate) fn init_window_frame() {
    let title = wide("CastHyast");
    for _ in 0..20 {
        let window = unsafe { win32::FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !window.is_null() {
            let mut pid = 0u32;
            unsafe {
                win32::GetWindowThreadProcessId(window, &mut pid);
            }
            if pid == std::process::id() {
                disable_dwm_window_frame(window);
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(not(windows))]
pub(crate) fn init_window_frame() {}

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
                crate::perf::wake_egui();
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

    pub type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

    #[repr(C)]
    pub struct DwmBlurBehind {
        pub dw_flags: u32,
        pub f_enable: i32,
        pub h_rgn_blur: Handle,
        pub f_transition_on_maximized: i32,
    }

    #[link(name = "gdi32")]
    extern "system" {
        pub fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> Handle;
        pub fn DeleteObject(object: Handle) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: Handle,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
        pub fn DwmExtendFrameIntoClientArea(hwnd: Handle, margins: *const i32) -> i32;
        pub fn DwmEnableBlurBehindWindow(hwnd: Handle, blur_behind: *const DwmBlurBehind) -> i32;
        pub fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
        pub fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
        pub fn SetWindowPos(
            hwnd: Handle,
            insert_after: Handle,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
        pub fn CallWindowProcW(
            previous: *mut c_void,
            hwnd: Handle,
            msg: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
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
        pub fn GetWindowThreadProcessId(window: Handle, process_id: *mut u32) -> u32;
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
    std::panic::set_hook(Box::new(|info| {
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_string()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            String::new()
        };
        let location = info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_default();
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let backtrace = std::backtrace::Backtrace::force_capture();
        let text = format!(
            "time: {secs}\nthread: {:?}\nmessage: {}\nlocation: {}\nbacktrace:\n{backtrace}\n\n",
            std::thread::current().id(),
            message,
            location
        );
        let exe_path = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("crash.log")));
        let written = exe_path
            .as_ref()
            .map(|path| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map(|mut file| {
                        let _ = std::io::Write::write_all(&mut file, text.as_bytes());
                    })
                    .is_ok()
            })
            .unwrap_or(false);
        if !written {
            let path = std::env::temp_dir().join("casthyast_crash.log");
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = std::io::Write::write_all(&mut file, text.as_bytes());
            }
        }
    }));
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
        .with_has_shadow(false)
        .with_active(false)
        .with_inner_size(egui::vec2(
            345.0 + ui::theme::CARD_MARGIN * 2.0,
            81.0 + ui::theme::CARD_MARGIN * 2.0,
        ));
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
        depth_buffer: 0,
        stencil_buffer: 0,
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: false,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "CastHyast",
        options,
        Box::new(|c| {
            init_window_frame();
            Ok(Box::new(ui::CastApp::new(c)))
        }),
    )
}
