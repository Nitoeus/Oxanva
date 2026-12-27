use super::*;
use crate::model::fixtures::rectangles;
use crate::ops::layout;

#[test]
fn grouping_and_ungrouping_keep_places_and_order() {
    let mut document = rectangles(&[[10.0, 20.0], [0.0, 0.0], [60.0, 80.0]]);
    let before: Vec<_> = [2, 3, 4].map(|id| document.canvas_bounds(id)).into();
    let id = group(&mut document, &[4, 2]).unwrap();
    assert_eq!(document.node(id).unwrap().size(), [70.0, 80.0]);
    assert_eq!(document.index_in_container(id), Some(1));
    let released = ungroup(&mut document, &[id]);
    assert_eq!(released, [2, 4]);
    let after: Vec<_> = [2, 3, 4].map(|id| document.canvas_bounds(id)).into();
    assert_eq!(before, after);
}

#[test]
fn groups_nodes_from_different_containers() {
    let mut document = rectangles(&[[10.0, 10.0], [60.0, 10.0], [120.0, 90.0]]);
    let inner = group(&mut document, &[2, 3]).unwrap();
    let before = document.canvas_bounds(2).unwrap();
    let outer = group(&mut document, &[2, 4]).unwrap();
    layout::resolve(&mut document);
    assert_eq!(document.container_of(2), Some(outer));
    assert_eq!(document.container_of(3), Some(inner));
    assert_eq!(document.canvas_bounds(2).unwrap(), before);
}

#[test]
fn ungrouping_a_repeat_grid_keeps_every_cell() {
    let mut document = rectangles(&[[0.0, 0.0]]);
    let id = repeat(&mut document, &[2]).unwrap();
    layout::resolve(&mut document);
    let released = ungroup(&mut document, &[id]);
    let xs: Vec<f32> = released
        .iter()
        .map(|id| document.canvas_bounds(*id).unwrap().x)
        .collect();
    assert_eq!(xs, [0.0, 36.0, 72.0]);
    assert_eq!(document.check_loaded(), Ok(()));
}

#[test]
fn stack_follows_the_visual_order() {
    let mut document = rectangles(&[[90.0, 0.0], [0.0, 5.0], [40.0, 0.0]]);
    let id = stack(&mut document, &[2, 3, 4]).unwrap();
    let order: Vec<Id> = document
        .children(id)
        .unwrap()
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(order, [3, 4, 2]);
}

#[test]
fn scroll_areas_show_what_fits_the_artboard() {
    // The artboard is 400 x 300.
    let mut document = rectangles(&[[10.0, 10.0], [10.0, 200.0], [10.0, 500.0]]);
    let id = scroll_area(&mut document, &[2, 3, 4]).unwrap();
    layout::resolve(&mut document);
    let node = document.node(id).unwrap();
    assert_eq!(node.size(), [20.0, 290.0]);
    assert_eq!(node.scroll, Scroll::new(false, true));
    assert_eq!(node.children().len(), 4);
    assert_eq!(document.canvas_bounds(4).unwrap().y, 500.0);
}

#[test]
fn mask_needs_two_nodes() {
    let mut document = rectangles(&[[0.0, 0.0], [5.0, 5.0]]);
    assert!(mask(&mut document, &[2]).is_none());
    assert!(mask(&mut document, &[2, 3]).is_some());
}
