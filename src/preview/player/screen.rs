//! Puts the shown picture together: component states, scrolled content and
//! overlays.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use crate::model::{
    Anchor, Artboard, Bounds, Color, Component, Document, GroupLayout, Id, Node, NodeKind, Paint,
    State,
};
use crate::ops::components;

use super::Player;

/// What covers the screen below an overlay.
const SHADE: Color = Color([0, 0, 0, 128]);

/// Ids for nodes that only exist while playing. Real ones count up from 1 and
/// never get this high.
fn derived(owner: Id, part: u64) -> Id {
    let mut hasher = DefaultHasher::new();
    (owner, part).hash(&mut hasher);
    hasher.finish() | 1 << 63
}

/// The area around an overlay, which closes it when clicked.
pub fn shade_id(board: Id) -> Id {
    derived(board, 0)
}

fn rectangle(id: Id, size: [f32; 2], color: Option<Color>) -> Arc<Node> {
    let bounds = Bounds::new(0.0, 0.0, size[0], size[1]);
    let mut node = Node::new(id, "", bounds, NodeKind::rectangle([0.0; 4]));
    if let Some(color) = color {
        node.set_fill(Paint::Solid(color));
    }
    Arc::new(node)
}

impl Player {
    /// Everything that is visible now, as one artboard.
    pub fn screen(&self, document: &Document) -> Option<Arc<Artboard>> {
        let base = self.view(document, self.board)?;
        if self.overlays.is_empty() {
            return Some(base);
        }
        let mut shown = Artboard::clone(&base);
        let size = [shown.bounds.width, shown.bounds.height];
        for overlay in &self.overlays {
            let Some(board) = self.view(document, overlay.board) else {
                continue;
            };
            let id = board.id;
            shown.nodes.push(rectangle(shade_id(id), size, Some(SHADE)));
            let inner = [board.bounds.width, board.bounds.height];
            let mut children = vec![rectangle(derived(id, 1), inner, Some(Color::BLACK))];
            if board.background.is_some() {
                children.push(rectangle(derived(id, 2), inner, board.background));
            }
            children.extend(board.nodes.iter().cloned());
            let bounds = Bounds::new(
                ((size[0] - inner[0]) / 2.0).round(),
                ((size[1] - inner[1]) / 2.0).round(),
                inner[0],
                inner[1],
            );
            let kind = NodeKind::Group {
                children,
                layout: GroupLayout::Free,
                mask: true,
            };
            let group = Node::new(derived(id, 3), &board.name, bounds, kind);
            shown.nodes.push(Arc::new(group));
        }
        Some(Arc::new(shown))
    }

    /// One artboard with component states applied and scrolled into place.
    fn view(&self, document: &Document, id: Id) -> Option<Arc<Artboard>> {
        let board = document.board(id)?;
        let mut shown = Artboard::clone(board);
        let mut is_changed = false;
        for node in &mut shown.nodes {
            is_changed |= self.apply_states(document, node);
        }
        if let Some(height) = visible_height(board) {
            let [_, y] = self.scrolled.get(&id).copied().unwrap_or_default();
            let hidden = board.bounds.height - height;
            for node in &mut shown.nodes {
                let shift = match (node.fixed, node.constraints.vertical) {
                    (false, _) => -y,
                    (true, Anchor::End) => -hidden,
                    (true, _) => 0.0,
                };
                if shift != 0.0 {
                    let node = Arc::make_mut(node);
                    node.bounds = node.bounds.translated(0.0, shift);
                }
            }
            shown.bounds.height = height;
            is_changed = true;
        }
        Some(if is_changed {
            Arc::new(shown)
        } else {
            Arc::clone(board)
        })
    }

    fn apply_states(&self, document: &Document, node: &mut Arc<Node>) -> bool {
        match &node.kind {
            NodeKind::Instance {
                component, state, ..
            } => {
                let component = document.component(*component);
                let shown = self.shown_state(node.id, *state, component);
                let is_changed = shown != *state;
                if is_changed
                    && let NodeKind::Instance { state, .. } = &mut Arc::make_mut(node).kind
                {
                    *state = shown;
                }
                if component.is_some_and(|component| scrolls(component, shown)) {
                    self.open(document, node);
                    return true;
                }
                is_changed
            }
            NodeKind::Group { children, .. } => {
                let mut changed = children.clone();
                let mut is_changed = false;
                for child in &mut changed {
                    is_changed |= self.apply_states(document, child);
                }
                is_changed |= self.apply_scroll(node.id, &mut changed);
                if is_changed
                    && let NodeKind::Group { children, .. } = &mut Arc::make_mut(node).kind
                {
                    *children = changed;
                }
                is_changed
            }
            _ => false,
        }
    }

    /// The state of an instance after links, the pointer and what the
    /// component offers.
    fn shown_state(&self, id: Id, own: State, component: Option<&Arc<Component>>) -> State {
        let base = self.states.get(&id).copied().unwrap_or(own);
        let is_hovered = self.hovered.contains(&id);
        let wanted = match (base, is_hovered) {
            (State::Default, true) if self.is_pressed => State::Pressed,
            (State::Default, true) => State::Hover,
            _ => base,
        };
        let has = |state| component.is_some_and(|c| c.has_state(state));
        let may_hover = is_hovered && base == State::Default;
        [wanted, State::Hover, base]
            .into_iter()
            .find(|state| has(*state) && (*state != State::Hover || may_hover || base == *state))
            .unwrap_or(own)
    }

    /// Moves the content of a mask, whose shape stays.
    fn apply_scroll(&self, id: Id, children: &mut [Arc<Node>]) -> bool {
        let Some([x, y]) = self.scrolled.get(&id) else {
            return false;
        };
        for child in children.iter_mut().skip(1) {
            let child = Arc::make_mut(child);
            child.bounds = child.bounds.translated(-x, -y);
        }
        true
    }

    /// Turns an instance into a group, so that the pointer reaches the scroll
    /// areas in it. Links keep working because the id stays.
    fn open(&self, document: &Document, node: &mut Arc<Node>) {
        let mut children = components::expand(document, node);
        for child in &mut children {
            self.own_copy(node.id, child);
        }
        // The whole instance reacts, not only what is drawn.
        children.insert(0, rectangle(derived(node.id, 0), node.size(), None));
        Arc::make_mut(node).kind = NodeKind::Group {
            children,
            layout: GroupLayout::Free,
            mask: false,
        };
    }

    /// Other instances have the same content, so everything gets its own id.
    fn own_copy(&self, owner: Id, node: &mut Arc<Node>) {
        let node = Arc::make_mut(node);
        node.id = derived(owner, node.id);
        if let NodeKind::Group { children, .. } = &mut node.kind {
            for child in children.iter_mut() {
                self.own_copy(owner, child);
            }
            self.apply_scroll(node.id, children);
        }
    }
}

/// The height shown at once, if the artboard has more than that.
pub fn visible_height(board: &Artboard) -> Option<f32> {
    let height = board.viewport?;
    (height >= 1.0 && height < board.bounds.height).then_some(height)
}

fn scrolls(component: &Component, state: State) -> bool {
    let mut found = false;
    let board = component.board(state);
    for node in board.into_iter().flat_map(|board| &board.nodes) {
        node.walk(&mut |node| found = found || node.scroll.is_on());
    }
    found
}
