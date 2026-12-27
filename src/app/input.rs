//! Keyboard, clipboard and dropped files.

use eframe::egui::{Context, Event, Key, Popup};
use image::ImageEncoder;
use image::codecs::png::PngEncoder;

use crate::editor::Command;
use crate::io::project::EXTENSION;
use crate::io::svg;
use crate::model::{Bounds, NodeKind};
use crate::ui::shortcuts::{self, ClipboardRequest};

use super::App;

impl App {
    pub(super) fn handle_input(&mut self, ctx: &Context, commands: &mut Vec<Command>) {
        let is_dialog_open = self.start_dialog.is_some()
            || self.export_dialog.is_some()
            || self.recovery.is_some()
            || self.help.is_some()
            || self.ai_dialog.is_some();
        if is_dialog_open {
            return;
        }
        if let Some(command) = shortcuts::global(ctx) {
            commands.push(command);
            return;
        }
        let is_typing = self.canvas.is_typing() || ctx.text_edit_focused();
        if is_typing || Popup::is_any_open(ctx) {
            return;
        }
        if self.canvas_keys(ctx) || self.canvas.is_dragging() {
            return;
        }
        if let Some(request) = shortcuts::clipboard(ctx) {
            self.handle_clipboard(ctx, request, commands);
        } else if let Some(command) = shortcuts::command(ctx) {
            commands.push(command);
        } else if let Some(tool) = shortcuts::tool(ctx) {
            self.canvas.set_tool(tool, &mut self.editor);
        }
    }

    /// Keys for the tool in use and Escape. Returns whether one was used.
    fn canvas_keys(&mut self, ctx: &Context) -> bool {
        let pressed: Vec<Key> = ctx.input(|input| {
            let key = |event: &Event| match event {
                Event::Key {
                    key, pressed: true, ..
                } => Some(*key),
                _ => None,
            };
            input.events.iter().filter_map(key).collect()
        });
        let mut is_used = false;
        for key in pressed {
            if self.canvas.handle_key(key, &mut self.editor) {
                is_used = true;
            } else if key == Key::Escape {
                is_used = true;
                if !self.editor.selection().is_empty() {
                    self.editor.deselect();
                } else if self.editor.component().is_some() {
                    self.editor.open_component(None);
                }
            }
        }
        is_used
    }

    fn handle_clipboard(
        &mut self,
        ctx: &Context,
        request: ClipboardRequest,
        commands: &mut Vec<Command>,
    ) {
        match request {
            ClipboardRequest::Cut => commands.push(Command::Cut),
            ClipboardRequest::Copy => commands.push(Command::Copy),
            ClipboardRequest::Paste(text) if text == self.copied_text => {
                commands.push(Command::Paste);
            }
            ClipboardRequest::Paste(text) => {
                let Some(board) = self.editor.board() else {
                    self.notify(ctx, self.strings().needs_artboard, true);
                    return;
                };
                let [x, y] = board.bounds.center();
                if svg::is_svg(&text) {
                    match self.place_svg(ctx, "SVG", &text, None) {
                        Ok(()) => return,
                        // Code that is not a whole file is pasted as text.
                        Err(error) => log::warn!("cannot read the pasted SVG: {error}"),
                    }
                }
                let text = text.replace("\r\n", "\n");
                self.editor
                    .add_text(&text, Bounds::new(x.round(), y.round(), 0.0, 0.0));
            }
            ClipboardRequest::PasteImage(picture) => {
                let [width, height] = picture.resolution().map(|side| side as u32);
                let pixels: Vec<u8> = picture
                    .pixels()
                    .iter()
                    .flat_map(|color| color.to_srgba_unmultiplied())
                    .collect();
                let mut data = Vec::new();
                let format = image::ExtendedColorType::Rgba8;
                let result = PngEncoder::new(&mut data).write_image(&pixels, width, height, format);
                match result {
                    Ok(()) => self.place_picture(ctx, "Pasted.png", data, None),
                    Err(error) => {
                        log::error!("cannot encode the pasted picture: {error}");
                        self.notify(ctx, self.strings().image_failed, true);
                    }
                }
            }
        }
    }

    /// Leaves a readable copy on the system clipboard. Pasting the same text
    /// back brings the items instead.
    pub(super) fn remember_copy(&mut self, ctx: &Context) {
        let document = self.editor.document();
        let mut lines = Vec::new();
        for id in self.editor.selection() {
            if let Some(node) = document.node(*id) {
                lines.push(match &node.kind {
                    NodeKind::Text(content) => content.text.clone(),
                    _ => node.name.clone(),
                });
            }
        }
        // After cutting, nothing is selected anymore.
        self.copied_text = if lines.is_empty() {
            "Oxanva".to_owned()
        } else {
            lines.join("\n")
        };
        ctx.copy_text(self.copied_text.clone());
    }

    pub(super) fn handle_dropped_files(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        let point = ctx
            .input(|i| i.pointer.latest_pos())
            .and_then(|pointer| self.canvas.point_at(pointer));
        for file in files {
            let path = file.path().to_owned();
            let is_project = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION));
            if is_project {
                if self.may_discard(ctx, frame) {
                    self.load(&path, frame);
                }
                return;
            }
            self.place_file(ctx, &path, point);
        }
    }
}
