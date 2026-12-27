use super::tree::drop_nodes;
use super::*;
use crate::model::fixtures::rectangles;

fn order(document: &Document, container: Id) -> Vec<Id> {
    let children = document.children(container).unwrap();
    children.iter().map(|node| node.id).collect()
}

#[test]
fn dropped_nodes_keep_their_order() {
    let mut document = rectangles(&[[0.0, 0.0]; 5]);
    drop_nodes(&mut document, &[2, 3], 5, Drop::Above);
    assert_eq!(order(&document, 1), [4, 5, 2, 3, 6]);
    drop_nodes(&mut document, &[6, 3], 4, Drop::Below);
    assert_eq!(order(&document, 1), [3, 6, 4, 5, 2]);
    drop_nodes(&mut document, &[6], 6, Drop::Below);
    assert_eq!(order(&document, 1), [3, 6, 4, 5, 2]);
}

#[test]
fn nodes_can_be_dropped_into_groups() {
    let mut document = rectangles(&[[0.0, 0.0]; 3]);
    let group = crate::ops::group::group(&mut document, &[2]).unwrap();
    drop_nodes(&mut document, &[4, 3], group, Drop::Into);
    assert_eq!(order(&document, group), [2, 3, 4]);
    drop_nodes(&mut document, &[group], 2, Drop::Into);
    assert_eq!(order(&document, group), [2, 3, 4], "not into itself");
}
