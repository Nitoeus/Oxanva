//! Other AI programs that can use Oxanva through MCP.

use eframe::egui::{Align, Layout, Rect, RichText, Role, Sense, Ui, Vec2, WidgetInfo, vec2};

use crate::ai::connect::{self, Program, State};
use crate::ui::controls::{primary_button, switch_row};
use crate::ui::fonts;
use crate::ui::icons::Icon;

use super::dialog::{divider, fold};
use super::{AiShared, block, hint, icon_row};

pub struct Programs {
    /// The state is read from the files only when something may have changed.
    items: Vec<(Program, Result<State, String>)>,
    /// Known programs that are not on this computer.
    missing: Vec<&'static str>,
    shows_missing: bool,
}

impl Programs {
    pub fn new(programs: Vec<Program>) -> Self {
        let items = programs.into_iter().map(|program| {
            let state = program.state();
            (program, state)
        });
        let (missing, items): (Vec<_>, Vec<_>) =
            items.partition(|(_, state)| *state == Ok(State::NotInstalled));
        let missing = missing.into_iter().map(|(program, _)| program.name);
        Self {
            items,
            missing: missing.collect(),
            shows_missing: false,
        }
    }

    pub fn connected(&self) -> Vec<&'static str> {
        let items = self.items.iter();
        items
            .filter(|(_, state)| *state == Ok(State::On))
            .map(|(program, _)| program.name)
            .collect()
    }

    pub fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let (texts, muted) = (shared.strings.ai(), shared.palette.muted);
        block(ui, |ui| self.list(ui, shared));
        icon_row(ui, Icon::Info, muted, texts.restart_hint, muted);
        block(ui, |ui| {
            switch_row(ui, shared.live, texts.live);
            hint(ui, texts.live_hint);
        });
        block(ui, |ui| {
            let size = vec2(ui.available_width(), 28.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                if ui.button(texts.copy_entry).clicked()
                    && let Some(text) = shared.check(connect::snippet())
                {
                    ui.ctx().copy_text(text);
                    shared.messages.push((texts.copied.to_owned(), false));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(texts.other_program);
                });
            });
            hint(ui, texts.other_program_hint);
        });
    }

    fn list(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        for (index, (program, state)) in self.items.iter_mut().enumerate() {
            if index > 0 {
                divider(ui);
            }
            row(ui, shared, program, state);
        }
        if self.missing.is_empty() {
            return;
        }
        if !self.items.is_empty() {
            divider(ui);
        }
        let count = self.missing.len().to_string();
        let label = shared.strings.ai().not_found.replace("{count}", &count);
        if fold(ui, self.shows_missing, &label) {
            self.shows_missing ^= true;
        }
        if self.shows_missing {
            hint(ui, &self.missing.join(" · "));
        }
    }
}

fn row(
    ui: &mut Ui,
    shared: &mut AiShared<'_>,
    program: &Program,
    state: &mut Result<State, String>,
) {
    let (texts, palette) = (shared.strings.ai(), shared.palette);
    let (color, detail) = match state {
        Ok(State::On) => (palette.guide, texts.connected),
        Ok(State::Elsewhere) => (palette.muted, texts.elsewhere),
        Ok(_) => (palette.muted, texts.found),
        Err(_) => (palette.error, texts.unreadable),
    };
    let mut result = None;
    let size = vec2(ui.available_width(), 38.0);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        let place = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
        Icon::Terminal.paint(ui.painter(), place, palette.muted);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(program.name).family(fonts::strong()));
            ui.label(RichText::new(detail).small().color(color));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_on = *state == Ok(State::On);
            let (button, label) = match state {
                Ok(State::On) => (ui.button(texts.disconnect), texts.disconnect),
                Ok(_) => (primary_button(ui, texts.connect, true), texts.connect),
                Err(_) => return,
            };
            // Several buttons have the same text; the name tells them apart.
            let name = format!("{}: {label}", program.name);
            button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            if button.clicked() {
                result = Some(if is_on {
                    program.disconnect()
                } else {
                    program.connect()
                });
            }
        });
    });
    if let Err(error) = state {
        hint(ui, &shared.strings.ai_error(error));
    }
    if let Some(result) = result {
        if shared.check(result).is_some() {
            let done = texts.restart_program.to_owned();
            shared.messages.push((done, false));
        }
        *state = program.state();
    }
}
