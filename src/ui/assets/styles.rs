//! Palette colors, text styles and effect styles. Items that use one follow
//! it when it changes.

use eframe::egui::{Button, Popup, PopupCloseBehavior, Response, Sense, TextEdit, Ui, Vec2, vec2};

use crate::model::{Document, Id, NamedColor, NamedEffects, NamedTextStyle, Node, NodeKind};
use crate::ops::styles::count_users;
use crate::ui::color_button::{color_picker, paint_swatch};
use crate::ui::icons::Icon;
use crate::ui::widgets::icon_button_sized;
use crate::ui::{Shared, menu, motion};

const SWATCH: f32 = 28.0;

pub fn colors(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    let selected = shared.editor.single();
    let selected = selected.and_then(|node| Some((node.id, node.main_fill()?.main_color())));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (index, named) in document.colors.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::click());
            let inset = 1.5 * (1.0 - motion::hover(&response));
            paint_swatch(ui, rect.shrink(inset), named.color);
            let response = response.on_hover_text(format!("{}  {}", named.name, named.color.hex()));
            if response.clicked() {
                let link = Some(named.id);
                let color = named.color;
                shared.editor.set_color(color, link);
            }
            details(
                ui,
                shared,
                &response,
                named.id,
                &named.name,
                |ui, shared| {
                    let mut color = named.color;
                    if color_picker(ui, response.id, &mut color) {
                        let key = response.id.with("color").value();
                        shared.editor.edit_merged(key, |document| {
                            if let Some(named) = document.colors.get_mut(index) {
                                named.color = color;
                            }
                        });
                    }
                },
            );
        }
        let name = strings.add_color;
        let enabled = selected.is_some();
        let plus = Icon::Plus;
        if icon_button_sized(ui, &shared.palette, plus, name, false, enabled, SWATCH).clicked()
            && let Some((node, color)) = selected
        {
            shared.editor.edit(|document| {
                let known = document.colors.iter().find(|named| named.color == color);
                let id = known.map(|named| named.id).unwrap_or_else(|| {
                    let name = format!("{} {}", strings.color, document.colors.len() + 1);
                    let id = document.allocate_id();
                    document.colors.push(NamedColor { id, name, color });
                    id
                });
                if let Some(node) = document.node_mut(node) {
                    node.set_main_color(color, Some(id));
                }
            });
        }
    });
    if document.colors.is_empty() {
        ui.weak(strings.colors_hint);
    }
}

pub fn text_styles(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    let single = shared.editor.single().cloned();
    let content = single.as_ref().and_then(|node| match &node.kind {
        NodeKind::Text(content) => Some(content.clone()),
        _ => None,
    });
    for (index, named) in document.text_styles.iter().enumerate() {
        let style = &named.style;
        let label = format!("{}  {} {}", named.name, style.font_family, style.font_size);
        let response = row(ui, &label);
        if response.clicked() {
            shared.editor.edit_nodes(|node| {
                if let NodeKind::Text(content) = &mut node.kind {
                    content.style = Some(named.id);
                }
            });
        }
        details(
            ui,
            shared,
            &response,
            named.id,
            &named.name,
            |ui, shared| {
                if let Some(content) = &content
                    && update_button(ui, shared)
                {
                    shared.editor.edit(|document| {
                        if let Some(named) = document.text_styles.get_mut(index) {
                            named.style = named.style.with_style(content);
                        }
                    });
                }
            },
        );
    }
    let button = Button::new(strings.add_text_style);
    if ui.add_enabled(content.is_some(), button).clicked()
        && let (Some(node), Some(mut style)) = (single, content)
    {
        style.text.clear();
        style.style = None;
        style.spans.clear();
        shared.editor.edit(|document| {
            let id = document.allocate_id();
            let name = format!("{} {}", strings.style, document.text_styles.len() + 1);
            document
                .text_styles
                .push(NamedTextStyle { id, name, style });
            let node = document.node_mut(node.id);
            if let Some(NodeKind::Text(content)) = node.map(|node| &mut node.kind) {
                content.style = Some(id);
            }
        });
    }
}

pub fn effect_styles(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    let source = shared.editor.single().cloned();
    let source = source.filter(|node: &std::sync::Arc<Node>| !node.effects.is_empty());
    for (index, named) in document.effect_styles.iter().enumerate() {
        let response = row(ui, &named.name);
        if response.clicked() {
            let id = named.id;
            shared.editor.edit_nodes(|n| n.effect_style = Some(id));
        }
        details(
            ui,
            shared,
            &response,
            named.id,
            &named.name,
            |ui, shared| {
                if let Some(source) = &source
                    && update_button(ui, shared)
                {
                    shared.editor.edit(|document| {
                        if let Some(named) = document.effect_styles.get_mut(index) {
                            named.effects.clone_from(&source.effects);
                        }
                    });
                }
            },
        );
    }
    let button = Button::new(strings.add_effect_style);
    if ui.add_enabled(source.is_some(), button).clicked()
        && let Some(source) = source
    {
        shared.editor.edit(|document| {
            let id = document.allocate_id();
            let name = format!("{} {}", strings.style, document.effect_styles.len() + 1);
            let effects = source.effects.clone();
            document
                .effect_styles
                .push(NamedEffects { id, name, effects });
            if let Some(node) = document.node_mut(source.id) {
                node.effect_style = Some(id);
            }
        });
    }
}

fn row(ui: &mut Ui, label: &str) -> Response {
    let width = ui.available_width();
    ui.add_sized(vec2(width, SWATCH), Button::new(label).truncate())
}

fn update_button(ui: &mut Ui, shared: &Shared<'_>) -> bool {
    menu::item(ui, Icon::Brush, shared.strings.update_style).clicked()
}

/// The name of any kind of style.
fn name_of(document: &mut Document, id: Id) -> Option<&mut String> {
    let colors = document.colors.iter_mut().map(|s| (s.id, &mut s.name));
    let texts = document.text_styles.iter_mut().map(|s| (s.id, &mut s.name));
    let effects = document.effect_styles.iter_mut();
    let effects = effects.map(|s| (s.id, &mut s.name));
    let mut names = colors.chain(texts).chain(effects);
    names.find(|(known, _)| *known == id).map(|(_, name)| name)
}

fn remove(document: &mut Document, id: Id) {
    document.colors.retain(|style| style.id != id);
    document.text_styles.retain(|style| style.id != id);
    document.effect_styles.retain(|style| style.id != id);
}

/// What a click with the right button opens: name, `more` and removal.
fn details(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    response: &Response,
    id: Id,
    name: &str,
    more: impl FnOnce(&mut Ui, &mut Shared<'_>),
) {
    let strings = shared.strings;
    Popup::context_menu(response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(228.0);
            let mut name = name.to_owned();
            let field = TextEdit::singleline(&mut name).desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                let key = response.id.with("name").value();
                shared.editor.edit_merged(key, |document| {
                    if let Some(old) = name_of(document, id) {
                        *old = name;
                    }
                });
            }
            let count = count_users(shared.editor.document(), id);
            ui.weak(format!("{} {count}", strings.style_users));
            more(ui, shared);
            if menu::item(ui, Icon::Trash, strings.remove).clicked() {
                shared.editor.edit(|document| remove(document, id));
            }
        });
    // Later changes are undone on their own.
    if response.secondary_clicked() {
        ui.ctx().request_repaint();
        shared.editor.stop_merging();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Color;

    #[test]
    fn styles_are_renamed_and_removed_by_id() {
        let mut document = Document::new("Test");
        for (id, name) in [(7, "One"), (8, "Two")] {
            document.colors.push(NamedColor {
                id,
                name: name.to_owned(),
                color: Color::BLACK,
            });
        }
        *name_of(&mut document, 8).unwrap() = "New".to_owned();
        assert!(name_of(&mut document, 9).is_none());
        remove(&mut document, 7);
        assert_eq!(document.colors.len(), 1);
        assert_eq!(document.colors[0].name, "New");
    }
}
