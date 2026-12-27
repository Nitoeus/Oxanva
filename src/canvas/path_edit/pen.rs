//! Drawing a new path point by point.

use super::*;

impl Canvas {
    /// Adds a point to the path being drawn, or starts a new one.
    pub(in crate::canvas) fn press_pen(
        &mut self,
        point: Point,
        projection: &Projection,
        editor: &mut Editor,
    ) {
        let point = PathPoint::corner(point.map(f32::round));
        if self.is_on_first_point(point.position, projection) {
            if let Some(contour) = &mut self.pen {
                contour.closed = true;
            }
            return;
        }
        if self.pen.is_none() {
            let boards = editor.boards();
            let mut under = boards.iter().rev();
            if let Some(board) = under.find(|b| b.bounds.contains(point.position)) {
                editor.select_board(board.id);
            }
        }
        let contour = self.pen.get_or_insert_with(Contour::default);
        contour.points.push(point);
    }

    pub(super) fn is_on_first_point(&self, point: Point, projection: &Projection) -> bool {
        let contour = self.pen.as_ref().filter(|contour| contour.points.len() > 1);
        contour.is_some_and(|contour| {
            let [dx, dy] = subtract(contour.points[0].position, point);
            dx.hypot(dy) * projection.zoom <= REACH
        })
    }

    /// Pulls symmetric handles out of the point that was just placed.
    pub(in crate::canvas) fn drag_pen_handle(&mut self, point: Point, straight: bool) {
        let Some(contour) = &mut self.pen else {
            return;
        };
        let target = if contour.closed {
            contour.points.first_mut()
        } else {
            contour.points.last_mut()
        };
        if let Some(target) = target {
            let mut to = point;
            if straight {
                to = crate::canvas::transform::straightened(target.position, point);
            }
            target.handle_out = subtract(to, target.position);
            target.handle_in = target.handle_out.map(|value| -value);
        }
    }

    pub(in crate::canvas) fn close_pen_if_done(&mut self, editor: &mut Editor) {
        if self.pen.as_ref().is_some_and(|contour| contour.closed) {
            self.finish_pen(editor, true);
        }
    }

    pub(in crate::canvas) fn remove_last_pen_point(&mut self) {
        if let Some(contour) = &mut self.pen {
            contour.points.pop();
            if contour.points.is_empty() {
                self.pen = None;
            }
        }
    }

    /// Turns the drawn points into a node.
    pub(in crate::canvas) fn finish_pen(&mut self, editor: &mut Editor, closed: bool) {
        let Some(mut contour) = self.pen.take() else {
            return;
        };
        contour.closed = closed;
        // The second click of a double click lands on the same spot.
        contour.points.dedup_by(|b, a| a.position == b.position);
        if contour.points.len() > 1 {
            let contours = vec![contour];
            editor.add_path(&PathData { contours });
            self.tool = Tool::Select;
        }
    }
}
