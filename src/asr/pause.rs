use std::time::Instant;

pub struct PauseTracker {
    noise_floor: f32,
    total_secs: f32,
    in_voice: bool,
    voiced_seen: bool,
    silence_secs: f32,
    last_at: Option<Instant>,
}

impl Default for PauseTracker {
    fn default() -> Self {
        Self {
            noise_floor: 0.004,
            total_secs: 0.0,
            in_voice: false,
            voiced_seen: false,
            silence_secs: 0.0,
            last_at: None,
        }
    }
}

impl PauseTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn feed(&mut self, rms: f32, silence_limit_secs: f32) -> bool {
        let now = Instant::now();
        let dt = self
            .last_at
            .replace(now)
            .map(|prev| now.duration_since(prev).as_secs_f32().clamp(0.0, 0.25))
            .unwrap_or(0.016);
        self.total_secs += dt;
        if rms < self.noise_floor {
            self.noise_floor = self.noise_floor * 0.85 + rms * 0.15;
        } else {
            self.noise_floor = self.noise_floor * 0.995 + rms * 0.005;
        }
        let on_threshold = (self.noise_floor * 2.8).max(0.013);
        let off_threshold = (self.noise_floor * 1.9).max(0.009);
        if rms >= on_threshold {
            self.in_voice = true;
        } else if rms < off_threshold {
            self.in_voice = false;
        }
        if self.in_voice {
            self.voiced_seen = true;
            self.silence_secs = 0.0;
        } else {
            self.silence_secs += dt;
        }
        self.total_secs > 0.8 && self.voiced_seen && self.silence_secs >= silence_limit_secs
    }
}
