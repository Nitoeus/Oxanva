//! The rules for how one node looks.

use super::rules::{group, image, radius, text};
use super::*;

impl Writer<'_> {
    pub(super) fn look(&mut self, node: &Node, rules: &mut Vec<String>) {
        if !node.visible {
            rules.push("display: none".to_owned());
        }
        if node.rotation != 0.0 {
            rules.push(format!("transform: rotate({}deg)", number(node.rotation)));
        }
        if node.opacity < 1.0 {
            rules.push(format!("opacity: {}", number(node.opacity)));
        }
        if node.blend != BlendMode::Normal {
            rules.push(format!("mix-blend-mode: {}", node.blend.css()));
        }
        if self.is_drawn(node) {
            return;
        }
        let mut is_box = true;
        match &node.kind {
            NodeKind::Rectangle {
                corner_radii,
                smoothing,
            } => {
                self.simplified |= *smoothing > 0.0;
                rules.extend(radius(*corner_radii));
            }
            NodeKind::Ellipse { arc } if *arc == ArcShape::FULL => {
                rules.push("border-radius: 50%".to_owned());
            }
            NodeKind::Ellipse { .. }
            | NodeKind::Polygon { .. }
            | NodeKind::Star { .. }
            | NodeKind::Path { .. } => {
                is_box = false;
                // The shape also cuts off lines and shadows around it.
                let mut effects = node.shown_effects();
                self.simplified |= node.shown_strokes().next().is_some()
                    || effects.any(|effect| effect.kind.is_outside());
                if let Some(path) = shapes::outline(node) {
                    rules.push(format!("clip-path: path(\"{}\")", path_data(&path)));
                }
            }
            NodeKind::Line => is_box = false,
            NodeKind::Text(content) => {
                is_box = false;
                // Without the elements, rules can only style whole texts.
                self.simplified |= self.pages.is_none() && !content.spans.is_empty();
                self.text_color(node, rules);
                text(content, rules);
            }
            NodeKind::Image(content) => {
                if let Some(asset) = self.document.image(content.image) {
                    let url = format!("url(\"{}\")", image_file(asset));
                    image(content, &url, rules);
                }
            }
            NodeKind::Group { layout, mask, .. } => {
                is_box = false;
                group(node, *layout, *mask, rules);
            }
            NodeKind::Instance { .. } => is_box = false,
        }
        if node.has_fills() && !matches!(node.kind, NodeKind::Text(_)) {
            rules.extend(self.background(node));
        }
        if node.has_strokes() {
            self.strokes(node, rules);
        }
        self.effects(node, is_box, rules);
    }

    fn text_color(&mut self, node: &Node, rules: &mut Vec<String>) {
        let mut fills = node.shown_fills();
        if let (Some(fill), None) = (fills.next(), fills.next())
            && matches!(fill.paint, Paint::Solid(_))
        {
            rules.push(format!("color: {}", self.fill_color(fill)));
            return;
        }
        let background = self.background(node);
        if !background.is_empty() {
            rules.extend(background);
            rules.push("background-clip: text".to_owned());
        }
        rules.push("color: transparent".to_owned());
    }
}
