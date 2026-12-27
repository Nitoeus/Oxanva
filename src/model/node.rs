mod kind;

pub use kind::{ArcShape, Direction, GroupLayout, ImageContent, NodeKind, Scroll};

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiny_skia::Transform;

use super::{BlendMode, Bounds, Color, Constraints, Effect, EffectKind, Fill, Id, Paint, Stroke};

/// One item on an artboard or inside a group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: Id,
    pub name: String,
    #[serde(default = "super::yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    /// Relative to the parent's top-left corner, before rotation.
    pub bounds: Bounds,
    /// Degrees clockwise around the center of `bounds`.
    #[serde(default)]
    pub rotation: f32,
    /// 0.0 (transparent) to 1.0 (opaque).
    #[serde(default = "super::one")]
    pub opacity: f32,
    /// How the node mixes with what is behind it.
    #[serde(default)]
    pub blend: BlendMode,
    /// Bottom to top.
    #[serde(default)]
    pub fills: Vec<Fill>,
    /// Bottom to top.
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    /// Bottom to top.
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// The effect style that `effects` follows.
    #[serde(default)]
    pub effect_style: Option<Id>,
    /// Directions in which the prototype can move the content of a mask.
    #[serde(default)]
    pub scroll: Scroll,
    /// Stays where it is while the artboard scrolls in the prototype.
    #[serde(default)]
    pub fixed: bool,
    #[serde(default)]
    pub constraints: Constraints,
    pub kind: NodeKind,
}

impl Node {
    pub fn new(id: Id, name: &str, bounds: Bounds, kind: NodeKind) -> Self {
        Self {
            id,
            name: name.to_owned(),
            visible: true,
            locked: false,
            bounds,
            rotation: 0.0,
            opacity: 1.0,
            blend: BlendMode::Normal,
            fills: Vec::new(),
            strokes: Vec::new(),
            effects: Vec::new(),
            effect_style: None,
            scroll: Scroll::default(),
            fixed: false,
            constraints: Constraints::default(),
            kind,
        }
    }

    /// Replaces every fill by one.
    pub fn set_fill(&mut self, paint: Paint) {
        self.fills = vec![Fill::new(paint)];
    }

    /// Whether the kind of node can be filled.
    pub fn has_fills(&self) -> bool {
        !matches!(
            self.kind,
            NodeKind::Image(_)
                | NodeKind::Group { .. }
                | NodeKind::Instance { .. }
                | NodeKind::Line
        )
    }

    /// Whether the kind of node can have an outline.
    pub fn has_strokes(&self) -> bool {
        !matches!(
            self.kind,
            NodeKind::Group { .. } | NodeKind::Instance { .. }
        )
    }

    /// The fill or line that gives the node its color.
    pub fn main_fill(&self) -> Option<&Fill> {
        if self.has_fills() {
            self.fills.last()
        } else {
            self.strokes.last().map(|stroke| &stroke.fill)
        }
    }

    /// Gives the node a color that follows a palette color if `style` is set.
    pub fn set_main_color(&mut self, color: Color, style: Option<Id>) {
        if self.has_fills() && self.fills.is_empty() {
            self.fills.push(Fill::solid(color));
        }
        let fill = if self.has_fills() {
            self.fills.last_mut()
        } else {
            self.strokes.last_mut().map(|stroke| &mut stroke.fill)
        };
        if let Some(fill) = fill {
            fill.paint = Paint::Solid(color);
            fill.style = style;
        }
    }

    pub fn shown_fills(&self) -> impl DoubleEndedIterator<Item = &Fill> {
        self.fills.iter().filter(|fill| fill.is_shown())
    }

    pub fn shown_strokes(&self) -> impl DoubleEndedIterator<Item = &Stroke> {
        self.strokes.iter().filter(|stroke| stroke.is_shown())
    }

    pub fn shown_effects(&self) -> impl DoubleEndedIterator<Item = &Effect> {
        self.effects.iter().filter(|effect| effect.is_shown())
    }

    /// Strength of the blur behind the node; 0 without one.
    pub fn background_blur(&self) -> f32 {
        self.shown_effects()
            .filter(|effect| effect.kind == EffectKind::BackgroundBlur)
            .map(|effect| effect.size)
            .fold(0.0, f32::max)
    }

    /// Whether the node looks like nothing more than its content.
    pub fn is_plain(&self) -> bool {
        self.opacity >= 1.0 && self.blend == BlendMode::Normal && self.effects.is_empty()
    }

    pub fn children(&self) -> &[Arc<Node>] {
        match &self.kind {
            NodeKind::Group { children, .. } => children,
            _ => &[],
        }
    }

    pub fn size(&self) -> [f32; 2] {
        [self.bounds.width, self.bounds.height]
    }

    /// The node's own box, in its own coordinates.
    pub fn local_box(&self) -> Bounds {
        Bounds::new(0.0, 0.0, self.bounds.width, self.bounds.height)
    }

    /// Maps the node's own coordinates to its parent's.
    pub fn transform(&self) -> Transform {
        let [width, height] = self.size();
        Transform::from_translate(self.bounds.x, self.bounds.y).pre_concat(
            Transform::from_rotate_at(self.rotation, width / 2.0, height / 2.0),
        )
    }

    /// Calls `visit` for this node and everything inside it.
    pub fn walk(&self, visit: &mut impl FnMut(&Node)) {
        visit(self);
        for child in self.children() {
            child.walk(visit);
        }
    }
}
