//! Measures a sound, to compare ours with real recordings. The engine itself
//! doesn't use this.

use std::f64::consts::PI;

/// The middle of each octave band in Hz.
pub const BANDS: [f64; 10] = [31.5, 63., 125., 250., 500., 1e3, 2e3, 4e3, 8e3, 16e3];

/// How much power sits at each frequency, using an FFT. The length of `block`
/// must be a power of two. Entry i is at i * sample_rate / block.len() Hz. The
/// entries around a full-scale sine add up to 1.
pub fn power_spectrum(block: &[f64]) -> Vec<f64> {
    let n = block.len();
    assert!(n.is_power_of_two());
    // Fade the block in and out, or its cut edges would look like treble.
    let mut re: Vec<f64> = (0..n)
        .map(|i| block[i] * (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()))
        .collect();
    let mut im = vec![0.0; n];
    for i in 1..n {
        let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
        if i < j {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let (s, c) = (-2.0 * PI * k as f64 / len as f64).sin_cos();
            for i in (k..n).step_by(len) {
                let j = i + len / 2;
                let (tr, ti) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - tr, im[i] - ti);
                re[i] += tr;
                im[i] += ti;
            }
        }
        len *= 2;
    }
    let full_scale = 3.0 / 32.0 * (n * n) as f64;
    (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]) / full_scale).collect()
}

/// Loudness per octave band in dB. Splits the sound into short blocks and takes
/// the median block, so a brief click changes nothing.
pub fn octaves(x: &[f64], sample_rate: f64) -> [f64; 10] {
    const N: usize = 4096;
    let mut blocks: Vec<[f64; 10]> = Vec::new();
    for block in x.as_chunks::<N>().0 {
        let power = power_spectrum(block);
        blocks.push(BANDS.map(|f| {
            let bin = |hz: f64| hz * N as f64 / sample_rate;
            let from = bin(f / 1.414).round() as usize;
            let to = (bin(f * 1.414).ceil() as usize).min(N / 2);
            power[from..to].iter().sum()
        }));
    }
    std::array::from_fn(|band| {
        let mut power: Vec<f64> = blocks.iter().map(|b| b[band]).collect();
        power.sort_by(f64::total_cmp);
        10.0 * power[power.len() / 2].log10()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_scale_sine_has_power_1_at_its_own_frequency() {
        let x: Vec<f64> = (0..8192).map(|i| (2.0 * PI * 50.0 * i as f64 / 48_000.0).sin()).collect();
        let power = power_spectrum(&x);
        let at = |hz: f64| (hz * 8192.0 / 48_000.0) as usize;
        let near: f64 = power[at(30.0)..at(70.0)].iter().sum();
        assert!((near - 1.0).abs() < 0.02, "{near}");
        assert!(power[at(200.0)..].iter().sum::<f64>() < 1e-5);
    }
}
