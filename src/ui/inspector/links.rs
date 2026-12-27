//! Prototype links of the selected item.

use eframe::egui::{Id as UiId, Key, Ui};

use crate::canvas::{add_link, default_action};
use crate::model::{Action, GamepadButton, Id, Link, NodeKind, Transition, Trigger};
use crate::ui::Shared;
use crate::ui::controls::{choice, drop_down};
use crate::ui::icons::Icon;
use crate::ui::menu::{caption, option, option_value};
use crate::ui::widgets::{FIELD, Number, icon_button_sized, section};

#[derive(Clone, Copy, PartialEq)]
enum TriggerKind {
    Click,
    Hover,
    Key,
    Gamepad,
    After,
}

/// Keys that make sense in a prototype.
const KEYS: [Key; 14] = [
    Key::Enter,
    Key::Space,
    Key::Escape,
    Key::Tab,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::W,
    Key::A,
    Key::S,
    Key::D,
    Key::E,
    Key::Q,
];

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    if shared.editor.component().is_some() {
        section(ui, "interactions", strings.interactions, |ui| {
            ui.weak(strings.prototype_component_hint);
        });
        return;
    }
    start(ui, shared);
    let Some(node) = shared.editor.single().cloned() else {
        section(ui, "interactions", strings.interactions, |ui| {
            ui.weak(strings.prototype_hint);
        });
        return;
    };
    let links: Vec<Link> = shared
        .editor
        .document()
        .links
        .iter()
        .filter(|link| link.source == node.id)
        .cloned()
        .collect();
    for link in &links {
        section(ui, "interaction", strings.interaction, |ui| {
            show_link(ui, shared, link);
        });
    }
    section(ui, "interactions", strings.interactions, |ui| {
        if ui.button(strings.add_interaction).clicked() {
            let action = default_action(shared.editor.document(), node.id);
            add_link(shared.editor, node.id, action);
        }
    });
}

fn start(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    let Some(first) = document.artboards.first() else {
        return;
    };
    section(ui, "start_screen", strings.start_screen, |ui| {
        let current = document.start.unwrap_or(first.id);
        let boards: Vec<(Id, &str)> = document
            .artboards
            .iter()
            .map(|board| (board.id, board.name.as_str()))
            .collect();
        if let Some(board) = pick_board(ui, "start", current, &boards) {
            shared.editor.edit(|d| d.start = Some(board));
        }
    });
}

fn pick_board(ui: &mut Ui, id: &str, current: Id, boards: &[(Id, &str)]) -> Option<Id> {
    let name = boards.iter().find(|(id, _)| *id == current);
    let mut picked = None;
    let name = name.map_or("", |(_, name)| *name);
    drop_down(id, ui.available_width(), name).show_ui(ui, |ui| {
        for (id, name) in boards {
            if option(ui, *id == current, name).clicked() {
                picked = Some(*id);
            }
        }
    });
    picked
}

fn show_link(ui: &mut Ui, shared: &mut Shared<'_>, link: &Link) {
    let mut new = link.clone();
    let strings = shared.strings;
    ui.push_id(link.id, |ui| {
        let button = FIELD;
        ui.horizontal(|ui| {
            let width = ui.available_width() - button - ui.spacing().item_spacing.x;
            trigger(ui, shared, &mut new.trigger, width);
            let icon = Icon::Trash;
            let palette = &shared.palette;
            if icon_button_sized(ui, palette, icon, strings.remove, false, true, button).clicked() {
                let id = link.id;
                shared.editor.edit(|d| d.links.retain(|l| l.id != id));
            }
        });
        trigger_detail(ui, shared, &mut new.trigger);
        action(ui, shared, link, &mut new.action);

        let width = ui.available_width();
        let name = |transition| strings.transition(transition);
        let value = &mut new.transition;
        choice(ui, "transition", width, value, &Transition::ALL, name);
        if new.transition != Transition::None {
            let mut duration = new.duration_ms as f32;
            let field = Number::new(strings.duration)
                .suffix(" ms")
                .range(0.0..=5000.0)
                .speed(5.0);
            let response = field.show(ui, width, &mut duration);
            new.duration_ms = duration.round() as u32;
            if response.drag_stopped() || response.lost_focus() {
                shared.editor.stop_merging();
            }
        }
    });
    let still_exists = shared
        .editor
        .document()
        .links
        .iter()
        .any(|l| l.id == link.id);
    if new != *link && still_exists {
        let key = UiId::unique(("link", link.id)).value();
        shared.editor.edit_merged(key, |document| {
            if let Some(link) = document.links.iter_mut().find(|l| l.id == new.id) {
                *link = new;
            }
        });
    }
}

fn trigger(ui: &mut Ui, shared: &Shared<'_>, trigger: &mut Trigger, width: f32) {
    let strings = shared.strings;
    let mut kind = match trigger {
        Trigger::Click => TriggerKind::Click,
        Trigger::Hover => TriggerKind::Hover,
        Trigger::Key(_) => TriggerKind::Key,
        Trigger::Gamepad(_) => TriggerKind::Gamepad,
        Trigger::After(_) => TriggerKind::After,
    };
    let options = [
        TriggerKind::Click,
        TriggerKind::Hover,
        TriggerKind::Key,
        TriggerKind::Gamepad,
        TriggerKind::After,
    ];
    let name = |kind| match kind {
        TriggerKind::Click => strings.trigger_click,
        TriggerKind::Hover => strings.trigger_hover,
        TriggerKind::Key => strings.trigger_key,
        TriggerKind::Gamepad => strings.trigger_gamepad,
        TriggerKind::After => strings.trigger_after,
    };
    if choice(ui, "trigger", width, &mut kind, &options, name) {
        *trigger = match kind {
            TriggerKind::Click => Trigger::Click,
            TriggerKind::Hover => Trigger::Hover,
            TriggerKind::Key => Trigger::Key(Key::Enter.name().to_owned()),
            TriggerKind::Gamepad => Trigger::Gamepad(GamepadButton::A),
            TriggerKind::After => Trigger::After(2000),
        };
    }
}

fn trigger_detail(ui: &mut Ui, shared: &Shared<'_>, trigger: &mut Trigger) {
    let width = ui.available_width();
    match trigger {
        Trigger::Key(key) => {
            let selected = key.clone();
            drop_down("key", width, &selected).show_ui(ui, |ui| {
                for option in KEYS {
                    option_value(ui, key, option.name().to_owned(), option.name());
                }
            });
        }
        Trigger::Gamepad(button) => {
            let name = |button| shared.strings.gamepad_button(button);
            choice(ui, "gamepad", width, button, &GamepadButton::ALL, name);
        }
        Trigger::After(ms) => {
            let mut value = *ms as f32;
            let field = Number::new(shared.strings.delay)
                .suffix(" ms")
                .range(0.0..=60_000.0)
                .speed(10.0);
            field.show(ui, width, &mut value);
            *ms = value.round() as u32;
        }
        Trigger::Click | Trigger::Hover => {}
    }
}

fn action(ui: &mut Ui, shared: &Shared<'_>, link: &Link, action: &mut Action) {
    let strings = shared.strings;
    let document = shared.editor.document();
    let own = document.board_of(link.source);
    let board_name = |id| {
        let board = document.board(id);
        board.map_or(String::new(), |board| board.name.clone())
    };
    let component = match document.node(link.source).map(|node| &node.kind) {
        Some(NodeKind::Instance { component, .. }) => document.component(*component),
        _ => None,
    };
    let name = match *action {
        Action::Navigate(board) => board_name(board),
        Action::Overlay(board) => format!("{}: {}", strings.overlay, board_name(board)),
        Action::Back => strings.action_back.to_owned(),
        Action::SetState(state) => {
            let name = strings.state_in(component, state);
            format!("{}: {name}", strings.state_label)
        }
    };
    drop_down("action", ui.available_width(), &name).show_ui(ui, |ui| {
        for board in document.artboards.iter().filter(|b| Some(b.id) != own) {
            option_value(ui, action, Action::Navigate(board.id), &board.name);
        }
        option_value(ui, action, Action::Back, strings.action_back);
        if let Some(component) = component {
            caption(ui, strings.state_label);
            for state in &component.states {
                let name = strings.state_of(state);
                option_value(ui, action, Action::SetState(state.state), &name);
            }
        }
        if document.artboards.len() > 1 {
            caption(ui, strings.overlay);
            for board in document.artboards.iter().filter(|b| Some(b.id) != own) {
                option_value(ui, action, Action::Overlay(board.id), &board.name);
            }
        }
    });
}
