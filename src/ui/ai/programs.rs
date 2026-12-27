//! Other AI programs that can use Oxanva through MCP.

use eframe::egui::{Align, Button, Layout, RichText, Role, Ui, WidgetInfo, vec2};

use crate::ai::connect::{self, Program, State};
use crate::ui::controls::switch_row;

use super::{AiShared, block, heading, hint, wide_button};

pub struct Programs {
    /// The state is read from the files only when something may have changed.
    items: Vec<(Program, Result<State, String>)>,
    /// Known programs that are not on this computer.
    missing: Vec<&'static str>,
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
        }
    }

    pub fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let texts = shared.strings.ai();
        block(ui, |ui| {
            switch_row(ui, shared.live, texts.live);
            hint(ui, texts.live_hint);
        });
        block(ui, |ui| {
            for (program, state) in &mut self.items {
                row(ui, shared, program, state);
            }
            if !self.missing.is_empty() {
                let names = self.missing.join(" · ");
                hint(ui, &format!("{}: {names}", texts.not_installed));
            }
        });
        block(ui, |ui| {
            heading(ui, texts.other_program);
            hint(ui, texts.other_program_hint);
            if wide_button(ui, texts.copy_entry).clicked()
                && let Some(text) = shared.check(connect::snippet())
            {
                ui.ctx().copy_text(text);
                shared.messages.push((texts.copied.to_owned(), false));
            }
        });
    }
}

fn row(
    ui: &mut Ui,
    shared: &mut AiShared<'_>,
    program: &Program,
    state: &mut Result<State, String>,
) {
    let (texts, palette) = (shared.strings.ai(), shared.palette);
    let mut result = None;
    ui.horizontal(|ui| {
        ui.label(program.name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = |ui: &mut Ui, label: &str| {
                let response = ui.add(Button::new(label).min_size(vec2(96.0, 0.0)));
                // Several buttons have the same text; the name tells them apart.
                let name = format!("{}: {label}", program.name);
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                response.clicked()
            };
            match state {
                Ok(State::On) => {
                    if button(ui, texts.disconnect) {
                        result = Some(program.disconnect());
                    }
                    ui.label(RichText::new(texts.connected).color(palette.guide));
                }
                Ok(State::Off | State::Elsewhere | State::NotInstalled) => {
                    if button(ui, texts.connect) {
                        result = Some(program.connect());
                    }
                    if *state == Ok(State::Elsewhere) {
                        ui.weak(texts.elsewhere);
                    }
                }
                Err(_) => {
                    ui.label(RichText::new(texts.unreadable).color(palette.error));
                }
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
