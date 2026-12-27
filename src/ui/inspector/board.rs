//! Artboard settings.

mod states;

use eframe::egui::{Id as UiId, Response, TextEdit, Ui};

use crate::model::{Artboard, Bounds, Color, Id, LayoutGrid};
use crate::ops::resize;
use crate::templates::PRESETS;
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::{drop_down, switch, switch_row};
use crate::ui::icons::Icon;
use crate::ui::menu;
use crate::ui::motion::unfold;
use crate::ui::widgets::{Number, empty, section, share};

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>) {
    let component = shared.editor.component();
    let component = component.and_then(|id| shared.editor.document().component(id).cloned());
    if let Some(component) = &component {
        states::show(ui, shared, component);
    }
    let Some(board) = shared.editor.board().cloned() else {
        empty(ui, Icon::Select, shared.strings.nothing_selected);
        return;
    };
    let strings = shared.strings;
    section(ui, "artboard", strings.artboard, |ui| {
        if component.is_none() {
            let mut name = board.name.clone();
            let field = TextEdit::singleline(&mut name).desired_width(f32::INFINITY);
            let response = ui.add(field);
            apply(shared, &response, "name", board.id, |board| {
                board.name.clone_from(&name);
            });
        }
        frame(ui, shared, &board);
        if component.is_none() {
            let size = board.bounds;
            let is_current =
                |[width, height]: [f32; 2]| size.width == width && size.height == height;
            let current = PRESETS.iter().find(|preset| is_current(preset.size));
            let name = current.map_or(strings.presets, |preset| preset.name);
            drop_down("presets", ui.available_width(), name).show_ui(ui, |ui| {
                for preset in &PRESETS {
                    let [width, height] = preset.size;
                    let label = format!("{}  {width} × {height}", preset.name);
                    if menu::option(ui, is_current(preset.size), &label).clicked() {
                        let bounds = Bounds::new(size.x, size.y, width, height);
                        shared
                            .editor
                            .edit(|d| resize::set_board_bounds(d, board.id, bounds));
                    }
                }
            });
            viewport(ui, shared, &board);
        }
    });
    section(ui, "background", strings.background, |ui| {
        ui.horizontal(|ui| {
            let mut is_on = board.background.is_some();
            if switch(ui, &mut is_on, strings.enabled).changed() {
                edit(shared, board.id, |board| {
                    board.background = is_on.then_some(Color::WHITE);
                });
            }
            if let Some(mut color) = board.background {
                let response = color_button(ui, strings, &mut color);
                apply(shared, &response, "background", board.id, |board| {
                    board.background = Some(color);
                });
                ui.monospace(color.hex());
            }
        });
    });
    section(ui, "guides", strings.guides, |ui| {
        guides(ui, shared, &board)
    });
}

/// Changes an artboard as one step.
fn edit(shared: &mut Shared<'_>, id: Id, change: impl Fn(&mut Artboard)) {
    shared.editor.edit(|document| {
        if let Some(board) = document.board_mut(id) {
            change(board);
        }
    });
}

/// Changes an artboard with a widget; related changes join into one step.
fn apply(
    shared: &mut Shared<'_>,
    response: &Response,
    name: &str,
    id: Id,
    change: impl Fn(&mut Artboard),
) {
    if response.changed() {
        let key = UiId::unique(("board", name, id)).value();
        shared.editor.edit_merged(key, |document| {
            if let Some(board) = document.board_mut(id) {
                change(board);
            }
        });
    }
    if response.drag_stopped() || response.lost_focus() {
        shared.editor.stop_merging();
    }
}

fn frame(ui: &mut Ui, shared: &mut Shared<'_>, board: &Artboard) {
    let width = share(ui, 2);
    let bounds = board.bounds;
    let mut new = bounds;
    let size = |label| Number::new(label).range(1.0..=16_000.0);
    let responses = [
        ui.horizontal(|ui| {
            [
                Number::new("X").show(ui, width, &mut new.x),
                Number::new("Y").show(ui, width, &mut new.y),
            ]
        }),
        ui.horizontal(|ui| {
            [
                size("W").show(ui, width, &mut new.width),
                size("H").show(ui, width, &mut new.height),
            ]
        }),
    ];
    let mut is_done = false;
    for response in responses.iter().flat_map(|row| &row.inner) {
        is_done |= response.drag_stopped() || response.lost_focus();
    }
    if new != bounds {
        let key = UiId::unique(("board frame", board.id)).value();
        shared
            .editor
            .edit_merged(key, |d| resize::set_board_bounds(d, board.id, new));
    }
    if is_done {
        shared.editor.stop_merging();
    }
}

/// Lets a tall artboard scroll behind a window of a phone's height.
fn viewport(ui: &mut Ui, shared: &mut Shared<'_>, board: &Artboard) {
    const PHONE: f32 = 844.0;
    let strings = shared.strings;
    let height = board.bounds.height;
    let mut is_on = board.viewport.is_some();
    let row = switch_row(ui, &mut is_on, strings.scroll_in_preview);
    if row.on_hover_text(strings.viewport_hint).changed() {
        let window = if height > PHONE { PHONE } else { height };
        edit(shared, board.id, |board| {
            board.viewport = is_on.then_some(window);
        });
    }
    unfold(ui, "viewport", is_on, |ui| {
        let Some(mut window) = board.viewport else {
            return;
        };
        let field = Number::new(strings.visible_height).range(1.0..=16_000.0);
        let width = ui.available_width();
        let response = field.show(ui, width, &mut window);
        apply(shared, &response, "viewport", board.id, |board| {
            board.viewport = Some(window);
        });
    });
}

fn guides(ui: &mut Ui, shared: &mut Shared<'_>, board: &Artboard) {
    let strings = shared.strings;
    let id = board.id;
    let mut is_on = board.safe_area.is_some();
    if switch_row(ui, &mut is_on, strings.safe_area).changed() {
        edit(shared, id, |board| {
            board.safe_area = is_on.then_some(5.0);
        });
    }
    unfold(ui, "safe area", board.safe_area.is_some(), |ui| {
        let Some(mut percent) = board.safe_area else {
            return;
        };
        let field = Number::new(strings.margin)
            .suffix("%")
            .range(0.0..=45.0)
            .speed(0.1);
        let width = ui.available_width();
        let response = field.show(ui, width, &mut percent);
        apply(shared, &response, "safe area", id, |board| {
            board.safe_area = Some(percent);
        });
    });

    let mut is_on = board.layout_grid.is_some();
    if switch_row(ui, &mut is_on, strings.layout_grid).changed() {
        edit(shared, id, |board| {
            board.layout_grid = is_on.then_some(LayoutGrid {
                columns: 12,
                gutter: 24.0,
                margin: 48.0,
            });
        });
    }
    unfold(ui, "grid", board.layout_grid.is_some(), |ui| {
        let Some(grid) = &board.layout_grid else {
            return;
        };
        let width = share(ui, 3);
        let mut values = [grid.columns as f32, grid.gutter, grid.margin];
        let labels = [strings.columns, strings.gap, strings.margin];
        ui.horizontal(|ui| {
            for (index, value) in values.iter_mut().enumerate() {
                let range = if index == 0 { 1.0..=48.0 } else { 0.0..=2000.0 };
                let field = Number::new("").range(range);
                let response = field.show(ui, width, value).on_hover_text(labels[index]);
                let [columns, gutter, margin] = [
                    if index == 0 {
                        *value
                    } else {
                        grid.columns as f32
                    },
                    if index == 1 { *value } else { grid.gutter },
                    if index == 2 { *value } else { grid.margin },
                ];
                apply(shared, &response, labels[index], id, |board| {
                    board.layout_grid = Some(LayoutGrid {
                        columns: columns.round() as u32,
                        gutter,
                        margin,
                    });
                });
            }
        });
    });
    if !board.guides.is_empty() && ui.button(strings.remove_guides).clicked() {
        edit(shared, id, |board| board.guides.clear());
    }
}
