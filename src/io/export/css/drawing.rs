//! Shapes that rules cannot show, drawn inside their element.

use super::*;
use crate::io::export::svg;
use crate::model::EffectKind;
use crate::render::{ImageCache, Scene};

impl Writer<'_> {
    /// Whether the element of a node contains a drawing. Rules can clip a box
    /// to any shape, but that also cuts off lines and shadows around it.
    pub(super) fn is_drawn(&self, node: &Node) -> bool {
        let has_strokes = node.shown_strokes().next().is_some();
        let is_free_shape = match &node.kind {
            NodeKind::Line => return self.pages.is_some() && has_strokes,
            NodeKind::Ellipse { arc } => *arc != ArcShape::FULL,
            NodeKind::Polygon { .. } | NodeKind::Star { .. } | NodeKind::Path { .. } => true,
            _ => false,
        };
        let mut effects = node.shown_effects();
        let has_effects = effects.any(|effect| effect.kind != EffectKind::BackgroundBlur);
        self.pages.is_some() && is_free_shape && (has_strokes || has_effects)
    }

    /// The drawing of a node as HTML. Its ids start with the class, so they
    /// are unique on the page.
    pub(super) fn drawing(&mut self, class: &str, node: &Node) -> String {
        let scene = Scene {
            document: self.document,
            images: &ImageCache::default(),
        };
        let drawing = svg::inline(scene, node, &format!("{class}-"));
        // A blur behind the element would fill its whole box.
        self.simplified |= drawing.simplified || node.background_blur() > 0.0;
        drawing.text
    }
}
