//! Text layout and glyph outlines. The canvas and every export format use the
//! same outlines, so text looks identical everywhere.

mod lines;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, CacheKeyFlags, Command, Family, FontSystem, Metrics, Shaping,
    Style, SwashCache, Weight, Wrap, fontdb,
};
use tiny_skia::{Path, PathBuilder};

use crate::model::{Color, Letters, TextAlign, TextContent};

/// Shaped texts kept before the cache starts over.
const CACHE_LIMIT: usize = 1024;

pub struct ShapedText {
    pub size: [f32; 2],
    /// Distance from the top to the line that the first letters stand on.
    pub baseline: f32,
    /// All letters. `None` for blank text.
    pub outline: Option<Path>,
    /// The letters by color, where `None` stands for the fills of the text.
    /// Empty if no letter has a color of its own.
    pub colors: Vec<(Option<Color>, Path)>,
}

/// Letters that look the same.
struct Piece<'a> {
    text: String,
    look: Letters<'a>,
}

#[derive(PartialEq, Eq, Hash)]
struct PieceEntry {
    text: String,
    family: String,
    numbers: [u32; 3],
    /// Italic, underline and strikethrough.
    flags: [bool; 3],
    color: Option<[u8; 4]>,
}

#[derive(PartialEq, Eq, Hash)]
struct CacheEntry {
    pieces: Vec<PieceEntry>,
    line_height: u32,
    width: u32,
    align: u8,
}

struct Engine {
    fonts: FontSystem,
    glyphs: SwashCache,
    shaped: HashMap<CacheEntry, Arc<ShapedText>>,
}

/// Loading system fonts takes a moment, so it happens once, on first use.
static ENGINE: LazyLock<Mutex<Engine>> = LazyLock::new(|| {
    Mutex::new(Engine {
        fonts: FontSystem::new(),
        glyphs: SwashCache::new(),
        shaped: HashMap::new(),
    })
});

fn pieces(content: &TextContent) -> Vec<Piece<'_>> {
    let pieces = content.pieces().into_iter().map(|(range, look)| Piece {
        text: content.shown(&content.text[range]),
        look: content.letters(look),
    });
    pieces.collect()
}

/// Lays out `content`. `box_width` only matters when auto size is off.
pub fn shape(content: &TextContent, box_width: f32) -> Arc<ShapedText> {
    let width = (!content.auto_size).then_some(box_width.max(1.0));
    let pieces = pieces(content);
    let entries = pieces.iter().map(|Piece { text, look }| PieceEntry {
        text: text.clone(),
        family: look.font_family.to_owned(),
        numbers: [
            look.font_size,
            f32::from(look.font_weight),
            look.letter_spacing,
        ]
        .map(f32::to_bits),
        flags: [look.italic, look.underline, look.strikethrough],
        color: look.color.map(|color| color.0),
    });
    let entry = CacheEntry {
        pieces: entries.collect(),
        line_height: content.line_height.to_bits(),
        width: width.unwrap_or(-1.0).to_bits(),
        align: content.align as u8,
    };
    // A panic in another thread cannot leave the caches half written in a
    // harmful way, so keep using them.
    let mut engine = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(shaped) = engine.shaped.get(&entry) {
        return Arc::clone(shaped);
    }
    let shaped = Arc::new(engine.shape(content, &pieces, width));
    if engine.shaped.len() >= CACHE_LIMIT {
        engine.shaped.clear();
    }
    engine.shaped.insert(entry, Arc::clone(&shaped));
    shaped
}

/// Names of all installed font families, sorted.
pub fn font_families() -> Vec<String> {
    let engine = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut names: Vec<String> = engine
        .fonts
        .db()
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The font file, and the face in it, that letters are drawn with.
pub fn font_file(look: &Letters<'_>) -> Option<(Vec<u8>, u32)> {
    let engine = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
    let database = engine.fonts.db();
    let face = database.query(&fontdb::Query {
        families: &[Family::Name(look.font_family), Family::SansSerif],
        weight: Weight(look.font_weight),
        style: style(look),
        ..fontdb::Query::default()
    })?;
    database.with_face_data(face, |data, index| (data.to_vec(), index))
}

fn style(look: &Letters<'_>) -> Style {
    if look.italic {
        Style::Italic
    } else {
        Style::Normal
    }
}

fn metrics(font_size: f32, line_height: f32) -> Metrics {
    let font_size = font_size.clamp(0.1, 4000.0);
    Metrics::new(font_size, (font_size * line_height).max(0.1))
}

impl Engine {
    fn shape(
        &mut self,
        content: &TextContent,
        pieces: &[Piece<'_>],
        width: Option<f32>,
    ) -> ShapedText {
        let mut buffer = self.layout(content, pieces, width);
        let mut size = measure(&buffer);
        if width.is_none() && content.align != TextAlign::Left {
            // Lines can only be aligned inside a known width.
            size[0] = size[0].ceil();
            buffer = self.layout(content, pieces, Some(size[0]));
        }
        let baseline = buffer.layout_runs().next().map_or(0.0, |run| run.line_y);
        let mut colors = self.outlines(&buffer, pieces);
        let outline = match colors.as_slice() {
            [] => None,
            [(None, _)] => colors.pop().map(|(_, path)| path),
            _ => {
                let mut all = PathBuilder::new();
                for (_, path) in &colors {
                    all.push_path(path);
                }
                all.finish()
            }
        };
        ShapedText {
            size,
            baseline,
            outline,
            colors,
        }
    }

    fn layout(
        &mut self,
        content: &TextContent,
        pieces: &[Piece<'_>],
        width: Option<f32>,
    ) -> Buffer {
        let line_height = content.line_height;
        let base = metrics(content.font_size, line_height);
        let mut buffer = Buffer::new(&mut self.fonts, base);
        buffer.set_wrap(if content.auto_size {
            Wrap::None
        } else {
            Wrap::WordOrGlyph
        });
        buffer.set_size(width, None);
        let align = match content.align {
            TextAlign::Left => Align::Left,
            TextAlign::Center => Align::Center,
            TextAlign::Right => Align::Right,
            TextAlign::Justify => Align::Justified,
        };
        let attributes = |look: &Letters<'_>, index: usize| {
            let metrics = metrics(look.font_size, line_height);
            Attrs::new()
                .weight(Weight(look.font_weight))
                .style(style(look))
                .letter_spacing(look.letter_spacing / metrics.font_size)
                .metrics(metrics)
                .metadata(index)
        };
        let spans = pieces.iter().enumerate().map(|(index, piece)| {
            let attributes = attributes(&piece.look, index);
            let family = Family::Name(piece.look.font_family);
            (piece.text.as_str(), attributes.family(family))
        });
        let family = Family::Name(&content.font_family);
        let base = attributes(&content.letters(None), 0).family(family);
        buffer.set_rich_text(spans, &base, Shaping::Advanced, Some(align));
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    /// Outlines of all letters, one for each color.
    fn outlines(&mut self, buffer: &Buffer, pieces: &[Piece<'_>]) -> Vec<(Option<Color>, Path)> {
        let mut paths: Vec<(Option<Color>, PathBuilder)> = Vec::new();
        let mut path_of = |piece: usize| {
            let color = pieces.get(piece).and_then(|piece| piece.look.color);
            let known = paths.iter().position(|(known, _)| *known == color);
            known.unwrap_or_else(|| {
                paths.push((color, PathBuilder::new()));
                paths.len() - 1
            })
        };
        let places: Vec<usize> = (0..pieces.len()).map(&mut path_of).collect();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let Some(place) = places.get(glyph.metadata) else {
                    continue;
                };
                let path = &mut paths[*place].1;
                let (key, _, _) = CacheKey::new(
                    glyph.font_id,
                    glyph.glyph_id,
                    glyph.font_size,
                    (0.0, 0.0),
                    glyph.font_weight,
                    glyph.cache_key_flags | CacheKeyFlags::DISABLE_HINTING,
                );
                let x = glyph.x + glyph.font_size * glyph.x_offset;
                let y = run.line_y + glyph.y - glyph.font_size * glyph.y_offset;
                let commands = self.glyphs.get_outline_commands(&mut self.fonts, key);
                for command in commands.unwrap_or_default() {
                    add_command(path, command, x, y);
                }
            }
        }
        for line in lines::find(buffer, pieces) {
            line.add_to(&mut paths[places[line.piece]].1);
        }
        let paths = paths.into_iter();
        paths
            .filter_map(|(color, path)| Some((color, path.finish()?)))
            .collect()
    }
}

fn measure(buffer: &Buffer) -> [f32; 2] {
    buffer
        .layout_runs()
        .fold([0.0, 0.0], |[width, height], run| {
            [
                f32::max(width, run.line_w),
                f32::max(height, run.line_top + run.line_height),
            ]
        })
}

/// Font outlines point up, the canvas points down.
fn add_command(path: &mut PathBuilder, command: &Command, x: f32, y: f32) {
    match command {
        Command::MoveTo(p) => path.move_to(x + p.x, y - p.y),
        Command::LineTo(p) => path.line_to(x + p.x, y - p.y),
        Command::QuadTo(c, p) => path.quad_to(x + c.x, y - c.y, x + p.x, y - p.y),
        Command::CurveTo(a, b, p) => {
            path.cubic_to(x + a.x, y - a.y, x + b.x, y - b.y, x + p.x, y - p.y);
        }
        Command::Close => path.close(),
    }
}
