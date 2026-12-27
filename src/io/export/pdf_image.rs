//! Pictures and gradients as PDF objects.

use image::ImageEncoder;
use image::codecs::png::PngEncoder;
use tiny_skia::Pixmap;

use crate::model::{Color, Gradient};
use crate::render::straight_rgba;

use super::format::number;

/// A picture split into the parts PDF stores separately.
pub struct PdfImage {
    pub width: u32,
    pub height: u32,
    color: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

impl PdfImage {
    pub fn new(picture: &Pixmap) -> Result<Self, String> {
        let pixels = straight_rgba(picture);
        let (pixels, _) = pixels.as_chunks::<4>();
        let color: Vec<u8> = pixels
            .iter()
            .flat_map(|[r, g, b, _]| [*r, *g, *b])
            .collect();
        let alpha: Vec<u8> = pixels.iter().map(|[.., alpha]| *alpha).collect();
        let (width, height) = (picture.width(), picture.height());
        let is_opaque = alpha.iter().all(|value| *value == 255);
        let compress = |data: &[u8], kind| compressed(data, [width, height], kind);
        Ok(Self {
            width,
            height,
            color: compress(&color, image::ExtendedColorType::Rgb8)?,
            alpha: if is_opaque {
                None
            } else {
                Some(compress(&alpha, image::ExtendedColorType::L8)?)
            },
        })
    }

    /// The transparency object, if the picture needs one.
    pub fn alpha_object(&self) -> Option<Vec<u8>> {
        let data = self.alpha.as_ref()?;
        Some(self.object(data, "DeviceGray", 1, ""))
    }

    pub fn color_object(&self, alpha_reference: Option<usize>) -> Vec<u8> {
        let mask = alpha_reference.map_or(String::new(), |id| format!(" /SMask {id} 0 R"));
        self.object(&self.color, "DeviceRGB", 3, &mask)
    }

    fn object(&self, data: &[u8], space: &str, colors: u32, extra: &str) -> Vec<u8> {
        let (width, height) = (self.width, self.height);
        let header = format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /ColorSpace /{space} /BitsPerComponent 8 /Filter /FlateDecode \
             /DecodeParms << /Predictor 15 /Colors {colors} /BitsPerComponent 8 \
             /Columns {width} >>{extra} /Length {} >>\nstream\n",
            data.len()
        );
        [header.as_bytes(), data, b"\nendstream"].concat()
    }
}

/// PDF understands the compressed pixel data of PNG files as it is.
fn compressed(
    data: &[u8],
    [width, height]: [u32; 2],
    kind: image::ExtendedColorType,
) -> Result<Vec<u8>, String> {
    let mut file = Vec::new();
    PngEncoder::new(&mut file)
        .write_image(data, width, height, kind)
        .map_err(|error| error.to_string())?;
    let mut result = Vec::new();
    let mut rest = &file[8..];
    while let Some((header, tail)) = rest.split_first_chunk::<8>() {
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        if &header[4..] == b"IDAT" {
            result.extend_from_slice(&tail[..length]);
        }
        rest = &tail[length + 4..];
    }
    Ok(result)
}

pub fn color_values(color: Color) -> String {
    let [r, g, b, _] = color.0;
    [r, g, b]
        .map(|value| number(f32::from(value) / 255.0))
        .join(" ")
}

/// A shading dictionary. `place` holds its type and coordinates.
pub fn shading(gradient: &Gradient, place: &str) -> String {
    let mut stops: Vec<(f32, Color)> = Vec::new();
    for stop in &gradient.stops {
        // Positions must grow, so stops at the same place move a hair apart.
        let lowest = stops.last().map_or(0.0, |(position, _)| position + 0.001);
        stops.push((stop.position.clamp(0.0, 1.0).max(lowest), stop.color));
    }
    if let (Some(first), Some(last)) = (stops.first().copied(), stops.last().copied()) {
        if first.0 > 0.0 {
            stops.insert(0, (0.0, first.1));
        }
        if last.0 < 1.0 {
            stops.push((1.0, last.1));
        }
    }
    let end = stops.last().map_or(1.0, |stop| stop.0);
    let parts: Vec<String> = stops
        .windows(2)
        .map(|pair| {
            format!(
                "<< /FunctionType 2 /Domain [0 1] /C0 [{}] /C1 [{}] /N 1 >>",
                color_values(pair[0].1),
                color_values(pair[1].1)
            )
        })
        .collect();
    let inner = stops.get(1..stops.len().saturating_sub(1));
    let bounds: Vec<String> = inner
        .unwrap_or_default()
        .iter()
        .map(|stop| number(stop.0))
        .collect();
    format!(
        "<< {place} /ColorSpace /DeviceRGB /Domain [0 {}] /Extend [true true] /Function \
         << /FunctionType 3 /Domain [0 {}] /Functions [{}] /Bounds [{}] /Encode [{}] >> >>",
        number(end),
        number(end),
        parts.join(" "),
        bounds.join(" "),
        "0 1 ".repeat(parts.len()).trim_end()
    )
}
