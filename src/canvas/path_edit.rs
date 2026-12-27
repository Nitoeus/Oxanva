//! The pen tool and editing the points of a path.

mod paint;

mod pen;

use eframe::egui::{Color32, Modifiers, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use eframe::epaint::CubicBezierShape;
use tiny_skia::Transform;

use crate::editor::{Editor, set_path};
use crate::model::{Contour, Id, NodeKind, PathData, PathPoint, geometry_map};

use super::{Canvas, Projection, Stage, Tool};

type Point = [f32; 2];

const REACH: f32 = 7.0;

/// The path whose points are shown, and the selected point.
pub struct PathEdit {
    node: Id,
    selected: Option<[usize; 2]>,
}

impl PathEdit {
    pub fn new(node: Id) -> Self {
        Self {
            node,
            selected: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Position,
    HandleIn,
    HandleOut,
}

/// A point or handle that follows the pointer.
pub struct PathDrag {
    node: Id,
    point: [usize; 2],
    part: Part,
    /// The path before the drag, in the node's coordinates.
    path: PathData,
    transform: Transform,
}

/// A node's path at its real size, and where it is on the canvas.
fn path_of(editor: &Editor, id: Id) -> Option<(PathData, Transform)> {
    let node = editor.document().node(id)?;
    let NodeKind::Path { path } = &node.kind else {
        return None;
    };
    Some((
        path.scaled(node.size()),
        editor.document().node_transform(id)?,
    ))
}

fn subtract(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

impl Canvas {
    /// Everything of the edited path that can be dragged. Handles come first
    /// because they may lie on their point.
    fn path_part_at(
        &self,
        position: Pos2,
        projection: &Projection,
        editor: &Editor,
    ) -> Option<([usize; 2], Part)> {
        let edit = self.path_edit.as_ref()?;
        let (path, transform) = path_of(editor, edit.node)?;
        let is_near = |point: Point| {
            let place = projection.to_screen(geometry_map(transform, point));
            place.distance(position) <= REACH
        };
        if let Some([c, p]) = edit.selected
            && let Some(point) = path.contours.get(c).and_then(|c| c.points.get(p))
        {
            if point.handle_out != [0.0; 2] && is_near(point.control_out()) {
                return Some(([c, p], Part::HandleOut));
            }
            if point.handle_in != [0.0; 2] && is_near(point.control_in()) {
                return Some(([c, p], Part::HandleIn));
            }
        }
        path.contours.iter().enumerate().find_map(|(c, contour)| {
            let index = contour.points.iter().position(|p| is_near(p.position))?;
            Some(([c, index], Part::Position))
        })
    }

    pub(super) fn press_path(
        &mut self,
        position: Pos2,
        projection: &Projection,
        editor: &Editor,
    ) -> Option<PathDrag> {
        let (point, part) = self.path_part_at(position, projection, editor)?;
        let edit = self.path_edit.as_mut()?;
        edit.selected = Some(point);
        let (path, transform) = path_of(editor, edit.node)?;
        Some(PathDrag {
            node: edit.node,
            point,
            part,
            path,
            transform,
        })
    }

    pub(super) fn drag_path(
        &self,
        drag: &PathDrag,
        position: Pos2,
        modifiers: Modifiers,
        projection: &Projection,
        editor: &mut Editor,
    ) {
        let Some(inverse) = drag.transform.invert() else {
            return;
        };
        let to = geometry_map(inverse, projection.to_canvas(position));
        let mut path = drag.path.clone();
        let [c, p] = drag.point;
        let point = &mut path.contours[c].points[p];
        match drag.part {
            Part::Position => point.position = to.map(f32::round),
            Part::HandleIn | Part::HandleOut => {
                let handle = subtract(to, point.position);
                let opposite = handle.map(|value| -value);
                let is_out = drag.part == Part::HandleOut;
                let (moved, other) = if is_out {
                    (&mut point.handle_out, &mut point.handle_in)
                } else {
                    (&mut point.handle_in, &mut point.handle_out)
                };
                *moved = handle;
                // Alt breaks the smooth connection.
                if !modifiers.alt {
                    *other = opposite;
                }
            }
        }
        editor.update_gesture(|document| {
            if let Some(node) = document.node_mut(drag.node) {
                set_path(node, &path);
            }
        });
    }

    /// Selects a point, toggles it between corner and curve on a second click,
    /// or adds a point on the line. Returns `false` for clicks elsewhere.
    pub(super) fn click_path(
        &mut self,
        position: Pos2,
        projection: &Projection,
        editor: &mut Editor,
    ) -> bool {
        let part = self.path_part_at(position, projection, editor);
        let Some(edit) = &mut self.path_edit else {
            return false;
        };
        let Some((mut path, transform)) = path_of(editor, edit.node) else {
            return false;
        };
        if let Some((point, part)) = part {
            if edit.selected == Some(point) && part == Part::Position {
                toggle_smooth(&mut path.contours[point[0]], point[1]);
                change_path(editor, edit.node, &path);
            }
            edit.selected = Some(point);
            return true;
        }
        let Some(inverse) = transform.invert() else {
            return false;
        };
        let local = geometry_map(inverse, projection.to_canvas(position));
        for (c, contour) in path.contours.iter_mut().enumerate() {
            if let Some(index) = insert_point(contour, local, REACH / projection.zoom) {
                edit.selected = Some([c, index]);
                change_path(editor, edit.node, &path);
                return true;
            }
        }
        false
    }

    pub(super) fn remove_path_point(&mut self, editor: &mut Editor) {
        let Some(edit) = &mut self.path_edit else {
            return;
        };
        let (Some([c, p]), Some((mut path, _))) =
            (edit.selected.take(), path_of(editor, edit.node))
        else {
            return;
        };
        if let Some(contour) = path.contours.get_mut(c)
            && p < contour.points.len()
        {
            contour.points.remove(p);
            if contour.points.len() < 2 {
                path.contours.remove(c);
            }
        }
        if path.contours.is_empty() {
            let id = edit.node;
            self.path_edit = None;
            editor.edit(|document| document.remove(id));
        } else {
            change_path(editor, edit.node, &path);
        }
    }
}

fn change_path(editor: &mut Editor, id: Id, path: &PathData) {
    editor.edit(|document| {
        if let Some(node) = document.node_mut(id) {
            set_path(node, path);
        }
    });
}

/// Gives a corner handles along its neighbors, or takes them away.
fn toggle_smooth(contour: &mut Contour, index: usize) {
    let count = contour.points.len();
    let previous = contour.points[(index + count - 1) % count].position;
    let next = contour.points[(index + 1) % count].position;
    let point = &mut contour.points[index];
    if point.is_corner() {
        let [dx, dy] = subtract(next, previous);
        point.handle_out = [dx / 4.0, dy / 4.0];
        point.handle_in = [-dx / 4.0, -dy / 4.0];
    } else {
        *point = PathPoint::corner(point.position);
    }
}

/// Adds a point to the closest line without changing the shape. Returns its
/// index.
fn insert_point(contour: &mut Contour, near: Point, reach: f32) -> Option<usize> {
    const STEPS: u16 = 60;
    let mut best: Option<(f32, usize, f32)> = None;
    for (index, (from, to)) in contour.segments().enumerate() {
        for step in 1..STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            let [dx, dy] = subtract(split(from, to, t).1.position, near);
            let distance = dx.hypot(dy);
            if distance <= reach && best.is_none_or(|(closest, ..)| distance < closest) {
                best = Some((distance, index, t));
            }
        }
    }
    let (_, index, t) = best?;
    let next = (index + 1) % contour.points.len();
    let (from, middle, to) = split(&contour.points[index], &contour.points[next], t);
    contour.points[index] = from;
    contour.points[next] = to;
    contour.points.insert(index + 1, middle);
    Some(index + 1)
}

/// Splits a curve in two and returns the start, middle and end point.
fn split(from: &PathPoint, to: &PathPoint, t: f32) -> (PathPoint, PathPoint, PathPoint) {
    let mix = |a: Point, b: Point| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let (a, b) = (from.position, to.position);
    let is_line = from.handle_out == [0.0; 2] && to.handle_in == [0.0; 2];
    if is_line {
        return (*from, PathPoint::corner(mix(a, b)), *to);
    }
    let (c1, c2) = (from.control_out(), to.control_in());
    let (ab, bc, cd) = (mix(a, c1), mix(c1, c2), mix(c2, b));
    let (left, right) = (mix(ab, bc), mix(bc, cd));
    let middle = mix(left, right);
    (
        PathPoint {
            handle_out: subtract(ab, a),
            ..*from
        },
        PathPoint {
            position: middle,
            handle_in: subtract(left, middle),
            handle_out: subtract(right, middle),
        },
        PathPoint {
            handle_in: subtract(cd, b),
            ..*to
        },
    )
}

#[cfg(test)]
mod tests;
