//! The filter that turns white hiss into a rocket roar.
//!
//! A band-pass keeps frequencies near `f_peak` and fades out everything on
//! both sides. With r = f / f_peak, the power it lets through is
//!
//! ```text
//!               4 r²
//! power(r) = ----------
//!            (1 + r²)²
//! ```
//!
//! * r = 1 (at the peak): 4/4 = 1, everything passes.
//! * r small (low side):  ≈ 4r², rises  6 dB per octave.
//! * r large (high side): ≈ 4/r², falls 6 dB per octave.
//!
//! That broad hump is close to the "haystack" spectrum measured from real jets.

use std::f64::consts::PI;

/// Power passed at frequency `f`, from 0 to 1. This is the formula above.
pub fn haystack_power(f: f64, f_peak: f64) -> f64 {
    let r = f / f_peak;
    4.0 * r * r / (1.0 + r * r).powi(2)
}

/// Of all the power under the hump, how much lies above `f_low`? From 0 to 1.
/// This is the area under the curve (the integral of the formula above):
///
/// ```text
/// (2/π) · (π/2 - atan(r) + r / (1 + r²))      with r = f_low / f_peak
/// ```
pub fn haystack_power_above(f_low: f64, f_peak: f64) -> f64 {
    let r = f_low / f_peak;
    2.0 / PI * (PI / 2.0 - r.atan() + r / (1.0 + r * r))
}

/// A "state variable" filter. Two integrators remember the past, and it stays
/// stable while the frequency is moving, which keyframes need.
#[derive(Default)]
pub struct StateFilter {
    memory1: f64,
    memory2: f64,
}

impl StateFilter {
    /// `k` is the damping, 1/Q. Returns (low-pass, band-pass, high-pass).
    pub fn process(&mut self, input: f64, freq: f64, k: f64, sample_rate: f64) -> (f64, f64, f64) {
        // tan() corrects for the way sampling squeezes high frequencies.
        // It blows up at half the sample rate, so stay below that.
        let g = (PI * (freq / sample_rate).min(0.45)).tan();

        // One step of the two integrators, solved together.
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = input - self.memory2;
        let band = a1 * self.memory1 + a2 * v3;
        let low = self.memory2 + a2 * self.memory1 + a3 * v3;
        self.memory1 = 2.0 * band - self.memory1;
        self.memory2 = 2.0 * low - self.memory2;

        // Fading silence ends in numbers so tiny that processors get slow.
        if self.memory1.abs() + self.memory2.abs() < 1e-20 {
            (self.memory1, self.memory2) = (0.0, 0.0);
        }
        (low, band, input - k * band - low)
    }
}

/// The haystack formula as a filter.
#[derive(Default)]
pub struct HaystackFilter(StateFilter);

impl HaystackFilter {
    pub fn process(&mut self, input: f64, f_peak: f64, sample_rate: f64) -> f64 {
        // k = 2 gives the haystack shape. Multiplying by k makes the gain
        // exactly 1 at the peak.
        let k = 2.0;
        self.0.process(input, f_peak, k, sample_rate).1 * k
    }
}

/// Removes everything below `freq`.
#[derive(Default)]
pub struct HighPass(StateFilter);

impl HighPass {
    pub fn process(&mut self, input: f64, freq: f64, sample_rate: f64) -> f64 {
        // k = √2 (a "Butterworth" filter) is the flattest it can be above `freq`.
        self.0.process(input, freq, 2f64.sqrt(), sample_rate).2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed in pure sine waves and compare what comes out with the formula.
    #[test]
    fn filter_matches_the_formula() {
        let sample_rate = 48_000.0;
        let f_peak = 60.0;
        for f in [15.0, 30.0, 60.0, 120.0, 600.0, 3_000.0] {
            let mut filter = HaystackFilter::default();
            let mut power = 0.0;
            for i in 0..96_000 {
                let x = (2.0 * PI * f * i as f64 / sample_rate).sin();
                let y = filter.process(x, f_peak, sample_rate);
                // Skip the first second while the filter settles.
                if i >= 48_000 {
                    power += y * y;
                }
            }
            // A sine of height 1 has an average power of 1/2.
            let measured = power / 48_000.0 / 0.5;
            let error_db = 10.0 * (measured / haystack_power(f, f_peak)).log10();
            assert!(error_db.abs() < 0.3, "{f} Hz is off by {error_db:.2} dB");
        }
    }

    /// Add up thin slices of the curve and compare with the closed formula.
    #[test]
    fn power_above_matches_the_area_under_the_curve() {
        let (f_peak, f_low, step) = (10.0, 20.0, 0.01);
        let area = |from: f64| -> f64 {
            (0..5_000_000).map(|i| haystack_power(from + i as f64 * step, f_peak) * step).sum()
        };
        let measured = area(f_low) / area(0.0);
        assert!((measured - haystack_power_above(f_low, f_peak)).abs() < 0.001);
    }
}
