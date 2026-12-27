//! Finding what is under the pointer.

use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{Artboard, Bounds, Document, GroupLayout, Id, Node, NodeKind, geometry_map};
use crate::ops::flatten::{contains, distance, flatten};
use crate::render::shapes;

/// The nodes under a canvas point, from the top-level node to the innermost
/// one. Locked and hidden nodes are skipped. `reach` is how far next to a thin
/// line still counts.
pub fn nodes_at(board: &Artboard, point: [f32; 2], reach: f32) -> Vec<Id> {
    let mut found = Vec::new();
    if board.bounds.contains(point) {
        find(&board.nodes, board.transform(), point, reach, &mut found);
        found.reverse();
    }
    found
}

/// Adds the innermost match first and then its ancestors.
fn find(
    nodes: &[Arc<Node>],
    parent: Transform,
    point: [f32; 2],
    reach: f32,
    found: &mut Vec<Id>,
) -> bool {
    nodes
        .iter()
        .rev()
        .filter(|node| node.visible && !node.locked)
        .any(|node| {
            let transform = parent.pre_concat(node.transform());
            let hit = is_hit(node, transform, point, reach, found);
            if hit {
                found.push(node.id);
            }
            hit
        })
}

fn is_hit(
    node: &Node,
    transform: Transform,
    point: [f32; 2],
    reach: f32,
    found: &mut Vec<Id>,
) -> bool {
    let Some(local) = transform
        .invert()
        .map(|inverse| geometry_map(inverse, point))
    else {
        return false;
    };
    match &node.kind {
        NodeKind::Group {
            children,
            layout,
            mask,
        } => {
            let is_mask = *mask && *layout == GroupLayout::Free;
            if is_mask
                && let Some(shape) = children.first()
                && !is_inside(shape, transform.pre_concat(shape.transform()), point)
            {
                return false;
            }
            layout.offsets().iter().rev().any(|[dx, dy]| {
                let cell = transform.pre_translate(*dx, *dy);
                find(children, cell, point, reach, found)
            })
        }
        NodeKind::Text(_) | NodeKind::Image(_) | NodeKind::Instance { .. } => {
            node.local_box().contains(local)
        }
        _ => {
            let widths = node.shown_strokes().map(|stroke| stroke.width);
            let stroke = widths.fold(0.0, f32::max);
            if !node.local_box().expanded(stroke + reach).contains(local) {
                return false;
            }
            let Some(path) = shapes::outline(node) else {
                return false;
            };
            let lines = flatten(&path, Transform::identity());
            let local = local.map(f64::from);
            let closed = shapes::is_closed(node);
            let near = distance(&lines, closed, local) <= f64::from(stroke / 2.0 + reach);
            near || (node.shown_fills().next().is_some() && closed && contains(&lines, local))
        }
    }
}

fn is_inside(shape: &Node, transform: Transform, point: [f32; 2]) -> bool {
    match shapes::outline(shape) {
        Some(path) if !matches!(shape.kind, NodeKind::Text(_)) => {
            contains(&flatten(&path, transform), point.map(f64::from))
        }
        _ => shape.local_box().transformed(transform).contains(point),
    }
}

/// Top-level nodes that a selection rectangle touches.
pub fn nodes_in(document: &Document, board: &Artboard, area: Bounds) -> Vec<Id> {
    board
        .nodes
        .iter()
        .filter(|node| node.visible && !node.locked)
        .filter(|node| {
            document
                .canvas_bounds(node.id)
                .is_some_and(|bounds| bounds.intersects(&area))
        })
        .map(|node| node.id)
        .collect()
}

/// Which of the nodes under the pointer a click selects: one next to the
/// current selection if possible, otherwise the outermost.
pub fn pick(document: &Document, under: &[Id], selection: &[Id]) -> Option<Id> {
    let container = selection.first().and_then(|id| document.container_of(*id));
    let sibling = under
        .iter()
        .find(|id| selection.contains(id) || document.container_of(**id) == container);
    sibling.or(under.first()).copied()
}

/// The node one level deeper than the current selection, for double clicks.
pub fn pick_deeper(under: &[Id], selection: &[Id]) -> Option<Id> {
    let level = under.iter().position(|id| selection.contains(id));
    under.get(level.map_or(0, |level| level + 1)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Stroke, fixtures::rectangles};
    use crate::ops::group;

    #[test]
    fn finds_the_top_node_and_its_ancestors() {
        let mut document = rectangles(&[[0.0, 0.0], [10.0, 0.0], [200.0, 0.0]]);
        let inner = group::group(&mut document, &[2, 3]).unwrap();
        let outer = group::group(&mut document, &[inner, 4]).unwrap();
        let at = |document: &Document, point| nodes_at(&document.artboards[0], point, 1.0);
        assert_eq!(at(&document, [15.0, 5.0]), [outer, inner, 3]);
        assert_eq!(at(&document, [5.0, 5.0]), [outer, inner, 2]);
        assert!(at(&document, [100.0, 5.0]).is_empty());
        document.node_mut(3).unwrap().locked = true;
        assert_eq!(at(&document, [15.0, 5.0]), [outer, inner, 2]);

        let under = [outer, inner, 2];
        assert_eq!(pick(&document, &under, &[]), Some(outer));
        assert_eq!(pick(&document, &under, &[3]), Some(2));
        assert_eq!(pick(&document, &under, &[4]), Some(inner));
        assert_eq!(pick_deeper(&under, &[outer]), Some(inner));
        assert_eq!(pick_deeper(&under, &[2]), None);
    }

    #[test]
    fn hollow_shapes_are_hit_on_their_line_only() {
        let mut document = rectangles(&[[100.0, 100.0]]);
        let node = document.node_mut(2).unwrap();
        node.kind = NodeKind::ELLIPSE;
        let at = |document: &Document, point| nodes_at(&document.artboards[0], point, 1.0);
        assert_eq!(at(&document, [110.0, 110.0]), [2]);
        assert!(at(&document, [101.0, 101.0]).is_empty(), "round corner");
        let node = document.node_mut(2).unwrap();
        node.fills.clear();
        node.strokes = vec![Stroke::new(crate::model::Color::BLACK, 2.0)];
        assert!(at(&document, [110.0, 110.0]).is_empty());
        assert_eq!(at(&document, [100.5, 110.0]), [2]);
    }
}
