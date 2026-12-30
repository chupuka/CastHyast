use crate::api::{self, WorkerEvent};
use crate::config::AppConfig;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const MODEL_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-ru-uk.tzf.gz";
pub const VAD_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz";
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
    model_dir().join("tinyasr-en-ru.tzf")
}

fn model_archive_path() -> PathBuf {
    model_dir().join("tinyasr-en-ru.tzf.gz")
}

pub fn vad_path() -> PathBuf {
    model_dir().join("silero_vad.onnx")
}

fn vad_archive_path() -> PathBuf {
    model_dir().join("silero_vad.onnx.gz")
}

fn part_path(final_path: &Path) -> PathBuf {
    let mut name = final_path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    final_path.with_file_name(name)
}

pub fn model_present() -> bool {
    (non_empty(&model_path()) || non_empty(&model_archive_path()))
        && (non_empty(&vad_path()) || non_empty(&vad_archive_path()))
}

pub(crate) fn non_empty(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false)
}

pub(crate) fn unpack_gz_file(archive: &Path, raw: &Path) -> Result<PathBuf, String> {
    if let Some(parent) = raw.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку моделей: {e}"))?;
    }
    let part = part_path(raw);
    let _ = std::fs::remove_file(&part);
    let src = std::fs::File::open(archive).map_err(|e| format!("Архив модели не читается: {e}"))?;
    let mut decoder = flate2::read::GzDecoder::new(src);
    let mut dst = std::fs::File::create(&part)
        .map_err(|e| format!("Не удалось создать файл распаковки модели: {e}"))?;
    match std::io::copy(&mut decoder, &mut dst) {
        Ok(size) if size > 0 => {
            if let Err(error) = dst.flush() {
                drop(dst);
                let _ = std::fs::remove_file(&part);
                return Err(format!(
                    "Не удалось сохранить распакованную модель: {error}"
                ));
            }
        }
        Ok(_) => {
            drop(dst);
            let _ = std::fs::remove_file(&part);
            return Err("Распакованный файл модели пуст".to_string());
        }
        Err(error) => {
            drop(dst);
            let _ = std::fs::remove_file(&part);
            return Err(format!("Не удалось распаковать файл модели: {error}"));
        }
    }
    drop(dst);
    if raw.exists() {
        std::fs::remove_file(raw)
            .map_err(|e| format!("Не удалось заменить старый файл модели: {e}"))?;
    }
    if let Err(error) = std::fs::rename(&part, raw) {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "Не удалось сохранить распакованную модель: {error}"
        ));
    }
    let _ = std::fs::remove_file(archive);
    Ok(raw.to_path_buf())
}

pub(crate) fn ensure_raw_file(raw: &Path, archive: &Path) -> Result<PathBuf, String> {
    if non_empty(raw) {
        return Ok(raw.to_path_buf());
    }
    if !non_empty(archive) {
        return Err(format!("Файл модели не найден: {}", raw.display()));
    }
    unpack_gz_file(archive, raw)
}

pub(crate) fn ensure_vad_raw() -> Result<PathBuf, String> {
    ensure_raw_file(&vad_path(), &vad_archive_path())
}

fn warmup_models(models: &tinyasr::Models) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = tinyasr::Options {
            beam: 1,
            low_cpu: true,
            ..Default::default()
        };
        let mut session = tinyasr::Session::new(models, &["ru"], options);
        let mut audio = vec![0.0f32; 19_200];
        for (i, sample) in audio.iter_mut().enumerate() {
            let x = i as f32;
            *sample = (x * 0.017).sin() * 0.02 + (x * 0.113).cos() * 0.01;
        }
        let _ = session.push(&audio);
        let _ = session.finish();
    }));
}

fn words_to_text_iter<'a>(words: impl Iterator<Item = &'a tinyasr::Word>) -> String {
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

pub fn words_to_text(words: &[tinyasr::Word]) -> String {
    words_to_text_iter(words.iter())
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
            state: AtomicU8::new(if model_present() {
                STATE_READY
            } else {
                STATE_MISSING
            }),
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
    lid: Arc<crate::asr::lid::LidManager>,
    last_audio_ms: AtomicU64,
    last_infer_ms: AtomicU64,
    last_rtf_ready: AtomicBool,
    last_used: Mutex<Instant>,
}

impl ModelManager {
    pub fn new(handle: tokio::runtime::Handle) -> Self {
        Self {
            preload_started: AtomicBool::new(false),
            handle: handle.clone(),
            progress: Arc::new(DownloadProgress::new()),
            models: Mutex::new(None),
            lid: Arc::new(crate::asr::lid::LidManager::new(handle.clone())),
            last_audio_ms: AtomicU64::new(0),
            last_infer_ms: AtomicU64::new(0),
            last_rtf_ready: AtomicBool::new(false),
            last_used: Mutex::new(Instant::now()),
        }
    }

    pub fn last_rtf_text(&self) -> Option<String> {
        if !self.last_rtf_ready.load(Ordering::Relaxed) {
            return None;
        }
        let audio_ms = self.last_audio_ms.load(Ordering::Relaxed);
        let infer_ms = self.last_infer_ms.load(Ordering::Relaxed);
        Some(format!(
            "{:.1} с за {:.2} с",
            audio_ms as f64 / 1000.0,
            infer_ms as f64 / 1000.0
        ))
    }

    fn record_rtf(&self, audio_samples: usize, infer: Duration) {
        let audio_ms = (audio_samples as u64).saturating_mul(1000) / 16_000;
        let infer_ms = infer.as_millis().clamp(1, u64::MAX as u128) as u64;
        self.last_audio_ms.store(audio_ms, Ordering::Relaxed);
        self.last_infer_ms.store(infer_ms, Ordering::Relaxed);
        self.last_rtf_ready.store(true, Ordering::Relaxed);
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
                let message = self
                    .progress
                    .error
                    .lock()
                    .map(|guard| guard.clone())
                    .unwrap_or_default();
                ModelStatus::Failed(message)
            }
            _ => ModelStatus::Missing,
        }
    }

    pub fn is_downloading(&self) -> bool {
        self.progress.state.load(Ordering::Relaxed) == STATE_DOWNLOADING
    }

    pub fn lid_status(&self) -> crate::asr::lid::LidStatus {
        self.lid.status()
    }

    pub fn ensure_lid_background(&self, config: AppConfig) {
        self.lid.spawn_background(config);
    }

    pub fn models_cached(&self) -> bool {
        self.models
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    pub fn note_used(&self) {
        if let Ok(mut guard) = self.last_used.lock() {
            *guard = Instant::now();
        }
    }

    pub fn unload_idle_models(&self) {
        let removed = self.models.lock().ok().and_then(|mut guard| guard.take());
        self.preload_started.store(false, Ordering::Relaxed);
        if let Some(models) = removed {
            drop(models);
            self.lid.unload();
        }
        crate::perf::trim_working_set();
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
        self.progress
            .state
            .store(STATE_DOWNLOADING, Ordering::Relaxed);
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
        for path in [
            model_path(),
            model_archive_path(),
            vad_path(),
            vad_archive_path(),
        ] {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(part_path(&path));
        }
        *self.models.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.lid.remove();
        self.last_rtf_ready.store(false, Ordering::Relaxed);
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
        self.note_used();
        let mut cache = self.models.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(models) = cache.as_ref() {
            return Ok(Arc::clone(models));
        }
        let model_raw = ensure_raw_file(&model_path(), &model_archive_path())
            .map_err(|e| format!("Локальная модель не читается: {e}"))?;
        let vad_raw = ensure_vad_raw().map_err(|e| format!("Файл VAD не читается: {e}"))?;
        let asr_bytes =
            std::fs::read(&model_raw).map_err(|e| format!("Локальная модель не читается: {e}"))?;
        let vad_bytes =
            std::fs::read(&vad_raw).map_err(|e| format!("Файл VAD не читается: {e}"))?;
        if asr_bytes.is_empty() || vad_bytes.is_empty() {
            return Err("Файлы модели пусты — скачайте модель заново".to_string());
        }
        let loaded = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tinyasr::Models::load(tinyasr::Files {
                asr: &asr_bytes,
                vad: &vad_bytes,
            })
        }));
        drop(asr_bytes);
        drop(vad_bytes);
        let loaded = match loaded {
            Ok(result) => result,
            Err(payload) => {
                return Err(format!(
                    "Сбой инициализации модели: {}",
                    panic_text(payload)
                ))
            }
        };
        let mut models =
            loaded.map_err(|e| format!("Не удалось загрузить локальную модель: {e}"))?;
        let threads = std::thread::available_parallelism()
            .map(|count| (count.get() / 2).clamp(2, 4))
            .unwrap_or(4);
        models.set_threads(threads);
        warmup_models(&models);
        let models = Arc::new(models);
        *cache = Some(Arc::clone(&models));
        Ok(models)
    }
}

async fn download_with_fallback(
    config: &AppConfig,
    progress: &Arc<DownloadProgress>,
) -> Result<(), String> {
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

async fn download_pair(
    client: &reqwest::Client,
    progress: &Arc<DownloadProgress>,
) -> Result<(), String> {
    progress.received.store(0, Ordering::Relaxed);
    progress.total.store(0, Ordering::Relaxed);
    let model_archive = model_archive_path();
    download_one(client, MODEL_URL, &model_archive, progress).await?;
    unpack_gz_file(&model_archive, &model_path())?;
    let vad_archive = vad_archive_path();
    download_one(client, VAD_URL, &vad_archive, progress).await?;
    unpack_gz_file(&vad_archive, &vad_path())?;
    Ok(())
}

async fn download_one(
    client: &reqwest::Client,
    url: &str,
    final_path: &PathBuf,
    progress: &Arc<DownloadProgress>,
) -> Result<(), String> {
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Загрузка модели не удалась: {}", api::error_chain(&e)))?;
    if !response.status().is_success() {
        return Err(format!("Сервер модели вернул {}", response.status()));
    }
    if let Some(total) = response.content_length() {
        progress.total.fetch_add(total, Ordering::Relaxed);
    }
    if let Some(parent) = final_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку моделей: {e}"))?;
    }
    let part = part_path(final_path);
    let mut file = std::fs::File::create(&part)
        .map_err(|e| format!("Не удалось создать временный файл модели: {e}"))?;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Загрузка модели оборвалась: {}", api::error_chain(&e)))?
    {
        if progress.cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("Загрузка модели отменена".to_string());
        }
        file.write_all(&chunk)
            .map_err(|e| format!("Не удалось записать модель: {e}"))?;
        progress
            .received
            .fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    drop(file);
    if progress.cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&part);
        return Err("Загрузка модели отменена".to_string());
    }
    if final_path.exists() {
        let _ = std::fs::remove_file(final_path);
    }
    std::fs::rename(&part, final_path)
        .map_err(|e| format!("Не удалось завершить загрузку модели: {e}"))?;
    Ok(())
}

enum StreamCmd {
    Push(Vec<f32>),
    Finish(Vec<f32>),
    Cancel,
}

pub struct StreamHandle {
    tx: mpsc::Sender<StreamCmd>,
    resampler: Option<crate::asr::resample::SincResampler>,
    src_rate: u32,
    last_poll: Instant,
}

impl StreamHandle {
    fn resampler_for(&mut self, rate: u32) -> &mut crate::asr::resample::SincResampler {
        if self.src_rate != rate || self.resampler.is_none() {
            self.resampler = Some(crate::asr::resample::SincResampler::new(rate, 16_000));
            self.src_rate = rate;
        }
        self.resampler.as_mut().expect("ресемплер создан")
    }

    pub fn offer_raw(&mut self, raw: &[i16], rate: u32) {
        if !raw.is_empty() {
            let chunk = self.resampler_for(rate).push(raw);
            if !chunk.is_empty() {
                let _ = self.tx.send(StreamCmd::Push(chunk));
            }
        }
        self.last_poll = Instant::now();
    }

    pub fn due(&self) -> bool {
        self.last_poll.elapsed() >= Duration::from_millis(250)
    }

    pub fn finish(mut self, raw_tail: &[i16], rate: u32) {
        let mut tail = Vec::new();
        if !raw_tail.is_empty() {
            tail = self.resampler_for(rate).push(raw_tail);
        }
        if let Some(resampler) = self.resampler.as_mut() {
            tail.extend(resampler.finish());
        }
        let _ = self.tx.send(StreamCmd::Finish(tail));
    }

    pub fn cancel(self) {
        let _ = self.tx.send(StreamCmd::Cancel);
    }
}

pub fn spawn_stream(
    manager: Arc<ModelManager>,
    mode: crate::config::TinyAsrMode,
    lang: crate::config::TinyAsrLang,
    quality: crate::config::TinyAsrQuality,
    config: AppConfig,
    events: tokio::sync::mpsc::Sender<WorkerEvent>,
) -> StreamHandle {
    let (tx, rx) = mpsc::channel();
    let beam = quality.beam();
    let stage = match mode {
        crate::config::TinyAsrMode::Batch => "Этап «Пакетное распознавание аудио»",
        crate::config::TinyAsrMode::Stream => "Этап «Потоковый декод аудио»",
    };
    std::thread::spawn(move || {
        let fallback_events = events.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match mode {
            crate::config::TinyAsrMode::Batch => {
                run_batch_pipeline(manager, rx, lang, beam, config, events)
            }
            crate::config::TinyAsrMode::Stream => {
                run_stream_pipeline(manager, rx, lang, beam, config, events)
            }
        }));
        if let Err(payload) = result {
            let _ = fallback_events
                .blocking_send(WorkerEvent::Failed(stage_error(stage, panic_text(payload))));
        }
    });
    StreamHandle {
        tx,
        resampler: None,
        src_rate: 0,
        last_poll: Instant::now(),
    }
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
    let mut merged_push = Vec::new();
    let mut finish_tail: Option<Vec<f32>> = None;
    let mut cancelled = false;
    let mut command = first;
    loop {
        match command {
            StreamCmd::Push(chunk) => merged_push.extend_from_slice(&chunk),
            StreamCmd::Finish(tail) => finish_tail = Some(tail),
            StreamCmd::Cancel => cancelled = true,
        }
        match rx.try_recv() {
            Ok(next) => command = next,
            Err(_) => break,
        }
    }
    (merged_push, finish_tail, cancelled)
}

fn load_models_stage(manager: &ModelManager) -> Result<Arc<tinyasr::Models>, String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manager.ensure_models())) {
        Ok(Ok(models)) => Ok(models),
        Ok(Err(error)) => Err(stage_error("Этап «Подготовка модели TinyASR»", error)),
        Err(payload) => Err(stage_error(
            "Этап «Подготовка модели TinyASR»",
            panic_text(payload),
        )),
    }
}

fn resolve_auto_lang(
    manager: &ModelManager,
    config: &AppConfig,
    audio_16k: &[f32],
) -> Result<&'static str, String> {
    let lid = manager.lid.ensure_lid(config)?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::asr::lid::detect_ru_en(&lid, audio_16k)
    }))
    .map_err(|payload| stage_error("Этап «Определение языка tinylid»", panic_text(payload)))
}

fn run_batch_pipeline(
    manager: Arc<ModelManager>,
    rx: mpsc::Receiver<StreamCmd>,
    lang: crate::config::TinyAsrLang,
    beam: usize,
    config: AppConfig,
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
            let chosen_lang = match lang.code() {
                Some(code) => code,
                None => resolve_auto_lang(&manager, &config, &audio)?,
            };
            let models = load_models_stage(&manager)?;
            let audio_samples = audio.len();
            let started = Instant::now();
            let raw = run_batch_pass(&models, audio, chosen_lang, beam)?;
            manager.record_rtf(audio_samples, started.elapsed());
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                Err(stage_error(
                    "Этап «Пакетное распознавание аудио»",
                    "речь не распознана",
                ))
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

fn run_batch_pass(
    models: &Arc<tinyasr::Models>,
    audio: Vec<f32>,
    lang: &'static str,
    beam: usize,
) -> Result<String, String> {
    if audio.len() < 1600 {
        return Err(stage_error(
            "Этап «Пакетное распознавание аудио»",
            "запись короче 0.1 с",
        ));
    }
    let (tx, rx) = mpsc::channel();
    let models = Arc::clone(models);
    let spawned = std::thread::Builder::new()
        .name("tinyasr-batch-pass".to_string())
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                transcribe_batch(&models, &audio, lang, beam)
            }));
            let _ = tx.send(result);
        });
    if spawned.is_err() {
        return Err(stage_error(
            "Этап «Пакетное распознавание аудио»",
            "не удалось запустить поток распознавания",
        ));
    }
    match rx.recv_timeout(Duration::from_secs(FINAL_TIMEOUT_SECS)) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(payload)) => Err(stage_error(
            "Этап «Пакетное распознавание аудио»",
            panic_text(payload),
        )),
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

fn transcribe_batch(models: &tinyasr::Models, audio: &[f32], lang: &str, beam: usize) -> String {
    let langs = [lang];
    let mut transcription = tinyasr::Transcription::new(models, audio, &langs, beam);
    let mut words: Vec<tinyasr::Word> = Vec::new();
    for piece in transcription.by_ref() {
        words.extend(piece);
    }
    words_to_text(&words)
}

fn make_stream_session<'m>(
    models: &'m tinyasr::Models,
    lang: &'static str,
    beam: usize,
) -> Result<tinyasr::Session<'m>, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = tinyasr::Options {
            beam,
            low_cpu: true,
            ..Default::default()
        };
        tinyasr::Session::new(models, &[lang], options)
    }))
    .map_err(|payload| {
        stage_error(
            "Этап «Создание потоковой сессии TinyASR»",
            panic_text(payload),
        )
    })
}

fn stream_push(
    session: &mut tinyasr::Session<'_>,
    audio: &[f32],
    committed: &mut Vec<tinyasr::Word>,
    partial: &mut Vec<tinyasr::Word>,
) -> Result<String, String> {
    if audio.is_empty() {
        return Ok(current_stream_text(committed, partial));
    }
    let batch = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.push(audio)))
        .map_err(|payload| stage_error("Этап «Потоковый декод аудио»", panic_text(payload)))?;
    apply_stream_events(batch, committed, partial);
    Ok(current_stream_text(committed, partial))
}

fn run_stream_pipeline(
    manager: Arc<ModelManager>,
    rx: mpsc::Receiver<StreamCmd>,
    lang: crate::config::TinyAsrLang,
    beam: usize,
    config: AppConfig,
    events: tokio::sync::mpsc::Sender<WorkerEvent>,
) {
    let models = match load_models_stage(&manager) {
        Ok(models) => models,
        Err(error) => {
            let _ = events.blocking_send(WorkerEvent::Failed(error));
            return;
        }
    };
    let mut session: Option<tinyasr::Session<'_>> = match lang.code() {
        Some(code) => match make_stream_session(&models, code, beam) {
            Ok(session) => Some(session),
            Err(error) => {
                let _ = events.blocking_send(WorkerEvent::Failed(error));
                return;
            }
        },
        None => None,
    };
    let mut startup_audio: Vec<f32> = Vec::new();
    let mut committed: Vec<tinyasr::Word> = Vec::new();
    let mut partial: Vec<tinyasr::Word> = Vec::new();
    let mut infer_time = Duration::ZERO;
    let mut total_samples = 0usize;

    while let Ok(first) = rx.recv() {
        let (merged_push, finish_tail, cancelled) = drain_commands(&rx, first);
        if cancelled {
            return;
        }
        let is_finish = finish_tail.is_some();
        let mut incoming = merged_push;
        if let Some(tail) = finish_tail {
            incoming.extend_from_slice(&tail);
        }

        if session.is_none() {
            startup_audio.extend_from_slice(&incoming);
            if !is_finish && startup_audio.len() < 19_200 {
                continue;
            }
            let chosen_lang = match resolve_auto_lang(&manager, &config, &startup_audio) {
                Ok(code) => code,
                Err(error) => {
                    let _ = events.blocking_send(WorkerEvent::Failed(error));
                    return;
                }
            };
            session = match make_stream_session(&models, chosen_lang, beam) {
                Ok(session) => Some(session),
                Err(error) => {
                    let _ = events.blocking_send(WorkerEvent::Failed(error));
                    return;
                }
            };
            let push_started = Instant::now();
            let text = stream_push(
                session.as_mut().expect("сессия только что создана"),
                &startup_audio,
                &mut committed,
                &mut partial,
            );
            infer_time += push_started.elapsed();
            total_samples += startup_audio.len();
            startup_audio.clear();
            match text {
                Ok(text) => {
                    manager.record_rtf(total_samples, infer_time);
                    if !is_finish {
                        if !text.trim().is_empty() {
                            let _ = events.try_send(WorkerEvent::Partial(text));
                        }
                        continue;
                    }
                }
                Err(error) => {
                    let _ = events.blocking_send(WorkerEvent::Failed(error));
                    return;
                }
            }
        } else {
            let push_started = Instant::now();
            let text = stream_push(
                session.as_mut().expect("сессия существует"),
                &incoming,
                &mut committed,
                &mut partial,
            );
            infer_time += push_started.elapsed();
            total_samples += incoming.len();
            match text {
                Ok(text) => {
                    manager.record_rtf(total_samples, infer_time);
                    if !is_finish {
                        if !text.trim().is_empty() {
                            let _ = events.try_send(WorkerEvent::Partial(text));
                        }
                        continue;
                    }
                }
                Err(error) => {
                    let _ = events.blocking_send(WorkerEvent::Failed(error));
                    return;
                }
            }
        }

        let fin_started = Instant::now();
        let finished = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let final_batch = session.as_mut().expect("сессия для завершения").finish();
            apply_stream_events(final_batch, &mut committed, &mut partial);
            current_stream_text(&committed, &partial)
        }));
        infer_time += fin_started.elapsed();
        let outcome = match finished {
            Ok(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    Err(stage_error(
                        "Этап «Завершение потокового распознавания»",
                        "речь не распознана",
                    ))
                } else {
                    manager.record_rtf(total_samples, infer_time);
                    Ok(trimmed.to_string())
                }
            }
            Err(payload) => Err(stage_error(
                "Этап «Завершение потокового распознавания»",
                panic_text(payload),
            )),
        };
        let event = match outcome {
            Ok(text) => WorkerEvent::Done(text),
            Err(error) => WorkerEvent::Failed(error),
        };
        let _ = events.blocking_send(event);
        return;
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
    words_to_text_iter(committed.iter().chain(partial.iter()))
}
