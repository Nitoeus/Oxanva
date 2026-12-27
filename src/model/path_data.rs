use serde::{Deserialize, Serialize};

use super::Bounds;

/// A Bézier anchor. Handles are offsets from `position`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PathPoint {
    pub position: [f32; 2],
    #[serde(default)]
    pub handle_in: [f32; 2],
    #[serde(default)]
    pub handle_out: [f32; 2],
}

impl PathPoint {
    pub const fn corner(position: [f32; 2]) -> Self {
        Self {
            position,
            handle_in: [0.0; 2],
            handle_out: [0.0; 2],
        }
    }

    pub fn is_corner(&self) -> bool {
        self.handle_in == [0.0; 2] && self.handle_out == [0.0; 2]
    }

    pub fn control_in(&self) -> [f32; 2] {
        add(self.position, self.handle_in)
    }

    pub fn control_out(&self) -> [f32; 2] {
        add(self.position, self.handle_out)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Contour {
    pub points: Vec<PathPoint>,
    pub closed: bool,
}

/// A vector path. Inside a node, coordinates run from 0 to 1 across the node's
/// bounds, so resizing the node scales the path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PathData {
    pub contours: Vec<Contour>,
}

impl PathData {
    /// Tight bounds of the curves, found by sampling them.
    pub fn bounds(&self) -> Option<Bounds> {
        const SAMPLES: u16 = 32;
        let mut points = Vec::new();
        for contour in &self.contours {
            points.extend(contour.points.iter().map(|p| p.position));
            for (from, to) in contour.segments() {
                if from.handle_out == [0.0; 2] && to.handle_in == [0.0; 2] {
                    continue;
                }
                points.extend((1..SAMPLES).map(|i| {
                    let t = f32::from(i) / f32::from(SAMPLES);
                    cubic(from, to, t)
                }));
            }
        }
        Bounds::union_all(points.iter().map(|p| Bounds::new(p[0], p[1], 0.0, 0.0)))
    }

    /// Splits an absolute path into its bounds and a 0 to 1 path.
    pub fn normalized(&self) -> Option<(Bounds, Self)> {
        let bounds = self.bounds()?;
        let inverse = |size: f32| if size > 0.0 { 1.0 / size } else { 0.0 };
        let scale = [inverse(bounds.width), inverse(bounds.height)];
        Some((bounds, self.mapped([-bounds.x, -bounds.y], scale)))
    }

    /// Scales a 0 to 1 path to `size`.
    pub fn scaled(&self, size: [f32; 2]) -> Self {
        self.mapped([0.0; 2], size)
    }

    /// Moves by `offset` first and then multiplies by `scale`.
    pub fn mapped(&self, offset: [f32; 2], scale: [f32; 2]) -> Self {
        let mut result = self.clone();
        for point in result.contours.iter_mut().flat_map(|c| &mut c.points) {
            for axis in 0..2 {
                point.position[axis] = (point.position[axis] + offset[axis]) * scale[axis];
                point.handle_in[axis] *= scale[axis];
                point.handle_out[axis] *= scale[axis];
            }
        }
        result
    }

    pub fn is_valid(&self) -> bool {
        self.contours.iter().flat_map(|c| &c.points).all(|p| {
            [p.position, p.handle_in, p.handle_out]
                .iter()
                .flatten()
                .all(|value| value.is_finite())
        })
    }
}

impl Contour {
    /// Consecutive point pairs, including the closing one.
    pub fn segments(&self) -> impl Iterator<Item = (&PathPoint, &PathPoint)> {
        let closing = (self.closed && self.points.len() > 1)
            .then(|| (&self.points[self.points.len() - 1], &self.points[0]));
        self.points
            .windows(2)
            .map(|pair| (&pair[0], &pair[1]))
            .chain(closing)
    }
}

pub fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn cubic(from: &PathPoint, to: &PathPoint, t: f32) -> [f32; 2] {
    let (a, b, c, d) = (
        from.position,
        from.control_out(),
        to.control_in(),
        to.position,
    );
    let s = 1.0 - t;
    std::array::from_fn(|i| {
        s * s * s * a[i] + 3.0 * s * s * t * b[i] + 3.0 * s * t * t * c[i] + t * t * t * d[i]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_and_scaling_round_trips() {
        let path = PathData {
            contours: vec![Contour {
                points: vec![
                    PathPoint::corner([10.0, 20.0]),
                    PathPoint {
                        position: [110.0, 20.0],
                        handle_in: [0.0, 40.0],
                        handle_out: [0.0, 0.0],
                    },
                ],
                closed: true,
            }],
        };
        let (bounds, unit) = path.normalized().unwrap();
        assert_eq!((bounds.x, bounds.width), (10.0, 100.0));
        assert!(bounds.height > 10.0, "the curve bulges below its points");
        let back = unit
            .scaled([bounds.width, bounds.height])
            .mapped([bounds.x, bounds.y], [1.0, 1.0]);
        let point = back.contours[0].points[1];
        assert!((point.position[0] - 110.0).abs() < 0.001);
        assert!((point.handle_in[1] - 40.0).abs() < 0.001);
    }

    #[test]
    fn flat_and_empty_paths_are_safe() {
        assert!(PathData::default().normalized().is_none());
        let line = PathData {
            contours: vec![Contour {
                points: vec![PathPoint::corner([0.0, 5.0]), PathPoint::corner([9.0, 5.0])],
                closed: false,
            }],
        };
        let (bounds, unit) = line.normalized().unwrap();
        assert_eq!(bounds.height, 0.0);
        assert!(unit.is_valid());
    }
}
