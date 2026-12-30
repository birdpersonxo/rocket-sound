//! Puts our Falcon Heavy next to the recording it was tuned to:
//! youtube.com/watch?v=ImoQqNyRL8Y from 3:46 to 4:32.
//! Run: cargo run -p rocket_timeline --example compare_falcon_heavy
//!
//! mid kurtosis   how much the crackle between 120 and 1500 Hz sticks out (3 = none)
//! lopsided       skewness of the same band, ignoring direction

use rocket_dsp::{analysis::octaves, filter::StateFilter};
use rocket_timeline::{Player, Timeline};

const SR: f64 = 48_000.0;

fn main() {
    let mut player = Player::new(Timeline::falcon_heavy_flight(), SR);
    player.play();
    let x: Vec<f64> = (0..(52.0 * SR) as usize).map(|_| player.next_frame()[0]).collect();

    println!("{:17} 31  63 125 250 500  1k  2k  4k  8k 16k", "");
    for (name, from, to, real) in [
        ("start", 3.0, 10.0, "  0   0  -4  -7 -12 -18 -26 -36 -51 -56 | mid kurtosis 4.3 lopsided 0.04 | crest 13.2"),
        ("loudest", 12.0, 30.0, "  0  -4  -8 -10 -14 -20 -24 -32 -47 -56 | mid kurtosis 6.6 lopsided 0.52 | crest 10.3"),
        ("flying away", 32.0, 45.0, "  0  -5 -11 -12 -19 -26 -38 -48 -60 -65 | mid kurtosis 7.2 lopsided 0.47 | crest 10.9"),
    ] {
        let part = &x[(from * SR) as usize..(to * SR) as usize];
        println!("{name:12} real {real}");
        println!("{:12} ours {}", "", describe(part));
    }
}

fn describe(x: &[f64]) -> String {
    let bands = octaves(x, SR);
    let top = bands.iter().fold(f64::MIN, |a, b| a.max(*b));
    let bands: String = bands.iter().map(|b| format!("{:4.0}", b - top)).collect();

    let (mut low_cut, mut high_cut) = (StateFilter::default(), StateFilter::default());
    let mid: Vec<f64> = x
        .iter()
        .map(|&v| high_cut.process(low_cut.process(v, 120.0, 1.414, SR).2, 1_500.0, 1.414, SR).0)
        .collect();
    let mean = |x: &[f64], power: i32| x.iter().map(|v| v.powi(power)).sum::<f64>() / x.len() as f64;
    let spread = mean(&mid, 2).sqrt();
    let rms = mean(x, 2).sqrt();
    let peak = x.iter().fold(0f64, |m, v| m.max(v.abs()));
    format!(
        "{bands} | mid kurtosis {:.1} lopsided {:.2} | crest {:.1}",
        mean(&mid, 4) / spread.powi(4),
        mean(&mid, 3).abs() / spread.powi(3),
        20.0 * (peak / rms).log10()
    )
}
