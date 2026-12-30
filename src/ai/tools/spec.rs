//! Items as an AI writes them, and turning them into nodes.

mod build;
mod content;

pub use build::build;
pub use content::state;

use serde::Deserialize;
use serde_json::Value;

use crate::model::{
    Anchor, BlendMode, Bounds, Constraints, Direction, Document, GroupLayout, Id, Node, NodeKind,
    TextAlign, TextCase, VerticalAlign,
};
use crate::ops::resize;
use crate::text;

use super::look::{self, EffectSpec};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Line,
    Text,
    Svg,
    Group,
    Instance,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Corners {
    All(f32),
    Each([f32; 4]),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LayoutKind {
    Free,
    Stack,
    Grid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutSpec {
    #[serde(rename = "type")]
    kind: LayoutKind,
    direction: Option<Direction>,
    gap: Option<f32>,
    padding: Option<f32>,
    align: Option<TextAlign>,
    columns: Option<u32>,
    rows: Option<u32>,
}

impl LayoutSpec {
    fn layout(&self) -> GroupLayout {
        let gap = self.gap.unwrap_or(16.0);
        match self.kind {
            LayoutKind::Free => GroupLayout::Free,
            LayoutKind::Stack => GroupLayout::Stack {
                direction: self.direction.unwrap_or(Direction::Vertical),
                gap,
                padding: self.padding.unwrap_or(0.0),
                align: self.align.unwrap_or_default(),
            },
            LayoutKind::Grid => GroupLayout::Repeat {
                columns: self.columns.unwrap_or(3).max(1),
                rows: self.rows.unwrap_or(1).max(1),
                gap: [gap; 2],
                cell: [0.0; 2],
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverrideSpec {
    node: String,
    text: Option<String>,
    fill: Option<Value>,
}

/// A new item, or the changes to one that exists.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NodeSpec {
    #[serde(rename = "type")]
    pub kind: Option<Kind>,
    /// Only for changes.
    pub id: Option<Id>,
    /// Only for changes: another artboard or group to move to.
    pub parent: Option<Id>,
    /// Only for changes: the place among the siblings, from the bottom.
    pub index: Option<usize>,
    pub children: Vec<NodeSpec>,

    name: Option<String>,
    x: Option<f32>,
    y: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    rotation: Option<f32>,
    opacity: Option<f32>,
    blend: Option<BlendMode>,
    visible: Option<bool>,
    locked: Option<bool>,
    fixed: Option<bool>,
    anchor_x: Option<Anchor>,
    anchor_y: Option<Anchor>,
    fill: Option<Value>,
    stroke: Option<Value>,
    effects: Option<Vec<EffectSpec>>,

    corner_radius: Option<Corners>,
    smoothing: Option<f32>,
    sides: Option<u32>,
    points: Option<u32>,
    inner: Option<f32>,
    svg: Option<String>,
    layout: Option<LayoutSpec>,

    text: Option<String>,
    text_style: Option<String>,
    font_family: Option<String>,
    font_size: Option<f32>,
    font_weight: Option<u16>,
    line_height: Option<f32>,
    letter_spacing: Option<f32>,
    align: Option<TextAlign>,
    vertical_align: Option<VerticalAlign>,
    case: Option<TextCase>,
    italic: Option<bool>,
    underline: Option<bool>,
    strikethrough: Option<bool>,

    component: Option<Value>,
    state: Option<String>,
    overrides: Option<Vec<OverrideSpec>>,
}

impl NodeSpec {
    /// Gives a node everything that this describes.
    pub fn apply(&self, document: &Document, node: &mut Node) -> Result<(), String> {
        let set = |target: &mut f32, value: Option<f32>| *target = value.unwrap_or(*target);
        if let Some(name) = &self.name {
            node.name.clone_from(name);
        }
        set(&mut node.rotation, self.rotation);
        node.opacity = self.opacity.unwrap_or(node.opacity).clamp(0.0, 1.0);
        node.blend = self.blend.unwrap_or(node.blend);
        node.visible = self.visible.unwrap_or(node.visible);
        node.locked = self.locked.unwrap_or(node.locked);
        node.fixed = self.fixed.unwrap_or(node.fixed);
        self.apply_anchors(node);
        self.apply_look(document, node)?;
        self.apply_shape(document, node)?;
        self.apply_text(document, node)?;
        self.apply_bounds(node);
        Ok(())
    }

    fn apply_anchors(&self, node: &mut Node) {
        node.constraints = Constraints {
            horizontal: self.anchor_x.unwrap_or(node.constraints.horizontal),
            vertical: self.anchor_y.unwrap_or(node.constraints.vertical),
        };
    }

    fn apply_look(&self, document: &Document, node: &mut Node) -> Result<(), String> {
        if let Some(value) = &self.fill {
            let fill = look::fill(document, value)?;
            if !node.has_fills() {
                let hint = "groups, instances and lines have no fill; put a rectangle at the \
                            bottom of the group, use overrides, or use stroke";
                return Err(hint.into());
            }
            node.fills = fill.into_iter().collect();
        }
        if let Some(value) = &self.stroke {
            let stroke = look::stroke(document, value)?;
            if !node.has_strokes() {
                return Err("groups and instances have no stroke".into());
            }
            node.strokes = stroke.into_iter().collect();
        }
        if let Some(effects) = &self.effects {
            let effects = effects.iter().map(|effect| look::effect(document, effect));
            node.effects = effects.collect::<Result<_, _>>()?;
            node.effect_style = None;
        }
        Ok(())
    }

    fn apply_bounds(&self, node: &mut Node) {
        let mut bounds = Bounds::new(
            self.x.unwrap_or(node.bounds.x),
            self.y.unwrap_or(node.bounds.y),
            self.width.unwrap_or(node.bounds.width),
            self.height.unwrap_or(node.bounds.height),
        );
        match &mut node.kind {
            NodeKind::Line => bounds.height = 0.0,
            NodeKind::Text(content) => {
                // A given width wraps the text; without one the box follows it.
                content.auto_size &= self.width.is_none() && self.height.is_none();
                if !content.auto_size && self.height.is_none() {
                    let needed = text::shape(content, bounds.width).size[1];
                    bounds.height = bounds.height.max(needed);
                }
            }
            _ => {}
        }
        resize::set_bounds(node, bounds);
    }
}
