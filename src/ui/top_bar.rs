//! Menus, undo, the mode switch and view settings.

use eframe::egui::{Align, Color32, Layout, MenuBar, Rect, Style, Ui, UiBuilder, vec2};

use crate::canvas::Mode;
use crate::editor::Command;
use crate::i18n::Language;

use super::controls::{icon_chip, primary_button, segments};
use super::icons::Icon;
use super::theme::ThemeChoice;
use super::widgets::icon_button;
use super::{Shared, menu, recent, shortcuts};

const HEIGHT: f32 = 30.0;

/// Settings that the bar can change.
pub struct BarState<'a> {
    pub mode: &'a mut Mode,
    pub theme: &'a mut ThemeChoice,
    pub language: &'a mut Language,
    pub zoom: f32,
    /// Whether AI programs may use the open project.
    pub is_live: bool,
    /// Those that are connected now.
    pub active: &'a [String],
    /// Those that have Oxanva in their settings.
    pub added: &'a [&'static str],
    /// Set when the user wants to change them.
    pub wants_programs: &'a mut bool,
}

/// Buttons that open a menu have no background until they are used.
fn menu_button_style(style: &mut Style) {
    style.spacing.button_padding = vec2(9.0, 4.0);
    style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
}

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, mut state: BarState<'_>) {
    let area = ui.max_rect();
    let row = Rect::from_center_size(area.center(), vec2(area.width(), HEIGHT));
    let side = |layout| UiBuilder::new().max_rect(row).layout(layout);
    ui.scope_builder(side(Layout::left_to_right(Align::Center)), |ui| {
        MenuBar::new()
            .style(menu_button_style)
            .ui(ui, |ui| menus(ui, shared));
    });
    ui.scope_builder(side(Layout::right_to_left(Align::Center)), |ui| {
        view_settings(ui, shared, &mut state);
    });

    // The mode switch sits in the middle, whatever is left and right of it.
    if area.width() > 1000.0 {
        let middle = Rect::from_center_size(area.center(), vec2(250.0, HEIGHT));
        let layout = Layout::left_to_right(Align::Center).with_main_align(Align::Center);
        let builder = UiBuilder::new().max_rect(middle).layout(layout);
        ui.scope_builder(builder, |ui| modes(ui, shared, state.mode));
    }
}

fn menus(ui: &mut Ui, shared: &mut Shared<'_>) {
    let strings = shared.strings;
    ui.spacing_mut().item_spacing.x = 2.0;
    for (name, entries) in [
        (strings.menu_file, &menu::FILE[..]),
        (strings.menu_edit, &menu::EDIT[..]),
        (strings.menu_arrange, &menu::ARRANGE[..]),
        (strings.menu_view, &menu::VIEW[..]),
        (strings.menu_help, &menu::HELP[..]),
    ] {
        ui.menu_button(name, |ui| {
            menu::commands(ui, shared, entries);
            if name == strings.menu_file {
                recent::menu_rows(ui, shared);
            }
        });
    }
    ui.add_space(6.0);
    for (icon, command) in [(Icon::Undo, Command::Undo), (Icon::Redo, Command::Redo)] {
        let enabled = shared.editor.is_available(command);
        command_button(ui, shared, icon, command, enabled);
    }
}

fn view_settings(ui: &mut Ui, shared: &mut Shared<'_>, state: &mut BarState<'_>) {
    let strings = shared.strings;
    ui.spacing_mut().item_spacing.x = 4.0;
    let has_boards = !shared.editor.document().artboards.is_empty();
    if primary_button(ui, strings.export, has_boards).clicked() {
        shared.commands.push(Command::Export);
    }
    programs(ui, shared, state);
    ui.add_space(4.0);
    let names = Language::ALL.map(|language| (language, language.short_name()));
    segments(ui, state.language, &names);
    let icon = match state.theme {
        ThemeChoice::Dark => Icon::Sun,
        ThemeChoice::Light => Icon::Moon,
    };
    let tooltip = strings.switch_theme;
    if icon_button(ui, &shared.palette, icon, tooltip, false, true).clicked() {
        *state.theme = state.theme.toggled();
    }
    ui.add_space(4.0);
    // In a narrow window, these are only in the menu.
    let has_room = ui.ctx().content_rect().width() >= 900.0;
    let optional = [Command::ToggleRulers, Command::ToggleGrid];
    for (icon, command) in [
        (Icon::Sidebar, Command::ToggleInspector),
        (Icon::Magnet, Command::ToggleSnapping),
        (Icon::Ruler, Command::ToggleRulers),
        (Icon::Grid, Command::ToggleGrid),
    ] {
        if has_room || !optional.contains(&command) {
            command_button(ui, shared, icon, command, true);
        }
    }
    ui.add_space(2.0);
    ui.scope(|ui| {
        menu_button_style(ui.style_mut());
        let zoom = format!("{}%", (state.zoom * 100.0).round());
        ui.menu_button(zoom, |ui| menu::commands(ui, shared, &menu::ZOOM));
    });
}

/// Which AI programs are at work. Only an icon if there is no room.
fn programs(ui: &mut Ui, shared: &Shared<'_>, state: &mut BarState<'_>) {
    let (texts, palette) = (shared.strings.ai(), shared.palette);
    let label = match (state.active, state.added) {
        ([], []) => texts.connect_program.to_owned(),
        _ if !state.is_live => texts.access_off_short.to_owned(),
        ([], [name]) => texts.added_one.replace("{name}", name),
        ([], names) => texts
            .added_many
            .replace("{count}", &names.len().to_string()),
        ([name], _) => texts.active.replace("{name}", name),
        (names, _) => texts
            .active_many
            .replace("{count}", &names.len().to_string()),
    };
    let is_connected = !state.active.is_empty();
    if ui.ctx().content_rect().width() < 1280.0 {
        if icon_button(ui, &palette, Icon::Plug, &label, is_connected, true).clicked() {
            *state.wants_programs = true;
        }
        return;
    }
    let color = if is_connected {
        palette.guide
    } else {
        palette.muted
    };
    if icon_chip(ui, Icon::Plug, color, &label).clicked() {
        *state.wants_programs = true;
    }
}

fn modes(ui: &mut Ui, shared: &mut Shared<'_>, mode: &mut Mode) {
    let strings = shared.strings;
    ui.spacing_mut().item_spacing.x = 6.0;
    let options = [
        (Mode::Design, strings.mode_design),
        (Mode::Prototype, strings.mode_prototype),
    ];
    segments(ui, mode, &options);
    let has_boards = !shared.editor.document().artboards.is_empty();
    command_button(ui, shared, Icon::Play, Command::Preview, has_boards);
}

fn command_button(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    icon: Icon,
    command: Command,
    enabled: bool,
) {
    let mut tooltip = shared.strings.command(command).to_owned();
    let shortcut = shortcuts::label(ui.ctx(), command);
    if !shortcut.is_empty() {
        tooltip = format!("{tooltip} ({shortcut})");
    }
    let is_on = shared.is_on(command);
    if icon_button(ui, &shared.palette, icon, &tooltip, is_on, enabled).clicked() {
        shared.commands.push(command);
    }
}
