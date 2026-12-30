//! Creates nodes from their description.

use std::sync::Arc;

use crate::editor::{DARK, SHAPE_FILL, adopt_drawing};
use crate::io::svg;
use crate::model::{
    Bounds, Document, GroupLayout, Id, Node, NodeKind, Paint, State, Stroke, TextContent,
};
use crate::ops::components;

use super::content::component;
use super::{Kind, NodeSpec};

/// Creates the node with everything inside it for a place on `board`.
pub fn build(spec: &NodeSpec, document: &mut Document, board: Id) -> Result<Node, String> {
    let kind = spec.kind.ok_or("every new item needs a type")?;
    if spec.id.is_some() || spec.parent.is_some() || spec.index.is_some() {
        return Err("new items have no id, parent or index of their own".into());
    }
    if !spec.children.is_empty() && kind != Kind::Group {
        return Err("only groups have children".into());
    }
    if kind == Kind::Svg {
        return drawing(spec, document);
    }
    if spec.svg.is_some() {
        return Err("svg code needs the type 'svg'".into());
    }
    let (name, size, kind) = basis(spec, kind, document, board)?;
    let id = document.allocate_id();
    let bounds = Bounds::new(0.0, 0.0, size[0], size[1]);
    let mut node = Node::new(id, &name, bounds, kind);
    match &node.kind {
        NodeKind::Line => node.strokes = vec![Stroke::new(DARK, 2.0)],
        NodeKind::Text(_) => node.set_fill(Paint::Solid(DARK)),
        _ if node.has_fills() => node.set_fill(Paint::Solid(SHAPE_FILL)),
        _ => {}
    }
    spec.apply(document, &mut node)
        .map_err(|error| format!("{}: {error}", node.name))?;
    Ok(node)
}

/// Name, size and content before anything of the description is applied.
fn basis(
    spec: &NodeSpec,
    kind: Kind,
    document: &mut Document,
    board: Id,
) -> Result<(String, [f32; 2], NodeKind), String> {
    const SIDE: [f32; 2] = [100.0; 2];
    let basis = |name: &str, size, kind| (name.to_owned(), size, kind);
    Ok(match kind {
        Kind::Rectangle => basis("Rectangle", SIDE, NodeKind::rectangle([0.0; 4])),
        Kind::Ellipse => basis("Ellipse", SIDE, NodeKind::ELLIPSE),
        Kind::Polygon => basis("Polygon", SIDE, NodeKind::Polygon { sides: 3 }),
        Kind::Star => {
            let kind = NodeKind::Star {
                points: 5,
                inner: 0.45,
            };
            basis("Star", SIDE, kind)
        }
        Kind::Line => basis("Line", SIDE, NodeKind::Line),
        Kind::Text => {
            let text = spec.text.as_deref().ok_or("a text needs its text")?;
            // Layers are easier to find by what they say.
            let name: String = text
                .lines()
                .next()
                .unwrap_or("Text")
                .chars()
                .take(40)
                .collect();
            let content = TextContent::new(text, 16.0);
            (name, [0.0; 2], NodeKind::Text(content))
        }
        Kind::Group => {
            if spec.children.is_empty() {
                return Err("a group needs children".into());
            }
            let mut children = Vec::new();
            for child in &spec.children {
                children.push(Arc::new(build(child, document, board)?));
            }
            let has_layout = spec.layout.is_some();
            // Anchored children must not grow from nothing when a size is given.
            let area = Bounds::union_all(children.iter().map(|child| child.bounds));
            let area = area.unwrap_or_default();
            let kind = NodeKind::Group {
                children,
                layout: GroupLayout::Free,
                mask: false,
            };
            let name = if has_layout { "Stack" } else { "Group" };
            basis(name, [area.width, area.height], kind)
        }
        Kind::Instance => {
            let value = spec.component.as_ref();
            let master = component(document, value.ok_or("an instance needs a component")?)?;
            if components::would_loop(document, master.id, board) {
                return Err("a component cannot contain itself".into());
            }
            let size = master.board(State::Default).map(|board| board.bounds);
            let size = size.unwrap_or_default();
            let kind = NodeKind::Instance {
                component: master.id,
                state: State::Default,
                overrides: Vec::new(),
            };
            basis(&master.name, [size.width, size.height], kind)
        }
        Kind::Svg => return Err("svg code is drawn elsewhere".into()),
    })
}

/// Items from SVG code, as large as asked for.
fn drawing(spec: &NodeSpec, document: &mut Document) -> Result<Node, String> {
    let code = spec.svg.as_deref().ok_or("the type 'svg' needs svg code")?;
    if spec.fill.is_some() || spec.stroke.is_some() {
        return Err("write the colors of a drawing into its svg code".into());
    }
    let source = svg::Source::parse(code)?;
    let [width, height] = source.size();
    let factors = [
        spec.width.map(|wanted| wanted / width),
        spec.height.map(|wanted| wanted / height),
    ];
    let scale = factors
        .into_iter()
        .flatten()
        .reduce(f32::min)
        .unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err("the drawing has no usable size".into());
    }
    let name = spec.name.as_deref().unwrap_or("Drawing");
    let drawing = source.draw(name, scale)?;
    let mut node = adopt_drawing(document, drawing.node, drawing.pictures);
    let place = |value: Option<f32>| value.unwrap_or(0.0);
    node.bounds = node.bounds.translated(place(spec.x), place(spec.y));
    node.opacity *= place(spec.opacity.or(Some(1.0))).clamp(0.0, 1.0);
    node.rotation += place(spec.rotation);
    spec.apply_anchors(&mut node);
    Ok(node)
}
