//! Copying nodes and styles.

use std::sync::Arc;

use crate::model::{
    BlendMode, Bounds, Document, Effect, Fill, Id, Node, NodeKind, Stroke, TextContent,
    geometry_map,
};

use super::{canvas_union, outermost, rotation_of, with_new_ids};

/// Copied nodes, placed relative to the canvas.
#[derive(Clone, Default)]
pub struct Clipboard {
    nodes: Vec<Node>,
}

impl Clipboard {
    pub fn copy(document: &Document, ids: &[Id]) -> Self {
        let nodes = outermost(document, ids)
            .into_iter()
            .filter_map(|id| {
                let transform = document.node_transform(id)?;
                let mut node = Node::clone(document.node(id)?);
                let [width, height] = node.size();
                let [cx, cy] = geometry_map(transform, [width / 2.0, height / 2.0]);
                node.bounds = Bounds::new(cx - width / 2.0, cy - height / 2.0, width, height);
                node.rotation = rotation_of(transform);
                Some(node)
            })
            .collect();
        Self { nodes }
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Adds the nodes to an artboard. They keep their place if that is on the
    /// artboard and are centered on it otherwise.
    pub fn paste(&self, document: &mut Document, board: Id, offset: [f32; 2]) -> Vec<Id> {
        let Some(target) = document.board(board).map(|board| board.bounds) else {
            return Vec::new();
        };
        let new_ids: Vec<Id> = self
            .nodes
            .iter()
            .map(|node| {
                let mut copy = with_new_ids(document, node);
                copy.bounds = copy
                    .bounds
                    .translated(offset[0] - target.x, offset[1] - target.y);
                let id = copy.id;
                document.insert(board, usize::MAX, Arc::new(copy));
                id
            })
            .collect();
        if let Some(pasted) = canvas_union(document, &new_ids)
            && !target.intersects(&pasted)
        {
            let (from, to) = (pasted.center(), target.center());
            for id in &new_ids {
                super::move_by(document, *id, [to[0] - from[0], to[1] - from[1]]);
            }
        }
        new_ids
    }
}

/// The look of a node, without its size and content.
#[derive(Clone)]
pub struct CopiedStyle {
    fills: Vec<Fill>,
    strokes: Vec<Stroke>,
    effects: Vec<Effect>,
    effect_style: Option<Id>,
    opacity: f32,
    blend: BlendMode,
    corners: Option<([f32; 4], f32)>,
    text: Option<TextContent>,
}

impl CopiedStyle {
    pub fn copy(node: &Node) -> Self {
        Self {
            fills: node.fills.clone(),
            strokes: node.strokes.clone(),
            effects: node.effects.clone(),
            effect_style: node.effect_style,
            opacity: node.opacity,
            blend: node.blend,
            corners: match node.kind {
                NodeKind::Rectangle {
                    corner_radii,
                    smoothing,
                } => Some((corner_radii, smoothing)),
                _ => None,
            },
            text: match &node.kind {
                NodeKind::Text(content) => Some(content.clone()),
                _ => None,
            },
        }
    }

    pub fn paste(&self, node: &mut Node) {
        node.fills.clone_from(&self.fills);
        node.strokes.clone_from(&self.strokes);
        node.effects.clone_from(&self.effects);
        node.effect_style = self.effect_style;
        node.opacity = self.opacity;
        node.blend = self.blend;
        match &mut node.kind {
            NodeKind::Rectangle {
                corner_radii,
                smoothing,
            } => {
                (*corner_radii, *smoothing) = self.corners.unwrap_or((*corner_radii, *smoothing));
            }
            NodeKind::Text(content) => {
                if let Some(style) = &self.text {
                    *content = TextContent {
                        align: style.align,
                        vertical: style.vertical,
                        style: style.style,
                        spans: Vec::new(),
                        ..content.with_style(style)
                    };
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, Paint, fixtures::rectangles};
    use crate::ops::group;

    #[test]
    fn pastes_nested_nodes_where_they_were() {
        let mut document = rectangles(&[[10.0, 10.0], [70.0, 40.0]]);
        let id = group::group(&mut document, &[2, 3]).unwrap();
        document.node_mut(id).unwrap().rotation = 20.0;
        let before = document.canvas_bounds(3).unwrap();
        let pasted = Clipboard::copy(&document, &[3]).paste(&mut document, 1, [0.0, 0.0]);
        let after = document.canvas_bounds(pasted[0]).unwrap();
        assert!((before.x - after.x).abs() < 0.01 && (before.y - after.y).abs() < 0.01);
        assert_eq!(document.check_loaded(), Ok(()));
    }

    #[test]
    fn centers_on_a_distant_artboard() {
        let mut document = rectangles(&[[10.0, 10.0]]);
        let other = document.add_artboard("Other", Bounds::new(5000.0, 0.0, 100.0, 100.0));
        let pasted = Clipboard::copy(&document, &[2]).paste(&mut document, other, [0.0; 2]);
        assert_eq!(document.node(pasted[0]).unwrap().bounds.x, 40.0);
    }

    #[test]
    fn style_paste_keeps_content() {
        let mut document = rectangles(&[[0.0, 0.0], [50.0, 0.0]]);
        let source = document.node_mut(2).unwrap();
        source.set_fill(Paint::Solid(Color::BLACK));
        source.effect_style = Some(7);
        let style = CopiedStyle::copy(document.node(2).unwrap());
        let target = document.node_mut(3).unwrap();
        style.paste(target);
        assert_eq!(target.fills, [Fill::solid(Color::BLACK)]);
        assert_eq!(target.effect_style, Some(7), "links are copied too");
        assert_eq!(target.bounds.x, 50.0);
    }
}
