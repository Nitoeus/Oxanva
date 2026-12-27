use serde::{Deserialize, Serialize};

use super::{Id, TextSpan};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    /// Every line but the last one of a paragraph fills the box.
    Justify,
}

impl TextAlign {
    /// The places a stack can put its children at.
    pub const ENDS: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    /// Share of the free space that goes before the content.
    pub fn share(self) -> f32 {
        match self {
            Self::Left | Self::Justify => 0.0,
            Self::Center => 0.5,
            Self::Right => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerticalAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

impl VerticalAlign {
    /// Share of the free height that goes above the text.
    pub fn share(self) -> f32 {
        match self {
            Self::Top => 0.0,
            Self::Middle => 0.5,
            Self::Bottom => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextCase {
    #[default]
    AsTyped,
    Upper,
    Lower,
}

impl TextCase {
    pub const ALL: [Self; 3] = [Self::AsTyped, Self::Upper, Self::Lower];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextContent {
    pub text: String,
    pub font_family: String,
    pub font_size: f32,
    /// CSS weight, 100 to 900.
    pub font_weight: u16,
    /// Multiple of the font size.
    pub line_height: f32,
    /// Extra space between letters, in canvas units.
    pub letter_spacing: f32,
    pub align: TextAlign,
    /// Where the text sits in a box that is higher than it.
    #[serde(default)]
    pub vertical: VerticalAlign,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strikethrough: bool,
    #[serde(default)]
    pub case: TextCase,
    /// Changes case by the Turkish rules, where i belongs to İ and ı to I.
    #[serde(default)]
    pub turkish: bool,
    /// The box follows the text. When off, text wraps at the box width.
    pub auto_size: bool,
    /// The text style that this text follows.
    #[serde(default)]
    pub style: Option<Id>,
    /// Letters with a look of their own, in order and without overlaps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<TextSpan>,
}

impl TextContent {
    pub fn new(text: &str, font_size: f32) -> Self {
        Self {
            text: text.to_owned(),
            font_family: "Segoe UI".to_owned(),
            font_size,
            font_weight: 400,
            line_height: 1.3,
            letter_spacing: 0.0,
            align: TextAlign::Left,
            vertical: VerticalAlign::Top,
            italic: false,
            underline: false,
            strikethrough: false,
            case: TextCase::AsTyped,
            turkish: false,
            auto_size: true,
            style: None,
            spans: Vec::new(),
        }
    }

    /// The text as it is shown.
    pub fn shown_text(&self) -> String {
        self.shown(&self.text)
    }

    /// Part of the text as it is shown.
    pub fn shown(&self, part: &str) -> String {
        match self.case {
            TextCase::AsTyped => part.to_owned(),
            TextCase::Upper if self.turkish => part.replace('i', "İ").to_uppercase(),
            TextCase::Upper => part.to_uppercase(),
            TextCase::Lower if self.turkish => {
                part.replace('I', "ı").replace('İ', "i").to_lowercase()
            }
            TextCase::Lower => part.to_lowercase(),
        }
    }

    /// The same look with a style's font. The text, its box and its alignment
    /// stay.
    pub fn with_style(&self, style: &Self) -> Self {
        Self {
            text: self.text.clone(),
            align: self.align,
            vertical: self.vertical,
            auto_size: self.auto_size,
            style: self.style,
            spans: self.spans.clone(),
            ..style.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_letters_keep_their_dots() {
        let mut content = TextContent::new("Girişi", 10.0);
        content.case = TextCase::Upper;
        assert_eq!(content.shown_text(), "GIRIŞI");
        content.turkish = true;
        assert_eq!(content.shown_text(), "GİRİŞİ");
        content.text = "IŞIK İL".to_owned();
        content.case = TextCase::Lower;
        assert_eq!(content.shown_text(), "ışık il");
    }

    #[test]
    fn styles_leave_text_and_place_alone() {
        let mut content = TextContent::new("keep", 10.0);
        content.align = TextAlign::Right;
        let mut style = TextContent::new("drop", 40.0);
        style.italic = true;
        let styled = content.with_style(&style);
        assert_eq!((styled.text.as_str(), styled.font_size), ("keep", 40.0));
        assert!(styled.italic && styled.align == TextAlign::Right);
    }
}
