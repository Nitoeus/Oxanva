use super::*;
use crate::model::{TextContent, fixtures};
use crate::ops::group;

#[test]
fn is_stable_and_shares_untouched_nodes() {
    let mut document = fixtures::every_kind();
    resolve(&mut document);
    let once = document.clone();
    resolve(&mut document);
    assert_eq!(document, once);
    for (a, b) in once.artboards.iter().zip(&document.artboards) {
        assert!(Arc::ptr_eq(a, b));
    }
}

#[test]
fn groups_follow_their_children() {
    let mut document = fixtures::rectangles(&[[10.0, 10.0], [50.0, 10.0]]);
    let group = group::group(&mut document, &[2, 3]).unwrap();
    document.node_mut(2).unwrap().bounds.x -= 30.0;
    let child_before = document.canvas_bounds(3).unwrap();
    resolve(&mut document);
    let bounds = document.node(group).unwrap().bounds;
    assert_eq!((bounds.x, bounds.width), (-20.0, 90.0));
    assert_eq!(document.canvas_bounds(3).unwrap(), child_before);
}

#[test]
fn rotated_groups_keep_children_in_place() {
    let mut document = fixtures::rectangles(&[[10.0, 10.0], [90.0, 40.0]]);
    let group = group::group(&mut document, &[2, 3]).unwrap();
    document.node_mut(group).unwrap().rotation = 40.0;
    document.node_mut(2).unwrap().bounds.x -= 25.0;
    let before = document.canvas_bounds(3).unwrap();
    resolve(&mut document);
    let after = document.canvas_bounds(3).unwrap();
    assert!((before.x - after.x).abs() < 0.02 && (before.y - after.y).abs() < 0.02);
}

#[test]
fn stacks_place_children_and_skip_hidden_ones() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0], [90.0, 7.0], [3.0, 80.0]]);
    let id = group::group(&mut document, &[2, 3, 4]).unwrap();
    document.node_mut(3).unwrap().visible = false;
    document.node_mut(4).unwrap().bounds.height = 40.0;
    if let NodeKind::Group { layout, .. } = &mut document.node_mut(id).unwrap().kind {
        *layout = GroupLayout::Stack {
            direction: Direction::Horizontal,
            gap: 10.0,
            padding: 5.0,
            align: TextAlign::Center,
        };
    }
    resolve(&mut document);
    let place = |id| {
        let b = document.node(id).unwrap().bounds;
        (b.x, b.y)
    };
    assert_eq!(place(2), (5.0, 15.0));
    assert_eq!(place(4), (35.0, 5.0));
    assert_eq!(document.node(id).unwrap().size(), [60.0, 50.0]);
}

#[test]
fn repeat_grid_size_covers_all_cells() {
    let mut document = fixtures::rectangles(&[[5.0, 5.0]]);
    let id = group::repeat(&mut document, &[2]).unwrap();
    if let NodeKind::Group { layout, .. } = &mut document.node_mut(id).unwrap().kind {
        *layout = GroupLayout::Repeat {
            columns: 4,
            rows: 2,
            gap: [10.0, 5.0],
            cell: [0.0, 0.0],
        };
    }
    resolve(&mut document);
    let node = document.node(id).unwrap();
    assert_eq!(node.size(), [110.0, 45.0]);
    assert_eq!((node.bounds.x, node.bounds.y), (5.0, 5.0));
}

#[test]
fn automatic_text_keeps_its_aligned_edge() {
    let mut document = fixtures::rectangles(&[]);
    let id = document.allocate_id();
    let mut content = TextContent::new("Score", 20.0);
    content.align = TextAlign::Right;
    let bounds = Bounds::new(100.0, 0.0, 50.0, 10.0);
    document.push(1, Node::new(id, "Text", bounds, NodeKind::Text(content)));
    resolve(&mut document);
    let bounds = document.node(id).unwrap().bounds;
    assert!((bounds.right() - 150.0).abs() < 0.01);
    assert!(bounds.height > 20.0);
}

#[test]
fn empty_groups_disappear() {
    let mut document = fixtures::rectangles(&[[0.0, 0.0]]);
    let group = group::group(&mut document, &[2]).unwrap();
    document.remove(2);
    resolve(&mut document);
    assert!(document.node(group).is_none());
}
