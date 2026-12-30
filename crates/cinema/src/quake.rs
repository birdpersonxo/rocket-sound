//! Vibration: the shaking you feel in your chest, floor and seat.
//!
//! **The tone.** Random noise through three very narrow filters. Each one rings
//! like a loose metal panel at its own pitch, and because noise drives it, it
//! never repeats. That sounds rougher and more real than a clean sine.
//!
//! **The shaking.** Turn that tone up and down 7 to 11 times a second. At this
//! speed you don't hear a pitch and you can't count the beats: it feels like
//! shaking. Every beat gets its own strength and length, or it would sound like
//! a helicopter.

use rocket_dsp::{filter::StateFilter, noise::WhiteNoise};
use std::f64::consts::{PI, TAU};

/// Hz, and how strong.
const PANELS: [(f64, f64); 3] = [(29.0, 1.0), (41.0, 0.8), (57.0, 0.45)];
/// Damping, 1/Q. Smaller rings longer.
const DAMPING: f64 = 0.22;
const LEVEL: f64 = 0.21;

pub struct Quake {
    sample_rate: f64,
    noise: WhiteNoise,
    panels: [StateFilter; 3],
    /// Position in the current beat, 0..1.
    phase: f64,
    /// Strength and speed of the current beat.
    strength: f64,
    speed: f64,
}

impl Quake {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            noise: WhiteNoise::new(0x5AFE_BA55),
            panels: Default::default(),
            phase: 0.0,
            strength: 0.8,
            speed: 1.0,
        }
    }

    pub fn next_sample(&mut self, throttle: f64) -> f64 {
        self.phase += (7.0 + 4.0 * throttle) * self.speed / self.sample_rate;
        if self.phase >= 1.0 {
            // The beat is at its quietest here, so a change can't click.
            self.phase -= 1.0;
            self.strength = 0.5 + 0.5 * self.noise.next_zero_to_one();
            self.speed = 0.75 + 0.5 * self.noise.next_zero_to_one();
        }
        // 0 at both ends of the beat, 1 in the middle.
        let beat = 0.5 - 0.5 * (self.phase * TAU).cos();
        let shaking = 0.25 + 0.75 * beat * self.strength;

        let hiss = self.noise.next_sample();
        let mut tone = 0.0;
        for (panel, (freq, amount)) in self.panels.iter_mut().zip(PANELS) {
            // A narrow filter lets through a slice of noise (π/2)·f·k Hz wide.
            // Divide by that, so each panel comes out equally loud.
            let slice = PI / 2.0 * freq * DAMPING / (self.sample_rate / 2.0);
            let gain = DAMPING / (WhiteNoise::VARIANCE * slice).sqrt();
            tone += panel.process(hiss, freq, DAMPING, self.sample_rate).1 * gain * amount;
        }
        tone * shaking * LEVEL * throttle.sqrt()
    }
}
