//! Offers unsaved work after a crash.

use eframe::egui::{
    Align, Context, Id, Label, Layout, Modal, RichText, ScrollArea, Sense, Ui, Vec2, vec2,
};

use crate::i18n::Strings;
use crate::io::recovery::Leftover;

use super::controls::primary_button;
use super::fonts;
use super::icons::Icon;
use super::theme::Palette;
use super::widgets::{dialog_frame, dialog_title};

const ROW: f32 = 44.0;

pub struct RecoveryDialog {
    found: Vec<Leftover>,
    /// The entry whose removal has to be confirmed.
    confirming: Option<usize>,
}

pub enum Answer {
    None,
    Later,
    Restore(Leftover),
}

enum Action {
    Restore(usize),
    Remove(usize),
}

impl RecoveryDialog {
    pub fn new(found: Vec<Leftover>) -> Self {
        Self {
            found,
            confirming: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, strings: &Strings) -> Answer {
        let mut is_closed = false;
        let mut action = None;
        let modal = Modal::new(Id::unique("recovery")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| {
            let window = ui.ctx().content_rect();
            ui.set_width((window.width() - 90.0).clamp(280.0, 480.0));
            is_closed = dialog_title(ui, strings.recovery_title, strings.close);
            ui.add(Label::new(RichText::new(strings.recovery_text).weak()).wrap());
            ui.add_space(8.0);
            let height = (window.height() - 220.0).max(120.0);
            ScrollArea::vertical().max_height(height).show(ui, |ui| {
                for index in 0..self.found.len() {
                    action = self.row(ui, strings, index).or(action.take());
                }
            });
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                is_closed |= ui.button(strings.later).clicked();
            });
        });
        match action {
            Some(Action::Restore(index)) => return Answer::Restore(self.found.remove(index)),
            Some(Action::Remove(index)) if self.confirming == Some(index) => {
                self.confirming = None;
                self.found.remove(index).slot.clear();
            }
            Some(Action::Remove(index)) => self.confirming = Some(index),
            None => {}
        }
        if is_closed || modal.should_close() || self.found.is_empty() {
            return Answer::Later;
        }
        Answer::None
    }

    fn row(&self, ui: &mut Ui, strings: &Strings, index: usize) -> Option<Action> {
        let leftover = &self.found[index];
        let mut action = None;
        let layout = Layout::right_to_left(Align::Center);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), ROW), layout, |ui| {
            if primary_button(ui, strings.restore, true).clicked() {
                action = Some(Action::Restore(index));
            }
            let is_sure = self.confirming == Some(index);
            let remove = if is_sure {
                RichText::new(strings.remove_for_good).color(ui.visuals().error_fg_color)
            } else {
                RichText::new(strings.remove)
            };
            if ui.button(remove).clicked() {
                action = Some(Action::Remove(index));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                let palette = Palette::of(ui.ctx());
                Icon::File.paint(ui.painter(), rect, palette.accent);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(4.0);
                    let original = leftover.original.as_ref();
                    let name = original.and_then(|path| path.file_stem());
                    let name = name.map_or(strings.untitled.into(), |name| name.to_string_lossy());
                    let name = RichText::new(name).family(fonts::strong());
                    let label = ui.add(Label::new(name).truncate());
                    if let Some(path) = original {
                        label.on_hover_text(path.display().to_string());
                    }
                    // A clock that was set back makes no sense here.
                    let age = leftover.time.elapsed().unwrap_or_default();
                    ui.add(Label::new(RichText::new(strings.ago(age)).small().weak()).truncate());
                });
            });
        });
        action
    }
}
