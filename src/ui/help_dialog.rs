//! The version of the app, looking for updates, and all shortcuts.

use eframe::egui::{
    Align, ColorImage, Context, Id, Label, Layout, Modal, RichText, ScrollArea, TextureHandle,
    TextureOptions, Ui, vec2,
};

use crate::i18n::Strings;
use crate::update::{CURRENT, REPOSITORY, State, Updater, open_page};

use super::fonts;
use super::shortcuts;
use super::widgets::{dialog_frame, dialog_title};

pub enum HelpDialog {
    About(Option<TextureHandle>),
    Shortcuts,
}

impl HelpDialog {
    pub fn about(ctx: &Context) -> Self {
        let picture = image::load_from_memory(include_bytes!("../../assets/logo.png"));
        match picture {
            Ok(picture) => {
                // The logo is shown small, and large pictures shrink badly.
                let side = 128;
                let small = picture.thumbnail(side, side).to_rgba8();
                let size = [small.width() as usize, small.height() as usize];
                let picture = ColorImage::from_rgba_unmultiplied(size, small.as_raw());
                Self::About(Some(ctx.load_texture(
                    "logo",
                    picture,
                    TextureOptions::LINEAR,
                )))
            }
            Err(error) => {
                log::error!("cannot read the logo: {error}");
                Self::About(None)
            }
        }
    }

    /// Returns `false` once the dialog was closed.
    pub fn show(&self, ctx: &Context, updater: &Updater, strings: &Strings) -> bool {
        let mut is_closed = false;
        let modal = Modal::new(Id::unique("help")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| match self {
            Self::About(logo) => {
                ui.set_width(320.0);
                is_closed = dialog_title(ui, strings.about, strings.close);
                about(ui, logo.as_ref(), updater, strings);
            }
            Self::Shortcuts => {
                let window = ui.ctx().content_rect();
                ui.set_width((window.width() - 90.0).clamp(280.0, 380.0));
                is_closed = dialog_title(ui, strings.shortcuts, strings.close);
                let height = (window.height() - 180.0).clamp(120.0, 560.0);
                let area = ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(height);
                area.show(ui, |ui| list(ui, strings));
            }
        });
        !is_closed && !modal.should_close()
    }
}

fn about(ui: &mut Ui, logo: Option<&TextureHandle>, updater: &Updater, strings: &Strings) {
    let state = updater.state();
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if let Some(logo) = logo {
            ui.image((logo.id(), vec2(64.0, 64.0)));
        }
        let name = RichText::new(format!("Oxanva {CURRENT}"));
        ui.label(name.family(fonts::strong()).size(18.0));
        ui.add(Label::new(RichText::new(strings.about_text).weak()).wrap());
        ui.weak("GNU GPL v3.0 · © 2026 Nitoeus");
        ui.add_space(8.0);
        let news = match state {
            State::Unknown => String::new(),
            State::Checking => strings.update_checking.to_owned(),
            State::CheckFailed => strings.update_no_connection.to_owned(),
            State::Latest => strings.update_latest.to_owned(),
            State::Available(version)
            | State::Postponed(version)
            | State::Failed(version, _)
            | State::Downloading { version, .. }
            | State::Ready(version, _) => {
                format!("Oxanva {version} {}", strings.update_available)
            }
        };
        ui.label(news);
        let check = eframe::egui::Button::new(strings.update_check);
        if ui.add_enabled(!state.is_busy(), check).clicked() {
            updater.check();
        }
        if ui.button(strings.project_page).clicked() {
            open_page(REPOSITORY);
        }
    });
}

fn list(ui: &mut Ui, strings: &Strings) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let rows = shortcuts::list(ui.ctx(), strings);
    for (name, keys) in rows {
        ui.horizontal(|ui| {
            ui.label(name);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                ui.weak(keys);
            });
        });
    }
}
