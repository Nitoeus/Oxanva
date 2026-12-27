//! Sizes that follow from content: automatic text boxes, groups that hug their
//! children, stacks and repeat grids. Runs after every edit.

use std::sync::Arc;

use crate::model::{
    Bounds, Direction, Document, GroupLayout, Node, NodeKind, TextAlign, geometry_map,
};
use crate::text;

/// Smaller differences are rounding noise and must not count as an edit.
const EPSILON: f32 = 0.01;

pub fn resolve(document: &mut Document) {
    for board in &mut document.artboards {
        if let Some(nodes) = resolve_nodes(&board.nodes) {
            Arc::make_mut(board).nodes = nodes;
        }
    }
    for component in &mut document.components {
        for index in 0..component.states.len() {
            if let Some(nodes) = resolve_nodes(&component.states[index].board.nodes) {
                let state = &mut Arc::make_mut(component).states[index];
                Arc::make_mut(&mut state.board).nodes = nodes;
            }
        }
    }
}

/// Returns `None` when nothing changed, so untouched nodes stay shared.
fn resolve_nodes(nodes: &[Arc<Node>]) -> Option<Vec<Arc<Node>>> {
    let mut result: Option<Vec<Arc<Node>>> = None;
    for (index, node) in nodes.iter().enumerate() {
        if let Some(changed) = resolve_node(node) {
            result.get_or_insert_with(|| nodes.to_vec())[index] = Arc::new(changed);
        }
    }
    let is_empty_group = |node: &Arc<Node>| matches!(&node.kind, NodeKind::Group { children, .. } if children.is_empty());
    let current = result.as_deref().unwrap_or(nodes);
    if current.iter().any(is_empty_group) {
        result
            .get_or_insert_with(|| nodes.to_vec())
            .retain(|node| !is_empty_group(node));
    }
    result
}

fn resolve_node(node: &Node) -> Option<Node> {
    match &node.kind {
        NodeKind::Text(content) if content.auto_size => {
            let size = text::shape(content, 0.0).size;
            let growth = size[0] - node.bounds.width;
            let shift = growth * content.align.share();
            let bounds = Bounds::new(node.bounds.x - shift, node.bounds.y, size[0], size[1]);
            with_bounds(node, bounds)
        }
        NodeKind::Group {
            children,
            layout,
            mask,
        } => {
            let resolved = resolve_nodes(children);
            let current = resolved.as_deref().unwrap_or(children);
            let arranged = match layout {
                GroupLayout::Stack {
                    direction,
                    gap,
                    padding,
                    align,
                } => stack(current, *direction, *gap, *padding, *align),
                GroupLayout::Free | GroupLayout::Repeat { .. } => None,
            };
            if resolved.is_none() && arranged.is_none() {
                return hug(node, *layout, *mask);
            }
            let mut changed = node.clone();
            if let NodeKind::Group { children, .. } = &mut changed.kind {
                *children = arranged
                    .or(resolved)
                    .expect("one of them is set, see the check above");
            }
            Some(hug(&changed, *layout, *mask).unwrap_or(changed))
        }
        _ => None,
    }
}

fn with_bounds(node: &Node, bounds: Bounds) -> Option<Node> {
    let old = node.bounds;
    let same = [
        old.x - bounds.x,
        old.y - bounds.y,
        old.width - bounds.width,
        old.height - bounds.height,
    ]
    .iter()
    .all(|difference| difference.abs() < EPSILON);
    (!same).then(|| {
        let mut changed = node.clone();
        changed.bounds = bounds;
        changed
    })
}

/// Fits a group around its children without moving them on the canvas.
fn hug(node: &Node, layout: GroupLayout, mask: bool) -> Option<Node> {
    let children = node.children();
    let content = match layout {
        GroupLayout::Stack { padding, .. } => {
            let sizes = visible(children).map(|child| child.bounds);
            let used = Bounds::union_all(sizes)?;
            Bounds::new(0.0, 0.0, used.right() + padding, used.bottom() + padding)
        }
        // Only the mask decides how big a masked group looks.
        GroupLayout::Free if mask => outer_box(children.first()?),
        GroupLayout::Free => Bounds::union_all(children.iter().map(|c| outer_box(c)))?,
        GroupLayout::Repeat { .. } => Bounds::union_all(children.iter().map(|c| outer_box(c)))?,
    };

    let mut size = [content.width, content.height];
    let mut layout = layout;
    if let GroupLayout::Repeat {
        columns,
        rows,
        gap,
        cell,
    } = &mut layout
    {
        *cell = size;
        size = std::array::from_fn(|axis| {
            let count = [*columns, *rows][axis].max(1) as f32;
            count * cell[axis] + (count - 1.0) * gap[axis]
        });
    }

    let center = geometry_map(
        node.transform(),
        [content.x + size[0] / 2.0, content.y + size[1] / 2.0],
    );
    let bounds = Bounds::new(
        center[0] - size[0] / 2.0,
        center[1] - size[1] / 2.0,
        size[0],
        size[1],
    );
    let moved = content.x.abs() >= EPSILON || content.y.abs() >= EPSILON;
    let resized = with_bounds(node, bounds);
    if !moved && resized.is_none() {
        return None;
    }
    let mut changed = resized.unwrap_or_else(|| node.clone());
    if let NodeKind::Group {
        children,
        layout: stored,
        ..
    } = &mut changed.kind
    {
        *stored = layout;
        if moved {
            for child in children {
                let child = Arc::make_mut(child);
                child.bounds = child.bounds.translated(-content.x, -content.y);
            }
        }
    }
    Some(changed)
}

/// Box of a rotated child in its parent's coordinates.
fn outer_box(node: &Node) -> Bounds {
    node.local_box().transformed(node.transform())
}

fn visible(children: &[Arc<Node>]) -> impl Iterator<Item = &Arc<Node>> {
    children.iter().filter(|child| child.visible)
}

/// Places children in a row or column. Returns `None` if all are in place.
fn stack(
    children: &[Arc<Node>],
    direction: Direction,
    gap: f32,
    padding: f32,
    align: TextAlign,
) -> Option<Vec<Arc<Node>>> {
    let horizontal = direction == Direction::Horizontal;
    let across = |b: &Bounds| if horizontal { b.height } else { b.width };
    let widest = visible(children)
        .map(|child| across(&child.bounds))
        .fold(0.0, f32::max);

    let mut result: Option<Vec<Arc<Node>>> = None;
    let mut position = padding;
    for (index, child) in children.iter().enumerate() {
        if !child.visible {
            continue;
        }
        let free = widest - across(&child.bounds);
        let offset = padding + free * align.share();
        let mut bounds = child.bounds;
        if horizontal {
            (bounds.x, bounds.y) = (position, offset);
            position += bounds.width + gap;
        } else {
            (bounds.x, bounds.y) = (offset, position);
            position += bounds.height + gap;
        }
        if let Some(changed) = with_bounds(child, bounds) {
            result.get_or_insert_with(|| children.to_vec())[index] = Arc::new(changed);
        }
    }
    result
}

#[cfg(test)]
mod tests;
