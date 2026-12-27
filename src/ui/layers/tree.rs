//! Searching and rearranging the tree.

use super::*;

pub(super) fn find(nodes: &[Arc<Node>], search: &str, rows: &mut Vec<Row>) {
    for node in nodes.iter().rev() {
        if node.name.to_lowercase().contains(search) {
            rows.push(Row {
                id: node.id,
                depth: 1,
                node: Some(Arc::clone(node)),
                name: node.name.clone(),
                is_open: None,
            });
        }
        find(node.children(), search, rows);
    }
}

/// Moves nodes next to or into the row they were dropped on.
pub(super) fn drop_nodes(document: &mut Document, ids: &[Id], target: Id, place: Drop) {
    let ids = crate::ops::outermost(document, ids);
    if ids.contains(&target) {
        return;
    }
    let mut above = None;
    for id in ids {
        let position = match (place, above) {
            // The next node goes right on top of the previous one.
            (_, Some(previous)) => position_next_to(document, previous, 1),
            (Drop::Into, None) => Some((target, usize::MAX)),
            (Drop::Above, None) => position_next_to(document, target, 1),
            (Drop::Below, None) => position_next_to(document, target, 0),
        };
        if let Some((container, index)) = position
            && components::move_into(document, id, container, index)
        {
            above = Some(id);
        }
    }
}

pub(super) fn position_next_to(document: &Document, id: Id, offset: usize) -> Option<(Id, usize)> {
    let container = document.container_of(id)?;
    Some((container, document.index_in_container(id)? + offset))
}
