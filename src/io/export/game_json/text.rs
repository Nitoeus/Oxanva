//! Fonts and the looks of single letters.

use serde_json::{Value, json};

use super::rounded;
use crate::model::TextContent;

pub fn font(text: &TextContent) -> Value {
    json!({
        "family": text.font_family,
        "size": rounded(text.font_size),
        "weight": text.font_weight,
        "line_height": rounded(text.line_height),
        "letter_spacing": rounded(text.letter_spacing),
        "align": text.align,
        "vertical_align": text.vertical,
        "italic": text.italic,
        "underline": text.underline,
        "strikethrough": text.strikethrough,
    })
}

/// The text cut wherever its look changes. The parts together give the text.
pub fn parts(content: &TextContent) -> Value {
    let parts = content.pieces().into_iter().map(|(range, look)| {
        let look = content.letters(look);
        json!({
            "text": content.shown(&content.text[range]),
            "family": look.font_family,
            "size": rounded(look.font_size),
            "weight": look.font_weight,
            "letter_spacing": rounded(look.letter_spacing),
            "italic": look.italic,
            "underline": look.underline,
            "strikethrough": look.strikethrough,
            "color": look.color.map(|color| color.hex()),
        })
    });
    parts.collect()
}
