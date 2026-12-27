use serde::{Deserialize, Serialize};
use tiny_skia::{Point, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Position and size in canvas units (1 unit = 1 px at 1x export).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Bounds {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The rectangle spanned by two corners given in any order.
    pub fn from_corners(a: [f32; 2], b: [f32; 2]) -> Self {
        Self::new(
            a[0].min(b[0]),
            a[1].min(b[1]),
            (a[0] - b[0]).abs(),
            (a[1] - b[1]).abs(),
        )
    }

    pub fn is_valid(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite() && value.abs() < 1.0e7)
            && self.width >= 0.0
            && self.height >= 0.0
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center(&self) -> [f32; 2] {
        [self.x + self.width / 2.0, self.y + self.height / 2.0]
    }

    pub fn contains(&self, point: [f32; 2]) -> bool {
        point[0] >= self.x
            && point[0] <= self.right()
            && point[1] >= self.y
            && point[1] <= self.bottom()
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }

    pub fn union(&self, other: &Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    pub fn union_all(items: impl IntoIterator<Item = Self>) -> Option<Self> {
        items.into_iter().reduce(|a, b| a.union(&b))
    }

    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    pub fn expanded(&self, amount: f32) -> Self {
        Self::new(
            self.x - amount,
            self.y - amount,
            self.width + 2.0 * amount,
            self.height + 2.0 * amount,
        )
    }

    pub fn corners(&self) -> [[f32; 2]; 4] {
        [
            [self.x, self.y],
            [self.right(), self.y],
            [self.right(), self.bottom()],
            [self.x, self.bottom()],
        ]
    }

    /// Axis-aligned box around this rectangle after `transform`.
    pub fn transformed(&self, transform: Transform) -> Self {
        let points = self.corners().map(|corner| map(transform, corner));
        let min = |axis: usize| points.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
        let max = |axis: usize| points.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
        Self::new(min(0), min(1), max(0) - min(0), max(1) - min(1))
    }
}

pub fn map(transform: Transform, point: [f32; 2]) -> [f32; 2] {
    let mut mapped = Point::from_xy(point[0], point[1]);
    transform.map_point(&mut mapped);
    [mapped.x, mapped.y]
}

/// How one side of an item follows its parent when the parent is resized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    /// Keeps the distance to the left or top edge.
    #[default]
    Start,
    Center,
    /// Keeps the distance to the right or bottom edge.
    End,
    /// Keeps the distance to both edges.
    Stretch,
    /// Keeps position and size as a share of the parent.
    Scale,
}

impl Anchor {
    pub const ALL: [Self; 5] = [
        Self::Start,
        Self::Center,
        Self::End,
        Self::Stretch,
        Self::Scale,
    ];

    /// Returns the new `(position, size)` after the parent changes length.
    pub fn apply(self, position: f32, size: f32, old: f32, new: f32) -> (f32, f32) {
        let growth = new - old;
        match self {
            Self::Start => (position, size),
            Self::Center => (position + growth / 2.0, size),
            Self::End => (position + growth, size),
            Self::Stretch => (position, (size + growth).max(0.0)),
            Self::Scale if old > 0.0 => (position * new / old, size * new / old),
            Self::Scale => (position, size),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Constraints {
    pub horizontal: Anchor,
    pub vertical: Anchor,
}

impl Constraints {
    pub const SCALE: Self = Self {
        horizontal: Anchor::Scale,
        vertical: Anchor::Scale,
    };

    pub fn apply(self, bounds: Bounds, old: [f32; 2], new: [f32; 2]) -> Bounds {
        let (x, width) = self
            .horizontal
            .apply(bounds.x, bounds.width, old[0], new[0]);
        let (y, height) = self.vertical.apply(bounds.y, bounds.height, old[1], new[1]);
        Bounds::new(x, y, width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_follow_the_parent() {
        let cases = [
            (Anchor::Start, (10.0, 20.0)),
            (Anchor::Center, (60.0, 20.0)),
            (Anchor::End, (110.0, 20.0)),
            (Anchor::Stretch, (10.0, 120.0)),
            (Anchor::Scale, (20.0, 40.0)),
        ];
        for (anchor, expected) in cases {
            assert_eq!(anchor.apply(10.0, 20.0, 100.0, 200.0), expected);
        }
        assert_eq!(Anchor::Scale.apply(1.0, 2.0, 0.0, 50.0), (1.0, 2.0));
        assert_eq!(Anchor::Stretch.apply(0.0, 10.0, 100.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn rotated_box_grows() {
        let square = Bounds::new(0.0, 0.0, 10.0, 10.0);
        let turned = square.transformed(Transform::from_rotate_at(45.0, 5.0, 5.0));
        assert!((turned.width - 14.142).abs() < 0.01);
        assert!((turned.center()[0] - 5.0).abs() < 0.001);
    }

    #[test]
    fn rejects_unusable_numbers() {
        assert!(!Bounds::new(f32::NAN, 0.0, 1.0, 1.0).is_valid());
        assert!(!Bounds::new(0.0, 0.0, -1.0, 1.0).is_valid());
        assert!(!Bounds::new(0.0, 0.0, f32::INFINITY, 1.0).is_valid());
        assert!(Bounds::new(-5.0, 0.0, 0.0, 1.0).is_valid());
    }
}
