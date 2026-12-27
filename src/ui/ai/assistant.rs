//! The AI that answers in the chat.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use eframe::egui::{Label, RichText, ScrollArea, Spinner, Ui};

use crate::ai::chat::{Protocol, Provider, list_models};
use crate::ui::controls::primary_button;
use crate::ui::menu;

use super::{Access, AiShared, block, field, heading, hint, picker, wide_button};

enum Models {
    Loading(Receiver<Result<Vec<String>, String>>),
    Ready(Vec<String>),
    Failed(String),
}

#[derive(Default)]
pub struct Assistant {
    form: Option<Provider>,
    /// Models of the service with this id.
    models: Option<(String, Models)>,
    access: Access,
}

impl Assistant {
    pub fn show(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        // The form needs the whole space, or its fields would be out of sight.
        if self.form.is_some() {
            self.custom(ui, shared);
            return;
        }
        let texts = shared.strings.ai();
        block(ui, |ui| {
            let width = ui.available_width();
            picker(ui, shared, width);
            let provider = shared.settings.current();
            if provider.protocol == Protocol::Claude {
                ui.weak(&provider.model);
            } else {
                self.model(ui, shared, &provider);
            }
            let sent = if provider.is_local() {
                texts.sent_local
            } else {
                texts.sent
            };
            hint(ui, &sent.replace("{host}", &provider.host()));
            if provider.is_custom() && ui.button(texts.remove_provider).clicked() {
                shared.settings.remove_current();
            }
        });
        let provider = shared.settings.current();
        if !provider.key_name.is_empty() {
            block(ui, |ui| self.key(ui, shared, &provider));
        }
        self.custom(ui, shared);
    }

    fn model(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>, provider: &Provider) {
        let (strings, texts) = (shared.strings, shared.strings.ai());
        let mut model = provider.model.clone();
        if field(ui, texts.model, &mut model, texts.model_hint).changed() {
            shared.settings.set_model(&model);
        }
        self.receive_models(provider);
        let mut wants_list = false;
        match &self.models {
            None => wants_list = wide_button(ui, texts.show_models).clicked(),
            Some((_, Models::Loading(_))) => {
                ui.add(Spinner::new().size(16.0));
            }
            Some((_, Models::Failed(error))) => {
                let text = RichText::new(strings.ai_error(error)).color(shared.palette.error);
                ui.add(Label::new(text).wrap());
                wants_list = wide_button(ui, texts.show_models).clicked();
            }
            Some((_, Models::Ready(list))) => {
                let area = ScrollArea::vertical().id_salt("models").max_height(130.0);
                area.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for name in list {
                        if menu::option(ui, *name == provider.model, name).clicked() {
                            shared.settings.set_model(name);
                        }
                    }
                });
            }
        }
        if wants_list {
            self.load_models(ui, provider);
        }
    }

    fn receive_models(&mut self, provider: &Provider) {
        self.models.take_if(|(id, _)| *id != provider.id);
        let Some((_, state)) = &mut self.models else {
            return;
        };
        if let Models::Loading(receiver) = state {
            match receiver.try_recv() {
                Ok(Ok(list)) => *state = Models::Ready(list),
                Ok(Err(error)) => *state = Models::Failed(error),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    *state = Models::Failed("the AI lists no models".into());
                }
            }
        }
    }

    fn load_models(&mut self, ui: &Ui, provider: &Provider) {
        let (sender, receiver) = channel();
        let (ctx, copy) = (ui.ctx().clone(), provider.clone());
        thread::spawn(move || {
            if sender.send(list_models(&copy)).is_err() {
                log::info!("nobody waits for the models any more");
            }
            ctx.request_repaint();
        });
        self.models = Some((provider.id.clone(), Models::Loading(receiver)));
    }

    fn key(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>, provider: &Provider) {
        let texts = shared.strings.ai();
        heading(ui, texts.key);
        if self.access.check(provider) {
            ui.label(RichText::new(texts.key_found).color(shared.palette.guide));
        } else {
            let text = texts.key_missing.replace("{key}", &provider.key_name);
            ui.add(Label::new(text).wrap());
        }
        hint(ui, texts.key_hint);
        if wide_button(ui, texts.open_keys).clicked() {
            shared.edit_key(provider);
        }
    }

    /// Services that are not in the list.
    fn custom(&mut self, ui: &mut Ui, shared: &mut AiShared<'_>) {
        let (strings, texts) = (shared.strings, shared.strings.ai());
        let Some(form) = &mut self.form else {
            if wide_button(ui, texts.add_provider).clicked() {
                self.form = Some(Provider::default());
            }
            return;
        };
        let (mut is_added, mut is_cancelled) = (false, false);
        block(ui, |ui| {
            heading(ui, texts.add_provider);
            hint(ui, texts.add_provider_hint);
            field(ui, texts.name, &mut form.name, "");
            let address = "https://example.com/v1";
            field(ui, texts.address, &mut form.base_url, address);
            field(ui, texts.model, &mut form.model, texts.model_hint);
            field(ui, texts.key_name, &mut form.key_name, texts.key_name_hint);
            ui.horizontal(|ui| {
                is_added = primary_button(ui, texts.add, true).clicked();
                is_cancelled = ui.button(strings.cancel).clicked();
            });
        });
        if is_added {
            let result = shared.settings.add(form);
            is_cancelled = shared.check(result).is_some();
        }
        if is_cancelled {
            self.form = None;
        }
    }
}
