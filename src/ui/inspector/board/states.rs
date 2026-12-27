//! Name, states and variants of the component that is open.

use std::sync::Arc;

use eframe::egui::{Id as UiId, RichText, TextEdit, Ui};

use crate::editor::Command;
use crate::model::{Component, Id, State};
use crate::ops::components;
use crate::ui::Shared;
use crate::ui::controls::switch_row;
use crate::ui::icons::Icon;
use crate::ui::widgets::{FIELD, icon_button_sized, section};

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, component: &Arc<Component>) {
    let strings = shared.strings;
    let id = component.id;
    section(ui, "component", strings.component, |ui| {
        let mut name = component.name.clone();
        let field = TextEdit::singleline(&mut name).desired_width(f32::INFINITY);
        let response = ui.add(field);
        if response.changed() {
            let key = UiId::unique(("component name", id)).value();
            shared.editor.edit_merged(key, |document| {
                let mut components = document.components.iter_mut();
                if let Some(component) = components.find(|c| c.id == id) {
                    Arc::make_mut(component).name.clone_from(&name);
                }
            });
        }
        if response.lost_focus() {
            shared.editor.stop_merging();
        }
        ui.label(RichText::new(strings.states).small().weak());
        for state in State::ALL {
            let mut is_on = component.has_state(state);
            // Every component keeps its default state.
            let can_change = state != State::Default;
            let name = strings.state(state);
            let row = ui.add_enabled_ui(can_change, |ui| switch_row(ui, &mut is_on, name));
            if row.inner.changed() {
                if is_on {
                    let board = shared.editor.edit(|d| components::add_state(d, id, state));
                    open(shared, board.flatten());
                } else {
                    shared
                        .editor
                        .edit(|d| components::remove_state(d, id, state));
                }
            }
        }
        variants(ui, shared, component);
    });
}

fn variants(ui: &mut Ui, shared: &mut Shared<'_>, component: &Component) {
    let strings = shared.strings;
    let id = component.id;
    let is_custom = |state: State| matches!(state, State::Custom(_));
    let variants = component.states.iter().filter(|s| is_custom(s.state));
    let mut count = 0;
    for variant in variants {
        count += 1;
        let state = variant.state;
        ui.horizontal(|ui| {
            let mut name = variant.name.clone().unwrap_or_default();
            let width = ui.available_width() - FIELD - ui.spacing().item_spacing.x;
            let field = TextEdit::singleline(&mut name)
                .hint_text(strings.state(state))
                .desired_width(width);
            let response = ui.add(field);
            if response.changed() {
                let key = UiId::unique(("variant name", variant.board.id)).value();
                shared.editor.edit_merged(key, |document| {
                    components::rename_variant(document, id, state, &name);
                });
            }
            if response.lost_focus() {
                shared.editor.stop_merging();
            }
            let palette = &shared.palette;
            let remove = strings.remove;
            if icon_button_sized(ui, palette, Icon::Trash, remove, false, true, FIELD).clicked() {
                shared
                    .editor
                    .edit(|d| components::remove_state(d, id, state));
            }
        });
    }
    if ui.button(strings.add_variant).clicked() {
        let name = format!("{} {}", strings.state(State::Custom(0)), count + 1);
        let board = shared
            .editor
            .edit(|d| components::add_variant(d, id, &name));
        open(shared, board.flatten());
    }
}

/// Goes to the artboard of a new state.
fn open(shared: &mut Shared<'_>, board: Option<Id>) {
    if let Some(board) = board {
        shared.editor.select_board(board);
        shared.commands.push(Command::ZoomFit);
    }
}
