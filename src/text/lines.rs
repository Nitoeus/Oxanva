//! Lines under and through text.

use cosmic_text::Buffer;
use tiny_skia::{Path, PathBuilder, PathSegment};

use super::Piece;

/// Shares of the font size, measured from the baseline.
const UNDERLINE: f32 = 0.11;
const STRIKETHROUGH: f32 = -0.28;
const THICKNESS: f32 = 0.06;

pub struct Line {
    /// Index of the letters that the line belongs to.
    pub piece: usize,
    left: f32,
    right: f32,
    top: f32,
    height: f32,
}

/// Finds the lines that letters ask for.
pub fn find(buffer: &Buffer, pieces: &[Piece<'_>]) -> Vec<Line> {
    let mut lines = Vec::new();
    for run in buffer.layout_runs() {
        for glyphs in run.glyphs.chunk_by(|a, b| a.metadata == b.metadata) {
            let piece = glyphs[0].metadata;
            let Some(look) = pieces.get(piece).map(|piece| piece.look) else {
                continue;
            };
            let left = glyphs.iter().map(|g| g.x).fold(f32::MAX, f32::min);
            let right = glyphs.iter().map(|g| g.x + g.w).fold(f32::MIN, f32::max);
            let height = (THICKNESS * look.font_size).max(0.1);
            let places = [
                (look.underline, UNDERLINE),
                (look.strikethrough, STRIKETHROUGH),
            ];
            for (_, place) in places.into_iter().filter(|(is_on, _)| *is_on) {
                lines.push(Line {
                    piece,
                    left,
                    right,
                    top: run.line_y + place * look.font_size - height / 2.0,
                    height,
                });
            }
        }
    }
    lines
}

impl Line {
    pub fn add_to(&self, path: &mut PathBuilder) {
        // Shapes that turn in opposite directions would cancel each other
        // where they overlap.
        let is_clockwise = path.clone().finish().is_none_or(|path| area(&path) >= 0.0);
        let (left, right, top) = (self.left, self.right, self.top);
        let bottom = top + self.height;
        path.move_to(left, top);
        if is_clockwise {
            path.line_to(right, top);
            path.line_to(right, bottom);
            path.line_to(left, bottom);
        } else {
            path.line_to(left, bottom);
            path.line_to(right, bottom);
            path.line_to(right, top);
        }
        path.close();
    }
}
/// Signed area; positive when most of the path turns clockwise on the screen.
fn area(path: &Path) -> f32 {
    let mut total = 0.0;
    let (mut start, mut last) = ([0.0; 2], [0.0; 2]);
    for segment in path.segments() {
        let end = match segment {
            PathSegment::MoveTo(p) => {
                start = [p.x, p.y];
                last = start;
                continue;
            }
            PathSegment::LineTo(p) | PathSegment::QuadTo(_, p) | PathSegment::CubicTo(_, _, p) => {
                [p.x, p.y]
            }
            PathSegment::Close => start,
        };
        total += last[0] * end[1] - end[0] * last[1];
        last = end;
    }
    total
}
