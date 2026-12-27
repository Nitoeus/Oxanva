//! Pictures of parts of the target, to be changed before they are drawn.

use tiny_skia::{Mask, MaskType, Pixmap, PixmapPaint, Transform};

use crate::model::{BlendMode, Bounds};

use super::convert::skia_blend;

pub struct Layer {
    x: i32,
    y: i32,
    pub pixels: Pixmap,
}

impl Layer {
    /// Covers `area`, in target pixels, as far as it matters for the target.
    /// `reach` is how far outside the target something can still show inside.
    pub fn new(target: &Pixmap, area: Bounds, reach: f32) -> Option<Self> {
        let left = (area.x - 1.0).floor().max(-reach);
        let top = (area.y - 1.0).floor().max(-reach);
        let right = (area.right() + 1.0)
            .ceil()
            .min(target.width() as f32 + reach);
        let bottom = (area.bottom() + 1.0)
            .ceil()
            .min(target.height() as f32 + reach);
        if right <= left || bottom <= top {
            return None;
        }
        let pixels = Pixmap::new((right - left) as u32, (bottom - top) as u32)?;
        Some(Self {
            x: left as i32,
            y: top as i32,
            pixels,
        })
    }

    /// An empty layer in the same place.
    pub fn blank(&self) -> Option<Self> {
        Some(Self {
            x: self.x,
            y: self.y,
            pixels: Pixmap::new(self.pixels.width(), self.pixels.height())?,
        })
    }

    /// The transform for drawing on the layer instead of the target.
    pub fn transform(&self, transform: Transform) -> Transform {
        transform.post_translate(-self.x as f32, -self.y as f32)
    }

    /// Keeps only what `shape` covers.
    pub fn cut(&mut self, shape: &Pixmap) {
        let mask = Mask::from_pixmap(shape.as_ref(), MaskType::Alpha);
        self.pixels.apply_mask(&mask);
    }

    pub fn draw_to(&self, target: &mut Pixmap, opacity: f32, blend: BlendMode) {
        let paint = PixmapPaint {
            opacity: opacity.clamp(0.0, 1.0),
            blend_mode: skia_blend(blend),
            ..PixmapPaint::default()
        };
        let picture = self.pixels.as_ref();
        target.draw_pixmap(self.x, self.y, picture, &paint, Transform::identity(), None);
    }
}
