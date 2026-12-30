//! Other AI programs that can use Oxanva through MCP.

use eframe::egui::{Align, Label, Layout, Rect, RichText, Role, Sense, Ui, Vec2, WidgetInfo, vec2};

use crate::ai::connect::{self, Program, State};
use crate::ui::controls::primary_button;
use crate::ui::fonts;
use crate::ui::icons::Icon;

use super::dialog::fold;
use super::status::{Status, active_names};
use super::{AiShared, block, heading, hint};

struct Item {
    program: Program,
    /// Read from the file only when something may have changed.
    state: Result<State, String>,
    /// Whether its settings were changed since the dialog was opened. A program
    /// reads them only when it starts.
    is_changed: bool,
    /// Whether it was connected at that time and did not end since.
    was_active: bool,
}

pub struct Programs {
    status: Status,
    items: Vec<Item>,
    /// Known programs that are not on this computer.
    missing: Vec<&'static str>,
    shows_missing: bool,
}

impl Programs {
    pub fn new(programs: Vec<Program>) -> Self {
        let items = programs.into_iter().map(|program| Item {
            state: program.state(),
            program,
            is_changed: false,
            was_active: false,
        });
        let (missing, items): (Vec<_>, Vec<_>) =
            items.partition(|item| item.state == Ok(State::NotInstalled));
        Self {
            status: Status::default(),
            items,
            missing: missing.iter().map(|item| item.program.name).collect(),
            shows_missing: false,
        }
    }

    /// Names of the programs that have Oxanva in their settings.
    pub fn added(&self) -> Vec<&'static str> {
        let items = self.items.iter();
        items
            .filter(|item| item.state == Ok(State::On))
            .map(|item| item.program.name)
            .collect()
    }

    pub fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let texts = shared.strings.ai();
        self.status.show(ui, shared);
        block(ui, |ui| self.list(ui, shared));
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
                    heading(ui, texts.other_program);
                });
            });
            hint(ui, texts.other_program_hint);
        });
    }

    fn list(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let active = active_names(shared.strings, shared.activity);
        for item in &mut self.items {
            let is_active = active.iter().any(|name| name == item.program.name);
            item.show(ui, shared, is_active);
        }
        if self.missing.is_empty() {
            return;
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

    #[cfg(test)]
    pub fn pretend_test(&mut self, result: Result<usize, String>) {
        self.status.pretend(result);
    }
}

impl Item {
    fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>, is_active: bool) {
        // A program that connects after the change has read it.
        self.was_active &= is_active;
        if is_active && !self.was_active {
            self.is_changed = false;
        }
        let (texts, palette) = (shared.strings.ai(), shared.palette);
        let (color, detail) = match self.state {
            Ok(State::On) if self.is_changed => (palette.caution, texts.needs_restart),
            Ok(State::On) if is_active => (palette.guide, texts.running),
            Ok(State::On) => (palette.muted, texts.added),
            Ok(State::Elsewhere) => (palette.caution, texts.elsewhere),
            Ok(_) => (palette.muted, texts.found),
            Err(_) => (palette.error, texts.unreadable),
        };
        let mut result = None;
        let size = vec2(ui.available_width(), 38.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            result = self.button(ui, shared);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                let place = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
                Icon::Terminal.paint(ui.painter(), place, palette.muted);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(self.program.name).family(fonts::strong()));
                    let detail = RichText::new(detail).small().color(color);
                    ui.add(Label::new(detail).truncate());
                });
            });
        });
        if let Err(error) = &self.state {
            hint(ui, &shared.strings.ai_error(error));
        }
        if let Some(result) = result {
            self.is_changed = shared.check(result).is_some();
            self.was_active = is_active;
            self.state = self.program.state();
        }
    }

    /// The one thing to do with the program. Returns what came of it.
    fn button(&self, ui: &mut Ui, shared: &AiShared<'_>) -> Option<Result<(), String>> {
        let texts = shared.strings.ai();
        let label = match self.state {
            Ok(State::On) => texts.disconnect,
            Ok(State::Elsewhere) => texts.repair,
            Ok(_) => texts.connect,
            Err(_) => return None,
        };
        let is_on = self.state == Ok(State::On);
        let button = if is_on {
            ui.button(label)
        } else {
            primary_button(ui, label, true)
        };
        // Several buttons have the same text; the name tells them apart.
        let name = format!("{}: {label}", self.program.name);
        button.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        button.clicked().then(|| {
            if is_on {
                self.program.disconnect()
            } else {
                self.program.connect()
            }
        })
    }
}
