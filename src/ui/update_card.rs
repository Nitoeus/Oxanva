//! Tells about a new version in the corner of the window.

use eframe::egui::{Align2, Area, Context, Id, Label, Rect, RichText, Sense, Ui, Vec2, vec2};

use crate::i18n::Strings;
use crate::update::{CURRENT, Problem, State, Updater, Version, open_page};

use super::controls::primary_button;
use super::fonts;
use super::theme::Palette;
use super::widgets::dialog_frame;

const WIDTH: f32 = 300.0;

/// Shows the card while there is something to say.
pub fn show(ctx: &Context, updater: &Updater, strings: &Strings) {
    let state = updater.state();
    let is_worth_showing = matches!(
        state,
        State::Available(_) | State::Downloading { .. } | State::Failed(..)
    );
    if !is_worth_showing {
        return;
    }
    Area::new(Id::unique("update"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -40.0))
        .show(ctx, |ui| {
            dialog_frame(ctx).inner_margin(16).show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 6.0;
                contents(ui, updater, state, strings);
            });
        });
}

fn contents(ui: &mut Ui, updater: &Updater, state: State, strings: &Strings) {
    let title = |ui: &mut Ui, text: String| {
        let text = RichText::new(text).family(fonts::strong());
        ui.add(Label::new(text).wrap());
    };
    match state {
        State::Available(version) => {
            title(ui, format!("Oxanva {version} {}", strings.update_available));
            ui.weak(format!("{} {CURRENT}", strings.your_version));
            let action = if updater.can_install {
                strings.update_now
            } else {
                strings.open_download_page
            };
            buttons(ui, updater, version, strings, action);
        }
        State::Failed(version, problem) => {
            title(ui, strings.update_failed.to_owned());
            let reason = match problem {
                Problem::Network => strings.update_no_connection,
                Problem::Checksum => strings.update_bad_file,
                Problem::File => strings.update_no_file,
            };
            ui.add(Label::new(RichText::new(reason).weak()).wrap());
            buttons(ui, updater, version, strings, strings.try_again);
        }
        State::Downloading { version, share } => {
            title(ui, format!("Oxanva {version}: {:.0}%", share * 100.0));
            progress(ui, share);
            ui.add(Label::new(RichText::new(strings.update_closes).weak()).wrap());
        }
        _ => {}
    }
}

fn buttons(ui: &mut Ui, updater: &Updater, version: Version, strings: &Strings, action: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if primary_button(ui, action, true).clicked() {
            if updater.can_install {
                updater.download(version);
            } else {
                open_page(&version.page());
                updater.set(State::Postponed(version));
            }
        }
        if updater.can_install && ui.button(strings.whats_new).clicked() {
            open_page(&version.page());
        }
        if ui.button(strings.later).clicked() {
            updater.set(State::Postponed(version));
        }
    });
}

fn progress(ui: &mut Ui, share: f32) {
    let palette = Palette::of(ui.ctx());
    let size = vec2(ui.available_width(), 6.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let done = Rect::from_min_size(rect.min, Vec2::new(rect.width() * share, rect.height()));
    ui.painter().rect_filled(rect, 3.0, palette.control);
    ui.painter().rect_filled(done, 3.0, palette.accent);
}
