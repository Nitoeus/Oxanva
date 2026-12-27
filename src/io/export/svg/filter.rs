//! Effects as SVG filters.

use super::*;
use crate::model::{Effect, EffectKind};
use crate::render;

impl Writer<'_> {
    /// One filter with all effects of a node.
    pub(super) fn filter(&mut self, node: &Node) -> Option<String> {
        let effects: Vec<Effect> = node
            .shown_effects()
            .filter(|effect| effect.kind != EffectKind::BackgroundBlur)
            .copied()
            .collect();
        if effects.is_empty() {
            return None;
        }
        // Spread grows corners a little differently, and the noise is another
        // one.
        self.simplified |= effects.iter().any(|effect| {
            effect.kind == EffectKind::Grain || !effect.kind.is_blur() && effect.spread != 0.0
        });
        let reach = render::reach(effects.iter());
        let area = self.scene.visual_bounds(node).expanded(reach + 1.0);
        let id = self.new_id("effects");
        self.defs += &format!(
            "<filter id=\"{id}\" filterUnits=\"userSpaceOnUse\" \
             color-interpolation-filters=\"sRGB\"{}>\n{}</filter>\n",
            rect_attributes(area),
            steps(&effects)
        );
        Some(id)
    }
}

/// The same order as in the renderer: what is on the shape, then what is
/// below it, then its blur.
fn steps(effects: &[Effect]) -> String {
    let mut text = String::new();
    let mut top = "SourceGraphic".to_owned();
    let numbered = || effects.iter().enumerate();
    for (index, effect) in numbered() {
        match effect.kind {
            EffectKind::InnerShadow | EffectKind::InnerGlow => text += &shadow(effect, index),
            EffectKind::Grain => text += &grain(effect, index),
            _ => continue,
        }
        text += &merge(&[&top, &format!("shade{index}")], &format!("on{index}"));
        top = format!("on{index}");
    }
    let mut layers = Vec::new();
    for (index, effect) in numbered().filter(|(_, effect)| effect.kind.is_outside()) {
        text += &shadow(effect, index);
        layers.push(format!("shade{index}"));
    }
    if !layers.is_empty() {
        layers.push(top);
        let layers: Vec<&str> = layers.iter().map(String::as_str).collect();
        text += &merge(&layers, "all");
        top = "all".to_owned();
    }
    for (index, effect) in numbered().filter(|(_, e)| e.kind == EffectKind::LayerBlur) {
        text += &format!(
            "<feGaussianBlur in=\"{top}\" stdDeviation=\"{}\" result=\"soft{index}\"/>\n",
            number(effect.size)
        );
        top = format!("soft{index}");
    }
    text
}

fn merge(layers: &[&str], result: &str) -> String {
    let layers: String = layers
        .iter()
        .map(|layer| format!("<feMergeNode in=\"{layer}\"/>"))
        .collect();
    format!("<feMerge result=\"{result}\">{layers}</feMerge>\n")
}

/// Leaves a shadow or glow in `shade{index}`.
fn shadow(effect: &Effect, index: usize) -> String {
    let is_inside = !effect.kind.is_outside();
    let mut text = String::new();
    let mut shape = "SourceAlpha".to_owned();
    if effect.spread != 0.0 {
        let operator = if (effect.spread > 0.0) == is_inside {
            "erode"
        } else {
            "dilate"
        };
        text += &format!(
            "<feMorphology in=\"{shape}\" operator=\"{operator}\" radius=\"{}\" \
             result=\"grown{index}\"/>\n",
            number(effect.spread.abs())
        );
        shape = format!("grown{index}");
    }
    let [dx, dy] = effect.shift().map(number);
    let (operator, blurred) = if is_inside {
        ("out", "blurred")
    } else {
        ("in", "shade")
    };
    text += &format!(
        "<feOffset in=\"{shape}\" dx=\"{dx}\" dy=\"{dy}\" result=\"moved{index}\"/>\n\
         <feFlood{} result=\"color{index}\"/>\n\
         <feComposite in=\"color{index}\" in2=\"moved{index}\" operator=\"{operator}\" \
         result=\"tinted{index}\"/>\n\
         <feGaussianBlur in=\"tinted{index}\" stdDeviation=\"{}\" result=\"{blurred}{index}\"/>\n",
        solid("flood", effect.color).replace("flood=", "flood-color="),
        number(effect.size.max(0.0) / 2.0),
    );
    if is_inside {
        text += &format!(
            "<feComposite in=\"blurred{index}\" in2=\"SourceAlpha\" operator=\"in\" \
             result=\"shade{index}\"/>\n"
        );
    }
    text
}

fn grain(effect: &Effect, index: usize) -> String {
    let [r, g, b, a] = effect.color.0.map(|value| number(f32::from(value) / 255.0));
    let frequency = number((0.8 / effect.size.max(0.1)).min(2.0));
    format!(
        "<feTurbulence type=\"fractalNoise\" baseFrequency=\"{frequency}\" numOctaves=\"1\"/>\n\
         <feColorMatrix type=\"matrix\" \
         values=\"0 0 0 0 {r} 0 0 0 0 {g} 0 0 0 0 {b} {a} 0 0 0 0\"/>\n\
         <feComposite in2=\"SourceAlpha\" operator=\"in\" result=\"shade{index}\"/>\n"
    )
}
