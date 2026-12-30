//! A safety net: turns the volume down just before a peak that is too tall.
//!
//! It delays the sound by 5 ms, which lets it see peaks coming and ease the
//! volume down in time. Cutting the tops off instead would sound harsh.

/// Highest level that comes out. 0.98 is just under full scale.
const CEILING: f64 = 0.98;
const LOOK_AHEAD: f64 = 0.005;
/// Seconds to recover after a peak.
const RELEASE: f64 = 0.2;

pub struct Limiter {
    sound: Vec<[f64; 2]>,
    /// The gain each sample in `sound` needs to stay under the ceiling.
    needed: Vec<f64>,
    /// The last gains we chose; we use their average.
    chosen: Vec<f64>,
    at: usize,
    gain: f64,
    release_fraction: f64,
}

impl Limiter {
    pub fn new(sample_rate: f64) -> Self {
        let n = (LOOK_AHEAD * sample_rate) as usize;
        Self {
            sound: vec![[0.0; 2]; n],
            needed: vec![1.0; n],
            chosen: vec![1.0; n],
            at: 0,
            gain: 1.0,
            release_fraction: 1.0 - (-1.0 / (RELEASE * sample_rate)).exp(),
        }
    }

    /// How late the sound comes out, in samples.
    pub fn latency(&self) -> usize {
        self.sound.len()
    }

    pub fn clear(&mut self) {
        self.sound.fill([0.0; 2]);
        self.needed.fill(1.0);
        self.chosen.fill(1.0);
        self.gain = 1.0;
    }

    pub fn process(&mut self, frame: [f64; 2]) -> [f64; 2] {
        // Swap the newest sample in and the oldest one out.
        let out = std::mem::replace(&mut self.sound[self.at], frame);
        let out_needed = self.needed[self.at];
        let peak = frame[0].abs().max(frame[1].abs());
        self.needed[self.at] = (CEILING / peak.max(CEILING)).min(1.0);

        // Low enough for every peak we can see, but let go slowly.
        let lowest = self.needed.iter().fold(out_needed, |a, b| a.min(*b));
        self.gain = (self.gain + self.release_fraction * (1.0 - self.gain)).min(lowest);

        // The average turns sudden steps in gain into smooth ramps. By the time
        // a peak comes out, every gain in the average was chosen for it.
        self.chosen[self.at] = self.gain;
        let gain = self.chosen.iter().sum::<f64>() / self.chosen.len() as f64;

        self.at = (self.at + 1) % self.sound.len();
        [out[0] * gain, out[1] * gain]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_every_peak_and_leaves_quiet_sound_alone() {
        let mut limiter = Limiter::new(48_000.0);
        for i in 0..48_000 {
            let quiet = (i as f64 * 0.01).sin() * 0.5;
            let x = if i % 7_001 == 7_000 { 5.0 } else { quiet };
            let y = limiter.process([x, -x]);
            assert!(y[0].abs() <= CEILING + 1e-9, "sample {i}: {}", y[0]);
            if (240..7_000).contains(&i) {
                assert!((y[0] - ((i - 240) as f64 * 0.01).sin() * 0.5).abs() < 1e-9);
            }
        }
    }
}
