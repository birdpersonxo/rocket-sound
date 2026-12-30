//! Distance: air soaks up treble, so a far-off rocket is all bass.
//!
//! This is the simplest low-pass filter there is. Every sample, the output
//! moves part of the way towards the input. Slow waves are followed easily;
//! fast ones are averaged away, 6 dB more for every octave.
//!
//! The strength is fitted to a recording of a Falcon Heavy launch. It leaves the
//! overall loudness alone: use the throttle or your mix for that.

/// The cutoff is this many Hz at 1 km, half of it at 2 km, and so on.
const CUTOFF_AT_1_KM: f64 = 1_750.0;

#[derive(Default)]
pub struct Air {
    value: f64,
}

impl Air {
    pub fn process(&mut self, input: f64, km: f64, sample_rate: f64) -> f64 {
        if km <= 0.0 {
            self.value = input;
            return input;
        }
        let cutoff = CUTOFF_AT_1_KM / km;
        let part = 1.0 - (-std::f64::consts::TAU * cutoff / sample_rate).exp();
        self.value += part * (input - self.value);
        if self.value.abs() < 1e-20 {
            self.value = 0.0;
        }
        self.value
    }
}
