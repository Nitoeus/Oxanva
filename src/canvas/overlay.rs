//! Everything drawn above the artboards: outlines, handles and smart guides.

mod paint;

use std::sync::Arc;

use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Response, Shape, Stroke, StrokeKind,
    Vec2, vec2,
};

use crate::editor::Editor;
use crate::model::{Artboard, Axis, Bounds, NodeKind, geometry_map};
use crate::ui::theme::Palette;

use super::input::Drag;
use super::snap::Hint;
use super::transform::Frame;
use super::{Canvas, Mode, Projection, Stage, Tool, hit, rulers, wires};

use paint::{paint_draft, paint_frame, paint_hint, paint_selection};

const HANDLE_SIZE: f32 = 8.0;
/// Distance of the rotation handle from the top edge.
const ROTATE_DISTANCE: f32 = 22.0;
/// Boxes narrower than this only show corner handles.
const SMALL: f32 = 28.0;
const TITLE_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Resize([i8; 2]),
    Rotate,
}

/// The box that currently has handles, and whether it can rotate.
fn active_frame(editor: &Editor) -> Option<(Frame, bool)> {
    let ids = editor.unlocked_selection();
    if !ids.is_empty() {
        return Frame::of(editor.document(), &ids).map(|frame| (frame, true));
    }
    if !editor.selection().is_empty() {
        return None;
    }
    let board = editor.board()?;
    Some((Frame::from_bounds(board.bounds), false))
}

fn handles(editor: &Editor, projection: &Projection) -> Vec<(Handle, Pos2)> {
    let Some((frame, can_rotate)) = active_frame(editor) else {
        return Vec::new();
    };
    let place = |handle| projection.to_screen(frame.handle(handle));
    if editor
        .single()
        .is_some_and(|node| node.kind == NodeKind::Line)
    {
        return [[-1, 0], [1, 0]]
            .map(|handle| (Handle::Resize(handle), place(handle)))
            .into();
    }
    let width = frame.size[0] * projection.zoom;
    let height = frame.size[1] * projection.zoom;
    let mut handles: Vec<(Handle, Pos2)> = Vec::new();
    for y in -1..=1 {
        for x in -1..=1 {
            let fits = (x != 0 || width > SMALL) && (y != 0 || height > SMALL);
            if (x != 0 || y != 0) && fits {
                handles.push((Handle::Resize([x, y]), place([x, y])));
            }
        }
    }
    if can_rotate {
        let top = place([0, -1]);
        let angle = frame.rotation().to_radians();
        let up = vec2(angle.sin(), -angle.cos());
        handles.push((Handle::Rotate, top + up * ROTATE_DISTANCE));
    }
    handles
}

pub fn handle_at(editor: &Editor, projection: &Projection, position: Pos2) -> Option<Handle> {
    // Corners come first in case handles lie on top of each other.
    let mut handles = handles(editor, projection);
    handles.sort_by_key(|(handle, _)| match handle {
        Handle::Resize([x, y]) => 2 - (x.abs() + y.abs()),
        Handle::Rotate => 3,
    });
    handles
        .into_iter()
        .find(|(_, place)| (*place - position).abs().max_elem() <= HANDLE_SIZE)
        .map(|(handle, _)| handle)
}

pub fn resize_cursor(handle: [i8; 2], rotation: f32) -> CursorIcon {
    let angle = f32::from(handle[1])
        .atan2(f32::from(handle[0]))
        .to_degrees()
        + rotation;
    match (angle.rem_euclid(180.0) / 45.0).round() as u32 % 4 {
        0 => CursorIcon::ResizeHorizontal,
        1 => CursorIcon::ResizeNwSe,
        2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

fn title_rect(board: &Artboard, projection: &Projection) -> Rect {
    let frame = projection.rect(board.bounds);
    let size = vec2(frame.width().max(60.0), TITLE_HEIGHT);
    Rect::from_min_size(frame.min - vec2(0.0, TITLE_HEIGHT), size)
}

pub fn title_at<'a>(
    boards: &'a [Arc<Artboard>],
    projection: &Projection,
    position: Pos2,
) -> Option<&'a Arc<Artboard>> {
    let mut boards = boards.iter().rev();
    boards.find(|board| title_rect(board, projection).contains(position))
}

/// Shows where a transparent artboard is.
pub fn board_backdrop(
    painter: &Painter,
    projection: &Projection,
    board: &Artboard,
    palette: &Palette,
) {
    if board.background.is_none() {
        let color = palette.hover.gamma_multiply(0.5);
        painter.rect_filled(projection.rect(board.bounds), 0.0, color);
    }
}

pub fn label(painter: &Painter, center: Pos2, text: String, fill: Color32, color: Color32) {
    let galley = painter.layout_no_wrap(text, FontId::proportional(11.0), color);
    let rect = Rect::from_center_size(center, galley.size() + vec2(10.0, 4.0));
    painter.rect_filled(rect, 4.0, fill);
    painter.galley(rect.min + vec2(5.0, 2.0), galley, color);
}

impl Canvas {
    pub(super) fn paint_overlays(
        &self,
        painter: &Painter,
        projection: &Projection,
        stage: &Stage<'_>,
        response: &Response,
    ) {
        let editor = &*stage.editor;
        let palette = stage.palette;
        for board in editor.boards() {
            self.paint_board(painter, projection, &board, stage);
        }
        if stage.mode == Mode::Prototype {
            let target = match self.drag {
                Some(Drag::Connect { source, to }) => Some((source, to)),
                _ => None,
            };
            wires::paint(painter, projection, editor, target, stage);
        }
        if self.drag.is_none() && self.tool == Tool::Select && self.path_edit.is_none() {
            self.paint_hover(painter, projection, stage, response);
        }
        if self.path_edit.is_none() && self.text_edit.is_none() {
            paint_selection(painter, projection, stage, self.drag.is_none());
        }
        for hint in &self.hints {
            paint_hint(painter, projection, *hint, &palette);
        }
        match &self.drag {
            Some(Drag::Marquee { from, to, .. }) => {
                let rect = projection.rect(Bounds::from_corners(*from, *to));
                painter.rect(
                    rect,
                    0.0,
                    palette.accent.gamma_multiply(0.12),
                    Stroke::new(1.0, palette.accent),
                    StrokeKind::Inside,
                );
            }
            Some(Drag::Draw { tool, from, to }) => {
                paint_draft(painter, projection, *tool, [*from, *to], &palette);
            }
            _ => {}
        }
        let pointer = response.hover_pos();
        self.paint_paths(painter, projection, stage, pointer);
    }

    fn paint_board(
        &self,
        painter: &Painter,
        projection: &Projection,
        board: &Artboard,
        stage: &Stage<'_>,
    ) {
        let editor = &*stage.editor;
        let palette = stage.palette;
        let is_active = editor.board_id() == Some(board.id);
        if stage.mode == Mode::Design {
            rulers::paint_board_guides(painter, projection, board, stage);
        }
        let frame = projection.rect(board.bounds);
        painter.rect_stroke(
            frame,
            0.0,
            Stroke::new(1.0, palette.border),
            StrokeKind::Outside,
        );
        let color = if is_active {
            palette.accent
        } else {
            palette.muted
        };
        let title = title_rect(board, projection);
        let name = editor
            .component()
            .and_then(|id| editor.document().component(id))
            .and_then(|component| {
                let state = component.states.iter().find(|s| s.board.id == board.id)?;
                Some(stage.strings.state_of(state))
            })
            .unwrap_or_else(|| board.name.clone());
        painter
            .with_clip_rect(painter.clip_rect().intersect(title))
            .text(
                title.left_center(),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.0),
                color,
            );
    }

    fn paint_hover(
        &self,
        painter: &Painter,
        projection: &Projection,
        stage: &Stage<'_>,
        response: &Response,
    ) {
        let Some(position) = response.hover_pos() else {
            return;
        };
        let editor = &*stage.editor;
        let point = projection.to_canvas(position);
        let boards = editor.boards();
        let board = boards.iter().rev().find(|b| b.bounds.contains(point));
        let under = board.map_or(Vec::new(), |board| {
            hit::nodes_at(board, point, 6.0 / projection.zoom)
        });
        let hovered = hit::pick(editor.document(), &under, editor.selection());
        if let Some(id) = hovered.filter(|id| !editor.is_selected(*id))
            && let Some(frame) = Frame::of(editor.document(), &[id])
        {
            paint_frame(painter, projection, &frame, 1.0, stage.palette.accent);
        }
    }
}
