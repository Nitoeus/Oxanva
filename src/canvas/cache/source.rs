//! Tells whether a picture is still up to date.

use super::*;

impl Source {
    pub(super) fn new(document: &Document, board: &Artboard, index: usize) -> Self {
        let node = &board.nodes[index];
        Self {
            node: Arc::clone(node),
            components: if components::contains_instance(node) {
                document.components.clone()
            } else {
                Vec::new()
            },
            below: depends_on_backdrop(document, node)
                .then(|| (board.background, board.nodes[..index].to_vec())),
        }
    }

    pub(super) fn is_current(&self, document: &Document, board: &Artboard, index: usize) -> bool {
        let node = &board.nodes[index];
        let same_components = self.components.is_empty()
            || self.components.len() == document.components.len()
                && self
                    .components
                    .iter()
                    .zip(&document.components)
                    .all(|(a, b)| Arc::ptr_eq(a, b));
        let same_below = self.below.as_ref().is_none_or(|(background, below)| {
            *background == board.background
                && below.len() == index
                && below
                    .iter()
                    .zip(&board.nodes)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
        });
        same_components && same_below && self.shows_same(node)
    }

    /// Whether `node` looks the same, wherever it is.
    pub(super) fn shows_same(&self, node: &Arc<Node>) -> bool {
        if Arc::ptr_eq(&self.node, node) {
            return true;
        }
        if self.below.is_some() {
            return self.node == *node;
        }
        let mut moved = Node::clone(&self.node);
        moved.bounds.x = node.bounds.x;
        moved.bounds.y = node.bounds.y;
        moved.name.clone_from(&node.name);
        moved.locked = node.locked;
        moved == **node
    }
}
