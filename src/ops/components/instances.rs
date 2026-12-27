//! What instances show, and turning them into plain nodes.

use super::*;

/// The nodes an instance shows: the master's content at the instance's size,
/// with overrides applied and nested instances resolved to groups.
pub fn expand(document: &Document, instance: &Node) -> Vec<Arc<Node>> {
    expand_to(document, instance, 0)
}

pub(super) fn expand_to(document: &Document, instance: &Node, depth: u32) -> Vec<Arc<Node>> {
    let NodeKind::Instance {
        component,
        state,
        overrides,
    } = &instance.kind
    else {
        return Vec::new();
    };
    let board = document
        .component(*component)
        .and_then(|component| component.board(*state));
    let Some(board) = board.filter(|_| depth < MAX_DEPTH) else {
        return Vec::new();
    };
    let mut nodes = board.nodes.clone();
    if let Some(color) = board.background {
        let kind = NodeKind::rectangle([0.0; 4]);
        let bounds = Bounds::new(0.0, 0.0, board.bounds.width, board.bounds.height);
        let mut background = Node::new(board.id, "Background", bounds, kind);
        background.set_fill(Paint::Solid(color));
        background.constraints = crate::model::Constraints::SCALE;
        nodes.insert(0, Arc::new(background));
    }
    if !overrides.is_empty() {
        for node in &mut nodes {
            apply_overrides(node, overrides);
        }
    }
    let old = [board.bounds.width, board.bounds.height];
    resize::resize_children(&mut nodes, old, instance.size());
    for node in &mut nodes {
        expand_nested(document, node, depth + 1);
    }
    nodes
}

pub(super) fn expand_nested(document: &Document, node: &mut Arc<Node>, depth: u32) {
    match &node.kind {
        NodeKind::Instance { .. } => {
            let children = expand_to(document, node, depth);
            Arc::make_mut(node).kind = NodeKind::Group {
                children,
                layout: GroupLayout::Free,
                mask: false,
            };
        }
        NodeKind::Group { children, .. } if children.iter().any(|c| contains_instance(c)) => {
            if let NodeKind::Group { children, .. } = &mut Arc::make_mut(node).kind {
                for child in children {
                    expand_nested(document, child, depth);
                }
            }
        }
        _ => {}
    }
}

pub fn contains_instance(node: &Node) -> bool {
    let mut found = false;
    node.walk(&mut |node| found = found || matches!(node.kind, NodeKind::Instance { .. }));
    found
}

pub(super) fn apply_overrides(node: &mut Arc<Node>, overrides: &[Override]) {
    let matches = overrides.iter().any(|o| o.node == node.name);
    if !matches && node.children().is_empty() {
        return;
    }
    let node = Arc::make_mut(node);
    let name = node.name.clone();
    for change in overrides.iter().filter(|o| o.node == name) {
        if let Some(fill) = &change.fill {
            node.set_fill(fill.clone());
        }
        if let (Some(text), NodeKind::Text(content)) = (&change.text, &mut node.kind) {
            content.set_text(text);
        }
    }
    if let NodeKind::Group { children, .. } = &mut node.kind {
        for child in children {
            apply_overrides(child, overrides);
        }
    }
}

/// Turns an instance into an ordinary group.
pub fn detach(document: &mut Document, id: Id) -> Option<()> {
    let instance = Arc::clone(document.node(id)?);
    let nodes = expand(document, &instance);
    if nodes.is_empty() {
        return None;
    }
    let children = nodes
        .iter()
        .map(|node| {
            let mut copy = with_new_ids(document, node);
            copy.constraints = crate::model::Constraints::SCALE;
            Arc::new(copy)
        })
        .collect();
    document.node_mut(id)?.kind = NodeKind::Group {
        children,
        layout: GroupLayout::Free,
        mask: false,
    };
    Some(())
}
