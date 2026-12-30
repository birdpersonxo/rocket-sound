//! Prints numbers that describe our sound, next to the same numbers measured
//! from real recordings. Run: cargo run -p rocket_dsp --example measure
//!
//! octaves   loudness of each octave band in dB, compared with the loudest one
//! kurtosis  how spiky: 3 is plain noise, higher means tall rare peaks
//! crest     tallest peak above the average level, in dB
//! pops/s    sudden jumps per second
//! heave     how much the loudness swings from moment to moment, in dB

use rocket_dsp::{EngineParams, RocketEngine, analysis::octaves};

const SR: f64 = 48_000.0;

fn main() {
    println!("{:26} octaves 31 63 125 250 500 1k 2k 4k 8k 16k", "");
    println!("Real, from YouTube:");
    println!("  Starship far (IFT-2)     0  -1  -4  -7 -10 -11 -14 -18 -22 -23 | kurtosis 2.9 crest 11.7 pops/s 22 heave 1.8");
    println!("  Starship close (IFT-1) -26  -7   0  -2  -9 -14 -17 -20 -25 -31 | kurtosis 15.6 crest 19.1 pops/s 11");
    println!("  Small motor, 10 inch   -15  -6  -1  -1  -5  -4  -2   0  -5 -18 | kurtosis 3.0 crest 12.7 pops/s 0 heave 0.5");
    println!("  Falcon Heavy, far        0  -4  -7  -9 -13 -19 -24 -32 -47 -54 | kurtosis 2.8 crest 10.3 pops/s 12 heave 2.2");
    println!("Ours:");
    let s = EngineParams::STARSHIP;
    for (name, p) in [
        ("Starship", s),
        ("Starship, no crackle", EngineParams { crackle: 0.0, ..s }),
        ("Starship, full crackle", EngineParams { crackle: 1.0, ..s }),
        ("Falcon Heavy, far", EngineParams::FALCON_HEAVY),
        ("Falcon 9", EngineParams::FALCON_9),
        ("Small motor", EngineParams::SMALL_MOTOR),
    ] {
        report(name, p);
    }
}

fn report(name: &str, p: EngineParams) {
    let mut engine = RocketEngine::new(SR, &p);
    let x: Vec<f64> = (0..(24.0 * SR) as usize).map(|_| engine.next_sample(&p)).collect();
    let n = x.len() as f64;
    let mean = |f: &dyn Fn(f64) -> f64| x.iter().map(|&v| f(v)).sum::<f64>() / n;
    let rms = mean(&|v| v * v).sqrt();
    let kurtosis = mean(&|v| v.powi(4)) / rms.powi(4);
    let peak = x.iter().fold(0f64, |m, v| m.max(v.abs()));

    let jump = (x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / n).sqrt();
    let (mut pops, mut last) = (0, 0);
    for i in 1..x.len() {
        if x[i] - x[i - 1] > 5.0 * jump && i - last > 240 {
            pops += 1;
            last = i;
        }
    }

    let db: Vec<f64> = x
        .chunks(2048)
        .map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f64>() / c.len() as f64).log10())
        .collect();
    let swing = (0..db.len())
        .map(|i| {
            let near = &db[i.saturating_sub(20)..(i + 21).min(db.len())];
            (db[i] - near.iter().sum::<f64>() / near.len() as f64).powi(2)
        })
        .sum::<f64>();
    let heave = (swing / db.len() as f64).sqrt();

    let bands = octaves(&x, SR);
    let top = bands.iter().fold(f64::MIN, |a, b| a.max(*b));
    print!("  {name:22}");
    for b in bands {
        print!("{:4.0}", b - top);
    }
    println!(
        " | rms {:.1} dB kurtosis {kurtosis:.1} crest {:.1} pops/s {:.0} heave {heave:.1}",
        20.0 * rms.log10(),
        20.0 * (peak / rms).log10(),
        pops as f64 / (n / SR)
    );
}
