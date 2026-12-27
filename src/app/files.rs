//! Opening, saving and exporting.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{Context, ViewportCommand};
use eframe::wgpu::rwh::{HasDisplayHandle, HasWindowHandle};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

use crate::canvas::Canvas;
use crate::editor::{Command, Editor};
use crate::io::export::{ExportJob, Progress, Settings as ExportSettings};
use crate::io::project::{self, EXTENSION, LoadError};
use crate::io::svg;
use crate::model::Document;
use crate::ui::export_dialog::DialogResult;
use crate::ui::layers::LayersPanel;
use crate::ui::start_dialog::StartDialog;
use crate::update;

use super::App;

const PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// What can be placed as items of their own.
const PLACEABLE: [&str; 5] = ["png", "jpg", "jpeg", "webp", svg::EXTENSION];

impl App {
    pub(super) fn run_file_command(
        &mut self,
        ctx: &Context,
        command: Command,
        frame: &eframe::Frame,
    ) {
        let strings = self.strings();
        match command {
            Command::New => {
                if self.may_discard(ctx, frame) {
                    self.show_project(Editor::new(Document::new(strings.untitled), None));
                    self.start_dialog = Some(StartDialog::default());
                }
            }
            Command::Open => {
                if !self.may_discard(ctx, frame) {
                    return;
                }
                let dialog = FileDialog::new()
                    .add_filter(strings.project_file, &[EXTENSION])
                    .set_parent(frame);
                if let Some(path) = dialog.pick_file() {
                    self.load(&path, frame);
                }
            }
            Command::OpenRecent(index) => {
                let path = self.settings.recent.get(index).cloned();
                if let Some(path) = path
                    && self.may_discard(ctx, frame)
                {
                    self.load(&path, frame);
                }
            }
            Command::Save => {
                self.save(ctx, false, frame);
            }
            Command::SaveAs => {
                self.save(ctx, true, frame);
            }
            Command::PlaceImage => {
                if self.editor.board().is_none() {
                    self.notify(ctx, strings.needs_artboard, true);
                    return;
                }
                let dialog = FileDialog::new()
                    .add_filter(strings.image_file, &PLACEABLE)
                    .set_parent(frame);
                for path in dialog.pick_files().unwrap_or_default() {
                    self.place_file(ctx, &path, None);
                }
            }
            Command::FillImage(slot) => {
                let dialog = FileDialog::new()
                    .add_filter(strings.image_file, &PICTURES)
                    .set_parent(frame);
                if let Some(path) = dialog.pick_file()
                    && let Some((name, data, size)) = self.read_picture(ctx, &path)
                {
                    self.editor.fill_with_image(slot, &name, data, size);
                }
            }
            other => log::error!("nothing handles the command {other:?}"),
        }
    }

    pub(super) fn show_project(&mut self, editor: Editor) {
        self.editor = editor;
        self.drop_copy();
        self.canvas = Canvas::default();
        self.canvas.reset(&self.editor);
        self.layers = LayersPanel::default();
        self.preview = None;
        self.export_dialog = None;
        self.find = None;
        self.help = None;
        self.page = None;
        self.start_dialog = None;
    }

    pub(super) fn load(&mut self, path: &Path, parent: &(impl HasWindowHandle + HasDisplayHandle)) {
        let strings = self.strings();
        // Paths from the command line depend on the current folder.
        let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        match project::load(path) {
            Ok(document) => {
                self.show_project(Editor::new(document, Some(path.to_owned())));
                self.settings.remember(path);
            }
            Err(error) => {
                if !path.exists() {
                    self.settings.forget(path);
                }
                log::error!("cannot open {}: {error}", path.display());
                let reason = match error {
                    LoadError::Read(_) => strings.open_failed,
                    LoadError::Malformed(_) => strings.open_not_project,
                    LoadError::NewerVersion(_) => strings.open_newer,
                };
                MessageDialog::new()
                    .set_level(MessageLevel::Error)
                    .set_title(strings.error_title)
                    .set_description(format!("{reason}\n\n{}", path.display()))
                    .set_parent(parent)
                    .show();
            }
        }
    }

    /// Returns whether the project is on disk now.
    fn save(&mut self, ctx: &Context, ask_for_name: bool, frame: &eframe::Frame) -> bool {
        // Text that is still being typed belongs to the project.
        let tool = self.canvas.tool();
        self.canvas.set_tool(tool, &mut self.editor);
        let strings = self.strings();
        let known = self.editor.path().filter(|_| !ask_for_name).cloned();
        let path = known.or_else(|| {
            let mut dialog = FileDialog::new()
                .add_filter(strings.project_file, &[EXTENSION])
                .set_file_name(format!("{}.{EXTENSION}", self.project_name()))
                .set_parent(frame);
            if let Some(folder) = self.editor.path().and_then(|path| path.parent()) {
                dialog = dialog.set_directory(folder);
            }
            dialog.save_file()
        });
        let Some(path) = path else {
            return false;
        };
        match project::save(self.editor.document(), &path) {
            Ok(()) => {
                self.settings.remember(&path);
                self.editor.mark_saved(path);
                self.drop_copy();
                self.notify(ctx, strings.saved, false);
                true
            }
            Err(error) => {
                log::error!("cannot save {}: {error}", path.display());
                MessageDialog::new()
                    .set_level(MessageLevel::Error)
                    .set_title(strings.error_title)
                    .set_description(strings.save_failed)
                    .set_parent(frame)
                    .show();
                false
            }
        }
    }

    /// Offers to save unsaved work. Returns whether the project may be closed.
    pub(super) fn may_discard(&mut self, ctx: &Context, frame: &eframe::Frame) -> bool {
        let tool = self.canvas.tool();
        self.canvas.set_tool(tool, &mut self.editor);
        if !self.editor.is_dirty() {
            return true;
        }
        let strings = self.strings();
        let answer = MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title(strings.unsaved_title)
            .set_description(strings.unsaved_question)
            .set_buttons(MessageButtons::YesNoCancel)
            .set_parent(frame)
            .show();
        match answer {
            MessageDialogResult::Yes => self.save(ctx, false, frame),
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    /// Starts a downloaded update, unless unsaved work should stay open.
    pub(super) fn install_update(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let update::State::Ready(version, setup) = self.updater.state() else {
            return;
        };
        if !self.may_discard(ctx, frame) {
            self.updater.set(update::State::Postponed(version));
            return;
        }
        if self.updater.install(version, &setup) {
            self.may_close = true;
            self.drop_copy();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(super) fn handle_close(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if self.may_close || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // The window stays open while the question is on screen.
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        if self.may_discard(ctx, frame) {
            self.may_close = true;
            self.drop_copy();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(super) fn show_export_dialog(&mut self, ctx: &Context) {
        let strings = self.strings();
        let Some(dialog) = &mut self.export_dialog else {
            return;
        };
        let (targets, formats, scales) = match dialog.show(ctx, &self.editor, strings) {
            DialogResult::Open => return,
            DialogResult::Cancelled => {
                self.export_dialog = None;
                return;
            }
            DialogResult::Confirmed {
                targets,
                formats,
                scales,
            } => (targets, formats, scales),
        };
        let Some(folder) = FileDialog::new().pick_folder() else {
            return;
        };
        self.export_dialog = None;
        let settings = ExportSettings {
            folder,
            formats,
            scales,
        };
        // Files that hold several artboards are named after the project.
        let mut document = Document::clone(self.editor.document());
        document.name = self.project_name();
        let wake = ctx.clone();
        let wake = move || wake.request_repaint();
        match ExportJob::start(Arc::new(document), targets, settings, wake) {
            Ok(job) => self.export = Some(job),
            Err(error) => {
                log::error!("cannot start the export: {error}");
                self.notify(ctx, strings.export_failed, true);
            }
        }
    }

    pub(super) fn poll_export(&mut self, ctx: &Context) {
        let Some(job) = &self.export else {
            return;
        };
        let Progress::Finished(report) = job.poll() else {
            return;
        };
        self.export = None;
        let strings = self.strings();
        for (name, error) in &report.errors {
            log::error!("cannot export {name}: {error}");
        }
        if !report.errors.is_empty() {
            self.notify(ctx, strings.export_failed, true);
            return;
        }
        let mut text = format!("{} {}", strings.export_done, report.files);
        if report.simplified {
            text = format!("{text}. {}", strings.export_simplified);
        }
        self.notify(ctx, text, false);
    }
}
