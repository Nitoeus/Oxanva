//! Shadows, glows, blurs and grain.

use eframe::egui::Ui;

use crate::model::{Effect, EffectKind, Node};
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::{choice, drop_down};
use crate::ui::menu;
use crate::ui::widgets::{Number, section, share};

use super::layer_row::layer_row;
use super::{apply, number, set};

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    let strings = shared.strings;
    section(ui, "effects", strings.effects, |ui| {
        style(ui, shared, node);
        let count = node.effects.len();
        for (index, effect) in node.effects.iter().enumerate().rev() {
            ui.push_id(("effect", index), |ui| {
                let can_raise = index + 1 < count;
                let action = layer_row(
                    ui,
                    shared,
                    effect.visible,
                    can_raise,
                    |ui, shared, width| kind(ui, shared, index, effect.kind, width),
                );
                if let Some(action) = action {
                    set(shared, |node| {
                        node.effect_style = None;
                        action.apply(&mut node.effects, index, |effect| &mut effect.visible);
                    });
                }
                details(ui, shared, index, effect);
            });
        }
        if ui.button(strings.add_effect).clicked() {
            // Suggest something that the item does not have yet.
            let is_new = |kind: &EffectKind| node.effects.iter().all(|e| e.kind != *kind);
            let kind = EffectKind::ALL.into_iter().find(is_new);
            let effect = Effect::new(kind.unwrap_or(EffectKind::DropShadow));
            set(shared, |node| {
                node.effect_style = None;
                node.effects.push(effect);
            });
        }
    });
}

/// Which effect style the item follows.
fn style(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    if document.effect_styles.is_empty() {
        return;
    }
    let current = node.effect_style;
    let linked = document
        .effect_styles
        .iter()
        .find(|s| Some(s.id) == current);
    let label = linked.map_or(strings.no_style, |style| &style.name);
    let width = ui.available_width();
    drop_down("effect-style", width, label).show_ui(ui, |ui| {
        if menu::option(ui, linked.is_none(), strings.no_style).clicked() {
            set(shared, |node| node.effect_style = None);
        }
        for style in &document.effect_styles {
            if menu::option(ui, Some(style.id) == current, &style.name).clicked() {
                set(shared, |node| node.effect_style = Some(style.id));
            }
        }
    });
}

/// The effect to change by hand, which ends its link to a style.
fn effect_of(node: &mut Node, index: usize) -> Option<&mut Effect> {
    node.effect_style = None;
    node.effects.get_mut(index)
}

fn kind(ui: &mut Ui, shared: &mut Shared<'_>, index: usize, mut kind: EffectKind, width: f32) {
    let strings = shared.strings;
    let name = |kind| strings.effect_kind(kind);
    if choice(ui, "kind", width, &mut kind, &EffectKind::ALL, name) {
        set(shared, |node| {
            if let Some(effect) = effect_of(node, index) {
                *effect = Effect {
                    visible: effect.visible,
                    ..Effect::new(kind)
                };
            }
        });
    }
}

fn details(ui: &mut Ui, shared: &mut Shared<'_>, index: usize, effect: &Effect) {
    let strings = shared.strings;
    let half = share(ui, 2);
    let kind = effect.kind;
    if kind.is_shadow() {
        ui.horizontal(|ui| {
            for (axis, label) in ["X", "Y"].into_iter().enumerate() {
                let field = Number::new(label).range(-1000.0..=1000.0);
                let value = effect.offset[axis];
                number(ui, shared, field, half, value, move |node, value| {
                    if let Some(effect) = effect_of(node, index) {
                        effect.offset[axis] = value;
                    }
                });
            }
        });
    }
    let has_spread = kind.is_shadow() || kind.is_glow();
    ui.horizontal(|ui| {
        if !kind.is_blur() {
            let mut color = effect.color;
            let response = color_button(ui, strings, &mut color);
            apply(shared, &response, &format!("effect-{index}"), |node| {
                if let Some(effect) = effect_of(node, index) {
                    effect.color = color;
                }
            });
        }
        let width = share(ui, if has_spread { 2 } else { 1 });
        let label = if has_spread {
            strings.blur_short
        } else {
            strings.size
        };
        let field = Number::new(label).range(0.0..=500.0).speed(0.2);
        number(ui, shared, field, width, effect.size, |node, value| {
            if let Some(effect) = effect_of(node, index) {
                effect.size = value;
            }
        });
        if has_spread {
            let field = Number::new(strings.spread).range(-200.0..=200.0).speed(0.2);
            number(ui, shared, field, width, effect.spread, |node, value| {
                if let Some(effect) = effect_of(node, index) {
                    effect.spread = value;
                }
            });
        }
    });
}
