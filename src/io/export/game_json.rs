//! Layout data for game engines: positions, sizes and anchors of every layer.

mod text;

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::model::{
    Anchor, ComponentState, Direction, Document, Effect, Fill, GroupLayout, Node, NodeKind, Paint,
    Stroke,
};
use crate::ops::components;

use super::format::number;
use super::{Content, image_file};

/// Version 2 has lists of fills, strokes and effects.
const VERSION: u32 = 2;

pub fn export(document: &Document, name: &str, content: &Content) -> Value {
    match content {
        Content::Board(id) => {
            let Some(board) = document.board(*id) else {
                return Value::Null;
            };
            let size = [board.bounds.width, board.bounds.height];
            json!({
                "format": "oxanva-game-ui",
                "version": VERSION,
                "name": board.name,
                "size": size.map(rounded),
                "safe_area": board.safe_rect().map(|r| rect([r.x, r.y, r.width, r.height])),
                "background": board.background.map(|color| color.hex()),
                "elements": elements(document, &board.nodes, size),
            })
        }
        Content::Nodes(ids) => {
            let nodes = ids.iter().filter_map(|id| {
                let size = document.container_size(document.container_of(*id)?)?;
                Some(element(document, document.node(*id)?, size))
            });
            json!({
                "format": "oxanva-game-ui",
                "version": VERSION,
                "name": name,
                "elements": nodes.collect::<Vec<_>>(),
            })
        }
    }
}

/// Keeps coordinates readable: 12.3 instead of 12.300000190734863.
fn rounded(value: f32) -> Value {
    number(value)
        .parse::<f64>()
        .map_or(Value::Null, Value::from)
}

fn rect([x, y, width, height]: [f32; 4]) -> Value {
    json!({
        "x": rounded(x), "y": rounded(y),
        "width": rounded(width), "height": rounded(height),
    })
}

fn elements(document: &Document, nodes: &[Arc<Node>], size: [f32; 2]) -> Vec<Value> {
    nodes
        .iter()
        .map(|node| element(document, node, size))
        .collect()
}

fn element(document: &Document, node: &Node, parent: [f32; 2]) -> Value {
    let bounds = node.bounds;
    let mut value = Map::new();
    let mut set = |key: &str, entry: Value| {
        value.insert(key.to_owned(), entry);
    };
    set("id", node.id.into());
    set("name", node.name.clone().into());
    set("type", kind_name(&node.kind).into());
    set("visible", node.visible.into());
    set(
        "rect",
        rect([bounds.x, bounds.y, bounds.width, bounds.height]),
    );
    set("rotation", rounded(node.rotation));
    set("opacity", rounded(node.opacity));
    set("anchor", anchor(node, parent));
    set("blend", json!(node.blend));
    let fills = node.shown_fills().map(|entry| fill(document, entry));
    set("fills", fills.collect());
    let strokes = node.shown_strokes().map(|entry| stroke(document, entry));
    set("strokes", strokes.collect());
    set("effects", node.shown_effects().map(effect).collect());
    if node.scroll.is_on() {
        set("scroll", json!(node.scroll));
    }

    let mut children = Vec::new();
    match &node.kind {
        NodeKind::Rectangle {
            corner_radii,
            smoothing,
        } => {
            set("corner_radii", json!(corner_radii.map(rounded)));
            set("corner_smoothing", rounded(*smoothing));
        }
        NodeKind::Ellipse { arc } => set(
            "arc",
            json!({
                "start": rounded(arc.start),
                "sweep": rounded(arc.sweep),
                "hole": rounded(arc.hole),
            }),
        ),
        NodeKind::Star { points, inner } => {
            set("points", (*points).into());
            set("inner", rounded(*inner));
        }
        NodeKind::Polygon { sides } => set("sides", (*sides).into()),
        NodeKind::Text(text) => {
            set("text", text.shown_text().into());
            set("font", text::font(text));
            if !text.spans.is_empty() {
                set("parts", text::parts(text));
            }
        }
        NodeKind::Image(content) => {
            if let Some(asset) = document.image(content.image) {
                set("image", image_file(asset).into());
            }
            set("crop", json!(content.crop.map(rounded)));
            set(
                "nine_slice",
                json!(content.nine_slice.map(|slice| slice.map(rounded))),
            );
        }
        NodeKind::Group {
            children: nodes,
            layout,
            mask,
        } => {
            set("mask", (*mask).into());
            if let Some(layout) = layout_value(*layout) {
                set("layout", layout);
            }
            children = elements(document, nodes, node.size());
        }
        NodeKind::Instance {
            component, state, ..
        } => {
            if let Some(component) = document.component(*component) {
                let name = |entry: &ComponentState| match &entry.name {
                    Some(name) => json!(name),
                    None => json!(entry.state),
                };
                let states: Vec<Value> = component.states.iter().map(name).collect();
                let shown = component.states.iter().find(|entry| entry.state == *state);
                let shown = shown.map_or(json!("default"), name);
                set(
                    "component",
                    json!({ "name": component.name, "state": shown, "states": states }),
                );
            }
            children = elements(document, &components::expand(document, node), node.size());
        }
        NodeKind::Line | NodeKind::Path { .. } => {}
    }
    if !children.is_empty() {
        set("children", children.into());
    }
    value.into()
}

fn kind_name(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Rectangle { .. } => "rectangle",
        NodeKind::Ellipse { .. } => "ellipse",
        NodeKind::Star { .. } => "star",
        NodeKind::Polygon { .. } => "polygon",
        NodeKind::Line => "line",
        NodeKind::Path { .. } => "path",
        NodeKind::Text(_) => "text",
        NodeKind::Image(_) => "image",
        NodeKind::Group { .. } => "group",
        NodeKind::Instance { .. } => "instance",
    }
}

/// Anchors as fractions of the parent, and the distances from them to the
/// element's edges. The origin is the top-left corner.
fn anchor(node: &Node, parent: [f32; 2]) -> Value {
    let bounds = node.bounds;
    let axis = |anchor: Anchor, start: f32, size: f32, parent: f32| {
        let end = start + size;
        let share = |value: f32| if parent > 0.0 { value / parent } else { 0.0 };
        let (min, max) = match anchor {
            Anchor::Start => (0.0, 0.0),
            Anchor::Center => (0.5, 0.5),
            Anchor::End => (1.0, 1.0),
            Anchor::Stretch => (0.0, 1.0),
            Anchor::Scale => (share(start), share(end)),
        };
        [min, max, start - min * parent, end - max * parent].map(rounded)
    };
    let constraints = node.constraints;
    let [x0, x1, left, right] = axis(constraints.horizontal, bounds.x, bounds.width, parent[0]);
    let [y0, y1, top, bottom] = axis(constraints.vertical, bounds.y, bounds.height, parent[1]);
    json!({
        "min": [x0, y0], "max": [x1, y1],
        "offset_min": [left, top], "offset_max": [right, bottom],
    })
}

fn fill(document: &Document, fill: &Fill) -> Value {
    let mut value = paint(document, &fill.paint);
    value["opacity"] = rounded(fill.opacity);
    value["blend"] = json!(fill.blend);
    value
}

fn stroke(document: &Document, stroke: &Stroke) -> Value {
    json!({
        "paint": fill(document, &stroke.fill),
        "width": rounded(stroke.width),
        "align": stroke.align,
        "dash": stroke.dash.map(|dash| dash.map(rounded)),
        "cap": stroke.cap,
        "join": stroke.join,
        "start": stroke.start,
        "end": stroke.end,
    })
}

fn effect(effect: &Effect) -> Value {
    let mut value = json!({ "type": effect.kind, "size": rounded(effect.size) });
    if !effect.kind.is_blur() {
        value["color"] = effect.color.hex().into();
    }
    if effect.kind.is_shadow() {
        value["offset"] = json!(effect.offset.map(rounded));
    }
    if effect.kind.is_shadow() || effect.kind.is_glow() {
        value["spread"] = rounded(effect.spread);
    }
    value
}

fn paint(document: &Document, paint: &Paint) -> Value {
    let (kind, gradient) = match paint {
        Paint::Solid(color) => return json!({ "type": "solid", "color": color.hex() }),
        Paint::Image { image, fit } => {
            let file = document.image(*image).map(|asset| image_file(asset));
            return json!({ "type": "image", "image": file, "fit": fit });
        }
        Paint::Linear(gradient) => ("linear", gradient),
        Paint::Radial(gradient) => ("radial", gradient),
        Paint::Angular(gradient) => ("angular", gradient),
        Paint::Diamond(gradient) => ("diamond", gradient),
    };
    let stops: Vec<Value> = gradient
        .stops
        .iter()
        .map(|stop| json!({ "position": rounded(stop.position), "color": stop.color.hex() }))
        .collect();
    json!({ "type": kind, "angle": rounded(gradient.angle), "stops": stops })
}

fn layout_value(layout: GroupLayout) -> Option<Value> {
    match layout {
        GroupLayout::Free => None,
        GroupLayout::Stack {
            direction,
            gap,
            padding,
            align,
        } => {
            let direction = match direction {
                Direction::Horizontal => "horizontal",
                Direction::Vertical => "vertical",
            };
            Some(json!({
                "type": "stack", "direction": direction,
                "gap": rounded(gap), "padding": rounded(padding), "align": align,
            }))
        }
        GroupLayout::Repeat {
            columns,
            rows,
            gap,
            cell,
        } => Some(json!({
            "type": "repeat", "columns": columns, "rows": rows,
            "gap": gap.map(rounded), "cell": cell.map(rounded),
        })),
    }
}
