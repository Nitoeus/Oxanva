//! Picture and component settings.

mod component;

use eframe::egui::{TextEdit, Ui};

use crate::editor::Command;
use crate::model::{Color, Id, ImageContent, Node, NodeKind, Override, Paint, State};
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::switch_row;
use crate::ui::motion::unfold;
use crate::ui::widgets::{Number, section, share};

use super::{apply, number, set, text};

use component::instance;

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node, fonts: &[String]) {
    match &node.kind {
        NodeKind::Text(content) => text::show(ui, shared, content, fonts),
        NodeKind::Image(content) => image(ui, shared, node, content),
        NodeKind::Instance {
            component,
            state,
            overrides,
        } => instance(ui, shared, *component, *state, overrides),
        _ => {}
    }
}

fn change_image(node: &mut Node, change: impl Fn(&mut ImageContent)) {
    if let NodeKind::Image(content) = &mut node.kind {
        change(content);
    }
}

fn image(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node, content: &ImageContent) {
    let strings = shared.strings;
    let asset = shared.editor.document().image(content.image).cloned();
    section(ui, "image", strings.image, |ui| {
        if let Some(asset) = &asset {
            let name = format!("{}  {} × {}", asset.name, asset.width, asset.height);
            ui.weak(name);
        }
        ui.label(strings.crop);
        let sides = [strings.left, strings.top, strings.right, strings.bottom];
        let width = share(ui, 2);
        for row in 0..2 {
            ui.horizontal(|ui| {
                for side in [row, row + 2] {
                    let field = Number::new(sides[side]).suffix("%").range(0.0..=99.0);
                    let value = content.crop[side] * 100.0;
                    number(ui, shared, field, width, value, move |node, value| {
                        change_image(node, |content| {
                            let opposite = content.crop[(side + 2) % 4];
                            // Leave at least a sliver of the picture.
                            content.crop[side] = (value / 100.0).min(0.99 - opposite).max(0.0);
                        });
                    });
                }
            });
        }
        if let Some(asset) = &asset
            && ui.button(strings.original_size).clicked()
        {
            let [left, top, right, bottom] = content.crop;
            let size = [
                asset.width as f32 * (1.0 - left - right),
                asset.height as f32 * (1.0 - top - bottom),
            ];
            set(shared, |node| {
                node.bounds.width = size[0].max(1.0);
                node.bounds.height = size[1].max(1.0);
            });
        }
        let mut is_sliced = content.nine_slice.is_some();
        if switch_row(ui, &mut is_sliced, strings.nine_slice).changed() {
            let border = asset.as_ref().map_or(16.0, |asset| {
                (asset.width.min(asset.height) as f32 / 4.0).round()
            });
            set(shared, |node| {
                change_image(node, |content| {
                    content.nine_slice = is_sliced.then_some([border; 4]);
                });
            });
        }
        unfold(ui, "slices", content.nine_slice.is_some(), |ui| {
            let Some(slice) = content.nine_slice else {
                return;
            };
            let limit = node.bounds.width.max(node.bounds.height).max(1.0);
            for row in 0..2 {
                ui.horizontal(|ui| {
                    for side in [row, row + 2] {
                        let field = Number::new(sides[side]).range(0.0..=limit);
                        number(ui, shared, field, width, slice[side], move |node, value| {
                            change_image(node, |content| {
                                if let Some(slice) = &mut content.nine_slice {
                                    slice[side] = value;
                                }
                            });
                        });
                    }
                });
            }
        });
    });
}
