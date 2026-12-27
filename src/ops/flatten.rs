//! Paths as straight lines.

use tiny_skia::{Path, PathSegment, Transform};

use crate::model::geometry_map;

use super::polygon::Polygon;

/// Largest distance between a curve and the lines that replace it.
const TOLERANCE: f64 = 0.05;

/// Replaces curves by short lines.
pub fn flatten(path: &Path, transform: Transform) -> Vec<Polygon> {
    let map = |p: tiny_skia::Point| geometry_map(transform, [p.x, p.y]).map(f64::from);
    let mut polygons: Vec<Polygon> = Vec::new();
    for segment in path.segments() {
        let last = polygons.last().and_then(|p| p.last()).copied();
        match (segment, last) {
            (PathSegment::MoveTo(p), _) => polygons.push(vec![map(p)]),
            (PathSegment::LineTo(p), Some(_)) => push(&mut polygons, map(p)),
            (PathSegment::QuadTo(c, p), Some(start)) => {
                let (c, p) = (map(c), map(p));
                let toward = |a: [f64; 2]| -> [f64; 2] {
                    std::array::from_fn(|i| a[i] + (c[i] - a[i]) * 2.0 / 3.0)
                };
                curve(&mut polygons, [start, toward(start), toward(p), p]);
            }
            (PathSegment::CubicTo(a, b, p), Some(start)) => {
                curve(&mut polygons, [start, map(a), map(b), map(p)]);
            }
            _ => {}
        }
    }
    polygons
}

fn push(polygons: &mut [Polygon], point: [f64; 2]) {
    if let Some(polygon) = polygons.last_mut() {
        polygon.push(point);
    }
}

fn curve(polygons: &mut [Polygon], [a, b, c, d]: [[f64; 2]; 4]) {
    let bend = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (p[0] - 2.0 * q[0] + r[0]).hypot(p[1] - 2.0 * q[1] + r[1])
    };
    let bend = bend(a, b, c).max(bend(b, c, d));
    let steps = (0.75 * bend / TOLERANCE).sqrt().ceil().clamp(1.0, 100.0) as u32;
    for step in 1..=steps {
        let t = f64::from(step) / f64::from(steps);
        let s = 1.0 - t;
        push(
            polygons,
            std::array::from_fn(|i| {
                s * s * s * a[i]
                    + 3.0 * s * s * t * b[i]
                    + 3.0 * s * t * t * c[i]
                    + t * t * t * d[i]
            }),
        );
    }
}

/// Whether a point is inside the area that filling the path would paint.
pub fn contains(polygons: &[Polygon], point: [f64; 2]) -> bool {
    let winding: i32 = polygons
        .iter()
        .flat_map(|polygon| {
            let next = polygon.iter().cycle().skip(1);
            polygon.iter().zip(next)
        })
        .map(|(a, b)| {
            let side = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
            if a[1] <= point[1] && b[1] > point[1] && side > 0.0 {
                1
            } else if a[1] > point[1] && b[1] <= point[1] && side < 0.0 {
                -1
            } else {
                0
            }
        })
        .sum();
    winding != 0
}

/// Distance from a point to the closest line of the path.
pub fn distance(polygons: &[Polygon], closed: bool, point: [f64; 2]) -> f64 {
    let mut closest = f64::MAX;
    for polygon in polygons {
        let closing = closed.then(|| (polygon.last(), polygon.first()));
        let closing = closing.and_then(|(a, b)| Some((a?, b?)));
        for (a, b) in polygon.iter().zip(polygon.iter().skip(1)).chain(closing) {
            let direction = [b[0] - a[0], b[1] - a[1]];
            let offset = [point[0] - a[0], point[1] - a[1]];
            let length_squared = direction[0].powi(2) + direction[1].powi(2);
            let along = offset[0] * direction[0] + offset[1] * direction[1];
            let t = if length_squared > 0.0 {
                (along / length_squared).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let gap = [offset[0] - t * direction[0], offset[1] - t * direction[1]];
            closest = closest.min(gap[0].hypot(gap[1]));
        }
    }
    closest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::shapes::rounded_rectangle;

    #[test]
    fn finds_points_inside_and_near_a_shape() {
        let path = rounded_rectangle(100.0, 50.0, [20.0; 4]).unwrap();
        let lines = flatten(&path, Transform::from_translate(10.0, 0.0));
        assert!(contains(&lines, [60.0, 25.0]));
        assert!(!contains(&lines, [11.0, 1.0]), "outside the round corner");
        assert!((distance(&lines, true, [60.0, 55.0]) - 5.0).abs() < 0.01);
    }
}
