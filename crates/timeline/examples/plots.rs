//! Draws the graphs in docs/math.md, using the real code where it can.
//! Run: cargo run -p rocket_timeline --example plots -- docs/images

use rocket_dsp::{
    EngineParams,
    filter::{HaystackFilter, haystack_power},
};
use rocket_timeline::{Curve, Key, curve::bezier_points};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

const W: f64 = 760.0;
const H: f64 = 340.0;
const ORANGE: &str = "#ffa838";
const BLUE: &str = "#5cccd0";
const GREY: &str = "#8c8e8a";

type Points = Vec<(f64, f64)>;

/// A graph as an SVG picture. x and y are (lowest, highest).
struct Plot {
    svg: String,
    x: (f64, f64),
    y: (f64, f64),
    log_x: bool,
    lines: usize,
}

impl Plot {
    fn new(title: &str, x: (f64, f64), y: (f64, f64), log_x: bool) -> Self {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {W} {H}\" font-family=\"sans-serif\" \
             font-size=\"13\">\n<rect width=\"{W}\" height=\"{H}\" rx=\"8\" fill=\"#0b0d0e\"/>\n\
             <text x=\"64\" y=\"26\" fill=\"#e8e8e0\" font-size=\"15\">{title}</text>\n"
        );
        Self { svg, x, y, log_x, lines: 0 }
    }

    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let part = if self.log_x {
            (x / self.x.0).ln() / (self.x.1 / self.x.0).ln()
        } else {
            (x - self.x.0) / (self.x.1 - self.x.0)
        };
        let up = (y - self.y.0) / (self.y.1 - self.y.0);
        (64.0 + part * (W - 88.0), H - 44.0 - up * (H - 88.0))
    }

    fn grid(mut self, xs: &[(f64, &str)], ys: &[(f64, &str)]) -> Self {
        for &(x, label) in xs {
            let ((px, top), (_, bottom)) = (self.at((x, self.y.1)), self.at((x, self.y.0)));
            writeln!(self.svg, "<path d=\"M{px:.1} {top:.1}V{bottom:.1}\" stroke=\"#2c2e2e\"/><text x=\"{px:.1}\" y=\"{:.1}\" fill=\"{GREY}\" text-anchor=\"middle\">{label}</text>", bottom + 20.0).unwrap();
        }
        for &(y, label) in ys {
            let ((left, py), (right, _)) = (self.at((self.x.0, y)), self.at((self.x.1, y)));
            writeln!(self.svg, "<path d=\"M{left:.1} {py:.1}H{right:.1}\" stroke=\"#2c2e2e\"/><text x=\"{:.1}\" y=\"{:.1}\" fill=\"{GREY}\" text-anchor=\"end\">{label}</text>", left - 8.0, py + 4.0).unwrap();
        }
        self
    }

    /// Draws a line and adds its name to the legend at the top right.
    fn line(mut self, name: &str, color: &str, points: &Points) -> Self {
        let mut path = String::new();
        for (i, &p) in points.iter().enumerate() {
            let (x, y) = self.at((p.0, p.1.clamp(self.y.0, self.y.1)));
            write!(path, "{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" }).unwrap();
        }
        let y = 60.0 + 20.0 * self.lines as f64;
        writeln!(self.svg, "<path d=\"{path}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2.5\" stroke-linejoin=\"round\"/>\n<text x=\"{}\" y=\"{y}\" fill=\"{color}\" text-anchor=\"end\">{name}</text>", W - 34.0).unwrap();
        self.lines += 1;
        self
    }

    fn dot(mut self, p: (f64, f64), color: &str) -> Self {
        let (x, y) = self.at(p);
        writeln!(self.svg, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"5\" fill=\"{color}\"/>").unwrap();
        self
    }

    fn save(self, folder: &std::path::Path, name: &str) {
        std::fs::write(folder.join(name), self.svg + "</svg>\n").expect("could not save");
        println!("{name}");
    }
}

fn points(from: f64, to: f64, log: bool, f: impl Fn(f64) -> f64) -> Points {
    (0..=400)
        .map(|i| {
            let t = i as f64 / 400.0;
            let x = if log { from * (to / from).powf(t) } else { from + (to - from) * t };
            (x, f(x))
        })
        .collect()
}

fn db(power: f64) -> f64 {
    10.0 * power.log10()
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("give a folder to save in"));
    let hz = [(1.0, "1 Hz"), (10.0, "10 Hz"), (100.0, "100 Hz"), (1e3, "1 kHz"), (1e4, "10 kHz")];
    let decibels = [(0.0, "0 dB"), (-20.0, "-20 dB"), (-40.0, "-40 dB"), (-60.0, "-60 dB")];

    let roar = |p: EngineParams| points(1.0, 2e4, true, |f| db(haystack_power(f, p.peak_frequency())));
    Plot::new("The haystack: how loud each frequency is", (1.0, 2e4), (-60.0, 0.0), true)
        .grid(&hz, &decibels)
        .line("Starship, peak at 9 Hz", ORANGE, &roar(EngineParams::STARSHIP))
        .line("Small motor, peak at 192 Hz", BLUE, &roar(EngineParams::SMALL_MOTOR))
        .save(&folder, "haystack.svg");

    // One kick through the real filter.
    let (rate, pitch) = (48_000.0, 12.0);
    let mut filter = HaystackFilter::default();
    let pop: Points = (0..4_800)
        .map(|i| {
            let kick = if i == 480 { rate / (4.0 * PI * pitch) } else { 0.0 };
            (i as f64 / rate * 1e3 - 10.0, filter.process(kick, pitch, rate))
        })
        .collect();
    Plot::new("One kick through a 12 Hz haystack filter", (-10.0, 90.0), (-0.3, 1.1), false)
        .grid(&[(0.0, "0 ms"), (13.26, "T"), (26.5, "2T"), (50.0, "50 ms"), (75.0, "75 ms")], &[(0.0, "0"), (1.0, "1")])
        .line("a shock wave", ORANGE, &pop)
        .save(&folder, "shock.svg");

    let air = |km: f64| points(20.0, 2e4, true, move |f| -db(1.0 + (f * km / 1_750.0).powi(2)));
    Plot::new("What is left after travelling through air", (20.0, 2e4), (-40.0, 0.0), true)
        .grid(&hz[1..].iter().copied().filter(|h| h.0 >= 20.0).collect::<Vec<_>>(), &decibels[..3])
        .line("1 km", ORANGE, &air(1.0))
        .line("3 km", BLUE, &air(3.0))
        .line("10 km", GREY, &air(10.0))
        .save(&folder, "air.svg");

    Plot::new("Weight: flip every second wave", (0.0, 50.0), (-1.1, 1.6), false)
        .grid(&[(0.0, "0 ms"), (12.5, "12.5 ms"), (25.0, "25 ms"), (37.5, "37.5 ms"), (50.0, "50 ms")], &[(0.0, "0")])
        .line("80 Hz: repeats every 12.5 ms", GREY, &points(0.0, 50.0, false, |ms| (TAU * 0.08 * ms).sin()))
        .line("flipped: repeats every 25 ms = 40 Hz", ORANGE, &points(0.0, 50.0, false, |ms| {
            (TAU * 0.08 * ms).sin() * if (ms / 12.5) as i64 % 2 == 0 { 1.0 } else { -1.0 }
        }))
        .save(&folder, "weight.svg");

    // Same numbers as in thick.rs: -26 dB threshold, 5 to 1.
    let squash = |x: f64| if x > -26.0 { -26.0 + (x + 26.0) / 5.0 } else { x };
    let levels = [(-60.0, "-60 dB"), (-40.0, "-40 dB"), (-20.0, "-20 dB"), (0.0, "0 dB")];
    // Add the two copies as amplitudes: original + squashed × 2.0 × 0.8.
    let both = |x: f64| 20.0 * (10f64.powf(x / 20.0) + 1.6 * 10f64.powf(squash(x) / 20.0)).log10();
    Plot::new("Parallel compression: level in (across), level out (up)", (-60.0, 0.0), (-60.0, 24.0), false)
        .grid(&levels, &levels)
        .line("original", GREY, &points(-60.0, 0.0, false, |x| x))
        .line("squashed copy", BLUE, &points(-60.0, 0.0, false, squash))
        .line("both together", ORANGE, &points(-60.0, 0.0, false, both))
        .save(&folder, "compression.svg");

    let (left, right) = (Key::smooth(0.5, 0.0, 0.36), Key::smooth(1.7, 1.0, 0.72));
    let mut curve = Curve::default();
    curve.insert(left);
    curve.insert(right);
    let [a, b, c, d] = bezier_points(&left, &right);
    Plot::new("An ignition: throttle between two keyframes", (0.0, 2.2), (-0.1, 1.25), false)
        .grid(&[(0.5, "0.5 s"), (1.7, "1.7 s")], &[(0.0, "0%"), (0.5, "50%"), (1.0, "100%")])
        .line("curve", ORANGE, &points(0.0, 2.2, false, |t| curve.value_at(t).unwrap()))
        .line("handles B and C", BLUE, &vec![a, b])
        .line("", BLUE, &vec![c, d])
        .dot(a, ORANGE)
        .dot(b, BLUE)
        .dot(c, BLUE)
        .dot(d, ORANGE)
        .save(&folder, "bezier.svg");
}
