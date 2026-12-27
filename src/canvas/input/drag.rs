//! What a drag does while it runs and when it ends.

use super::*;

impl Canvas {
    pub(super) fn update_drag(
        &mut self,
        point: Point,
        position: Pos2,
        modifiers: Modifiers,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        let reach = Self::reach(projection);
        let editor = &mut *stage.editor;
        self.hints.clear();
        let mut drag = self.drag.take();
        match &mut drag {
            None | Some(Drag::Pan) => {}
            Some(Drag::Marquee { from, to, keep }) => {
                *to = point;
                let area = Bounds::from_corners(*from, point);
                let board = editor.board().cloned();
                let found = board.map_or(Vec::new(), |board| {
                    hit::nodes_in(editor.document(), &board, area)
                });
                let mut ids = keep.clone();
                ids.extend(found.into_iter().filter(|id| !keep.contains(id)));
                if ids != editor.selection() {
                    editor.select(ids);
                }
            }
            Some(Drag::Move {
                ids,
                from,
                bounds,
                snapper,
            }) => {
                let mut delta = [point[0] - from[0], point[1] - from[1]];
                if modifiers.shift {
                    let main = usize::from(delta[1].abs() > delta[0].abs());
                    delta[1 - main] = 0.0;
                }
                let snapped = snapper.snap_box(bounds.translated(delta[0], delta[1]), reach);
                for axis in 0..2 {
                    if !modifiers.shift || delta[axis] != 0.0 {
                        delta[axis] += snapped.delta[axis];
                    }
                }
                self.hints = snapped.hints;
                let boards = editor.boards();
                editor.update_gesture(|document| {
                    transform::apply_move(document, ids, delta, point, &boards, modifiers.alt);
                });
            }
            Some(Drag::Resize(resize, snapper)) => {
                let mut to = point;
                if resize.frame.rotation().abs() < 0.01 {
                    let axes = resize.handle.map(|side| side != 0);
                    let snapped = snapper.snap_point(to, axes, reach);
                    to = [to[0] + snapped.delta[0], to[1] + snapped.delta[1]];
                    self.hints = snapped.hints;
                }
                editor.update_gesture(|document| {
                    transform::apply_resize(document, resize, to, modifiers.shift, modifiers.alt);
                });
            }
            Some(Drag::LineEnd {
                id,
                fixed,
                is_start,
                snapper,
            }) => {
                let moving = if modifiers.shift {
                    transform::straightened(*fixed, point)
                } else {
                    let snapped = snapper.snap_point(point, [true; 2], reach);
                    self.hints = snapped.hints;
                    [point[0] + snapped.delta[0], point[1] + snapped.delta[1]]
                };
                let (start, end) = if *is_start {
                    (moving, *fixed)
                } else {
                    (*fixed, moving)
                };
                editor.update_gesture(|document| {
                    transform::apply_line_end(document, *id, start, end);
                });
            }
            Some(Drag::Rotate { ids, center, from }) => {
                editor.update_gesture(|document| {
                    let coarse = modifiers.shift;
                    transform::apply_rotation(document, ids, *center, *from, point, coarse);
                });
            }
            Some(Drag::MoveBoard { id, from, bounds }) => {
                let bounds = Bounds::new(
                    (bounds.x + point[0] - from[0]).round(),
                    (bounds.y + point[1] - from[1]).round(),
                    bounds.width,
                    bounds.height,
                );
                editor.update_gesture(|document| {
                    if let Some(board) = document.board_mut(*id) {
                        board.bounds = bounds;
                    }
                });
            }
            Some(Drag::ResizeBoard {
                id,
                handle,
                from,
                bounds,
            }) => {
                let delta = [point[0] - from[0], point[1] - from[1]].map(f32::round);
                let (keep, center) = (modifiers.shift, modifiers.alt);
                let bounds = resize::drag_handle(*bounds, 0.0, *handle, delta, keep, center);
                editor.update_gesture(|d| resize::set_board_bounds(d, *id, bounds));
            }
            Some(Drag::Draw { tool, from, to }) => {
                *to = Self::draw_target(*tool, *from, point, modifiers);
            }
            Some(Drag::Guide {
                existing,
                direction,
            }) => rulers::drag_guide(editor, *existing, *direction, point),
            Some(Drag::Connect { to, .. }) => *to = point,
            Some(Drag::Path(path)) => {
                self.drag_path(path, position, modifiers, projection, editor);
            }
            Some(Drag::PenHandle) => self.drag_pen_handle(point, modifiers.shift),
        }
        self.drag = drag;
    }

    pub(super) fn draw_target(tool: Tool, from: Point, to: Point, modifiers: Modifiers) -> Point {
        let to = to.map(f32::round);
        if !modifiers.shift {
            return to;
        }
        if tool == Tool::Line {
            return transform::straightened(from, to);
        }
        // Equal sides, growing toward the pointer.
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let side = dx.abs().max(dy.abs());
        [from[0] + side.copysign(dx), from[1] + side.copysign(dy)]
    }

    pub(super) fn finish_drag(&mut self, stage: &mut Stage<'_>) {
        let editor = &mut *stage.editor;
        self.hints.clear();
        match self.drag.take() {
            Some(Drag::Draw { tool, from, to }) => {
                let from = from.map(f32::round);
                self.draw(tool, from, to, stage);
            }
            Some(Drag::Connect { source, to }) => {
                crate::canvas::wires::connect(editor, source, to);
            }
            Some(Drag::PenHandle) => self.close_pen_if_done(editor),
            _ => editor.end_gesture(),
        }
    }

    /// Makes the artboard under a new item active. Returns whether there is
    /// one.
    pub(super) fn activate_board(area: Bounds, stage: &mut Stage<'_>) -> bool {
        let boards = stage.editor.boards();
        let corner = [area.x, area.y];
        let board = boards
            .iter()
            .rev()
            .find(|board| board.bounds.contains(corner))
            .or_else(|| boards.iter().rev().find(|b| b.bounds.intersects(&area)));
        if let Some(board) = board {
            stage.editor.select_board(board.id);
        }
        board.is_some()
    }

    pub(super) fn draw(&mut self, tool: Tool, from: Point, to: Point, stage: &mut Stage<'_>) {
        let area = Bounds::from_corners(from, to);
        self.tool = Tool::Select;
        if tool == Tool::Artboard {
            if area.width >= 1.0 && area.height >= 1.0 {
                let name = stage.strings.artboard;
                stage.editor.add_board_at(name, area);
            }
            return;
        }
        if !Self::activate_board(area, stage) {
            return;
        }
        let editor = &mut *stage.editor;
        let shape = Bounds::new(area.x, area.y, area.width.max(1.0), area.height.max(1.0));
        match tool {
            Tool::Rectangle => {
                editor.add_node("Rectangle", shape, NodeKind::rectangle([0.0; 4]));
            }
            Tool::Ellipse => {
                editor.add_node("Ellipse", shape, NodeKind::ELLIPSE);
            }
            Tool::Star => {
                let kind = NodeKind::Star {
                    points: 5,
                    inner: 0.45,
                };
                editor.add_node("Star", shape, kind);
            }
            Tool::Polygon => {
                editor.add_node("Polygon", shape, NodeKind::Polygon { sides: 3 });
            }
            Tool::Line => {
                editor.add_line(from, to);
            }
            Tool::Text => {
                if let Some(id) = editor.add_text("", area) {
                    self.edit_node(id, editor);
                }
            }
            Tool::Select | Tool::Pen | Tool::Eyedropper | Tool::Artboard | Tool::Hand => {}
        }
    }
}
