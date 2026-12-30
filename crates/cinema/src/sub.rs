//! Sub bass: a pure, very low tone under the noise.
//!
//! Noise spreads its energy over many frequencies. A tone puts it all in one
//! spot, which is why it hits you in the chest. Two tones a hair apart slowly
//! drift in and out of step ("beating"), so it feels alive:
//!
//! ```text
//! sin(a) + sin(b) swells |a - b| times per second
//! ```

use std::f64::consts::TAU;

const LEVEL: f64 = 0.16;

pub struct Sub {
    sample_rate: f64,
    /// Position in each wave, 0..1.
    phases: [f64; 3],
}

impl Sub {
    pub fn new(sample_rate: f64) -> Self {
        Self { sample_rate, phases: [0.0; 3] }
    }

    pub fn next_sample(&mut self, throttle: f64) -> f64 {
        // The pitch climbs a little with the throttle, like something straining.
        let low = 26.0 + 10.0 * throttle;
        // The tone, its slightly detuned twin, and a quiet octave above that
        // small speakers can still play.
        let tones = [(low, 1.0), (low + 0.7, 0.6), (low * 2.0, 0.35)];
        let mut out = 0.0;
        for (phase, (freq, amount)) in self.phases.iter_mut().zip(tones) {
            *phase = (*phase + freq / self.sample_rate).fract();
            out += (*phase * TAU).sin() * amount;
        }
        out * LEVEL * throttle.sqrt()
    }
}
