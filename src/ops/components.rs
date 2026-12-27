//! Master components, their states and their instances.

mod instances;

use std::sync::Arc;

use crate::model::{
    Artboard, BlendMode, Bounds, Component, ComponentState, Document, GroupLayout, Id, Node,
    NodeKind, Override, Paint, Scroll, State,
};

use super::{group, outermost, reparent, resize, with_new_ids};

pub use instances::{contains_instance, detach, expand};

/// Space between the state artboards of a component.
const STATE_GAP: f32 = 80.0;

/// Instances nested deeper than this are not drawn. Only reachable through a
/// hand-edited file, because the app refuses to build such loops.
const MAX_DEPTH: u32 = 8;

/// Turns the nodes into a component and leaves an instance in their place.
pub fn create(document: &mut Document, ids: &[Id]) -> Option<Id> {
    let ids = outermost(document, ids);
    let source = match ids.as_slice() {
        [] => return None,
        [id] => *id,
        _ => group::group(document, &ids)?,
    };
    let node = Arc::clone(document.node(source)?);
    let name = node.name.clone();
    let [width, height] = node.size();
    let size = [width.max(1.0), height.max(1.0)];

    let component = document.allocate_id();
    let board_id = document.allocate_id();
    let bounds = Bounds::new(0.0, 0.0, size[0], size[1]);
    let mut board = Artboard::new(board_id, &name, bounds);
    board.background = None;
    let mut content = Node::clone(&node);
    content.bounds = bounds;
    content.rotation = 0.0;
    content.constraints = crate::model::Constraints {
        horizontal: crate::model::Anchor::Stretch,
        vertical: crate::model::Anchor::Stretch,
    };
    board.nodes.push(Arc::new(content));

    // Links and layers keep pointing at the instance on the artboard.
    let instance = document.node_mut(source)?;
    instance.kind = NodeKind::Instance {
        component,
        state: State::Default,
        overrides: Vec::new(),
    };
    instance.fills.clear();
    instance.strokes.clear();
    instance.effects.clear();
    instance.effect_style = None;
    instance.opacity = 1.0;
    instance.blend = BlendMode::Normal;
    instance.scroll = Scroll::default();
    instance.bounds.width = size[0];
    instance.bounds.height = size[1];

    // The content still carries the ids that the instance now uses.
    let content = with_new_ids(document, &board.nodes[0]);
    let is_plain_group = matches!(
        content.kind,
        NodeKind::Group {
            layout: GroupLayout::Free,
            mask: false,
            ..
        }
    ) && content.is_plain();
    board.nodes = if is_plain_group {
        content.children().to_vec()
    } else {
        vec![Arc::new(content)]
    };
    document.components.push(Arc::new(Component {
        id: component,
        name,
        states: vec![ComponentState {
            state: State::Default,
            name: None,
            board: Arc::new(board),
        }],
    }));
    Some(source)
}

/// Adds a state that starts as a copy of the default one.
pub fn add_state(document: &mut Document, component: Id, state: State) -> Option<Id> {
    let master = Arc::clone(document.component(component)?);
    if master.has_state(state) {
        return None;
    }
    let mut board = Artboard::clone(master.board(State::Default)?);
    board.id = document.allocate_id();
    board.nodes = board
        .nodes
        .iter()
        .map(|node| Arc::new(with_new_ids(document, node)))
        .collect();
    let bottom = master
        .states
        .iter()
        .map(|s| s.board.bounds.bottom())
        .fold(f32::MIN, f32::max);
    board.bounds.y = bottom + STATE_GAP;
    let id = board.id;
    let entry = document.components.iter_mut().find(|c| c.id == component)?;
    Arc::make_mut(entry).states.push(ComponentState {
        state,
        name: None,
        board: Arc::new(board),
    });
    Some(id)
}

/// Adds a variant with a name of its own. Returns its artboard.
pub fn add_variant(document: &mut Document, component: Id, name: &str) -> Option<Id> {
    let state = State::Custom(document.allocate_id());
    let board = add_state(document, component, state)?;
    rename_variant(document, component, state, name);
    Some(board)
}

pub fn rename_variant(document: &mut Document, component: Id, state: State, name: &str) {
    if let Some(entry) = document.components.iter_mut().find(|c| c.id == component) {
        let mut states = Arc::make_mut(entry).states.iter_mut();
        if let Some(entry) = states.find(|entry| entry.state == state) {
            entry.name = Some(name.to_owned());
        }
    }
}

/// Removes any state except the default one.
pub fn remove_state(document: &mut Document, component: Id, state: State) {
    if state != State::Default
        && let Some(entry) = document.components.iter_mut().find(|c| c.id == component)
    {
        Arc::make_mut(entry).states.retain(|s| s.state != state);
    }
}

/// Places an instance on an artboard. Returns `None` if the component would
/// end up inside itself.
pub fn add_instance(
    document: &mut Document,
    component: Id,
    board: Id,
    center: [f32; 2],
) -> Option<Id> {
    if would_loop(document, component, board) {
        return None;
    }
    let master = document.component(component)?;
    let name = master.name.clone();
    let size = master.board(State::Default)?.bounds;
    let bounds = Bounds::new(
        (center[0] - size.width / 2.0).round(),
        (center[1] - size.height / 2.0).round(),
        size.width,
        size.height,
    );
    let id = document.allocate_id();
    let kind = NodeKind::Instance {
        component,
        state: State::Default,
        overrides: Vec::new(),
    };
    document.push(board, Node::new(id, &name, bounds, kind));
    Some(id)
}

/// Whether showing `component` on `board` would never end.
pub fn would_loop(document: &Document, component: Id, board: Id) -> bool {
    let owner = document
        .components
        .iter()
        .find(|c| c.states.iter().any(|s| s.board.id == board));
    owner.is_some_and(|owner| uses(document, component, owner.id, 0))
}

fn uses(document: &Document, component: Id, wanted: Id, depth: u32) -> bool {
    if component == wanted || depth > MAX_DEPTH {
        return true;
    }
    let Some(component) = document.component(component) else {
        return false;
    };
    let mut found = false;
    for node in component.states.iter().flat_map(|s| &s.board.nodes) {
        node.walk(&mut |node| {
            if let NodeKind::Instance { component, .. } = node.kind {
                found = found || uses(document, component, wanted, depth + 1);
            }
        });
    }
    found
}

/// Whether any of the nodes, copied to `board`, would create a loop.
pub fn nodes_would_loop(document: &Document, ids: &[Id], board: Id) -> bool {
    ids.iter().filter_map(|id| document.node(*id)).any(|node| {
        let mut found = false;
        node.walk(&mut |node| {
            if let NodeKind::Instance { component, .. } = node.kind {
                found = found || would_loop(document, component, board);
            }
        });
        found
    })
}

/// Deletes a component. Its instances stay as ordinary groups.
pub fn delete(document: &mut Document, component: Id) {
    let mut instances = Vec::new();
    for node in document.boards().flat_map(|board| &board.nodes) {
        node.walk(&mut |node| {
            if matches!(node.kind, NodeKind::Instance { component: c, .. } if c == component) {
                instances.push(node.id);
            }
        });
    }
    for id in instances {
        if detach(document, id).is_none() {
            document.remove(id);
        }
    }
    document.components.retain(|c| c.id != component);
}

/// Moves nodes to a container unless that would nest a component in itself.
pub fn move_into(document: &mut Document, id: Id, container: Id, index: usize) -> bool {
    let board = document.board_of(container).unwrap_or(container);
    !nodes_would_loop(document, &[id], board) && reparent(document, id, container, index)
}

#[cfg(test)]
mod tests;
