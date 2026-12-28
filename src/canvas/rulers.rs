//! Rulers, draggable guides, grids and safe areas.

use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::editor::Editor;
use crate::model::{Artboard, Bounds, Direction, Guide, Id};

use super::{Projection, Stage};

const THICKNESS: f32 = 20.0;
/// Closest distance between grid lines and between ruler labels, on screen.
const GRID_SPACING: f32 = 8.0;
const LABEL_SPACING: f32 = 60.0;

/// The guide direction that dragging out of a ruler gives.
pub fn ruler_at(area: Rect, position: Pos2) -> Option<Direction> {
    if position.y < area.top() + THICKNESS {
        Some(Direction::Horizontal)
    } else if position.x < area.left() + THICKNESS {
        Some(Direction::Vertical)
    } else {
        None
    }
}

/// The guide under the pointer: artboard, index and direction.
pub fn guide_at(
    editor: &Editor,
    projection: &Projection,
    position: Pos2,
) -> Option<(Id, usize, Direction)> {
    editor.boards().iter().rev().find_map(|board| {
        let frame = projection.rect(board.bounds);
        if !frame.contains(position) {
            return None;
        }
        let index = board.guides.iter().position(|guide| {
            let place = guide_position(projection, board, guide);
            let distance = match guide.direction {
                Direction::Vertical => position.x - place,
                Direction::Horizontal => position.y - place,
            };
            distance.abs() <= 3.0
        })?;
        Some((board.id, index, board.guides[index].direction))
    })
}

fn guide_position(projection: &Projection, board: &Artboard, guide: &Guide) -> f32 {
    let point = projection.to_screen([
        board.bounds.x + guide.position,
        board.bounds.y + guide.position,
    ]);
    match guide.direction {
        Direction::Vertical => point.x,
        Direction::Horizontal => point.y,
    }
}

/// Moves or creates a guide. Dropping it outside the artboard removes it.
pub fn drag_guide(
    editor: &mut Editor,
    existing: Option<(Id, usize)>,
    direction: Direction,
    point: [f32; 2],
) {
    let boards = editor.boards();
    let target = boards.iter().rev().find(|b| b.bounds.contains(point));
    let target = target.map(|board| (board.id, board.bounds));
    editor.update_gesture(|document| {
        if let Some((board, index)) = existing
            && let Some(board) = document.board_mut(board)
        {
            board.guides.remove(index);
        }
        let Some((board, bounds)) = target else {
            return;
        };
        if let Some(board) = document.board_mut(board) {
            let position = match direction {
                Direction::Vertical => point[0] - bounds.x,
                Direction::Horizontal => point[1] - bounds.y,
            };
            board.guides.push(Guide {
                direction,
                position: position.round(),
            });
        }
    });
}

/// The grid, layout columns, safe area and guides of one artboard.
pub fn paint_board_guides(
    painter: &Painter,
    projection: &Projection,
    board: &Artboard,
    stage: &Stage<'_>,
) {
    let palette = stage.palette;
    let frame = projection.rect(board.bounds);
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(frame));
    if !painter.clip_rect().is_positive() {
        return;
    }
    if stage.options.grid {
        paint_grid(&painter, projection, board, stage);
    }
    if let Some(grid) = &board.layout_grid {
        for (x, width) in grid.columns(board.bounds.width) {
            let column = Bounds::new(
                board.bounds.x + x,
                board.bounds.y,
                width,
                board.bounds.height,
            );
            let color = palette.accent.gamma_multiply(0.12);
            painter.rect_filled(projection.rect(column), 0.0, color);
        }
    }
    let stroke = Stroke::new(1.0, palette.guide);
    if let Some(safe) = board.safe_rect() {
        let rect = projection.rect(safe.translated(board.bounds.x, board.bounds.y));
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
            rect.left_top(),
        ];
        painter.extend(Shape::dashed_line(&corners, stroke, 6.0, 4.0));
    }
    if stage.options.rulers {
        for guide in &board.guides {
            let place = guide_position(projection, board, guide);
            match guide.direction {
                Direction::Vertical => painter.vline(place, frame.y_range(), stroke),
                Direction::Horizontal => painter.hline(frame.x_range(), place, stroke),
            };
        }
    }
}

fn paint_grid(painter: &Painter, projection: &Projection, board: &Artboard, stage: &Stage<'_>) {
    let mut step = stage.options.grid_size.max(1.0);
    while step * projection.zoom < GRID_SPACING {
        step *= 2.0;
    }
    let stroke = Stroke::new(1.0, stage.palette.accent.gamma_multiply(0.18));
    let frame = projection.rect(board.bounds);
    let clip = painter.clip_rect();
    let step = step * projection.zoom;
    let mut x = frame.left() + ((clip.left() - frame.left()) / step).ceil() * step;
    while x < clip.right() {
        painter.vline(x, clip.y_range(), stroke);
        x += step;
    }
    let mut y = frame.top() + ((clip.top() - frame.top()) / step).ceil() * step;
    while y < clip.bottom() {
        painter.hline(clip.x_range(), y, stroke);
        y += step;
    }
}

/// Round distance between labels: 1, 2 or 5 times a power of ten.
fn label_step(zoom: f32) -> f32 {
    let smallest = LABEL_SPACING / zoom;
    let power = 10.0_f32.powf(smallest.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|factor| factor * power)
        .find(|step| *step >= smallest)
        .unwrap_or(10.0 * power)
        .max(1.0)
}

/// Rulers along the top and left edges, counted from the active artboard.
pub fn show(
    painter: &Painter,
    projection: &Projection,
    stage: &Stage<'_>,
    pointer: Option<[f32; 2]>,
) {
    let palette = stage.palette;
    let area = projection.area;
    let zero = stage
        .editor
        .board()
        .map_or([0.0; 2], |board| [board.bounds.x, board.bounds.y]);
    let zero = projection.to_screen(zero);
    let step = label_step(projection.zoom);
    let font = FontId::proportional(9.0);
    let line = Stroke::new(1.0, palette.border);
    let mark = Stroke::new(1.0, palette.muted);

    let top = Rect::from_min_size(area.min, vec2(area.width(), THICKNESS));
    let left = Rect::from_min_size(area.min, vec2(THICKNESS, area.height()));
    for (index, strip) in [left, top].into_iter().enumerate() {
        let painter = painter.with_clip_rect(painter.clip_rect().intersect(strip));
        painter.rect_filled(strip, 0.0, palette.panel);
        let is_top = index == 1;
        let (start, end, origin) = if is_top {
            (strip.left(), strip.right(), zero.x)
        } else {
            (strip.top(), strip.bottom(), zero.y)
        };
        let step_on_screen = step * projection.zoom;
        let mut number = ((start - origin) / step_on_screen).floor();
        while origin + number * step_on_screen < end {
            let place = origin + number * step_on_screen;
            let text = format!("{}", number * step);
            if is_top {
                painter.vline(place, top.y_range(), line);
                let at = pos2(place + 3.0, top.center().y);
                painter.text(at, Align2::LEFT_CENTER, text, font.clone(), palette.muted);
            } else {
                painter.hline(left.x_range(), place, line);
                paint_vertical(&painter, pos2(left.center().x, place + 3.0), text, stage);
            }
            number += 1.0;
        }
        if let Some(point) = pointer.map(|point| projection.to_screen(point)) {
            if is_top {
                painter.vline(point.x, top.y_range(), mark);
            } else {
                painter.hline(left.x_range(), point.y, mark);
            }
        }
    }
    let corner = Rect::from_min_size(area.min, vec2(THICKNESS, THICKNESS));
    painter.rect_filled(corner, 0.0, palette.panel);
}

/// Text that runs downward, starting at `start`.
fn paint_vertical(painter: &Painter, start: Pos2, text: String, stage: &Stage<'_>) {
    let color = stage.palette.muted;
    let galley = painter.layout_no_wrap(text, FontId::proportional(9.0), color);
    let position = start + vec2(galley.size().y / 2.0, 0.0);
    let shape = eframe::egui::epaint::TextShape::new(position, galley, color)
        .with_angle(std::f32::consts::FRAC_PI_2);
    painter.add(shape);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::rectangles;

    #[test]
    fn labels_are_round_and_far_enough_apart() {
        assert_eq!(label_step(1.0), 100.0);
        assert_eq!(label_step(3.5), 20.0);
        assert_eq!(label_step(0.1), 1000.0);
        assert_eq!(label_step(64.0), 1.0);
    }

    #[test]
    fn guides_are_created_moved_and_removed() {
        let mut editor = Editor::new(rectangles(&[]), None);
        drag_guide(&mut editor, None, Direction::Vertical, [50.4, 10.0]);
        drag_guide(&mut editor, None, Direction::Vertical, [80.0, 10.0]);
        editor.end_gesture();
        let guides = |editor: &Editor| editor.document().artboards[0].guides.clone();
        assert_eq!(guides(&editor).len(), 1);
        assert_eq!(guides(&editor)[0].position, 80.0);
        let outside = [-50.0, 10.0];
        drag_guide(&mut editor, Some((1, 0)), Direction::Vertical, outside);
        editor.end_gesture();
        assert!(guides(&editor).is_empty());
    }
}
