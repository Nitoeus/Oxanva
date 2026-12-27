//! Stacking order, alignment and distribution.

use crate::model::{Axis, Bounds, Document, Id};

use super::{canvas_union, move_by, outermost};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    ToFront,
    Forward,
    Backward,
    ToBack,
}

/// Which side of the target the items line up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    Center,
    End,
}

pub fn reorder(document: &mut Document, ids: &[Id], order: Order) {
    let mut ids = outermost(document, ids);
    // Handle the item closest to the destination first, so that a selection
    // keeps its own order.
    if matches!(order, Order::Forward | Order::ToBack) {
        ids.reverse();
    }
    let mut moved: Vec<Id> = Vec::new();
    for id in ids {
        let (Some(container), Some(index)) =
            (document.container_of(id), document.index_in_container(id))
        else {
            continue;
        };
        let Some(siblings) = document.children_mut(container) else {
            continue;
        };
        let last = siblings.len() - 1;
        let target = match order {
            Order::ToFront => last,
            Order::ToBack => 0,
            Order::Forward => (index + 1).min(last),
            Order::Backward => index.saturating_sub(1),
        };
        // Do not jump over a selected item that already reached the end.
        let blocked = matches!(order, Order::Forward | Order::Backward)
            && moved.contains(&siblings[target].id);
        if !blocked {
            let node = siblings.remove(index);
            siblings.insert(target, node);
        }
        moved.push(id);
    }
}

/// Lines up items with each other, or a single item with its artboard.
pub fn align(document: &mut Document, ids: &[Id], axis: Axis, side: Side) {
    let ids = outermost(document, ids);
    let target = match ids.as_slice() {
        [] => return,
        [id] => document
            .board_of(*id)
            .and_then(|board| document.board(board))
            .map(|board| board.bounds),
        _ => canvas_union(document, &ids),
    };
    let Some(target) = target else {
        return;
    };
    for id in ids {
        let Some(bounds) = document.canvas_bounds(id) else {
            continue;
        };
        let distance = edge(&target, axis, side) - edge(&bounds, axis, side);
        move_by(document, id, along(axis, distance));
    }
}

/// Makes the gaps between three or more items equal.
pub fn distribute(document: &mut Document, ids: &[Id], axis: Axis) {
    let mut items: Vec<(Id, f32, f32)> = outermost(document, ids)
        .into_iter()
        .filter_map(|id| {
            let bounds = document.canvas_bounds(id)?;
            let start = edge(&bounds, axis, Side::Start);
            Some((id, start, edge(&bounds, axis, Side::End) - start))
        })
        .collect();
    if items.len() < 3 {
        return;
    }
    items.sort_by(|a, b| a.1.total_cmp(&b.1));
    let first = items[0].1;
    let end = items
        .iter()
        .map(|item| item.1 + item.2)
        .fold(f32::MIN, f32::max);
    let used: f32 = items.iter().map(|item| item.2).sum();
    let gap = (end - first - used) / (items.len() - 1) as f32;
    let mut position = first;
    for (id, start, size) in items {
        move_by(document, id, along(axis, position - start));
        position += size + gap;
    }
}

fn edge(bounds: &Bounds, axis: Axis, side: Side) -> f32 {
    let (start, size) = match axis {
        Axis::Horizontal => (bounds.x, bounds.width),
        Axis::Vertical => (bounds.y, bounds.height),
    };
    match side {
        Side::Start => start,
        Side::Center => start + size / 2.0,
        Side::End => start + size,
    }
}

fn along(axis: Axis, distance: f32) -> [f32; 2] {
    match axis {
        Axis::Horizontal => [distance, 0.0],
        Axis::Vertical => [0.0, distance],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::rectangles;

    fn order(document: &Document) -> Vec<Id> {
        document.children(1).unwrap().iter().map(|n| n.id).collect()
    }

    fn xs(document: &Document, ids: &[Id]) -> Vec<f32> {
        ids.iter()
            .map(|id| document.node(*id).unwrap().bounds.x)
            .collect()
    }

    #[test]
    fn reorders_a_selection_and_keeps_its_own_order() {
        for (change, expected) in [
            (Order::ToFront, [4, 5, 2, 3]),
            (Order::Forward, [4, 2, 3, 5]),
            (Order::Backward, [2, 3, 4, 5]),
            (Order::ToBack, [2, 3, 4, 5]),
        ] {
            let mut document = rectangles(&[[0.0, 0.0]; 4]);
            reorder(&mut document, &[2, 3], change);
            assert_eq!(order(&document), expected, "{change:?}");
        }
        let mut document = rectangles(&[[0.0, 0.0]; 4]);
        reorder(&mut document, &[4, 5], Order::Forward);
        assert_eq!(order(&document), [2, 3, 4, 5]);
        reorder(&mut document, &[4, 5], Order::ToBack);
        assert_eq!(order(&document), [4, 5, 2, 3]);
    }

    #[test]
    fn aligns_items_and_centers_a_single_one() {
        let mut document = rectangles(&[[10.0, 0.0], [90.0, 0.0]]);
        align(&mut document, &[2, 3], Axis::Horizontal, Side::End);
        assert_eq!(xs(&document, &[2, 3]), [90.0, 90.0]);
        align(&mut document, &[2], Axis::Horizontal, Side::Center);
        assert_eq!(xs(&document, &[2]), [190.0]);
    }

    #[test]
    fn distributes_with_equal_gaps() {
        let mut document = rectangles(&[[0.0, 0.0], [170.0, 0.0], [25.0, 0.0]]);
        document.node_mut(4).unwrap().bounds.width = 50.0;
        distribute(&mut document, &[2, 3, 4], Axis::Horizontal);
        assert_eq!(xs(&document, &[2, 4, 3]), [0.0, 70.0, 170.0]);
    }
}
