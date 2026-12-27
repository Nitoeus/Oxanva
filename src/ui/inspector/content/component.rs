//! Settings of a component instance.

use eframe::egui::Label;

use crate::ui::controls::drop_down;
use crate::ui::menu::option_value;

use super::*;

pub(super) fn instance(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    component: Id,
    current: State,
    overrides: &[Override],
) {
    let strings = shared.strings;
    let Some(master) = shared.editor.document().component(component).cloned() else {
        return;
    };
    section(ui, "component", strings.component, |ui| {
        ui.add(Label::new(&master.name).truncate());
        let mut new = current;
        let name = strings.state_in(Some(&master), current);
        drop_down("instance-state", ui.available_width(), &name).show_ui(ui, |ui| {
            for state in &master.states {
                option_value(ui, &mut new, state.state, &strings.state_of(state));
            }
        });
        if new != current {
            set(shared, |node| {
                if let NodeKind::Instance { state, .. } = &mut node.kind {
                    *state = new;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(strings.edit_component).clicked() {
                shared.editor.open_component(Some(component));
                shared.commands.push(Command::ZoomFit);
            }
            if ui.button(strings.command(Command::Detach)).clicked() {
                shared.commands.push(Command::Detach);
            }
        });
    });

    // Every named text and filled layer can differ from the master.
    let mut layers: Vec<(String, Option<String>, Option<Color>)> = Vec::new();
    let nodes = master.board(current).map(|board| board.nodes.clone());
    for node in nodes.unwrap_or_default() {
        node.walk(&mut |node| {
            let text = match &node.kind {
                NodeKind::Text(content) => Some(content.text.clone()),
                _ => None,
            };
            let color = match node.fills.as_slice() {
                [fill] => match fill.paint {
                    Paint::Solid(color) => Some(color),
                    _ => None,
                },
                _ => None,
            };
            let is_new = !layers.iter().any(|(name, ..)| *name == node.name);
            if is_new && (text.is_some() || color.is_some()) {
                layers.push((node.name.clone(), text, color));
            }
        });
    }
    if layers.is_empty() {
        return;
    }
    section(ui, "overrides", strings.overrides, |ui| {
        for (name, text, color) in layers {
            let known = overrides.iter().find(|change| change.node == name);
            ui.horizontal(|ui| {
                if let Some(master_color) = color {
                    let changed = known.and_then(|change| change.fill.as_ref());
                    let mut color = changed.map_or(master_color, Paint::main_color);
                    let response = color_button(ui, strings, &mut color);
                    let key = format!("override-fill-{name}");
                    apply(shared, &response, &key, |node| {
                        change_override(node, &name, |o| o.fill = Some(Paint::Solid(color)));
                    });
                }
                if let Some(master_text) = &text {
                    let changed = known.and_then(|change| change.text.clone());
                    let mut value = changed.unwrap_or_else(|| master_text.clone());
                    let field = TextEdit::singleline(&mut value).desired_width(f32::INFINITY);
                    let response = ui.add(field).on_hover_text(&name);
                    let key = format!("override-text-{name}");
                    apply(shared, &response, &key, |node| {
                        change_override(node, &name, |o| o.text = Some(value.clone()));
                    });
                } else {
                    ui.add(Label::new(&name).truncate());
                }
            });
        }
        if !overrides.is_empty() && ui.button(strings.reset_overrides).clicked() {
            set(shared, |node| {
                if let NodeKind::Instance { overrides, .. } = &mut node.kind {
                    overrides.clear();
                }
            });
        }
    });
}

pub(super) fn change_override(node: &mut Node, name: &str, change: impl Fn(&mut Override)) {
    let NodeKind::Instance { overrides, .. } = &mut node.kind else {
        return;
    };
    if let Some(known) = overrides.iter_mut().find(|o| o.node == name) {
        change(known);
        return;
    }
    let mut new = Override {
        node: name.to_owned(),
        text: None,
        fill: None,
    };
    change(&mut new);
    overrides.push(new);
}
