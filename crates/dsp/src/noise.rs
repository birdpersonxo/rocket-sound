//! White noise: the raw material of a rocket.
//!
//! A rocket exhaust is violent turbulence, so its sound is random. White noise
//! is a list of random numbers where no sample tells you anything about the
//! next one. The result has equal energy at every frequency.

pub struct WhiteNoise {
    state: u64,
}

impl WhiteNoise {
    /// Average of x² for numbers spread evenly over -1..1:
    /// variance = ∫ x²·½ dx from -1 to 1 = 1/3.
    pub const VARIANCE: f64 = 1.0 / 3.0;

    /// The same seed always gives the same noise, so a render is repeatable.
    pub fn new(seed: u64) -> Self {
        // The generator gets stuck if its state is ever 0.
        Self { state: seed.max(1) }
    }

    /// Next random sample in -1..1.
    pub fn next_sample(&mut self) -> f64 {
        self.next_zero_to_one() * 2.0 - 1.0
    }

    /// Next random number in 0..1 (the "xorshift64*" generator).
    pub fn next_zero_to_one(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let bits = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D);

        // Keep the best 53 bits (all an f64 can hold) and scale to 0..1.
        (bits >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_zero_mean_and_the_expected_variance() {
        let mut noise = WhiteNoise::new(1);
        let n = 1_000_000;
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..n {
            let x = noise.next_sample();
            assert!((-1.0..1.0).contains(&x));
            sum += x;
            sum_sq += x * x;
        }
        assert!((sum / n as f64).abs() < 0.003);
        assert!((sum_sq / n as f64 - WhiteNoise::VARIANCE).abs() < 0.002);
    }
}
