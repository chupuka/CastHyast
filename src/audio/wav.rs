use std::borrow::Cow;

const WHISPER_SAMPLE_RATE: u32 = 16_000;
const WHISPER_CHANNELS: u16 = 1;
const WHISPER_BITS_PER_SAMPLE: u16 = 16;

pub fn build_wav_blocking(raw: &[i16], source_rate: u32) -> Result<Vec<u8>, String> {
    let pcm = if source_rate == WHISPER_SAMPLE_RATE || source_rate == 0 {
        Cow::Borrowed(raw)
    } else {
        Cow::Owned(resample(raw, source_rate, WHISPER_SAMPLE_RATE))
    };
    if pcm.len() < 1_600 {
        return Err("Запись слишком короткая".to_string());
    }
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
    let bytes_per_sample = (WHISPER_BITS_PER_SAMPLE / 8) as u32;
    let data_len = (samples.len() as u32) * bytes_per_sample;
    let block_align = WHISPER_CHANNELS * WHISPER_BITS_PER_SAMPLE / 8;
    let byte_rate = WHISPER_SAMPLE_RATE * block_align as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&WHISPER_CHANNELS.to_le_bytes());
    out.extend_from_slice(&WHISPER_SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&WHISPER_BITS_PER_SAMPLE.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}
