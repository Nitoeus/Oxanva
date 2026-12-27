//! Typing directly on the canvas.

mod layout;

use std::ops::Range;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Align, Align2, Color32, Frame, InputState, Key, Margin, Modifiers, Popup, Rect, Response,
    Stroke, StrokeKind, TextBuffer, TextEdit, Ui, vec2,
};

use crate::editor::{Command, Editor};
use crate::model::{Id, LetterLook, Letters, Node, NodeKind, TextAlign, TextContent};
use crate::text;

use super::{Canvas, Mode, Projection, Stage};

pub struct TextEditing {
    node: Id,
    text: String,
    /// The text after the last letter was typed.
    typed: Option<TextContent>,
    /// The keyboard went to the editor once.
    has_started: bool,
    has_focus: bool,
}

impl TextEditing {
    pub fn new(node: Id, text: String) -> Self {
        Self {
            node,
            text,
            typed: None,
            has_started: false,
            has_focus: false,
        }
    }

    pub fn node(&self) -> Id {
        self.node
    }
}

impl Canvas {
    pub(super) fn finish_text(&mut self, editor: &mut Editor) {
        let Some(edit) = self.text_edit.take() else {
            return;
        };
        editor.stop_merging();
        editor.set_letters(None);
        if edit.text.trim().is_empty() {
            editor.edit(|document| document.remove(edit.node));
        }
    }

    /// Ends typing before something else needs the keyboard.
    pub fn leave_text(&mut self, editor: &mut Editor) {
        self.finish_text(editor);
    }

    pub(super) fn show_text_editor(
        &mut self,
        ui: &mut Ui,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        let Some(edit) = &mut self.text_edit else {
            return;
        };
        let document = stage.editor.document();
        let (Some(node), Some(bounds)) = (
            document.node(edit.node).cloned(),
            document.canvas_bounds(edit.node),
        ) else {
            self.leave_page(stage.editor);
            return;
        };
        let NodeKind::Text(content) = &node.kind else {
            self.leave_page(stage.editor);
            return;
        };
        let is_selected = stage.editor.single().is_some_and(|n| n.id == node.id);
        if edit.has_started && (!is_selected || stage.mode == Mode::Prototype) {
            self.finish_text(stage.editor);
            return;
        }
        // The panels and undo change the text too.
        edit.text.clone_from(&content.text);
        let typed = edit.typed.get_or_insert_with(|| content.clone());
        if edit.has_focus {
            style_keys(ui, stage.editor, content);
            // The editor's own undo knows letters, but not their looks.
            if typed != content && ui.input_mut(consume_undo) {
                stage.editor.run(Command::Undo);
            }
        }

        let zoom = projection.zoom;
        let color = match node.shown_fills().last().map(|fill| fill.main_color()) {
            Some(color) => {
                let [r, g, b, _] = color.0;
                Color32::from_rgb(r, g, b)
            }
            None => stage.palette.text,
        };
        let align = match content.align {
            TextAlign::Left | TextAlign::Justify => Align::LEFT,
            TextAlign::Center => Align::Center,
            TextAlign::Right => Align::RIGHT,
        };
        let rect = place(&node, content, bounds.center(), projection);
        let marked = stage.editor.letters().filter(|_| !edit.has_focus);
        let look = layout::Look {
            zoom,
            color,
            align,
            wrap: if content.auto_size {
                f32::INFINITY
            } else {
                rect.width()
            },
            marked: marked.map(|letters| (letters, stage.palette.accent.gamma_multiply(0.35))),
        };
        let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, _: f32| {
            // What was just typed is not in the project yet.
            let mut shown = content.clone();
            shown.set_text(buffer.as_str());
            layout::galley(ui, &shown, &look)
        };
        ui.painter().rect_stroke(
            rect.expand(2.0),
            2.0,
            Stroke::new(1.0, stage.palette.accent),
            StrokeKind::Outside,
        );
        let widget = TextEdit::multiline(&mut edit.text)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .align(Align2([align, Align::TOP]))
            .desired_rows(1)
            .desired_width(rect.width())
            .layouter(&mut layouter);
        let response = ui.put(rect, widget);
        edit.keep_focus(ui, &response, stage.editor.letters());
        let is_done = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
        if response.changed() {
            let (id, text) = (edit.node, edit.text.clone());
            // Typing right after creating the text joins that step.
            stage.editor.edit_merged(id, |document| {
                if let Some(node) = document.node_mut(id)
                    && let NodeKind::Text(content) = &mut node.kind
                {
                    if let Some(name) = layer_name(&text, &node.name, &content.text) {
                        node.name = name;
                    }
                    content.set_text(&text);
                }
            });
            edit.typed = None;
        }
        if edit.has_focus {
            let letters = selected_letters(ui, &response, &edit.text);
            stage.editor.set_letters(letters);
        }
        if is_done {
            self.finish_text(stage.editor);
        }
    }
}

impl TextEditing {
    /// Buttons and fields in the panels take the keyboard only for a moment,
    /// so that they can change the selected letters.
    fn keep_focus(&mut self, ui: &Ui, response: &Response, letters: Option<Range<usize>>) {
        let is_free = ui.memory(|memory| memory.focused().is_none())
            && !Popup::is_any_open(ui.ctx())
            && !ui.input(|i| i.pointer.any_down() || i.key_pressed(Key::Escape));
        if !self.has_started || is_free {
            response.request_focus();
            self.has_started = true;
            // The editor forgets its selection together with the keyboard.
            if let Some(letters) = letters {
                select_letters(ui, response, &self.text, &letters);
            }
        }
        self.has_focus = response.has_focus();
    }
}

/// Where the editor goes on the screen.
fn place(node: &Node, content: &TextContent, center: [f32; 2], projection: &Projection) -> Rect {
    let zoom = projection.zoom;
    // Rotated text is typed upright around the same center.
    let mut size = vec2(node.bounds.width, node.bounds.height) * zoom;
    if content.auto_size {
        // Leave room for the next letter.
        size.x += content.largest_size() * zoom * 2.0;
    }
    let rect = Rect::from_center_size(projection.to_screen(center), size);
    if !content.auto_size {
        let free = node.bounds.height - text::shape(content, node.bounds.width).size[1];
        return rect.translate(vec2(0.0, free * content.vertical.share() * zoom));
    }
    if content.align == TextAlign::Left {
        let left = [center[0] - node.bounds.width / 2.0, center[1]];
        let left = projection.to_screen(left).x;
        return rect.translate(vec2(left - rect.left(), 0.0));
    }
    rect
}

fn select_letters(ui: &Ui, response: &Response, text: &str, letters: &Range<usize>) {
    let Some(mut state) = TextEditState::load(ui.ctx(), response.id) else {
        return;
    };
    let cursor = |byte: usize| {
        let before = text.char_indices().take_while(|(at, _)| *at < byte);
        CCursor::new(before.count())
    };
    let range = CCursorRange::two(cursor(letters.start), cursor(letters.end));
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), response.id);
}

/// The selected part of the text in bytes, if there is one.
fn selected_letters(ui: &Ui, response: &Response, text: &str) -> Option<Range<usize>> {
    let state = TextEditState::load(ui.ctx(), response.id)?;
    let range = state.cursor.char_range()?.as_sorted_char_range();
    let byte = |index: usize| {
        let letter = text.char_indices().nth(index);
        letter.map_or(text.len(), |(byte, _)| byte)
    };
    let range = byte(range.start.0)..byte(range.end.0);
    (!range.is_empty()).then_some(range)
}

/// Ctrl + Z, but not together with Shift, which means redo.
fn consume_undo(input: &mut InputState) -> bool {
    !input.modifiers.shift && input.consume_key(Modifiers::COMMAND, Key::Z)
}

/// Ctrl + B, I and U for the selected letters or the whole text.
fn style_keys(ui: &Ui, editor: &mut Editor, content: &TextContent) {
    type Change = fn(&Letters<'_>) -> LetterLook;
    let keys: [(Key, Change); 3] = [
        (Key::B, |now| LetterLook {
            font_weight: Some(if now.font_weight >= 600 { 400 } else { 700 }),
            ..LetterLook::default()
        }),
        (Key::I, |now| LetterLook {
            italic: Some(!now.italic),
            ..LetterLook::default()
        }),
        (Key::U, |now| LetterLook {
            underline: Some(!now.underline),
            ..LetterLook::default()
        }),
    ];
    for (key, change) in keys {
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
            let start = editor.letters().map(|letters| letters.start);
            let now = start.map_or(content.letters(None), |start| content.letters_at(start));
            editor.restyle_letters(&change(&now));
        }
    }
}
/// Text layers are named after their text until someone renames them.
fn layer_name(text: &str, name: &str, old_text: &str) -> Option<String> {
    let short = |text: &str| -> String {
        let line = text.lines().next().unwrap_or_default();
        line.trim().chars().take(24).collect()
    };
    let is_automatic = name == "Text" || name == short(old_text);
    let new = short(text);
    (is_automatic && !new.is_empty()).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_named_after_their_text() {
        assert_eq!(layer_name("Play now", "Text", ""), Some("Play now".into()));
        assert_eq!(layer_name("Playe", "Play", "Play"), Some("Playe".into()));
        assert_eq!(layer_name("Playe", "Start button", "Play"), None);
        assert_eq!(layer_name("", "Play", "Play"), None);
    }
}
