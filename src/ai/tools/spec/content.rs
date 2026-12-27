//! The parts of an item that only some kinds have.

use serde_json::Value;

use crate::model::{
    Component, Document, GroupLayout, Id, Node, NodeKind, Override, State, TextContent,
};

use super::super::look;
use super::{Corners, NodeSpec};

/// Fails if a field was given that the node does not have.
fn only(is_given: bool, owner: &str) -> Result<(), String> {
    if is_given {
        Err(format!("only {owner} can have this"))
    } else {
        Ok(())
    }
}

/// Finds a component by its id or name.
pub fn component<'a>(document: &'a Document, value: &Value) -> Result<&'a Component, String> {
    let mut components = document.components.iter();
    let found = components.find(|component| match value {
        Value::String(name) => component.name == *name,
        _ => value.as_u64() == Some(component.id),
    });
    found
        .map(|component| &**component)
        .ok_or_else(|| format!("there is no component {value}"))
}

/// Finds a state by its fixed name or the name of a variant.
pub fn state(component: &Component, name: &str) -> Result<State, String> {
    let fixed = match name {
        "default" => Some(State::Default),
        "hover" => Some(State::Hover),
        "pressed" => Some(State::Pressed),
        "disabled" => Some(State::Disabled),
        _ => None,
    };
    let mut states = component.states.iter();
    let known = states.find(|entry| match fixed {
        Some(state) => entry.state == state,
        None => entry.name.as_deref() == Some(name),
    });
    known.map(|entry| entry.state).ok_or_else(|| {
        format!(
            "the component {} has no state '{name}'; add it first",
            component.name
        )
    })
}

impl NodeSpec {
    pub(super) fn apply_shape(&self, document: &Document, node: &mut Node) -> Result<(), String> {
        match &mut node.kind {
            NodeKind::Rectangle {
                corner_radii,
                smoothing,
            } => {
                match self.corner_radius {
                    Some(Corners::All(radius)) => *corner_radii = [radius; 4],
                    Some(Corners::Each(radii)) => *corner_radii = radii,
                    None => {}
                }
                *smoothing = self.smoothing.unwrap_or(*smoothing);
            }
            _ => only(self.corner_radius.is_some(), "rectangles")?,
        }
        match &mut node.kind {
            NodeKind::Polygon { sides } => *sides = self.sides.unwrap_or(*sides),
            _ => only(self.sides.is_some(), "polygons")?,
        }
        match &mut node.kind {
            NodeKind::Star { points, inner } => {
                *points = self.points.unwrap_or(*points);
                *inner = self.inner.unwrap_or(*inner);
            }
            _ => only(self.points.is_some() || self.inner.is_some(), "stars")?,
        }
        match &mut node.kind {
            NodeKind::Group { layout, mask, .. } => {
                if let Some(spec) = &self.layout {
                    let new = spec.layout();
                    if *mask && new != GroupLayout::Free {
                        return Err("masks and scroll areas have no layout".into());
                    }
                    *layout = new;
                }
            }
            _ => only(self.layout.is_some(), "groups")?,
        }
        self.apply_instance(document, node)
    }

    fn apply_instance(&self, document: &Document, node: &mut Node) -> Result<(), String> {
        let NodeKind::Instance {
            component: id,
            state: shown,
            overrides,
        } = &mut node.kind
        else {
            let is_given = self.component.is_some() || self.state.is_some();
            return only(is_given || self.overrides.is_some(), "instances");
        };
        if let Some(value) = &self.component {
            *id = component(document, value)?.id;
        }
        if let Some(name) = &self.state {
            *shown = state(component(document, &Value::from(*id))?, name)?;
        }
        for change in self.overrides.iter().flatten() {
            if !has_node(document, *id, &change.node) {
                return Err(format!("the component has no item named '{}'", change.node));
            }
            let fill = match &change.fill {
                Some(value) => look::fill(document, value)?.map(|fill| fill.paint),
                None => None,
            };
            let index = overrides.iter().position(|o| o.node == change.node);
            let index = index.unwrap_or_else(|| {
                overrides.push(Override {
                    node: change.node.clone(),
                    text: None,
                    fill: None,
                });
                overrides.len() - 1
            });
            let known = &mut overrides[index];
            known.text = change.text.clone().or(known.text.take());
            known.fill = fill.or(known.fill.take());
        }
        Ok(())
    }

    pub(super) fn apply_text(&self, document: &Document, node: &mut Node) -> Result<(), String> {
        let NodeKind::Text(content) = &mut node.kind else {
            let is_given = [
                self.text.is_some(),
                self.text_style.is_some(),
                self.font_family.is_some(),
                self.font_size.is_some(),
                self.font_weight.is_some(),
                self.align.is_some(),
                self.vertical_align.is_some(),
            ];
            return only(is_given.contains(&true), "texts");
        };
        if let Some(text) = &self.text {
            content.set_text(text);
        }
        if let Some(name) = &self.text_style {
            let mut styles = document.text_styles.iter();
            let style = styles.find(|style| style.name == *name);
            content.style = Some(style.ok_or("there is no such text style")?.id);
        } else if self.changes_font() {
            content.style = None;
        }
        self.apply_font(content);
        Ok(())
    }

    fn changes_font(&self) -> bool {
        self.font_family.is_some()
            || self.font_size.is_some()
            || self.font_weight.is_some()
            || self.line_height.is_some()
            || self.letter_spacing.is_some()
    }

    fn apply_font(&self, content: &mut TextContent) {
        if let Some(family) = &self.font_family {
            content.font_family.clone_from(family);
        }
        content.font_size = self.font_size.unwrap_or(content.font_size);
        let weight = self.font_weight.unwrap_or(content.font_weight);
        content.font_weight = weight.clamp(100, 900);
        content.line_height = self.line_height.unwrap_or(content.line_height);
        content.letter_spacing = self.letter_spacing.unwrap_or(content.letter_spacing);
        content.align = self.align.unwrap_or(content.align);
        content.vertical = self.vertical_align.unwrap_or(content.vertical);
        content.case = self.case.unwrap_or(content.case);
        content.italic = self.italic.unwrap_or(content.italic);
        content.underline = self.underline.unwrap_or(content.underline);
        content.strikethrough = self.strikethrough.unwrap_or(content.strikethrough);
    }
}

fn has_node(document: &Document, component: Id, name: &str) -> bool {
    let states = document.component(component);
    let states = states.into_iter().flat_map(|component| &component.states);
    let mut found = false;
    for node in states.flat_map(|state| &state.board.nodes) {
        node.walk(&mut |node| found = found || node.name == name);
    }
    found
}
