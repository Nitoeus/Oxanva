//! Arrows and other ends of open lines.

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, PathSegment, Point, Stroke as SkiaStroke};

use crate::model::{LineEnd, Stroke};
use crate::render::convert::skia_stroke;

/// How finely curves are divided when a line becomes an outline.
const FINENESS: f32 = 8.0;

/// An end of an open line and the direction in which the line leaves it.
struct Tip {
    at: Point,
    direction: Point,
    is_start: bool,
}

/// The whole line as an outline to fill. `None` if it has no ends of its own.
/// One outline keeps transparent lines even where the parts overlap.
pub fn with_ends(path: &Path, stroke: &Stroke) -> Option<Path> {
    if !stroke.has_ends() || stroke.width <= 0.0 {
        return None;
    }
    let style = skia_stroke(stroke, stroke.width);
    let dashed = style.dash.as_ref();
    let dashed = dashed.and_then(|dash| path.dash(dash, FINENESS));
    let line = dashed.as_ref().unwrap_or(path).stroke(&style, FINENESS)?;
    let is_clockwise = area(&line) >= 0.0;
    let mut all = PathBuilder::new();
    all.push_path(&line);
    for tip in tips(path) {
        let kind = if tip.is_start {
            stroke.start
        } else {
            stroke.end
        };
        if let Some(end) = tip.shape(kind, stroke.width) {
            // Outlines that turn the other way would cut holes.
            if (area(&end) >= 0.0) == is_clockwise {
                all.push_path(&end);
            } else {
                push_reversed(&mut all, &end);
            }
        }
    }
    all.finish()
}

impl Tip {
    fn shape(&self, kind: LineEnd, width: f32) -> Option<Path> {
        let point = |along: f32, across: f32| {
            let (dx, dy) = (self.direction.x, self.direction.y);
            let along = along * width;
            let across = across * width;
            Point::from_xy(
                self.at.x + dx * along - dy * across,
                self.at.y + dy * along + dx * across,
            )
        };
        let mut path = PathBuilder::new();
        let mut lines = |points: &[Point]| {
            for (index, point) in points.iter().enumerate() {
                if index == 0 {
                    path.move_to(point.x, point.y);
                } else {
                    path.line_to(point.x, point.y);
                }
            }
        };
        match kind {
            LineEnd::None => return None,
            LineEnd::Triangle => {
                // The tip lies a little further out, which hides the line.
                lines(&[point(-1.0, 0.0), point(2.5, -1.75), point(2.5, 1.75)]);
                path.close();
                return path.finish();
            }
            LineEnd::Circle => {
                return PathBuilder::from_circle(self.at.x, self.at.y, width * 1.75);
            }
            LineEnd::Arrow => lines(&[point(2.25, -2.25), point(0.0, 0.0), point(2.25, 2.25)]),
            LineEnd::Bar => lines(&[point(0.0, -2.0), point(0.0, 2.0)]),
        }
        let style = SkiaStroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..SkiaStroke::default()
        };
        path.finish()?.stroke(&style, FINENESS)
    }
}

/// Both ends of every open part.
fn tips(path: &Path) -> Vec<Tip> {
    let mut parts: Vec<Vec<Point>> = Vec::new();
    let mut is_closed = Vec::new();
    for segment in path.segments() {
        if let PathSegment::MoveTo(point) = segment {
            parts.push(vec![point]);
            is_closed.push(false);
            continue;
        }
        let (Some(part), Some(closed)) = (parts.last_mut(), is_closed.last_mut()) else {
            continue;
        };
        match segment {
            PathSegment::LineTo(p) => part.push(p),
            PathSegment::QuadTo(a, p) => part.extend([a, p]),
            PathSegment::CubicTo(a, b, p) => part.extend([a, b, p]),
            PathSegment::Close => *closed = true,
            PathSegment::MoveTo(_) => {}
        }
    }
    let open = parts.iter().zip(is_closed).filter(|(_, closed)| !closed);
    open.flat_map(|(part, _)| {
        let start = tip(part.iter().copied(), true);
        let end = tip(part.iter().rev().copied(), false);
        [start, end].into_iter().flatten()
    })
    .collect()
}

fn tip(mut points: impl Iterator<Item = Point>, is_start: bool) -> Option<Tip> {
    let at = points.next()?;
    let direction = points.find_map(|point| {
        let mut direction = point - at;
        (direction.length() > 0.001 && direction.normalize()).then_some(direction)
    })?;
    Some(Tip {
        at,
        direction,
        is_start,
    })
}

/// Twice the area; negative if the outline turns the other way.
fn area(path: &Path) -> f32 {
    let mut sum = 0.0;
    let mut first = Point::zero();
    let mut last = Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => (first, last) = (point, point),
            PathSegment::LineTo(point)
            | PathSegment::QuadTo(_, point)
            | PathSegment::CubicTo(_, _, point) => {
                sum += last.x * point.y - last.y * point.x;
                last = point;
            }
            PathSegment::Close => {
                sum += last.x * first.y - last.y * first.x;
                last = first;
            }
        }
    }
    sum
}

/// Adds one closed outline backwards.
fn push_reversed(target: &mut PathBuilder, path: &Path) {
    let mut start = Point::zero();
    let mut steps: Vec<(Point, PathSegment)> = Vec::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => start = point,
            PathSegment::Close => {}
            PathSegment::LineTo(point)
            | PathSegment::QuadTo(_, point)
            | PathSegment::CubicTo(_, _, point) => {
                steps.push((start, segment));
                start = point;
            }
        }
    }
    target.move_to(start.x, start.y);
    for (to, segment) in steps.into_iter().rev() {
        match segment {
            PathSegment::QuadTo(a, _) => target.quad_to(a.x, a.y, to.x, to.y),
            PathSegment::CubicTo(a, b, _) => {
                target.cubic_to(b.x, b.y, a.x, a.y, to.x, to.y);
            }
            _ => target.line_to(to.x, to.y),
        }
    }
    target.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Color;
    use tiny_skia::{FillRule, Pixmap, Transform};

    fn alpha(stroke: &Stroke, points: &[[f32; 2]], at: [u32; 2]) -> u8 {
        let mut path = PathBuilder::new();
        path.move_to(points[0][0], points[0][1]);
        for point in &points[1..] {
            path.line_to(point[0], point[1]);
        }
        let outline = with_ends(&path.finish().unwrap(), stroke).unwrap();
        let mut picture = Pixmap::new(100, 100).unwrap();
        let paint = tiny_skia::Paint::default();
        let whole = Transform::identity();
        picture.fill_path(&outline, &paint, FillRule::Winding, whole, None);
        picture.pixel(at[0], at[1]).unwrap().alpha()
    }

    #[test]
    fn ends_stand_at_their_side_without_holes() {
        for kind in &LineEnd::ALL[1..] {
            for (from, to) in [([20.0, 50.0], [80.0, 50.0]), ([80.0, 50.0], [20.0, 50.0])] {
                let mut stroke = Stroke::new(Color::BLACK, 4.0);
                stroke.end = *kind;
                let [x, near] = if to[0] > from[0] { [80, 78] } else { [20, 22] };
                let line = [from, to];
                assert_eq!(alpha(&stroke, &line, [near, 50]), 255, "{kind:?} hole");
                assert_eq!(alpha(&stroke, &line, [50, 50]), 255);
                assert_eq!(alpha(&stroke, &line, [50, 56]), 0);
                let inner = |by| if x > 50 { x - by } else { x + by };
                let beside = [x, inner(5), inner(8)].map(|x| alpha(&stroke, &line, [x, 54]));
                assert!(beside.iter().any(|a| *a > 200), "{kind:?} {beside:?}");
                let start = alpha(&stroke, &line, [100 - x, 56]);
                assert_eq!(start, 0, "nothing at the start");
            }
        }
    }

    #[test]
    fn closed_and_plain_lines_have_no_ends() {
        let mut stroke = Stroke::new(Color::BLACK, 4.0);
        let rect = tiny_skia::Rect::from_xywh(0.0, 0.0, 9.0, 9.0).unwrap();
        let path = PathBuilder::from_rect(rect);
        assert!(with_ends(&path, &stroke).is_none());
        stroke.start = LineEnd::Arrow;
        assert!(tips(&path).is_empty());
    }
}
