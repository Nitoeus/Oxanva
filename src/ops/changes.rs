//! What differs between two states of a document.

use std::sync::Arc;

use crate::model::{Artboard, Document, Id, Node};

/// Artboards and nodes that are new or look different, as deep inside as
/// possible. What was removed is not among them.
pub fn changed(before: &Document, after: &Document) -> Vec<Id> {
    let mut result = Vec::new();
    for board in after.boards() {
        match before.board(board.id) {
            None => result.push(board.id),
            Some(old) if Arc::ptr_eq(old, board) => {}
            Some(old) => {
                if !is_same_frame(old, board) {
                    result.push(board.id);
                }
                compare(&old.nodes, &board.nodes, &mut result);
            }
        }
    }
    result
}

fn is_same_frame(old: &Artboard, new: &Artboard) -> bool {
    old.name == new.name && old.bounds == new.bounds && old.background == new.background
}

fn compare(old: &[Arc<Node>], new: &[Arc<Node>], result: &mut Vec<Id>) {
    for node in new {
        let Some(known) = old.iter().find(|known| known.id == node.id) else {
            result.push(node.id);
            continue;
        };
        if Arc::ptr_eq(known, node) || known == node {
            continue;
        }
        let count = result.len();
        compare(known.children(), node.children(), result);
        // Nothing inside is different, so it is the node itself.
        if result.len() == count {
            result.push(node.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bounds, fixtures};
    use crate::ops::group;

    #[test]
    fn finds_new_and_changed_items() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0], [30.0, 0.0], [60.0, 0.0]]);
        let group = group::group(&mut document, &[2, 3]).unwrap();
        let before = document.clone();
        assert!(changed(&before, &document).is_empty());

        document.node_mut(3).unwrap().opacity = 0.5;
        assert_eq!(changed(&before, &document), [3], "not the group around it");
        document.node_mut(group).unwrap().name = "Row".to_owned();
        document.node_mut(3).unwrap().opacity = 1.0;
        assert_eq!(changed(&before, &document), [group]);

        let area = Bounds::new(500.0, 0.0, 100.0, 100.0);
        let board = document.add_artboard("New", area);
        assert_eq!(changed(&before, &document), [group, board]);
    }
}
