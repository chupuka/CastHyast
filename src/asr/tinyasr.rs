use crate::api::{self, WorkerEvent};
use crate::config::AppConfig;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const MODEL_URL: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-ru-uk.tzf.gz";
pub const VAD_URL: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz";
pub const LANGS: [&str; 2] = ["ru", "en"];
pub const FINAL_TIMEOUT_SECS: u64 = 45;

pub fn model_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("CastHyast").join("models");
        }
    }
    PathBuf::from(".").join("models")
}

pub fn model_path() -> PathBuf {
    model_dir().join("tinyasr-en-ru.tzf.gz")
}

pub fn vad_path() -> PathBuf {
    model_dir().join("silero_vad.onnx.gz")
}

fn part_path(final_path: &PathBuf) -> PathBuf {
    let mut name = final_path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    final_path.with_file_name(name)
}

pub fn model_present() -> bool {
    non_empty(&model_path()) && non_empty(&vad_path())
}

fn non_empty(path: &PathBuf) -> bool {
    std::fs::metadata(path).map(|meta| meta.is_file() && meta.len() > 0).unwrap_or(false)
}

pub fn to_16k(samples: &[i16], src_rate: u32) -> Vec<f32> {
    if src_rate == 0 || samples.is_empty() {
        return Vec::new();
    }
    if src_rate == 16_000 {
        return samples.iter().map(|sample| f32::from(*sample) / 32_768.0).collect();
    }
    let out_len = samples.len() * 16_000 / src_rate as usize;
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let pos = index as f64 * f64::from(src_rate) / 16_000.0;
        let base = pos.floor() as usize;
        let frac = (pos - base as f64) as f32;
        let a = f32::from(samples[base.min(samples.len() - 1)]) / 32_768.0;
        let next = (base + 1).min(samples.len() - 1);
        let b = f32::from(samples[next]) / 32_768.0;
        out.push(a + (b - a) * frac);
    }
    out
}

pub fn words_to_text(words: &[tinyasr::Word]) -> String {
    let mut text = String::new();
    for word in words {
        if word.text.is_empty() {
            continue;
        }
        if word.join {
            text.push_str(&word.text);
        } else {
            if !text.is_empty() && !text.ends_with(|ch: char| ch.is_whitespace()) {
                text.push(' ');
            }
            text.push_str(&word.text);
        }
    }
    text
}

const STATE_MISSING: u8 = 0;
const STATE_DOWNLOADING: u8 = 1;
const STATE_READY: u8 = 2;
const STATE_FAILED: u8 = 3;

#[derive(Clone, Debug)]
pub enum ModelStatus {
    Missing,
    Downloading { received: u64, total: u64 },
    Ready,
    Failed(String),
}

pub struct DownloadProgress {
    state: AtomicU8,
    received: AtomicU64,
    total: AtomicU64,
    error: Mutex<String>,
    cancel: AtomicBool,
}

impl DownloadProgress {
    fn new() -> Self {
        Self {
            state: AtomicU8::new(if model_present() { STATE_READY } else { STATE_MISSING }),
            received: AtomicU64::new(0),
            total: AtomicU64::new(0),
            error: Mutex::new(String::new()),
            cancel: AtomicBool::new(false),
        }
    }
}

pub struct ModelManager {
    preload_started: AtomicBool,
    handle: tokio::runtime::Handle,
    progress: Arc<DownloadProgress>,
    models: Mutex<Option<Arc<tinyasr::Models>>>,
}

impl ModelManager {
    pub fn new(handle: tokio::runtime::Handle) -> Self {
        Self {
            preload_started: AtomicBool::new(false),
            handle,
            progress: Arc::new(DownloadProgress::new()),
            models: Mutex::new(None),
        }
    }

    pub fn status(&self) -> ModelStatus {
        match self.progress.state.load(Ordering::Relaxed) {
            STATE_DOWNLOADING => ModelStatus::Downloading {
                received: self.progress.received.load(Ordering::Relaxed),
                total: self.progress.total.load(Ordering::Relaxed),
            },
            STATE_READY => {
                if model_present() {
                    ModelStatus::Ready
                } else {
                    ModelStatus::Missing
                }
            }
            STATE_FAILED => {
                let message = self.progress.error.lock().map(|guard| guard.clone()).unwrap_or_default();
                ModelStatus::Failed(message)
            }
            _ => ModelStatus::Missing,
        }
    }

    pub fn is_downloading(&self) -> bool {
        self.progress.state.load(Ordering::Relaxed) == STATE_DOWNLOADING
    }

    pub fn models_cached(&self) -> bool {
        self.models.lock().map(|guard| guard.is_some()).unwrap_or(false)
    }

    pub fn start_download(self: &Arc<Self>, config: AppConfig) {
        if self.is_downloading() {
            return;
        }
        self.progress.cancel.store(false, Ordering::Relaxed);
        self.progress.received.store(0, Ordering::Relaxed);
        self.progress.total.store(0, Ordering::Relaxed);
        if let Ok(mut guard) = self.progress.error.lock() {
            guard.clear();
        }
        self.progress.state.store(STATE_DOWNLOADING, Ordering::Relaxed);
        let progress = Arc::clone(&self.progress);
        let manager = Arc::clone(self);
        self.handle.spawn(async move {
            let result = download_with_fallback(&config, &progress).await;
            if progress.cancel.load(Ordering::Relaxed) {
                progress.state.store(STATE_MISSING, Ordering::Relaxed);
                return;
            }
            match result {
                Ok(()) => {
                    progress.state.store(STATE_READY, Ordering::Relaxed);
                    manager.preload_started.store(false, Ordering::Relaxed);
                    manager.spawn_preload();
                }
                Err(error) => {
                    if let Ok(mut guard) = progress.error.lock() {
                        *guard = error;
                    }
                    progress.state.store(STATE_FAILED, Ordering::Relaxed);
                }
            }
        });
    }

    pub fn delete_model(&self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(model_path());
        let _ = std::fs::remove_file(part_path(&model_path()));
        let _ = std::fs::remove_file(vad_path());
        let _ = std::fs::remove_file(part_path(&vad_path()));
        *self.models.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.preload_started.store(false, Ordering::Relaxed);
        self.progress.received.store(0, Ordering::Relaxed);
        self.progress.total.store(0, Ordering::Relaxed);
        self.progress.state.store(STATE_MISSING, Ordering::Relaxed);
    }

    pub fn spawn_preload(self: &Arc<Self>) {
        if self.models_cached() || self.is_downloading() || !model_present() {
            return;
        }
        if self.preload_started.swap(true, Ordering::Relaxed) {
            return;
        }
        let manager = Arc::clone(self);
        std::thread::spawn(move || {
            if manager.ensure_models().is_err() {
                manager.preload_started.store(false, Ordering::Relaxed);
            }
        });
    }

    pub fn ensure_models(&self) -> Result<Arc<tinyasr::Models>, String> {
        let mut cache = self.models.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(models) = cache.as_ref() {
            return Ok(Arc::clone(models));
        }
        let model_gz = std::fs::read(model_path()).map_err(|e| format!("Локальная модель не читается: {e}"))?;
        let vad_gz = std::fs::read(vad_path()).map_err(|e| format!("Файл VAD не читается: {e}"))?;
        let asr_bytes = decompress_gz(&model_gz)?;
        let vad_bytes = decompress_gz(&vad_gz)?;
        if asr_bytes.is_empty() || vad_bytes.is_empty() {
            return Err("Распакованные файлы модели пусты — скачайте модель заново".to_string());
        }
        let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tinyasr::Models::load(tinyasr::Files { asr: &asr_bytes, vad: &vad_bytes })
        }));
        let loaded = match loaded {
            Ok(result) => result,
            Err(payload) => return Err(format!("Сбой инициализации модели: {}", panic_text(payload))),
        };
        let mut models = loaded.map_err(|e| format!("Не удалось загрузить локальную модель: {e}"))?;
        let threads = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(4)
            .clamp(2, 6);
        models.set_threads(threads);
        let models = Arc::new(models);
        *cache = Some(Arc::clone(&models));
        Ok(models)
    }
}

fn decompress_gz(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 2 || bytes[0] != 0x1f || bytes[1] != 0x8b {
        return Ok(bytes.to_vec());
    }
    let mut decoder = flate2::read::GzDecoder::new(bytes);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Не удалось распаковать файл модели: {e}"))?;
    Ok(out)
}

async fn download_with_fallback(config: &AppConfig, progress: &Arc<DownloadProgress>) -> Result<(), String> {
    match api::build_download_client(config, true) {
        Ok(client) => match download_pair(&client, progress).await {
            Ok(()) => Ok(()),
            Err(error) => {
                if progress.cancel.load(Ordering::Relaxed) {
                    return Err(error);
                }
                let direct = api::build_download_client(config, false)?;
                download_pair(&direct, progress).await
            }
        },
        Err(error) => {
            let direct = api::build_download_client(config, false).map_err(|_| error)?;
            download_pair(&direct, progress).await
        }
    }
}

async fn download_pair(client: &reqwest::Client, progress: &Arc<DownloadProgress>) -> Result<(), String> {
    progress.received.store(0, Ordering::Relaxed);
    progress.total.store(0, Ordering::Relaxed);
    download_one(client, MODEL_URL, &model_path(), progress).await?;
    download_one(client, VAD_URL, &vad_path(), progress).await?;
    Ok(())
}

async fn download_one(client: &reqwest::Client, url: &str, final_path: &PathBuf, progress: &Arc<DownloadProgress>) -> Result<(), String> {
    let mut response = client.get(url).send().await.map_err(|e| format!("Загрузка модели не удалась: {}", api::error_chain(&e)))?;
    if !response.status().is_success() {
        return Err(format!("Сервер модели вернул {}", response.status()));
    }
    if let Some(total) = response.content_length() {
        progress.total.fetch_add(total, Ordering::Relaxed);
    }
    if let Some(parent) = final_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку моделей: {e}"))?;
    }
    let part = part_path(final_path);
    let mut file = std::fs::File::create(&part).map_err(|e| format!("Не удалось создать временный файл модели: {e}"))?;
    while let Some(chunk) = response.chunk().await.map_err(|e| format!("Загрузка модели оборвалась: {}", api::error_chain(&e)))? {
        if progress.cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("Загрузка модели отменена".to_string());
        }
        file.write_all(&chunk).map_err(|e| format!("Не удалось записать модель: {e}"))?;
        progress.received.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    drop(file);
    if progress.cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&part);
        return Err("Загрузка модели отменена".to_string());
    }
    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    std::fs::rename(&part, final_path).map_err(|e| format!("Не удалось завершить загрузку модели: {e}"))?;
    Ok(())
}

enum StreamCmd {
    Push(Vec<f32>),
    Finish(Vec<f32>),
    Cancel,
}

pub struct StreamHandle {
    tx: mpsc::Sender<StreamCmd>,
    sent: usize,
    last_poll: Instant,
}

impl StreamHandle {
    pub fn offer(&mut self, full: &[f32]) {
        if full.len() > self.sent {
            let _ = self.tx.send(StreamCmd::Push(full[self.sent..].to_vec()));
            self.sent = full.len();
            self.last_poll = Instant::now();
        }
    }

    pub fn sent_count(&self) -> usize {
        self.sent
    }

    pub fn due(&self) -> bool {
        self.last_poll.elapsed() >= std::time::Duration::from_millis(600)
    }

    pub fn finish(self, full_tail: Vec<f32>) {
        let _ = self.tx.send(StreamCmd::Finish(full_tail));
    }

    pub fn cancel(self) {
        let _ = self.tx.send(StreamCmd::Cancel);
    }
}

pub fn spawn_stream(
    manager: Arc<ModelManager>,
    mode: crate::config::TinyAsrMode,
    events: tokio::sync::mpsc::Sender<WorkerEvent>,
) -> StreamHandle {
    let (tx, rx) = mpsc::channel();
    let stage = match mode {
        crate::config::TinyAsrMode::Batch => "Этап «Пакетное распознавание аудио»",
        crate::config::TinyAsrMode::Stream => "Этап «Потоковый декод аудио»",
    };
    std::thread::spawn(move || {
        let fallback_events = events.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match mode {
            crate::config::TinyAsrMode::Batch => run_batch_pipeline(manager, rx, events),
            crate::config::TinyAsrMode::Stream => run_stream_pipeline(manager, rx, events),
        }));
        if let Err(payload) = result {
            let _ = fallback_events
                .blocking_send(WorkerEvent::Failed(stage_error(stage, panic_text(payload))));
        }
    });
    StreamHandle { tx, sent: 0, last_poll: Instant::now() }
}

fn stage_error(stage: &str, reason: impl std::fmt::Display) -> String {
    format!("{stage}: {reason}")
}

fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "внутренняя ошибка потока".to_string()
    }
}

fn drain_commands(
    rx: &mpsc::Receiver<StreamCmd>,
    first: StreamCmd,
) -> (Vec<f32>, Option<Vec<f32>>, bool) {
    let mut commands = vec![first];
    while let Ok(next) = rx.try_recv() {
        commands.push(next);
    }
    let mut merged_push = Vec::new();
    let mut finish_tail: Option<Vec<f32>> = None;
    let mut cancelled = false;
    for command in commands {
        match command {
            StreamCmd::Push(chunk) => merged_push.extend_from_slice(&chunk),
            StreamCmd::Finish(tail) => finish_tail = Some(tail),
            StreamCmd::Cancel => cancelled = true,
        }
    }
    (merged_push, finish_tail, cancelled)
}

fn load_models_stage(manager: &ModelManager) -> Result<Arc<tinyasr::Models>, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manager.ensure_models())) {
        Ok(Ok(models)) => Ok(models),
        Ok(Err(error)) => Err(stage_error("Этап «Подготовка модели TinyASR»", error)),
        Err(payload) => Err(stage_error("Этап «Подготовка модели TinyASR»", panic_text(payload))),
    }
}

fn run_batch_pipeline(
    manager: Arc<ModelManager>,
    rx: mpsc::Receiver<StreamCmd>,
    events: tokio::sync::mpsc::Sender<WorkerEvent>,
) {
    let mut audio: Vec<f32> = Vec::new();
    while let Ok(first) = rx.recv() {
        let (merged_push, finish_tail, cancelled) = drain_commands(&rx, first);
        if cancelled {
            return;
        }
        audio.extend_from_slice(&merged_push);
        let Some(tail) = finish_tail else {
            continue;
        };
        audio.extend_from_slice(&tail);
        let outcome = (|| -> Result<String, String> {
            let models = load_models_stage(&manager)?;
            let raw = run_batch_pass(&models, audio)?;
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Err(stage_error("Этап «Пакетное распознавание аудио»", "речь не распознана"))
            } else {
                Ok(trimmed.to_string())
            }
        })();
        let event = match outcome {
            Ok(text) => WorkerEvent::Done(text),
            Err(error) => WorkerEvent::Failed(error),
        };
        let _ = events.blocking_send(event);
        return;
    }
}

fn run_batch_pass(models: &Arc<tinyasr::Models>, audio: Vec<f32>) -> Result<String, String> {
    if audio.len() < 1600 {
        return Err(stage_error("Этап «Пакетное распознавание аудио»", "запись короче 0.1 с"));
    }
    let (tx, rx) = mpsc::channel();
    let models = Arc::clone(models);
    let spawned = std::thread::Builder::new()
        .name("tinyasr-batch-pass".to_string())
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                transcribe_batch(&models, &audio)
            }));
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        return Err(stage_error("Этап «Пакетное распознавание аудио»", "не удалось запустить поток распознавания"));
    }
    match rx.recv_timeout(Duration::from_secs(FINAL_TIMEOUT_SECS)) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(payload)) => Err(stage_error("Этап «Пакетное распознавание аудио»", panic_text(payload))),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(stage_error(
            "Этап «Пакетное распознавание аудио»",
            format!("превышен таймаут {FINAL_TIMEOUT_SECS} с"),
        )),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(stage_error(
            "Этап «Пакетное распознавание аудио»",
            "поток распознавания аварийно завершился",
        )),
    }
}

fn transcribe_batch(models: &tinyasr::Models, audio: &[f32]) -> String {
    let langs = ["ru", "en"];
    let mut transcription = tinyasr::Transcription::new(models, audio, &langs, 2);
    let mut words: Vec<tinyasr::Word> = Vec::new();
    for piece in transcription.by_ref() {
        words.extend(piece);
    }
    words_to_text(&words)
}

fn run_stream_pipeline(
    manager: Arc<ModelManager>,
    rx: mpsc::Receiver<StreamCmd>,
    events: tokio::sync::mpsc::Sender<WorkerEvent>,
) {
    let models = match load_models_stage(&manager) {
        Ok(models) => models,
        Err(error) => {
            let _ = events.blocking_send(WorkerEvent::Failed(error));
            return;
        }
    };
    let options = tinyasr::Options { beam: 1, low_cpu: true, ..Default::default() };
    let mut session = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        tinyasr::Session::new(&models, &LANGS, options)
    })) {
        Ok(session) => session,
        Err(payload) => {
            let _ = events.blocking_send(WorkerEvent::Failed(stage_error(
                "Этап «Создание потоковой сессии TinyASR»",
                panic_text(payload),
            )));
            return;
        }
    };
    let mut committed: Vec<tinyasr::Word> = Vec::new();
    let mut partial: Vec<tinyasr::Word> = Vec::new();
    while let Ok(first) = rx.recv() {
        let (merged_push, finish_tail, cancelled) = drain_commands(&rx, first);
        if cancelled {
            return;
        }
        if let Some(tail) = finish_tail {
            let mut tail_audio = merged_push;
            tail_audio.extend_from_slice(&tail);
            let finished = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if !tail_audio.is_empty() {
                    let batch = session.push(&tail_audio);
                    apply_stream_events(batch, &mut committed, &mut partial);
                }
                let final_batch = session.finish();
                apply_stream_events(final_batch, &mut committed, &mut partial);
                current_stream_text(&committed, &partial)
            }));
            let outcome = match finished {
                Ok(text) => {
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        Err(stage_error("Этап «Завершение потокового распознавания»", "речь не распознана"))
                    } else {
                        Ok(trimmed.to_string())
                    }
                }
                Err(payload) => Err(stage_error("Этап «Завершение потокового распознавания»", panic_text(payload))),
            };
            let event = match outcome {
                Ok(text) => WorkerEvent::Done(text),
                Err(error) => WorkerEvent::Failed(error),
            };
            let _ = events.blocking_send(event);
            return;
        }
        if merged_push.is_empty() {
            continue;
        }
        let pushed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            session.push(&merged_push)
        }));
        match pushed {
            Ok(batch) => {
                apply_stream_events(batch, &mut committed, &mut partial);
                let text = current_stream_text(&committed, &partial);
                if !text.trim().is_empty() {
                    let _ = events.try_send(WorkerEvent::Partial(text));
                }
            }
            Err(payload) => {
                let _ = events.blocking_send(WorkerEvent::Failed(stage_error(
                    "Этап «Потоковый декод аудио»",
                    panic_text(payload),
                )));
                return;
            }
        }
    }
}

fn apply_stream_events(
    batch: Vec<tinyasr::Event>,
    committed: &mut Vec<tinyasr::Word>,
    partial: &mut Vec<tinyasr::Word>,
) {
    for event in batch {
        match event {
            tinyasr::Event::Commit(words) => {
                committed.extend(words);
                partial.clear();
            }
            tinyasr::Event::Replace(words) => {
                *committed = words;
                partial.clear();
            }
            tinyasr::Event::Partial { open, tail } => {
                *partial = open;
                partial.extend(tail);
            }
            tinyasr::Event::Language(_) => {}
            tinyasr::Event::Eou { .. } => {}
        }
    }
}

fn current_stream_text(committed: &[tinyasr::Word], partial: &[tinyasr::Word]) -> String {
    let mut joined = committed.to_vec();
    joined.extend(partial.iter().cloned());
    words_to_text(&joined)
}
