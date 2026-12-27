use super::*;
use crate::model::fixtures::rectangles;
use crate::ops::{group, layout};

fn close(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() < 0.02 && (a[1] - b[1]).abs() < 0.02
}

#[test]
fn resizing_a_rotated_node_follows_the_pointer() {
    let mut document = rectangles(&[[100.0, 100.0]]);
    document.node_mut(2).unwrap().rotation = 30.0;
    let frame = Frame::of(&document, &[2]).unwrap();
    let from = frame.handle([1, 1]);
    let drag = ResizeDrag {
        ids: vec![2],
        handle: [1, 1],
        from,
        frame,
    };
    let to = [from[0] + 15.0, from[1] + 40.0];
    apply_resize(&mut document, &drag, to, false, false);
    let after = Frame::of(&document, &[2]).unwrap();
    assert!(close(after.handle([1, 1]), to));
    assert!(close(after.handle([-1, -1]), frame.handle([-1, -1])));
}

#[test]
fn resizing_several_nodes_scales_them_together() {
    let mut document = rectangles(&[[0.0, 0.0], [80.0, 30.0]]);
    let frame = Frame::of(&document, &[2, 3]).unwrap();
    let drag = ResizeDrag {
        ids: vec![2, 3],
        handle: [1, 0],
        from: [100.0, 25.0],
        frame,
    };
    apply_resize(&mut document, &drag, [200.0, 99.0], false, false);
    let bounds = document.node(3).unwrap().bounds;
    assert_eq!(bounds, Bounds::new(160.0, 30.0, 40.0, 20.0));
}

#[test]
fn rotation_stops_at_steps_and_keeps_the_center() {
    let mut document = rectangles(&[[100.0, 100.0]]);
    let center = [110.0, 110.0];
    let to = [center[0] + 10.0, center[1] + 9.0];
    apply_rotation(&mut document, &[2], center, [150.0, 110.0], to, true);
    let node = document.node(2).unwrap();
    assert_eq!(node.rotation, 45.0);
    assert!(close(node.bounds.center(), center));
    assert_eq!(normalized_angle(270.0), -90.0);
    assert_eq!(normalized_angle(-180.0), 180.0);
}

#[test]
fn moving_over_another_artboard_changes_the_owner() {
    let mut document = rectangles(&[[0.0, 0.0]]);
    let other = document.add_artboard("B", Bounds::new(1000.0, 0.0, 200.0, 200.0));
    let boards = document.artboards.clone();
    apply_move(
        &mut document,
        &[2],
        [1050.0, 0.0],
        [1060.0, 5.0],
        &boards,
        true,
    );
    assert_eq!(document.board_of(2), Some(other));
    assert_eq!(document.node(2).unwrap().bounds.x, 50.0);
    assert_eq!(document.children(1).unwrap().len(), 1, "the copy stays");
}

#[test]
fn dragging_inside_a_stack_reorders_it() {
    let mut document = rectangles(&[[0.0, 0.0], [40.0, 0.0], [80.0, 0.0]]);
    let stack = group::stack(&mut document, &[2, 3, 4]).unwrap();
    layout::resolve(&mut document);
    let boards = document.artboards.clone();
    apply_move(
        &mut document,
        &[2],
        [50.0, 0.0],
        [60.0, 5.0],
        &boards,
        false,
    );
    layout::resolve(&mut document);
    let children = document.children(stack).unwrap();
    let order: Vec<Id> = children.iter().map(|node| node.id).collect();
    assert_eq!(order, [3, 2, 4]);
}

#[test]
fn line_ends_move_freely() {
    let mut document = rectangles(&[[0.0, 0.0]]);
    document.node_mut(2).unwrap().kind = NodeKind::Line;
    apply_line_end(&mut document, 2, [10.0, 10.0], [40.0, 50.0]);
    let frame = Frame::of(&document, &[2]).unwrap();
    assert!(close(frame.handle([-1, 0]), [10.0, 10.0]));
    assert!(close(frame.handle([1, 0]), [40.0, 50.0]));
    assert!(close(straightened([0.0, 0.0], [10.0, 1.0]), [10.0, 0.0]));
}
