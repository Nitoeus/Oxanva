//! The conversation with the chosen AI, which edits the open project.

use std::sync::Arc;

use eframe::egui::{
    Align, Button, Frame, Label, Layout, Margin, RichText, ScrollArea, Stroke, Ui, vec2,
};

use crate::ai::chat::{Chat, ChatEvent, Provider};
use crate::i18n::Strings;
use crate::model::Document;
use crate::ui::icons::Icon;
use crate::ui::widgets::{card_frame, icon_button};

use super::composer::{self, Wish};
use super::messages::{Message, Steps, StepsAction};
use super::service::{self, Status};
use super::{Access, AiShared, AiTab, accent_button, heading, hint, wide_button};

/// The open project, as far as the conversation is concerned.
pub struct Project {
    pub document: Arc<Document>,
    /// Describes what the user has selected.
    pub selected: Option<String>,
}

/// What the rest of the window has to do.
pub enum ChatAction {
    OpenSettings(AiTab),
    Steps(StepsAction),
}

#[derive(Default)]
pub struct ChatPanel {
    chat: Option<Chat>,
    /// The service that answers in `chat`.
    provider: Option<Provider>,
    messages: Vec<Message>,
    /// The project when the last message was sent.
    before: Option<Arc<Document>>,
    /// Where the steps of the running answer are listed.
    steps: Option<usize>,
    input: String,
    is_busy: bool,
    /// How tall the field and its buttons were in the last frame.
    composer_height: f32,
    access: Access,
}

impl ChatPanel {
    /// Takes in what happened since the last frame, even while the panel is
    /// hidden.
    pub fn receive(&mut self, strings: &Strings, document: &Arc<Document>) {
        let Some(chat) = &self.chat else {
            return;
        };
        let events: Vec<_> = chat.events.try_iter().collect();
        for event in events {
            match event {
                ChatEvent::Text(text) => self.messages.push(Message::Assistant(text)),
                ChatEvent::Tool(tool) => self.add_step(tool, document),
                ChatEvent::Done => self.finish(document),
                ChatEvent::Failed(error) => {
                    self.finish(document);
                    let text = strings.ai_error(&error);
                    self.messages.push(Message::Problem(text));
                }
            }
        }
    }

    fn add_step(&mut self, tool: String, document: &Arc<Document>) {
        let known = self.steps.and_then(|index| self.messages.get_mut(index));
        if let Some(Message::Steps(steps)) = known {
            if steps.tools.last() != Some(&tool) {
                steps.tools.push(tool);
            }
            return;
        }
        self.steps = Some(self.messages.len());
        self.messages.push(Message::Steps(Steps {
            tools: vec![tool],
            before: Arc::clone(self.before.as_ref().unwrap_or(document)),
            after: None,
        }));
    }

    fn finish(&mut self, document: &Arc<Document>) {
        self.is_busy = false;
        let steps = self.steps.take();
        let known = steps.and_then(|index| self.messages.get_mut(index));
        if let Some(Message::Steps(steps)) = known {
            steps.after = Some(Arc::clone(document));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        shared: &mut AiShared<'_>,
        project: &Project,
        start: impl FnOnce(Provider) -> Result<Chat, String>,
    ) -> Option<ChatAction> {
        let mut action = None;
        let margin = Margin::symmetric(8, 0);
        Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let provider = shared.settings.current();
            let status = if self.is_busy {
                Status::Working
            } else if !self.access.check(&provider) {
                Status::NeedsKey
            } else if provider.model.trim().is_empty() {
                Status::NeedsModel
            } else {
                Status::Ready
            };
            self.header(ui, shared, status, &mut action);
            if self.chat.is_none() {
                setup(ui, shared, &provider, status, &mut action);
            }
            // The conversation gets the room that the composer leaves.
            let gap = ui.spacing().item_spacing.y;
            let height = ui.available_height() - self.composer_height - gap;
            let size = vec2(ui.available_width(), height.max(0.0));
            let layout = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(size, layout, |ui| {
                self.history(ui, shared, project, &mut action);
            });
            let selected = project.selected.as_deref();
            let composer =
                ui.scope(|ui| composer::show(ui, shared, &mut self.input, selected, self.is_busy));
            let height = composer.response.rect.height();
            if height != self.composer_height {
                self.composer_height = height;
                ui.ctx().request_repaint();
            }
            match composer.inner {
                Some(Wish::Send) => self.send(shared, project, start),
                Some(Wish::Stop) => {
                    if let Some(chat) = &self.chat {
                        chat.stop();
                    }
                }
                None => {}
            }
        });
        action
    }

    /// The service and what concerns the whole conversation.
    fn header(
        &mut self,
        ui: &mut Ui,
        shared: &mut AiShared<'_>,
        status: Status,
        action: &mut Option<ChatAction>,
    ) {
        let (texts, palette) = (shared.strings.ai(), shared.palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let can_restart = !self.messages.is_empty() && !self.is_busy;
            let buttons = if can_restart { 64.0 } else { 32.0 };
            let width = ui.available_width() - buttons;
            ui.add_enabled_ui(!self.is_busy, |ui| service::card(ui, shared, status, width));
            if can_restart
                && icon_button(ui, &palette, Icon::Plus, texts.new_chat, false, true).clicked()
            {
                let input = std::mem::take(&mut self.input);
                *self = Self {
                    input,
                    ..Self::default()
                };
            }
            if icon_button(ui, &palette, Icon::Settings, texts.settings, false, true).clicked() {
                *action = Some(ChatAction::OpenSettings(AiTab::Assistant));
            }
        });
    }

    fn history(
        &mut self,
        ui: &mut Ui,
        shared: &AiShared<'_>,
        project: &Project,
        action: &mut Option<ChatAction>,
    ) {
        let texts = shared.strings.ai();
        let area = ScrollArea::vertical().auto_shrink(false);
        area.stick_to_bottom(true).show(ui, |ui| {
            if self.messages.is_empty() {
                ui.add_space(4.0);
                ui.add(Label::new(RichText::new(texts.intro).weak()).wrap());
                ui.add_space(4.0);
                let edge = Stroke::new(1.0, shared.palette.card_edge);
                for example in [texts.example_login, texts.example_menu, texts.example_links] {
                    let size = vec2(ui.available_width(), 32.0);
                    let button = Button::new(example).wrap().min_size(size);
                    if ui
                        .add(button.fill(shared.palette.card).stroke(edge))
                        .clicked()
                    {
                        self.input = example.to_owned();
                    }
                }
            }
            for message in &self.messages {
                if let Some(wanted) = message.show(ui, shared, &project.document) {
                    *action = Some(ChatAction::Steps(wanted));
                }
            }
        });
    }

    fn send(
        &mut self,
        shared: &AiShared<'_>,
        project: &Project,
        start: impl FnOnce(Provider) -> Result<Chat, String>,
    ) {
        let (strings, prompt) = (shared.strings, self.input.trim().to_owned());
        let provider = shared.settings.current();
        let known = self.provider.as_ref();
        if known.is_some_and(|known| *known != provider) {
            // Another AI cannot continue, but it sees the project.
            self.chat = None;
            self.provider = None;
            if !self.messages.is_empty() {
                let text = strings.ai().switched.replace("{name}", &provider.name);
                self.messages.push(Message::Note(text));
            }
        }
        let known = self.chat.take().map_or_else(|| start(provider.clone()), Ok);
        let result = known.and_then(|chat| chat.send(&prompt).map(|()| chat));
        match result {
            Ok(chat) => {
                self.chat = Some(chat);
                self.provider = Some(provider);
                self.messages.push(Message::User(prompt));
                self.before = Some(Arc::clone(&project.document));
                self.input.clear();
                self.is_busy = true;
            }
            Err(error) => {
                self.provider = None;
                let text = strings.ai_error(&error);
                self.messages.push(Message::Problem(text));
            }
        }
    }

    /// Shows a conversation that never took place.
    #[cfg(test)]
    pub fn replay(&mut self, prompt: &str, tools: &[&str], states: [&Arc<Document>; 2]) {
        self.messages.push(Message::User(prompt.to_owned()));
        self.before = Some(Arc::clone(states[0]));
        for tool in tools {
            self.add_step((*tool).to_owned(), states[0]);
        }
        self.finish(states[1]);
    }
}

/// Shows the missing step, if there is one, before the user writes.
fn setup(
    ui: &mut Ui,
    shared: &mut AiShared<'_>,
    provider: &Provider,
    status: Status,
    action: &mut Option<ChatAction>,
) {
    if status == Status::Ready {
        return;
    }
    let texts = shared.strings.ai();
    card_frame(&shared.palette).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, texts.setup);
        if status == Status::NeedsKey {
            let text = texts.key_missing.replace("{key}", &provider.key_name);
            ui.add(Label::new(text).wrap());
            if accent_button(ui, texts.add_key).clicked() {
                shared.edit_key(provider);
            }
        } else {
            let text = texts.need_model.replace("{name}", &provider.name);
            ui.add(Label::new(text).wrap());
            if accent_button(ui, texts.pick_model).clicked() {
                *action = Some(ChatAction::OpenSettings(AiTab::Assistant));
            }
        }
        hint(ui, texts.or_program);
        if wide_button(ui, texts.connect_program).clicked() {
            *action = Some(ChatAction::OpenSettings(AiTab::Programs));
        }
    });
}
