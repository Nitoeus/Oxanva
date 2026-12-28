//! Finds words in the texts of the project and replaces them.

use eframe::egui::{Align2, Area, Context, Id, Key, RichText, TextEdit, Ui, vec2};

use crate::editor::{Command, Editor};
use crate::i18n::Strings;
use crate::ops::find::{Search, replace};

use super::controls::{chip, primary_button};
use super::icons::Icon;
use super::theme::{BAR_HEIGHT, GAP, Palette};
use super::widgets::{ICON_BUTTON, dialog_frame, icon_button};

const WIDTH: f32 = 380.0;

#[derive(Default)]
pub struct FindPanel {
    query: String,
    replacement: String,
    match_case: bool,
    search: Search,
    /// The field for the words gets the keyboard.
    wants_focus: bool,
}

impl FindPanel {
    pub fn focus(&mut self) {
        self.wants_focus = true;
    }

    /// Returns `false` once the panel was closed.
    pub fn show(
        &mut self,
        ctx: &Context,
        editor: &mut Editor,
        commands: &mut Vec<Command>,
        strings: &Strings,
    ) -> bool {
        let mut is_open = true;
        Area::new(Id::unique("find"))
            .anchor(Align2::CENTER_TOP, vec2(0.0, BAR_HEIGHT + GAP + 12.0))
            .show(ctx, |ui| {
                dialog_frame(ctx).inner_margin(14).show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                    is_open = self.contents(ui, editor, commands, strings);
                });
            });
        is_open
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        editor: &mut Editor,
        commands: &mut Vec<Command>,
        strings: &Strings,
    ) -> bool {
        let palette = Palette::of(ui.ctx());
        let found = self
            .search
            .find(editor.document(), &self.query, self.match_case);
        let found = found.to_vec();
        let current = editor.single().map(|node| node.id);
        let place = found.iter().position(|id| Some(*id) == current);
        let mut is_closed = ui.input(|input| input.key_pressed(Key::Escape));
        let mut goes_on = false;

        ui.horizontal(|ui| {
            let buttons = 2.0 * (ICON_BUTTON + ui.spacing().item_spacing.x) + 52.0;
            let field = TextEdit::singleline(&mut self.query)
                .hint_text(strings.find)
                .desired_width(ui.available_width() - buttons - 6.0);
            let response = ui.add(field);
            if std::mem::take(&mut self.wants_focus) {
                response.request_focus();
            }
            if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                goes_on = true;
                self.wants_focus = true;
            }
            let count = match place {
                Some(place) => format!("{} / {}", place + 1, found.len()),
                None => found.len().to_string(),
            };
            ui.add_sized(
                vec2(46.0, ICON_BUTTON),
                eframe::egui::Label::new(RichText::new(count).weak()).truncate(),
            );
            let has_any = !found.is_empty();
            let next = strings.find_next;
            goes_on |=
                icon_button(ui, &palette, Icon::ChevronRight, next, false, has_any).clicked();
            is_closed |=
                icon_button(ui, &palette, Icon::Close, strings.close, false, true).clicked();
        });
        ui.horizontal(|ui| {
            let field = TextEdit::singleline(&mut self.replacement)
                .hint_text(strings.replace_with)
                .desired_width(ui.available_width() - 6.0);
            ui.add(field);
        });
        ui.horizontal(|ui| {
            if chip(ui, self.match_case, strings.match_case).clicked() {
                self.match_case ^= true;
            }
            let here = place.map(|place| found[place]);
            let one = eframe::egui::Button::new(strings.replace);
            if ui.add_enabled(here.is_some(), one).clicked()
                && let Some(id) = here
            {
                self.replace(editor, &[id]);
                goes_on = true;
            }
            if primary_button(ui, strings.replace_all, !found.is_empty()).clicked() {
                self.replace(editor, &found);
            }
        });

        if goes_on && !found.is_empty() {
            let next = place.map_or(0, |place| (place + 1) % found.len());
            editor.select(vec![found[next]]);
            commands.push(Command::ZoomSelection);
        }
        !is_closed
    }

    fn replace(&self, editor: &mut Editor, ids: &[crate::model::Id]) {
        editor.edit(|document| {
            replace(
                document,
                ids,
                &self.query,
                &self.replacement,
                self.match_case,
            )
        });
    }
}
