//! Drawing tools and colours shared by the instruments.

use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::f32::consts::TAU;

pub const BACKGROUND: Color32 = Color32::from_rgb(6, 7, 8);
pub const FAINT: Color32 = Color32::from_rgb(44, 46, 46);
pub const GREY: Color32 = Color32::from_rgb(140, 142, 138);
pub const WHITE: Color32 = Color32::from_rgb(232, 232, 224);
pub const AMBER: Color32 = Color32::from_rgb(255, 168, 56);
pub const ORANGE: Color32 = Color32::from_rgb(255, 98, 20);
pub const RED: Color32 = Color32::from_rgb(206, 32, 16);
pub const CYAN: Color32 = Color32::from_rgb(92, 204, 208);

/// The same colour, partly see-through. 0 = invisible, 1 = solid.
pub fn fade(color: Color32, amount: f32) -> Color32 {
    color.gamma_multiply(amount.clamp(0.0, 1.0))
}

/// A point on a circle. `turn` goes from 0 to 1, clockwise from the top.
pub fn on_circle(center: Pos2, radius: f32, turn: f32) -> Pos2 {
    let angle = (turn - 0.25) * TAU;
    center + vec2(angle.cos(), angle.sin()) * radius
}

pub fn text(painter: &Painter, at: Pos2, align: Align2, size: f32, color: Color32, text: impl ToString) -> Rect {
    painter.text(at, align, text, FontId::monospace(size), color)
}

/// Fills the space between two outlines with the same number of points. The
/// colour blends from one outline to the other.
pub fn band(painter: &Painter, a: &[Pos2], b: &[Pos2], color_a: Color32, color_b: Color32) {
    let mut mesh = Mesh::default();
    for (&p, &q) in a.iter().zip(b) {
        mesh.colored_vertex(p, color_a);
        mesh.colored_vertex(q, color_b);
    }
    // Two triangles for every step along the outlines.
    for i in 1..a.len().min(b.len()) as u32 {
        let (now, before) = (i * 2, i * 2 - 2);
        mesh.add_triangle(before, before + 1, now);
        mesh.add_triangle(before + 1, now, now + 1);
    }
    painter.add(Shape::mesh(mesh));
}

/// A thick arc. `from` and `to` are turns, like in `on_circle`.
pub fn arc(painter: &Painter, center: Pos2, inner: f32, outer: f32, from: f32, to: f32, color: Color32) {
    let steps = ((to - from).abs() * 90.0).ceil().max(1.0) as usize;
    let along = |radius: f32| -> Vec<Pos2> {
        (0..=steps).map(|i| on_circle(center, radius, from + (to - from) * i as f32 / steps as f32)).collect()
    };
    band(painter, &along(inner), &along(outer), color, color);
}

/// Moves a closed outline outwards by `distance` (inwards if negative), and
/// keeps its corners sharp. The points must go clockwise.
pub fn grow(outline: &[Pos2], distance: f32) -> Vec<Pos2> {
    let n = outline.len();
    // The direction pointing straight out of the edge from a to b.
    let out = |a: Pos2, b: Pos2| -> Vec2 {
        let d = (b - a).normalized();
        vec2(d.y, -d.x)
    };
    (0..n)
        .map(|i| {
            let here = outline[i];
            let before = out(outline[(i + n - 1) % n], here);
            let after = out(here, outline[(i + 1) % n]);
            // A corner must move further than its edges: by 1 / cos(half the
            // turn). Very sharp corners would shoot off, so stop at 3 times.
            let middle = (before + after).normalized();
            let stretch = 1.0 / middle.dot(after).max(1.0 / 3.0);
            here + middle * distance * stretch
        })
        .collect()
}

/// Closes an outline, so `band` goes all the way round.
pub fn closed(mut outline: Vec<Pos2>) -> Vec<Pos2> {
    outline.extend(outline.first().copied());
    outline
}

/// The shape of a rubber band around all the points, clockwise.
pub fn hull(mut points: Vec<Pos2>) -> Vec<Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    // Walk from left to right, and drop every point where the band would
    // have to bend inwards. Then do the same on the way back.
    let half = |points: &mut dyn Iterator<Item = Pos2>| {
        let mut band: Vec<Pos2> = Vec::new();
        for p in points {
            while let [.., a, b] = band[..] {
                let (u, v) = (b - a, p - b);
                if u.x * v.y - u.y * v.x > 0.0 {
                    break;
                }
                band.pop();
            }
            band.push(p);
        }
        band.pop(); // the other half starts with this one
        band
    };
    let mut around = half(&mut points.iter().copied());
    around.extend(half(&mut points.iter().rev().copied()));
    around
}

pub fn hexagon(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let corners: Vec<Pos2> = (0..6).map(|i| on_circle(center, radius, i as f32 / 6.0)).collect();
    painter.add(Shape::convex_polygon(corners, BACKGROUND, Stroke::new(1.5, color)));
    painter.circle_filled(center, radius * 0.35, WHITE);
}

/// A frame of diagonal warning stripes around `rect`.
pub fn hazard_frame(painter: &Painter, rect: Rect, thickness: f32, color: Color32) {
    let stripe = thickness * 1.5;
    for y in [rect.top(), rect.bottom() - thickness] {
        let mut x = rect.left();
        while x + stripe <= rect.right() + 0.5 {
            let points = vec![
                pos2(x + thickness * 0.6, y),
                pos2((x + stripe).min(rect.right()), y),
                pos2(x + stripe - thickness * 0.6, y + thickness),
                pos2(x, y + thickness),
            ];
            painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
            x += stripe * 1.35;
        }
    }
    for x in [rect.left(), rect.right()] {
        painter.vline(x, rect.y_range(), Stroke::new(1.0, color));
    }
}

/// A random number from 0 to 1 that is always the same for the same input.
pub fn random(seed: i64) -> f32 {
    let mut x = seed as u64 ^ 0x9E37_79B9_7F4A_7C15;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_is_clockwise_and_leaves_out_inner_points() {
        let points = [(0.0, 0.0), (10.0, 10.0), (5.0, 4.0), (10.0, 0.0), (5.0, 0.0), (0.0, 10.0)];
        let hull = hull(points.map(|(x, y)| pos2(x, y)).to_vec());
        assert_eq!(hull, [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)]);
    }

    #[test]
    fn growing_a_square_moves_every_side() {
        let square = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
        let bigger = grow(&square, 2.0);
        let expected = [pos2(-2.0, -2.0), pos2(12.0, -2.0), pos2(12.0, 12.0), pos2(-2.0, 12.0)];
        for (a, b) in bigger.iter().zip(expected) {
            assert!(a.distance(b) < 0.001, "{a:?} should be {b:?}");
        }
    }
}
