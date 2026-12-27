//! CSS export: one class per layer, positioned by its constraints.

mod paint;
mod rules;

use std::sync::Arc;

use crate::model::{
    Anchor, ArcShape, BlendMode, Color, Direction, Document, Gradient, GroupLayout, Id, Node,
    NodeKind, Paint, Stroke, StrokeAlign, TextAlign, TextCase, TextContent, VerticalAlign,
};
use crate::ops::components;
use crate::render::shapes;

use super::format::{UniqueNames, number, path_data, slug};
use super::{Content, image_file};

use paint::css_color;
use rules::{group, image, place, radius, text};

pub struct Css {
    pub text: String,
    /// Something looks different, because CSS has no exact counterpart.
    pub simplified: bool,
}

pub fn export(document: &Document, name: &str, content: &Content) -> Css {
    let mut writer = Writer {
        document,
        names: UniqueNames::default(),
        css: String::new(),
        simplified: false,
    };
    let root = slug(name, "artboard");
    match content {
        Content::Board(id) => {
            if let Some(board) = document.board(*id) {
                let size = [board.bounds.width, board.bounds.height];
                let mut rules = vec![
                    "position: relative".to_owned(),
                    format!("width: {}", px(size[0])),
                    format!("height: {}", px(size[1])),
                    "overflow: hidden".to_owned(),
                ];
                rules.extend(
                    board
                        .background
                        .map(|color| format!("background: {}", css_color(color))),
                );
                let root = writer.rule(&root, &rules);
                writer.children(&root, &board.nodes, size, false);
            }
        }
        Content::Nodes(ids) => {
            for id in ids {
                if let Some((node, size)) = with_parent_size(document, *id) {
                    writer.node("", node, size, false);
                }
            }
        }
    }
    Css {
        text: writer.css,
        simplified: writer.simplified,
    }
}

fn with_parent_size(document: &Document, id: Id) -> Option<(&Arc<Node>, [f32; 2])> {
    let size = document.container_size(document.container_of(id)?)?;
    Some((document.node(id)?, size))
}

struct Writer<'a> {
    document: &'a Document,
    names: UniqueNames,
    css: String,
    simplified: bool,
}

impl Writer<'_> {
    /// Writes a rule and returns the class name it got.
    fn rule(&mut self, class: &str, rules: &[String]) -> String {
        let class = self.names.get(class);
        self.css += &format!(".{class} {{\n");
        for rule in rules {
            self.css += &format!("  {rule};\n");
        }
        self.css += "}\n\n";
        class
    }

    fn children(&mut self, class: &str, nodes: &[Arc<Node>], size: [f32; 2], stacked: bool) {
        for node in nodes {
            self.node(class, node, size, stacked);
        }
    }

    fn node(&mut self, parent: &str, node: &Node, parent_size: [f32; 2], stacked: bool) {
        let own = slug(&node.name, "layer");
        let class = if parent.is_empty() {
            own
        } else {
            // Only the root is kept as a prefix, so names stay short.
            let root = parent.split("__").next().unwrap_or(parent);
            format!("{root}__{own}")
        };
        let mut rules = place(node, parent_size, stacked);
        self.look(node, &mut rules);
        let class = self.rule(&class, &rules);
        match &node.kind {
            NodeKind::Group {
                children, layout, ..
            } => {
                let stacked = matches!(layout, GroupLayout::Stack { .. });
                let size = match layout {
                    GroupLayout::Repeat { cell, .. } => *cell,
                    _ => node.size(),
                };
                self.children(&class, children, size, stacked);
            }
            NodeKind::Instance { .. } => {
                let children = components::expand(self.document, node);
                self.children(&class, &children, node.size(), false);
            }
            _ => {}
        }
    }

    fn look(&mut self, node: &Node, rules: &mut Vec<String>) {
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
                // Rules can only style whole elements.
                self.simplified |= !content.spans.is_empty();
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
        if !matches!(
            node.kind,
            NodeKind::Text(_) | NodeKind::Image(_) | NodeKind::Line
        ) {
            rules.extend(self.background(node));
        }
        self.strokes(node, rules);
        self.effects(node, is_box, rules);
    }

    fn text_color(&mut self, node: &Node, rules: &mut Vec<String>) {
        let mut fills = node.shown_fills();
        if let (Some(fill), None) = (fills.next(), fills.next())
            && matches!(fill.paint, Paint::Solid(_))
        {
            rules.push(format!("color: {}", css_color(fill.main_color())));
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
fn px(value: f32) -> String {
    let value = number(value);
    if value == "0" {
        value
    } else {
        format!("{value}px")
    }
}
