//! The round instrument.
//!
//! * Thick orange segments: throttle
//! * Fine lines inside: loudness of the sound right now
//! * Dots in the middle: the engines, lit when burning
//! * Three hexagons: position in the timeline (T), throttle (P) and pitch (F).
//!   The triangle between them changes shape as the sound changes.

use crate::{Scene, shapes::*};
use egui::{Align2, Painter, Rect, Stroke, lerp, pos2, vec2};
use std::f32::consts::TAU;

pub fn draw(painter: &Painter, area: Rect, scene: &Scene) {
    let line = Stroke::new(1.0, GREY);
    painter.hline(area.x_range().shrink(10.0), area.top(), line);

    let center = area.center() + vec2(0.0, 2.0);
    let radius = (area.height() * 0.5 - 20.0).min(area.width() * 0.27);
    let power = scene.throttle as f32;

    // Throttle, in 20 segments.
    const SEGMENTS: usize = 20;
    for i in 0..SEGMENTS {
        let from = i as f32 / SEGMENTS as f32;
        // The last segment is half lit when the value ends in the middle of it.
        let lit = (power * SEGMENTS as f32 - i as f32).clamp(0.0, 1.0);
        let to = from + 0.8 / SEGMENTS as f32;
        arc(painter, center, radius * 0.83, radius * 0.95, from, to, fade(ORANGE, 0.10 + 0.75 * lit));
    }
    painter.circle_stroke(center, radius, Stroke::new(2.0, fade(AMBER, 0.45 + 0.55 * power)));

    // Loudness: 90 lines of different lengths that change 24 times a second.
    let frame = (scene.time * 24.0) as i64;
    for i in 0..90 {
        let turn = i as f32 / 90.0;
        let length = scene.level as f32 * lerp(0.35..=1.0, random(frame * 1_000 + i));
        let from = on_circle(center, radius * 0.50, turn);
        let to = on_circle(center, radius * (0.53 + 0.25 * length), turn);
        painter.line_segment([from, to], Stroke::new(1.0, fade(WHITE, 0.25 + 0.5 * length)));
    }

    engines(painter, Rect::from_center_size(center, vec2(radius, radius) * 0.9), scene);

    // The triangle.
    let progress = (scene.time / scene.duration.max(0.001)).clamp(0.0, 1.0) as f32;
    // Pitch from 1 to 1000 Hz. Each factor of ten is a third of the circle.
    let pitch = (scene.peak_frequency.max(1.0).log10() / 3.0).clamp(0.0, 1.0) as f32;
    let nodes = [(progress, "T"), (power, "P"), (pitch, "F")];
    let corners = nodes.map(|(turn, _)| on_circle(center, radius, turn));
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        painter.line_segment([corners[a], corners[b]], Stroke::new(1.0, fade(WHITE, 0.7)));
    }
    for ((turn, name), at) in nodes.into_iter().zip(corners) {
        hexagon(painter, at, 7.0, CYAN);
        text(painter, on_circle(center, radius + 15.0, turn), Align2::CENTER_CENTER, 10.0, CYAN, name);
    }

    // Numbers on both sides.
    let left = [
        ("ENGINES", format!("{:.0}", scene.engine_count)),
        ("JET", format!("{:.1} M", scene.jet_size)),
    ];
    let right = [
        ("ROAR", format!("{:.0} HZ", scene.peak_frequency)),
        ("GAS", format!("{:.0} M/S", scene.exhaust_velocity)),
    ];
    for (x, align, rows) in [
        (area.left() + 10.0, Align2::LEFT_TOP, left),
        (area.right() - 10.0, Align2::RIGHT_TOP, right),
    ] {
        for ((name, value), y) in rows.into_iter().zip([area.top() + 10.0, area.bottom() - 38.0]) {
            text(painter, pos2(x, y), align, 10.0, GREY, name);
            text(painter, pos2(x, y + 13.0), align, 13.0, AMBER, value);
        }
    }
}

fn engines(painter: &Painter, area: Rect, scene: &Scene) {
    let count = scene.engine_count.max(1.0) as f32;
    let total = count.ceil() as usize;
    let radius = area.width() / 2.0;
    let dot = (radius * 0.72 / (total as f32).sqrt()).min(radius * 0.35);
    for i in 0..total {
        // Spread evenly like the seeds of a sunflower: turn by the golden
        // angle each time, and step outwards by the square root.
        let angle = i as f32 * 2.399_963;
        let out = if total == 1 { 0.0 } else { ((i as f32 + 0.5) / total as f32).sqrt() * (radius - dot) };
        let at = on_circle(area.center(), out, angle / TAU);
        // With 8.4 engines, the ninth glows at 40%.
        let on = (count - i as f32).clamp(0.0, 1.0) * scene.throttle as f32;
        painter.circle(at, dot * 0.72, fade(AMBER, on), Stroke::new(1.0, fade(AMBER, 0.35 + 0.65 * on)));
    }
}
