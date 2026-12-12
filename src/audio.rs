use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream};
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

pub struct Recorder {
    stream: Option<Stream>,
    samples: Arc<Mutex<Vec<i16>>>,
    levels: Arc<Mutex<VecDeque<f32>>>,
    sample_rate: u32,
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            stream: None,
            samples: Arc::new(Mutex::new(Vec::new())),
            levels: Arc::new(Mutex::new(VecDeque::new())),
            sample_rate: 16_000,
        }
    }

    pub fn start(&mut self) -> Result<(), String> {
        if self.stream.is_some() {
            return Ok(());
        }
        if let Ok(mut samples) = self.samples.lock() {
            samples.clear();
        }
        if let Ok(mut levels) = self.levels.lock() {
            levels.clear();
        }
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "Микрофон не найден".to_string())?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("Нет входной конфигурации микрофона: {e}"))?;
        self.sample_rate = supported.sample_rate();
        let channels = supported.channels() as usize;
        if channels == 0 {
            return Err("Некорректная конфигурация микрофона".to_string());
        }
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let samples = Arc::clone(&self.samples);
        let levels = Arc::clone(&self.levels);
        let stream = match format {
            SampleFormat::F32 => Self::build::<f32>(&device, config, channels, samples, levels),
            SampleFormat::I16 => Self::build::<i16>(&device, config, channels, samples, levels),
            SampleFormat::U16 => Self::build::<u16>(&device, config, channels, samples, levels),
            SampleFormat::I32 => Self::build::<i32>(&device, config, channels, samples, levels),
            SampleFormat::U32 => Self::build::<u32>(&device, config, channels, samples, levels),
            SampleFormat::F64 => Self::build::<f64>(&device, config, channels, samples, levels),
            other => Err(format!("Неподдерживаемый формат микрофона: {other:?}")),
        }?;
        stream
            .play()
            .map_err(|e| format!("Не удалось запустить запись: {e}"))?;
        self.stream = Some(stream);
        Ok(())
    }

    fn build<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        channels: usize,
        samples: Arc<Mutex<Vec<i16>>>,
        levels: Arc<Mutex<VecDeque<f32>>>,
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
                    let mut sum_sq = 0.0f32;
                    let mut count = 0usize;
                    let mut mono: Vec<i16> = Vec::with_capacity(data.len() / channels);
                    for chunk in data.chunks(channels) {
                        let mut sum = 0.0f32;
                        for sample in chunk {
                            sum += f32::from_sample(*sample);
                        }
                        let value = sum / chunk.len() as f32;
                        sum_sq += value * value;
                        count += 1;
                        mono.push((value.clamp(-1.0, 1.0) * 32_767.0) as i16);
                    }
                    if count > 0 {
                        let rms = (sum_sq / count as f32).sqrt().min(1.0);
                        if let Ok(mut levels) = levels.lock() {
                            levels.push_back(rms);
                            while levels.len() > 56 {
                                levels.pop_front();
                            }
                        }
                        if let Ok(mut buffer) = samples.lock() {
                            buffer.extend_from_slice(&mono);
                        }
                    }
                },
                move |error| {
                    eprintln!("Ошибка аудиопотока: {error}");
                },
                None,
            )
            .map_err(|e| format!("Не удалось открыть микрофон: {e}"))
    }

    pub fn finish_wav(&mut self) -> Result<Vec<u8>, String> {
        self.stream = None;
        let raw = self
            .samples
            .lock()
            .map(|mut samples| std::mem::take(&mut *samples))
            .unwrap_or_default();
        if raw.len() < 1_600 {
            return Err("Запись слишком короткая".to_string());
        }
        let pcm = resample(&raw, self.sample_rate, 16_000);
        encode_wav(&pcm)
    }

    pub fn discard(&mut self) {
        self.stream = None;
        if let Ok(mut samples) = self.samples.lock() {
            samples.clear();
        }
        if let Ok(mut levels) = self.levels.lock() {
            levels.clear();
        }
    }

    pub fn levels_snapshot(&self) -> Vec<f32> {
        self.levels
            .lock()
            .map(|levels| levels.iter().copied().collect())
            .unwrap_or_default()
    }
}

fn resample(input: &[i16], source_rate: u32, target_rate: u32) -> Vec<i16> {
    if source_rate == target_rate || source_rate == 0 || input.is_empty() {
        return input.to_vec();
    }
    let ratio = source_rate as f64 / target_rate as f64;
    let output_len = (input.len() as f64 / ratio).floor() as usize;
    let mut output = Vec::with_capacity(output_len);
    for index in 0..output_len {
        let position = index as f64 * ratio;
        let low = position.floor() as usize;
        let high = (low + 1).min(input.len() - 1);
        let fraction = (position - low as f64) as f32;
        let value = input[low] as f32 * (1.0 - fraction) + input[high] as f32 * fraction;
        output.push(value.round() as i16);
    }
    output
}

fn encode_wav(samples: &[i16]) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(&mut cursor, spec)
            .map_err(|e| format!("Не удалось собрать WAV: {e}"))?;
        for sample in samples {
            writer
                .write_sample(*sample)
                .map_err(|e| format!("Не удалось собрать WAV: {e}"))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("Не удалось собрать WAV: {e}"))?;
    }
    Ok(cursor.into_inner())
}
