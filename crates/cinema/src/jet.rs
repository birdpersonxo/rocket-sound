//! The movie jet: a turbine whine plus a hollow howl.
//!
//! A real turbine takes time to speed up and slow down. `spool` follows the
//! throttle lazily, so the whine climbs after ignition and winds down after
//! shutdown. That glide is the sound everyone knows from films.

use rocket_dsp::{
    filter::{HaystackFilter, StateFilter},
    noise::WhiteNoise,
    rumble::unit_gain,
    smooth::Smoothed,
};
use std::f64::consts::TAU;

/// Pitch (compared with the main tone) and loudness of each whine tone. The
/// slightly "wrong" ratios sound like metal; exact ones sound like an organ.
const WHINE: [(f64, f64); 4] = [(1.0, 1.0), (1.503, 0.5), (2.01, 0.35), (2.997, 0.15)];
const WHINE_LEVEL: f64 = 0.028;
const HOWL_LEVEL: f64 = 0.085;

pub struct Jet {
    sample_rate: f64,
    spool: Smoothed,
    noise: WhiteNoise,
    /// Slow random drift, so the pitch is never perfectly steady.
    drift: HaystackFilter,
    sides: [Side; 2],
}

#[derive(Default)]
struct Side {
    phases: [f64; WHINE.len()],
    howl_low: StateFilter,
    howl_high: StateFilter,
}

impl Jet {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            spool: Smoothed::new(0.0, 0.7, sample_rate),
            noise: WhiteNoise::new(0x1E7),
            drift: HaystackFilter::default(),
            sides: Default::default(),
        }
    }

    pub fn jump_to(&mut self, throttle: f64) {
        self.spool.jump_to(throttle);
    }

    pub fn next_frame(&mut self, throttle: f64, bigness: f64) -> [f64; 2] {
        let sr = self.sample_rate;
        let spool = self.spool.next_towards(throttle);
        let drift = self.drift.process(self.noise.next_sample(), 3.0, sr) * unit_gain(3.0, sr);

        // Smaller engines spin faster.
        let pitch = (1.0 / bigness.max(0.1)).sqrt().min(1.6) * (1.0 + 0.004 * drift);
        let whine_hz = (350.0 + 1_900.0 * spool.powf(1.5)) * pitch;
        let howl_hz = (160.0 + 480.0 * spool) * pitch;
        let flutter = (0.15 * drift).exp();

        let mut out = [0.0; 2];
        for (i, side) in self.sides.iter_mut().enumerate() {
            // The right side is a hair sharper: that spreads it wide.
            let detune = 1.0 + 0.0025 * i as f64;
            let mut whine = 0.0;
            for (phase, (ratio, amount)) in side.phases.iter_mut().zip(WHINE) {
                *phase = (*phase + whine_hz * ratio * detune / sr).fract();
                whine += (*phase * TAU).sin() * amount;
            }
            // A narrow filter makes noise almost sing, like wind over a pipe.
            let hiss = self.noise.next_sample();
            let howl = ring(&mut side.howl_low, hiss, howl_hz, sr)
                + 0.6 * ring(&mut side.howl_high, hiss, howl_hz * 2.4, sr);
            // The howl needs thrust; the whine lives on while the turbine turns.
            out[i] = whine * WHINE_LEVEL * spool + howl * HOWL_LEVEL * flutter * spool * throttle.sqrt();
        }
        out
    }
}

/// A band-pass much narrower than the haystack, with an RMS level of 1.
fn ring(filter: &mut StateFilter, input: f64, freq: f64, sample_rate: f64) -> f64 {
    let k = 0.18;
    let band = filter.process(input, freq, k, sample_rate).1 * k;
    // `unit_gain` is for the haystack's k = 2; the width scales with k.
    band * unit_gain(freq * k / 2.0, sample_rate)
}
