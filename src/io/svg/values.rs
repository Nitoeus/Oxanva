//! Numbers, lengths, colors and transforms as SVG writes them.

use tiny_skia::Transform;

use super::color_names;
use crate::model::Color;

/// Reads numbers that may follow each other without any space.
pub struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { rest: text }
    }

    fn skip_space(&mut self) {
        let is_space = |c: char| c.is_ascii_whitespace() || c == ',';
        self.rest = self.rest.trim_start_matches(is_space);
    }

    pub fn number(&mut self) -> Option<f32> {
        self.skip_space();
        let bytes = self.rest.as_bytes();
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let sign = |at: usize| at + usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        let mut end = digits(sign(0));
        if bytes.get(end) == Some(&b'.') {
            end = digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let start = sign(end + 1);
            // The e of `em` belongs to the unit.
            if digits(start) > start {
                end = digits(start);
            }
        }
        let value: f32 = self.rest[..end].parse().ok()?;
        self.rest = &self.rest[end..];
        value.is_finite().then_some(value)
    }

    /// A 0 or 1 that may touch the next number.
    pub fn flag(&mut self) -> Option<bool> {
        self.skip_space();
        let value = match self.rest.as_bytes().first()? {
            b'0' => false,
            b'1' => true,
            _ => return None,
        };
        self.rest = &self.rest[1..];
        Some(value)
    }

    pub fn letter(&mut self) -> Option<char> {
        self.skip_space();
        let letter = self.rest.chars().next()?;
        if !letter.is_ascii_alphabetic() {
            return None;
        }
        self.rest = &self.rest[1..];
        Some(letter)
    }

    pub fn is_done(&mut self) -> bool {
        self.skip_space();
        self.rest.is_empty()
    }
}

pub fn numbers(text: &str) -> Vec<f32> {
    let mut scanner = Scanner::new(text);
    std::iter::from_fn(|| scanner.number()).collect()
}

/// A length in pixels. Percentages are taken of `whole`.
pub fn length(text: &str, whole: f32, font_size: f32) -> Option<f32> {
    let mut scanner = Scanner::new(text);
    let value = scanner.number()?;
    let factor = match scanner.rest.trim() {
        "%" => return Some(value * whole / 100.0),
        "em" => font_size,
        "rem" => 16.0,
        "ex" => font_size / 2.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "" | "px" => 1.0,
        _ => return None,
    };
    Some(value * factor)
}

/// A share from 0.0 to 1.0, written as a number or in percent.
pub fn share(text: &str) -> Option<f32> {
    length(text, 1.0, 1.0).map(|value| value.clamp(0.0, 1.0))
}

pub fn color(text: &str) -> Option<Color> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        let digit = |i: usize| hex.get(i..=i).and_then(|d| u8::from_str_radix(d, 16).ok());
        let short = |i: usize| digit(i).map(|d| d * 17);
        let long = |i: usize| Some(digit(2 * i)? * 16 + digit(2 * i + 1)?);
        return Some(Color(match hex.len() {
            3 => [short(0)?, short(1)?, short(2)?, 255],
            4 => [short(0)?, short(1)?, short(2)?, short(3)?],
            6 => [long(0)?, long(1)?, long(2)?, 255],
            8 => [long(0)?, long(1)?, long(2)?, long(3)?],
            _ => return None,
        }));
    }
    let Some((function, rest)) = text.split_once('(') else {
        return color_names::find(&text);
    };
    let parts: Vec<&str> = rest
        .trim_end_matches(')')
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    let alpha = match parts.get(3) {
        Some(alpha) => share(alpha)?,
        None => 1.0,
    };
    let byte = |value: f32| value.round().clamp(0.0, 255.0) as u8;
    let part = |i: usize, whole| parts.get(i).and_then(|part| length(part, whole, 1.0));
    let [r, g, b] = match function {
        "rgb" | "rgba" => [part(0, 255.0)?, part(1, 255.0)?, part(2, 255.0)?],
        "hsl" | "hsla" => {
            let hue = parts.first()?.trim_end_matches("deg").parse().ok()?;
            from_hsl(hue, part(1, 1.0)?, part(2, 1.0)?)
        }
        _ => return None,
    };
    Some(Color([byte(r), byte(g), byte(b), byte(alpha * 255.0)]))
}

fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let reach = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        255.0 * (lightness - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
    })
}

/// The name in `url(#name)` and what comes after it.
pub fn link(text: &str) -> Option<(&str, &str)> {
    let (link, rest) = text.trim().strip_prefix("url(")?.split_once(')')?;
    let link = link.trim_matches(['"', '\'', ' ']);
    Some((link.strip_prefix('#')?, rest.trim()))
}

pub fn transform(text: &str) -> Transform {
    let mut result = Transform::identity();
    for part in text.split(')') {
        let Some((name, values)) = part.split_once('(') else {
            break;
        };
        let v = numbers(values);
        let name = name.trim_matches([',', ' ', '\n', '\r', '\t']);
        let next = match (name, v.as_slice()) {
            ("matrix", [a, b, c, d, e, f]) => Transform::from_row(*a, *b, *c, *d, *e, *f),
            ("translate", [x]) => Transform::from_translate(*x, 0.0),
            ("translate", [x, y]) => Transform::from_translate(*x, *y),
            ("scale", [s]) => Transform::from_scale(*s, *s),
            ("scale", [x, y]) => Transform::from_scale(*x, *y),
            ("rotate", [angle]) => Transform::from_rotate(*angle),
            ("rotate", [angle, x, y]) => Transform::from_rotate_at(*angle, *x, *y),
            ("skewX", [angle]) => Transform::from_skew(angle.to_radians().tan(), 0.0),
            ("skewY", [angle]) => Transform::from_skew(0.0, angle.to_radians().tan()),
            _ => {
                log::warn!("ignoring the transform {part:?}");
                continue;
            }
        };
        result = result.pre_concat(next);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::geometry_map;

    #[test]
    fn numbers_need_no_space() {
        assert_eq!(numbers("1.5.5-3e-1,4 +2"), [1.5, 0.5, -0.3, 4.0, 2.0]);
        assert_eq!(length("2em", 0.0, 10.0), Some(20.0));
        assert_eq!(length("72pt", 0.0, 0.0), Some(96.0));
        assert_eq!(length("50%", 30.0, 0.0), Some(15.0));
        assert_eq!(length("auto", 1.0, 1.0), None);
    }

    #[test]
    fn colors_in_every_notation() {
        let red = Color::rgb(0xFF0000);
        for text in [
            "#f00",
            "#FF0000",
            "red",
            "Red ",
            "rgb(255,0,0)",
            "rgb(100% 0% 0%)",
            "hsl(0, 100%, 50%)",
            "hsl(360deg 100% 50%)",
        ] {
            assert_eq!(color(text), Some(red), "{text}");
        }
        assert_eq!(color("rgba(255,0,0,.5)"), Some(red.with_alpha(128)));
        assert_eq!(color("rgb(255 0 0 / 50%)"), Some(red.with_alpha(128)));
        assert_eq!(color("#ff000080"), Some(red.with_alpha(128)));
        for text in ["", "#ff", "#ggg", "#ééé", "rgb(1)", "nothing", "lab(1 2 3)"] {
            assert_eq!(color(text), None, "{text}");
        }
    }

    #[test]
    fn transforms_run_from_right_to_left() {
        let moved = transform("translate(10,5) scale(2)");
        assert_eq!(geometry_map(moved, [1.0, 1.0]), [12.0, 7.0]);
        let turned = geometry_map(transform("rotate(90 1 1)"), [2.0, 1.0]);
        assert!((turned[0] - 1.0).abs() < 1e-5 && (turned[1] - 2.0).abs() < 1e-5);
        assert_eq!(link("url(#a) red"), Some(("a", "red")));
        assert_eq!(link("url('#a')"), Some(("a", "")));
    }
}
