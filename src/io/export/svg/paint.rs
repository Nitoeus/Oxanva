//! Paints and pictures in SVG.

use super::*;
use crate::io::export::encode_png;
use crate::model::{BlendMode, Fill, ImageAsset, ImageFit};
use crate::render::fitted;

/// Pixels per unit for gradients that SVG does not have.
const PICTURE_SCALE: f32 = 2.0;

impl Writer<'_> {
    /// Attributes that paint the inside (`fill`) or the line (`stroke`) of an
    /// element. `area` is the box around everything that gets painted.
    pub(super) fn paint(
        &mut self,
        attribute: &str,
        fill: &Fill,
        size: [f32; 2],
        area: Bounds,
    ) -> String {
        let mut text = match &fill.paint {
            Paint::Solid(color) => solid(attribute, *color),
            Paint::Linear(gradient) => {
                let (from, to) = gradient.line(size[0], size[1]);
                let ([x1, y1], [x2, y2]) = (from.map(number), to.map(number));
                let place = format!(" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\"");
                let id = self.gradient("linearGradient", &place, gradient);
                format!(" {attribute}=\"url(#{id})\"")
            }
            Paint::Radial(gradient) => {
                let [width, height] = size;
                let [cx, cy, r] = [width / 2.0, height / 2.0, width.hypot(height) / 2.0];
                let [cx, cy, r] = [cx, cy, r].map(number);
                let place = format!(" cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\"");
                let id = self.gradient("radialGradient", &place, gradient);
                format!(" {attribute}=\"url(#{id})\"")
            }
            other => {
                let id = match other {
                    Paint::Image { image, fit } => self.image_pattern(*image, *fit, size, area),
                    _ => self.picture_pattern(other, size, area),
                };
                match id {
                    Some(id) => format!(" {attribute}=\"url(#{id})\""),
                    None => format!(" {attribute}=\"none\""),
                }
            }
        };
        if fill.opacity < 1.0 {
            text += &format!(" opacity=\"{}\"", number(fill.opacity));
        }
        if fill.blend != BlendMode::Normal {
            text += &format!(" style=\"mix-blend-mode:{}\"", fill.blend.css());
        }
        text
    }

    fn gradient(&mut self, tag: &str, place: &str, gradient: &Gradient) -> String {
        let id = self.new_id("paint");
        self.defs += &format!(
            "<{tag} id=\"{id}\" gradientUnits=\"userSpaceOnUse\"{place}>{}</{tag}>\n",
            stops(gradient)
        );
        id
    }

    fn pattern(&mut self, tile: Bounds, content: &str) -> String {
        let id = self.new_id("paint");
        self.defs += &format!(
            "<pattern id=\"{id}\" patternUnits=\"userSpaceOnUse\"{}>{content}</pattern>\n",
            rect_attributes(tile)
        );
        id
    }

    /// A picture from the project as paint.
    fn image_pattern(
        &mut self,
        image: Id,
        fit: ImageFit,
        size: [f32; 2],
        area: Bounds,
    ) -> Option<String> {
        let asset = Arc::clone(self.scene.document.image(image)?);
        let picture = [asset.width as f32, asset.height as f32];
        let place = fitted(picture, size, fit);
        // One tile holds everything, unless the picture has to repeat.
        let tile = if fit == ImageFit::Tile { place } else { area };
        let scale = [place.width / picture[0], place.height / picture[1]].map(number);
        let [x, y] = [place.x - tile.x, place.y - tile.y].map(number);
        let link = self.image_element(&asset);
        let content = format!(
            "<use href=\"#{link}\" transform=\"translate({x} {y}) scale({})\"/>",
            scale.join(" ")
        );
        Some(self.pattern(tile, &content))
    }

    /// Paint that SVG does not have, as a picture.
    fn picture_pattern(&mut self, paint: &Paint, size: [f32; 2], area: Bounds) -> Option<String> {
        let (picture, scale) = self.scene.paint_picture(paint, size, area, PICTURE_SCALE)?;
        let data = match encode_png(&picture) {
            Ok(data) => encode_base64(&data),
            Err(error) => {
                log::error!("cannot store a gradient: {error}");
                self.simplified = true;
                return None;
            }
        };
        let [width, height] =
            [picture.width(), picture.height()].map(|side| number(side as f32 / scale));
        let content = format!(
            "<image width=\"{width}\" height=\"{height}\" preserveAspectRatio=\"none\" \
             href=\"data:image/png;base64,{data}\"/>"
        );
        Some(self.pattern(area, &content))
    }

    /// The id of a picture in `defs`, which it gets into on first use.
    fn image_element(&mut self, asset: &ImageAsset) -> String {
        if let Some(id) = self.images.get(&asset.id) {
            return id.clone();
        }
        let id = self.new_id("image");
        self.defs += &format!(
            "<image id=\"{id}\" width=\"{}\" height=\"{}\" href=\"data:{};base64,{}\"/>\n",
            asset.width,
            asset.height,
            asset.mime_type(),
            encode_base64(&asset.data)
        );
        self.images.insert(asset.id, id.clone());
        id
    }

    pub(super) fn image(&mut self, content: &ImageContent, [width, height]: [f32; 2]) {
        let Some(asset) = self.scene.document.image(content.image).map(Arc::clone) else {
            return;
        };
        let id = self.image_element(&asset);
        let source = source_rect(content.crop, [asset.width, asset.height]);
        for (from, to) in image_parts(source, [width, height], content.nine_slice) {
            let view = [from.x, from.y, from.width, from.height].map(number);
            self.body += &format!(
                "<svg{} viewBox=\"{}\" preserveAspectRatio=\"none\"><use href=\"#{id}\"/></svg>\n",
                rect_attributes(to),
                view.join(" ")
            );
        }
    }
}
