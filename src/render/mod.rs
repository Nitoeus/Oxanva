//! CPU renderer. The canvas, the preview and every pixel export draw through
//! it, so all of them show exactly the same picture.

mod convert;
mod draw;
mod effects;
mod images;
mod layer;
mod paint;
pub mod shapes;

use std::sync::Arc;

use tiny_skia::{Pixmap, Transform};

use crate::model::{
    Artboard, BlendMode, Bounds, Document, EffectKind, GroupLayout, Id, Node, NodeKind,
};
use crate::ops::components;

pub use effects::reach;
pub use images::{ImageCache, decode, fitted, nine_slice_spans, source_rect, straight_rgba};
pub use paint::{mixes_inside, path_box};

/// Longest side of an exported picture, in pixels.
pub const MAX_SIDE: f32 = 16_384.0;

/// A document together with the decoded images needed to draw it.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub document: &'a Document,
    pub images: &'a ImageCache,
}

impl Scene<'_> {
    /// Draws an artboard with its background. `transform` maps artboard
    /// coordinates to pixels.
    pub fn draw_board(&self, target: &mut Pixmap, transform: Transform, board: &Artboard) {
        self.draw_board_below(target, transform, board, board.nodes.len());
    }

    /// Draws the background and only the lowest `count` nodes.
    pub fn draw_board_below(
        &self,
        target: &mut Pixmap,
        transform: Transform,
        board: &Artboard,
        count: usize,
    ) {
        if let Some(color) = board.background {
            paint::fill_box(target, transform, board.bounds, color);
        }
        for node in board.nodes.iter().take(count) {
            self.draw_node(target, transform, node);
        }
    }

    pub fn board_picture(&self, board: &Artboard, scale: f32) -> Option<Pixmap> {
        let mut target = new_pixmap(board.bounds.width, board.bounds.height, scale)?;
        self.draw_board(&mut target, Transform::from_scale(scale, scale), board);
        Some(target)
    }

    /// Draws nodes on a transparent background, cropped to what is visible.
    pub fn nodes_picture(&self, ids: &[Id], scale: f32) -> Option<Pixmap> {
        let area = self.nodes_area(ids)?;
        let mut target = new_pixmap(area.width, area.height, scale)?;
        let origin = Transform::from_scale(scale, scale).pre_translate(-area.x, -area.y);
        for id in ids {
            let container = self.document.container_of(*id)?;
            let transform = origin.pre_concat(self.document.container_transform(container)?);
            self.draw_node(&mut target, transform, self.document.node(*id)?);
        }
        Some(target)
    }

    /// Canvas box around nodes including strokes and shadows, on whole units.
    pub fn nodes_area(&self, ids: &[Id]) -> Option<Bounds> {
        let boxes = ids.iter().filter_map(|id| {
            let transform = self.document.node_transform(*id)?;
            Some(
                self.visual_bounds(self.document.node(*id)?)
                    .transformed(transform),
            )
        });
        let area = Bounds::union_all(boxes)?;
        let (x, y) = ((area.x + 0.01).floor(), (area.y + 0.01).floor());
        let right = (area.right() - 0.01).ceil();
        let bottom = (area.bottom() - 0.01).ceil();
        Some(Bounds::new(x, y, right - x, bottom - y))
    }

    /// Everything a node paints, in its own coordinates.
    pub fn visual_bounds(&self, node: &Node) -> Bounds {
        let children_box = |children: &[Arc<Node>]| {
            let boxes = children
                .iter()
                .filter(|child| child.visible)
                .map(|child| self.visual_bounds(child).transformed(child.transform()));
            Bounds::union_all(boxes).unwrap_or(node.local_box())
        };
        let mut bounds = match &node.kind {
            NodeKind::Group {
                children,
                layout,
                mask,
            } => {
                let shown = if *mask {
                    &children[..children.len().min(1)]
                } else {
                    children
                };
                let cell = children_box(shown);
                match layout {
                    GroupLayout::Repeat { .. } => {
                        let [dx, dy] = layout.offsets().pop().unwrap_or_default();
                        cell.union(&cell.translated(dx, dy))
                    }
                    GroupLayout::Free | GroupLayout::Stack { .. } => cell,
                }
            }
            NodeKind::Instance { .. } => children_box(&components::expand(self.document, node)),
            // Accents and slanted letters may leave the text box.
            NodeKind::Text(content) => node.local_box().expanded(content.largest_size() * 0.4),
            _ => node.local_box(),
        };
        let strokes = node.shown_strokes().map(|stroke| stroke.outset());
        bounds = bounds.expanded(strokes.fold(0.0, f32::max));
        let shape = bounds;
        for effect in node.shown_effects().filter(|e| e.kind.is_outside()) {
            let [dx, dy] = effect.shift();
            bounds = bounds.union(&shape.translated(dx, dy).expanded(effect.reach()));
        }
        let blurs = node
            .shown_effects()
            .filter(|effect| effect.kind == EffectKind::LayerBlur);
        bounds.expanded(blurs.map(|effect| effect.reach()).sum())
    }
}

/// Whether a node, or something in it, shows what is behind it in a changed
/// form.
pub fn depends_on_backdrop(document: &Document, node: &Node) -> bool {
    any_node(document, node, |node| {
        node.background_blur() > 0.0 || node.blend != BlendMode::Normal
    })
}

pub fn has_background_blur(document: &Document, node: &Node) -> bool {
    any_node(document, node, |node| node.background_blur() > 0.0)
}

/// Tests a node and everything in it, including the content of components.
fn any_node(document: &Document, node: &Node, test: fn(&Node) -> bool) -> bool {
    let mut found = false;
    node.walk(&mut |node| {
        found = found
            || test(node)
            || matches!(node.kind, NodeKind::Instance { .. })
                && components::expand(document, node)
                    .iter()
                    .any(|child| any_node(document, child, test));
    });
    found
}

fn new_pixmap(width: f32, height: f32, scale: f32) -> Option<Pixmap> {
    let side = |length: f32| {
        let pixels = (length * scale - 0.01).ceil().max(1.0);
        (pixels <= MAX_SIDE).then_some(pixels as u32)
    };
    Pixmap::new(side(width)?, side(height)?)
}

#[cfg(test)]
mod tests;
