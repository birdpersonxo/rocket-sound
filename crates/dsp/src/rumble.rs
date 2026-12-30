//! Rumble: deep bass that heaves and rolls instead of staying steady.
//!
//! It is the same haystack noise, tuned very low, with its loudness pushed up
//! and down by a second, extremely slow noise.

use crate::{filter::HaystackFilter, noise::WhiteNoise};
use std::f64::consts::PI;

/// Where the rumble sits, in Hz. Low enough to feel, high enough for a
/// cinema subwoofer to play.
const RUMBLE_HZ: f64 = 38.0;
/// How fast it heaves, in Hz: a few swells per second.
const HEAVE_HZ: f64 = 2.0;
/// How strongly it heaves. 0 = steady.
const HEAVE_DEPTH: f64 = 0.35;

pub struct Rumble {
    noise: WhiteNoise,
    deep: HaystackFilter,
    slow: HaystackFilter,
}

impl Rumble {
    pub fn new(seed: u64) -> Self {
        Self {
            noise: WhiteNoise::new(seed),
            deep: HaystackFilter::default(),
            slow: HaystackFilter::default(),
        }
    }

    /// Next sample, with an average (RMS) level of 1.
    pub fn next_sample(&mut self, sample_rate: f64) -> f64 {
        let deep = self.deep.process(self.noise.next_sample(), RUMBLE_HZ, sample_rate)
            * unit_gain(RUMBLE_HZ, sample_rate);
        let slow = self.slow.process(self.noise.next_sample(), HEAVE_HZ, sample_rate)
            * unit_gain(HEAVE_HZ, sample_rate);

        // exp() keeps the loudness above zero and makes swells sound even up
        // and down. The average of exp(2·d·slow) is exp(2·d²), so divide it out.
        let heave = (HEAVE_DEPTH * slow - HEAVE_DEPTH * HEAVE_DEPTH).exp();
        deep * heave
    }
}

/// A low band-pass keeps only a thin slice of the noise, so it comes out
/// quiet. This is the gain that brings it back to an RMS level of 1:
///
/// * noise power is spread evenly over 0..sample_rate/2
/// * the haystack passes as much as a perfect box π·f_peak Hz wide
/// * so power out = variance · π·f_peak / (sample_rate/2)
pub fn unit_gain(f_peak: f64, sample_rate: f64) -> f64 {
    let power = WhiteNoise::VARIANCE * PI * f_peak / (sample_rate / 2.0);
    1.0 / power.sqrt()
}
