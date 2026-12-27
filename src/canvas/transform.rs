//! Moving, resizing and rotating nodes. Pure functions on the document.

use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{
    Artboard, Bounds, Direction, Document, GroupLayout, Id, NodeKind, geometry_map as map,
};
use crate::ops::{self, components, resize, rotation_of};

type Point = [f32; 2];

/// The box with handles around the selection.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Maps the box, starting at 0, 0, to the canvas.
    pub transform: Transform,
    pub size: [f32; 2],
}

impl Frame {
    /// Follows the rotation of a single node; several nodes share a straight
    /// box.
    pub fn of(document: &Document, ids: &[Id]) -> Option<Self> {
        if let [id] = ids {
            return Some(Self {
                transform: document.node_transform(*id)?,
                size: document.node(*id)?.size(),
            });
        }
        ops::canvas_union(document, ids).map(Self::from_bounds)
    }

    pub fn from_bounds(bounds: Bounds) -> Self {
        Self {
            transform: Transform::from_translate(bounds.x, bounds.y),
            size: [bounds.width, bounds.height],
        }
    }

    /// Canvas position of a handle; each axis is -1, 0 or 1.
    pub fn handle(&self, handle: [i8; 2]) -> Point {
        let at = |axis: usize| self.size[axis] * (f32::from(handle[axis]) + 1.0) / 2.0;
        map(self.transform, [at(0), at(1)])
    }

    pub fn corners(&self) -> [Point; 4] {
        [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|corner| self.handle(corner))
    }

    pub fn center(&self) -> Point {
        self.handle([0, 0])
    }

    pub fn rotation(&self) -> f32 {
        rotation_of(self.transform)
    }

    /// Converts a canvas distance to the box's own directions.
    fn to_local(self, from: Point, to: Point) -> Point {
        let (sin, cos) = self.rotation().to_radians().sin_cos();
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        [dx * cos + dy * sin, dy * cos - dx * sin]
    }
}

pub struct ResizeDrag {
    pub ids: Vec<Id>,
    pub handle: [i8; 2],
    pub from: Point,
    pub frame: Frame,
}

pub fn apply_resize(
    document: &mut Document,
    drag: &ResizeDrag,
    to: Point,
    keep_ratio: bool,
    from_center: bool,
) {
    let delta = drag.frame.to_local(drag.from, to);
    if let [id] = drag.ids.as_slice() {
        if let Some(node) = document.node_mut(*id) {
            let bounds = resize::drag_handle(
                node.bounds,
                node.rotation,
                drag.handle,
                delta,
                keep_ratio,
                from_center,
            );
            if let NodeKind::Text(content) = &mut node.kind {
                content.auto_size = false;
            }
            resize::set_bounds(node, bounds);
        }
        return;
    }
    let old = Bounds::new(
        drag.frame.transform.tx,
        drag.frame.transform.ty,
        drag.frame.size[0].max(1.0),
        drag.frame.size[1].max(1.0),
    );
    let new = resize::drag_handle(old, 0.0, drag.handle, delta, keep_ratio, from_center);
    let scale = [new.width / old.width, new.height / old.height];
    for id in &drag.ids {
        let (Some(transform), Some(node)) = (document.node_transform(*id), document.node(*id))
        else {
            continue;
        };
        let size = node.size();
        let center = map(transform, [size[0] / 2.0, size[1] / 2.0]);
        let center = [
            new.x + (center[0] - old.x) * scale[0],
            new.y + (center[1] - old.y) * scale[1],
        ];
        let size = [size[0] * scale[0], size[1] * scale[1]];
        place_center(document, *id, center, size);
    }
}

/// Puts the center of a node on a canvas point.
fn place_center(document: &mut Document, id: Id, center: Point, size: [f32; 2]) {
    let inverse = document
        .container_of(id)
        .and_then(|container| document.container_transform(container))
        .and_then(|transform| transform.invert());
    if let (Some(inverse), Some(node)) = (inverse, document.node_mut(id)) {
        let [x, y] = map(inverse, center);
        let bounds = Bounds::new(x - size[0] / 2.0, y - size[1] / 2.0, size[0], size[1]);
        resize::set_bounds(node, bounds);
    }
}

/// Rotates nodes around `center` as the pointer goes from `from` to `to`.
/// Stops at whole degrees, or every 15 with `coarse`.
pub fn apply_rotation(
    document: &mut Document,
    ids: &[Id],
    center: Point,
    from: Point,
    to: Point,
    coarse: bool,
) {
    let angle = |point: Point| (point[1] - center[1]).atan2(point[0] - center[0]);
    let turned = (angle(to) - angle(from)).to_degrees();
    let step = if coarse { 15.0 } else { 1.0 };
    let base = match ids {
        [id] => document.node(*id).map_or(0.0, |node| node.rotation),
        _ => 0.0,
    };
    let turned = ((base + turned) / step).round() * step - base;
    let rotation = Transform::from_rotate_at(turned, center[0], center[1]);
    for id in ids {
        let (Some(transform), Some(node)) = (document.node_transform(*id), document.node(*id))
        else {
            continue;
        };
        let size = node.size();
        let middle = map(transform, [size[0] / 2.0, size[1] / 2.0]);
        place_center(document, *id, map(rotation, middle), size);
        if let Some(node) = document.node_mut(*id) {
            node.rotation = normalized_angle(node.rotation + turned);
        }
    }
}

/// Brings an angle into the range above -180 and up to 180 degrees.
pub fn normalized_angle(angle: f32) -> f32 {
    let angle = angle.rem_euclid(360.0);
    if angle > 180.0 { angle - 360.0 } else { angle }
}

/// Moves nodes and hands top-level ones over to the artboard under the
/// pointer.
pub fn apply_move(
    document: &mut Document,
    ids: &[Id],
    delta: Point,
    pointer: Point,
    boards: &[Arc<Artboard>],
    leave_copy: bool,
) {
    if leave_copy {
        ops::duplicate(document, ids, [0.0; 2]);
    }
    let target = boards.iter().rev().find(|b| b.bounds.contains(pointer));
    for id in ids {
        ops::move_by(document, *id, delta);
        let container = document.container_of(*id);
        let is_top_level = boards.iter().any(|board| Some(board.id) == container);
        if let Some(target) = target
            && is_top_level
            && container != Some(target.id)
        {
            components::move_into(document, *id, target.id, usize::MAX);
        }
        if let Some(container) = container {
            sort_stack(document, container);
        }
    }
}

/// Puts the children of a stack in the order in which they lie.
fn sort_stack(document: &mut Document, container: Id) {
    let Some(node) = document.node_mut(container) else {
        return;
    };
    if let NodeKind::Group {
        children,
        layout: GroupLayout::Stack { direction, .. },
        ..
    } = &mut node.kind
    {
        let axis = match direction {
            Direction::Horizontal => 0,
            Direction::Vertical => 1,
        };
        children.sort_by(|a, b| {
            let center = |bounds: Bounds| bounds.center()[axis];
            center(a.bounds).total_cmp(&center(b.bounds))
        });
    }
}

/// Lets one end of a line follow the pointer while the other one stays.
pub fn apply_line_end(document: &mut Document, id: Id, start: Point, end: Point) {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let container = document.container_of(id);
    let container = container.and_then(|id| document.container_transform(id));
    let center = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
    place_center(document, id, center, [dx.hypot(dy).max(1.0), 0.0]);
    if let (Some(container), Some(node)) = (container, document.node_mut(id)) {
        node.rotation = normalized_angle(dy.atan2(dx).to_degrees() - rotation_of(container));
    }
}

/// Turns the direction from `from` to `to` to the nearest multiple of 45
/// degrees.
pub fn straightened(from: Point, to: Point) -> Point {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    let length = dx * angle.cos() + dy * angle.sin();
    [
        from[0] + length * angle.cos(),
        from[1] + length * angle.sin(),
    ]
}

#[cfg(test)]
mod tests;
