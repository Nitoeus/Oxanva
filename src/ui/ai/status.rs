//! Whether AI programs reach the open project, and a test of the connection.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{Align, Label, Layout, RichText, Sense, Spinner, Ui, vec2};

use crate::ai::activity::{Action, Activity, Outcome};
use crate::ai::check;
use crate::ai::connect::program_name;
use crate::i18n::Strings;
use crate::ui::controls::{primary_button, switch_row};
use crate::ui::icons::Icon;

use super::{AiShared, block, heading, hint, icon_row};

/// The last test of the connection.
#[derive(Default)]
enum Test {
    #[default]
    None,
    Running(Receiver<Result<usize, String>>),
    Finished(Result<usize, String>),
}

/// How often to look whether another window took over.
const RECHECK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct Status {
    test: Test,
    /// When this window was last known to be the one that programs reach.
    reached: Option<(Instant, bool)>,
}

/// How a program is called in the window.
pub fn display_name(strings: &Strings, client: &str) -> String {
    let name = match client {
        "" => strings.ai().unnamed_program,
        client => program_name(client).unwrap_or(client),
    };
    name.to_owned()
}

/// Names of the connected programs, each only once.
pub fn active_names(strings: &Strings, activity: &Activity) -> Vec<String> {
    let mut names = Vec::new();
    for client in activity.active() {
        let name = display_name(strings, &client);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// What a program did and when, such as "Added layers, just now".
pub fn describe(strings: &Strings, action: &Action) -> String {
    let step = strings.ai_tool(&action.tool, action.outcome == Outcome::Done);
    match action.outcome {
        Outcome::Running => format!("{step}…"),
        Outcome::Done => format!("{step}, {}", strings.ago(action.at.elapsed())),
        Outcome::Failed => {
            let ago = strings.ago(action.at.elapsed());
            format!("{}, {ago}", strings.ai().step_failed)
        }
    }
}

impl Status {
    pub fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        self.receive();
        let (strings, texts, palette) = (shared.strings, shared.strings.ai(), shared.palette);
        let is_open = shared.activity.is_open();
        let is_elsewhere = is_open && !self.is_reached(ui, shared);
        let names = active_names(strings, shared.activity);
        let (color, title) = if !*shared.live {
            (palette.muted, texts.access_off.to_owned())
        } else if !is_open {
            (palette.caution, texts.not_open.to_owned())
        } else if is_elsewhere {
            (palette.caution, texts.other_window.to_owned())
        } else if names.is_empty() {
            (palette.guide, texts.waiting.to_owned())
        } else {
            let names = names.join(", ");
            (palette.guide, texts.active.replace("{name}", &names))
        };
        let detail = match shared.activity.last() {
            _ if !*shared.live => texts.access_off_hint.to_owned(),
            _ if is_elsewhere => texts.other_window_hint.to_owned(),
            Some(action) => {
                let name = display_name(strings, &action.client);
                format!("{name}: {}", describe(strings, &action))
            }
            None if names.is_empty() => texts.nobody.to_owned(),
            None => texts.no_steps.to_owned(),
        };
        block(ui, |ui| {
            let size = vec2(ui.available_width(), 38.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                if is_elsewhere && *shared.live {
                    self.claim(ui, shared);
                } else {
                    self.button(ui, shared, is_open && *shared.live);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let painter = ui.painter();
                    painter.circle_filled(dot.center(), 8.0, color.gamma_multiply(0.22));
                    painter.circle_filled(dot.center(), 4.0, color);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        heading(ui, &title);
                        ui.add(Label::new(RichText::new(detail).small().weak()).truncate());
                    });
                });
            });
            self.result(ui, shared);
            ui.add_space(2.0);
            switch_row(ui, shared.live, texts.live);
            hint(ui, texts.live_hint);
        });
        if !*shared.live {
            self.test = Test::None;
        }
    }

    fn is_reached(&mut self, ui: &Ui, shared: &AiShared<'_>) -> bool {
        let Some(server) = shared.server else {
            return true;
        };
        ui.ctx().request_repaint_after(RECHECK);
        if let Some((time, is_reached)) = self.reached
            && time.elapsed() < RECHECK
        {
            return is_reached;
        }
        let is_reached = server.is_current();
        self.reached = Some((Instant::now(), is_reached));
        is_reached
    }

    /// Lets the programs work in this window instead of another one.
    fn claim(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let texts = shared.strings.ai();
        if primary_button(ui, texts.use_this_window, true).clicked()
            && let Some(server) = shared.server
        {
            shared.check(server.claim());
            self.reached = None;
        }
    }

    fn button(&mut self, ui: &mut Ui, shared: &AiShared<'_>, is_possible: bool) {
        let texts = shared.strings.ai();
        if matches!(self.test, Test::Running(_)) {
            ui.weak(texts.testing);
            ui.add(Spinner::new().size(14.0));
            return;
        }
        let button = ui.add_enabled(is_possible, eframe::egui::Button::new(texts.test));
        if button.on_hover_text(texts.test_hint).clicked() {
            self.start(ui, shared.activity);
        }
    }

    fn result(&self, ui: &mut Ui, shared: &AiShared<'_>) {
        let (strings, palette) = (shared.strings, shared.palette);
        match &self.test {
            Test::Finished(Ok(tools)) => {
                let text = strings
                    .ai()
                    .test_passed
                    .replace("{count}", &tools.to_string());
                icon_row(ui, Icon::Check, palette.guide, &text, palette.text);
            }
            Test::Finished(Err(error)) => {
                let text = strings.ai_error(error);
                icon_row(ui, Icon::Warning, palette.error, &text, palette.error);
            }
            Test::None | Test::Running(_) => {}
        }
    }

    fn start(&mut self, ui: &Ui, activity: &Activity) {
        let (sender, receiver) = channel();
        let (ctx, activity) = (ui.ctx().clone(), activity.clone());
        // The window has to answer the test, so it must not wait for it.
        thread::spawn(move || {
            let result = check::run(&activity);
            if let Err(error) = &result {
                log::warn!("the connection test failed: {error}");
            }
            if sender.send(result).is_err() {
                log::info!("nobody waits for the connection test any more");
            }
            ctx.request_repaint();
        });
        self.test = Test::Running(receiver);
    }

    fn receive(&mut self) {
        let Test::Running(receiver) = &self.test else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => self.test = Test::Finished(result),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.test = Test::Finished(Err("the MCP server ended".into()));
            }
        }
    }

    /// Shows a finished test that never took place.
    #[cfg(test)]
    pub fn pretend(&mut self, result: Result<usize, String>) {
        self.test = Test::Finished(result);
    }
}
