//! The properties that elements pass on to what is inside them.

use super::css::Declared;
use super::values::{color, length, link, numbers, share};
use crate::model::{Color, StrokeCap, StrokeJoin, TextAlign, TextCase};

/// What a shape is painted with, before links are followed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink<'a> {
    None,
    Color(Color),
    /// The `color` property where it is used.
    Current,
    /// A gradient or pattern, and what to use if it does not exist.
    Link(&'a str, Option<Color>),
}

impl<'a> Ink<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        if let Some((name, fallback)) = link(text) {
            return Some(Self::Link(name, color(fallback)));
        }
        match text {
            "none" => Some(Self::None),
            _ if text.eq_ignore_ascii_case("currentcolor") => Some(Self::Current),
            _ => color(text).map(Self::Color),
        }
    }
}

#[derive(Clone)]
pub struct Font<'a> {
    /// A list of names, best first.
    pub families: &'a str,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub case: TextCase,
    pub letter_spacing: f32,
    pub align: TextAlign,
    /// How far the text sits below its point, as a share of the font size.
    pub drop: f32,
    pub keeps_space: bool,
}

#[derive(Clone)]
pub struct Style<'a> {
    pub color: Color,
    pub fill: Ink<'a>,
    pub fill_opacity: f32,
    pub stroke: Ink<'a>,
    pub stroke_opacity: f32,
    pub stroke_width: f32,
    pub dash: Vec<f32>,
    pub dash_offset: f32,
    pub cap: StrokeCap,
    pub join: StrokeJoin,
    pub even_odd: bool,
    pub clip_even_odd: bool,
    pub is_hidden: bool,
    pub has_markers: bool,
    pub font: Font<'a>,
}

impl Default for Style<'_> {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            fill: Ink::Color(Color::BLACK),
            fill_opacity: 1.0,
            stroke: Ink::None,
            stroke_opacity: 1.0,
            stroke_width: 1.0,
            dash: Vec::new(),
            dash_offset: 0.0,
            cap: StrokeCap::Flat,
            join: StrokeJoin::Miter,
            even_odd: false,
            clip_even_odd: false,
            is_hidden: false,
            has_markers: false,
            font: Font {
                families: "sans-serif",
                size: 16.0,
                weight: 400,
                italic: false,
                underline: false,
                strikethrough: false,
                case: TextCase::AsTyped,
                letter_spacing: 0.0,
                align: TextAlign::Left,
                drop: 0.0,
                keeps_space: false,
            },
        }
    }
}

fn set<T>(target: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *target = value;
    }
}

impl<'a> Style<'a> {
    /// The style of an element inside one with this style. Values that make
    /// no sense, and `inherit`, change nothing. `whole` is the length that
    /// percentages are taken of.
    pub fn inherited(&self, declared: &Declared<'a>, whole: f32) -> Self {
        let mut style = self.clone();
        style.font.inherit(declared);
        let size = style.font.size;
        let get = |name| declared.get(name);
        let measure = |name| get(name).and_then(|text| length(text, whole, size));

        set(&mut style.color, get("color").and_then(color));
        set(&mut style.fill, get("fill").and_then(Ink::parse));
        set(&mut style.stroke, get("stroke").and_then(Ink::parse));
        set(&mut style.fill_opacity, get("fill-opacity").and_then(share));
        set(
            &mut style.stroke_opacity,
            get("stroke-opacity").and_then(share),
        );
        set(&mut style.stroke_width, measure("stroke-width"));
        set(&mut style.dash_offset, measure("stroke-dashoffset"));
        if let Some(dash) = get("stroke-dasharray").filter(|text| *text != "inherit") {
            style.dash = numbers(dash);
        }
        let cap = match get("stroke-linecap") {
            Some("butt") => Some(StrokeCap::Flat),
            Some("round") => Some(StrokeCap::Round),
            Some("square") => Some(StrokeCap::Square),
            _ => None,
        };
        set(&mut style.cap, cap);
        let join = match get("stroke-linejoin") {
            Some("round") => Some(StrokeJoin::Round),
            Some("bevel") => Some(StrokeJoin::Bevel),
            Some("miter" | "miter-clip" | "arcs") => Some(StrokeJoin::Miter),
            _ => None,
        };
        set(&mut style.join, join);
        let rule = |name| match get(name) {
            Some("evenodd") => Some(true),
            Some("nonzero") => Some(false),
            _ => None,
        };
        set(&mut style.even_odd, rule("fill-rule"));
        set(&mut style.clip_even_odd, rule("clip-rule"));
        let hidden = match get("visibility") {
            Some("hidden" | "collapse") => Some(true),
            Some("visible") => Some(false),
            _ => None,
        };
        set(&mut style.is_hidden, hidden);
        for name in ["marker", "marker-start", "marker-mid", "marker-end"] {
            set(&mut style.has_markers, get(name).map(|text| text != "none"));
        }
        style
    }
}

impl<'a> Font<'a> {
    fn inherit(&mut self, declared: &Declared<'a>) {
        let get = |name| declared.get(name);
        let families = get("font-family").filter(|text| *text != "inherit");
        set(&mut self.families, families);
        let size = get("font-size").and_then(|text| length(text, self.size, self.size));
        set(&mut self.size, size);
        let weight = match get("font-weight") {
            Some("normal") => Some(400),
            Some("bold" | "bolder") => Some(700),
            Some("lighter") => Some(300),
            Some(text) => text.parse().ok().map(|weight: u16| weight.clamp(100, 900)),
            None => None,
        };
        set(&mut self.weight, weight);
        let italic = get("font-style").filter(|text| *text != "inherit");
        set(&mut self.italic, italic.map(|text| text != "normal"));
        // Lines under a text also run under the parts inside it.
        for name in ["text-decoration", "text-decoration-line"] {
            let lines = get(name).unwrap_or_default();
            self.underline |= lines.contains("underline");
            self.strikethrough |= lines.contains("line-through");
        }
        let case = match get("text-transform") {
            Some("uppercase") => Some(TextCase::Upper),
            Some("lowercase") => Some(TextCase::Lower),
            Some("none") => Some(TextCase::AsTyped),
            _ => None,
        };
        set(&mut self.case, case);
        let spacing = match get("letter-spacing") {
            Some("normal") => Some(0.0),
            Some(text) => length(text, 0.0, self.size),
            None => None,
        };
        set(&mut self.letter_spacing, spacing);
        let align = match get("text-anchor") {
            Some("start") => Some(TextAlign::Left),
            Some("middle") => Some(TextAlign::Center),
            Some("end") => Some(TextAlign::Right),
            _ => None,
        };
        set(&mut self.align, align);
        for name in ["dominant-baseline", "alignment-baseline"] {
            let drop = match get(name) {
                Some("middle") => Some(0.26),
                Some("central") => Some(0.35),
                Some("hanging" | "text-before-edge") => Some(0.8),
                Some("text-after-edge" | "ideographic") => Some(-0.2),
                Some("auto" | "alphabetic" | "baseline") => Some(0.0),
                _ => None,
            };
            set(&mut self.drop, drop);
        }
        set(
            &mut self.keeps_space,
            get("space").map(|text| text == "preserve"),
        );
    }
}
