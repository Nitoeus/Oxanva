//! Polygons, stars and rectangles with smooth corners.

use tiny_skia::{Path, PathBuilder};

use super::fitted_radii;

/// A regular polygon, corner up, stretched to fill the box. With `inner` it is
/// a star whose inner corners have that share of the size.
pub fn polygon(width: f32, height: f32, corners: u32, inner: Option<f32>) -> Option<Path> {
    let corners = corners.clamp(3, 100);
    let count = if inner.is_some() {
        corners * 2
    } else {
        corners
    };
    let points: Vec<[f32; 2]> = (0..count)
        .map(|index| {
            let angle = index as f32 / count as f32 * std::f32::consts::TAU;
            let radius = match inner {
                Some(inner) if index % 2 == 1 => inner.clamp(0.01, 1.0),
                _ => 1.0,
            };
            [angle.sin() * radius, -angle.cos() * radius]
        })
        .collect();
    let range = |axis: usize| {
        let values = points.iter().map(|p| p[axis]);
        values.fold((f32::MAX, f32::MIN), |(min, max), v| {
            (min.min(v), max.max(v))
        })
    };
    let ((left, right), (top, bottom)) = (range(0), range(1));
    let mut path = PathBuilder::new();
    for (index, [x, y]) in points.iter().enumerate() {
        let x = (x - left) / (right - left) * width;
        let y = (y - top) / (bottom - top) * height;
        if index == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    path.close();
    path.finish()
}

/// A rectangle whose sides bend slowly into the corners, so that there is no
/// visible point where a straight line ends.
pub fn smooth_rectangle(width: f32, height: f32, radii: [f32; 4], smoothing: f32) -> Option<Path> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let radii = fitted_radii(width, height, radii);
    let room = width.min(height) / 2.0;
    // Corner and the directions into and out of it, clockwise.
    let corners = [
        ([0.0, 0.0], [0.0, -1.0], [1.0, 0.0]),
        ([width, 0.0], [1.0, 0.0], [0.0, 1.0]),
        ([width, height], [0.0, 1.0], [-1.0, 0.0]),
        ([0.0, height], [-1.0, 0.0], [0.0, -1.0]),
    ];
    let mut path = PathBuilder::new();
    for (index, (corner, into, out)) in corners.into_iter().enumerate() {
        let curve = Corner::new(radii[index], smoothing.clamp(0.0, 1.0), room);
        // `along` runs into the corner and `across` out of it.
        let place = |[along, across]: [f32; 2]| -> [f32; 2] {
            std::array::from_fn(|axis| {
                corner[axis] + into[axis] * (along - curve.length) + out[axis] * across
            })
        };
        let [start, curves @ ..] = curve.points().map(place);
        if index == 0 {
            path.move_to(start[0], start[1]);
        } else {
            path.line_to(start[0], start[1]);
        }
        for [a, b, c] in curves.as_chunks::<3>().0 {
            path.cubic_to(a[0], a[1], b[0], b[1], c[0], c[1]);
        }
    }
    path.close();
    path.finish()
}

/// Measures of one corner: a soft curve, a piece of a circle and the soft
/// curve again.
struct Corner {
    radius: f32,
    /// How far from the corner the curve starts.
    length: f32,
    /// Half of the angle that the soft curves take from the circle.
    lean: f32,
}

impl Corner {
    fn new(radius: f32, smoothing: f32, room: f32) -> Self {
        let length = ((1.0 + smoothing) * radius).min(room.max(radius));
        let smoothing = if radius > 0.0 {
            length / radius - 1.0
        } else {
            0.0
        };
        Self {
            radius,
            length,
            lean: 45.0_f32.to_radians() * smoothing,
        }
    }

    /// Start point and three cubic curves.
    fn points(&self) -> [[f32; 2]; 10] {
        let Self {
            radius,
            length,
            lean,
        } = *self;
        let (sin, cos) = lean.sin_cos();
        // The circle runs from `lean` to its mirror image at the diagonal.
        let arc = std::f32::consts::FRAC_PI_2 - 2.0 * lean;
        let across = (arc / 2.0).sin() * radius * std::f32::consts::SQRT_2;
        let near = radius * (lean / 2.0).tan();
        let (c, d) = (near * cos, near * sin);
        let b = (length - across - c - d) / 3.0;
        let a = 2.0 * b;

        let first = [a + b + c, d];
        let second = [first[0] + across, first[1] + across];
        let handle = 4.0 / 3.0 * (arc / 4.0).tan() * radius;
        [
            [0.0, 0.0],
            [a, 0.0],
            [a + b, 0.0],
            first,
            [first[0] + cos * handle, first[1] + sin * handle],
            [second[0] - sin * handle, second[1] - cos * handle],
            second,
            [length, length - a - b],
            [length, length - a],
            [length, length],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::shapes::rounded_rectangle;

    #[test]
    fn without_smoothing_corners_are_round() {
        let smooth = smooth_rectangle(100.0, 80.0, [20.0; 4], 0.0).unwrap();
        let round = rounded_rectangle(100.0, 80.0, [20.0; 4]).unwrap();
        let middle = |path: &Path| {
            let lines = crate::ops::flatten::flatten(path, tiny_skia::Transform::identity());
            crate::ops::flatten::distance(&lines, true, [0.0, 0.0])
        };
        assert!((middle(&smooth) - middle(&round)).abs() < 0.05);
    }

    #[test]
    fn smooth_corners_stay_in_the_box() {
        for (radii, smoothing) in [
            ([20.0; 4], 1.0),
            ([200.0; 4], 0.6),
            ([0.0, 30.0, 0.0, 5.0], 0.8),
        ] {
            let path = smooth_rectangle(100.0, 60.0, radii, smoothing).unwrap();
            let bounds = path.compute_tight_bounds().unwrap();
            assert!(bounds.left() > -0.01 && bounds.top() > -0.01, "{bounds:?}");
            assert!((bounds.width() - 100.0).abs() < 0.02, "{bounds:?}");
            assert!((bounds.height() - 60.0).abs() < 0.02, "{bounds:?}");
        }
    }

    #[test]
    fn stars_have_inner_corners() {
        let star = polygon(100.0, 100.0, 5, Some(0.4)).unwrap();
        assert_eq!(star.points().len(), 10);
    }
}
