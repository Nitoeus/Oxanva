//! Shadows, glows, blurs and grain on finished pictures.

mod blur;
mod distance;

use tiny_skia::{Mask, MaskType, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};

use crate::model::{Effect, EffectKind, geometry_map};

use super::convert::skia_color;

pub use blur::blur;

/// Average size of a unit after a transform.
pub fn scale_of(transform: Transform) -> f32 {
    (transform.sx * transform.sy - transform.kx * transform.ky)
        .abs()
        .sqrt()
}

/// How far outside a picture its effects can still be seen, in units.
pub fn reach<'a>(effects: impl Iterator<Item = &'a Effect>) -> f32 {
    effects
        .map(|effect| {
            let [dx, dy] = effect.shift();
            effect.reach() + dx.hypot(dy)
        })
        .sum()
}

/// Adds effects to a picture of a node. `transform` maps the node to pixels.
pub fn apply(picture: &mut Pixmap, transform: Transform, effects: &[Effect]) {
    let shape = picture.clone();
    let paint = PixmapPaint::default();
    let identity = Transform::identity();
    for effect in effects {
        if matches!(effect.kind, EffectKind::InnerShadow | EffectKind::InnerGlow) {
            let shadow = shadow(&shape, effect, transform);
            picture.draw_pixmap(0, 0, shadow.as_ref(), &paint, identity, None);
        } else if effect.kind == EffectKind::Grain {
            add_grain(picture, effect, transform);
        }
    }
    if effects.iter().any(|effect| effect.kind.is_outside()) {
        let content = picture.clone();
        picture.fill(tiny_skia::Color::TRANSPARENT);
        for effect in effects.iter().filter(|effect| effect.kind.is_outside()) {
            let shadow = shadow(&shape, effect, transform);
            picture.draw_pixmap(0, 0, shadow.as_ref(), &paint, identity, None);
        }
        picture.draw_pixmap(0, 0, content.as_ref(), &paint, identity, None);
    }
    for effect in effects
        .iter()
        .filter(|effect| effect.kind == EffectKind::LayerBlur)
    {
        blur(picture, effect.size * scale_of(transform));
    }
}

/// The shadow or glow of a shape, without the shape itself. An inner one is
/// what light from outside would leave dark.
fn shadow(shape: &Pixmap, effect: &Effect, transform: Transform) -> Pixmap {
    let scale = scale_of(transform);
    let is_inside = !effect.kind.is_outside();
    let mut grown = shape.clone();
    let spread = effect.spread * scale;
    if spread.abs() > 0.05 {
        distance::grow(&mut grown, if is_inside { -spread } else { spread });
    }

    let mut shadow = shape.clone();
    shadow.fill(tiny_skia::Color::TRANSPARENT);
    let [dx, dy] = effect.shift();
    shadow.draw_pixmap(
        (transform.sx * dx + transform.kx * dy).round() as i32,
        (transform.ky * dx + transform.sy * dy).round() as i32,
        grown.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    tint(&mut shadow, effect, is_inside);
    blur(&mut shadow, effect.size.max(0.0) / 2.0 * scale);
    if is_inside {
        let mask = Mask::from_pixmap(shape.as_ref(), MaskType::Alpha);
        shadow.apply_mask(&mask);
    }
    shadow
}

/// Gives a shape, or everything but the shape, the color of an effect.
fn tint(picture: &mut Pixmap, effect: &Effect, invert: bool) {
    let color = skia_color(effect.color).premultiply().to_color_u8();
    let channels = [color.red(), color.green(), color.blue(), color.alpha()];
    for pixel in picture.data_mut().as_chunks_mut::<4>().0 {
        let alpha = if invert { 255 - pixel[3] } else { pixel[3] };
        for (value, channel) in pixel.iter_mut().zip(channels) {
            *value = ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        }
    }
}

/// Speckles a picture. The pattern belongs to the node, so it moves with it.
fn add_grain(picture: &mut Pixmap, effect: &Effect, transform: Transform) {
    let Some(inverse) = transform.invert() else {
        return;
    };
    let [r, g, b, a] = effect.color.0.map(u32::from);
    let size = effect.size.max(0.1);
    let width = picture.width() as usize;
    for (index, pixel) in picture.pixels_mut().iter_mut().enumerate() {
        let below = u32::from(pixel.alpha());
        if below == 0 {
            continue;
        }
        let (x, y) = (index % width, index / width);
        let point = geometry_map(inverse, [x as f32 + 0.5, y as f32 + 0.5]);
        let [column, row] = point.map(|value| (value / size).floor() as i32);
        let alpha = noise(column, row) * a / 255;
        let mix = |old: u8, new: u32| {
            let new = new * below / 255;
            ((u32::from(old) * (255 - alpha) + new * alpha + 127) / 255).min(below) as u8
        };
        let (red, green, blue) = (
            mix(pixel.red(), r),
            mix(pixel.green(), g),
            mix(pixel.blue(), b),
        );
        // Channels stay below alpha, so this always works.
        if let Some(mixed) = PremultipliedColorU8::from_rgba(red, green, blue, pixel.alpha()) {
            *pixel = mixed;
        }
    }
}

/// A random-looking number from 0 to 255 that is always the same for a cell.
fn noise(x: i32, y: i32) -> u32 {
    let mixed = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    (mixed ^ (mixed >> 16)) & 0xFF
}
