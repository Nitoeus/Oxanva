//! Conversions from the document's types to tiny-skia's.

use tiny_skia as skia;
use tiny_skia::Transform;

use crate::model::{BlendMode, Color, Fill, Gradient, GradientStop, Paint, Stroke};
use crate::model::{StrokeCap, StrokeJoin};

pub fn skia_color(color: Color) -> skia::Color {
    let [r, g, b, a] = color.0;
    skia::Color::from_rgba8(r, g, b, a)
}

pub fn solid_paint(color: Color) -> skia::Paint<'static> {
    skia::Paint {
        shader: skia::Shader::SolidColor(skia_color(color)),
        anti_alias: true,
        ..skia::Paint::default()
    }
}

/// `None` for paints that tiny-skia cannot draw by itself.
pub fn skia_paint(fill: &Fill, [width, height]: [f32; 2]) -> Option<skia::Paint<'static>> {
    let opacity = fill.opacity.clamp(0.0, 1.0);
    let color = |color: Color| {
        let mut color = skia_color(color);
        color.apply_opacity(opacity);
        color
    };
    let stops = |gradient: &Gradient| {
        let stop =
            |s: &GradientStop| skia::GradientStop::new(s.position.clamp(0.0, 1.0), color(s.color));
        gradient.stops.iter().map(stop).collect::<Vec<_>>()
    };
    let point = |[x, y]: [f32; 2]| skia::Point::from_xy(x, y);
    let shader = match &fill.paint {
        Paint::Solid(solid) => Some(skia::Shader::SolidColor(color(*solid))),
        Paint::Linear(gradient) => {
            let (start, end) = gradient.line(width, height);
            skia::LinearGradient::new(
                point(start),
                point(end),
                stops(gradient),
                skia::SpreadMode::Pad,
                Transform::identity(),
            )
        }
        Paint::Radial(gradient) => {
            let center = point([width / 2.0, height / 2.0]);
            skia::RadialGradient::new(
                center,
                center,
                width.hypot(height) / 2.0,
                stops(gradient),
                skia::SpreadMode::Pad,
                Transform::identity(),
            )
        }
        Paint::Angular(_) | Paint::Diamond(_) | Paint::Image { .. } => return None,
    };
    let main_color = color(fill.paint.main_color());
    Some(skia::Paint {
        shader: shader.unwrap_or(skia::Shader::SolidColor(main_color)),
        blend_mode: skia_blend(fill.blend),
        anti_alias: true,
        ..skia::Paint::default()
    })
}

pub fn skia_stroke(stroke: &Stroke, width: f32) -> skia::Stroke {
    skia::Stroke {
        width,
        line_cap: match stroke.cap {
            StrokeCap::Flat => skia::LineCap::Butt,
            StrokeCap::Round => skia::LineCap::Round,
            StrokeCap::Square => skia::LineCap::Square,
        },
        line_join: match stroke.join {
            StrokeJoin::Miter => skia::LineJoin::Miter,
            StrokeJoin::Round => skia::LineJoin::Round,
            StrokeJoin::Bevel => skia::LineJoin::Bevel,
        },
        dash: stroke
            .dash
            .and_then(|[dash, gap]| skia::StrokeDash::new(vec![dash, gap], 0.0)),
        ..skia::Stroke::default()
    }
}

pub fn skia_blend(blend: BlendMode) -> skia::BlendMode {
    match blend {
        BlendMode::Normal => skia::BlendMode::SourceOver,
        BlendMode::Darken => skia::BlendMode::Darken,
        BlendMode::Multiply => skia::BlendMode::Multiply,
        BlendMode::ColorBurn => skia::BlendMode::ColorBurn,
        BlendMode::Lighten => skia::BlendMode::Lighten,
        BlendMode::Screen => skia::BlendMode::Screen,
        BlendMode::ColorDodge => skia::BlendMode::ColorDodge,
        BlendMode::Overlay => skia::BlendMode::Overlay,
        BlendMode::SoftLight => skia::BlendMode::SoftLight,
        BlendMode::HardLight => skia::BlendMode::HardLight,
        BlendMode::Difference => skia::BlendMode::Difference,
        BlendMode::Exclusion => skia::BlendMode::Exclusion,
        BlendMode::Hue => skia::BlendMode::Hue,
        BlendMode::Saturation => skia::BlendMode::Saturation,
        BlendMode::Color => skia::BlendMode::Color,
        BlendMode::Luminosity => skia::BlendMode::Luminosity,
    }
}
