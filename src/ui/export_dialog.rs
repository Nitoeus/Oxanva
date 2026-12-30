//! Choosing what to export and in which formats.

use eframe::egui::{Align, Context, Id as UiId, Layout, Modal, RichText, Ui, vec2};

use crate::editor::Editor;
use crate::i18n::Strings;
use crate::io::export::{Content, Format, Target};

use super::controls::{chip, primary_button, switch_row};
use super::menu::option;
use super::motion::unfold;
use super::widgets::{dialog_frame, dialog_title};

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Selection,
    Board,
    Project,
}

pub struct ExportDialog {
    scope: Scope,
    /// Export the selection as one picture instead of one per item.
    combine: bool,
    formats: Vec<Format>,
    scales: Vec<u32>,
}

pub enum DialogResult {
    Open,
    Cancelled,
    Confirmed {
        targets: Vec<Target>,
        formats: Vec<Format>,
        scales: Vec<u32>,
    },
}

impl ExportDialog {
    pub fn new(editor: &Editor) -> Self {
        Self {
            scope: if editor.selection().is_empty() {
                Scope::Board
            } else {
                Scope::Selection
            },
            combine: false,
            formats: vec![Format::Png],
            scales: vec![1],
        }
    }

    pub fn show(&mut self, ctx: &Context, editor: &Editor, strings: &Strings) -> DialogResult {
        let mut result = DialogResult::Open;
        let modal = Modal::new(UiId::unique("export")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| {
            ui.set_width(360.0);
            if dialog_title(ui, strings.export, strings.close) {
                result = DialogResult::Cancelled;
            }
            self.scope(ui, editor, strings);
            ui.add_space(6.0);
            self.formats(ui, strings);
            ui.add_space(10.0);
            let size = vec2(ui.available_width(), 30.0);
            let layout = Layout::right_to_left(Align::Center);
            ui.allocate_ui_with_layout(size, layout, |ui| {
                let is_ready = !self.formats.is_empty()
                    && (!self.scales.is_empty() || !self.formats.contains(&Format::Png));
                if primary_button(ui, strings.choose_folder, is_ready).clicked() {
                    result = DialogResult::Confirmed {
                        targets: self.targets(editor),
                        formats: self.formats.clone(),
                        scales: self.scales.clone(),
                    };
                }
                if ui.button(strings.cancel).clicked() {
                    result = DialogResult::Cancelled;
                }
            });
        });
        if modal.should_close() && matches!(result, DialogResult::Open) {
            result = DialogResult::Cancelled;
        }
        result
    }

    fn scope(&mut self, ui: &mut Ui, editor: &Editor, strings: &Strings) {
        let count = editor.selection().len();
        let document = editor.document();
        for (scope, name, count) in [
            (Scope::Selection, strings.scope_selection, count),
            (Scope::Board, strings.scope_artboard, 1),
            (
                Scope::Project,
                strings.scope_project,
                document.artboards.len(),
            ),
        ] {
            let label = if scope == Scope::Board {
                name.to_owned()
            } else {
                format!("{name} ({count})")
            };
            ui.add_enabled_ui(count > 0, |ui| {
                if option(ui, self.scope == scope, &label).clicked() {
                    self.scope = scope;
                }
            });
        }
        let can_combine = self.scope == Scope::Selection && count > 1;
        unfold(ui, "combine", can_combine, |ui| {
            switch_row(ui, &mut self.combine, strings.combine_selection);
        });
    }

    fn formats(&mut self, ui: &mut Ui, strings: &Strings) {
        ui.label(RichText::new(strings.formats).small().weak());
        ui.horizontal_wrapped(|ui| {
            for format in Format::ALL {
                let name = match format {
                    Format::Png => "PNG",
                    Format::Svg => "SVG",
                    Format::Pdf => "PDF",
                    Format::Html => "HTML",
                    Format::Css => "CSS",
                    Format::GameJson => strings.game_json,
                };
                toggle(ui, &mut self.formats, format, name);
            }
        });
        let has_sizes = self.formats.contains(&Format::Png);
        unfold(ui, "sizes", has_sizes, |ui| {
            ui.label(RichText::new(strings.png_sizes).small().weak());
            ui.horizontal(|ui| {
                for scale in 1..=3 {
                    toggle(ui, &mut self.scales, scale, &format!("{scale}x"));
                }
            });
        });
    }

    fn targets(&self, editor: &Editor) -> Vec<Target> {
        let document = editor.document();
        match self.scope {
            Scope::Selection => {
                let ids = crate::ops::outermost(document, editor.selection());
                let name = |id| document.node(id).map_or(String::new(), |n| n.name.clone());
                if self.combine {
                    let name = ids.first().map_or(String::new(), |id| name(*id));
                    let content = Content::Nodes(ids);
                    return vec![Target { name, content }];
                }
                let target = |id| Target {
                    name: name(id),
                    content: Content::Nodes(vec![id]),
                };
                ids.into_iter().map(target).collect()
            }
            Scope::Board => {
                let board = editor.board().map(|board| Target {
                    name: board.name.clone(),
                    content: Content::Board(board.id),
                });
                board.into_iter().collect()
            }
            Scope::Project => document
                .artboards
                .iter()
                .map(|board| Target {
                    name: board.name.clone(),
                    content: Content::Board(board.id),
                })
                .collect(),
        }
    }
}

fn toggle<T: PartialEq>(ui: &mut Ui, list: &mut Vec<T>, value: T, name: &str) {
    let index = list.iter().position(|item| *item == value);
    if chip(ui, index.is_some(), name).clicked() {
        match index {
            Some(index) => {
                list.remove(index);
            }
            None => list.push(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::fixtures::rectangles;

    #[test]
    fn scopes_give_the_right_targets() {
        let mut editor = Editor::new(rectangles(&[[0.0, 0.0], [50.0, 0.0]]), None);
        let mut dialog = ExportDialog::new(&editor);
        assert_eq!(dialog.targets(&editor)[0].content, Content::Board(1));
        editor.select(vec![2, 3]);
        dialog = ExportDialog::new(&editor);
        assert_eq!(dialog.targets(&editor).len(), 2);
        dialog.combine = true;
        let targets = dialog.targets(&editor);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].content, Content::Nodes(vec![2, 3]));
        dialog.scope = Scope::Project;
        assert_eq!(dialog.targets(&editor).len(), 1);
    }
}
