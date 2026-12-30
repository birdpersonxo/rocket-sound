//! Crackle: the tearing, popping peaks on top of the roar.
//!
//! Supersonic exhaust throws off shock waves. Each one arrives as a sudden jump
//! in pressure that then falls away: "p(t) = (1 - t/T) · e^(-t/T)", the shape
//! used for blast waves.
//!
//! Here is the neat part: that shape is exactly what comes out of our haystack
//! filter when you hit it with a single kick. So:
//!
//! * hiss    = a random number on every sample -> filter -> roar
//! * crackle = a rare kick, always upwards     -> filter -> pops
//!
//! Always upwards matters. It makes the wave lopsided (sudden rises, slow
//! falls), and that lopsidedness is what listeners hear as crackle.
//!
//! There are two kinds in here. `Crackle` is small, sharp pops. `Shocks` are the
//! giant ones: the roar's own waves with torn, steep fronts. In a recording of
//! a Falcon Heavy, pressure jumps up in about 1 ms and then takes over 10 ms to
//! fall. That long fall is the same length as one wave of the roar, so they
//! share its pitch.

use crate::{filter::HaystackFilter, noise::WhiteNoise};
use std::f64::consts::PI;

/// Shocks per second for a Starship-sized rocket.
const SHOCKS_PER_SECOND: f64 = 70.0;
/// Pitch of the pops in Hz: a thump, a crack and a snap.
const SIZES: [f64; 3] = [140.0, 450.0, 1_500.0];

pub struct Crackle {
    noise: WhiteNoise,
    filters: [HaystackFilter; 3],
    /// Shocks come in bursts. This is how busy it is right now.
    burst: f64,
}

impl Crackle {
    pub fn new(seed: u64) -> Self {
        Self {
            noise: WhiteNoise::new(seed),
            filters: Default::default(),
            burst: 1.0,
        }
    }

    /// Next sample. A typical pop is about 2 high, a rare one 10 or more.
    /// `pitch` scales the pops: 1 for Starship, higher for smaller engines.
    pub fn next_sample(&mut self, pitch: f64, sample_rate: f64) -> f64 {
        // About ten times a second, pick a new busyness between calm and wild.
        if self.noise.next_zero_to_one() < 10.0 / sample_rate {
            self.burst = 2.0 * self.noise.next_zero_to_one();
        }

        // Shocks are independent of each other, so in each tiny moment there is
        // a small fixed chance of one (a "Poisson process", like raindrops).
        let chance = SHOCKS_PER_SECOND * self.burst / sample_rate;
        let mut kicks = [0.0; 3];
        if self.noise.next_zero_to_one() < chance {
            let which = (self.noise.next_zero_to_one() * 3.0) as usize;
            // -ln(random) gives mostly small heights and a few tall ones.
            // (1 - x, because ln(0) is infinite.)
            let height = -(1.0 - self.noise.next_zero_to_one()).ln();
            // A kick of size 1 leaves the filter 4π·f/sample_rate high, so this
            // makes a pop about twice `height`.
            kicks[which] = height * sample_rate / (2.0 * PI * SIZES[which] * pitch);
        }

        let mut out = 0.0;
        for i in 0..3 {
            out += self.filters[i].process(kicks[i], SIZES[i] * pitch, sample_rate);
        }
        out
    }
}

/// Giant shock waves per second.
const GIANTS_PER_SECOND: f64 = 14.0;

pub struct Shocks {
    noise: WhiteNoise,
    filter: HaystackFilter,
}

impl Shocks {
    pub fn new(seed: u64) -> Self {
        Self { noise: WhiteNoise::new(seed), filter: HaystackFilter::default() }
    }

    /// Next sample. A typical shock is about 2 high. `f_peak` is the pitch of
    /// the roar.
    pub fn next_sample(&mut self, f_peak: f64, sample_rate: f64) -> f64 {
        // Slower than about 10 Hz is just a push of air, not a sound.
        let pitch = f_peak.max(10.0);
        let mut kick = 0.0;
        if self.noise.next_zero_to_one() < GIANTS_PER_SECOND / sample_rate {
            // Never tiny, sometimes tall, about 1 on average.
            let height = 0.4 - 0.6 * (1.0 - self.noise.next_zero_to_one()).ln();
            kick = height * sample_rate / (2.0 * PI * pitch);
        }
        self.filter.process(kick, pitch, sample_rate)
    }
}
