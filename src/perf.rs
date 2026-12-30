use crate::asr::ModelManager;
use egui::Context;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(crate) const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const SETTLE_TRIM_DELAY: Duration = Duration::from_secs(3);
const MODEL_IDLE_UNLOAD: Duration = Duration::from_secs(600);
const HIDDEN_LOGIC_INTERVAL: Duration = Duration::from_millis(250);

static WAKE_CTX: OnceLock<Context> = OnceLock::new();

pub(crate) fn register_wake_context(context: &Context) {
    let _ = WAKE_CTX.set(context.clone());
}

pub(crate) fn wake_egui() {
    if let Some(context) = WAKE_CTX.get() {
        context.request_repaint();
    }
}

pub(crate) fn request_anim(context: &Context) {
    context.request_repaint_after(FRAME_INTERVAL);
}

pub(crate) fn trim_working_set() {
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn SetProcessWorkingSetSize(
                process: *mut std::ffi::c_void,
                min_working_set_size: usize,
                max_working_set_size: usize,
            ) -> i32;
        }
        let handle = GetCurrentProcess();
        if !handle.is_null() {
            let _ = SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
        }
    }
}

pub struct MemoryHousekeeper {
    last_busy: Instant,
    needs_trim: bool,
    idle_cleaned: bool,
}

impl MemoryHousekeeper {
    pub fn new() -> Self {
        Self {
            last_busy: Instant::now(),
            needs_trim: false,
            idle_cleaned: false,
        }
    }

    pub fn hidden_tick_interval(&self) -> Duration {
        HIDDEN_LOGIC_INTERVAL
    }

    pub fn tick(
        &mut self,
        busy: bool,
        allow_unload: bool,
        models: &ModelManager,
        last_pcm: &mut Option<(Vec<i16>, u32)>,
    ) {
        if busy {
            self.last_busy = Instant::now();
            self.needs_trim = true;
            self.idle_cleaned = false;
            models.note_used();
            return;
        }
        if self.needs_trim && self.last_busy.elapsed() >= SETTLE_TRIM_DELAY {
            self.needs_trim = false;
            trim_working_set();
        }
        if allow_unload && !self.idle_cleaned && self.last_busy.elapsed() >= MODEL_IDLE_UNLOAD {
            self.idle_cleaned = true;
            *last_pcm = None;
            models.unload_idle_models();
        }
    }
}
