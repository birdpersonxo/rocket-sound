//! Two graphs on top of each other.
//!
//! * Orange line: the haystack formula from `rocket_dsp::filter`, the theory.
//! * Blue bars: what is really in the sound right now, with all effects.

use eframe::egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, pos2, vec2};
use rocket_audio::AudioOutput;
use rocket_dsp::{analysis::power_spectrum, filter::haystack_power};

const MIN_HZ: f64 = 1.0;
const MAX_HZ: f64 = 20_000.0;
const MIN_DB: f64 = -60.0;

const LIVE: Color32 = Color32::from_rgb(92, 204, 208);
/// Six bars per octave, starting at 10 Hz.
const BARS: usize = 66;

fn bar_hz(i: usize) -> f64 {
    10.0 * 2f64.powf(i as f64 / 6.0)
}

/// The height of the blue bars, in dB. 0 dB is as loud as a file can be.
pub struct LiveSpectrum([f64; BARS]);

impl Default for LiveSpectrum {
    fn default() -> Self {
        Self([-120.0; BARS])
    }
}

impl LiveSpectrum {
    /// Call every frame. `dt` is the time since the last one, in seconds.
    pub fn update(&mut self, audio: &AudioOutput, dt: f64) {
        for level in &mut self.0 {
            *level = (*level - 40.0 * dt).max(-120.0); // sink back slowly
        }
        if !audio.is_playing() {
            return;
        }
        // A third of a second. To tell 30 Hz from 33 Hz you have to listen for
        // about 1 / (33 - 30) seconds: low notes need patience.
        let rate = audio.sample_rate as f64;
        let count = ((rate * 0.25) as usize).next_power_of_two().min(32_768);
        let power = power_spectrum(&audio.recent(count));
        for (i, level) in self.0.iter_mut().enumerate() {
            let slot = |hz: f64| (hz * count as f64 / rate).round() as usize;
            let from = slot(bar_hz(i)).min(power.len() - 1);
            let to = slot(bar_hz(i + 1)).clamp(from + 1, power.len());
            let sum: f64 = power[from..to].iter().sum();
            *level = level.max(10.0 * sum.max(1e-12).log10());
        }
    }
}

pub fn show(ui: &mut Ui, f_peak: f64, live: &LiveSpectrum) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
    let area = response.rect;
    // Leave room for the numbers along the left and bottom edges.
    let plot = Rect::from_min_max(area.min + vec2(48.0, 12.0), area.max - vec2(16.0, 28.0));

    let visuals = ui.visuals();
    let grid = Stroke::new(1.0, visuals.weak_text_color().gamma_multiply(0.3));
    let text = visuals.text_color();
    let accent = visuals.warn_fg_color;
    let font = FontId::proportional(12.0);

    // We hear pitch in ratios (each octave doubles), so space Hz by logarithm.
    let x_of = |hz: f64| {
        let t = (hz / MIN_HZ).ln() / (MAX_HZ / MIN_HZ).ln();
        plot.left() + t as f32 * plot.width()
    };
    let y_of = |db: f64| plot.top() + (db / MIN_DB) as f32 * plot.height();

    // Below about 60 Hz we feel sound more than we hear it.
    let felt = Rect::from_x_y_ranges(x_of(16.0)..=x_of(60.0), plot.y_range());
    painter.rect_filled(felt, 0.0, accent.gamma_multiply(0.07));
    painter.text(felt.center_top() + vec2(0.0, 6.0), Align2::CENTER_TOP, "felt", font.clone(), text);

    for (i, &db) in live.0.iter().enumerate() {
        if db > MIN_DB {
            let bar = Rect::from_x_y_ranges(
                x_of(bar_hz(i)) + 1.0..=x_of(bar_hz(i + 1)) - 1.0,
                y_of(db.min(0.0))..=plot.bottom(),
            );
            painter.rect_filled(bar, 0.0, LIVE.gamma_multiply(0.45));
        }
    }

    for (hz, label) in [
        (1.0, "1 Hz"),
        (10.0, "10 Hz"),
        (100.0, "100 Hz"),
        (1_000.0, "1 kHz"),
        (10_000.0, "10 kHz"),
    ] {
        painter.vline(x_of(hz), plot.y_range(), grid);
        painter.text(pos2(x_of(hz), plot.bottom() + 6.0), Align2::CENTER_TOP, label, font.clone(), text);
    }
    for db in [0.0, -20.0, -40.0, -60.0] {
        painter.hline(plot.x_range(), y_of(db), grid);
        let at = pos2(plot.left() - 6.0, y_of(db));
        painter.text(at, Align2::RIGHT_CENTER, format!("{db:.0} dB"), font.clone(), text);
    }

    let steps = 300;
    let curve = (0..=steps)
        .map(|i| {
            let hz = MIN_HZ * (MAX_HZ / MIN_HZ).powf(i as f64 / steps as f64);
            let db = 10.0 * haystack_power(hz, f_peak).log10();
            pos2(x_of(hz), y_of(db.max(MIN_DB)))
        })
        .collect();
    painter.line(curve, Stroke::new(2.5, accent));
    painter.circle_filled(pos2(x_of(f_peak), y_of(0.0)), 5.0, accent);
}
