//! Pictures as fills.

use tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, Pattern, Rect, SpreadMode};

use crate::model::{Bounds, ImageFit};

use super::*;

/// Corner and size of a picture that fills a box.
pub fn fitted(picture: [f32; 2], size: [f32; 2], fit: ImageFit) -> Bounds {
    let ratios = [0, 1].map(|axis| size[axis] / picture[axis].max(1.0));
    let scale = match fit {
        ImageFit::Cover => [ratios[0].max(ratios[1]); 2],
        ImageFit::Contain => [ratios[0].min(ratios[1]); 2],
        ImageFit::Stretch => ratios,
        ImageFit::Tile => return Bounds::new(0.0, 0.0, picture[0], picture[1]),
    };
    let [width, height] = [picture[0] * scale[0], picture[1] * scale[1]];
    Bounds::new(
        (size[0] - width) / 2.0,
        (size[1] - height) / 2.0,
        width,
        height,
    )
}

impl ImageCache {
    /// Paints a picture that belongs in a box of `size` everywhere in `area`.
    pub fn draw_fill(
        &self,
        target: &mut Pixmap,
        transform: Transform,
        size: [f32; 2],
        area: Bounds,
        fit: ImageFit,
        asset: Option<&Arc<ImageAsset>>,
    ) {
        let Some(levels) = asset.and_then(|asset| self.levels(asset)) else {
            draw_missing(target, transform, size);
            return;
        };
        let picture = [levels[0].width() as f32, levels[0].height() as f32];
        let place = fitted(picture, size, fit);
        let shrink = (place.width / picture[0]).min(place.height / picture[1]);
        let level = level_for(&levels, scale_of(transform) * shrink);
        let area = match fit {
            ImageFit::Contain => place,
            _ => area,
        };
        let Some(rect) = Rect::from_xywh(area.x, area.y, area.width, area.height) else {
            return;
        };
        let placement = Transform::from_translate(place.x, place.y).pre_scale(
            place.width / level.width() as f32,
            place.height / level.height() as f32,
        );
        let spread = match fit {
            ImageFit::Tile => SpreadMode::Repeat,
            _ => SpreadMode::Pad,
        };
        let quality = FilterQuality::Bilinear;
        let paint = Paint {
            shader: Pattern::new(level.as_ref(), spread, quality, 1.0, placement),
            anti_alias: true,
            ..Paint::default()
        };
        let path = PathBuilder::from_rect(rect);
        target.fill_path(&path, &paint, FillRule::Winding, transform, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_box() {
        let place = |fit| fitted([20.0, 10.0], [100.0, 100.0], fit);
        assert_eq!(
            place(ImageFit::Cover),
            Bounds::new(-50.0, 0.0, 200.0, 100.0)
        );
        assert_eq!(
            place(ImageFit::Contain),
            Bounds::new(0.0, 25.0, 100.0, 50.0)
        );
        assert_eq!(
            place(ImageFit::Stretch),
            Bounds::new(0.0, 0.0, 100.0, 100.0)
        );
        assert_eq!(place(ImageFit::Tile), Bounds::new(0.0, 0.0, 20.0, 10.0));
    }
}
