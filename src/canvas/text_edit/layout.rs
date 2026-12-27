//! Lays text out for egui's text editor, close to how it is drawn.

use std::ops::Range;
use std::sync::Arc;

use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use eframe::egui::text::{ByteIndex, LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Align, Color32, Context, FontData, FontFamily, FontId, Galley, Stroke, Ui};

use crate::model::{Letters, TextContent};
use crate::text;

pub struct Look {
    pub zoom: f32,
    /// For letters without a color of their own.
    pub color: Color32,
    pub align: Align,
    pub wrap: f32,
    /// Letters to mark while another part of the window has the keyboard.
    pub marked: Option<(Range<usize>, Color32)>,
}

/// Makes the letters' real font available to egui's text editor.
fn font(ctx: &Context, letters: &Letters<'_>) -> FontFamily {
    let slant = if letters.italic { "italic" } else { "upright" };
    let name = format!(
        "edit-{}-{}-{slant}",
        letters.font_family, letters.font_weight
    );
    let family = FontFamily::Name(name.as_str().into());
    let is_known = ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family));
    if is_known {
        return family;
    }
    let Some((data, index)) = text::font_file(letters) else {
        return FontFamily::Proportional;
    };
    let mut font = FontData::from_owned(data);
    font.index = index;
    ctx.add_font(FontInsert::new(
        &name,
        font,
        vec![InsertFontFamily {
            family,
            priority: FontPriority::Highest,
        }],
    ));
    // The font can be used from the next frame on.
    ctx.request_repaint();
    FontFamily::Proportional
}

fn format(ctx: &Context, content: &TextContent, letters: &Letters<'_>, look: &Look) -> TextFormat {
    let zoom = look.zoom;
    let color = letters.color.map_or(look.color, |color| {
        let [r, g, b, _] = color.0;
        Color32::from_rgb(r, g, b)
    });
    let line = |is_on: bool| {
        let width = (letters.font_size * zoom * 0.06).max(1.0);
        if is_on {
            Stroke::new(width, color)
        } else {
            Stroke::NONE
        }
    };
    TextFormat {
        underline: line(letters.underline),
        strikethrough: line(letters.strikethrough),
        font_id: FontId::new((letters.font_size * zoom).max(1.0), font(ctx, letters)),
        extra_letter_spacing: letters.letter_spacing * zoom,
        line_height: Some(letters.font_size * content.line_height * zoom),
        color,
        ..TextFormat::default()
    }
}

/// `content` holds the text of the editor.
pub fn galley(ui: &Ui, content: &TextContent, look: &Look) -> Arc<Galley> {
    let job = job(ui.ctx(), content, look);
    ui.fonts_mut(|fonts| {
        if job.sections.len() < 2 {
            return fonts.layout_job(job);
        }
        let galley = fonts.layout_job(job.clone());
        fonts.layout_job(on_one_line(job, &galley))
    })
}

/// The editor centers every font in its own line height. This changes the
/// line heights so that all letters of a row stand on the same line.
fn on_one_line(mut job: LayoutJob, galley: &Galley) -> LayoutJob {
    let old = std::mem::take(&mut job.sections);
    let mut at = 0;
    let mut letters = job.text.char_indices().map(|(at, c)| at + c.len_utf8());
    let mut index = 0;
    for row in &galley.rows {
        let height = row.glyphs.iter().map(|g| g.line_height);
        let height = height.fold(0.0, f32::max);
        // How far the letters stand above the end of the row.
        let depths = row.glyphs.iter();
        let depths = depths.map(|g| (height + g.font_height) / 2.0 - g.font_ascent);
        let depth = depths.fold(f32::MAX, f32::min);
        let heights = row.glyphs.iter();
        let mut heights = heights.map(|g| 2.0 * (depth + g.font_ascent) - g.font_height);
        for _ in 0..row.glyphs.len() + usize::from(row.ends_with_newline) {
            let Some(end) = letters.next() else {
                break;
            };
            while old.get(index).is_some_and(|s| s.byte_range.end.0 <= at) {
                index += 1;
            }
            let Some(section) = old.get(index) else {
                break;
            };
            let line_height = heights.next().or(section.format.line_height);
            match job.sections.last_mut() {
                Some(last)
                    if at > section.byte_range.start.0
                        && last.format.line_height == line_height =>
                {
                    last.byte_range.end = ByteIndex(end);
                }
                _ => {
                    let mut section = section.clone();
                    section.byte_range = ByteIndex(at)..ByteIndex(end);
                    section.format.line_height = line_height;
                    job.sections.push(section);
                }
            }
            at = end;
        }
    }
    job
}

fn job(ctx: &Context, content: &TextContent, look: &Look) -> LayoutJob {
    let mut job = LayoutJob {
        wrap: TextWrapping::wrap_at_width(look.wrap),
        halign: look.align,
        ..LayoutJob::default()
    };
    let mark = look.marked.as_ref();
    let marked = mark.map_or(0..0, |(range, _)| range.clone());
    for (piece, own) in content.pieces() {
        let format = format(ctx, content, &content.letters(own), look);
        // Cut at the ends of the mark too.
        let cuts = [marked.start, marked.end].map(|cut| cut.clamp(piece.start, piece.end));
        let parts = [
            (piece.start..cuts[0], false),
            (cuts[0]..cuts[1], true),
            (cuts[1]..piece.end, false),
        ];
        for (part, is_marked) in parts {
            if part.is_empty() && !(piece.is_empty() && !is_marked) {
                continue;
            }
            let mut format = format.clone();
            if let Some((_, color)) = mark.filter(|_| is_marked) {
                format.background = *color;
            }
            job.append(&content.text[part], 0.0, format);
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LetterLook;

    #[test]
    fn letters_of_all_sizes_stand_on_one_line() {
        let mut content = TextContent::new("small BIG\nsmall\n\nBIG small", 20.0);
        let big = LetterLook {
            font_size: Some(50.0),
            ..LetterLook::default()
        };
        content.restyle(Some(6..9), &big);
        content.restyle(Some(17..20), &big);
        let look = Look {
            zoom: 1.0,
            color: Color32::BLACK,
            align: Align::LEFT,
            wrap: f32::INFINITY,
            marked: None,
        };
        let ctx = Context::default();
        let mut found = None;
        for _ in 0..3 {
            let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                found = Some(galley(ui, &content, &look));
            });
            output.textures_delta.clear();
        }
        let galley = found.unwrap();
        assert_eq!(galley.text(), content.text);
        assert_eq!(galley.rows.len(), 4);
        for row in &galley.rows {
            let mut places = row.glyphs.iter().map(|glyph| glyph.pos.y);
            let first = places.next().unwrap_or_default();
            assert!(places.all(|y| (y - first).abs() <= 1.0));
        }
        let heights: Vec<_> = galley.rows.iter().map(|row| row.size.y).collect();
        let expected = [50.0, 20.0, 20.0, 50.0].map(|size| size * content.line_height);
        let mut pairs = heights.iter().zip(expected);
        assert!(pairs.all(|(a, b)| (a - b).abs() <= 1.0), "{heights:?}");
    }
}
