use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiny_skia::Transform;

use super::{Bounds, Color, Direction, Id, Node};

/// A line that items snap to. `position` is relative to the artboard.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub direction: Direction,
    pub position: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutGrid {
    pub columns: u32,
    pub gutter: f32,
    pub margin: f32,
}

impl Default for LayoutGrid {
    fn default() -> Self {
        Self {
            columns: 12,
            gutter: 24.0,
            margin: 64.0,
        }
    }
}

impl LayoutGrid {
    /// Left edge and width of every column.
    pub fn columns(&self, artboard_width: f32) -> Vec<(f32, f32)> {
        let count = self.columns.max(1) as f32;
        let free = artboard_width - 2.0 * self.margin - (count - 1.0) * self.gutter;
        let width = free / count;
        if width <= 0.0 {
            return Vec::new();
        }
        (0..self.columns.max(1))
            .map(|i| (self.margin + i as f32 * (width + self.gutter), width))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artboard {
    pub id: Id,
    pub name: String,
    /// Position on the infinite canvas.
    pub bounds: Bounds,
    pub background: Option<Color>,
    /// Bottom to top. Shared with the undo history, so unchanged nodes cost
    /// nothing.
    pub nodes: Vec<Arc<Node>>,
    #[serde(default)]
    pub guides: Vec<Guide>,
    #[serde(default)]
    pub layout_grid: Option<LayoutGrid>,
    /// Margin kept free on every side, in percent of the artboard.
    #[serde(default)]
    pub safe_area: Option<f32>,
    /// How much of the height the prototype shows at once. The rest is
    /// scrolled.
    #[serde(default)]
    pub viewport: Option<f32>,
}

impl Artboard {
    pub fn new(id: Id, name: &str, bounds: Bounds) -> Self {
        Self {
            id,
            name: name.to_owned(),
            bounds,
            background: Some(Color::WHITE),
            nodes: Vec::new(),
            guides: Vec::new(),
            layout_grid: None,
            safe_area: None,
            viewport: None,
        }
    }

    /// Maps artboard coordinates to the canvas.
    pub fn transform(&self) -> Transform {
        Transform::from_translate(self.bounds.x, self.bounds.y)
    }

    pub fn safe_rect(&self) -> Option<Bounds> {
        let percent = self.safe_area?.clamp(0.0, 49.0) / 100.0;
        let (dx, dy) = (self.bounds.width * percent, self.bounds.height * percent);
        Some(Bounds::new(
            dx,
            dy,
            self.bounds.width - 2.0 * dx,
            self.bounds.height - 2.0 * dy,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_grid_fills_the_width() {
        let columns = LayoutGrid::default().columns(1440.0);
        assert_eq!(columns.len(), 12);
        let (left, width) = columns[11];
        assert!((left + width - (1440.0 - 64.0)).abs() < 0.01);
        assert!(LayoutGrid::default().columns(100.0).is_empty());
    }
}
