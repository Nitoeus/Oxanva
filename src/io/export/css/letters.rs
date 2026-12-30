//! Letters with a look of their own, as classes and spans.

use super::rules::font_family;
use super::*;
use crate::model::LetterLook;

impl Writer<'_> {
    /// The HTML of a text. Its case is up to the rules.
    pub(super) fn letters(&mut self, class: &str, content: &TextContent) -> String {
        let mut text = String::new();
        for (range, look) in content.pieces() {
            let part = html::escape_text(&content.text[range]);
            match look {
                Some(look) => {
                    let rules = self.letter_rules(content, look);
                    let class = self.rule(&format!("{class}-part"), &rules);
                    text += &format!("<span class=\"{class}\">{part}</span>");
                }
                None => text += &part,
            }
        }
        text
    }

    fn letter_rules(&mut self, content: &TextContent, look: &LetterLook) -> Vec<String> {
        let mut rules = Vec::new();
        if let Some(color) = look.color {
            let color = self.shared_color(color, look.color_style);
            rules.push(format!("color: {color}"));
        }
        rules.extend(look.font_family.as_deref().map(font_family));
        rules.extend(look.font_size.map(|v| format!("font-size: {}", px(v))));
        rules.extend(look.font_weight.map(|v| format!("font-weight: {v}")));
        let spacing = look.letter_spacing;
        rules.extend(spacing.map(|v| format!("letter-spacing: {}", px(v))));
        let italic = look.italic;
        rules.extend(
            italic.map(|on| format!("font-style: {}", if on { "italic" } else { "normal" })),
        );

        // Lines of the whole text also run through its parts: a part can add
        // lines, but not remove them.
        let mut lines = Vec::new();
        for (own, base, name) in [
            (look.underline, content.underline, "underline"),
            (look.strikethrough, content.strikethrough, "line-through"),
        ] {
            match (own, base) {
                (Some(true), false) => lines.push(name),
                (Some(false), true) => self.simplified = true,
                _ => {}
            }
        }
        if !lines.is_empty() {
            rules.push(format!("text-decoration: {}", lines.join(" ")));
        }
        rules
    }
}
