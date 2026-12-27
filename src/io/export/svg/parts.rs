//! Small pieces of SVG markup.

use super::*;

/// Matching boxes in the picture and on the node: one, or up to nine.
pub fn image_parts(
    [x, y, width, height]: [f32; 4],
    size: [f32; 2],
    nine_slice: Option<[f32; 4]>,
) -> Vec<(Bounds, Bounds)> {
    let Some([left, top, right, bottom]) = nine_slice else {
        let from = Bounds::new(x, y, width, height);
        return vec![(from, Bounds::new(0.0, 0.0, size[0], size[1]))];
    };
    let columns = nine_slice_spans(width, size[0], left, right);
    let rows = nine_slice_spans(height, size[1], top, bottom);
    let mut parts = Vec::new();
    for [from_y, from_height, to_y, to_height] in rows {
        for [from_x, from_width, to_x, to_width] in columns {
            if from_width > 0.0 && from_height > 0.0 && to_width > 0.0 && to_height > 0.0 {
                parts.push((
                    Bounds::new(x + from_x, y + from_y, from_width, from_height),
                    Bounds::new(to_x, to_y, to_width, to_height),
                ));
            }
        }
    }
    parts
}

pub(super) fn rect_attributes(bounds: Bounds) -> String {
    let [x, y, width, height] = [bounds.x, bounds.y, bounds.width, bounds.height].map(number);
    format!(" x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\"")
}

pub(super) fn solid(attribute: &str, color: Color) -> String {
    let mut text = format!(" {attribute}=\"{}\"", rgb(color));
    if color.0[3] < 255 {
        text += &format!(" {attribute}-opacity=\"{}\"", number(color.alpha()));
    }
    text
}

pub(super) fn stops(gradient: &Gradient) -> String {
    let stop = |stop: &crate::model::GradientStop| {
        format!(
            "<stop offset=\"{}\"{}/>",
            number(stop.position),
            solid("stop", stop.color).replace(" stop=", " stop-color=")
        )
    };
    gradient.stops.iter().map(stop).collect()
}

/// `#RRGGBB`, without the alpha channel.
fn rgb(color: Color) -> String {
    let [r, g, b, _] = color.0;
    format!("#{r:02X}{g:02X}{b:02X}")
}
