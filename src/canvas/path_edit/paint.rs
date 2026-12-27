//! Shows paths with their points and handles.

use super::*;

impl Canvas {
    pub(in crate::canvas) fn paint_paths(
        &self,
        painter: &Painter,
        projection: &Projection,
        stage: &Stage<'_>,
        pointer: Option<Pos2>,
    ) {
        let accent = stage.palette.accent;
        if let Some(contour) = &self.pen {
            paint_contour(painter, projection, contour, Transform::identity(), accent);
            if let (Some(last), Some(pointer)) = (contour.points.last(), pointer)
                && self.drag.is_none()
            {
                let next = PathPoint::corner(projection.to_canvas(pointer));
                let points = vec![*last, next];
                let closed = false;
                let line = Contour { points, closed };
                let color = accent.gamma_multiply(0.5);
                paint_contour(painter, projection, &line, Transform::identity(), color);
            }
            let last = contour.points.len().checked_sub(1);
            let identity = Transform::identity();
            paint_points(painter, projection, contour, identity, last, accent);
        }
        if let Some(edit) = &self.path_edit
            && let Some((path, transform)) = path_of(stage.editor, edit.node)
        {
            for (index, contour) in path.contours.iter().enumerate() {
                let selected = edit.selected.filter(|[c, _]| *c == index).map(|[_, p]| p);
                paint_contour(painter, projection, contour, transform, accent);
                paint_points(painter, projection, contour, transform, selected, accent);
            }
        }
    }
}

pub(super) fn paint_contour(
    painter: &Painter,
    projection: &Projection,
    contour: &Contour,
    transform: Transform,
    color: Color32,
) {
    let place = |point: Point| projection.to_screen(geometry_map(transform, point));
    for (from, to) in contour.segments() {
        let points = [
            from.position,
            from.control_out(),
            to.control_in(),
            to.position,
        ];
        painter.add(CubicBezierShape::from_points_stroke(
            points.map(place),
            false,
            Color32::TRANSPARENT,
            Stroke::new(1.5, color),
        ));
    }
}

pub(super) fn paint_points(
    painter: &Painter,
    projection: &Projection,
    contour: &Contour,
    transform: Transform,
    selected: Option<usize>,
    color: Color32,
) {
    let place = |point: Point| projection.to_screen(geometry_map(transform, point));
    for (index, point) in contour.points.iter().enumerate() {
        let is_selected = selected == Some(index);
        let center = place(point.position);
        if is_selected && !point.is_corner() {
            for end in [point.control_in(), point.control_out()].map(place) {
                painter.add(Shape::line_segment([center, end], Stroke::new(1.0, color)));
                painter.circle(end, 3.5, Color32::WHITE, Stroke::new(1.0, color));
            }
        }
        let fill = if is_selected { color } else { Color32::WHITE };
        let rect = Rect::from_center_size(center, Vec2::splat(7.0));
        painter.rect(rect, 1.0, fill, Stroke::new(1.5, color), StrokeKind::Middle);
    }
}
