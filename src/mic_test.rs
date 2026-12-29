use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

enum TestCmd {
    Start(String),
    Stop,
}

pub struct MicTester {
    tx: Option<mpsc::Sender<TestCmd>>,
    level: Arc<AtomicU32>,
    active: Arc<AtomicBool>,
    smooth: f32,
    started_at: Option<Instant>,
    last_poll: Option<Instant>,
}

impl Default for MicTester {
    fn default() -> Self {
        Self {
            tx: None,
            level: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            active: Arc::new(AtomicBool::new(false)),
            smooth: 0.0,
            started_at: None,
            last_poll: None,
        }
    }
}

impl MicTester {
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn level(&self) -> f32 {
        self.smooth
    }

    pub fn start(&mut self, device: &str) {
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            let level = Arc::clone(&self.level);
            let active = Arc::clone(&self.active);
            std::thread::spawn(move || run_loop(rx, level, active));
            self.tx = Some(tx);
        }
        self.level.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.active.store(true, Ordering::Relaxed);
        self.smooth = 0.0;
        self.started_at = Some(Instant::now());
        if let Some(tx) = &self.tx {
            let _ = tx.send(TestCmd::Start(device.to_string()));
        }
    }

    pub fn stop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
        self.level.store(0.0f32.to_bits(), Ordering::Relaxed);
        self.started_at = None;
        if let Some(tx) = &self.tx {
            let _ = tx.send(TestCmd::Stop);
        }
    }

    pub fn poll(&mut self) {
        let now = Instant::now();
        let dt = self
            .last_poll
            .replace(now)
            .map(|prev| now.duration_since(prev).as_secs_f32().clamp(0.001, 0.1))
            .unwrap_or(0.016);
        if self.is_active() {
            if self
                .started_at
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(10))
            {
                self.stop();
            }
            let raw = f32::from_bits(self.level.load(Ordering::Relaxed));
            let target = (raw * 2.5).clamp(0.0, 1.0);
            let coeff = if target > self.smooth { 0.35 } else { 0.12 };
            self.smooth += (target - self.smooth) * coeff * (dt * 60.0).min(2.0);
        } else {
            self.smooth *= 0.8;
            if self.smooth < 0.002 {
                self.smooth = 0.0;
            }
        }
    }
}

impl Drop for MicTester {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_loop(rx: mpsc::Receiver<TestCmd>, level: Arc<AtomicU32>, active: Arc<AtomicBool>) {
    let mut stream: Option<Stream> = None;
    loop {
        let command = if stream.is_some() {
            match rx.recv_timeout(Duration::from_secs(11)) {
                Ok(cmd) => Some(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };
        match command {
            Some(TestCmd::Start(device)) => {
                drop(stream.take());
                match open_stream(&device, &level) {
                    Ok(opened) => {
                        stream = Some(opened);
                        active.store(true, Ordering::Relaxed);
                    }
                    Err(_) => {
                        level.store(0.0f32.to_bits(), Ordering::Relaxed);
                        active.store(false, Ordering::Relaxed);
                    }
                }
            }
            Some(TestCmd::Stop) | None => {
                drop(stream.take());
                level.store(0.0f32.to_bits(), Ordering::Relaxed);
                active.store(false, Ordering::Relaxed);
            }
        }
    }
}

fn open_stream(device_name: &str, level: &Arc<AtomicU32>) -> Result<Stream, String> {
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
    let supported = device.default_input_config().map_err(|e| format!("{e}"))?;
    let channels = supported.channels() as usize;
    if channels == 0 {
        return Err("Некорректная конфигурация".to_string());
    }
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    macro_rules! open_fmt {
        ($t:ty) => {
            build_test::<$t>(&device, config.clone(), channels, Arc::clone(level))
        };
    }
    let stream = match format {
        SampleFormat::F32 => open_fmt!(f32),
        SampleFormat::I16 => open_fmt!(i16),
        SampleFormat::U16 => open_fmt!(u16),
        SampleFormat::I32 => open_fmt!(i32),
        SampleFormat::U32 => open_fmt!(u32),
        SampleFormat::F64 => open_fmt!(f64),
        _ => return Err("Формат не поддерживается".to_string()),
    }?;
    stream.play().map_err(|e| format!("{e}"))?;
    Ok(stream)
}

fn device_name_of(device: &cpal::Device) -> String {
    device
        .description()
        .map(|description| description.name().to_string())
        .unwrap_or_default()
}

fn build_test<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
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
                let ch = channels.max(1);
                let mut sum_sq = 0.0f32;
                let mut count = 0usize;
                for chunk in data.chunks(ch) {
                    let mut sum = 0.0f32;
                    for sample in chunk {
                        sum += f32::from_sample(*sample);
                    }
                    let value = sum / ch as f32;
                    sum_sq += value * value;
                    count += 1;
                }
                if count > 0 {
                    let rms = (sum_sq / count as f32).sqrt().min(1.0);
                    level.store(rms.to_bits(), Ordering::Relaxed);
                }
            },
            |_error| {},
            None,
        )
        .map_err(|e| format!("{e}"))
}
