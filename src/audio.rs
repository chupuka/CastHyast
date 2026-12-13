use crate::api::WorkerEvent;
use crate::config::Config;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream};
use std::borrow::Cow;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};

pub enum AudioCmd {
    Start {
        ack: mpsc::Sender<Result<(), String>>,
        device: String,
    },
    StopAndSend {
        config: Box<Config>,
        events: tokio::sync::mpsc::Sender<WorkerEvent>,
    },
    Cancel,
}

pub struct Recorder {
    tx: mpsc::Sender<AudioCmd>,
    level: Arc<AtomicU32>,
    start_ack: Option<mpsc::Receiver<Result<(), String>>>,
}

impl Recorder {
    pub fn new(handle: tokio::runtime::Handle) -> Self {
        let level = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let (tx, rx) = mpsc::channel();
        let thread_level = Arc::clone(&level);
        std::thread::spawn(move || run_loop(rx, handle, thread_level));
        Self {
            tx,
            level,
            start_ack: None,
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

    pub fn stop(
        &mut self,
        config: Config,
        events: tokio::sync::mpsc::Sender<WorkerEvent>,
    ) -> Result<(), String> {
        self.start_ack = None;
        self.tx
            .send(AudioCmd::StopAndSend {
                config: Box::new(config),
                events,
            })
            .map_err(|_| "Аудиопоток недоступен".to_string())
    }

    pub fn discard(&mut self) {
        self.start_ack = None;
        let _ = self.tx.send(AudioCmd::Cancel);
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
}

fn run_loop(rx: mpsc::Receiver<AudioCmd>, handle: tokio::runtime::Handle, level: Arc<AtomicU32>) {
    let samples: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::with_capacity(16_000 * 300)));
    let mut stream: Option<Stream> = None;
    let mut sample_rate: u32 = 16_000;
    while let Ok(command) = rx.recv() {
        match command {
            AudioCmd::Start { ack, device } => {
                if stream.is_some() {
                    let _ = ack.send(Ok(()));
                    continue;
                }
                match start_stream(&samples, &level, &mut sample_rate, &device) {
                    Ok(opened) => {
                        stream = Some(opened);
                        let _ = ack.send(Ok(()));
                    }
                    Err(error) => {
                        level.store(0.0f32.to_bits(), Ordering::Relaxed);
                        let _ = ack.send(Err(error));
                    }
                }
            }
            AudioCmd::StopAndSend { config, events } => {
                if let Some(active) = stream.take() {
                    drop(active);
                }
                level.store(0.0f32.to_bits(), Ordering::Relaxed);
                let raw = match samples.lock() {
                    Ok(mut locked) => std::mem::take(&mut *locked),
                    Err(_) => Vec::new(),
                };
                let config = *config;
                match build_wav_blocking(&raw, sample_rate) {
                    Ok(wav) => {
                        handle.spawn(async move {
                            crate::api::run(config, wav, events).await;
                        });
                    }
                    Err(error) => {
                        handle.spawn(async move {
                            let _ = events.send(WorkerEvent::Failed(error)).await;
                        });
                    }
                }
            }
            AudioCmd::Cancel => {
                if let Some(active) = stream.take() {
                    drop(active);
                }
                level.store(0.0f32.to_bits(), Ordering::Relaxed);
                if let Ok(mut locked) = samples.lock() {
                    locked.clear();
                }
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
    samples: &Arc<Mutex<Vec<i16>>>,
    level: &Arc<AtomicU32>,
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
    let needed = (*sample_rate as usize * 300).max(16_000 * 300);
    if let Ok(mut locked) = samples.lock() {
        locked.clear();
        if locked.capacity() < needed {
            *locked = Vec::with_capacity(needed);
        }
    }
    level.store(0.0f32.to_bits(), Ordering::Relaxed);
    let channels = supported.channels() as usize;
    if channels == 0 {
        return Err("Некорректная конфигурация микрофона".to_string());
    }
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
        SampleFormat::I16 => build::<i16>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
        SampleFormat::U16 => build::<u16>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
        SampleFormat::I32 => build::<i32>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
        SampleFormat::U32 => build::<u32>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
        SampleFormat::F64 => build::<f64>(
            &device,
            config,
            channels,
            Arc::clone(samples),
            Arc::clone(level),
        ),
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
    samples: Arc<Mutex<Vec<i16>>>,
    level: Arc<AtomicU32>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _info: &cpal::InputCallbackInfo| {
                let channels = channels.max(1);
                let mut buffer = samples.try_lock().ok();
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
                    if let Some(buffer) = buffer.as_mut() {
                        buffer.push((value.clamp(-1.0, 1.0) * 32_767.0) as i16);
                    }
                }
                if count > 0 {
                    let rms = (sum_sq / count as f32).sqrt().min(1.0);
                    let lvl = if rms < 0.008 && peak < 0.02 {
                        0.0
                    } else {
                        (rms * 14.0).sqrt().clamp(0.0, 1.0)
                    };
                    level.store(lvl.to_bits(), Ordering::Relaxed);
                }
            },
            move |error| eprintln!("Ошибка аудиопотока: {error}"),
            None,
        )
        .map_err(|e| format!("Не удалось открыть микрофон: {e}"))
}

pub fn build_wav_blocking(raw: &[i16], source_rate: u32) -> Result<Vec<u8>, String> {
    if raw.len() < 1_600 {
        return Err("Запись слишком короткая".to_string());
    }
    let pcm = if source_rate == 16_000 || source_rate == 0 {
        Cow::Borrowed(raw)
    } else {
        Cow::Owned(resample(raw, source_rate, 16_000))
    };
    Ok(encode_wav(&pcm))
}

fn resample(input: &[i16], source_rate: u32, target_rate: u32) -> Vec<i16> {
    let ratio = source_rate as f64 / target_rate as f64;
    let output_len = (input.len() as f64 / ratio).floor() as usize;
    let mut output = Vec::with_capacity(output_len);
    for index in 0..output_len {
        let position = index as f64 * ratio;
        let low = position.floor() as usize;
        let high = (low + 1).min(input.len() - 1);
        let fraction = (position - low as f64) as f32;
        output.push(
            (input[low] as f32 * (1.0 - fraction) + input[high] as f32 * fraction).round() as i16,
        );
    }
    output
}

fn encode_wav(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&32_000u32.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}
