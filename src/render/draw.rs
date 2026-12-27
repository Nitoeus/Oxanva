//! Drawing of single nodes.

use std::sync::Arc;

use tiny_skia::{FillRule, IntRect, Mask, Pixmap, PixmapPaint, Transform};

use crate::model::{BlendMode, Effect, EffectKind, GroupLayout, Node, NodeKind};
use crate::ops::components;

use super::effects::scale_of;
use super::layer::Layer;
use super::{Scene, effects, paint, shapes};

impl Scene<'_> {
    /// Draws a node. `parent` maps the node's surroundings to pixels.
    pub fn draw_node(&self, target: &mut Pixmap, parent: Transform, node: &Node) {
        if !node.visible || node.opacity <= 0.0 {
            return;
        }
        let transform = parent.pre_concat(node.transform());
        let blur = node.background_blur();
        if blur > 0.0 {
            blur_behind(target, transform, node, blur);
        }
        let is_own = |effect: &&Effect| effect.kind != EffectKind::BackgroundBlur;
        let effects: Vec<Effect> = node.shown_effects().filter(is_own).copied().collect();
        let has_effects = !effects.is_empty();
        let is_plain = node.opacity >= 1.0 && node.blend == BlendMode::Normal;
        if is_plain && !has_effects && !paint::mixes_inside(node) {
            self.draw_content(target, transform, node);
            return;
        }

        let reach = effects::reach(effects.iter()) * scale_of(transform);
        let area = self.visual_bounds(node).transformed(transform);
        let Some(mut layer) = Layer::new(target, area, reach.ceil()) else {
            return;
        };
        let inner = layer.transform(transform);
        self.draw_content(&mut layer.pixels, inner, node);
        if has_effects {
            effects::apply(&mut layer.pixels, inner, &effects);
        }
        layer.draw_to(target, node.opacity, node.blend);
    }

    fn draw_content(&self, target: &mut Pixmap, transform: Transform, node: &Node) {
        match &node.kind {
            NodeKind::Group {
                children,
                layout: GroupLayout::Free,
                mask: true,
            } => self.draw_masked(target, transform, node, children),
            NodeKind::Group {
                children, layout, ..
            } => {
                for [dx, dy] in layout.offsets() {
                    let cell = transform.pre_translate(dx, dy);
                    for child in children {
                        self.draw_node(target, cell, child);
                    }
                }
            }
            NodeKind::Instance { .. } => {
                for child in components::expand(self.document, node) {
                    self.draw_node(target, transform, &child);
                }
            }
            NodeKind::Image(content) => {
                let image = self.document.image(content.image);
                self.images
                    .draw(target, transform, node.size(), content, image);
                self.draw_strokes(target, transform, node);
            }
            _ => {
                self.draw_fills(target, transform, node);
                self.draw_strokes(target, transform, node);
            }
        }
    }
    fn draw_masked(
        &self,
        target: &mut Pixmap,
        transform: Transform,
        node: &Node,
        children: &[Arc<Node>],
    ) {
        let Some((shape, content)) = children.split_first() else {
            return;
        };
        let area = self.visual_bounds(node).transformed(transform);
        let Some(mut layer) = Layer::new(target, area, 0.0) else {
            return;
        };
        let Some(mut cutout) = layer.blank() else {
            return;
        };
        let inner = layer.transform(transform);
        self.draw_node(&mut cutout.pixels, inner, shape);
        for child in content {
            self.draw_node(&mut layer.pixels, inner, child);
        }
        layer.cut(&cutout.pixels);
        layer.draw_to(target, 1.0, BlendMode::Normal);
    }
}

/// Blurs what is already drawn inside the node's shape.
fn blur_behind(
    target: &mut Pixmap,
    transform: Transform,
    node: &Node,
    strength: f32,
) -> Option<()> {
    let [width, height] = node.size();
    let path =
        shapes::outline(node).or_else(|| shapes::rounded_rectangle(width, height, [0.0; 4]))?;
    let sigma = strength * scale_of(transform);
    let area = node
        .local_box()
        .transformed(transform)
        .expanded(sigma * 3.0 + 1.0);
    let left = area.x.floor().max(0.0) as i32;
    let top = area.y.floor().max(0.0) as i32;
    let right = (area.right().ceil() as i32).min(target.width() as i32);
    let bottom = (area.bottom().ceil() as i32).min(target.height() as i32);
    let rect = IntRect::from_ltrb(left, top, right, bottom)?;
    let mut patch = target.as_ref().clone_rect(rect)?;
    effects::blur(&mut patch, sigma);
    let mut mask = Mask::new(patch.width(), patch.height())?;
    let inner = transform.post_translate(-left as f32, -top as f32);
    mask.fill_path(&path, FillRule::Winding, true, inner);
    patch.apply_mask(&mask);
    let paint = PixmapPaint::default();
    target.draw_pixmap(
        left,
        top,
        patch.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    Some(())
}
