//! Letters that look different from the rest of their text.

#[cfg(test)]
mod tests;

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::{Color, Id, TextContent};

/// What some letters have of their own. Everything else follows the text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LetterLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strikethrough: Option<bool>,
    /// Replaces the fills of the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// The palette color that `color` follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_style: Option<Id>,
}

/// Part of a text with a look of its own. `start` and `end` count bytes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
    pub look: LetterLook,
}

/// How letters look in the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters<'a> {
    pub font_family: &'a str,
    pub font_size: f32,
    pub font_weight: u16,
    pub letter_spacing: f32,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// `None` for letters that are painted with the fills of the text.
    pub color: Option<Color>,
    pub color_style: Option<Id>,
}

impl LetterLook {
    /// This look with everything that `patch` sets.
    fn patched(&self, patch: &Self) -> Self {
        let family = patch.font_family.as_ref().or(self.font_family.as_ref());
        Self {
            font_family: family.cloned(),
            font_size: patch.font_size.or(self.font_size),
            font_weight: patch.font_weight.or(self.font_weight),
            letter_spacing: patch.letter_spacing.or(self.letter_spacing),
            italic: patch.italic.or(self.italic),
            underline: patch.underline.or(self.underline),
            strikethrough: patch.strikethrough.or(self.strikethrough),
            color: patch.color.or(self.color),
            // A color that is set brings its own link, or none.
            color_style: match patch.color {
                Some(_) => patch.color_style,
                None => self.color_style,
            },
        }
    }

    /// Keeps only what makes a difference to `base`.
    fn reduced(&mut self, base: &Letters<'_>) {
        self.font_family.take_if(|v| *v == base.font_family);
        self.font_size.take_if(|v| *v == base.font_size);
        self.font_weight.take_if(|v| *v == base.font_weight);
        self.letter_spacing.take_if(|v| *v == base.letter_spacing);
        self.italic.take_if(|v| *v == base.italic);
        self.underline.take_if(|v| *v == base.underline);
        self.strikethrough.take_if(|v| *v == base.strikethrough);
    }

    fn is_valid(&self) -> bool {
        self.font_size.is_none_or(|v| v.is_finite() && v > 0.0)
            && self.letter_spacing.is_none_or(f32::is_finite)
    }
}

impl TextContent {
    /// How letters with this look appear in this text.
    pub fn letters<'a>(&'a self, look: Option<&'a LetterLook>) -> Letters<'a> {
        fn own<T: Copy>(value: Option<T>, base: T) -> T {
            value.unwrap_or(base)
        }
        let family = look.and_then(|look| look.font_family.as_deref());
        Letters {
            font_family: family.unwrap_or(&self.font_family),
            font_size: own(look.and_then(|l| l.font_size), self.font_size),
            font_weight: own(look.and_then(|l| l.font_weight), self.font_weight),
            letter_spacing: own(look.and_then(|l| l.letter_spacing), self.letter_spacing),
            italic: own(look.and_then(|l| l.italic), self.italic),
            underline: own(look.and_then(|l| l.underline), self.underline),
            strikethrough: own(look.and_then(|l| l.strikethrough), self.strikethrough),
            color: look.and_then(|look| look.color),
            color_style: look.and_then(|look| look.color_style),
        }
    }

    /// The whole text, cut wherever the look changes.
    pub fn pieces(&self) -> Vec<(Range<usize>, Option<&LetterLook>)> {
        let mut pieces = Vec::with_capacity(self.spans.len() * 2 + 1);
        let mut end = 0;
        for span in &self.spans {
            if span.start > end {
                pieces.push((end..span.start, None));
            }
            pieces.push((span.start..span.end, Some(&span.look)));
            end = span.end;
        }
        if end < self.text.len() || pieces.is_empty() {
            pieces.push((end..self.text.len(), None));
        }
        pieces
    }

    /// The look of the letter at a byte position.
    pub fn letters_at(&self, position: usize) -> Letters<'_> {
        let mut spans = self.spans.iter();
        let span = spans.find(|span| (span.start..span.end).contains(&position));
        self.letters(span.map(|span| &span.look))
    }

    pub fn largest_size(&self) -> f32 {
        let sizes = self.spans.iter().filter_map(|span| span.look.font_size);
        sizes.fold(self.font_size, f32::max)
    }

    /// Changes the look of some letters, or of the whole text. The color of
    /// the whole text is up to its fills.
    pub fn restyle(&mut self, letters: Option<Range<usize>>, patch: &LetterLook) {
        if let Some(letters) = letters {
            self.change_looks(letters, |look| *look = look.patched(patch));
            return;
        }
        let look = self.letters(Some(patch));
        let changed = Self {
            font_family: look.font_family.to_owned(),
            font_size: look.font_size,
            font_weight: look.font_weight,
            letter_spacing: look.letter_spacing,
            italic: look.italic,
            underline: look.underline,
            strikethrough: look.strikethrough,
            ..self.clone()
        };
        *self = changed;
        // Letters that had their own value follow the text again.
        let base = self.clone();
        for span in &mut self.spans {
            span.look = LetterLook {
                color: span.look.color,
                color_style: span.look.color_style,
                ..span.look.patched(patch)
            };
            span.look.reduced(&base.letters(None));
        }
        self.tidy();
    }

    /// Lets letters look like the rest of the text again.
    pub fn clear_looks(&mut self, letters: Option<Range<usize>>) {
        let letters = letters.unwrap_or(0..self.text.len());
        self.change_looks(letters, |look| *look = LetterLook::default());
    }

    fn change_looks(&mut self, letters: Range<usize>, change: impl Fn(&mut LetterLook)) {
        let start = self.text.floor_char_boundary(letters.start);
        let end = self.text.floor_char_boundary(letters.end);
        let mut spans = Vec::new();
        for (piece, look) in self.pieces() {
            // Before, inside and after the letters.
            let cuts = [0, start, end.max(start), self.text.len()];
            for (index, cut) in cuts.windows(2).enumerate() {
                let (start, end) = (piece.start.max(cut[0]), piece.end.min(cut[1]));
                if start < end {
                    let mut look = look.cloned().unwrap_or_default();
                    if index == 1 {
                        change(&mut look);
                        look.reduced(&self.letters(None));
                    }
                    spans.push(TextSpan { start, end, look });
                }
            }
        }
        self.spans = spans;
        self.tidy();
    }

    /// Drops spans without effect and joins equal neighbors.
    fn tidy(&mut self) {
        let mut spans: Vec<TextSpan> = Vec::with_capacity(self.spans.len());
        for span in self.spans.drain(..) {
            if span.start >= span.end || span.look == LetterLook::default() {
                continue;
            }
            match spans.last_mut() {
                Some(last) if last.end == span.start && last.look == span.look => {
                    last.end = span.end;
                }
                _ => spans.push(span),
            }
        }
        self.spans = spans;
    }

    /// Replaces the text. Letters that stay keep their look, and new ones look
    /// like the letter before them.
    pub fn set_text(&mut self, text: &str) {
        let old = std::mem::replace(&mut self.text, text.to_owned());
        if self.spans.is_empty() || old == text {
            return;
        }
        let same = |(a, b): &(char, char)| a == b;
        let kept = old.chars().zip(text.chars()).take_while(same);
        let start: usize = kept.map(|(c, _)| c.len_utf8()).sum();
        let kept = old[start..].chars().rev().zip(text[start..].chars().rev());
        let tail: usize = kept.take_while(same).map(|(c, _)| c.len_utf8()).sum();
        // The bytes from `start` to `end` became those from `start` to `new`.
        let (end, new) = (old.len() - tail, text.len() - tail);
        let is_insertion = start == end;
        for span in &mut self.spans {
            let follows = is_insertion && span.start == start && start > 0;
            span.start = if span.start <= start && !follows {
                span.start
            } else if span.start < end {
                new
            } else {
                span.start - end + new
            };
            span.end = if span.end < start || !is_insertion && span.end == start {
                span.end
            } else if span.end <= end {
                new
            } else {
                span.end - end + new
            };
        }
        self.tidy();
    }

    /// Whether the spans are in order and fit the text.
    pub fn has_valid_spans(&self) -> bool {
        let mut last = 0;
        self.spans.iter().all(|span| {
            let is_ordered = last <= span.start && span.start < span.end;
            last = span.end;
            is_ordered
                && self.text.is_char_boundary(span.start)
                && self.text.is_char_boundary(span.end)
                && span.look.is_valid()
        })
    }
}
