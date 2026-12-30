//! Fills, strokes and effects in CSS.

use super::*;
use crate::model::{BlendMode, Effect, EffectKind, Fill, ImageFit};

pub fn css_color(color: Color) -> String {
    let [r, g, b, a] = color.0;
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("rgba({r}, {g}, {b}, {})", number(color.alpha()))
    }
}

impl Writer<'_> {
    /// A color, by the name of the palette color it follows.
    pub(super) fn shared_color(&mut self, color: Color, style: Option<Id>) -> String {
        let mut shared = self.shared.iter_mut();
        // Faded colors are no longer the one in the palette.
        match shared.find(|shared| Some(shared.id) == style && shared.color == color) {
            Some(shared) => {
                shared.is_used = true;
                format!("var({})", shared.name)
            }
            None => css_color(color),
        }
    }

    /// The main color of a fill.
    pub(super) fn fill_color(&mut self, fill: &Fill) -> String {
        self.shared_color(fill.main_color(), fill.style)
    }

    /// The `background` rules for a node.
    pub(super) fn background(&mut self, node: &Node) -> Vec<String> {
        let fills: Vec<&Fill> = node.shown_fills().collect();
        let mut layers = Vec::new();
        // CSS lists the top layer first. Only the lowest may be a color.
        for (index, fill) in fills.iter().enumerate().rev() {
            layers.push(self.layer(fill, index == 0));
        }
        if layers.is_empty() {
            return Vec::new();
        }
        let mut rules = vec![format!("background: {}", layers.join(", "))];
        if fills.iter().any(|fill| fill.blend != BlendMode::Normal) {
            let modes: Vec<&str> = fills
                .iter()
                .rev()
                .flat_map(|fill| vec![fill.blend.css(); layer_count(&fill.paint)])
                .collect();
            rules.push(format!("background-blend-mode: {}", modes.join(", ")));
        }
        rules
    }

    fn layer(&mut self, fill: &Fill, is_lowest: bool) -> String {
        let faded = |color: Color| {
            let alpha = f32::from(color.0[3]) * fill.opacity.clamp(0.0, 1.0);
            css_color(color.with_alpha(alpha.round() as u8))
        };
        let stops = |gradient: &Gradient, unit: &str, whole: f32| {
            let stops: Vec<String> = gradient
                .stops
                .iter()
                .map(|s| format!("{} {}{unit}", faded(s.color), number(s.position * whole)))
                .collect();
            stops.join(", ")
        };
        match &fill.paint {
            Paint::Solid(_) if is_lowest => self.fill_color(fill),
            Paint::Solid(_) => format!("linear-gradient({0}, {0})", self.fill_color(fill)),
            Paint::Linear(gradient) => format!(
                "linear-gradient({}deg, {})",
                number(gradient.angle),
                stops(gradient, "%", 100.0)
            ),
            Paint::Radial(gradient) => {
                format!("radial-gradient(circle, {})", stops(gradient, "%", 100.0))
            }
            Paint::Angular(gradient) => format!(
                "conic-gradient(from {}deg, {})",
                number(gradient.angle),
                stops(gradient, "deg", 360.0)
            ),
            Paint::Diamond(gradient) => {
                // One gradient per quarter, each from the center to its corner.
                let stops = stops(gradient, "%", 50.0);
                let quarters: Vec<String> =
                    ["bottom right", "bottom left", "top left", "top right"]
                        .iter()
                        .map(|corner| {
                            format!(
                                "linear-gradient(to {corner}, {stops}) {corner} / 50% 50% no-repeat"
                            )
                        })
                        .collect();
                quarters.join(", ")
            }
            Paint::Image { image, fit } => {
                self.simplified |= fill.opacity < 1.0;
                let Some(asset) = self.document.image(*image) else {
                    return "none".to_owned();
                };
                let place = match fit {
                    ImageFit::Cover => "center / cover no-repeat",
                    ImageFit::Contain => "center / contain no-repeat",
                    ImageFit::Stretch => "center / 100% 100% no-repeat",
                    ImageFit::Tile => "0 0 repeat",
                };
                format!("url(\"{}\") {place}", image_file(asset))
            }
        }
    }

    /// Everything a node has around, on and behind it. `is_box` is false for
    /// shapes that CSS boxes cannot follow.
    pub(super) fn effects(&mut self, node: &Node, is_box: bool, rules: &mut Vec<String>) {
        let mut shadows = Vec::new();
        let mut filters = Vec::new();
        let blur = node.background_blur();
        if blur > 0.0 {
            rules.push(format!("backdrop-filter: blur({})", px(blur)));
        }
        // CSS lists the top shadow first.
        for effect in node.shown_effects().rev() {
            match effect.kind {
                EffectKind::BackgroundBlur => {}
                EffectKind::LayerBlur => filters.push(format!("blur({})", px(effect.size))),
                EffectKind::Grain => self.simplified = true,
                _ if is_box => shadows.push(shadow(effect, true)),
                kind if kind.is_outside() => {
                    self.simplified |= effect.spread != 0.0;
                    filters.insert(0, format!("drop-shadow({})", shadow(effect, false)));
                }
                _ => self.simplified = true,
            }
        }
        if !shadows.is_empty() {
            rules.push(format!("box-shadow: {}", shadows.join(", ")));
        }
        if !filters.is_empty() {
            rules.push(format!("filter: {}", filters.join(" ")));
        }
    }

    pub(super) fn strokes(&mut self, node: &Node, rules: &mut Vec<String>) {
        let mut strokes = node.shown_strokes().rev();
        let Some(stroke) = strokes.next() else {
            return;
        };
        self.simplified |= strokes.next().is_some()
            || stroke.has_ends()
            || !matches!(stroke.fill.paint, Paint::Solid(_))
            || stroke.fill.blend != BlendMode::Normal;
        let color = self.fill_color(&stroke.fill);
        let width = px(stroke.width);
        let style = if stroke.dash.is_some() {
            "dashed"
        } else {
            "solid"
        };
        let line = format!("{width} {style} {color}");
        match (&node.kind, stroke.align) {
            (NodeKind::Line, _) => rules.push(format!("border-top: {line}")),
            (NodeKind::Text(_), _) => {
                rules.push(format!("-webkit-text-stroke: {width} {color}"));
            }
            (_, StrokeAlign::Inside) => {
                rules.push("box-sizing: border-box".to_owned());
                rules.push(format!("border: {line}"));
            }
            (_, StrokeAlign::Outside) => rules.push(format!("outline: {line}")),
            (_, StrokeAlign::Center) => {
                rules.push(format!("outline: {line}"));
                rules.push(format!("outline-offset: {}", px(-stroke.width / 2.0)));
            }
        }
    }
}

/// How many background layers a paint becomes.
fn layer_count(paint: &Paint) -> usize {
    match paint {
        Paint::Diamond(_) => 4,
        _ => 1,
    }
}

fn shadow(effect: &Effect, is_box: bool) -> String {
    let [x, y] = effect.shift().map(px);
    let inset = if effect.kind.is_outside() {
        ""
    } else {
        "inset "
    };
    let spread = if is_box && effect.spread != 0.0 {
        format!(" {}", px(effect.spread))
    } else {
        String::new()
    };
    // Unlike a box shadow, a filter takes the deviation of the blur.
    let blur = if is_box {
        effect.size
    } else {
        effect.size / 2.0
    };
    let color = css_color(effect.color);
    format!("{inset}{x} {y} {}{spread} {color}", px(blur))
}
