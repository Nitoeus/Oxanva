//! Rings, pies and arcs.

use tiny_skia::{Path, PathBuilder};

use crate::model::ArcShape;

/// The part of an ellipse that `arc` describes.
pub fn arc(width: f32, height: f32, arc: ArcShape) -> Option<Path> {
    let radii = [width / 2.0, height / 2.0];
    let hole = arc.hole.clamp(0.0, 0.99);
    let inner = radii.map(|radius| radius * hole);
    let sweep = arc.sweep.clamp(-360.0, 360.0);
    let (from, to) = (arc.start, arc.start + sweep);
    let mut path = PathBuilder::new();
    let place = |angle: f32, [rx, ry]: [f32; 2]| {
        let (sin, cos) = angle.to_radians().sin_cos();
        [radii[0] + sin * rx, radii[1] - cos * ry]
    };
    let start = place(from, radii);
    path.move_to(start[0], start[1]);
    turn(&mut path, radii, radii, from, to);
    if sweep.abs() >= 360.0 {
        path.close();
        if hole > 0.0 {
            let start = place(to, inner);
            path.move_to(start[0], start[1]);
        }
    } else {
        // Without a hole this is the center.
        let corner = place(to, inner);
        path.line_to(corner[0], corner[1]);
    }
    if hole > 0.0 {
        // The other way round, so that the hole stays empty.
        turn(&mut path, radii, inner, to, from);
        path.close();
    } else if sweep.abs() < 360.0 {
        path.close();
    }
    path.finish()
}

/// Adds curves around `center`; the path is already at the first angle.
fn turn(path: &mut PathBuilder, center: [f32; 2], [rx, ry]: [f32; 2], from: f32, to: f32) {
    let steps = ((to - from).abs() / 90.0).ceil().max(1.0);
    let step = ((to - from) / steps).to_radians();
    let handle = 4.0 / 3.0 * (step / 4.0).tan();
    for index in 0..steps as u32 {
        let start = from.to_radians() + step * index as f32;
        let end = start + step;
        let point = |angle: f32, along: f32| {
            let (sin, cos) = angle.sin_cos();
            [
                center[0] + (sin + cos * along) * rx,
                center[1] - (cos - sin * along) * ry,
            ]
        };
        let (a, b, c) = (point(start, handle), point(end, -handle), point(end, 0.0));
        path.cubic_to(a[0], a[1], b[0], b[1], c[0], c[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::flatten::{contains, flatten};
    use tiny_skia::Transform;

    fn covers(arc_shape: ArcShape, point: [f64; 2]) -> bool {
        let path = arc(100.0, 100.0, arc_shape).unwrap();
        contains(&flatten(&path, Transform::identity()), point)
    }

    #[test]
    fn rings_have_a_hole() {
        let ring = ArcShape {
            hole: 0.5,
            ..ArcShape::FULL
        };
        assert!(!covers(ring, [50.0, 50.0]));
        assert!(!covers(ring, [50.0, 30.0]));
        assert!(covers(ring, [50.0, 10.0]) && covers(ring, [10.0, 50.0]));
    }

    #[test]
    fn arcs_run_clockwise_from_the_top() {
        let quarter = ArcShape {
            start: 0.0,
            sweep: 90.0,
            hole: 0.0,
        };
        assert!(covers(quarter, [70.0, 30.0]));
        assert!(!covers(quarter, [30.0, 30.0]) && !covers(quarter, [70.0, 70.0]));
    }
}
