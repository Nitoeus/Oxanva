//! Snapping to other items, guides and the grid, and the lines that show it.

use crate::model::{Artboard, Axis, Bounds, Direction, Document, Id};

/// Something to draw while an item is being placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hint {
    /// A line at `at` that shows an alignment. A horizontal axis means that
    /// the x coordinate matches, so the line is vertical.
    Align {
        axis: Axis,
        at: f32,
        from: f32,
        to: f32,
    },
    /// A measured gap from `from` to `to` along `axis`.
    Distance {
        axis: Axis,
        from: f32,
        to: f32,
        at: f32,
    },
}

/// A coordinate worth snapping to, and where along it the source lies.
struct Line {
    at: f32,
    from: f32,
    to: f32,
}

pub struct Snapper {
    /// Lines per axis.
    lines: [Vec<Line>; 2],
    /// Boxes of the other items.
    boxes: Vec<Bounds>,
    board: Bounds,
    grid: Option<f32>,
    enabled: bool,
}

pub struct Snapped {
    pub delta: [f32; 2],
    pub hints: Vec<Hint>,
}

const AXES: [Axis; 2] = [Axis::Horizontal, Axis::Vertical];

impl Snapper {
    /// Collects everything on `board` that `moving` may snap to.
    pub fn new(
        document: &Document,
        board: &Artboard,
        moving: &[Id],
        grid: Option<f32>,
        enabled: bool,
    ) -> Self {
        let mut boxes = Vec::new();
        if enabled {
            for node in board.nodes.iter().filter(|node| node.visible) {
                let is_moving = moving
                    .iter()
                    .any(|id| *id == node.id || document.is_inside(*id, node.id));
                if !is_moving && let Some(bounds) = document.canvas_bounds(node.id) {
                    boxes.push(bounds);
                }
            }
            // Items inside a group also align with their siblings.
            let container = moving.first().and_then(|id| document.container_of(*id));
            if let Some(container) = container.filter(|id| *id != board.id) {
                let siblings = document.children(container).unwrap_or_default();
                let others = siblings.iter().filter(|node| !moving.contains(&node.id));
                boxes.extend(others.filter_map(|node| document.canvas_bounds(node.id)));
            }
        }
        let mut lines = [Vec::new(), Vec::new()];
        if enabled {
            let safe = board
                .safe_rect()
                .map(|r| r.translated(board.bounds.x, board.bounds.y));
            for bounds in boxes.iter().chain([&board.bounds]).chain(&safe) {
                for (lines, axis) in lines.iter_mut().zip(AXES) {
                    let (start, size) = span(bounds, axis);
                    let (from, length) = span(bounds, other(axis));
                    lines.extend([start, start + size / 2.0, start + size].map(|at| Line {
                        at,
                        from,
                        to: from + length,
                    }));
                }
            }
            if let Some(grid) = &board.layout_grid {
                for (start, width) in grid.columns(board.bounds.width) {
                    lines[0].extend([start, start + width].map(|x| Line {
                        at: board.bounds.x + x,
                        from: board.bounds.y,
                        to: board.bounds.bottom(),
                    }));
                }
            }
            for guide in &board.guides {
                let (index, start, across) = match guide.direction {
                    Direction::Vertical => (0, board.bounds.x, Axis::Vertical),
                    Direction::Horizontal => (1, board.bounds.y, Axis::Horizontal),
                };
                let (from, length) = span(&board.bounds, across);
                lines[index].push(Line {
                    at: start + guide.position,
                    from,
                    to: from + length,
                });
            }
        }
        Self {
            lines,
            boxes,
            board: board.bounds,
            grid,
            enabled,
        }
    }

    /// Snaps a moving box by its edges and centers.
    pub fn snap_box(&self, bounds: Bounds, reach: f32) -> Snapped {
        let mut delta = [0.0; 2];
        for (index, axis) in AXES.into_iter().enumerate() {
            let (start, size) = span(&bounds, axis);
            let points = [start, start + size / 2.0, start + size];
            let gap = self.even_gap(&bounds, axis);
            delta[index] = self
                .closest(index, &points, reach)
                .into_iter()
                .chain(gap.filter(|gap| gap.abs() <= reach))
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or_else(|| self.to_grid(index, start));
        }
        let placed = bounds.translated(delta[0], delta[1]);
        let mut hints = self.alignments(&placed, [true; 2]);
        if self.enabled {
            hints.extend(self.distances(&placed));
        }
        Snapped { delta, hints }
    }

    /// Snaps a point that is being dragged. Only `axes` that are on can move.
    pub fn snap_point(&self, point: [f32; 2], axes: [bool; 2], reach: f32) -> Snapped {
        let delta: [f32; 2] = std::array::from_fn(|index| {
            if !axes[index] {
                return 0.0;
            }
            self.closest(index, &[point[index]], reach)
                .unwrap_or_else(|| self.to_grid(index, point[index]))
        });
        let placed = Bounds::new(point[0] + delta[0], point[1] + delta[1], 0.0, 0.0);
        Snapped {
            delta,
            hints: self.alignments(&placed, axes),
        }
    }

    fn closest(&self, index: usize, points: &[f32], reach: f32) -> Option<f32> {
        self.lines[index]
            .iter()
            .flat_map(|line| points.iter().map(move |point| line.at - point))
            .filter(|distance| distance.abs() <= reach)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// Distance to the grid, or to whole units without one.
    fn to_grid(&self, index: usize, position: f32) -> f32 {
        let origin = [self.board.x, self.board.y][index];
        let step = self.grid.unwrap_or(1.0);
        ((position - origin) / step).round() * step + origin - position
    }

    fn alignments(&self, placed: &Bounds, axes: [bool; 2]) -> Vec<Hint> {
        let mut hints: Vec<Hint> = Vec::new();
        for (index, axis) in AXES.into_iter().enumerate().filter(|(i, _)| axes[*i]) {
            let (start, size) = span(placed, axis);
            let (from, length) = span(placed, other(axis));
            for point in [start, start + size / 2.0, start + size] {
                let matching = self.lines[index]
                    .iter()
                    .filter(|line| (line.at - point).abs() < 0.01);
                let reach = matching.fold(None, |reach: Option<[f32; 2]>, line| {
                    let [low, high] = reach.unwrap_or([from, from + length]);
                    Some([low.min(line.from), high.max(line.to)])
                });
                if let Some([from, to]) = reach {
                    let at = point;
                    hints.push(Hint::Align { axis, at, from, to });
                }
            }
        }
        hints.dedup();
        hints
    }

    /// The closest items before and after `bounds` that overlap it sideways.
    fn neighbors(&self, bounds: &Bounds, axis: Axis) -> [Option<Bounds>; 2] {
        let (start, size) = span(bounds, axis);
        let center = start + size / 2.0;
        let (across, length) = span(bounds, other(axis));
        let beside = self.boxes.iter().filter(|other_box| {
            let (from, size) = span(other_box, other(axis));
            from < across + length && across < from + size
        });
        let (mut before, mut after): (Option<Bounds>, Option<Bounds>) = (None, None);
        let end = |bounds: &Bounds| {
            let (start, size) = span(bounds, axis);
            start + size
        };
        for item in beside {
            let (item_start, _) = span(item, axis);
            if end(item) <= center && before.is_none_or(|b| end(&b) < end(item)) {
                before = Some(*item);
            } else if item_start >= center && after.is_none_or(|a| span(&a, axis).0 > item_start) {
                after = Some(*item);
            }
        }
        [before, after]
    }

    /// Distance to the place where the gaps on both sides are equal.
    fn even_gap(&self, bounds: &Bounds, axis: Axis) -> Option<f32> {
        let [Some(before), Some(after)] = self.neighbors(bounds, axis) else {
            return None;
        };
        let (start, size) = span(bounds, axis);
        let (before_start, before_size) = span(&before, axis);
        let left = before_start + before_size;
        let right = span(&after, axis).0;
        (right - left >= size).then_some((left + right - size) / 2.0 - start)
    }

    fn distances(&self, placed: &Bounds) -> Vec<Hint> {
        let mut hints = Vec::new();
        for axis in AXES {
            let (start, size) = span(placed, axis);
            let (across, length) = span(placed, other(axis));
            let (board_start, board_size) = span(&self.board, axis);
            let [before, after] = self.neighbors(placed, axis);
            let before = before.map_or(board_start, |bounds| {
                let (start, size) = span(&bounds, axis);
                start + size
            });
            let after = after.map_or(board_start + board_size, |bounds| span(&bounds, axis).0);
            let at = across + length / 2.0;
            for (from, to) in [(before, start), (start + size, after)] {
                if to - from >= 1.0 {
                    hints.push(Hint::Distance { axis, from, to, at });
                }
            }
        }
        hints
    }
}

/// Start and length along an axis.
fn span(bounds: &Bounds, axis: Axis) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (bounds.x, bounds.width),
        Axis::Vertical => (bounds.y, bounds.height),
    }
}

fn other(axis: Axis) -> Axis {
    match axis {
        Axis::Horizontal => Axis::Vertical,
        Axis::Vertical => Axis::Horizontal,
    }
}

#[cfg(test)]
mod tests;
