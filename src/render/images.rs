//! Decoded pictures and how they are painted.

mod fill;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use tiny_skia::{
    FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pattern, Pixmap, PixmapRef, Rect,
    SpreadMode, Transform,
};

use crate::model::{Id, ImageAsset, ImageContent};

use super::effects::scale_of;

pub use fill::fitted;

/// The picture and its halved versions, largest first.
type Levels = Rc<Vec<Pixmap>>;

struct Entry {
    asset: Arc<ImageAsset>,
    /// `None` if the picture cannot be decoded.
    levels: Option<Levels>,
}

#[derive(Default)]
pub struct ImageCache {
    entries: RefCell<HashMap<Id, Entry>>,
}

impl ImageCache {
    fn levels(&self, asset: &Arc<ImageAsset>) -> Option<Levels> {
        let mut entries = self.entries.borrow_mut();
        if let Some(entry) = entries.get(&asset.id)
            && Arc::ptr_eq(&entry.asset, asset)
        {
            return entry.levels.clone();
        }
        let levels = match decode(&asset.data) {
            Ok(picture) => Some(Rc::new(halved(picture))),
            Err(error) => {
                log::error!("cannot decode image {:?}: {error}", asset.name);
                None
            }
        };
        let entry = Entry {
            asset: Arc::clone(asset),
            levels: levels.clone(),
        };
        entries.insert(asset.id, entry);
        levels
    }

    pub fn draw(
        &self,
        target: &mut Pixmap,
        transform: Transform,
        size: [f32; 2],
        content: &ImageContent,
        asset: Option<&Arc<ImageAsset>>,
    ) {
        let Some(levels) = asset.and_then(|asset| self.levels(asset)) else {
            draw_missing(target, transform, size);
            return;
        };
        let picture = &levels[0];
        let source = source_rect(content.crop, [picture.width(), picture.height()]);
        let [x, y, width, height] = source;
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        if let Some(insets) = content.nine_slice {
            draw_nine_slice(target, transform, size, picture, source, insets);
            return;
        }
        // Skipping source pixels causes flicker, so start from a smaller level.
        let shrink = scale_of(transform) * (size[0] / width).min(size[1] / height);
        let smaller = level_for(&levels, shrink);
        let factor = [
            smaller.width() as f32 / picture.width() as f32,
            smaller.height() as f32 / picture.height() as f32,
        ];
        let source = [
            x * factor[0],
            y * factor[1],
            width * factor[0],
            height * factor[1],
        ];
        let area = [0.0, 0.0, size[0], size[1]];
        draw_part(target, transform, smaller.as_ref(), source, area, true);
    }
}

/// The smallest picture that still has enough detail when the full one is
/// drawn at the scale `shrink`.
fn level_for(levels: &[Pixmap], shrink: f32) -> &Pixmap {
    let mut level = 0;
    while level + 1 < levels.len() && shrink * 2.0_f32.powi(level as i32 + 1) <= 1.0 {
        level += 1;
    }
    &levels[level]
}

pub fn decode(data: &[u8]) -> Result<Pixmap, String> {
    let picture = image::load_from_memory(data).map_err(|error| error.to_string())?;
    let picture = picture.into_rgba8();
    let size = IntSize::from_wh(picture.width(), picture.height()).ok_or("the image is empty")?;
    let mut pixels = picture.into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for value in &mut pixel[..3] {
            *value = ((u16::from(*value) * alpha + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(pixels, size).ok_or_else(|| "the image is too large".to_owned())
}

/// Converts premultiplied pixels to straight RGBA, as image files need.
pub fn straight_rgba(picture: &Pixmap) -> Vec<u8> {
    picture
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}

fn halved(picture: Pixmap) -> Vec<Pixmap> {
    let mut levels = vec![picture];
    loop {
        let last = &levels[levels.len() - 1];
        let (width, height) = (last.width(), last.height());
        if width < 2 || height < 2 {
            return levels;
        }
        let Some(mut half) = Pixmap::new(width / 2, height / 2) else {
            return levels;
        };
        let row = width as usize * 4;
        let half_row = half.width() as usize * 4;
        for (index, value) in half.data_mut().iter_mut().enumerate() {
            let (y, x) = (index / half_row, index % half_row / 4);
            let first = y * 2 * row + x * 8 + index % 4;
            let sum: u32 = [first, first + 4, first + row, first + row + 4]
                .iter()
                .map(|&i| u32::from(last.data()[i]))
                .sum();
            *value = ((sum + 2) / 4) as u8;
        }
        levels.push(half);
    }
}

/// The part of the picture that stays after cropping: x, y, width, height.
pub fn source_rect(crop: [f32; 4], [width, height]: [u32; 2]) -> [f32; 4] {
    let (width, height) = (width as f32, height as f32);
    let [left, top, right, bottom] = crop.map(|share| share.clamp(0.0, 1.0));
    [
        left * width,
        top * height,
        (1.0 - left - right) * width,
        (1.0 - top - bottom) * height,
    ]
}

/// Paints `source` of the picture stretched over `area`; both are x, y, width
/// and height.
fn draw_part(
    target: &mut Pixmap,
    transform: Transform,
    picture: PixmapRef<'_>,
    source: [f32; 4],
    area: [f32; 4],
    anti_alias: bool,
) {
    let [x, y, width, height] = area;
    let Some(rect) = Rect::from_xywh(x, y, width, height) else {
        return;
    };
    if width <= 0.0 || height <= 0.0 || source[2] <= 0.0 || source[3] <= 0.0 {
        return;
    }
    let placement = Transform::from_translate(x, y)
        .pre_scale(width / source[2], height / source[3])
        .pre_translate(-source[0], -source[1]);
    let paint = Paint {
        shader: Pattern::new(
            picture,
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            placement,
        ),
        anti_alias,
        ..Paint::default()
    };
    let path = PathBuilder::from_rect(rect);
    target.fill_path(&path, &paint, FillRule::Winding, transform, None);
}

/// Borders of a nine-slice picture along one axis: matching spans in the
/// source and in the result.
pub fn nine_slice_spans(source: f32, result: f32, start: f32, end: f32) -> [[f32; 4]; 3] {
    let (start, end) = (
        start.clamp(0.0, source),
        end.clamp(0.0, source - start.clamp(0.0, source)),
    );
    // Borders shrink together when the result is smaller than both of them.
    let scale = if start + end > result {
        result / (start + end)
    } else {
        1.0
    };
    let (first, last) = (start * scale, end * scale);
    [
        [0.0, start, 0.0, first],
        [start, source - start - end, first, result - first - last],
        [source - end, end, result - last, last],
    ]
}

fn draw_nine_slice(
    target: &mut Pixmap,
    transform: Transform,
    size: [f32; 2],
    picture: &Pixmap,
    [x, y, width, height]: [f32; 4],
    [left, top, right, bottom]: [f32; 4],
) {
    // Assemble on whole pixels first, so no gaps show between the parts.
    let scale = scale_of(transform);
    let side = |length: f32| (length * scale).round().clamp(1.0, 8192.0) as u32;
    let Some(mut whole) = Pixmap::new(side(size[0]), side(size[1])) else {
        return;
    };
    let ratio = [
        whole.width() as f32 / size[0],
        whole.height() as f32 / size[1],
    ];
    let columns = nine_slice_spans(width, size[0], left, right);
    let rows = nine_slice_spans(height, size[1], top, bottom);
    for [source_y, source_height, area_y, area_height] in rows {
        for [source_x, source_width, area_x, area_width] in columns {
            let x0 = (area_x * ratio[0]).round();
            let y0 = (area_y * ratio[1]).round();
            let x1 = ((area_x + area_width) * ratio[0]).round();
            let y1 = ((area_y + area_height) * ratio[1]).round();
            draw_part(
                &mut whole,
                Transform::identity(),
                picture.as_ref(),
                [x + source_x, y + source_y, source_width, source_height],
                [x0, y0, x1 - x0, y1 - y0],
                false,
            );
        }
    }
    let source = [0.0, 0.0, whole.width() as f32, whole.height() as f32];
    let area = [0.0, 0.0, size[0], size[1]];
    draw_part(target, transform, whole.as_ref(), source, area, true);
}

/// A gray box for pictures that cannot be shown.
fn draw_missing(target: &mut Pixmap, transform: Transform, size: [f32; 2]) {
    if let Some(rect) = Rect::from_xywh(0.0, 0.0, size[0], size[1]) {
        let mut paint = Paint::default();
        paint.set_color_rgba8(128, 128, 128, 90);
        target.fill_rect(rect, &paint, transform, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_slice_keeps_borders() {
        let [first, middle, last] = nine_slice_spans(30.0, 100.0, 10.0, 5.0);
        assert_eq!(first, [0.0, 10.0, 0.0, 10.0]);
        assert_eq!(middle, [10.0, 15.0, 10.0, 85.0]);
        assert_eq!(last, [25.0, 5.0, 95.0, 5.0]);
        let [first, middle, last] = nine_slice_spans(30.0, 6.0, 10.0, 5.0);
        assert_eq!((first[3], middle[3], last[3]), (4.0, 0.0, 2.0));
    }

    #[test]
    fn levels_halve_down_to_one_pixel() {
        let levels = halved(Pixmap::new(20, 5).unwrap());
        let sizes: Vec<_> = levels.iter().map(|l| (l.width(), l.height())).collect();
        assert_eq!(sizes, [(20, 5), (10, 2), (5, 1)]);
    }

    #[test]
    fn reports_broken_files() {
        assert!(decode(b"not an image").is_err());
    }
}
