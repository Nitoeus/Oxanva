//! Resizing with constraints: children follow their parent's edges.

use std::sync::Arc;

use crate::model::{Bounds, Document, GroupLayout, Id, Node, NodeKind};

/// Gives a node new bounds and lets everything inside it follow.
pub fn set_bounds(node: &mut Node, bounds: Bounds) {
    let (old, new) = (node.size(), [bounds.width, bounds.height]);
    node.bounds = bounds;
    if old == new {
        return;
    }
    match &mut node.kind {
        NodeKind::Group {
            children,
            layout: GroupLayout::Free,
            ..
        } => resize_children(children, old, new),
        NodeKind::Group {
            layout:
                GroupLayout::Repeat {
                    columns,
                    rows,
                    gap,
                    cell,
                },
            ..
        } => {
            // Pulling a repeat grid larger adds cells instead of stretching.
            let fit = |axis: usize| {
                let step = cell[axis] + gap[axis];
                if step <= 0.0 {
                    return 1;
                }
                let count = ((new[axis] + gap[axis]) / step).round();
                count.clamp(1.0, 100.0) as u32
            };
            (*columns, *rows) = (fit(0), fit(1));
        }
        _ => {}
    }
}

/// Applies each child's constraints after the parent went from `old` to `new`.
pub fn resize_children(children: &mut [Arc<Node>], old: [f32; 2], new: [f32; 2]) {
    for child in children {
        let bounds = child.constraints.apply(child.bounds, old, new);
        if bounds != child.bounds {
            set_bounds(Arc::make_mut(child), bounds);
        }
    }
}

pub fn set_board_bounds(document: &mut Document, id: Id, bounds: Bounds) {
    if let Some(board) = document.board_mut(id) {
        let old = [board.bounds.width, board.bounds.height];
        let bounds = Bounds::new(
            bounds.x,
            bounds.y,
            bounds.width.max(1.0),
            bounds.height.max(1.0),
        );
        board.bounds = bounds;
        resize_children(&mut board.nodes, old, [bounds.width, bounds.height]);
    }
}

/// Resizes a box by dragging a handle. `handle` holds -1, 0 or 1 per axis for
/// the side being pulled; `delta` is in the box's own, unrotated coordinates.
pub fn drag_handle(
    bounds: Bounds,
    rotation: f32,
    handle: [i8; 2],
    delta: [f32; 2],
    keep_ratio: bool,
    from_center: bool,
) -> Bounds {
    let old = [bounds.width, bounds.height];
    let reach = if from_center { 2.0 } else { 1.0 };
    let mut new: [f32; 2] = std::array::from_fn(|axis| {
        (old[axis] + f32::from(handle[axis]) * delta[axis] * reach).max(1.0)
    });
    if keep_ratio && old[0] > 0.0 && old[1] > 0.0 {
        let scale = match handle {
            [_, 0] => new[0] / old[0],
            [0, _] => new[1] / old[1],
            _ => (new[0] / old[0]).max(new[1] / old[1]),
        };
        new = [old[0] * scale, old[1] * scale];
    }
    // Keep the opposite side in place: shift the center along the rotated axes.
    let shift: [f32; 2] = if from_center {
        [0.0; 2]
    } else {
        std::array::from_fn(|axis| f32::from(handle[axis]) * (new[axis] - old[axis]) / 2.0)
    };
    let (sin, cos) = rotation.to_radians().sin_cos();
    let [cx, cy] = bounds.center();
    let center = [
        cx + shift[0] * cos - shift[1] * sin,
        cy + shift[0] * sin + shift[1] * cos,
    ];
    Bounds::new(
        center[0] - new[0] / 2.0,
        center[1] - new[1] / 2.0,
        new[0],
        new[1],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Anchor, fixtures, geometry_map};
    use crate::ops::{group, layout};

    #[test]
    fn artboard_children_follow_constraints() {
        let mut document = fixtures::rectangles(&[[10.0, 10.0], [370.0, 10.0]]);
        document.node_mut(3).unwrap().constraints.horizontal = Anchor::End;
        set_board_bounds(&mut document, 1, Bounds::new(0.0, 0.0, 500.0, 300.0));
        assert_eq!(document.node(2).unwrap().bounds.x, 10.0);
        assert_eq!(document.node(3).unwrap().bounds.x, 470.0);
    }

    #[test]
    fn groups_scale_their_children() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0], [80.0, 0.0]]);
        let id = group::group(&mut document, &[2, 3]).unwrap();
        set_bounds(
            document.node_mut(id).unwrap(),
            Bounds::new(0.0, 0.0, 200.0, 40.0),
        );
        layout::resolve(&mut document);
        let child = document.node(3).unwrap().bounds;
        assert_eq!(child, Bounds::new(160.0, 0.0, 40.0, 40.0));
        assert_eq!(document.node(id).unwrap().size(), [200.0, 40.0]);
    }

    #[test]
    fn repeat_grids_gain_cells() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0]]);
        let id = group::repeat(&mut document, &[2]).unwrap();
        layout::resolve(&mut document);
        let gap = 16.0;
        let width = 5.0 * 20.0 + 4.0 * gap;
        set_bounds(
            document.node_mut(id).unwrap(),
            Bounds::new(0.0, 0.0, width, 20.0),
        );
        layout::resolve(&mut document);
        let node = document.node(id).unwrap();
        assert_eq!(node.size(), [width, 20.0]);
        assert!(matches!(
            node.kind,
            NodeKind::Group {
                layout: GroupLayout::Repeat {
                    columns: 5,
                    rows: 1,
                    ..
                },
                ..
            }
        ));
    }

    #[test]
    fn dragging_a_handle_keeps_the_opposite_corner() {
        let bounds = Bounds::new(10.0, 20.0, 100.0, 50.0);
        let resized = drag_handle(bounds, 0.0, [-1, -1], [-10.0, -5.0], false, false);
        assert_eq!(resized, Bounds::new(0.0, 15.0, 110.0, 55.0));

        let mut node = fixtures::rectangle(1, 0.0, 0.0);
        node.bounds = bounds;
        node.rotation = 33.0;
        let corner = geometry_map(node.transform(), [0.0, 0.0]);
        node.bounds = drag_handle(bounds, 33.0, [1, 1], [40.0, 25.0], false, false);
        let after = geometry_map(node.transform(), [0.0, 0.0]);
        assert!((corner[0] - after[0]).abs() < 0.001 && (corner[1] - after[1]).abs() < 0.001);
    }

    #[test]
    fn ratio_and_center_modes() {
        let bounds = Bounds::new(0.0, 0.0, 100.0, 50.0);
        let ratio = drag_handle(bounds, 0.0, [1, 0], [100.0, 0.0], true, false);
        assert_eq!((ratio.width, ratio.height), (200.0, 100.0));
        let center = drag_handle(bounds, 0.0, [1, 1], [10.0, 5.0], false, true);
        assert_eq!(center, Bounds::new(-10.0, -5.0, 120.0, 60.0));
        let tiny = drag_handle(bounds, 0.0, [1, 1], [-900.0, -900.0], false, false);
        assert_eq!((tiny.width, tiny.height), (1.0, 1.0));
    }
}
