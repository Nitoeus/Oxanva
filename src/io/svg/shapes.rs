//! Boxes, circles, lines and paths.

use tiny_skia::Transform;

use super::holes::for_even_odd;
use super::paint::Canvas;
use super::path::{self, transformed};
use super::reader::{Context, Reader};
use super::values::numbers;
use super::xml::Element;
use crate::model::{
    Bounds, Color, Contour, Fill, Node, NodeKind, Paint, PathData, Stroke, geometry_map,
};
use crate::ops::rotation_of;

/// A shape in its own SVG coordinates.
enum Outline {
    Box { area: Bounds, radii: [f32; 2] },
    Ellipse(Bounds),
    Line([f32; 2], [f32; 2]),
    Path(Vec<Contour>),
}

/// Rotation and the scale of both sides, if the transform does not skew.
pub fn straight(transform: Transform) -> Option<(f32, [f32; 2])> {
    let t = transform;
    let scale = [t.sx.hypot(t.ky), t.kx.hypot(t.sy)];
    let skew = t.sx * t.kx + t.ky * t.sy;
    let is_straight = scale[0] > 0.0 && skew.abs() <= 1e-3 * scale[0] * scale[1];
    is_straight.then(|| (rotation_of(t), scale))
}

/// The box of an item that is as large as `area` after the transform.
pub fn placed(
    area: Bounds,
    transform: Transform,
    rotation: f32,
    scale: [f32; 2],
    kind: NodeKind,
    name: &str,
) -> Node {
    let size = [area.width * scale[0], area.height * scale[1]];
    let center = geometry_map(transform, area.center());
    let [x, y] = [0, 1].map(|axis| center[axis] - size[axis] / 2.0);
    let mut node = Node::new(0, name, Bounds::new(x, y, size[0], size[1]), kind);
    node.rotation = rotation;
    node
}

impl<'a> Reader<'a> {
    pub(super) fn shape(&mut self, element: &'a Element, context: &Context<'a>) -> Option<Node> {
        let outline = outline(element, context)?;
        let (node, area) = to_node(outline, context)?;
        self.painted(node, area, context)
    }

    /// Adds fills and strokes. `area` is the box in SVG coordinates. Returns
    /// `None` if nothing can be seen.
    pub(super) fn painted(
        &mut self,
        mut node: Node,
        area: Bounds,
        context: &Context<'a>,
    ) -> Option<Node> {
        if !node.bounds.is_valid() {
            return None;
        }
        if context.is_cutout {
            node.set_fill(Paint::Solid(Color::WHITE));
            return Some(node);
        }
        let style = &context.style;
        let canvas = Canvas {
            area,
            to_item: node.transform().invert()?.pre_concat(context.transform),
            size: node.size(),
            viewport: context.viewport,
        };
        if node.kind != NodeKind::Line
            && let Some(paint) = self.paint(style.fill, style.color, &canvas)
        {
            node.fills = vec![Fill {
                opacity: style.fill_opacity,
                ..Fill::new(paint)
            }];
        }
        let scale = context.scale();
        let width = style.stroke_width * scale;
        if width > 0.0
            && width.is_finite()
            && let Some(paint) = self.paint(style.stroke, style.color, &canvas)
        {
            node.strokes = vec![Stroke {
                fill: Fill {
                    opacity: style.stroke_opacity,
                    ..Fill::new(paint)
                },
                dash: self.dash(&style.dash, style.dash_offset, scale),
                cap: style.cap,
                join: style.join,
                ..Stroke::new(Color::BLACK, width)
            }];
            let sides = straight(context.transform).map(|(_, scale)| scale);
            let is_even = |s: [f32; 2]| (s[0] - s[1]).abs() <= 0.02 * s[0].max(s[1]);
            if !sides.is_some_and(is_even) {
                self.simplify("a line has a different width in each direction");
            }
        }
        if style.has_markers {
            self.simplify("arrows and other markers are not supported");
        }
        node.visible = !style.is_hidden;
        let is_shown = !node.fills.is_empty() || !node.strokes.is_empty();
        is_shown.then_some(node)
    }

    fn dash(&mut self, lengths: &[f32], offset: f32, scale: f32) -> Option<[f32; 2]> {
        let is_line = lengths.iter().all(|length| *length <= 0.0);
        if is_line || lengths.iter().any(|length| *length < 0.0) {
            return None;
        }
        let dash = [lengths[0], *lengths.get(1).unwrap_or(&lengths[0])];
        if offset != 0.0 || lengths.chunks(2).any(|pair| pair != &dash[..pair.len()]) {
            self.simplify("a dash pattern is not supported");
        }
        Some(dash.map(|length| length * scale))
    }
}

fn outline(element: &Element, context: &Context<'_>) -> Option<Outline> {
    let diagonal = context.diagonal();
    match &*element.name {
        "rect" => {
            let [x, y] = context.pair(element, ["x", "y"]);
            let [width, height] = context.pair(element, ["width", "height"]);
            let radius = |axis: usize| {
                let name = ["rx", "ry"][axis];
                context.measure(element, name, context.viewport[axis])
            };
            let (rx, ry) = (radius(0), radius(1));
            let rx_or = rx.or(ry).unwrap_or(0.0).clamp(0.0, width.max(0.0) / 2.0);
            let ry_or = ry.or(rx).unwrap_or(0.0).clamp(0.0, height.max(0.0) / 2.0);
            let is_shown = width > 0.0 && height > 0.0;
            is_shown.then(|| Outline::Box {
                area: Bounds::new(x, y, width, height),
                radii: [rx_or, ry_or],
            })
        }
        "circle" | "ellipse" => {
            let center = context.pair(element, ["cx", "cy"]);
            let [rx, ry] = if element.name == "circle" {
                [context.measure(element, "r", diagonal)?; 2]
            } else {
                let [rx, ry] = [0, 1].map(|axis| {
                    context.measure(element, ["rx", "ry"][axis], context.viewport[axis])
                });
                [rx.or(ry)?, ry.or(rx)?]
            };
            let area = Bounds::new(center[0] - rx, center[1] - ry, rx * 2.0, ry * 2.0);
            (rx > 0.0 && ry > 0.0).then_some(Outline::Ellipse(area))
        }
        "line" => {
            let from = context.pair(element, ["x1", "y1"]);
            Some(Outline::Line(from, context.pair(element, ["x2", "y2"])))
        }
        "polyline" | "polygon" => {
            let mut data = String::from("M");
            for number in numbers(element.attribute("points")?) {
                data += &format!("{number} ");
            }
            if element.name == "polygon" {
                data.push('Z');
            }
            Some(Outline::Path(path::parse(&data)))
        }
        "path" => {
            let mut contours = path::parse(element.attribute("d")?);
            let style = &context.style;
            let even_odd = if context.is_cutout {
                style.clip_even_odd
            } else {
                style.even_odd
            };
            if even_odd && contours.len() > 1 {
                for_even_odd(&mut contours);
            }
            Some(Outline::Path(contours))
        }
        _ => None,
    }
}

/// Also returns the box of the shape in SVG coordinates.
fn to_node(outline: Outline, context: &Context<'_>) -> Option<(Node, Bounds)> {
    let transform = context.transform;
    let straight = straight(transform).map(|(rotation, scale)| {
        // Boxes look the same upside down.
        let turns = (rotation / 180.0).round();
        (rotation - turns * 180.0, scale)
    });
    let contours = match outline {
        Outline::Line(from, to) => {
            let (a, b) = (geometry_map(transform, from), geometry_map(transform, to));
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            let x = (a[0] + b[0] - length) / 2.0;
            let bounds = Bounds::new(x, (a[1] + b[1]) / 2.0, length, 0.0);
            let mut node = Node::new(0, "Line", bounds, NodeKind::Line);
            node.rotation = dy.atan2(dx).to_degrees();
            return Some((node, Bounds::from_corners(from, to)));
        }
        Outline::Ellipse(area) => {
            if let Some((rotation, scale)) = straight {
                let kind = NodeKind::ELLIPSE;
                let node = placed(area, transform, rotation, scale, kind, "Ellipse");
                return Some((node, area));
            }
            rounded(area, [area.width / 2.0, area.height / 2.0])
        }
        Outline::Box { area, radii } => {
            if let Some((rotation, scale)) = straight {
                let [rx, ry] = [radii[0] * scale[0], radii[1] * scale[1]];
                if (rx - ry).abs() <= 0.02 * rx.max(ry) {
                    let kind = NodeKind::rectangle([rx; 4]);
                    let node = placed(area, transform, rotation, scale, kind, "Rectangle");
                    return Some((node, area));
                }
            }
            rounded(area, radii)
        }
        Outline::Path(contours) => contours,
    };
    let area = PathData {
        contours: contours.clone(),
    };
    let area = area.bounds()?;
    let contours = transformed(&contours, transform);
    let (bounds, path) = PathData { contours }.normalized()?;
    Some((Node::new(0, "Path", bounds, NodeKind::Path { path }), area))
}

fn rounded(area: Bounds, [rx, ry]: [f32; 2]) -> Vec<Contour> {
    let (left, top, right, bottom) = (area.x, area.y, area.right(), area.bottom());
    let arc = |x: f32, y: f32| format!("A{rx} {ry} 0 0 1 {x} {y}");
    path::parse(&format!(
        "M{} {top}H{}{}V{}{}H{}{}V{}{}Z",
        left + rx,
        right - rx,
        arc(right, top + ry),
        bottom - ry,
        arc(right - rx, bottom),
        left + rx,
        arc(left, bottom - ry),
        top + ry,
        arc(left + rx, top),
    ))
}
