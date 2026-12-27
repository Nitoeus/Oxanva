//! Reading colors from the canvas.

use super::*;
use crate::render::has_background_blur;

/// Pixels around the point that a blur gets to see.
const SURROUNDINGS: u32 = 150;

impl NodeCache {
    /// The color shown at a canvas point, or `None` where there is none.
    pub fn color_at(
        &self,
        document: &Document,
        boards: &[Arc<Artboard>],
        point: [f32; 2],
        scale: f32,
    ) -> Option<Color> {
        let board = boards.iter().rev().find(|b| b.bounds.contains(point))?;
        let mut nodes = board.nodes.iter();
        let is_blurred = nodes.any(|node| has_background_blur(document, node));
        let margin = if is_blurred { SURROUNDINGS } else { 0 };
        let mut pixels = Pixmap::new(2 * margin + 1, 2 * margin + 1)?;
        let middle = margin as f32 + 0.5;
        let transform = Transform::from_translate(middle, middle)
            .pre_scale(scale, scale)
            .pre_translate(board.bounds.x - point[0], board.bounds.y - point[1]);
        let scene = Scene {
            document,
            images: &self.images,
        };
        scene.draw_board(&mut pixels, transform, board);
        let color = pixels.pixel(margin, margin)?.demultiply();
        let color = [color.red(), color.green(), color.blue(), color.alpha()];
        (color[3] > 0).then_some(Color(color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Effect, Paint, fixtures::rectangles};

    #[test]
    fn finds_the_color_under_a_point() {
        let mut document = rectangles(&[[10.0, 10.0]]);
        let red = Color::rgb(0xFF0000);
        document.node_mut(2).unwrap().set_fill(Paint::Solid(red));
        let cache = NodeCache::default();
        let at =
            |document: &Document, point| cache.color_at(document, &document.artboards, point, 2.0);
        assert_eq!(at(&document, [15.0, 15.0]), Some(red));
        assert_ne!(at(&document, [5.0, 5.0]), Some(red));
        assert_eq!(at(&document, [-50.0, 5.0]), None);
        let blur = Effect::background_blur(4.0);
        document.node_mut(2).unwrap().effects.push(blur);
        assert_eq!(at(&document, [15.0, 15.0]), Some(red));
    }
}
