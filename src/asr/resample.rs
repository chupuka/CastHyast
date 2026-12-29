use std::f64::consts::PI;

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

pub struct SincResampler {
    from_rate: u32,
    identity: bool,
    up: usize,
    down: usize,
    half: usize,
    taps: usize,
    phases: usize,
    table: Vec<f32>,
    buf: Vec<f32>,
    base_index: u64,
    next_out: u64,
}

impl SincResampler {
    pub fn new(from_rate: u32, to_rate: u32) -> Self {
        let identity = from_rate == 0 || to_rate == 0 || from_rate == to_rate;
        let g = gcd(from_rate as u64, to_rate as u64).max(1);
        let up = ((to_rate as u64 / g) as usize).max(1);
        let down = ((from_rate as u64 / g) as usize).max(1);
        let cutoff = if from_rate > 0 && to_rate > 0 {
            (to_rate as f64 / from_rate as f64).min(1.0)
        } else {
            1.0
        };
        let half = (16.0 / cutoff).ceil() as usize;
        let taps = 2 * half;
        let phases = up.min(4096).max(1);
        let mut table = vec![0.0f32; phases * taps];
        for (ph, row) in table.chunks_exact_mut(taps).enumerate() {
            let frac = ph as f64 / up as f64;
            let mut norm = 0.0f64;
            let mut raw_w = vec![0.0f64; taps];
            for (j, w) in raw_w.iter_mut().enumerate() {
                let dist = (j as f64 - half as f64 + 1.0) - frac;
                let x = dist * cutoff;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { (PI * x).sin() / (PI * x) };
                let win = 0.5 + 0.5 * (PI * dist / half as f64).cos();
                *w = sinc * win.max(0.0);
                norm += *w;
            }
            for (slot, w) in row.iter_mut().zip(raw_w.iter()) {
                *slot = if norm > 0.0 { (*w / norm) as f32 } else { 0.0 };
            }
        }
        Self {
            from_rate,
            identity,
            up,
            down,
            half,
            taps,
            phases,
            table,
            buf: Vec::with_capacity(16_384),
            base_index: 0,
            next_out: 0,
        }
    }

    pub fn push(&mut self, raw: &[i16]) -> Vec<f32> {
        if self.from_rate == 0 || raw.is_empty() {
            return Vec::new();
        }
        self.buf.reserve(raw.len());
        for &sample in raw {
            self.buf.push(f32::from(sample) * (1.0 / 32_768.0));
        }
        if self.identity {
            self.base_index += self.buf.len() as u64;
            return std::mem::take(&mut self.buf);
        }
        self.emit(false)
    }

    pub fn finish(&mut self) -> Vec<f32> {
        if self.identity || self.buf.is_empty() {
            self.buf.clear();
            return Vec::new();
        }
        self.emit(true)
    }

    fn emit(&mut self, is_final: bool) -> Vec<f32> {
        let total_pushed = self.base_index + self.buf.len() as u64;
        let target_total = total_pushed * self.up as u64 / self.down as u64;
        let mut out = Vec::new();
        while self.next_out < target_total {
            let pos_up = self.next_out * self.down as u64;
            let center = (pos_up / self.up as u64) as i64;
            let ph = ((pos_up % self.up as u64) as usize * self.phases) / self.up;
            let start = center - self.half as i64 + 1;
            let end_excl = start + self.taps as i64;
            if !is_final && end_excl > total_pushed as i64 {
                break;
            }
            if is_final && center >= total_pushed as i64 {
                break;
            }
            let row = &self.table[ph * self.taps..(ph + 1) * self.taps];
            let start_local = start - self.base_index as i64;
            if start >= self.base_index as i64 && end_excl <= total_pushed as i64 {
                let ls = start_local as usize;
                let slice = &self.buf[ls..ls + self.taps];
                let mut acc = 0.0f32;
                for (v, w) in slice.iter().zip(row.iter()) {
                    acc += v * w;
                }
                out.push(acc);
            } else {
                let mut acc = 0.0f32;
                let mut norm = 0.0f32;
                for j in 0..self.taps {
                    let idx = start + j as i64;
                    if idx >= self.base_index as i64 && idx < total_pushed as i64 {
                        let v = self.buf[(idx - self.base_index as i64) as usize];
                        acc += v * row[j];
                        norm += row[j];
                    }
                }
                out.push(if norm.abs() > 1e-9 { acc / norm } else { 0.0 });
            }
            self.next_out += 1;
        }
        let next_start = (self.next_out * self.down as u64 / self.up as u64) as i64 - self.half as i64 + 1;
        let drop_count = (next_start - self.base_index as i64).max(0) as usize;
        if drop_count > 0 && drop_count <= self.buf.len() {
            self.buf.drain(..drop_count);
            self.base_index += drop_count as u64;
        }
        out
    }
}
