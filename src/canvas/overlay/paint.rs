//! Outlines, hints and shapes that are being drawn.

use super::*;

pub(super) fn paint_frame(
    painter: &Painter,
    projection: &Projection,
    frame: &Frame,
    width: f32,
    color: Color32,
) {
    let mut points: Vec<Pos2> = frame.corners().map(|p| projection.to_screen(p)).into();
    points.push(points[0]);
    painter.line(points, Stroke::new(width, color));
}

pub(super) fn paint_selection(
    painter: &Painter,
    projection: &Projection,
    stage: &Stage<'_>,
    show_handles: bool,
) {
    let editor = &*stage.editor;
    let palette = stage.palette;
    let document = editor.document();
    for id in editor.selection() {
        if let Some(frame) = Frame::of(document, &[*id]) {
            paint_frame(painter, projection, &frame, 1.5, palette.accent);
        }
    }
    if let Some(node) = editor.single()
        && let (NodeKind::Image(content), Some(transform)) =
            (&node.kind, document.node_transform(node.id))
        && let Some([left, top, right, bottom]) = content.nine_slice
    {
        let [width, height] = node.size();
        let line = |from: [f32; 2], to: [f32; 2]| {
            let points = [from, to].map(|p| projection.to_screen(geometry_map(transform, p)));
            let stroke = Stroke::new(1.0, palette.guide);
            painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
        };
        for x in [left, width - right] {
            line([x, 0.0], [x, height]);
        }
        for y in [top, height - bottom] {
            line([0.0, y], [width, y]);
        }
    }
    let Some((frame, _)) = active_frame(editor) else {
        return;
    };
    if editor.selection().len() != 1 {
        paint_frame(painter, projection, &frame, 1.0, palette.accent);
    }
    if stage.mode == Mode::Design && show_handles {
        for (handle, place) in handles(editor, projection) {
            let stroke = Stroke::new(1.5, palette.accent);
            if handle == Handle::Rotate {
                painter.circle(place, 4.5, Color32::WHITE, stroke);
            } else {
                let rect = Rect::from_center_size(place, Vec2::splat(HANDLE_SIZE));
                painter.rect(rect, 1.5, Color32::WHITE, stroke, StrokeKind::Middle);
            }
        }
    }
    if !editor.selection().is_empty() {
        let bottom = frame
            .corners()
            .map(|corner| projection.to_screen(corner).y)
            .into_iter()
            .fold(f32::MIN, f32::max);
        let center = projection.to_screen(frame.center()).x;
        let size = frame
            .size
            .map(|side| format!("{}", side.round()))
            .join(" × ");
        let place = Pos2::new(center, bottom + 18.0);
        label(painter, place, size, palette.accent, palette.on_accent);
    }
}

pub(super) fn paint_hint(
    painter: &Painter,
    projection: &Projection,
    hint: Hint,
    palette: &Palette,
) {
    let stroke = Stroke::new(1.0, palette.guide);
    let point = |axis: Axis, along: f32, across: f32| match axis {
        Axis::Horizontal => projection.to_screen([along, across]),
        Axis::Vertical => projection.to_screen([across, along]),
    };
    match hint {
        Hint::Align { axis, at, from, to } => {
            painter.line_segment([point(axis, at, from), point(axis, at, to)], stroke);
        }
        Hint::Distance { axis, from, to, at } => {
            let (start, end) = (point(axis, from, at), point(axis, to, at));
            painter.line_segment([start, end], stroke);
            let cap = match axis {
                Axis::Horizontal => vec2(0.0, 4.0),
                Axis::Vertical => vec2(4.0, 0.0),
            };
            for end in [start, end] {
                painter.line_segment([end - cap, end + cap], stroke);
            }
            if (end - start).length() > 24.0 {
                let text = format!("{}", (to - from).round());
                let center = start + (end - start) / 2.0;
                label(painter, center, text, palette.guide, palette.panel);
            }
        }
    }
}

/// Outline of the shape that is being drawn.
pub(super) fn paint_draft(
    painter: &Painter,
    projection: &Projection,
    tool: Tool,
    [from, to]: [[f32; 2]; 2],
    palette: &Palette,
) {
    let stroke = Stroke::new(1.5, palette.accent);
    let bounds = Bounds::from_corners(from, to);
    let rect = projection.rect(bounds);
    match tool {
        Tool::Line => {
            painter.line_segment([from, to].map(|p| projection.to_screen(p)), stroke);
        }
        Tool::Ellipse => {
            let shape = Shape::ellipse_stroke(rect.center(), rect.size() / 2.0, stroke);
            painter.add(shape);
        }
        _ => {
            painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Middle);
        }
    }
    let size = format!("{} × {}", bounds.width.round(), bounds.height.round());
    let place = rect.center_bottom() + vec2(0.0, 14.0);
    label(painter, place, size, palette.accent, palette.on_accent);
}
