//! The conversation with the chosen AI, which edits the open project.

use eframe::egui::{
    Align, Button, Color32, Frame, Id, Key, Label, Layout, Margin, Modifiers, RichText, Role,
    ScrollArea, Spinner, TextEdit, Ui, WidgetInfo, vec2,
};

use crate::ai::chat::{Chat, ChatEvent, Provider};
use crate::i18n::Strings;
use crate::ui::controls::primary_button;
use crate::ui::fonts;
use crate::ui::icons::Icon;
use crate::ui::theme::RADIUS;
use crate::ui::widgets::icon_button;

use super::{Access, AiShared, AiTab, accent_button, block_on, heading, hint, picker, wide_button};

#[derive(Clone, Copy, PartialEq)]
enum From {
    User,
    Assistant,
    Tool,
    Problem,
}

#[derive(Default)]
pub struct ChatPanel {
    chat: Option<Chat>,
    /// The service that answers in `chat`.
    provider: Option<Provider>,
    messages: Vec<(From, String)>,
    input: String,
    is_busy: bool,
    /// How tall the field and its buttons were in the last frame.
    composer_height: f32,
    access: Access,
}

impl ChatPanel {
    fn receive(&mut self, strings: &Strings) {
        let Some(chat) = &self.chat else {
            return;
        };
        for event in chat.events.try_iter() {
            match event {
                ChatEvent::Text(text) => self.messages.push((From::Assistant, text)),
                ChatEvent::Tool(tool) => {
                    let message = (From::Tool, strings.ai_tool(&tool).to_owned());
                    if self.messages.last() != Some(&message) {
                        self.messages.push(message);
                    }
                }
                ChatEvent::Done => self.is_busy = false,
                ChatEvent::Failed(error) => {
                    self.is_busy = false;
                    self.messages
                        .push((From::Problem, strings.ai_error(&error)));
                }
            }
        }
    }

    /// Returns the part of the settings that the user wants to see.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        shared: &mut AiShared<'_>,
        start: impl FnOnce(Provider) -> Result<Chat, String>,
    ) -> Option<AiTab> {
        self.receive(shared.strings);
        let mut wanted = None;
        let margin = Margin::symmetric(8, 0);
        Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.header(ui, shared, &mut wanted);
            if self.chat.is_none() {
                self.setup(ui, shared, &mut wanted);
            }
            // The conversation gets the room that the composer leaves.
            let gap = ui.spacing().item_spacing.y;
            let height = ui.available_height() - self.composer_height - gap;
            let size = vec2(ui.available_width(), height.max(0.0));
            ui.allocate_ui(size, |ui| self.history(ui, shared));
            let composer = ui.scope(|ui| self.composer(ui, shared));
            let height = composer.response.rect.height();
            if height != self.composer_height {
                self.composer_height = height;
                ui.ctx().request_repaint();
            }
            if composer.inner {
                self.send(shared, start);
            }
        });
        wanted
    }

    /// The service and what concerns the whole conversation.
    fn header(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>, wanted: &mut Option<AiTab>) {
        let (texts, palette) = (shared.strings.ai(), shared.palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let can_restart = !self.messages.is_empty() && !self.is_busy;
            let buttons = if can_restart { 64.0 } else { 32.0 };
            let width = ui.available_width() - buttons;
            ui.add_enabled_ui(!self.is_busy, |ui| picker(ui, shared, width));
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
                *wanted = Some(AiTab::Assistant);
            }
        });
    }

    /// Shows the missing step, if there is one, before the user writes.
    fn setup(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>, wanted: &mut Option<AiTab>) {
        let texts = shared.strings.ai();
        let provider = shared.settings.current();
        let needs_key = !self.access.check(&provider);
        if !needs_key && !provider.model.trim().is_empty() {
            return;
        }
        block_on(ui, shared.palette.card, |ui| {
            heading(ui, texts.setup);
            if needs_key {
                let text = texts.key_missing.replace("{key}", &provider.key_name);
                ui.add(Label::new(text).wrap());
                if accent_button(ui, texts.add_key).clicked() {
                    shared.edit_key(&provider);
                }
            } else {
                let text = texts.need_model.replace("{name}", &provider.name);
                ui.add(Label::new(text).wrap());
                if accent_button(ui, texts.pick_model).clicked() {
                    *wanted = Some(AiTab::Assistant);
                }
            }
            hint(ui, texts.or_program);
            if wide_button(ui, texts.connect_program).clicked() {
                *wanted = Some(AiTab::Programs);
            }
        });
    }

    /// Where the user writes. Returns whether the message should be sent.
    fn composer(&mut self, ui: &mut Ui, shared: &AiShared<'_>) -> bool {
        let texts = shared.strings.ai();
        let is_ready = !self.input.trim().is_empty();
        let mut send = false;
        // Enter sends, Shift+Enter starts a new line.
        let id = Id::unique("chat input");
        let is_focused = ui.memory(|memory| memory.has_focus(id));
        if is_focused
            && !self.is_busy
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
        {
            send = true;
        }
        ScrollArea::vertical()
            .id_salt("chat input area")
            .max_height(140.0)
            .show(ui, |ui| {
                let input = TextEdit::multiline(&mut self.input)
                    .id(id)
                    .hint_text(texts.hint)
                    .margin(8)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY);
                let response = ui.add(input);
                let enabled = ui.is_enabled();
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::MultilineTextInput, enabled, texts.hint)
                });
            });
        let size = vec2(ui.available_width(), 30.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            if self.is_busy {
                if ui.button(texts.stop).clicked()
                    && let Some(chat) = &self.chat
                {
                    chat.stop();
                }
                ui.add(Spinner::new().size(16.0));
            } else {
                send |= primary_button(ui, texts.send, is_ready).clicked();
            }
        });
        send && is_ready
    }

    fn history(&mut self, ui: &mut Ui, shared: &AiShared<'_>) {
        let (texts, palette) = (shared.strings.ai(), shared.palette);
        let area = ScrollArea::vertical().auto_shrink(false);
        area.stick_to_bottom(true).show(ui, |ui| {
            if self.messages.is_empty() {
                ui.add_space(4.0);
                ui.add(Label::new(RichText::new(texts.intro).weak()).wrap());
                ui.add_space(4.0);
                for example in [texts.example_login, texts.example_menu, texts.example_links] {
                    let size = vec2(ui.available_width(), 32.0);
                    if ui.add(Button::new(example).wrap().min_size(size)).clicked() {
                        self.input = example.to_owned();
                    }
                }
            }
            for (from, text) in &self.messages {
                let (fill, color) = match from {
                    From::User => (palette.select, palette.on_select),
                    From::Assistant => (palette.card, palette.text),
                    From::Tool => (Color32::TRANSPARENT, palette.muted),
                    From::Problem => (palette.card, palette.error),
                };
                let mut text = RichText::new(text).color(color);
                if *from == From::User {
                    text = text.family(fonts::strong());
                }
                let margin = if *from == From::Tool { 2 } else { 10 };
                let bubble = Frame::new().fill(fill).corner_radius(RADIUS + 3);
                bubble.inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(Label::new(text).wrap().selectable(true));
                });
            }
        });
    }

    fn send(
        &mut self,
        shared: &AiShared<'_>,
        start: impl FnOnce(Provider) -> Result<Chat, String>,
    ) {
        let (strings, prompt) = (shared.strings, self.input.trim().to_owned());
        let provider = shared.settings.current();
        if self
            .provider
            .as_ref()
            .is_some_and(|known| *known != provider)
        {
            // Another AI cannot continue, but it sees the project.
            self.chat = None;
            self.provider = None;
            if !self.messages.is_empty() {
                let text = strings.ai().switched.replace("{name}", &provider.name);
                self.messages.push((From::Tool, text));
            }
        }
        let known = self.chat.take().map_or_else(|| start(provider.clone()), Ok);
        let result = known.and_then(|chat| chat.send(&prompt).map(|()| chat));
        match result {
            Ok(chat) => {
                self.chat = Some(chat);
                self.provider = Some(provider);
                self.messages.push((From::User, prompt));
                self.input.clear();
                self.is_busy = true;
            }
            Err(error) => {
                self.provider = None;
                self.messages
                    .push((From::Problem, strings.ai_error(&error)));
            }
        }
    }
}
