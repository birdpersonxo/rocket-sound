//! Reverb: thousands of echoes that blur into a sense of size.
//!
//! Eight delay lines feed back into each other (a "feedback delay network").
//! Each trip round, every echo splits into eight, so after a moment there are
//! too many to count. Each trip also loses a little level and treble, just as
//! sound does when it bounces off hills and buildings.

use rocket_dsp::filter::HighPass;

/// Seconds. No two share a simple ratio, so the echoes never line up.
const DELAYS: [f64; 8] = [0.0437, 0.0531, 0.0613, 0.0719, 0.0797, 0.0893, 0.0971, 0.1093];
/// Seconds until the echoes have faded by 60 dB.
const DECAY: f64 = 3.5;
/// The gap before the reverb starts. A bigger gap sounds like a bigger place.
const PRE_DELAY: f64 = 0.045;
const LEVEL: f64 = 0.7;

struct Delay {
    buffer: Vec<f64>,
    at: usize,
}

impl Delay {
    fn new(seconds: f64, sample_rate: f64) -> Self {
        Self { buffer: vec![0.0; (seconds * sample_rate) as usize], at: 0 }
    }
    /// The oldest sample.
    fn read(&self) -> f64 {
        self.buffer[self.at]
    }
    /// Replaces the oldest sample.
    fn write(&mut self, x: f64) {
        self.buffer[self.at] = if x.abs() < 1e-15 { 0.0 } else { x };
        self.at = (self.at + 1) % self.buffer.len();
    }
}

pub struct Space {
    pre_delay: Delay,
    /// Bass in a reverb turns to mud, so keep it out.
    high_pass: HighPass,
    lines: [Delay; 8],
    /// How much each line keeps per trip, for the same DECAY in all of them.
    keep: [f64; 8],
    /// Memory for the treble loss.
    dull: [f64; 8],
    dull_fraction: f64,
    sample_rate: f64,
}

impl Space {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            pre_delay: Delay::new(PRE_DELAY, sample_rate),
            high_pass: HighPass::default(),
            lines: DELAYS.map(|d| Delay::new(d, sample_rate)),
            // 60 dB is a factor of 1000 = 10³, spread over DECAY seconds.
            keep: DELAYS.map(|d| 10f64.powf(-3.0 * d / DECAY)),
            dull: [0.0; 8],
            dull_fraction: 1.0 - (-std::f64::consts::TAU * 4_500.0 / sample_rate).exp(),
            sample_rate,
        }
    }

    pub fn clear(&mut self) {
        for delay in self.lines.iter_mut().chain([&mut self.pre_delay]) {
            delay.buffer.fill(0.0);
        }
        self.dull = [0.0; 8];
        self.high_pass = HighPass::default();
    }

    pub fn process(&mut self, input: f64) -> [f64; 2] {
        let late = self.pre_delay.read();
        self.pre_delay.write(self.high_pass.process(input, 110.0, self.sample_rate));

        let mut echoes = [0.0; 8];
        for (i, line) in self.lines.iter().enumerate() {
            self.dull[i] += self.dull_fraction * (line.read() - self.dull[i]);
            if self.dull[i].abs() < 1e-15 {
                self.dull[i] = 0.0;
            }
            echoes[i] = self.dull[i] * self.keep[i];
        }
        // Even lines to the left, odd ones to the right.
        let left = echoes[0] - echoes[2] + echoes[4] - echoes[6];
        let right = echoes[1] - echoes[3] + echoes[5] - echoes[7];

        mix_all(&mut echoes);
        for (line, echo) in self.lines.iter_mut().zip(echoes) {
            line.write(late * 0.35 + echo);
        }
        [left * LEVEL, right * LEVEL]
    }
}

/// Spreads every value evenly over all eight without changing the total energy
/// (a "Hadamard matrix"): sums and differences of pairs, three times over.
fn mix_all(x: &mut [f64; 8]) {
    for step in [1, 2, 4] {
        for i in 0..8 {
            if i & step == 0 {
                (x[i], x[i + step]) = (x[i] + x[i + step], x[i] - x[i + step]);
            }
        }
    }
    for v in x {
        *v /= 8f64.sqrt();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_keeps_the_energy() {
        let mut x = [1.0, -2.0, 3.0, 0.5, 0.0, 7.0, -1.0, 2.0];
        let energy = |x: &[f64; 8]| x.iter().map(|v| v * v).sum::<f64>();
        let before = energy(&x);
        mix_all(&mut x);
        assert!((energy(&x) - before).abs() < 1e-9);
    }
}
