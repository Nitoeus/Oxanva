//! Boolean operations on nodes. The result is an editable path.

use std::sync::Arc;

use crate::model::{Contour, Document, Id, Node, NodeKind, PathData, PathPoint};
use crate::render::shapes;

use super::flatten::flatten;
use super::outermost;
use super::polygon::{BooleanOp, Polygon, combine};

/// Combines shapes into one path that takes the bottom shape's style. Subtract
/// removes the upper shapes from the bottom one. Returns `None` if the nodes
/// are not shapes or nothing is left.
pub fn apply(document: &mut Document, ids: &[Id], op: BooleanOp) -> Option<Id> {
    let ids = outermost(document, ids);
    if ids.len() < 2 {
        return None;
    }
    let container = document.container_of(ids[0])?;
    let to_container = document.container_transform(container)?.invert()?;
    let mut shapes = ids.iter().map(|id| {
        let transform = to_container.pre_concat(document.node_transform(*id)?);
        let path = shapes::outline(document.node(*id)?)?;
        Some(flatten(&path, transform))
    });
    let first = shapes.next()??;
    let result = shapes.try_fold(first, |area, shape| Some(combine(&area, &shape?, op)))?;
    drop(shapes);

    let path = PathData {
        contours: result.iter().map(to_contour).collect(),
    };
    let (bounds, path) = path.normalized()?;
    let base = Arc::clone(document.node(ids[0])?);
    let id = document.allocate_id();
    let name = format!("{op:?}");
    let node = Node {
        fills: base.fills.clone(),
        strokes: base.strokes.clone(),
        effects: base.effects.clone(),
        effect_style: base.effect_style,
        opacity: base.opacity,
        blend: base.blend,
        constraints: base.constraints,
        ..Node::new(id, &name, bounds, NodeKind::Path { path })
    };
    let index = document.index_in_container(ids[0])?;
    document.insert(container, index, Arc::new(node));
    for id in ids {
        document.remove(id);
    }
    Some(id)
}

fn to_contour(polygon: &Polygon) -> Contour {
    let point = |p: &[f64; 2]| PathPoint::corner(p.map(|value| value as f32));
    Contour {
        points: polygon.iter().map(point).collect(),
        closed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bounds, fixtures::rectangles};

    #[test]
    fn replaces_the_shapes_by_one_path() {
        let mut document = rectangles(&[[0.0, 0.0], [10.0, 10.0], [100.0, 0.0]]);
        let fills = document.node(2).unwrap().fills.clone();
        let id = apply(&mut document, &[3, 2], BooleanOp::Union).unwrap();
        let node = document.node(id).unwrap();
        assert_eq!(node.bounds, Bounds::new(0.0, 0.0, 30.0, 30.0));
        assert_eq!(node.fills, fills);
        assert_eq!(document.children(1).unwrap().len(), 2);
        assert_eq!(document.index_in_container(id), Some(0));
    }

    #[test]
    fn rotation_is_part_of_the_result() {
        let mut document = rectangles(&[[0.0, 0.0], [200.0, 0.0]]);
        document.node_mut(2).unwrap().rotation = 45.0;
        let id = apply(&mut document, &[2, 3], BooleanOp::Subtract).unwrap();
        let node = document.node(id).unwrap();
        assert!((node.bounds.width - 28.284).abs() < 0.02);
        assert_eq!(node.rotation, 0.0);
    }

    #[test]
    fn leaves_the_document_alone_when_nothing_remains() {
        let mut document = rectangles(&[[0.0, 0.0], [200.0, 0.0]]);
        let before = document.clone();
        assert!(apply(&mut document, &[2, 3], BooleanOp::Intersect).is_none());
        assert!(apply(&mut document, &[2], BooleanOp::Union).is_none());
        assert_eq!(document, before);
    }
}
