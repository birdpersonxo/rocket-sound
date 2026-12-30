//! The hit at ignition: a deep tone that falls in pitch, like a giant drum,
//! with a burst of low noise for the blast of air.
//!
//! Both parts use exponential decay, e^(-t/T): after T seconds 37% is left,
//! after 2T 14%, and so on. It is how nearly everything fades in nature.

use rocket_dsp::{filter::HaystackFilter, noise::WhiteNoise, rumble::unit_gain};
use std::f64::consts::TAU;

pub struct Boom {
    sample_rate: f64,
    noise: WhiteNoise,
    filter: HaystackFilter,
    phase: f64,
    level: f64,
    /// Seconds since ignition.
    time: f64,
}

impl Boom {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            noise: WhiteNoise::new(0xB00F),
            filter: HaystackFilter::default(),
            phase: 0.0,
            level: 0.0,
            time: 0.0,
        }
    }

    pub fn start(&mut self, level: f64) {
        self.level = level;
        self.time = 0.0;
        self.phase = 0.0;
    }

    pub fn stop(&mut self) {
        self.level = 0.0;
    }

    pub fn next_sample(&mut self) -> f64 {
        if self.level == 0.0 {
            return 0.0;
        }
        self.time += 1.0 / self.sample_rate;
        let fade = |seconds: f64| (-self.time / seconds).exp();

        // Falls from 110 Hz to 28 Hz, quickly at first.
        let freq = 28.0 + 82.0 * fade(0.13);
        let tone = (self.phase * TAU).sin() * fade(0.8);
        let air = self.filter.process(self.noise.next_sample(), 90.0, self.sample_rate)
            * unit_gain(90.0, self.sample_rate)
            * fade(0.3);
        // A 6 ms rise, so it thumps instead of clicks.
        let rise = (self.time / 0.006).min(1.0);
        let out = (tone * 0.55 + air * 0.22) * rise * self.level;

        self.phase = (self.phase + freq / self.sample_rate).fract();
        if self.time > 12.0 {
            self.level = 0.0; // long gone
        }
        out
    }
}
