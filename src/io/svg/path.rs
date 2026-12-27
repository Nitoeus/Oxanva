//! The `d` attribute of paths.

use std::f64::consts::{FRAC_PI_2, TAU};

use tiny_skia::Transform;

use super::values::Scanner;
use crate::model::{Contour, PathPoint, geometry_map};

/// Reads path data. As browsers do, it keeps everything before a mistake.
pub fn parse(text: &str) -> Vec<Contour> {
    let mut builder = Builder::default();
    let mut scanner = Scanner::new(text);
    let mut command = None;
    while !scanner.is_done() {
        let letter = scanner.letter();
        command = match (letter, command) {
            (Some(letter), _) => Some(letter),
            // More numbers repeat the command; after a move they draw lines.
            (None, Some('M')) => Some('L'),
            (None, Some('m')) => Some('l'),
            (None, Some('Z' | 'z') | None) => None,
            (None, last) => last,
        };
        let is_known = command.and_then(|command| builder.run(command, &mut scanner));
        if is_known.is_none() {
            log::warn!("a path has a mistake and may be incomplete");
            break;
        }
    }
    builder.finish()
}

#[derive(Default)]
struct Builder {
    contours: Vec<Contour>,
    points: Vec<PathPoint>,
    current: [f32; 2],
    start: [f32; 2],
    /// Last control points, for the commands that continue a curve.
    cubic: Option<[f32; 2]>,
    quadratic: Option<[f32; 2]>,
}

fn minus(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn between(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    std::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * t)
}

impl Builder {
    fn run(&mut self, command: char, scanner: &mut Scanner<'_>) -> Option<()> {
        let origin = if command.is_ascii_lowercase() {
            self.current
        } else {
            [0.0; 2]
        };
        let point = |scanner: &mut Scanner<'_>| {
            Some([origin[0] + scanner.number()?, origin[1] + scanner.number()?])
        };
        let mirrored = |control: Option<[f32; 2]>, current: [f32; 2]| {
            control.map_or(current, |c| between(c, current, 2.0))
        };
        let (cubic, quadratic) = (self.cubic.take(), self.quadratic.take());
        match command.to_ascii_uppercase() {
            'M' => {
                let to = point(scanner)?;
                self.end(false);
                self.current = to;
                self.start = to;
            }
            'L' => {
                let to = point(scanner)?;
                self.line(to);
            }
            'H' => {
                let x = origin[0] + scanner.number()?;
                self.line([x, self.current[1]]);
            }
            'V' => {
                let y = origin[1] + scanner.number()?;
                self.line([self.current[0], y]);
            }
            'C' => {
                let (a, b, to) = (point(scanner)?, point(scanner)?, point(scanner)?);
                self.curve(a, b, to);
                self.cubic = Some(b);
            }
            'S' => {
                let (b, to) = (point(scanner)?, point(scanner)?);
                self.curve(mirrored(cubic, self.current), b, to);
                self.cubic = Some(b);
            }
            'Q' | 'T' => {
                let control = if command.eq_ignore_ascii_case(&'Q') {
                    point(scanner)?
                } else {
                    mirrored(quadratic, self.current)
                };
                let to = point(scanner)?;
                let from = self.current;
                self.curve(
                    between(from, control, 2.0 / 3.0),
                    between(to, control, 2.0 / 3.0),
                    to,
                );
                self.quadratic = Some(control);
            }
            'A' => {
                let radii = [scanner.number()?, scanner.number()?];
                let angle = scanner.number()?;
                let (is_large, is_clockwise) = (scanner.flag()?, scanner.flag()?);
                let to = point(scanner)?;
                self.arc(radii, angle, is_large, is_clockwise, to);
            }
            'Z' => {
                self.end(true);
                self.current = self.start;
            }
            _ => return None,
        }
        Some(())
    }

    fn last(&mut self) -> &mut PathPoint {
        if self.points.is_empty() {
            self.points.push(PathPoint::corner(self.current));
        }
        self.points.last_mut().expect("a point was just added")
    }

    fn line(&mut self, to: [f32; 2]) {
        self.last();
        self.points.push(PathPoint::corner(to));
        self.current = to;
    }

    fn curve(&mut self, a: [f32; 2], b: [f32; 2], to: [f32; 2]) {
        let from = self.current;
        self.last().handle_out = minus(a, from);
        self.points.push(PathPoint {
            handle_in: minus(b, to),
            ..PathPoint::corner(to)
        });
        self.current = to;
    }

    /// Follows the conversion in the SVG standard, appendix B.2.4.
    fn arc(&mut self, radii: [f32; 2], angle: f32, large: bool, clockwise: bool, to: [f32; 2]) {
        let from = self.current;
        let [mut rx, mut ry] = radii.map(|radius| f64::from(radius.abs()));
        if rx == 0.0 || ry == 0.0 || from == to {
            self.line(to);
            return;
        }
        let (sin, cos) = f64::from(angle).to_radians().sin_cos();
        let half = [0, 1].map(|axis| f64::from(from[axis] - to[axis]) / 2.0);
        let x = cos * half[0] + sin * half[1];
        let y = cos * half[1] - sin * half[0];
        // Radii that are too small to reach grow.
        let needed = (x / rx).powi(2) + (y / ry).powi(2);
        if needed > 1.0 {
            rx *= needed.sqrt();
            ry *= needed.sqrt();
        }
        let (rx2, ry2) = (rx * rx, ry * ry);
        let below = rx2 * y * y + ry2 * x * x;
        let factor = ((rx2 * ry2 - below) / below).max(0.0).sqrt();
        let factor = if large == clockwise { -factor } else { factor };
        let (cx, cy) = (factor * rx * y / ry, -factor * ry * x / rx);
        let start = ((y - cy) / ry).atan2((x - cx) / rx);
        let end = ((-y - cy) / ry).atan2((-x - cx) / rx);
        let mut sweep = (end - start).rem_euclid(TAU);
        if !clockwise {
            sweep -= TAU;
        }
        let middle = [0, 1].map(|axis| f64::from(from[axis] + to[axis]) / 2.0);
        let place = |x: f64, y: f64| {
            let (x, y) = (x * rx + cx, y * ry + cy);
            [
                (cos * x - sin * y + middle[0]) as f32,
                (sin * x + cos * y + middle[1]) as f32,
            ]
        };
        let count = (sweep.abs() / FRAC_PI_2 - 1e-6).ceil().max(1.0);
        let step = sweep / count;
        let reach = 4.0 / 3.0 * (step / 4.0).tan();
        for index in 0..count as usize {
            let a = start + step * index as f64;
            let b = a + step;
            let is_last = index + 1 == count as usize;
            let end = if is_last { to } else { place(b.cos(), b.sin()) };
            self.curve(
                place(a.cos() - reach * a.sin(), a.sin() + reach * a.cos()),
                place(b.cos() + reach * b.sin(), b.sin() - reach * b.cos()),
                end,
            );
        }
    }

    fn end(&mut self, closed: bool) {
        let mut points = std::mem::take(&mut self.points);
        if closed && points.len() > 2 {
            // A last point on top of the first one would be in the way when
            // the path gets edited.
            let (first, last) = (points[0], points[points.len() - 1]);
            let gap = minus(first.position, last.position);
            if gap[0].abs() < 1e-3 && gap[1].abs() < 1e-3 {
                points.pop();
                points[0].handle_in = last.handle_in;
            }
        }
        if points.len() > 1 {
            self.contours.push(Contour { points, closed });
        }
    }

    fn finish(mut self) -> Vec<Contour> {
        self.end(false);
        self.contours
    }
}

pub fn transformed(contours: &[Contour], transform: Transform) -> Vec<Contour> {
    let turned = Transform {
        tx: 0.0,
        ty: 0.0,
        ..transform
    };
    let mut result = contours.to_vec();
    for point in result.iter_mut().flat_map(|contour| &mut contour.points) {
        point.position = geometry_map(transform, point.position);
        point.handle_in = geometry_map(turned, point.handle_in);
        point.handle_out = geometry_map(turned, point.handle_out);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PathData;

    fn bounds(text: &str) -> [f32; 4] {
        let contours = parse(text);
        let bounds = PathData { contours }.bounds().unwrap();
        [bounds.x, bounds.y, bounds.width, bounds.height].map(|v| (v * 100.0).round() / 100.0)
    }

    #[test]
    fn commands_in_both_cases() {
        let box_path = parse("M1 2h10v5H1z");
        assert_eq!(box_path.len(), 1);
        assert!(box_path[0].closed);
        assert_eq!(box_path[0].points.len(), 4);
        assert_eq!(bounds("M1 2 11 2 11 7 1 7Z"), bounds("m1 2 10 0 0 5-10 0z"));
        // Drawing goes on where the closed part began.
        assert_eq!(bounds("M5 5h1v1zl-5-5"), [0.0, 0.0, 6.0, 6.0]);
        // The closing point is not there twice.
        assert_eq!(parse("M0 0L5 0L5 5L0 0Z")[0].points.len(), 3);
    }

    #[test]
    fn curves_and_arcs() {
        let circle = "M0 5a5 5 0 1010 0A5 5 0 100 5Z";
        assert_eq!(bounds(circle), [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(bounds("M0 0A5 5 0 0 1 10 0"), [0.0, -5.0, 10.0, 5.0]);
        assert_eq!(bounds("M0 0A5 5 0 0 0 10 0"), [0.0, 0.0, 10.0, 5.0]);
        assert_eq!(bounds("M0 0A1 1 0 0 1 10 0"), [0.0, -5.0, 10.0, 5.0]);
        assert_eq!(bounds("M0 0Q5 10 10 0T20 0"), [0.0, -5.0, 20.0, 10.0]);
        let smooth = parse("M0 0C0 5 5 5 5 0S10-5 10 0");
        assert_eq!(smooth[0].points[1].handle_out, [0.0, -5.0]);
    }

    #[test]
    fn mistakes_keep_what_came_before() {
        assert_eq!(parse("M0 0L5 5L6").len(), 1);
        assert_eq!(parse("M0 0L5 5 é").len(), 1);
        assert!(parse("5 5").is_empty());
        assert!(parse("").is_empty());
        assert!(parse("M1 1Z 5").is_empty());
    }
}
