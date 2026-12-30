//! CSS export: one class per layer, positioned by its constraints. The
//! elements for the HTML export are written along the way, so both agree.

mod drawing;
mod fluid;
mod letters;
mod look;
mod paint;
mod rules;

use std::collections::HashMap;
use std::sync::Arc;

use tiny_skia::Transform;

use crate::model::{
    Action, Anchor, ArcShape, Artboard, BlendMode, Bounds, Color, Direction, Document, Gradient,
    GroupLayout, Id, Node, NodeKind, Paint, StrokeAlign, TextAlign, TextCase, TextContent, Trigger,
    VerticalAlign,
};
use crate::ops::components;
use crate::render::shapes;

use super::format::{UniqueNames, matrix, number, path_data, slug};
use super::{Content, html, image_file};

use fluid::Fluid;
use paint::css_color;
use rules::place;

/// Pages that links can open, by artboard.
pub type Pages = HashMap<Id, String>;

pub struct Css {
    pub text: String,
    /// The HTML elements that the rules belong to.
    pub body: String,
    /// The width that phones have to use, unless the page fits any width.
    pub viewport: Option<f32>,
    /// What is seen around the page.
    pub background: Option<String>,
    /// Something looks different, because CSS has no exact counterpart.
    pub simplified: bool,
}

/// With `pages`, the rules are meant for the elements in `body`. Without, they
/// have to do on their own.
pub fn export(document: &Document, name: &str, content: &Content, pages: Option<&Pages>) -> Css {
    let mut writer = Writer {
        document,
        pages,
        names: UniqueNames::default(),
        shared: shared_colors(document),
        css: String::new(),
        body: html::Body::default(),
        is_in_link: false,
        simplified: false,
    };
    let (mut viewport, mut background) = (None, None);
    let root = slug(name, "artboard");
    match content {
        Content::Board(id) => {
            if let Some(board) = document.board(*id) {
                let size = [board.bounds.width, board.bounds.height];
                // Rules on their own are for a part of some page.
                let fluid = pages.and_then(|_| Fluid::of(board));
                let mut rules = vec!["position: relative".to_owned()];
                rules.extend(match &fluid {
                    Some(fluid) => fluid.rules(size[1]),
                    None => vec![
                        format!("width: {}", px(size[0])),
                        format!("height: {}", px(size[1])),
                    ],
                });
                if pages.is_some() {
                    rules.push("margin: 0 auto".to_owned());
                }
                rules.push("overflow: hidden".to_owned());
                background = board.background.map(css_color);
                rules.extend(
                    background
                        .iter()
                        .map(|color| format!("background: {color}")),
                );
                let nodes = match &fluid {
                    Some(fluid) => fluid.adapt(board),
                    None => board.nodes.clone(),
                };
                let root = writer.rule(&root, &rules);
                writer.body.open("div", &[("class", &root)]);
                writer.children(&root, &nodes, size, false);
                writer.body.close("div");
                viewport = fluid.map_or(Some(size[0]), |fluid| fluid.viewport());
            }
        }
        Content::Nodes(ids) => {
            let boxes = ids.iter().filter_map(|id| document.canvas_bounds(*id));
            let area = Bounds::union_all(boxes).unwrap_or(Bounds::new(0.0, 0.0, 0.0, 0.0));
            let origin = Transform::from_translate(-area.x, -area.y);
            for id in ids {
                if let Some((node, size, place)) = with_surroundings(document, *id) {
                    // The rules expect a parent of the original size.
                    let style = format!(
                        "position: absolute; left: 0; top: 0; width: {}; height: {}; \
                         transform-origin: 0 0; transform: matrix({})",
                        px(size[0]),
                        px(size[1]),
                        matrix(origin.pre_concat(place)).join(", ")
                    );
                    writer.body.open("div", &[("style", &style)]);
                    writer.node("", node, size, false);
                    writer.body.close("div");
                }
            }
            viewport = Some(area.width);
        }
    }
    Css {
        text: writer.root_rule() + &writer.css,
        body: writer.body.into_text(),
        viewport,
        background,
        simplified: writer.simplified,
    }
}

/// A node with the size and the place of its container.
fn with_surroundings(document: &Document, id: Id) -> Option<(&Arc<Node>, [f32; 2], Transform)> {
    let container = document.container_of(id)?;
    let size = document.container_size(container)?;
    let place = document.container_transform(container)?;
    Some((document.node(id)?, size, place))
}

/// A palette color that becomes a variable once something uses it.
struct SharedColor {
    id: Id,
    name: String,
    color: Color,
    is_used: bool,
}

/// Names depend on the whole palette, so they are the same in every file.
fn shared_colors(document: &Document) -> Vec<SharedColor> {
    let mut names = UniqueNames::default();
    let shared = document.colors.iter().map(|named| SharedColor {
        id: named.id,
        name: format!("--{}", names.get(&slug(&named.name, "color"))),
        color: named.color,
        is_used: false,
    });
    shared.collect()
}

struct Writer<'a> {
    document: &'a Document,
    pages: Option<&'a Pages>,
    names: UniqueNames,
    shared: Vec<SharedColor>,
    css: String,
    body: html::Body,
    is_in_link: bool,
    simplified: bool,
}

impl Writer<'_> {
    /// The variables for the palette colors in use.
    fn root_rule(&self) -> String {
        let used = self.shared.iter().filter(|shared| shared.is_used);
        let lines: String = used
            .map(|shared| format!("  {}: {};\n", shared.name, css_color(shared.color)))
            .collect();
        if lines.is_empty() {
            lines
        } else {
            format!(":root {{\n{lines}}}\n\n")
        }
    }

    /// The page that opens with a click. Like in the prototype, only the first
    /// link counts.
    fn link(&self, node: &Node) -> Option<&str> {
        let mut links = self.document.links.iter();
        let link = links.find(|l| l.source == node.id && l.trigger == Trigger::Click)?;
        match link.action {
            Action::Navigate(board) => self.pages?.get(&board).map(String::as_str),
            _ => None,
        }
    }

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
        let mut attributes = vec![("class", class.as_str())];
        let link = self.link(node).map(str::to_owned);
        // Links cannot contain each other.
        self.simplified |= link.is_some() && self.is_in_link;
        let link = link.filter(|_| !self.is_in_link);
        let tag = if link.is_some() { "a" } else { "div" };
        attributes.extend(link.as_deref().map(|link| ("href", link)));
        self.is_in_link |= link.is_some();
        match &node.kind {
            NodeKind::Text(content) => {
                if content.turkish {
                    attributes.push(("lang", "tr"));
                }
                let text = self.letters(&class, content);
                self.body.leaf(tag, &attributes, &text);
            }
            NodeKind::Group { .. } | NodeKind::Instance { .. } => {
                self.body.open(tag, &attributes);
                self.content(&class, node);
                self.body.close(tag);
            }
            NodeKind::Image(_) => {
                attributes.extend([("role", "img"), ("aria-label", &node.name)]);
                self.body.leaf(tag, &attributes, "");
            }
            _ if self.is_drawn(node) => {
                let drawing = self.drawing(&class, node);
                self.body.leaf(tag, &attributes, &drawing);
            }
            _ => self.body.leaf(tag, &attributes, ""),
        }
        if link.is_some() {
            self.is_in_link = false;
        }
    }

    /// Everything inside a group or an instance.
    fn content(&mut self, class: &str, node: &Node) {
        let NodeKind::Group {
            children,
            layout,
            mask,
        } = &node.kind
        else {
            let children = components::expand(self.document, node);
            self.children(class, &children, node.size(), false);
            return;
        };
        let start = self.body.position();
        match layout {
            GroupLayout::Repeat {
                columns,
                rows,
                cell,
                ..
            } => {
                let inner = self.rule(&format!("{class}-cell"), &["position: relative".to_owned()]);
                self.body.open("div", &[("class", &inner)]);
                self.children(class, children, *cell, false);
                self.body.close("div");
                let count = columns.saturating_mul(*rows);
                self.body.repeat_from(start, count as usize);
            }
            GroupLayout::Free if *mask => {
                let (shape, others) = children.split_at(children.len().min(1));
                self.children(class, shape, node.size(), false);
                // The group itself cuts off the others.
                self.body.drop_from(start);
                self.children(class, others, node.size(), false);
            }
            GroupLayout::Free => self.children(class, children, node.size(), false),
            GroupLayout::Stack { .. } => self.children(class, children, node.size(), true),
        }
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
