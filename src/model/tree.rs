//! Finding and changing nodes anywhere in the document. A "container" is an
//! artboard or a group; both are addressed by their id.

use std::sync::Arc;

use tiny_skia::Transform;

use super::{Artboard, Bounds, Document, Id, Node, NodeKind};

/// Where a node sits: child indices from the artboard down.
struct NodePath {
    board: Id,
    indices: Vec<usize>,
}

fn find(nodes: &[Arc<Node>], id: Id, indices: &mut Vec<usize>) -> bool {
    for (index, node) in nodes.iter().enumerate() {
        indices.push(index);
        if node.id == id || find(node.children(), id, indices) {
            return true;
        }
        indices.pop();
    }
    false
}

impl Document {
    /// Every artboard, followed by the artboards of component states.
    pub fn boards(&self) -> impl Iterator<Item = &Arc<Artboard>> {
        let states = self.components.iter().flat_map(|c| &c.states);
        self.artboards.iter().chain(states.map(|s| &s.board))
    }

    pub fn board(&self, id: Id) -> Option<&Arc<Artboard>> {
        self.boards().find(|board| board.id == id)
    }

    pub fn board_mut(&mut self, id: Id) -> Option<&mut Artboard> {
        if let Some(index) = self.artboards.iter().position(|b| b.id == id) {
            return Some(Arc::make_mut(&mut self.artboards[index]));
        }
        let component = self
            .components
            .iter_mut()
            .find(|c| c.states.iter().any(|s| s.board.id == id))?;
        let states = &mut Arc::make_mut(component).states;
        let state = states.iter_mut().find(|s| s.board.id == id)?;
        Some(Arc::make_mut(&mut state.board))
    }

    fn path_to(&self, id: Id) -> Option<NodePath> {
        self.boards().find_map(|board| {
            let mut indices = Vec::new();
            find(&board.nodes, id, &mut indices).then_some(NodePath {
                board: board.id,
                indices,
            })
        })
    }

    /// The nodes from the outermost group down to `id` itself.
    fn chain(&self, id: Id) -> Option<(&Arc<Artboard>, Vec<&Arc<Node>>)> {
        let path = self.path_to(id)?;
        let board = self.board(path.board)?;
        let mut siblings: &[Arc<Node>] = &board.nodes;
        let mut chain = Vec::with_capacity(path.indices.len());
        for index in path.indices {
            let node = siblings.get(index)?;
            siblings = node.children();
            chain.push(node);
        }
        Some((board, chain))
    }

    pub fn node(&self, id: Id) -> Option<&Arc<Node>> {
        self.chain(id)?.1.pop()
    }

    pub fn node_mut(&mut self, id: Id) -> Option<&mut Node> {
        let path = self.path_to(id)?;
        let (last, parents) = path.indices.split_last()?;
        let mut siblings = &mut self.board_mut(path.board)?.nodes;
        for index in parents {
            siblings = group_children(Arc::make_mut(siblings.get_mut(*index)?))?;
        }
        siblings.get_mut(*last).map(Arc::make_mut)
    }

    pub fn board_of(&self, id: Id) -> Option<Id> {
        self.path_to(id).map(|path| path.board)
    }

    /// The artboard or group holding `id`.
    pub fn container_of(&self, id: Id) -> Option<Id> {
        let (board, chain) = self.chain(id)?;
        let parent = chain.len().checked_sub(2).map(|index| chain[index].id);
        Some(parent.unwrap_or(board.id))
    }

    pub fn children(&self, container: Id) -> Option<&[Arc<Node>]> {
        match self.board(container) {
            Some(board) => Some(&board.nodes),
            None => match &self.node(container)?.kind {
                NodeKind::Group { children, .. } => Some(children),
                _ => None,
            },
        }
    }

    pub fn children_mut(&mut self, container: Id) -> Option<&mut Vec<Arc<Node>>> {
        if self.board(container).is_some() {
            return self.board_mut(container).map(|board| &mut board.nodes);
        }
        self.node_mut(container).and_then(group_children)
    }

    pub fn container_size(&self, container: Id) -> Option<[f32; 2]> {
        let bounds = match self.board(container) {
            Some(board) => board.bounds,
            None => self.node(container)?.bounds,
        };
        Some([bounds.width, bounds.height])
    }

    /// Maps the coordinates of a container's children to the canvas.
    pub fn container_transform(&self, container: Id) -> Option<Transform> {
        match self.board(container) {
            Some(board) => Some(board.transform()),
            None => self.node_transform(container),
        }
    }

    /// Maps a node's own coordinates to the canvas.
    pub fn node_transform(&self, id: Id) -> Option<Transform> {
        let (board, chain) = self.chain(id)?;
        Some(chain.iter().fold(board.transform(), |transform, node| {
            transform.pre_concat(node.transform())
        }))
    }

    /// Axis-aligned box of a node on the canvas.
    pub fn canvas_bounds(&self, id: Id) -> Option<Bounds> {
        let transform = self.node_transform(id)?;
        Some(self.node(id)?.local_box().transformed(transform))
    }

    pub fn index_in_container(&self, id: Id) -> Option<usize> {
        self.path_to(id)?.indices.pop()
    }

    pub fn remove(&mut self, id: Id) -> Option<Arc<Node>> {
        let container = self.container_of(id)?;
        let index = self.index_in_container(id)?;
        Some(self.children_mut(container)?.remove(index))
    }

    /// Adds a node; `index` counts from the bottom and is clamped.
    pub fn insert(&mut self, container: Id, index: usize, node: Arc<Node>) {
        if let Some(children) = self.children_mut(container) {
            children.insert(index.min(children.len()), node);
        }
    }

    pub fn push(&mut self, container: Id, node: Node) {
        self.insert(container, usize::MAX, Arc::new(node));
    }

    /// Whether `id` is `ancestor` or somewhere inside it.
    pub fn is_inside(&self, id: Id, ancestor: Id) -> bool {
        self.chain(id)
            .is_some_and(|(_, chain)| chain.iter().any(|node| node.id == ancestor))
    }
}

fn group_children(node: &mut Node) -> Option<&mut Vec<Arc<Node>>> {
    match &mut node.kind {
        NodeKind::Group { children, .. } => Some(children),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GroupLayout, fixtures};

    /// Artboard 1 at (100, 0) > group 2 at (10, 10) > rectangle 3 at (5, 5).
    fn nested() -> Document {
        let mut document = Document::new("test");
        let board = document.add_artboard("Board", Bounds::new(100.0, 0.0, 500.0, 500.0));
        let group = document.allocate_id();
        let child = fixtures::rectangle(document.allocate_id(), 5.0, 5.0);
        let kind = NodeKind::Group {
            children: vec![Arc::new(child)],
            layout: GroupLayout::Free,
            mask: false,
        };
        let bounds = Bounds::new(10.0, 10.0, 100.0, 100.0);
        document.push(board, Node::new(group, "Group", bounds, kind));
        document
    }

    #[test]
    fn finds_nested_nodes_and_their_place() {
        let document = nested();
        assert_eq!(document.node(3).unwrap().id, 3);
        assert_eq!(document.container_of(3), Some(2));
        assert_eq!(document.container_of(2), Some(1));
        assert_eq!(document.board_of(3), Some(1));
        assert!(document.is_inside(3, 2) && !document.is_inside(2, 3));
        let bounds = document.canvas_bounds(3).unwrap();
        assert_eq!((bounds.x, bounds.y), (115.0, 15.0));
        assert!(document.node(99).is_none());
    }

    #[test]
    fn edits_reach_nested_nodes_without_touching_others() {
        let mut document = nested();
        document.push(1, fixtures::rectangle(50, 0.0, 0.0));
        let before = document.clone();
        document.node_mut(3).unwrap().name = "Changed".to_owned();
        assert_eq!(document.node(3).unwrap().name, "Changed");
        assert_ne!(before.node(3).unwrap().name, "Changed");
        let shared = |d: &Document| Arc::clone(d.node(50).unwrap());
        assert!(Arc::ptr_eq(&shared(&before), &shared(&document)));
    }

    #[test]
    fn removes_and_inserts() {
        let mut document = nested();
        let node = document.remove(3).unwrap();
        assert!(document.children(2).unwrap().is_empty());
        document.insert(1, 0, node);
        assert_eq!(document.index_in_container(3), Some(0));
        assert_eq!(document.children(1).unwrap().len(), 2);
    }
}
