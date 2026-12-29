pub struct PauseTracker {
    total_secs: f32,
    in_voice: bool,
    voiced_seen: bool,
    silence_secs: f32,
}

impl Default for PauseTracker {
    fn default() -> Self {
        Self {
            total_secs: 0.0,
            in_voice: false,
            voiced_seen: false,
            silence_secs: 0.0,
        }
    }
}

impl PauseTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn feed(&mut self, rms: f32, duration_secs: f32) -> bool {
        self.total_secs += duration_secs;
        if rms >= 0.012 {
            self.in_voice = true;
        } else if rms < 0.007 {
            self.in_voice = false;
        }
        if self.in_voice {
            self.voiced_seen = true;
            self.silence_secs = 0.0;
        } else {
            self.silence_secs += duration_secs;
        }
        self.total_secs > 0.8 && self.voiced_seen && self.silence_secs >= 1.2
    }
}

pub fn rms_i16(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0f32;
    for &sample in samples {
        let v = f32::from(sample) * (1.0 / 32_768.0);
        sum_sq += v * v;
    }
    (sum_sq / samples.len() as f32).sqrt()
}
