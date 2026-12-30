//! A small instrument panel, driven by the numbers behind the sound.
//!
//! It knows nothing about the rest of the app: give it a `Scene`, get a
//! drawing. To remove it, build the app without its "visual" feature.
//!
//! Everything is flat vector shapes: lines, bands and arcs.
//!
//! * `shapes` - the drawing tools
//! * `ship`   - the rocket on top, with its exhaust and four gauges
//! * `dial`   - the round instrument at the bottom

mod dial;
mod shapes;
mod ship;

use egui::{Rect, Sense, Ui, pos2, vec2};

/// What to draw. Everything without a unit goes from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// Seconds. Moves everything, so the same moment always looks the same.
    pub time: f64,
    /// Seconds.
    pub duration: f64,
    /// Loudness of the sound right now.
    pub level: f64,
    pub throttle: f64,
    /// Number of engines.
    pub engine_count: f64,
    /// Metres. Width of all engines together.
    pub jet_size: f64,
    /// Metres per second.
    pub exhaust_velocity: f64,
    /// Hz. Loudest frequency of the roar.
    pub peak_frequency: f64,
    pub rumble: f64,
    /// All the extra movie bass together.
    pub bass: f64,
    pub crackle: f64,
    pub shocks: f64,
    /// Kilometres.
    pub distance: f64,
}

/// Fills all the space that is left in `ui`.
pub fn show(ui: &mut Ui, scene: &Scene) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, shapes::BACKGROUND);

    // A grid of faint dots, like graph paper.
    let step = 20.0;
    for row in 1..(rect.height() / step) as i32 {
        for column in 1..(rect.width() / step) as i32 {
            let at = rect.min + vec2(column as f32, row as f32) * step;
            painter.circle_filled(at, 0.7, shapes::FAINT);
        }
    }

    let split = rect.top() + rect.height() * 0.68;
    ship::draw(&painter, Rect::from_min_max(rect.min, pos2(rect.right(), split)), scene);
    dial::draw(&painter, Rect::from_min_max(pos2(rect.left(), split), rect.max), scene);
}
