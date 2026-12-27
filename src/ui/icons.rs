//! Line icons, drawn with the painter so they follow theme and scale.

mod shapes;

pub use shapes::Icon;

use eframe::egui::emath::Rot2;
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

impl Icon {
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        self.paint_turned(painter, rect, color, 0.0);
    }

    /// Paints the icon turned clockwise by an angle in radians.
    pub fn paint_turned(self, painter: &Painter, rect: Rect, color: Color32, angle: f32) {
        let scale = rect.width().min(rect.height()) / 16.0;
        let turn = Rot2::from_angle(angle);
        let stroke = Stroke::new(1.4 * scale.max(0.8), color);
        let place = |x: f32, y: f32| rect.center() + turn * vec2(x - 8.0, y - 8.0) * scale;
        let mut line: Vec<Pos2> = Vec::new();
        let mut words = self.commands().split_ascii_whitespace();
        let finish = |line: &mut Vec<Pos2>, closed: bool| {
            let points = std::mem::take(line);
            if points.len() > 1 {
                painter.add(if closed {
                    Shape::closed_line(points, stroke)
                } else {
                    Shape::line(points, stroke)
                });
            }
        };
        while let Some(command) = words.next() {
            let mut number = || -> f32 {
                let word = words.next().unwrap_or_default();
                word.parse().unwrap_or_default()
            };
            match command {
                "M" => {
                    finish(&mut line, false);
                    line.push(place(number(), number()));
                }
                "L" => line.push(place(number(), number())),
                "C" => {
                    let from = line.last().copied().unwrap_or(rect.min);
                    let [a, b, to] = [0; 3].map(|_| place(number(), number()));
                    line.extend((1..=10).map(|i| cubic([from, a, b, to], i as f32 / 10.0)));
                }
                "Z" => finish(&mut line, true),
                "O" => {
                    finish(&mut line, false);
                    let center = place(number(), number());
                    painter.circle_stroke(center, number() * scale, stroke);
                }
                other => debug_assert!(false, "unknown icon command {other}"),
            }
        }
        finish(&mut line, false);
    }
}

fn cubic([a, b, c, d]: [Pos2; 4], t: f32) -> Pos2 {
    let s = 1.0 - t;
    let mix = |a: f32, b: f32, c: f32, d: f32| {
        s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
    };
    pos2(mix(a.x, b.x, c.x, d.x), mix(a.y, b.y, c.y, d.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing number would silently become a zero.
    #[test]
    fn commands_have_the_right_number_of_values() {
        for icon in Icon::ALL {
            let mut expected = 0;
            for word in icon.commands().split_ascii_whitespace() {
                match word {
                    "M" | "L" | "C" | "O" | "Z" => {
                        assert_eq!(expected, 0, "{icon:?} before {word}");
                        expected = match word {
                            "M" | "L" => 2,
                            "C" => 6,
                            "O" => 3,
                            _ => 0,
                        };
                    }
                    number => {
                        assert!(number.parse::<f32>().is_ok(), "{icon:?}: {number}");
                        expected -= 1;
                    }
                }
            }
            assert_eq!(expected, 0, "{icon:?}");
        }
    }
}
