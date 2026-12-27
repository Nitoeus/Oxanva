//! Groups, masks, stacks and repeat grids.

use std::sync::Arc;

use crate::model::{
    Anchor, Bounds, Color, Constraints, Direction, Document, GroupLayout, Id, Node, NodeKind,
    Paint, Scroll, TextAlign,
};

use super::{outermost, reparent, with_new_ids};

const DEFAULT_GAP: f32 = 16.0;

/// Wraps nodes in a group and returns its id.
pub fn group(document: &mut Document, ids: &[Id]) -> Option<Id> {
    wrap(document, ids, "Group", GroupLayout::Free, false)
}

/// Uses the bottom node to cut out the others.
pub fn mask(document: &mut Document, ids: &[Id]) -> Option<Id> {
    if outermost(document, ids).len() < 2 {
        return None;
    }
    wrap(document, ids, "Mask", GroupLayout::Free, true)
}

/// Puts nodes in a window that shows only part of them. The prototype can
/// scroll the rest into view.
pub fn scroll_area(document: &mut Document, ids: &[Id]) -> Option<Id> {
    let ids = outermost(document, ids);
    let content = super::canvas_union(document, &ids)?;
    let board = document.board(document.board_of(*ids.first()?)?)?.bounds;
    // What leaves the artboard is what has to be scrolled.
    let right = content.right().min(board.right()).max(content.x + 1.0);
    let bottom = content.bottom().min(board.bottom()).max(content.y + 1.0);
    let window = Bounds::new(content.x, content.y, right - content.x, bottom - content.y);

    let id = wrap(document, &ids, "Scroll area", GroupLayout::Free, true)?;
    let to_group = document.node_transform(id)?.invert()?;
    let mut shape = Node::new(
        document.allocate_id(),
        "Window",
        window.transformed(to_group),
        NodeKind::rectangle([0.0; 4]),
    );
    shape.set_fill(Paint::Solid(Color::WHITE));
    shape.constraints = Constraints {
        horizontal: Anchor::Stretch,
        vertical: Anchor::Stretch,
    };
    let node = document.node_mut(id)?;
    let is_wide = content.right() > board.right() + 0.5;
    let is_high = content.bottom() > board.bottom() + 0.5;
    node.scroll = Scroll::new(is_wide, is_high || !is_wide);
    if let NodeKind::Group { children, .. } = &mut node.kind {
        for child in &mut *children {
            // The content keeps its size when the window changes.
            Arc::make_mut(child).constraints = Constraints::default();
        }
        children.insert(0, Arc::new(shape));
    }
    Some(id)
}

pub fn repeat(document: &mut Document, ids: &[Id]) -> Option<Id> {
    let layout = GroupLayout::Repeat {
        columns: 3,
        rows: 1,
        gap: [DEFAULT_GAP; 2],
        cell: [0.0; 2],
    };
    wrap(document, ids, "Repeat grid", layout, false)
}

/// Stacks nodes along the direction they already spread in.
pub fn stack(document: &mut Document, ids: &[Id]) -> Option<Id> {
    let ids = outermost(document, ids);
    let mut boxes: Vec<(Id, Bounds)> = ids
        .iter()
        .filter_map(|id| Some((*id, document.canvas_bounds(*id)?)))
        .collect();
    let spread = |axis: fn(&Bounds) -> f32| {
        let centers = boxes.iter().map(|(_, bounds)| axis(bounds));
        let (min, max) = centers.fold((f32::MAX, f32::MIN), |(min, max), c| {
            (min.min(c), max.max(c))
        });
        max - min
    };
    let horizontal = spread(|b| b.center()[0]) >= spread(|b| b.center()[1]);
    let direction = if horizontal {
        Direction::Horizontal
    } else {
        Direction::Vertical
    };
    boxes.sort_by(|(_, a), (_, b)| {
        if horizontal {
            a.x.total_cmp(&b.x)
        } else {
            a.y.total_cmp(&b.y)
        }
    });
    let layout = GroupLayout::Stack {
        direction,
        gap: DEFAULT_GAP,
        padding: 0.0,
        align: TextAlign::Left,
    };
    let id = wrap(document, &ids, "Stack", layout, false)?;
    // A stack shows its children in list order.
    let children = document.children_mut(id)?;
    children.sort_by_key(|child| boxes.iter().position(|(id, _)| *id == child.id));
    Some(id)
}

fn wrap(
    document: &mut Document,
    ids: &[Id],
    name: &str,
    layout: GroupLayout,
    mask: bool,
) -> Option<Id> {
    let ids = outermost(document, ids);
    let top = *ids.last()?;
    let container = document.container_of(top)?;
    for id in &ids {
        // Bring nodes from other groups next to the topmost one first.
        if document.container_of(*id) != Some(container) {
            let index = document.index_in_container(top)?;
            reparent(document, *id, container, index);
        }
    }
    let index = document.index_in_container(top)? + 1 - ids.len();
    let mut children: Vec<Arc<Node>> = Vec::with_capacity(ids.len());
    for id in &ids {
        children.push(document.remove(*id)?);
    }
    let bounds = Bounds::union_all(
        children
            .iter()
            .map(|child| child.local_box().transformed(child.transform())),
    )?;
    for child in &mut children {
        let child = Arc::make_mut(child);
        child.bounds = child.bounds.translated(-bounds.x, -bounds.y);
        child.constraints = Constraints::SCALE;
    }
    let id = document.allocate_id();
    let kind = NodeKind::Group {
        children,
        layout,
        mask,
    };
    document.insert(
        container,
        index,
        Arc::new(Node::new(id, name, bounds, kind)),
    );
    Some(id)
}

/// Replaces groups by their children and returns the children's ids.
pub fn ungroup(document: &mut Document, ids: &[Id]) -> Vec<Id> {
    let mut released = Vec::new();
    for id in outermost(document, ids) {
        released.extend(ungroup_one(document, id).unwrap_or_default());
    }
    released
}

fn ungroup_one(document: &mut Document, id: Id) -> Option<Vec<Id>> {
    let node = Arc::clone(document.node(id)?);
    let NodeKind::Group { layout, .. } = &node.kind else {
        return None;
    };
    // Turn the cells of a repeat grid into real copies first.
    let offsets = layout.offsets();
    let mut copies = Vec::new();
    for [dx, dy] in offsets.iter().skip(1) {
        for child in node.children() {
            let mut copy = with_new_ids(document, child);
            copy.bounds = copy.bounds.translated(*dx, *dy);
            copies.push(Arc::new(copy));
        }
    }
    document.children_mut(id)?.extend(copies);

    let container = document.container_of(id)?;
    let index = document.index_in_container(id)?;
    let children: Vec<Id> = document.children(id)?.iter().map(|c| c.id).collect();
    for (offset, child) in children.iter().enumerate() {
        reparent(document, *child, container, index + 1 + offset);
        if let Some(child) = document.node_mut(*child) {
            child.constraints = node.constraints;
            child.opacity *= node.opacity;
        }
    }
    document.remove(id);
    Some(children)
}

#[cfg(test)]
mod tests;
