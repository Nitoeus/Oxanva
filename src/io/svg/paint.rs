//! Gradients and patterns. The app describes a gradient by its angle and its
//! stops across the shape's box, SVG by points anywhere.

use tiny_skia::Transform;

use super::reader::Reader;
use super::style::Ink;
use super::values::{color, length, share, transform};
use super::xml::Element;
use crate::model::{Bounds, Color, Gradient, GradientStop, ImageFit, Paint, geometry_map};

/// Longest chain of gradients that take over parts of each other.
const MAX_LINKS: usize = 8;

/// The shape that gets painted.
pub struct Canvas {
    /// The shape's box in its own SVG coordinates.
    pub area: Bounds,
    /// Maps those coordinates to the item's box.
    pub to_item: Transform,
    /// Size of the item.
    pub size: [f32; 2],
    pub viewport: [f32; 2],
}

/// Maps 0 to 1 to the area.
fn unit(area: Bounds) -> Transform {
    Transform::from_row(area.width, 0.0, 0.0, area.height, area.x, area.y)
}

impl<'a> Reader<'a> {
    pub(super) fn paint(&mut self, ink: Ink<'a>, current: Color, canvas: &Canvas) -> Option<Paint> {
        let (name, fallback) = match ink {
            Ink::None => return None,
            Ink::Color(color) => return Some(Paint::Solid(color)),
            Ink::Current => return Some(Paint::Solid(current)),
            Ink::Link(name, fallback) => (name, fallback.map(Paint::Solid)),
        };
        let Some(element) = self.find(name) else {
            return fallback;
        };
        match &*element.name {
            "linearGradient" | "radialGradient" => self.gradient(element, canvas),
            "pattern" => self.pattern(element).or(fallback),
            _ => fallback,
        }
    }

    fn gradient(&mut self, element: &'a Element, canvas: &Canvas) -> Option<Paint> {
        let mut chain = vec![element];
        while let Some(next) = chain.last().and_then(|last| self.linked_element(last))
            && chain.len() < MAX_LINKS
        {
            chain.push(next);
        }
        let get = |name: &str| chain.iter().find_map(|element| element.attribute(name));
        let stops = chain.iter().map(|element| self.stops(element));
        let stops = stops.into_iter().find(|stops| !stops.is_empty())?;
        let last = stops[stops.len() - 1].color;
        if stops.len() == 1 {
            return Some(Paint::Solid(last));
        }
        if get("spreadMethod").is_some_and(|method| method != "pad") {
            self.simplify("repeating gradients are not supported");
        }

        let is_absolute = get("gradientUnits") == Some("userSpaceOnUse");
        let [width, height] = if is_absolute {
            canvas.viewport
        } else {
            [1.0; 2]
        };
        let base = if is_absolute {
            canvas.to_item
        } else {
            canvas.to_item.pre_concat(unit(canvas.area))
        };
        let to_item = base.pre_concat(transform(get("gradientTransform").unwrap_or_default()));
        let value = |name: &str, whole: f32, share: f32| {
            let text = get(name).and_then(|text| length(text, whole, 16.0));
            text.unwrap_or(whole * share)
        };
        let paint = if element.name == "linearGradient" {
            let from = [value("x1", width, 0.0), value("y1", height, 0.0)];
            let to = [value("x2", width, 1.0), value("y2", height, 0.0)];
            linear(&stops, from, to, to_item, canvas.size)
        } else {
            let whole = width.hypot(height) / std::f32::consts::SQRT_2;
            let center = [value("cx", width, 0.5), value("cy", height, 0.5)];
            let focus = ["fx", "fy"].map(|name| get(name).is_some());
            let focus = [
                if focus[0] {
                    value("fx", width, 0.5)
                } else {
                    center[0]
                },
                if focus[1] {
                    value("fy", height, 0.5)
                } else {
                    center[1]
                },
            ];
            let radius = value("r", whole, 0.5);
            let (paint, is_exact) = radial(&stops, center, radius, to_item, canvas.size);
            if !is_exact || (focus[0] - center[0]).hypot(focus[1] - center[1]) > radius * 0.02 {
                self.simplify("a round gradient is not in the middle of its shape");
            }
            paint
        };
        Some(paint.unwrap_or(Paint::Solid(last)))
    }

    fn stops(&self, element: &'a Element) -> Vec<GradientStop> {
        let mut last = 0.0_f32;
        let stops = element.elements().filter(|child| child.name == "stop");
        stops
            .map(|stop| {
                let declared = self.sheet.declared(stop);
                let position = declared.get("offset").and_then(share).unwrap_or(0.0);
                last = last.max(position);
                let color = declared.get("stop-color").and_then(color);
                let color = color.unwrap_or(Color::BLACK);
                let opacity = declared.get("stop-opacity").and_then(share);
                let alpha = f32::from(color.0[3]) * opacity.unwrap_or(1.0);
                GradientStop {
                    position: last,
                    color: color.with_alpha(alpha.round() as u8),
                }
            })
            .collect()
    }

    /// Design programs fill shapes with pictures by means of patterns.
    fn pattern(&mut self, pattern: &'a Element) -> Option<Paint> {
        let mut found = None;
        let mut open: Vec<&'a Element> = pattern.elements().collect();
        for _ in 0..MAX_LINKS {
            let Some(element) = open.pop() else {
                break;
            };
            match &*element.name {
                "image" => {
                    found = Some(element);
                    break;
                }
                "use" => open.extend(self.linked_element(element)),
                _ => open.extend(element.elements()),
            }
        }
        let image = found.and_then(|image| self.picture(image));
        let is_whole = ["width", "height"].iter().all(|name| {
            let side = pattern.attribute(name).and_then(share);
            pattern.attribute("patternUnits") != Some("userSpaceOnUse") && side == Some(1.0)
        });
        if image.is_none() || !is_whole {
            self.simplify("a pattern is only partly supported");
        }
        let fit = ImageFit::Cover;
        image.map(|image| Paint::Image { image, fit })
    }
}

fn linear(
    stops: &[GradientStop],
    from: [f32; 2],
    to: [f32; 2],
    to_item: Transform,
    size: [f32; 2],
) -> Option<Paint> {
    let back = to_item.invert()?;
    let line = [to[0] - from[0], to[1] - from[1]];
    let length = line[0] * line[0] + line[1] * line[1];
    if length <= 0.0 {
        return None;
    }
    // The position along the gradient for a point of the item.
    let position = |point: [f32; 2]| {
        let [x, y] = geometry_map(back, point);
        ((x - from[0]) * line[0] + (y - from[1]) * line[1]) / length
    };
    // Colors change fastest in this direction, even if the item is squeezed.
    let rise = [
        back.sx * line[0] + back.ky * line[1],
        back.kx * line[0] + back.sy * line[1],
    ];
    let angle = rise[0].atan2(-rise[1]).to_degrees();
    let mut gradient = Gradient {
        angle: angle.rem_euclid(360.0),
        stops: Vec::new(),
    };
    let (start, end) = gradient.line(size[0], size[1]);
    let (start, end) = (position(start), position(end));
    gradient.stops = placed(stops, |stop| (stop - start) / (end - start))?;
    Some(Paint::Linear(gradient))
}

/// Also returns whether the result looks the same.
fn radial(
    stops: &[GradientStop],
    center: [f32; 2],
    radius: f32,
    to_item: Transform,
    [width, height]: [f32; 2],
) -> (Option<Paint>, bool) {
    let middle = geometry_map(to_item, center);
    let sides = [
        to_item.sx.hypot(to_item.ky) * radius,
        to_item.kx.hypot(to_item.sy) * radius,
    ];
    let own = (sides[0] + sides[1]) / 2.0;
    let whole = width.hypot(height) / 2.0;
    let shift = (middle[0] - width / 2.0).hypot(middle[1] - height / 2.0);
    let is_exact = shift.max((sides[0] - sides[1]).abs()) <= whole * 0.02;
    let paint = placed(stops, |stop| stop * own / whole).map(|stops| {
        let angle = 0.0;
        Paint::Radial(Gradient { angle, stops })
    });
    (paint, is_exact)
}

/// Moves stops, and cuts off what lies outside of 0 to 1.
fn placed(stops: &[GradientStop], place: impl Fn(f32) -> f32) -> Option<Vec<GradientStop>> {
    const EDGE: f32 = 0.001;
    let moved = stops.iter().map(|stop| GradientStop {
        position: place(stop.position),
        color: stop.color,
    });
    let all = Gradient {
        angle: 0.0,
        stops: moved.collect(),
    };
    if !all.stops.iter().all(|stop| stop.position.is_finite()) {
        return None;
    }
    let inner = all
        .stops
        .iter()
        .filter(|stop| (EDGE..=1.0 - EDGE).contains(&stop.position));
    let mut result: Vec<GradientStop> = inner.copied().collect();
    let has_start = all.stops[0].position < EDGE;
    let has_end = all.stops[all.stops.len() - 1].position > 1.0 - EDGE;
    let is_short = result.len() + usize::from(has_start) + usize::from(has_end) < 2;
    if is_short || has_start {
        let color = all.color_at(0.0);
        let position = 0.0;
        result.insert(0, GradientStop { position, color });
    }
    if is_short || has_end {
        // Just before the end, in case two stops meet there.
        let color = all.color_at(1.0 - 1e-5);
        let position = 1.0;
        result.push(GradientStop { position, color });
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops() -> [GradientStop; 2] {
        let stop = |position, color| GradientStop { position, color };
        [stop(0.0, Color::BLACK), stop(1.0, Color::WHITE)]
    }

    fn colors(paint: &Paint) -> Vec<(f32, u8)> {
        let stops = &paint.gradient().unwrap().stops;
        let rounded = |v: f32| (v * 100.0).round() / 100.0;
        stops
            .iter()
            .map(|s| (rounded(s.position), s.color.0[0]))
            .collect()
    }

    #[test]
    fn lines_become_angles() {
        let full = Transform::from_scale(200.0, 100.0);
        let right = linear(&stops(), [0.0; 2], [1.0, 0.0], full, [200.0, 100.0]).unwrap();
        assert_eq!(right.gradient().unwrap().angle, 90.0);
        assert_eq!(colors(&right), [(0.0, 0), (1.0, 255)]);
        // Twice as long as the shape, so only the middle half is visible.
        let long = linear(&stops(), [0.0, -0.5], [0.0, 1.5], full, [200.0, 100.0]).unwrap();
        assert_eq!(long.gradient().unwrap().angle, 180.0);
        assert_eq!(colors(&long), [(0.0, 64), (1.0, 191)]);
        // Shorter than the shape.
        let short = linear(&stops(), [0.25, 0.0], [0.75, 0.0], full, [200.0, 100.0]).unwrap();
        assert_eq!(colors(&short), [(0.25, 0), (0.75, 255)]);
        assert!(linear(&stops(), [0.0; 2], [0.0; 2], full, [1.0; 2]).is_none());
    }

    #[test]
    fn squeezed_gradients_keep_their_colors() {
        let to_item = Transform::from_row(200.0, 0.0, 0.0, 50.0, 0.0, 0.0);
        let paint = linear(&stops(), [0.0; 2], [1.0; 2], to_item, [200.0, 50.0]).unwrap();
        let gradient = paint.gradient().unwrap();
        let (start, end) = gradient.line(200.0, 50.0);
        let line = [end[0] - start[0], end[1] - start[1]];
        for point in [[0.0, 0.0], [200.0, 0.0], [50.0, 25.0], [200.0, 50.0]] {
            let along = (point[0] - start[0]) * line[0] + (point[1] - start[1]) * line[1];
            let found = gradient.color_at(along / (line[0] * line[0] + line[1] * line[1]));
            let wanted = (point[0] / 200.0 + point[1] / 50.0) / 2.0 * 255.0;
            assert!((f32::from(found.0[0]) - wanted).abs() < 2.0, "{point:?}");
        }
    }

    #[test]
    fn round_gradients_in_the_middle_are_exact() {
        let full = Transform::from_scale(100.0, 100.0);
        let (paint, is_exact) = radial(&stops(), [0.5; 2], 0.5, full, [100.0; 2]);
        assert!(is_exact);
        assert_eq!(colors(&paint.unwrap()), [(0.0, 0), (0.71, 255)]);
        assert!(!radial(&stops(), [0.2; 2], 0.5, full, [100.0; 2]).1);
    }
}
