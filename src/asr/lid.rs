use crate::api;
use crate::asr::tinyasr::{ensure_raw_file, ensure_vad_raw, model_dir, non_empty, unpack_gz_file};
use crate::config::AppConfig;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

pub const LID_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/tinylid.bin.gz";

const LID_MISSING: u8 = 0;
const LID_DOWNLOADING: u8 = 1;
const LID_READY: u8 = 2;
const LID_FAILED: u8 = 3;

pub fn lid_path() -> PathBuf {
    model_dir().join("tinylid.bin")
}

fn lid_archive_path() -> PathBuf {
    model_dir().join("tinylid.bin.gz")
}

fn lid_part_path() -> PathBuf {
    let mut name = lid_archive_path()
        .file_name()
        .unwrap_or_default()
        .to_os_string();
    name.push(".part");
    lid_archive_path().with_file_name(name)
}

pub fn lid_present() -> bool {
    non_empty(&lid_path()) || non_empty(&lid_archive_path())
}

#[derive(Clone, Debug)]
pub enum LidStatus {
    Missing,
    Downloading { received: u64, total: u64 },
    Ready,
    Failed(String),
}

pub struct LidManager {
    model: Mutex<Option<Arc<tinyasr::lid::Model>>>,
    state: AtomicU8,
    received: AtomicU64,
    total: AtomicU64,
    running: AtomicBool,
    error: Mutex<String>,
    handle: tokio::runtime::Handle,
}

impl LidManager {
    pub fn new(handle: tokio::runtime::Handle) -> Self {
        Self {
            model: Mutex::new(None),
            state: AtomicU8::new(if lid_present() {
                LID_READY
            } else {
                LID_MISSING
            }),
            received: AtomicU64::new(0),
            total: AtomicU64::new(0),
            running: AtomicBool::new(false),
            error: Mutex::new(String::new()),
            handle,
        }
    }

    pub fn status(&self) -> LidStatus {
        match self.state.load(Ordering::Relaxed) {
            LID_DOWNLOADING => LidStatus::Downloading {
                received: self.received.load(Ordering::Relaxed),
                total: self.total.load(Ordering::Relaxed),
            },
            LID_READY => {
                if lid_present() || self.model.lock().map(|g| g.is_some()).unwrap_or(false) {
                    LidStatus::Ready
                } else {
                    LidStatus::Missing
                }
            }
            LID_FAILED => {
                let message = self.error.lock().map(|g| g.clone()).unwrap_or_default();
                LidStatus::Failed(message)
            }
            _ => LidStatus::Missing,
        }
    }

    pub fn spawn_background(self: &Arc<Self>, config: AppConfig) {
        if self.model.lock().map(|g| g.is_some()).unwrap_or(false) {
            return;
        }
        if self.state.load(Ordering::Relaxed) == LID_DOWNLOADING {
            return;
        }
        if self.running.swap(true, Ordering::Relaxed) {
            return;
        }
        let manager = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = manager.ensure_lid(&config);
            manager.running.store(false, Ordering::Relaxed);
        });
    }

    pub fn remove(&self) {
        *self.model.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = std::fs::remove_file(lid_path());
        let _ = std::fs::remove_file(lid_archive_path());
        let _ = std::fs::remove_file(lid_part_path());
        let _ = std::fs::remove_file(lid_archive_path().with_extension("part"));
        self.state.store(LID_MISSING, Ordering::Relaxed);
        self.received.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
    }

    pub fn unload(&self) {
        let removed = self.model.lock().ok().and_then(|mut guard| guard.take());
        if removed.is_some() {
            let next_state = if lid_present() {
                LID_READY
            } else {
                LID_MISSING
            };
            self.state.store(next_state, Ordering::Relaxed);
            drop(removed);
        }
    }

    pub fn ensure_lid(&self, config: &AppConfig) -> Result<Arc<tinyasr::lid::Model>, String> {
        {
            let guard = self.model.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(model) = guard.as_ref() {
                return Ok(Arc::clone(model));
            }
        }
        if !lid_present() {
            self.state.store(LID_DOWNLOADING, Ordering::Relaxed);
            self.received.store(0, Ordering::Relaxed);
            self.total.store(0, Ordering::Relaxed);
            if let Ok(mut err) = self.error.lock() {
                err.clear();
            }
            match self.handle.block_on(self.download_with_fallback(config)) {
                Ok(()) => {}
                Err(error) => {
                    if let Ok(mut slot) = self.error.lock() {
                        *slot = error.clone();
                    }
                    self.state.store(LID_FAILED, Ordering::Relaxed);
                    return Err(format!("Этап «Загрузка детектора языка tinylid»: {error}"));
                }
            }
        }
        let loaded = self.load_from_disk();
        match loaded {
            Ok(model) => {
                self.state.store(LID_READY, Ordering::Relaxed);
                Ok(model)
            }
            Err(error) => {
                if let Ok(mut slot) = self.error.lock() {
                    *slot = error.clone();
                }
                self.state.store(LID_FAILED, Ordering::Relaxed);
                Err(error)
            }
        }
    }

    fn load_from_disk(&self) -> Result<Arc<tinyasr::lid::Model>, String> {
        let lid_raw = ensure_raw_file(&lid_path(), &lid_archive_path())
            .map_err(|e| format!("Этап «Загрузка tinylid»: {e}"))?;
        let vad_raw =
            ensure_vad_raw().map_err(|e| format!("Этап «Загрузка VAD для tinylid»: {e}"))?;
        let lid_bytes = std::fs::read(&lid_raw)
            .map_err(|e| format!("Этап «Загрузка tinylid»: файл не читается: {e}"))?;
        let vad_bytes = std::fs::read(&vad_raw)
            .map_err(|e| format!("Этап «Загрузка VAD для tinylid»: файл не читается: {e}"))?;
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut model = tinyasr::lid::Model::from_bytes(&lid_bytes)
                .map_err(|e| format!("Этап «Инициализация tinylid»: {e}"))?;
            model
                .set_vad(&vad_bytes)
                .map_err(|e| format!("Этап «Подключение VAD к tinylid»: {e}"))?;
            model.set_threads(2);
            Ok(model)
        }));
        let model = match built {
            Ok(Ok(model)) => model,
            Ok(Err(error)) => return Err(error),
            Err(_) => {
                return Err("Этап «Инициализация tinylid»: внутренняя ошибка загрузки".to_string())
            }
        };
        drop(lid_bytes);
        drop(vad_bytes);
        let model = Arc::new(model);
        *self.model.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&model));
        Ok(model)
    }

    async fn download_with_fallback(&self, config: &AppConfig) -> Result<(), String> {
        match api::build_download_client(config, true) {
            Ok(client) => match self.download_to_disk(&client).await {
                Ok(()) => Ok(()),
                Err(_) => {
                    let direct = api::build_download_client(config, false)?;
                    self.download_to_disk(&direct).await
                }
            },
            Err(_) => {
                let direct = api::build_download_client(config, false)?;
                self.download_to_disk(&direct).await
            }
        }
    }

    async fn download_to_disk(&self, client: &reqwest::Client) -> Result<(), String> {
        let mut response = client
            .get(LID_URL)
            .send()
            .await
            .map_err(|e| format!("загрузка не удалась: {}", api::error_chain(&e)))?;
        if !response.status().is_success() {
            return Err(format!("сервер вернул {}", response.status()));
        }
        if let Some(total) = response.content_length() {
            self.total.store(total, Ordering::Relaxed);
        }
        if let Some(parent) = lid_path().parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("не удалось создать папку моделей: {e}"))?;
        }
        let final_path = lid_archive_path();
        let part = lid_part_path();
        let mut file = std::fs::File::create(&part)
            .map_err(|e| format!("не удалось создать временный файл: {e}"))?;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("обрыв загрузки: {}", api::error_chain(&e)))?
        {
            file.write_all(&chunk)
                .map_err(|e| format!("ошибка записи на диск: {e}"))?;
            self.received
                .fetch_add(chunk.len() as u64, Ordering::Relaxed);
        }
        drop(file);
        if final_path.exists() {
            let _ = std::fs::remove_file(&final_path);
        }
        std::fs::rename(&part, &final_path)
            .map_err(|e| format!("не удалось сохранить модель: {e}"))?;
        unpack_gz_file(&final_path, &lid_path())
            .map_err(|e| format!("не удалось распаковать модель: {e}"))?;
        Ok(())
    }
}

pub fn detect_ru_en(lid: &tinyasr::lid::Model, audio_16k: &[f32]) -> &'static str {
    let speech = lid.speech(audio_16k);
    let slice = speech.as_deref().unwrap_or(audio_16k);
    if slice.len() < 800 {
        return "ru";
    }
    let probs = lid.predict_parallel(slice, tinyasr::lid::Mode::Fast);
    let langs = lid.languages();
    let mut ru_p = -1.0f32;
    let mut en_p = -1.0f32;
    for (i, name) in langs.iter().enumerate() {
        let Some(p) = probs.get(i).copied() else {
            continue;
        };
        if name.as_str() == "ru" {
            ru_p = p;
        } else if name.as_str() == "en" {
            en_p = p;
        }
    }
    if en_p > ru_p {
        "en"
    } else {
        "ru"
    }
}
