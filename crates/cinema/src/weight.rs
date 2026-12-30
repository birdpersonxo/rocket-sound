//! Weight: adds the note one octave below the roar.
//!
//! The other bass effects play their own tone. This one follows the engine: it
//! listens to the bass and flips it upside down on every second wave.
//!
//! ```text
//! before   /\  /\  /\  /\        repeats every wave
//!            \/  \/  \/  \/
//! after    /\      /\  ..        repeats every 2nd wave: half the frequency
//!            \/\/    \/\/
//! ```
//!
//! Twice as long means half the pitch, so an 80 Hz roar gains a 40 Hz one.
//! Every surge and lull in the roar is in it too. Studio "sub-harmonic"
//! boxes work this way.

use rocket_dsp::filter::StateFilter;

const OCTAVE_LEVEL: f64 = 2.2;
/// Also simply turn up what is already down there.
const BASS_BOOST: f64 = 0.7;

pub struct Weight {
    sample_rate: f64,
    low: StateFilter,
    without_sub: StateFilter,
    /// Two in a row, for a steeper slope.
    smooth: [StateFilter; 2],
    was_positive: bool,
    flip: f64,
}

impl Weight {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            low: StateFilter::default(),
            without_sub: StateFilter::default(),
            smooth: Default::default(),
            was_positive: false,
            flip: 1.0,
        }
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let k = 2f64.sqrt();
        // Keep 45 to 110 Hz. An octave lower that is 22 to 55 Hz.
        let low = self.low.process(x, 110.0, k, self.sample_rate).0;
        let bass = self.without_sub.process(low, 45.0, k, self.sample_rate).2;

        // A new wave starts where the sound crosses zero going up. Flipping
        // there makes no click, because the sound is zero at that moment.
        let positive = bass > 0.0;
        if positive && !self.was_positive {
            self.flip = -self.flip;
        }
        self.was_positive = positive;

        // The folds have sharp corners, which buzz. Smooth them off.
        let mut octave = bass * self.flip;
        for filter in &mut self.smooth {
            octave = filter.process(octave, 60.0, k, self.sample_rate).0;
        }
        octave * OCTAVE_LEVEL + low * BASS_BOOST
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// How much of `freq` is in the sound (one step of a Fourier transform).
    fn amount(x: &[f64], freq: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let (s, c) = (TAU * freq * i as f64 / 48_000.0).sin_cos();
            re += v * c;
            im += v * s;
        }
        2.0 * re.hypot(im) / x.len() as f64
    }

    #[test]
    fn an_80_hz_tone_gains_a_40_hz_one() {
        let mut weight = Weight::new(48_000.0);
        let tone = |i: usize| (TAU * 80.0 * i as f64 / 48_000.0).sin();
        let out: Vec<f64> = (0..96_000).map(|i| weight.process(tone(i))).collect();
        let out = &out[48_000..];
        assert!(amount(out, 40.0) > 0.5, "{}", amount(out, 40.0));
        assert!(amount(out, 1_000.0) < 0.001);
    }
}
