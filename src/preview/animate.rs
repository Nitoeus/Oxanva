//! In-between pictures for the auto-animate transition.

use std::sync::Arc;

use crate::model::{
    ArcShape, Artboard, Bounds, Document, Effect, Fill, GroupLayout, Node, NodeKind, Paint, Stroke,
};
use crate::ops::components;

/// The artboard at `t` between 0.0 (`from`) and 1.0 (`to`). Layers with the
/// same name move over; the others fade.
pub fn between(document: &Document, from: &Artboard, to: &Artboard, t: f32) -> Artboard {
    let mut board = to.clone();
    board.nodes = mix_nodes(document, &from.nodes, &to.nodes, t);
    board.background = match (from.background, to.background) {
        (Some(a), Some(b)) => Some(a.lerp(b, t)),
        (a, b) => b.or(a),
    };
    board
}

fn mix_nodes(document: &Document, from: &[Arc<Node>], to: &[Arc<Node>], t: f32) -> Vec<Arc<Node>> {
    let mut remaining: Vec<&Arc<Node>> = from.iter().collect();
    let mut result = Vec::new();
    for target in to {
        let partner = remaining
            .iter()
            .position(|node| node.name == target.name && can_mix(node, target));
        match partner {
            Some(index) => {
                let source = remaining.remove(index);
                result.push(if source == target {
                    Arc::clone(target)
                } else {
                    Arc::new(mix_node(document, source, target, t))
                });
            }
            None => result.push(faded(target, t)),
        }
    }
    // Vanishing layers go below everything that stays.
    let vanishing = remaining.into_iter().map(|node| faded(node, 1.0 - t));
    result.splice(0..0, vanishing);
    result
}

fn faded(node: &Arc<Node>, share: f32) -> Arc<Node> {
    let mut node = Node::clone(node);
    node.opacity *= share;
    Arc::new(node)
}

fn is_container(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::Group { .. } | NodeKind::Instance { .. })
}

fn can_mix(a: &Node, b: &Node) -> bool {
    a.visible == b.visible
        && (std::mem::discriminant(&a.kind) == std::mem::discriminant(&b.kind)
            || is_container(&a.kind) && is_container(&b.kind))
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix_node(document: &Document, from: &Node, to: &Node, t: f32) -> Node {
    let mut node = to.clone();
    let (a, b) = (from.bounds, to.bounds);
    node.bounds = Bounds::new(
        mix(a.x, b.x, t),
        mix(a.y, b.y, t),
        mix(a.width, b.width, t),
        mix(a.height, b.height, t),
    );
    // Turn the short way round.
    let turn = (to.rotation - from.rotation + 540.0).rem_euclid(360.0) - 180.0;
    node.rotation = from.rotation + turn * t;
    node.opacity = mix(from.opacity, to.opacity, t);
    node.fills = mix_lists(&from.fills, &to.fills, t, mix_fill);
    node.strokes = mix_lists(&from.strokes, &to.strokes, t, |a, b, t| Stroke {
        fill: mix_fill(&a.fill, &b.fill, t),
        width: mix(a.width, b.width, t),
        ..b.clone()
    });
    let same_kinds = |(a, b): (&Effect, &Effect)| a.kind == b.kind;
    node.effects = if from.effects.iter().zip(&to.effects).all(same_kinds) {
        mix_lists(&from.effects, &to.effects, t, mix_effect)
    } else {
        nearest(&from.effects, &to.effects, t).clone()
    };
    node.kind = mix_kind(document, from, to, t);
    node
}

fn nearest<'a, T: ?Sized>(from: &'a T, to: &'a T, t: f32) -> &'a T {
    if t < 0.5 { from } else { to }
}

/// Mixes entry by entry, or switches half way when the lists do not match.
fn mix_lists<T: Clone>(from: &[T], to: &[T], t: f32, mix: impl Fn(&T, &T, f32) -> T) -> Vec<T> {
    if from.len() == to.len() {
        let pairs = from.iter().zip(to);
        pairs.map(|(a, b)| mix(a, b, t)).collect()
    } else {
        nearest(from, to, t).to_vec()
    }
}

fn mix_fill(from: &Fill, to: &Fill, t: f32) -> Fill {
    Fill {
        paint: mix_paint(&from.paint, &to.paint, t),
        opacity: mix(from.opacity, to.opacity, t),
        ..to.clone()
    }
}

fn mix_effect(from: &Effect, to: &Effect, t: f32) -> Effect {
    Effect {
        color: from.color.lerp(to.color, t),
        offset: std::array::from_fn(|i| mix(from.offset[i], to.offset[i], t)),
        size: mix(from.size, to.size, t),
        spread: mix(from.spread, to.spread, t),
        ..*to
    }
}

fn mix_paint(from: &Paint, to: &Paint, t: f32) -> Paint {
    if let (Paint::Solid(a), Paint::Solid(b)) = (from, to) {
        return Paint::Solid(a.lerp(*b, t));
    }
    let mut mixed = to.clone();
    let is_same_kind = std::mem::discriminant(from) == std::mem::discriminant(to);
    match (from.gradient(), mixed.gradient_mut()) {
        (Some(old), Some(new)) if is_same_kind && old.stops.len() == new.stops.len() => {
            new.angle = mix(old.angle, new.angle, t);
            for (stop, old) in new.stops.iter_mut().zip(&old.stops) {
                stop.color = old.color.lerp(stop.color, t);
                stop.position = mix(old.position, stop.position, t);
            }
            mixed
        }
        _ => nearest(from, to, t).clone(),
    }
}

fn mix_kind(document: &Document, from: &Node, to: &Node, t: f32) -> NodeKind {
    match (&from.kind, &to.kind) {
        (
            NodeKind::Rectangle {
                corner_radii: a,
                smoothing: old,
            },
            NodeKind::Rectangle {
                corner_radii: b,
                smoothing: new,
            },
        ) => NodeKind::Rectangle {
            corner_radii: std::array::from_fn(|i| mix(a[i], b[i], t)),
            smoothing: mix(*old, *new, t),
        },
        (NodeKind::Ellipse { arc: a }, NodeKind::Ellipse { arc: b }) => NodeKind::Ellipse {
            arc: ArcShape {
                start: mix(a.start, b.start, t),
                sweep: mix(a.sweep, b.sweep, t),
                hole: mix(a.hole, b.hole, t),
            },
        },
        (
            NodeKind::Star {
                points: a,
                inner: old,
            },
            NodeKind::Star {
                points: b,
                inner: new,
            },
        ) if a == b => NodeKind::Star {
            points: *b,
            inner: mix(*old, *new, t),
        },
        (NodeKind::Text(a), NodeKind::Text(b)) => {
            let mut content = nearest(a, b, t).clone();
            content.font_size = mix(a.font_size, b.font_size, t);
            content.letter_spacing = mix(a.letter_spacing, b.letter_spacing, t);
            NodeKind::Text(content)
        }
        (a, b) if is_container(a) && is_container(b) => {
            if a == b && from.size() == to.size() {
                return b.clone();
            }
            let layout = |kind: &NodeKind| match kind {
                NodeKind::Group { layout, mask, .. } => (*layout, *mask),
                _ => (GroupLayout::Free, false),
            };
            let (layout, mask) = layout(b);
            NodeKind::Group {
                children: mix_nodes(
                    document,
                    &content(document, from),
                    &content(document, to),
                    t,
                ),
                layout,
                mask,
            }
        }
        (_, b) => b.clone(),
    }
}

fn content(document: &Document, node: &Node) -> Vec<Arc<Node>> {
    match &node.kind {
        NodeKind::Instance { .. } => components::expand(document, node),
        _ => node.children().to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, fixtures::rectangles};

    #[test]
    fn same_names_move_and_others_fade() {
        let from = rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        let mut to = rectangles(&[[100.0, 40.0], [50.0, 0.0]]);
        let node = to.node_mut(2).unwrap();
        node.set_fill(Paint::Solid(Color::BLACK));
        node.rotation = -170.0;
        to.node_mut(3).unwrap().name = "Other".to_owned();
        let mut start = from.artboards[0].as_ref().clone();
        Arc::make_mut(&mut start.nodes[0]).rotation = 170.0;

        let names = |board: &Artboard| -> Vec<String> {
            board.nodes.iter().map(|n| n.name.clone()).collect()
        };
        let matching = names(&start)[0] == names(&to.artboards[0])[0];
        assert!(matching, "the fixture gives stable names");

        let board = between(&to, &start, &to.artboards[0], 0.5);
        let [vanishing, moving, appearing] = board.nodes.as_slice() else {
            panic!("expected three nodes, got {}", board.nodes.len());
        };
        assert_eq!((vanishing.opacity, appearing.opacity), (0.5, 0.5));
        assert_eq!(moving.bounds, Bounds::new(50.0, 20.0, 20.0, 20.0));
        assert_eq!(moving.rotation, 180.0, "the short way round");
        assert_eq!(moving.fills[0].paint, Paint::Solid(Color::rgb(0x800000)));
    }

    #[test]
    fn the_ends_match_the_artboards() {
        let from = rectangles(&[[0.0, 0.0]]);
        let to = rectangles(&[[100.0, 40.0]]);
        let end = between(&to, &from.artboards[0], &to.artboards[0], 1.0);
        assert_eq!(end.nodes, to.artboards[0].nodes);
    }
}
