//! Text helpers shared by the exporters.

use std::collections::HashSet;
use std::fmt::Write;

use tiny_skia::{Path, PathSegment, Transform};

/// A number with at most three decimals and no trailing zeros.
pub fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// `matrix(...)` values in the order SVG, CSS and PDF share.
pub fn matrix(t: Transform) -> [String; 6] {
    let exact = |value: f32| {
        let text = format!("{value:.6}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text == "-0" { "0" } else { text }.to_owned()
    };
    [
        exact(t.sx),
        exact(t.ky),
        exact(t.kx),
        exact(t.sy),
        number(t.tx),
        number(t.ty),
    ]
}

/// SVG path commands.
pub fn path_data(path: &Path) -> String {
    let mut text = String::new();
    let mut add = |command: char, points: &[tiny_skia::Point]| {
        text.push(command);
        for (index, point) in points.iter().enumerate() {
            let space = if index == 0 { "" } else { " " };
            write!(text, "{space}{} {}", number(point.x), number(point.y))
                .expect("writing to a string cannot fail");
        }
    };
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => add('M', &[p]),
            PathSegment::LineTo(p) => add('L', &[p]),
            PathSegment::QuadTo(a, p) => add('Q', &[a, p]),
            PathSegment::CubicTo(a, b, p) => add('C', &[a, b, p]),
            PathSegment::Close => add('Z', &[]),
        }
    }
    text
}

/// Lower-case ASCII words joined by dashes. Turkish letters lose their marks.
pub fn slug(name: &str, fallback: &str) -> String {
    let mut slug = String::new();
    for letter in name.chars().flat_map(char::to_lowercase) {
        let plain = match letter {
            'ı' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' => 'u',
            'ö' => 'o',
            'ç' => 'c',
            other => other,
        };
        if plain.is_ascii_alphanumeric() {
            slug.push(plain);
        } else if plain == '\u{307}' {
            // The dot that lower-casing "İ" leaves behind.
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        fallback.to_owned()
    } else {
        slug.to_owned()
    }
}

/// Names that Windows refuses as file names, whatever their extension.
const RESERVED: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

/// Keeps a layer name readable but safe as a file name.
pub fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            let forbidden = c.is_control() || r#"<>:"/\|?*"#.contains(c);
            if forbidden { '-' } else { c }
        })
        .take(80)
        .collect();
    let safe = safe.trim().trim_end_matches('.').trim();
    let stem = safe.split('.').next().unwrap_or_default().to_lowercase();
    let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    if safe.is_empty() || RESERVED.contains(&stem) {
        format!("_{safe}")
    } else {
        safe.to_owned()
    }
}

/// Hands out names that do not repeat, ignoring case.
#[derive(Default)]
pub struct UniqueNames(HashSet<String>);

impl UniqueNames {
    pub fn get(&mut self, wanted: &str) -> String {
        let mut name = wanted.to_owned();
        let mut count = 2;
        while !self.0.insert(name.to_lowercase()) {
            name = format!("{wanted}-{count}");
            count += 1;
        }
        name
    }
}

/// Escapes text for XML attributes and content.
pub fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            c if c.is_control() => escaped.push(' '),
            c => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!(number(10.0), "10");
        assert_eq!(number(1.0 / 3.0), "0.333");
        assert_eq!(number(-0.0001), "0");
        assert_eq!(number(100.5), "100.5");
    }

    #[test]
    fn names_become_safe() {
        assert_eq!(slug("Başla Butonu!", "x"), "basla-butonu");
        assert_eq!(slug("İLERİ", "x"), "ileri");
        assert_eq!(slug("***", "x"), "x");
        assert_eq!(file_name("Menu / Start?"), "Menu - Start-");
        assert_eq!(file_name("COM1"), "_COM1");
        assert_eq!(file_name("Compass"), "Compass");
        assert_eq!(file_name(" . "), "_");
        let mut names = UniqueNames::default();
        assert_eq!(names.get("A"), "A");
        assert_eq!(names.get("a"), "a-2");
        assert_eq!(names.get("A"), "A-3");
    }

    #[test]
    fn xml_is_escaped() {
        assert_eq!(escape_xml("a<b & \"c\"\n"), "a&lt;b &amp; &quot;c&quot; ");
    }
}
