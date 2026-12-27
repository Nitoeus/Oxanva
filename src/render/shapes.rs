//! Outlines of nodes in their own coordinates. Used by the renderer, vector
//! exports, hit testing and boolean operations.

mod corners;
mod ends;
mod round;

use std::borrow::Cow;

use tiny_skia::{Path, PathBuilder, Rect, Transform};

use crate::model::{ArcShape, Fill, Node, NodeKind, PathData, TextContent};
use crate::text::{self, ShapedText};

pub use ends::with_ends;

/// Distance of Bézier handles that makes a quarter circle of radius 1.
const KAPPA: f32 = 0.552_284_8;

/// The filled outline of a node. `None` for groups, instances and shapes
/// without any extent. Text gives its glyphs.
pub fn outline(node: &Node) -> Option<Path> {
    let [width, height] = node.size();
    match &node.kind {
        NodeKind::Rectangle {
            corner_radii,
            smoothing,
        } => {
            if *smoothing > 0.0 && corner_radii.iter().any(|radius| *radius > 0.0) {
                corners::smooth_rectangle(width, height, *corner_radii, *smoothing)
            } else {
                rounded_rectangle(width, height, *corner_radii)
            }
        }
        NodeKind::Ellipse { arc } if *arc == ArcShape::FULL => {
            PathBuilder::from_oval(Rect::from_xywh(0.0, 0.0, width, height)?)
        }
        NodeKind::Ellipse { arc } => round::arc(width, height, *arc),
        NodeKind::Polygon { sides } => corners::polygon(width, height, *sides, None),
        NodeKind::Star { points, inner } => corners::polygon(width, height, *points, Some(*inner)),
        NodeKind::Line => {
            let mut path = PathBuilder::new();
            path.move_to(0.0, 0.0);
            path.line_to(width, 0.0);
            path.finish()
        }
        NodeKind::Path { path } => bezier(&path.scaled([width, height])),
        NodeKind::Text(content) => {
            let shaped = text::shape(content, width);
            in_box(shaped.outline.clone()?, node, content, &shaped)
        }
        NodeKind::Image(_) => rounded_rectangle(width, height, [0.0; 4]),
        NodeKind::Group { .. } | NodeKind::Instance { .. } => None,
    }
}

/// Part of a node and what it is filled with.
pub struct Filled<'a> {
    pub path: Path,
    fills: Cow<'a, [Fill]>,
}

impl Filled<'_> {
    pub fn shown_fills(&self) -> impl Iterator<Item = &Fill> {
        self.fills.iter().filter(|fill| fill.is_shown())
    }
}

/// What gets filled. Letters with a color of their own are separate from the
/// rest, which has the fills of the node.
pub fn filled(node: &Node) -> Vec<Filled<'_>> {
    let whole = |path| Filled {
        path,
        fills: Cow::Borrowed(&node.fills),
    };
    match &node.kind {
        NodeKind::Line | NodeKind::Image(_) => return Vec::new(),
        NodeKind::Text(content) if !content.spans.is_empty() => {
            let shaped = text::shape(content, node.bounds.width);
            if !shaped.colors.is_empty() {
                let parts = shaped.colors.iter().filter_map(|(color, path)| {
                    let path = in_box(path.clone(), node, content, &shaped)?;
                    Some(match color {
                        Some(color) => Filled {
                            path,
                            fills: Cow::Owned(vec![Fill::solid(*color)]),
                        },
                        None => whole(path),
                    })
                });
                return parts.collect();
            }
        }
        _ => {}
    }
    if node.fills.is_empty() {
        return Vec::new();
    }
    outline(node).map(whole).into_iter().collect()
}

/// Moves shaped text to its place in a box that is higher than it.
fn in_box(path: Path, node: &Node, content: &TextContent, shaped: &ShapedText) -> Option<Path> {
    let shift = (node.bounds.height - shaped.size[1]) * content.vertical.share();
    if content.auto_size || shift == 0.0 {
        return Some(path);
    }
    path.transform(Transform::from_translate(0.0, shift))
}

/// Open lines can only be stroked along their center.
pub fn is_closed(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Line => false,
        NodeKind::Path { path } => path.contours.iter().all(|contour| contour.closed),
        _ => true,
    }
}

/// Radii that are too large for the sides shrink together, as in CSS.
pub fn fitted_radii(width: f32, height: f32, radii: [f32; 4]) -> [f32; 4] {
    let [a, b, c, d] = radii.map(|radius| radius.max(0.0));
    let scale = [
        (width, a + b),
        (height, b + c),
        (width, c + d),
        (height, d + a),
    ]
    .iter()
    .filter(|(_, used)| *used > 0.0)
    .map(|(side, used)| side / used)
    .fold(1.0, f32::min);
    [a, b, c, d].map(|radius| radius * scale)
}

pub fn rounded_rectangle(width: f32, height: f32, radii: [f32; 4]) -> Option<Path> {
    let rect = Rect::from_xywh(0.0, 0.0, width, height)?;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let [a, b, c, d] = fitted_radii(width, height, radii);
    if [a, b, c, d] == [0.0; 4] {
        return Some(PathBuilder::from_rect(rect));
    }
    let k = 1.0 - KAPPA;
    let mut path = PathBuilder::new();
    path.move_to(a, 0.0);
    path.line_to(width - b, 0.0);
    path.cubic_to(width - b * k, 0.0, width, b * k, width, b);
    path.line_to(width, height - c);
    path.cubic_to(
        width,
        height - c * k,
        width - c * k,
        height,
        width - c,
        height,
    );
    path.line_to(d, height);
    path.cubic_to(d * k, height, 0.0, height - d * k, 0.0, height - d);
    path.line_to(0.0, a);
    path.cubic_to(0.0, a * k, a * k, 0.0, a, 0.0);
    path.close();
    path.finish()
}

pub fn bezier(data: &PathData) -> Option<Path> {
    let mut path = PathBuilder::new();
    for contour in &data.contours {
        let Some(first) = contour.points.first() else {
            continue;
        };
        path.move_to(first.position[0], first.position[1]);
        for (from, to) in contour.segments() {
            let [x, y] = to.position;
            if from.handle_out == [0.0; 2] && to.handle_in == [0.0; 2] {
                path.line_to(x, y);
            } else {
                let (a, b) = (from.control_out(), to.control_in());
                path.cubic_to(a[0], a[1], b[0], b[1], x, y);
            }
        }
        if contour.closed {
            path.close();
        }
    }
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures;

    #[test]
    fn outlines_fill_their_box() {
        let document = fixtures::every_kind();
        for node in document.artboards[0].nodes.iter().take(4) {
            let bounds = outline(node).unwrap().compute_tight_bounds().unwrap();
            assert!((bounds.width() - 48.0).abs() < 0.1, "{}", node.name);
            assert!((bounds.height() - 48.0).abs() < 0.1, "{}", node.name);
        }
    }

    #[test]
    fn oversized_radii_become_a_pill() {
        assert_eq!(fitted_radii(100.0, 20.0, [50.0; 4]), [10.0; 4]);
        assert_eq!(
            fitted_radii(100.0, 40.0, [40.0, 0.0, 0.0, 0.0]),
            [40.0, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn flat_shapes_have_no_outline() {
        assert!(rounded_rectangle(0.0, 10.0, [2.0; 4]).is_none());
        assert!(bezier(&PathData::default()).is_none());
    }
}
