//! Editing operations on a document. All are plain functions, so they can be
//! tested without a window.

pub mod arrange;
pub mod boolean;
pub mod changes;
pub mod clipboard;
pub mod components;
pub mod find;
pub mod flatten;
pub mod group;
pub mod layout;
pub mod polygon;
pub mod resize;
pub mod styles;

use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{Bounds, Document, Id, Node, NodeKind, geometry_map as map};

/// Drops ids that sit inside another listed node, so nothing is handled twice,
/// and sorts the rest from bottom to top.
pub fn outermost(document: &Document, ids: &[Id]) -> Vec<Id> {
    let mut result = Vec::new();
    for board in document.boards() {
        collect(&board.nodes, ids, &mut result);
    }
    result
}

fn collect(nodes: &[Arc<Node>], ids: &[Id], result: &mut Vec<Id>) {
    for node in nodes {
        if ids.contains(&node.id) {
            result.push(node.id);
        } else {
            collect(node.children(), ids, result);
        }
    }
}

/// Rotation of a transform in degrees.
pub fn rotation_of(transform: Transform) -> f32 {
    transform.ky.atan2(transform.sx).to_degrees()
}

/// Converts a canvas distance to the coordinates of a container's children.
pub fn to_container(document: &Document, container: Id, delta: [f32; 2]) -> [f32; 2] {
    let inverse = document
        .container_transform(container)
        .and_then(|transform| transform.invert());
    let Some(inverse) = inverse else {
        return delta;
    };
    let origin = map(inverse, [0.0, 0.0]);
    let moved = map(inverse, delta);
    [moved[0] - origin[0], moved[1] - origin[1]]
}

/// Moves a node by a distance measured on the canvas.
pub fn move_by(document: &mut Document, id: Id, delta: [f32; 2]) {
    let Some(container) = document.container_of(id) else {
        return;
    };
    let [dx, dy] = to_container(document, container, delta);
    if let Some(node) = document.node_mut(id) {
        node.bounds = node.bounds.translated(dx, dy);
    }
}

/// Moves a node into another container without changing where it appears.
pub fn reparent(document: &mut Document, id: Id, container: Id, index: usize) -> bool {
    if document.is_inside(container, id) || document.children(container).is_none() {
        return false;
    }
    let (Some(from), Some(target), Some(old_index)) = (
        document.node_transform(id),
        document.container_transform(container),
        document.index_in_container(id),
    ) else {
        return false;
    };
    let Some(inverse) = target.invert() else {
        return false;
    };
    // Removing the node first shifts later siblings down by one.
    let same_container = document.container_of(id) == Some(container);
    let index = index - usize::from(same_container && old_index < index);
    let Some(mut node) = document.remove(id) else {
        return false;
    };
    let moved = Arc::make_mut(&mut node);
    let [width, height] = moved.size();
    let center = map(inverse, map(from, [width / 2.0, height / 2.0]));
    moved.bounds = Bounds::new(
        center[0] - width / 2.0,
        center[1] - height / 2.0,
        width,
        height,
    );
    moved.rotation = rotation_of(from) - rotation_of(target);
    document.insert(container, index, node);
    true
}

pub fn delete(document: &mut Document, ids: &[Id]) {
    for id in outermost(document, ids) {
        document.remove(id);
    }
}

/// Copies a node with new ids for it and everything inside it.
pub fn with_new_ids(document: &mut Document, node: &Node) -> Node {
    let mut copy = node.clone();
    copy.id = document.allocate_id();
    if let NodeKind::Group { children, .. } = &mut copy.kind {
        for child in children {
            *child = Arc::new(with_new_ids(document, child));
        }
    }
    copy
}

/// Copies nodes in place and returns the new ids.
pub fn duplicate(document: &mut Document, ids: &[Id], offset: [f32; 2]) -> Vec<Id> {
    outermost(document, ids)
        .into_iter()
        .filter_map(|id| {
            let container = document.container_of(id)?;
            let index = document.index_in_container(id)?;
            let node = Arc::clone(document.node(id)?);
            let copy = with_new_ids(document, &node);
            let copy_id = copy.id;
            document.insert(container, index + 1, Arc::new(copy));
            move_by(document, copy_id, offset);
            Some(copy_id)
        })
        .collect()
}

/// Union of the canvas boxes of `ids`.
pub fn canvas_union(document: &Document, ids: &[Id]) -> Option<Bounds> {
    Bounds::union_all(ids.iter().filter_map(|id| document.canvas_bounds(*id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures;

    fn close(a: Bounds, b: Bounds) -> bool {
        (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01
    }

    #[test]
    fn reparenting_keeps_the_place_on_the_canvas() {
        let mut document = fixtures::rectangles(&[[10.0, 10.0], [100.0, 50.0], [30.0, 90.0]]);
        let group = group::group(&mut document, &[2, 3]).unwrap();
        document.node_mut(group).unwrap().rotation = 30.0;

        let before = document.canvas_bounds(4).unwrap();
        assert!(reparent(&mut document, 4, group, 0));
        assert_eq!(document.container_of(4), Some(group));
        assert!(close(before, document.canvas_bounds(4).unwrap()));

        assert!(reparent(&mut document, 4, 1, 9));
        assert!(close(before, document.canvas_bounds(4).unwrap()));
        assert!(document.node(4).unwrap().rotation.abs() < 0.001);
    }

    #[test]
    fn a_group_cannot_move_into_itself() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        let group = group::group(&mut document, &[2, 3]).unwrap();
        let before = document.clone();
        assert!(!reparent(&mut document, group, group, 0));
        assert_eq!(document, before);
    }

    #[test]
    fn reordering_within_a_container_accounts_for_the_removed_slot() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0]; 3]);
        let order = |d: &Document| d.children(1).unwrap().iter().map(|n| n.id).collect();
        reparent(&mut document, 2, 1, 2);
        let ids: Vec<Id> = order(&document);
        assert_eq!(ids, [3, 2, 4]);
        reparent(&mut document, 4, 1, 0);
        let ids: Vec<Id> = order(&document);
        assert_eq!(ids, [4, 3, 2]);
    }

    #[test]
    fn duplicates_get_new_ids_everywhere() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        let group = group::group(&mut document, &[2, 3]).unwrap();
        // The child is covered by its group and must not be copied twice.
        let copies = duplicate(&mut document, &[group, 2], [10.0, 0.0]);
        assert_eq!(copies.len(), 1);
        assert_eq!(document.check_loaded(), Ok(()));
        assert_eq!(document.canvas_bounds(copies[0]).unwrap().x, 10.0);
    }
}
