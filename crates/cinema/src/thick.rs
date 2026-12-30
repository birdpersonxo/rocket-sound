//! Thickness, in two classic studio steps.
//!
//! **1. Saturation.** Push the bass through tanh(), a curve that flattens out:
//!
//! ```text
//! tanh(x) ≈ x - x³/3 + ...
//! ```
//!
//! Cubing a 40 Hz wave creates 120 Hz, then 200 Hz: new overtones. That warmth
//! makes bass sound bigger, and lets small speakers suggest it. Only the bass
//! goes through, so the crackle on top stays sharp.
//!
//! **2. Parallel compression.** Make a copy with the loud parts squashed, then
//! mix it *under* the original. Quiet moments get fuller while the peaks of the
//! original still punch through.

use rocket_dsp::{filter::StateFilter, smooth::Smoothed};

/// Above this level the compressor works. 0.05 is -26 dB.
const THRESHOLD: f64 = 0.05;
/// For every 5 dB above the threshold, let only 1 dB through.
const RATIO: f64 = 5.0;
const MAKE_UP: f64 = 2.0;
const DRIVE: f64 = 5.0;

pub struct Thick {
    sample_rate: f64,
    split: StateFilter,
    loudness: Smoothed,
    attack: Smoothed,
}

impl Thick {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            split: StateFilter::default(),
            loudness: Smoothed::new(0.0, 0.15, sample_rate),
            attack: Smoothed::new(0.0, 0.005, sample_rate),
        }
    }

    pub fn process(&mut self, x: f64, amount: f64) -> f64 {
        // 1. Mix saturated bass under the original. Dividing by DRIVE makes
        //    quiet sounds come out at the level they went in.
        let (bass, _, _) = self.split.process(x, 220.0, 2f64.sqrt(), self.sample_rate);
        let warm = x + (bass * DRIVE).tanh() / DRIVE * amount;

        // 2. Follow the loudness: jump up to peaks, sink back slowly.
        let level = warm.abs();
        let slow = self.loudness.next_towards(level);
        if level > slow {
            self.loudness.jump_to(level);
        }
        let level = self.attack.next_towards(slow.max(level)).max(1e-6);
        // In dB: output = threshold + (level - threshold) / ratio. As a
        // multiplier, that is (level / threshold)^(1/ratio - 1).
        let gain = (level / THRESHOLD).max(1.0).powf(1.0 / RATIO - 1.0);
        let squashed = warm * gain * MAKE_UP;

        warm + squashed * 0.8 * amount
    }
}
