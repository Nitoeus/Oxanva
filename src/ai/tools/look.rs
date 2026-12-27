//! Colors, fills, strokes and effects as an AI writes and reads them.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::model::{
    Color, Document, Effect, EffectKind, Fill, Gradient, GradientStop, Id, LineEnd, Paint, Stroke,
    StrokeAlign, StrokeCap, StrokeJoin,
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum GradientKind {
    Linear,
    Radial,
    Angular,
    Diamond,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GradientSpec {
    #[serde(rename = "type")]
    kind: GradientKind,
    angle: Option<f32>,
    stops: Vec<StopSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopSpec {
    position: f32,
    color: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StrokeSpec {
    color: Value,
    width: Option<f32>,
    align: Option<StrokeAlign>,
    dash: Option<[f32; 2]>,
    cap: Option<StrokeCap>,
    join: Option<StrokeJoin>,
    start: Option<LineEnd>,
    end: Option<LineEnd>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectSpec {
    #[serde(rename = "type")]
    kind: EffectKind,
    color: Option<String>,
    x: Option<f32>,
    y: Option<f32>,
    size: Option<f32>,
    spread: Option<f32>,
}

fn is_none(value: &Value) -> bool {
    value.is_null() || value.as_str().is_some_and(|text| text == "none")
}

/// `#RGB`, `#RRGGBB` or `#RRGGBBAA`.
fn hex(text: &str) -> Option<Color> {
    let digits = text.strip_prefix('#')?;
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_owned(),
        _ => return None,
    };
    let value = u32::from_str_radix(&digits, 16).ok()?;
    Some(if digits.len() == 8 {
        Color::rgb(value >> 8).with_alpha(value as u8)
    } else {
        Color::rgb(value)
    })
}

/// A color and the palette color it follows, if it was given by name.
pub fn color(document: &Document, text: &str) -> Result<(Color, Option<Id>), String> {
    if let Some(color) = hex(text) {
        return Ok((color, None));
    }
    let wanted = text.to_lowercase();
    let mut named = document.colors.iter();
    let named = named.find(|named| named.name.to_lowercase() == wanted);
    named
        .map(|named| (named.color, Some(named.id)))
        .ok_or_else(|| format!("'{text}' is neither #rrggbb nor a palette color"))
}

/// `None` stands for no fill at all.
pub fn fill(document: &Document, value: &Value) -> Result<Option<Fill>, String> {
    if is_none(value) {
        return Ok(None);
    }
    if let Some(text) = value.as_str() {
        let (color, style) = color(document, text)?;
        let fill = Fill::solid(color);
        return Ok(Some(Fill { style, ..fill }));
    }
    let spec = GradientSpec::deserialize(value).map_err(|error| format!("fill: {error}"))?;
    let mut stops = Vec::new();
    for stop in spec.stops {
        stops.push(GradientStop {
            position: stop.position.clamp(0.0, 1.0),
            color: color(document, &stop.color)?.0,
        });
    }
    if stops.len() < 2 {
        return Err("a gradient needs at least two stops".into());
    }
    stops.sort_by(|a, b| a.position.total_cmp(&b.position));
    let angle = spec.angle.unwrap_or(180.0);
    let gradient = Gradient { angle, stops };
    Ok(Some(Fill::new(match spec.kind {
        GradientKind::Linear => Paint::Linear(gradient),
        GradientKind::Radial => Paint::Radial(gradient),
        GradientKind::Angular => Paint::Angular(gradient),
        GradientKind::Diamond => Paint::Diamond(gradient),
    })))
}

/// `None` stands for no stroke at all.
pub fn stroke(document: &Document, value: &Value) -> Result<Option<Stroke>, String> {
    if is_none(value) {
        return Ok(None);
    }
    let spec = StrokeSpec::deserialize(value).map_err(|error| format!("stroke: {error}"))?;
    let fill = fill(document, &spec.color)?.ok_or("a stroke needs a color")?;
    let plain = Stroke::new(Color::BLACK, spec.width.unwrap_or(1.0));
    Ok(Some(Stroke {
        fill,
        align: spec.align.unwrap_or_default(),
        dash: spec.dash,
        cap: spec.cap.unwrap_or_default(),
        join: spec.join.unwrap_or_default(),
        start: spec.start.unwrap_or_default(),
        end: spec.end.unwrap_or_default(),
        ..plain
    }))
}

pub fn effect(document: &Document, spec: &EffectSpec) -> Result<Effect, String> {
    let mut effect = Effect::new(spec.kind);
    if let Some(text) = &spec.color {
        effect.color = color(document, text)?.0;
    }
    effect.offset = [
        spec.x.unwrap_or(effect.offset[0]),
        spec.y.unwrap_or(effect.offset[1]),
    ];
    effect.size = spec.size.unwrap_or(effect.size);
    effect.spread = spec.spread.unwrap_or(effect.spread);
    Ok(effect)
}

pub fn color_text(color: Color) -> String {
    match color.0[3] {
        255 => color.hex(),
        alpha => format!("{}{alpha:02X}", color.hex()),
    }
}

pub fn describe_fill(document: &Document, fill: &Fill) -> Value {
    let named = fill.style.and_then(|id| {
        let mut colors = document.colors.iter();
        colors.find(|color| color.id == id)
    });
    if let Some(named) = named {
        return json!(named.name);
    }
    let kind = match &fill.paint {
        Paint::Solid(color) => return json!(color_text(*color)),
        Paint::Image { image, .. } => return json!({ "type": "image", "image": image }),
        Paint::Linear(_) => "linear",
        Paint::Radial(_) => "radial",
        Paint::Angular(_) => "angular",
        Paint::Diamond(_) => "diamond",
    };
    let gradient = fill.paint.gradient();
    let stops = gradient.into_iter().flat_map(|gradient| &gradient.stops);
    let stops: Vec<Value> = stops
        .map(|stop| json!({ "position": stop.position, "color": color_text(stop.color) }))
        .collect();
    json!({ "type": kind, "angle": gradient.map(|g| g.angle), "stops": stops })
}

pub fn describe_stroke(document: &Document, stroke: &Stroke) -> Value {
    let mut result = json!({
        "color": describe_fill(document, &stroke.fill),
        "width": stroke.width,
        "align": stroke.align,
    });
    if let Some(dash) = stroke.dash {
        result["dash"] = json!(dash);
    }
    if stroke.has_ends() {
        result["start"] = json!(stroke.start);
        result["end"] = json!(stroke.end);
    }
    result
}

pub fn describe_effect(effect: &Effect) -> Value {
    let mut result = json!({ "type": effect.kind, "size": effect.size });
    if !effect.kind.is_blur() {
        result["color"] = json!(color_text(effect.color));
    }
    if effect.kind.is_shadow() {
        result["x"] = json!(effect.offset[0]);
        result["y"] = json!(effect.offset[1]);
    }
    if effect.spread != 0.0 {
        result["spread"] = json!(effect.spread);
    }
    result
}
