//! The project as an AI reads it.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::editor::Editor;
use crate::model::{
    Anchor, Artboard, BlendMode, Bounds, Component, Document, GroupLayout, Id, Node, NodeKind,
    State,
};

use super::look::{color_text, describe_effect, describe_fill, describe_stroke};

/// Levels of groups that are listed unless asked for more.
const DEPTH: u32 = 8;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nodes {
    ids: Vec<Id>,
    depth: Option<u32>,
}

/// Sizes without the noise of computing them.
fn round(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

fn add_bounds(target: &mut Value, bounds: Bounds) {
    target["x"] = json!(round(bounds.x));
    target["y"] = json!(round(bounds.y));
    target["width"] = json!(round(bounds.width));
    target["height"] = json!(round(bounds.height));
}

pub fn board(document: &Document, board: &Artboard) -> Value {
    let mut result = json!({ "id": board.id, "name": board.name });
    add_bounds(&mut result, board.bounds);
    result["background"] = json!(board.background.map_or("none".into(), color_text));
    if let Some(height) = board.viewport {
        result["visible_height"] = json!(height);
    }
    if document.start == Some(board.id) {
        result["is_start_screen"] = json!(true);
    }
    result
}

fn state_name(component: &Component, state: State) -> Value {
    match state {
        State::Custom(_) => {
            let mut states = component.states.iter();
            let entry = states.find(|entry| entry.state == state);
            json!(entry.and_then(|entry| entry.name.as_deref()))
        }
        _ => json!(state),
    }
}

pub fn component(component: &Component) -> Value {
    let states: Vec<Value> = component
        .states
        .iter()
        .map(|entry| {
            let mut result = json!({
                "state": state_name(component, entry.state),
                "artboard": entry.board.id,
            });
            add_bounds(&mut result, entry.board.bounds);
            result
        })
        .collect();
    json!({ "id": component.id, "name": component.name, "states": states })
}

pub fn document(editor: &Editor) -> Value {
    let document = editor.document();
    let boards = document.artboards.iter().map(|entry| {
        let mut result = board(document, entry);
        result["items"] = json!(entry.nodes.len());
        result
    });
    let boards: Vec<Value> = boards.collect();
    let colors = document.colors.iter().map(
        |color| json!({ "id": color.id, "name": color.name, "color": color_text(color.color) }),
    );
    let colors: Vec<Value> = colors.collect();
    let styles: Vec<&str> = document
        .text_styles
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    let components: Vec<Value> = document.components.iter().map(|c| component(c)).collect();
    json!({
        "artboards": boards,
        "components": components,
        "colors": colors,
        "text_styles": styles,
        "links": document.links,
        "current_artboard": editor.board_id(),
        "user_selection": editor.selection(),
    })
}

/// Artboards or items with everything inside them.
pub fn nodes(document: &Arc<Document>, args: &Nodes) -> Result<Value, String> {
    let depth = args.depth.unwrap_or(DEPTH);
    let mut result = Vec::new();
    for id in &args.ids {
        if let Some(entry) = document.board(*id) {
            let mut described = board(document, entry);
            described["children"] = children(document, &entry.nodes, depth);
            result.push(described);
        } else {
            let found = document.node(*id);
            let found = found.ok_or_else(|| format!("there is no item with the id {id}"))?;
            result.push(node(document, found, depth));
        }
    }
    Ok(json!(result))
}

fn children(document: &Document, nodes: &[Arc<Node>], depth: u32) -> Value {
    if depth == 0 {
        return json!(format!("{} items, not listed", nodes.len()));
    }
    let nodes = nodes.iter().map(|child| node(document, child, depth - 1));
    nodes.collect()
}

/// Only names, ids and sizes, to confirm a change.
pub fn summary(document: &Document, id: Id) -> Value {
    fn describe(node: &Node) -> Value {
        let mut result = json!({ "id": node.id, "name": node.name });
        add_bounds(&mut result, node.bounds);
        if !node.children().is_empty() {
            result["children"] = node
                .children()
                .iter()
                .map(|child| describe(child))
                .collect();
        }
        result
    }
    document.node(id).map_or(Value::Null, |node| describe(node))
}

fn node(document: &Document, node: &Node, depth: u32) -> Value {
    let mut result = json!({ "id": node.id, "name": node.name });
    add_bounds(&mut result, node.bounds);
    describe_kind(document, node, depth, &mut result);
    let mut add = |name: &str, is_unusual: bool, value: Value| {
        if is_unusual {
            result[name] = value;
        }
    };
    add(
        "rotation",
        node.rotation != 0.0,
        json!(round(node.rotation)),
    );
    add("opacity", node.opacity != 1.0, json!(round(node.opacity)));
    add("blend", node.blend != BlendMode::Normal, json!(node.blend));
    add("visible", !node.visible, json!(false));
    add("locked", node.locked, json!(true));
    add("fixed", node.fixed, json!(true));
    let anchors = node.constraints;
    for (name, anchor) in [
        ("anchor_x", anchors.horizontal),
        ("anchor_y", anchors.vertical),
    ] {
        add(name, anchor != Anchor::Start, json!(anchor));
    }
    // One fill or stroke is written like in a new item.
    let list = |mut values: Vec<Value>| match values.len() {
        0 => json!("none"),
        1 => values.remove(0),
        _ => json!(values),
    };
    let fills = node.shown_fills().map(|fill| describe_fill(document, fill));
    add("fill", node.has_fills(), list(fills.collect()));
    let strokes = node.shown_strokes();
    let strokes: Vec<Value> = strokes.map(|s| describe_stroke(document, s)).collect();
    add("stroke", !strokes.is_empty(), list(strokes));
    let effects: Vec<Value> = node.shown_effects().map(describe_effect).collect();
    add("effects", !effects.is_empty(), json!(effects));
    result
}

fn describe_kind(document: &Document, node: &Node, depth: u32, result: &mut Value) {
    let kind = match &node.kind {
        NodeKind::Rectangle { corner_radii, .. } => {
            if corner_radii.iter().any(|radius| *radius != 0.0) {
                result["corner_radius"] = json!(corner_radii);
            }
            "rectangle"
        }
        NodeKind::Ellipse { .. } => "ellipse",
        NodeKind::Polygon { sides } => {
            result["sides"] = json!(sides);
            "polygon"
        }
        NodeKind::Star { points, inner } => {
            result["points"] = json!(points);
            result["inner"] = json!(round(*inner));
            "star"
        }
        NodeKind::Line => "line",
        NodeKind::Path { .. } => "path",
        NodeKind::Image(_) => "image",
        NodeKind::Text(content) => {
            result["text"] = json!(content.text);
            result["font_family"] = json!(content.font_family);
            result["font_size"] = json!(round(content.font_size));
            result["font_weight"] = json!(content.font_weight);
            result["line_height"] = json!(round(content.line_height));
            result["align"] = json!(content.align);
            result["vertical_align"] = json!(content.vertical);
            result["wraps"] = json!(!content.auto_size);
            "text"
        }
        NodeKind::Group {
            children: nodes,
            layout,
            mask,
        } => {
            result["children"] = children(document, nodes, depth);
            if *mask {
                result["mask"] = json!("the first child cuts out the others");
            }
            if let Some(layout) = describe_layout(layout) {
                result["layout"] = layout;
            }
            "group"
        }
        NodeKind::Instance {
            component: id,
            state,
            overrides,
        } => {
            result["component"] = json!(id);
            if let Some(master) = document.component(*id) {
                result["state"] = state_name(master, *state);
            }
            let changed = overrides.iter().map(|change| {
                json!({ "node": change.node, "text": change.text, "fill": change.fill.is_some() })
            });
            result["overrides"] = changed.collect();
            "instance"
        }
    };
    result["type"] = json!(kind);
}

fn describe_layout(layout: &GroupLayout) -> Option<Value> {
    Some(match layout {
        GroupLayout::Free => return None,
        GroupLayout::Stack {
            direction,
            gap,
            padding,
            align,
        } => json!({
            "type": "stack", "direction": direction, "gap": gap, "padding": padding,
            "align": align,
        }),
        GroupLayout::Repeat {
            columns, rows, gap, ..
        } => json!({ "type": "grid", "columns": columns, "rows": rows, "gap": gap[0] }),
    })
}
