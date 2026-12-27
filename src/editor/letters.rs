//! The letters that are selected while a text is being typed.

use std::ops::Range;

use crate::model::{Color, Id, LetterLook, NodeKind, TextContent};

use super::Editor;

impl Editor {
    /// Selects letters of the selected text by their bytes.
    pub fn set_letters(&mut self, letters: Option<Range<usize>>) {
        let id = self.single().map(|node| node.id);
        self.letters = id.zip(letters);
    }

    /// The selected letters, if part of a text is selected.
    pub fn letters(&self) -> Option<Range<usize>> {
        let (id, letters) = self.letters.as_ref()?;
        let is_selected = self.single().is_some_and(|node| node.id == *id);
        is_selected.then(|| letters.clone())
    }

    /// Gives the selected letters a color, or else the selected items. The
    /// color may follow a palette color.
    pub fn set_color(&mut self, color: Color, style: Option<Id>) {
        if self.letters().is_some() {
            self.restyle_letters(&LetterLook {
                color: Some(color),
                color_style: style,
                ..LetterLook::default()
            });
        } else {
            self.edit_nodes(|node| node.set_main_color(color, style));
        }
    }

    /// Changes the look of the selected letters, or of all selected texts.
    pub fn restyle_letters(&mut self, patch: &LetterLook) {
        let letters = self.letters();
        self.edit_nodes(|node| {
            if let NodeKind::Text(content) = &mut node.kind {
                restyle(content, letters.clone(), patch);
            }
        });
    }
}

/// Texts that change as a whole no longer follow a text style.
pub fn restyle(content: &mut TextContent, letters: Option<Range<usize>>, patch: &LetterLook) {
    let is_all = |range: &Range<usize>| range.start == 0 && range.end >= content.text.len();
    // Colors of a whole text belong to its fills.
    let letters = letters.filter(|range| patch.color.is_some() || !is_all(range));
    if letters.is_none() {
        content.style = None;
    }
    content.restyle(letters, patch);
}
