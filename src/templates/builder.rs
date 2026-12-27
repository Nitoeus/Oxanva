//! Short helpers for describing layouts in code.

use std::sync::Arc;

use crate::model::{
    Action, Anchor, Artboard, Bounds, Color, Component, ComponentState, Constraints, Document,
    Effect, Gradient, GroupLayout, Id, Link, NamedColor, Node, NodeKind, Override, Paint, State,
    Stroke, StrokeAlign, TextAlign, TextContent, Transition, Trigger,
};

pub struct Builder<'a> {
    pub document: &'a mut Document,
}

pub type Rect = [f32; 4];

pub fn vertical(from: u32, to: u32) -> Paint {
    let mut gradient = Gradient::between(Color::rgb(from), Color::rgb(to));
    gradient.angle = 180.0;
    Paint::Linear(gradient)
}

pub fn solid(color: u32) -> Paint {
    Paint::Solid(Color::rgb(color))
}

/// A color with an opacity from 0 to 255.
pub fn glass(color: u32, alpha: u8) -> Paint {
    Paint::Solid(Color::rgb(color).with_alpha(alpha))
}

/// Chained changes for nodes that were just made.
pub trait NodeExt: Sized {
    fn with(self, change: impl FnOnce(&mut Node)) -> Self;

    fn anchored(self, horizontal: Anchor, vertical: Anchor) -> Self {
        self.with(|node| {
            node.constraints = Constraints {
                horizontal,
                vertical,
            };
        })
    }

    fn bordered(self, color: u32, alpha: u8, width: f32) -> Self {
        self.with(|node| {
            node.strokes = vec![Stroke {
                align: StrokeAlign::Inside,
                ..Stroke::new(Color::rgb(color).with_alpha(alpha), width)
            }];
        })
    }

    /// Blurs what is behind the node, like frosted glass.
    fn frosted(self, blur: f32) -> Self {
        self.with(|node| node.effects.push(Effect::background_blur(blur)))
    }

    fn shadowed(self, alpha: u8, y: f32, blur: f32) -> Self {
        self.with(|node| {
            let color = Color::BLACK.with_alpha(alpha);
            node.effects.push(Effect::shadow(color, [0.0, y], blur));
        })
    }
}

impl NodeExt for Node {
    fn with(mut self, change: impl FnOnce(&mut Node)) -> Self {
        change(&mut self);
        self
    }
}

impl Builder<'_> {
    pub fn node(&mut self, name: &str, [x, y, w, h]: Rect, kind: NodeKind, fill: Paint) -> Node {
        let id = self.document.allocate_id();
        let mut node = Node::new(id, name, Bounds::new(x, y, w, h), kind);
        node.set_fill(fill);
        node
    }

    pub fn rect(&mut self, name: &str, area: Rect, radius: f32, fill: Paint) -> Node {
        self.node(name, area, NodeKind::rectangle([radius; 4]), fill)
    }

    pub fn ellipse(&mut self, name: &str, area: Rect, fill: Paint) -> Node {
        self.node(name, area, NodeKind::ELLIPSE, fill)
    }

    pub fn text(
        &mut self,
        text: &str,
        [x, y]: [f32; 2],
        size: f32,
        weight: u16,
        color: u32,
    ) -> Node {
        let mut content = TextContent::new(text, size);
        content.font_weight = weight;
        let area = [x, y, 10.0, size * content.line_height];
        self.node(text, area, NodeKind::Text(content), solid(color))
    }

    /// Text centered in a box of a fixed width.
    pub fn centered(&mut self, text: &str, area: Rect, size: f32, weight: u16, color: u32) -> Node {
        let mut content = TextContent::new(text, size);
        content.font_weight = weight;
        content.align = TextAlign::Center;
        content.auto_size = false;
        self.node(text, area, NodeKind::Text(content), solid(color))
    }

    /// Wrapped text in a box of a fixed width.
    pub fn paragraph(&mut self, text: &str, area: Rect, size: f32, color: u32) -> Node {
        let mut content = TextContent::new(text, size);
        content.line_height = 1.5;
        content.auto_size = false;
        self.node(text, area, NodeKind::Text(content), solid(color))
    }

    /// Children keep the coordinates they were given.
    pub fn group(&mut self, name: &str, children: Vec<Node>) -> Node {
        self.group_with(name, children, GroupLayout::Free, false)
    }

    pub fn group_with(
        &mut self,
        name: &str,
        children: Vec<Node>,
        layout: GroupLayout,
        mask: bool,
    ) -> Node {
        let bounds = Bounds::union_all(children.iter().map(|child| child.bounds));
        let bounds = bounds.unwrap_or_default();
        let children = children.into_iter().map(|mut child| {
            child.bounds = child.bounds.translated(-bounds.x, -bounds.y);
            Arc::new(child)
        });
        let kind = NodeKind::Group {
            children: children.collect(),
            layout,
            mask,
        };
        let id = self.document.allocate_id();
        Node::new(id, name, bounds, kind)
    }

    pub fn board(&mut self, name: &str, area: Rect, background: u32, nodes: Vec<Node>) -> Artboard {
        let [x, y, w, h] = area;
        let id = self.document.allocate_id();
        let mut board = Artboard::new(id, name, Bounds::new(x, y, w, h));
        board.background = Some(Color::rgb(background));
        board.nodes = nodes.into_iter().map(Arc::new).collect();
        board
    }

    /// Adds a component with one entry per state.
    pub fn component(
        &mut self,
        name: &str,
        [width, height]: [f32; 2],
        states: Vec<(State, Vec<Node>)>,
    ) -> Id {
        let id = self.document.allocate_id();
        let mut y = 0.0;
        let states = states
            .into_iter()
            .map(|(state, nodes)| {
                let board = self.document.allocate_id();
                let bounds = Bounds::new(0.0, y, width, height);
                y += height + 80.0;
                let mut board = Artboard::new(board, name, bounds);
                board.background = None;
                board.nodes = nodes.into_iter().map(Arc::new).collect();
                ComponentState {
                    state,
                    name: None,
                    board: Arc::new(board),
                }
            })
            .collect();
        self.document.components.push(Arc::new(Component {
            id,
            name: name.to_owned(),
            states,
        }));
        id
    }

    /// A copy of a component whose layer `Label` says `text`.
    pub fn instance(&mut self, component: Id, text: &str, [x, y, w, h]: Rect) -> Node {
        let kind = NodeKind::Instance {
            component,
            state: State::Default,
            overrides: vec![Override {
                node: "Label".to_owned(),
                text: Some(text.to_owned()),
                fill: None,
            }],
        };
        let id = self.document.allocate_id();
        Node::new(id, text, Bounds::new(x, y, w, h), kind)
    }

    pub fn link(&mut self, source: Id, trigger: Trigger, action: Action, transition: Transition) {
        let id = self.document.allocate_id();
        self.document.links.push(Link {
            id,
            source,
            trigger,
            action,
            transition,
            duration_ms: 300,
        });
    }

    /// Adds colors to the palette unless they are there already.
    pub fn palette(&mut self, colors: &[(&str, u32)]) {
        for (name, color) in colors {
            let color = Color::rgb(*color);
            if !self.document.colors.iter().any(|c| c.color == color) {
                let name = (*name).to_owned();
                let id = self.document.allocate_id();
                self.document.colors.push(NamedColor { id, name, color });
            }
        }
    }
}

/// Stretches a label across its button when the button is resized.
pub fn stretched(node: Node) -> Node {
    node.anchored(Anchor::Stretch, Anchor::Center)
}

/// Follows all four edges.
pub fn filling(node: Node) -> Node {
    node.anchored(Anchor::Stretch, Anchor::Stretch)
}
