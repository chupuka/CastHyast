mod buffer;

use buffer::AudioBuffer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

pub enum AudioCmd {
    Start {
        ack: mpsc::Sender<Result<(), String>>,
        device: String,
    },
    StopTake {
        ack: mpsc::Sender<(Vec<i16>, u32)>,
    },
    Cancel,
}

pub struct Recorder {
    tx: mpsc::Sender<AudioCmd>,
    level: Arc<AtomicU32>,
    raw_rms: Arc<AtomicU32>,
    stream_error: Arc<Mutex<Option<String>>>,
    start_ack: Option<mpsc::Receiver<Result<(), String>>>,
    samples: Arc<AudioBuffer>,
    sample_rate: Arc<AtomicU32>,
}

impl Recorder {
    pub fn new() -> Self {
        let level = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let raw_rms = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let stream_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel();
        let thread_level = Arc::clone(&level);
        let thread_rms = Arc::clone(&raw_rms);
        let thread_error = Arc::clone(&stream_error);
        let samples: Arc<AudioBuffer> = Arc::new(AudioBuffer::new());
        let thread_samples = Arc::clone(&samples);
        let sample_rate = Arc::new(AtomicU32::new(16_000));
        let thread_rate = Arc::clone(&sample_rate);
        std::thread::spawn(move || {
            run_loop(
                rx,
                thread_level,
                thread_rms,
                thread_error,
                thread_samples,
                thread_rate,
            )
        });
        Self {
            tx,
            level,
            raw_rms,
            stream_error,
            start_ack: None,
            samples,
            sample_rate,
        }
    }

    pub fn start(&mut self, device: &str) -> Result<(), String> {
        let (ack_tx, ack_rx) = mpsc::channel();
        self.tx
            .send(AudioCmd::Start {
                ack: ack_tx,
                device: device.to_string(),
            })
            .map_err(|_| "Аудиопоток недоступен".to_string())?;
        self.start_ack = Some(ack_rx);
        Ok(())
    }

    pub fn poll_start(&mut self) -> Option<Result<(), String>> {
        let receiver = self.start_ack.as_ref()?;
        match receiver.try_recv() {
            Ok(result) => {
                self.start_ack = None;
                Some(result)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.start_ack = None;
                None
            }
        }
    }

    pub fn discard(&mut self) {
        self.start_ack = None;
        let _ = self.tx.send(AudioCmd::Cancel);
    }

    pub fn take_delta(&self) -> Vec<i16> {
        self.samples.take_delta()
    }

    pub fn with_delta<R>(&self, f: impl FnOnce(&[i16]) -> R) -> R {
        self.samples.with_delta(f)
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Relaxed)
    }

    pub fn stop_take(&mut self) -> Result<(Vec<i16>, u32), String> {
        self.start_ack = None;
        let (ack_tx, ack_rx) = mpsc::channel();
        self.tx
            .send(AudioCmd::StopTake { ack: ack_tx })
            .map_err(|_| "Аудиопоток недоступен".to_string())?;
        ack_rx
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| "Аудиопоток недоступен".to_string())
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    pub fn raw_rms(&self) -> f32 {
        f32::from_bits(self.raw_rms.load(Ordering::Relaxed))
    }

    pub fn take_stream_error(&self) -> Option<String> {
        self.stream_error
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }
}

fn run_loop(
    rx: mpsc::Receiver<AudioCmd>,
    level: Arc<AtomicU32>,
    raw_rms: Arc<AtomicU32>,
    stream_error: Arc<Mutex<Option<String>>>,
    samples: Arc<AudioBuffer>,
    sample_rate: Arc<AtomicU32>,
) {
    let mut stream: Option<Stream> = None;
    while let Ok(command) = rx.recv() {
        match command {
            AudioCmd::Start { ack, device } => {
                if let Ok(mut guard) = stream_error.lock() {
                    *guard = None;
                }
                if stream.is_some() {
                    let _ = ack.send(Ok(()));
                    continue;
                }
                let mut rate = sample_rate.load(Ordering::Relaxed);
                match start_stream(
                    &samples,
                    &level,
                    &raw_rms,
                    &stream_error,
                    &mut rate,
                    &device,
                ) {
                    Ok(opened) => {
                        sample_rate.store(rate, Ordering::Relaxed);
                        stream = Some(opened);
                        let _ = ack.send(Ok(()));
                    }
                    Err(error) => {
                        level.store(0.0f32.to_bits(), Ordering::Relaxed);
                        raw_rms.store(0.0f32.to_bits(), Ordering::Relaxed);
                        let _ = ack.send(Err(error));
                    }
                }
            }
            AudioCmd::StopTake { ack } => {
                if let Some(active) = stream.take() {
                    drop(active);
                }
                level.store(0.0f32.to_bits(), Ordering::Relaxed);
                raw_rms.store(0.0f32.to_bits(), Ordering::Relaxed);
                let raw = samples.take_all();
                let _ = ack.send((raw, sample_rate.load(Ordering::Relaxed)));
            }
            AudioCmd::Cancel => {
                if let Some(active) = stream.take() {
                    drop(active);
                }
                level.store(0.0f32.to_bits(), Ordering::Relaxed);
                raw_rms.store(0.0f32.to_bits(), Ordering::Relaxed);
                if let Ok(mut guard) = stream_error.lock() {
                    *guard = None;
                }
                samples.clear();
            }
        }
    }
}

fn device_name_of(device: &cpal::Device) -> String {
    device
        .description()
        .map(|description| description.name().to_string())
        .unwrap_or_default()
}

pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for device in devices {
            let name = device_name_of(&device);
            if !name.trim().is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

fn start_stream(
    samples: &Arc<AudioBuffer>,
    level: &Arc<AtomicU32>,
    raw_rms: &Arc<AtomicU32>,
    stream_error: &Arc<Mutex<Option<String>>>,
    sample_rate: &mut u32,
    device_name: &str,
) -> Result<Stream, String> {
    let host = cpal::default_host();
    let named = if device_name.is_empty() {
        None
    } else {
        host.input_devices()
            .ok()
            .and_then(|mut devices| devices.find(|device| device_name_of(device) == device_name))
    };
    let device = named
        .or_else(|| host.default_input_device())
        .ok_or_else(|| "Микрофон не найден".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("Нет входной конфигурации микрофона: {e}"))?;
    *sample_rate = supported.sample_rate();
    samples.clear();
    level.store(0.0f32.to_bits(), Ordering::Relaxed);
    raw_rms.store(0.0f32.to_bits(), Ordering::Relaxed);
    let channels = supported.channels() as usize;
    if channels == 0 {
        return Err("Некорректная конфигурация микрофона".to_string());
    }
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    macro_rules! open_fmt {
        ($t:ty) => {
            build::<$t>(
                &device,
                config.clone(),
                channels,
                samples,
                level,
                raw_rms,
                stream_error,
            )
        };
    }
    let stream = match format {
        SampleFormat::F32 => open_fmt!(f32),
        SampleFormat::I16 => open_fmt!(i16),
        SampleFormat::U16 => open_fmt!(u16),
        SampleFormat::I32 => open_fmt!(i32),
        SampleFormat::U32 => open_fmt!(u32),
        SampleFormat::F64 => open_fmt!(f64),
        other => Err(format!("Неподдерживаемый формат микрофона: {other:?}")),
    }?;
    stream
        .play()
        .map_err(|e| format!("Не удалось запустить запись: {e}"))?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    samples: &Arc<AudioBuffer>,
    level: &Arc<AtomicU32>,
    raw_rms: &Arc<AtomicU32>,
    stream_error: &Arc<Mutex<Option<String>>>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut mono: Vec<i16> = Vec::with_capacity(4096);
    let callback_samples = Arc::clone(samples);
    let callback_level = Arc::clone(level);
    let callback_rms = Arc::clone(raw_rms);
    let error_level = Arc::clone(level);
    let error_rms = Arc::clone(raw_rms);
    let error_slot = Arc::clone(stream_error);
    device
        .build_input_stream(
            config,
            move |data: &[T], _info: &cpal::InputCallbackInfo| {
                let channels = channels.max(1);
                mono.clear();
                let mut sum_sq = 0.0f32;
                let mut count = 0usize;
                let mut peak = 0.0f32;
                for chunk in data.chunks(channels) {
                    let mut sum = 0.0f32;
                    for sample in chunk {
                        let value = f32::from_sample(*sample);
                        sum += value;
                        peak = peak.max(value.abs());
                    }
                    let value = sum / chunk.len() as f32;
                    sum_sq += value * value;
                    count += 1;
                    mono.push((value.clamp(-1.0, 1.0) * 32_767.0) as i16);
                }
                callback_samples.push_mono(&mono);
                if count > 0 {
                    let rms = (sum_sq / count as f32).sqrt().min(1.0);
                    callback_rms.store(rms.to_bits(), Ordering::Relaxed);
                    let lvl = if rms < 0.008 && peak < 0.02 {
                        0.0
                    } else {
                        (rms * 14.0).sqrt().clamp(0.0, 1.0)
                    };
                    callback_level.store(lvl.to_bits(), Ordering::Relaxed);
                }
            },
            move |error| {
                if matches!(
                    error.kind(),
                    ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
                ) {
                    return;
                }
                let message = match error.kind() {
                    ErrorKind::DeviceNotAvailable => "Микрофон отключён или недоступен".to_string(),
                    ErrorKind::DeviceBusy => "Микрофон занят другим приложением".to_string(),
                    ErrorKind::PermissionDenied => {
                        "Нет доступа к микрофону (проверьте разрешения Windows)".to_string()
                    }
                    ErrorKind::StreamInvalidated => "Параметры аудиопотока изменились".to_string(),
                    ErrorKind::HostUnavailable => "Аудиослужба Windows недоступна".to_string(),
                    _ => format!("Ошибка аудиопотока: {error}"),
                };
                if let Ok(mut guard) = error_slot.lock() {
                    *guard = Some(message);
                }
                error_level.store(0.0f32.to_bits(), Ordering::Relaxed);
                error_rms.store(0.0f32.to_bits(), Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| format!("Не удалось открыть микрофон: {e}"))
}

mod wav;

pub use wav::build_wav_blocking;
