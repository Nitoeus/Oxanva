use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{
    Action, Artboard, Bounds, Component, GroupLayout, Id, ImageAsset, Link, NamedColor,
    NamedEffects, NamedTextStyle, Node, NodeKind, State,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    pub artboards: Vec<Arc<Artboard>>,
    #[serde(default)]
    pub components: Vec<Arc<Component>>,
    #[serde(default)]
    pub images: Vec<Arc<ImageAsset>>,
    #[serde(default)]
    pub links: Vec<Link>,
    /// The artboard the prototype opens with.
    #[serde(default)]
    pub start: Option<Id>,
    #[serde(default)]
    pub colors: Vec<NamedColor>,
    #[serde(default)]
    pub text_styles: Vec<NamedTextStyle>,
    #[serde(default)]
    pub effect_styles: Vec<NamedEffects>,
    #[serde(default)]
    next_id: Id,
}

impl Document {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            artboards: Vec::new(),
            components: Vec::new(),
            images: Vec::new(),
            links: Vec::new(),
            start: None,
            colors: Vec::new(),
            text_styles: Vec::new(),
            effect_styles: Vec::new(),
            next_id: 1,
        }
    }

    pub fn allocate_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_artboard(&mut self, name: &str, bounds: Bounds) -> Id {
        let id = self.allocate_id();
        self.artboards
            .push(Arc::new(Artboard::new(id, name, bounds)));
        id
    }

    pub fn component(&self, id: Id) -> Option<&Arc<Component>> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn image(&self, id: Id) -> Option<&Arc<ImageAsset>> {
        self.images.iter().find(|image| image.id == id)
    }

    /// Drops links and settings that point to deleted items.
    pub fn remove_dangling_references(&mut self) {
        if self.links.is_empty() && self.start.is_none() {
            return;
        }
        let mut nodes = HashSet::new();
        for node in self.boards().flat_map(|board| &board.nodes) {
            node.walk(&mut |node| {
                nodes.insert(node.id);
            });
        }
        let boards: HashSet<Id> = self.artboards.iter().map(|board| board.id).collect();
        self.links.retain(|link| {
            let target_exists = match link.action {
                Action::Navigate(board) | Action::Overlay(board) => boards.contains(&board),
                Action::Back | Action::SetState(_) => true,
            };
            nodes.contains(&link.source) && target_exists
        });
        self.start = self.start.filter(|board| boards.contains(board));
    }

    fn number_styles(&mut self) {
        let mut next = self.next_id;
        let ids = (self.colors.iter_mut().map(|color| &mut color.id))
            .chain(self.text_styles.iter_mut().map(|style| &mut style.id))
            .chain(self.effect_styles.iter_mut().map(|style| &mut style.id));
        for id in ids.filter(|id| **id == 0) {
            *id = next;
            next += 1;
        }
        self.next_id = next;
    }

    /// Checks rules the file format cannot express, and makes sure new ids do
    /// not collide with existing ones.
    pub fn check_loaded(&mut self) -> Result<(), String> {
        let mut ids = Vec::new();
        for board in self.boards() {
            ids.push(board.id);
            if !board.bounds.is_valid() || board.bounds.width < 1.0 || board.bounds.height < 1.0 {
                return Err(format!("artboard {} has an unusable size", board.id));
            }
            if board
                .viewport
                .is_some_and(|height| !(1.0..).contains(&height))
            {
                return Err(format!("artboard {} has an unusable viewport", board.id));
            }
            for node in &board.nodes {
                let mut problem = None;
                node.walk(&mut |node| {
                    ids.push(node.id);
                    if problem.is_none() {
                        problem = find_problem(node);
                    }
                });
                if let Some(problem) = problem {
                    return Err(problem);
                }
            }
        }
        ids.extend(self.components.iter().map(|c| c.id));
        let states = self.components.iter().flat_map(|c| &c.states);
        ids.extend(states.filter_map(|state| match state.state {
            State::Custom(id) => Some(id),
            _ => None,
        }));
        ids.extend(self.images.iter().map(|image| image.id));
        ids.extend(self.links.iter().map(|link| link.id));
        // Styles had no ids in old files.
        let styles = (self.colors.iter().map(|color| color.id))
            .chain(self.text_styles.iter().map(|style| style.id))
            .chain(self.effect_styles.iter().map(|style| style.id));
        ids.extend(styles.filter(|id| *id != 0));
        if self.components.iter().any(|c| c.states.is_empty()) {
            return Err("a component has no states".to_owned());
        }

        let unique: HashSet<Id> = ids.iter().copied().collect();
        if unique.len() != ids.len() {
            return Err("an id is used more than once".to_owned());
        }
        let highest = ids.iter().max().copied().unwrap_or(0);
        let next = highest
            .checked_add(1)
            .ok_or("ids are out of range".to_owned())?;
        self.next_id = self.next_id.max(next);
        self.number_styles();
        self.remove_dangling_references();
        Ok(())
    }
}

fn find_problem(node: &Node) -> Option<String> {
    let kind_ok = match &node.kind {
        NodeKind::Rectangle {
            corner_radii,
            smoothing,
        } => corner_radii
            .iter()
            .chain([smoothing])
            .all(|v| v.is_finite()),
        NodeKind::Ellipse { arc } => [arc.start, arc.sweep, arc.hole]
            .iter()
            .all(|v| v.is_finite()),
        NodeKind::Polygon { sides } => (3..=100).contains(sides),
        NodeKind::Star { points, inner } => (3..=100).contains(points) && inner.is_finite(),
        NodeKind::Path { path } => path.is_valid(),
        NodeKind::Text(text) => {
            text.font_size.is_finite()
                && text.font_size > 0.0
                && text.line_height.is_finite()
                && text.letter_spacing.is_finite()
                && text.has_valid_spans()
        }
        NodeKind::Group {
            layout: GroupLayout::Repeat { columns, rows, .. },
            ..
        } => columns.saturating_mul(*rows) <= 10_000,
        _ => true,
    };
    let look_ok = node.rotation.is_finite()
        && node.opacity.is_finite()
        && node.fills.iter().all(|fill| fill.is_valid())
        && node.strokes.iter().all(|stroke| stroke.is_valid())
        && node.effects.iter().all(|effect| effect.is_valid());
    let ok = node.bounds.is_valid() && kind_ok && look_ok;
    (!ok).then(|| format!("item {} ({}) has unusable values", node.id, node.name))
}

#[cfg(test)]
mod tests {
    use crate::model::fixtures;

    #[test]
    fn accepts_a_valid_document() {
        let mut document = fixtures::every_kind();
        let before = document.clone();
        assert_eq!(document.check_loaded(), Ok(()));
        assert_eq!(document, before);
    }

    #[test]
    fn rejects_duplicate_ids_and_bad_sizes() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0], [5.0, 5.0]]);
        document.node_mut(3).unwrap().id = 2;
        assert!(document.check_loaded().is_err());

        for width in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            let mut document = fixtures::rectangles(&[]);
            document.board_mut(1).unwrap().bounds.width = width;
            assert!(document.check_loaded().is_err(), "accepted {width}");
        }
    }

    #[test]
    fn repairs_the_id_counter() {
        let mut document = fixtures::rectangles(&[[0.0, 0.0]]);
        document.next_id = 0;
        document.check_loaded().unwrap();
        assert_eq!(document.allocate_id(), 3);
    }

    #[test]
    fn drops_links_to_deleted_items() {
        let mut document = fixtures::every_kind();
        let source = document.links[0].source;
        document.remove(source);
        document.remove_dangling_references();
        assert!(document.links.is_empty());
    }
}
