//! One simple rocket that heats up with the throttle.
//!
//! * Orange glow, length of the exhaust: throttle
//! * Width of the exhaust: size of the engines
//! * Red outlines that race outwards: shocks
//! * Small flashing squares: crackle
//! * Shaking: rumble and bass

use crate::{Scene, shapes::*};
use egui::{Align2, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// The right half of the body from top to bottom. x is the distance from the
/// middle, y the height above the ground. The rocket is 1 tall.
const BODY: [(f32, f32); 7] =
    [(0.0, 1.0), (0.022, 0.955), (0.042, 0.895), (0.056, 0.825), (0.062, 0.74), (0.062, 0.06), (0.048, 0.0)];
/// The right fin.
const FIN: [(f32, f32); 4] = [(0.062, 0.25), (0.15, 0.11), (0.15, 0.015), (0.062, 0.06)];
/// Lines across the body.
const SEAMS: [f32; 3] = [0.74, 0.5, 0.27];

pub fn draw(painter: &Painter, area: Rect, scene: &Scene) {
    let power = scene.throttle as f32;
    let time = scene.time as f32;

    text(painter, area.min + vec2(10.0, 8.0), Align2::LEFT_TOP, 11.0, WHITE, "ENGINE");
    let (state, color) = if power > 0.02 { ("BURN", AMBER) } else { ("OFF", GREY) };
    text(painter, area.min + vec2(60.0, 8.0), Align2::LEFT_TOP, 11.0, color, state);
    let clock = format!("T+{:05.1}", scene.time);
    text(painter, area.right_top() + vec2(-10.0, 8.0), Align2::RIGHT_TOP, 11.0, WHITE, clock);

    // Rumble shakes the rocket, 20 times a second.
    let tick = (scene.time * 20.0) as i64;
    let shake = vec2(random(tick) - 0.5, random(tick + 5_000) - 0.5) * 6.0 * scene.rumble.max(scene.bass) as f32 * power;

    let height = area.height() * 0.64;
    let ground = pos2(area.center().x, area.top() + area.height() * 0.09 + height) + shake;
    let point = |x: f32, y: f32| ground + vec2(x, -y) * height;

    let right = BODY.iter().map(|&(x, y)| point(x, y));
    // Skip the tip on the way back up, or it would be there twice.
    let left = BODY.iter().skip(1).rev().map(|&(x, y)| point(-x, y));
    let body: Vec<Pos2> = right.chain(left).collect();
    let fins = [1.0, -1.0].map(|side| FIN.map(|(x, y)| point(x * side, y)).to_vec());

    // The heat around the rocket has a simple shape: a rubber band around
    // all the parts.
    let everything = fins.iter().flatten().chain(&body).copied().collect();
    let shell = hull(everything);
    for i in 0..3 {
        // Shocks: copies of it that race outwards and fade.
        let phase = (time * 1.6 + i as f32 / 3.0).fract();
        let strength = scene.shocks as f32 * power * (1.0 - phase).powi(2);
        let outline = grow(&shell, 12.0 + phase * 42.0);
        painter.add(Shape::closed_line(outline, Stroke::new(1.5, fade(RED, strength))));
    }
    let outer = closed(grow(&shell, 11.0));
    band(painter, &closed(shell), &outer, fade(RED, 0.6 * power), fade(RED, 0.10 * power));
    painter.line(outer, Stroke::new(1.0, fade(RED, 0.25 + 0.75 * power)));

    // Starship's jet is 7.5 m wide. The square root keeps small ones visible.
    let size = (scene.jet_size as f32 / 7.5).sqrt().clamp(0.15, 1.3);
    let nozzle = point(0.0, 0.0);
    exhaust(painter, nozzle, 0.05 * height * size, area.bottom() - 6.0, scene);
    sparks(painter, nozzle, area.bottom() - 6.0, scene);

    // The parts: dark inside, with a band of heat along the edge.
    let edge_color = fade(ORANGE, 0.35 + 0.65 * power);
    for fin in fins {
        painter.add(Shape::convex_polygon(fin.clone(), BACKGROUND, Stroke::NONE));
        let fill = fade(ORANGE, 0.12 + 0.55 * power);
        painter.add(Shape::convex_polygon(fin, fill, Stroke::new(1.0, edge_color)));
    }
    painter.add(Shape::convex_polygon(body.clone(), BACKGROUND, Stroke::NONE));
    let inner = closed(grow(&body, -7.0));
    let edge = closed(body);
    band(painter, &inner, &edge, fade(AMBER, 0.08 + 0.35 * power), fade(ORANGE, 0.15 + 0.75 * power));
    painter.line(inner, Stroke::new(1.0, fade(AMBER, 0.25 + 0.45 * power)));
    painter.line(edge, Stroke::new(1.5, edge_color));
    for y in SEAMS {
        let line = [point(-0.062, y), point(0.062, y)];
        painter.line_segment(line, Stroke::new(1.0, fade(AMBER, 0.35 + 0.35 * power)));
    }

    let percent = |v: f64| format!("{:.0}", v * 100.0);
    let (left, right) = (area.left() + 10.0, area.right() - 10.0);
    let row = |part: f32| area.top() + area.height() * part;
    gauge(painter, pos2(left, row(0.10)), 1.0, "RUMBLE", scene.rumble, percent(scene.rumble));
    gauge(painter, pos2(left, row(0.28)), 1.0, "SHOCKS", scene.shocks, percent(scene.shocks));
    gauge(painter, pos2(right, row(0.10)), -1.0, "CRACKLE", scene.crackle, percent(scene.crackle));
    let km = format!("{:.1}KM", scene.distance);
    gauge(painter, pos2(right, row(0.28)), -1.0, "RANGE", scene.distance / 20.0, km);

    // The big number, with a line to the engines.
    let plate = Rect::from_min_size(pos2(left, row(0.52)), vec2(76.0, 38.0));
    hazard_frame(painter, plate, 5.5, fade(ORANGE, 0.35 + 0.65 * power));
    text(painter, plate.center(), Align2::CENTER_CENTER, 19.0, AMBER, percent(scene.throttle) + "%");
    text(painter, plate.center_top() - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, 10.0, AMBER, "THROTTLE");
    callout(painter, plate.center_bottom(), point(-0.15, 0.0) - vec2(16.0, 2.0));

    gauge(painter, pos2(right, row(0.52)), -1.0, "BASS", scene.bass, percent(scene.bass));
}

/// A thin line that goes down first and then sideways, with a dot at its end.
fn callout(painter: &Painter, from: Pos2, to: Pos2) {
    let line = Stroke::new(1.0, GREY);
    painter.line(vec![from, pos2(from.x, to.y), to], line);
    painter.circle_filled(to, 2.0, WHITE);
}

/// Chevrons that stream downwards. More throttle: longer and brighter.
fn exhaust(painter: &Painter, top: Pos2, half_width: f32, bottom: f32, scene: &Scene) {
    let power = scene.throttle as f32;
    let reach = (bottom - top.y) * (0.25 + 0.75 * power);
    let flow = scene.time as f32 * 2.6 * (scene.exhaust_velocity / 3_000.0) as f32;
    const COUNT: usize = 9;
    for i in 0..COUNT {
        let along = (i as f32 + flow.fract()) / COUNT as f32;
        let y = top.y + 2.0 + along * reach;
        let w = half_width * (1.0 - 0.45 * along);
        let drop = w * 0.6;
        let thick = 7.0 * (1.0 - along) + 1.5;
        let upper = [pos2(top.x - w, y), pos2(top.x, y + drop), pos2(top.x + w, y)];
        let lower = upper.map(|p| p + vec2(0.0, thick));
        let color = if along < 0.35 { AMBER } else if along < 0.7 { ORANGE } else { RED };
        // Fade in at the top and out at the end, so nothing pops.
        let strength = power.sqrt() * (along * 8.0).min(1.0) * (1.0 - along).sqrt();
        band(painter, &upper, &lower, fade(color, strength), fade(color, strength * 0.6));
    }
}

/// Crackle: squares that flash beside the exhaust, new ones 12 times a second.
fn sparks(painter: &Painter, top: Pos2, bottom: f32, scene: &Scene) {
    let flash = (scene.time * 12.0) as i64;
    for i in 0..18 {
        let seed = flash * 100 + i;
        if random(seed) < (scene.crackle * scene.throttle) as f32 * 0.7 {
            let x = top.x + (random(seed + 31) - 0.5) * 130.0;
            let y = top.y + 14.0 + random(seed + 57) * (bottom - top.y - 20.0);
            let size = 2.0 + 3.0 * random(seed + 83);
            painter.rect_filled(Rect::from_center_size(pos2(x, y), vec2(size, size)), 0.0, AMBER);
        }
    }
}

/// A name in a bracket, with a small arc and a number below it.
/// `side` is 1 to build it to the right of `at`, -1 to the left.
fn gauge(painter: &Painter, at: Pos2, side: f32, name: &str, amount: f64, value: String) {
    let size = vec2(66.0, 18.0);
    let plate = Rect::from_two_pos(at, at + vec2(size.x * side, size.y));
    painter.rect_filled(plate, 0.0, BACKGROUND);
    let corner = 7.0;
    for (x, inwards) in [(plate.left(), corner), (plate.right(), -corner)] {
        let bracket = vec![
            pos2(x + inwards, plate.top()),
            pos2(x, plate.top()),
            pos2(x, plate.bottom()),
            pos2(x + inwards, plate.bottom()),
        ];
        painter.add(Shape::line(bracket, Stroke::new(1.2, GREY)));
    }
    text(painter, plate.center(), Align2::CENTER_CENTER, 11.0, WHITE, name);

    let amount = amount.clamp(0.0, 1.0) as f32;
    let center = at + vec2(13.0 * side, 35.0);
    arc(painter, center, 6.0, 10.0, 0.0, 1.0, FAINT);
    arc(painter, center, 6.0, 10.0, 0.0, amount, AMBER);
    painter.line_segment([center, on_circle(center, 10.0, amount)], Stroke::new(1.0, WHITE));
    let align = if side > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
    text(painter, center + vec2(17.0 * side, 0.0), align, 12.0, AMBER, value);
}
