//! Where the pointer is and how far content can scroll.

use std::sync::Arc;

use crate::model::{Artboard, Bounds, GroupLayout, Id, Node, NodeKind, geometry_map};

pub fn node_in(nodes: &[Arc<Node>], id: Id) -> Option<&Arc<Node>> {
    nodes.iter().find_map(|node| {
        if node.id == id {
            Some(node)
        } else {
            node_in(node.children(), id)
        }
    })
}

/// Smallest and largest offset per axis at which a mask still shows content
/// that would otherwise be cut off. The content is moved by `offset` now.
pub fn scroll_limits(node: &Node, offset: [f32; 2]) -> Option<[[f32; 2]; 2]> {
    let NodeKind::Group {
        children,
        mask: true,
        ..
    } = &node.kind
    else {
        return None;
    };
    let outer = |node: &Arc<Node>| node.local_box().transformed(node.transform());
    let (window, content) = children.split_first()?;
    let window = outer(window);
    let content = Bounds::union_all(content.iter().filter(|node| node.visible).map(outer))?;
    let content = content.translated(offset[0], offset[1]);
    Some([
        [
            (content.x - window.x).min(0.0),
            (content.right() - window.right()).max(0.0),
        ],
        [
            (content.y - window.y).min(0.0),
            (content.bottom() - window.bottom()).max(0.0),
        ],
    ])
}

/// Nodes under a point, innermost first. Pointers do not reach inside
/// instances.
pub fn nodes_under(board: &Artboard, point: [f32; 2]) -> Vec<Id> {
    fn visit(nodes: &[Arc<Node>], point: [f32; 2], found: &mut Vec<Id>) -> bool {
        for node in nodes.iter().rev().filter(|node| node.visible) {
            let Some(inverse) = node.transform().invert() else {
                continue;
            };
            let local = geometry_map(inverse, point);
            let is_hit = match &node.kind {
                NodeKind::Group {
                    children,
                    layout,
                    mask,
                } => {
                    let shape = children.first();
                    let is_cut = *mask
                        && *layout == GroupLayout::Free
                        && !shape.is_some_and(|shape| shape.bounds.contains(local));
                    let is_content = !is_cut
                        && layout.offsets().iter().rev().any(|[dx, dy]| {
                            let point = [local[0] - dx, local[1] - dy];
                            visit(children, point, found)
                        });
                    // The gaps between the content scroll as well.
                    is_content || (*mask && !is_cut && node.scroll.is_on())
                }
                _ => {
                    // Thin lines get a little extra room.
                    let area: Bounds = node.local_box().expanded(2.0);
                    area.contains(local)
                }
            };
            if is_hit {
                found.push(node.id);
                return true;
            }
        }
        false
    }
    let mut found = Vec::new();
    visit(&board.nodes, point, &mut found);
    found
}
