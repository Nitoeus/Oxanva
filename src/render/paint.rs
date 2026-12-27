//! Fills and strokes of shapes.

use tiny_skia as skia;
use tiny_skia::{FillRule, Mask, Path, Pixmap, PremultipliedColorU8, Transform};

use crate::model::{
    BlendMode, Bounds, Color, Fill, Gradient, Node, Paint, Stroke, StrokeAlign, geometry_map,
};

use super::convert::{skia_color, skia_paint, skia_stroke, solid_paint};
use super::layer::Layer;
use super::{MAX_SIDE, Scene, new_pixmap, shapes};

/// Steps into which gradients drawn pixel by pixel are divided.
const GRADIENT_STEPS: usize = 1024;

impl Scene<'_> {
    pub(super) fn draw_fills(&self, target: &mut Pixmap, transform: Transform, node: &Node) {
        for part in shapes::filled(node) {
            let area = path_box(&part.path);
            for fill in part.shown_fills() {
                self.paint(target, transform, node, area, fill, |target, to, paint| {
                    target.fill_path(&part.path, paint, FillRule::Winding, to, None);
                });
            }
        }
    }

    pub(super) fn draw_strokes(&self, target: &mut Pixmap, transform: Transform, node: &Node) {
        if node.strokes.is_empty() {
            return;
        }
        let Some(path) = shapes::outline(node) else {
            return;
        };
        let is_closed = shapes::is_closed(node);
        for stroke in node.shown_strokes() {
            let fill = &stroke.fill;
            let line = (!is_closed).then(|| shapes::with_ends(&path, stroke));
            if let Some(line) = line.flatten() {
                let area = path_box(&line);
                self.paint(target, transform, node, area, fill, |target, to, paint| {
                    target.fill_path(&line, paint, FillRule::Winding, to, None);
                });
                continue;
            }
            let area = path_box(&path).expanded(stroke.outset().max(stroke.width * 2.0));
            self.paint(target, transform, node, area, fill, |target, to, paint| {
                draw_stroke(target, to, &path, stroke, is_closed, paint);
            });
        }
    }

    /// Paints `fill` wherever `cover` draws. `area` is the box around that.
    fn paint(
        &self,
        target: &mut Pixmap,
        transform: Transform,
        node: &Node,
        area: Bounds,
        fill: &Fill,
        cover: impl Fn(&mut Pixmap, Transform, &skia::Paint<'_>),
    ) {
        if let Some(paint) = skia_paint(fill, node.size()) {
            cover(target, transform, &paint);
            return;
        }
        // Paint a whole box and cut the shape out of it.
        let Some(mut layer) = Layer::new(target, area.transformed(transform), 0.0) else {
            return;
        };
        let Some(mut shape) = layer.blank() else {
            return;
        };
        let inner = layer.transform(transform);
        self.paint_box(&mut layer.pixels, inner, node.size(), area, &fill.paint);
        cover(&mut shape.pixels, inner, &solid_paint(Color::BLACK));
        layer.cut(&shape.pixels);
        layer.draw_to(target, fill.opacity, fill.blend);
    }

    /// Covers `area` with a paint that skia has no shader for. The paint
    /// belongs to a node of the given size.
    fn paint_box(
        &self,
        pixels: &mut Pixmap,
        transform: Transform,
        size: [f32; 2],
        area: Bounds,
        paint: &Paint,
    ) {
        match paint {
            Paint::Angular(gradient) => {
                fill_pixels(pixels, transform, gradient, angular(size, gradient));
            }
            Paint::Diamond(gradient) => {
                fill_pixels(pixels, transform, gradient, diamond(size));
            }
            Paint::Image { image, fit } => {
                let asset = self.document.image(*image);
                self.images
                    .draw_fill(pixels, transform, size, area, *fit, asset);
            }
            // These have a shader.
            Paint::Solid(_) | Paint::Linear(_) | Paint::Radial(_) => {}
        }
    }

    /// A picture of `area` covered with an angular, diamond or image paint,
    /// for formats that do not have them. Returns its pixels per unit too.
    pub fn paint_picture(
        &self,
        paint: &Paint,
        size: [f32; 2],
        area: Bounds,
        scale: f32,
    ) -> Option<(Pixmap, f32)> {
        let scale = scale.min(MAX_SIDE / area.width.max(area.height).max(1.0));
        let mut pixels = new_pixmap(area.width, area.height, scale)?;
        let transform = Transform::from_scale(scale, scale).pre_translate(-area.x, -area.y);
        self.paint_box(&mut pixels, transform, size, area, paint);
        Some((pixels, scale))
    }
}

pub fn path_box(path: &Path) -> Bounds {
    let bounds = path.bounds();
    Bounds::new(bounds.x(), bounds.y(), bounds.width(), bounds.height())
}

fn angular(size: [f32; 2], gradient: &Gradient) -> impl Fn([f32; 2]) -> f32 + use<> {
    let [cx, cy] = size.map(|side| side / 2.0);
    let start = gradient.angle / 360.0;
    move |[x, y]| {
        let turn = (x - cx).atan2(cy - y) / std::f32::consts::TAU;
        (turn - start).rem_euclid(1.0)
    }
}

fn diamond(size: [f32; 2]) -> impl Fn([f32; 2]) -> f32 {
    let [cx, cy] = size.map(|side| side / 2.0);
    let (width, height) = (cx.max(0.001), cy.max(0.001));
    move |[x, y]| ((x - cx).abs() / width + (y - cy).abs() / height).min(1.0)
}

/// Gives every pixel the gradient's color at `position`, which gets a point in
/// the node's coordinates.
fn fill_pixels(
    pixels: &mut Pixmap,
    transform: Transform,
    gradient: &Gradient,
    position: impl Fn([f32; 2]) -> f32,
) {
    let Some(inverse) = transform.invert() else {
        return;
    };
    let colors: Vec<PremultipliedColorU8> = (0..=GRADIENT_STEPS)
        .map(|step| {
            let color = gradient.color_at(step as f32 / GRADIENT_STEPS as f32);
            skia_color(color).premultiply().to_color_u8()
        })
        .collect();
    let width = pixels.width() as usize;
    for (index, pixel) in pixels.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (index % width, index / width);
        let point = geometry_map(inverse, [x as f32 + 0.5, y as f32 + 0.5]);
        let step = position(point) * GRADIENT_STEPS as f32;
        *pixel = colors[(step.round() as usize).min(GRADIENT_STEPS)];
    }
}

pub fn fill_box(target: &mut Pixmap, transform: Transform, bounds: Bounds, color: Color) {
    if let Some(rect) = skia::Rect::from_xywh(0.0, 0.0, bounds.width, bounds.height) {
        target.fill_rect(rect, &solid_paint(color), transform, None);
    }
}

fn draw_stroke(
    target: &mut Pixmap,
    transform: Transform,
    path: &Path,
    stroke: &Stroke,
    is_closed: bool,
    paint: &skia::Paint<'_>,
) {
    if stroke.align == StrokeAlign::Center || !is_closed {
        let style = skia_stroke(stroke, stroke.width);
        target.stroke_path(path, paint, &style, transform, None);
        return;
    }
    // Draw twice the width and cut away the unwanted side.
    let Some(mut mask) = Mask::new(target.width(), target.height()) else {
        return;
    };
    mask.fill_path(path, FillRule::Winding, true, transform);
    if stroke.align == StrokeAlign::Outside {
        mask.invert();
    }
    let style = skia_stroke(stroke, stroke.width * 2.0);
    target.stroke_path(path, paint, &style, transform, Some(&mask));
}

/// Whether the fills or strokes have to mix with each other before they reach
/// what is behind the node.
pub fn mixes_inside(node: &Node) -> bool {
    let strokes = node.shown_strokes().map(|stroke| &stroke.fill);
    let mut fills = node.shown_fills().chain(strokes);
    fills.any(|fill| fill.blend != BlendMode::Normal)
}
