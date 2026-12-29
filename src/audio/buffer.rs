use std::sync::{Mutex, MutexGuard};

struct Inner {
    history: Vec<i16>,
    delta: Vec<i16>,
}

pub struct AudioBuffer {
    inner: Mutex<Inner>,
}

impl AudioBuffer {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                history: Vec::with_capacity(48_000),
                delta: Vec::with_capacity(8_192),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push_mono(&self, mono: &[i16]) {
        if mono.is_empty() {
            return;
        }
        let mut guard = self.lock();
        guard.history.extend_from_slice(mono);
        guard.delta.extend_from_slice(mono);
    }

    pub fn take_delta(&self) -> Vec<i16> {
        let mut guard = self.lock();
        std::mem::take(&mut guard.delta)
    }

    pub fn with_delta<R>(&self, f: impl FnOnce(&[i16]) -> R) -> R {
        let mut guard = self.lock();
        let delta = std::mem::take(&mut guard.delta);
        let len = delta.len();
        let mut spare = delta;
        drop(guard);
        let result = f(&spare[..len]);
        let mut guard = self.lock();
        spare.clear();
        guard.delta = spare;
        result
    }

    pub fn take_all(&self) -> Vec<i16> {
        let mut all = Vec::with_capacity(48_000 * 60);
        {
            let mut guard = self.lock();
            std::mem::swap(&mut guard.history, &mut all);
        }
        all
    }

    pub fn clear(&self) {
        let mut guard = self.lock();
        guard.history.clear();
        guard.delta.clear();
    }
}
