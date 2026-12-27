//! Prototype links drawn as wires between nodes and artboards.

use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, vec2};
use eframe::epaint::CubicBezierShape;

use crate::editor::Editor;
use crate::model::{Action, Document, Id, Link, NodeKind, State, Transition, Trigger};

use super::{Projection, Stage};

const DEFAULT_DURATION: u32 = 250;

/// The knob next to a node from which links are pulled.
pub fn knob(document: &Document, node: Id, projection: &Projection) -> Option<Pos2> {
    let bounds = document.canvas_bounds(node)?;
    Some(projection.to_screen([bounds.right(), bounds.center()[1]]))
}

/// Links a node to the artboard at a canvas point.
pub fn connect(editor: &mut Editor, source: Id, to: [f32; 2]) {
    let boards = editor.boards();
    let target = boards.iter().rev().find(|b| b.bounds.contains(to));
    let Some(target) = target.map(|board| board.id) else {
        return;
    };
    if editor.component().is_none() && editor.document().board_of(source) != Some(target) {
        add_link(editor, source, Action::Navigate(target));
    }
}

pub fn add_link(editor: &mut Editor, source: Id, action: Action) {
    editor.edit(|document| {
        let id = document.allocate_id();
        document.links.push(Link {
            id,
            source,
            trigger: Trigger::Click,
            action,
            transition: Transition::default(),
            duration_ms: DEFAULT_DURATION,
        });
    });
}

/// A sensible first action for a new link from the inspector.
pub fn default_action(document: &Document, source: Id) -> Action {
    let own = document.board_of(source);
    let other = document.artboards.iter().find(|b| Some(b.id) != own);
    match (other, document.node(source).map(|node| &node.kind)) {
        (Some(board), _) => Action::Navigate(board.id),
        (None, Some(NodeKind::Instance { .. })) => Action::SetState(State::Hover),
        _ => Action::Back,
    }
}

pub fn paint(
    painter: &Painter,
    projection: &Projection,
    editor: &Editor,
    pulling: Option<(Id, [f32; 2])>,
    stage: &Stage<'_>,
) {
    let document = editor.document();
    let accent = stage.palette.accent;
    if editor.component().is_some() {
        return;
    }
    if let Some(start) = document.start.or(document.artboards.first().map(|b| b.id))
        && let Some(board) = document.board(start)
    {
        // A small flag marks where the preview begins.
        let corner = projection.to_screen([board.bounds.x, board.bounds.y]);
        let center = corner + vec2(-14.0, 10.0);
        painter.circle_filled(center, 9.0, accent);
        let points = [vec2(-3.0, -4.5), vec2(5.0, 0.0), vec2(-3.0, 4.5)];
        let points = points.map(|offset| center + offset).to_vec();
        let color = stage.palette.on_accent;
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
    for link in &document.links {
        let (Action::Navigate(target) | Action::Overlay(target)) = link.action else {
            continue;
        };
        let (Some(from), Some(board)) = (
            knob(document, link.source, projection),
            document.board(target),
        ) else {
            continue;
        };
        let bounds = board.bounds;
        // Wires that lead back arrive on the right side.
        let left = projection.to_screen([bounds.x, bounds.center()[1]]);
        let right = projection.to_screen([bounds.right(), bounds.center()[1]]);
        let (to, direction) = if right.x < from.x {
            (right, -1.0)
        } else {
            (left, 1.0)
        };
        let is_selected = editor.is_selected(link.source);
        let color = if is_selected {
            accent
        } else {
            accent.gamma_multiply(0.55)
        };
        paint_wire(painter, from, to, direction, color);
        painter.circle_filled(from, 4.0, color);
    }
    if let Some(node) = editor.single()
        && let Some(place) = knob(document, node.id, projection)
    {
        painter.circle(place, 7.0, accent, Stroke::new(2.0, Color32::WHITE));
    }
    if let Some((source, to)) = pulling
        && let Some(from) = knob(document, source, projection)
    {
        let to = projection.to_screen(to);
        let direction = if to.x < from.x { -1.0 } else { 1.0 };
        paint_wire(painter, from, to, direction, accent);
    }
}

/// `direction` is 1.0 for wires that run to the right and -1.0 for the others.
fn paint_wire(painter: &Painter, from: Pos2, to: Pos2, direction: f32, color: Color32) {
    let bend = ((to.x - from.x).abs() / 2.0).clamp(10.0, 200.0) * direction;
    let points = [from, from + vec2(bend, 0.0), to - vec2(bend, 0.0), to];
    painter.add(CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(2.0, color),
    ));
    let head = [vec2(0.0, 0.0), vec2(-9.0, -5.0), vec2(-9.0, 5.0)];
    let head = head.map(|offset| to + offset * direction).to_vec();
    painter.add(Shape::convex_polygon(head, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bounds, fixtures::rectangles};

    #[test]
    fn links_only_to_other_artboards() {
        let mut document = rectangles(&[[0.0, 0.0]]);
        let other = document.add_artboard("B", Bounds::new(500.0, 0.0, 100.0, 100.0));
        let mut editor = Editor::new(document, None);
        connect(&mut editor, 2, [10.0, 10.0]);
        connect(&mut editor, 2, [450.0, 10.0]);
        assert!(editor.document().links.is_empty());
        connect(&mut editor, 2, [550.0, 50.0]);
        let links = &editor.document().links;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].action, Action::Navigate(other));
        assert_eq!(
            default_action(editor.document(), 2),
            Action::Navigate(other)
        );
    }
}
