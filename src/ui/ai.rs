//! The conversation with an AI and its settings.

mod assistant;
mod chat;
mod dialog;
mod programs;

pub use chat::ChatPanel;
pub use dialog::{AiDialog, AiTab};

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui::{
    Button, Color32, Frame, Label, Response, RichText, TextEdit, Ui, WidgetInfo, vec2,
};

use crate::ai::chat::{AiSettings, Provider, prepare_key_file};
use crate::i18n::Strings;

use super::controls::drop_down;
use super::theme::{Palette, RADIUS};
use super::widgets::FIELD;
use super::{fonts, menu};

/// The key file is read again after this time, because the user changes it in
/// another program.
const RECHECK: Duration = Duration::from_secs(1);

/// What the chat and the dialog need.
pub struct AiShared<'a> {
    pub settings: &'a mut AiSettings,
    /// Whether other programs may edit the open project.
    pub live: &'a mut bool,
    pub strings: &'static Strings,
    pub palette: Palette,
    /// What to tell the user, and whether it is a problem.
    pub messages: &'a mut Vec<(String, bool)>,
}

impl AiShared<'_> {
    /// Tells the user about a failure and returns what worked.
    fn check<T>(&mut self, result: Result<T, String>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                log::warn!("{error}");
                self.messages.push((self.strings.ai_error(&error), true));
                None
            }
        }
    }

    /// Opens the file with the keys in the simple editor of the system.
    fn edit_key(&mut self, provider: &Provider) {
        let open = |path: &Path| {
            let editor = if cfg!(windows) {
                "notepad.exe"
            } else {
                "xdg-open"
            };
            let process = Command::new(editor).arg(path).spawn();
            process
                .map(drop)
                .map_err(|error| format!("could not open the key file: {error}"))
        };
        let result = prepare_key_file(&provider.key_name).and_then(|path| open(&path));
        self.check(result);
    }
}

/// Whether the chosen AI can be used.
#[derive(Default)]
struct Access {
    last: Option<(String, Instant, bool)>,
}

impl Access {
    /// Whether the service has its key or needs none.
    fn check(&mut self, provider: &Provider) -> bool {
        if let Some((id, time, has_access)) = &self.last
            && *id == provider.id
            && time.elapsed() < RECHECK
        {
            return *has_access;
        }
        let has_access = provider.has_access();
        self.last = Some((provider.id.clone(), Instant::now(), has_access));
        has_access
    }
}

/// The list of all services.
fn picker(ui: &mut Ui, shared: &mut AiShared<'_>, width: f32) {
    let current = shared.settings.current();
    let mut chosen = None;
    let list = drop_down("ai service", width, &current.name).show_ui(ui, |ui| {
        for provider in shared.settings.all() {
            if menu::option(ui, provider.id == current.id, &provider.name).clicked() {
                chosen = Some(provider.id);
            }
        }
    });
    let (enabled, name) = (ui.is_enabled(), shared.strings.ai().provider);
    list.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(eframe::egui::Role::ComboBox, enabled, name);
        info.current_text_value = Some(current.name.clone());
        info
    });
    if let Some(id) = chosen {
        shared.settings.provider = id;
    }
}

/// Things that belong together in the dialog, on a surface of their own.
fn block<T>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> T) -> T {
    let fill = Palette::of(ui.ctx()).panel;
    block_on(ui, fill, add)
}

fn block_on<T>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> T) -> T {
    let frame = Frame::new()
        .fill(fill)
        .corner_radius(RADIUS + 3)
        .inner_margin(12);
    let shown = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    shown.inner
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).family(fonts::strong()));
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(Label::new(RichText::new(text).small().weak()).wrap());
}

fn wide_button(ui: &mut Ui, label: &str) -> Response {
    let size = vec2(ui.available_width(), 30.0);
    ui.add_sized(size, Button::new(label).truncate())
}

/// The button for the main thing to do, as wide as its surroundings.
fn accent_button(ui: &mut Ui, label: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let size = vec2(ui.available_width(), 30.0);
    let text = RichText::new(label).color(palette.on_accent);
    ui.add_sized(size, Button::new(text).fill(palette.accent))
}

/// A text field with its name above it.
fn field(ui: &mut Ui, label: &str, text: &mut String, hint: &str) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let name = ui.label(RichText::new(label).small().weak());
        let edit = TextEdit::singleline(text).hint_text(hint);
        let size = vec2(ui.available_width(), FIELD);
        ui.add_sized(size, edit).labelled_by(name.id)
    })
    .inner
}
