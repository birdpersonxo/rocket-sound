//! Prints what the cinematic layer does to the sound, in dB.
//! Run: cargo run -p rocket_cinema --example measure_cinema
//!
//! sub / bass / mid / high   loudness below 45 Hz, 45-200, 200-2000, above 2000
//! punch                     tallest peak above the average (less = denser)
//! speed                     how many times faster than real time it runs

use rocket_cinema::{Cinema, CinemaParams};
use rocket_dsp::{EngineParams, RocketEngine, filter::StateFilter};
use std::time::Instant;

const SR: f64 = 48_000.0;

fn main() {
    let real = CinemaParams::REAL;
    let ship = EngineParams::STARSHIP;
    println!("{:22} total   sub  bass   mid  high | punch  peak | speed", "");
    for (name, engine, cinema) in [
        ("Real", ship, real),
        ("Sub only", ship, CinemaParams { sub: 1.0, ..real }),
        ("Weight only", ship, CinemaParams { weight: 1.0, ..real }),
        ("Vibration only", ship, CinemaParams { quake: 1.0, ..real }),
        ("Thickness only", ship, CinemaParams { thickness: 1.0, ..real }),
        ("Jet only", ship, CinemaParams { jet: 1.0, ..real }),
        ("Space only", ship, CinemaParams { space: 1.0, ..real }),
        ("Epic", ship, CinemaParams::EPIC),
        ("Old Epic", ship, CinemaParams { weight: 0.0, quake: 0.0, ..CinemaParams::EPIC }),
        ("Earthquake", ship, CinemaParams::EARTHQUAKE),
        ("Fighter jet", EngineParams::SMALL_MOTOR, CinemaParams::FIGHTER),
        ("Everything at 100%", ship, CinemaParams { jet: 1.0, space: 1.0, ..CinemaParams::EARTHQUAKE }),
    ] {
        report(name, engine, cinema);
    }
}

fn report(name: &str, engine: EngineParams, cinema: CinemaParams) {
    let mut source = RocketEngine::new(SR, &engine);
    let mut fx = Cinema::new(SR);
    fx.jump_to(&engine, &cinema);
    let start = Instant::now();
    let x: Vec<f64> = (0..(12.0 * SR) as usize)
        .map(|_| fx.process(source.next_sample(&engine), &engine, &cinema)[0])
        .collect();
    let speed = 12.0 / start.elapsed().as_secs_f64();

    let x = &x[(4.0 * SR) as usize..]; // let the reverb build up first
    let db = |x: &mut dyn Iterator<Item = f64>| {
        10.0 * (x.map(|v| v * v).sum::<f64>() / (8.0 * SR)).log10()
    };
    let band = |from: f64, to: f64| {
        let (mut a, mut b) = (StateFilter::default(), StateFilter::default());
        db(&mut x.iter().map(|&v| {
            let above = if from > 0.0 { a.process(v, from, 1.414, SR).2 } else { v };
            if to > 0.0 { b.process(above, to, 1.414, SR).0 } else { above }
        }))
    };
    let total = db(&mut x.iter().copied());
    let peak = 20.0 * x.iter().fold(0f64, |m, v| m.max(v.abs())).log10();
    println!(
        "{name:22} {total:5.1} {:5.1} {:5.1} {:5.1} {:5.1} | {:5.1} {peak:5.1} | {speed:.0}x",
        band(0.0, 45.0),
        band(45.0, 200.0),
        band(200.0, 2_000.0),
        band(2_000.0, 0.0),
        peak - total
    );
}
