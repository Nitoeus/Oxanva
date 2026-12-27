//! The look of letters that differ from the rest of their text.

use std::ops::Range;

use eframe::egui::{Label, Ui, vec2};

use crate::editor::restyle;
use crate::model::{Color, LetterLook, Letters, Node, TextContent};
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::drop_down;
use crate::ui::icons::Icon;
use crate::ui::menu::option;
use crate::ui::widgets::{FIELD, ICON_BUTTON, Number, icon_button};

use super::super::{apply, number, set};
use super::content_of;

/// What the fields for the look of a text show and change.
pub struct Target<'a> {
    /// The selected letters, or `None` for the whole text.
    letters: Option<Range<usize>>,
    pub now: Letters<'a>,
}

impl<'a> Target<'a> {
    pub fn new(shared: &Shared<'_>, content: &'a TextContent) -> Self {
        let letters = shared.editor.letters();
        let now = match &letters {
            Some(letters) => content.letters_at(letters.start),
            None => content.letters(None),
        };
        Self { letters, now }
    }

    fn change(&self, node: &mut Node, patch: &LetterLook) {
        if let Some(content) = content_of(node) {
            restyle(content, self.letters.clone(), patch);
        }
    }

    /// Changes the look at once, for buttons and drop-downs.
    pub fn set(&self, shared: &mut Shared<'_>, patch: &LetterLook) {
        set(shared, |node| self.change(node, patch));
    }

    pub fn number(
        &self,
        ui: &mut Ui,
        shared: &mut Shared<'_>,
        field: Number<'_>,
        width: f32,
        value: f32,
        patch: impl Fn(f32) -> LetterLook,
    ) {
        number(ui, shared, field, width, value, |node, value| {
            self.change(node, &patch(value));
        });
    }

    /// The color of the selected letters and a way back to a plain text.
    pub fn show(&self, ui: &mut Ui, shared: &mut Shared<'_>, content: &TextContent) {
        let strings = shared.strings;
        if self.letters.is_none() {
            if !content.spans.is_empty() && ui.button(strings.reset_all_letters).clicked() {
                self.reset(shared);
            }
            return;
        }
        ui.horizontal(|ui| {
            let fill = shared.editor.single().and_then(|node| {
                let fill = node.shown_fills().last()?;
                Some(fill.main_color())
            });
            let mut color = self.now.color.or(fill).unwrap_or(Color::BLACK);
            let response = color_button(ui, strings, &mut color);
            let patch = LetterLook {
                color: Some(color),
                ..LetterLook::default()
            };
            apply(shared, &response, "letters", |node| {
                self.change(node, &patch);
            });
            let width = ui.available_width() - ICON_BUTTON - ui.spacing().item_spacing.x;
            self.palette(ui, shared, width, color);
            let name = strings.reset_letters;
            if icon_button(ui, &shared.palette, Icon::Close, name, false, true).clicked() {
                self.reset(shared);
            }
        });
    }

    /// Lets the letters follow a color of the palette.
    fn palette(&self, ui: &mut Ui, shared: &mut Shared<'_>, width: f32, color: Color) {
        let strings = shared.strings;
        let document = shared.editor.document().clone();
        if document.colors.is_empty() {
            let label = Label::new(strings.selected_letters).truncate();
            ui.add_sized(vec2(width, FIELD), label);
            return;
        }
        let link = self.now.color_style;
        let linked = document.colors.iter().find(|c| Some(c.id) == link);
        let label = linked.map_or(strings.selected_letters, |named| &named.name);
        drop_down("letters-palette", width, label).show_ui(ui, |ui| {
            if option(ui, linked.is_none(), strings.no_style).clicked() {
                shared.editor.set_color(color, None);
            }
            for named in &document.colors {
                if option(ui, Some(named.id) == link, &named.name).clicked() {
                    shared.editor.set_color(named.color, Some(named.id));
                }
            }
        });
    }

    fn reset(&self, shared: &mut Shared<'_>) {
        set(shared, |node| {
            if let Some(content) = content_of(node) {
                content.clear_looks(self.letters.clone());
            }
        });
    }
}
