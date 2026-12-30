//! Smoothing for controls.
//!
//! If a slider jumps from 0.2 to 0.8 between two samples, you hear a click.
//! Instead we close a small, fixed fraction of the remaining gap every sample.
//! That traces out an exponential curve: after `seconds`, 63% of the gap is gone.

pub struct Smoothed {
    value: f64,
    fraction: f64,
}

impl Smoothed {
    pub fn new(start: f64, seconds: f64, sample_rate: f64) -> Self {
        Self {
            value: start,
            fraction: 1.0 - (-1.0 / (seconds * sample_rate)).exp(),
        }
    }

    /// Skip the smoothing and be at `value` right now.
    pub fn jump_to(&mut self, value: f64) {
        self.value = value;
    }

    pub fn next_towards(&mut self, target: f64) -> f64 {
        self.value += self.fraction * (target - self.value);
        // An exponential never quite arrives, so finish the last tiny step.
        if (target - self.value).abs() < 1e-9 {
            self.value = target;
        }
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_63_percent_in_the_given_time() {
        let mut s = Smoothed::new(0.0, 0.05, 48_000.0);
        let mut last = 0.0;
        for _ in 0..2_400 {
            last = s.next_towards(1.0);
        }
        assert!((last - 0.632).abs() < 0.001);
    }
}
