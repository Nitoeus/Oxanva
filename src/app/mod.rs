//! The main window: puts the panels together and runs commands.

mod panels;

mod assistant;
mod commands;
mod files;
mod input;
mod pictures;
mod recovery;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use eframe::egui::{
    Align, CentralPanel, Context, DragAndDrop, Frame, Layout, Margin, Panel, Ui, ViewportCommand,
};

use crate::canvas::{Canvas, Mode, Stage};
use crate::editor::{Command, Editor};
use crate::i18n::Strings;
use crate::io::export::ExportJob;
use crate::io::recovery::Keeper;
use crate::model::{Bounds, Document, Id};
use crate::ops;
use crate::preview::Preview;
use crate::settings::{self, Settings};
use crate::text;
use crate::ui::ai::{AiDialog, AiTab, ChatPanel};
use crate::ui::assets::{self, AssetEvent, DraggedComponent};
use crate::ui::export_dialog::ExportDialog;
use crate::ui::find_panel::FindPanel;
use crate::ui::help_dialog::HelpDialog;
use crate::ui::layers::LayersPanel;
use crate::ui::motion::{self, Popups};
use crate::ui::notice::Notice;
use crate::ui::recovery_dialog::RecoveryDialog;
use crate::ui::start_dialog::StartDialog;
use crate::ui::theme::{self, BAR_HEIGHT, GAP, PANEL_WIDTH, Palette};
use crate::ui::top_bar::{self, BarState};
use crate::ui::{Shared, inspector, menu, quick_bar, toolbar, update_card, widgets};
use crate::update::Updater;

use assistant::AiAccess;

/// Installed fonts. Listing them takes a moment, so a thread does it.
static FONTS: OnceLock<Vec<String>> = OnceLock::new();

#[derive(Clone, Copy, PartialEq)]
enum LeftTab {
    Layers,
    Assets,
    Assistant,
}

pub struct App {
    editor: Editor,
    canvas: Canvas,
    settings: Settings,
    saved_settings: Settings,
    mode: Mode,
    left_tab: LeftTab,
    layers: LayersPanel,
    start_dialog: Option<StartDialog>,
    export_dialog: Option<ExportDialog>,
    export: Option<ExportJob>,
    preview: Option<Preview>,
    notice: Option<Notice>,
    popups: Popups,
    /// The colors of this frame.
    palette: Palette,
    title: String,
    /// The component on the canvas, to notice when the page changes.
    page: Option<Id>,
    /// What the last copy left on the system clipboard.
    copied_text: String,
    may_close: bool,
    /// Writes safety copies. Missing only if that is not possible.
    keeper: Option<Keeper>,
    has_copy_failed: bool,
    recovery: Option<RecoveryDialog>,
    find: Option<FindPanel>,
    help: Option<HelpDialog>,
    updater: Updater,
    chat: ChatPanel,
    ai: AiAccess,
    ai_dialog: Option<AiDialog>,
    /// Names of the AI programs that have Oxanva in their settings.
    added: Vec<&'static str>,
}

impl App {
    pub fn new(context: &eframe::CreationContext<'_>, project: Option<PathBuf>) -> Self {
        theme::install(&context.egui_ctx);
        let wake = context.egui_ctx.clone();
        let lister = std::thread::Builder::new().name("fonts".to_owned());
        let result = lister.spawn(move || {
            FONTS.get_or_init(text::font_families);
            wake.request_repaint();
        });
        if let Err(error) = result {
            log::warn!("cannot list the installed fonts: {error}");
        }
        let mut app = Self::with_settings(Settings::load());
        let wake = context.egui_ctx.clone();
        app.updater = Updater::new(move || wake.request_repaint());
        app.updater.watch();
        let wake = context.egui_ctx.clone();
        app.ai = AiAccess::new(move || wake.request_repaint());
        app.added = AiDialog::new(AiTab::Programs).added();
        match settings::data_folder() {
            Ok(folder) => app.start_recovery(&context.egui_ctx, folder.join("recovery")),
            Err(error) => {
                log::error!("cannot keep safety copies: {error}");
                app.notify(&context.egui_ctx, app.strings().copy_failed, true);
            }
        }
        if let Some(path) = project {
            app.load(&path, context);
        }
        app
    }

    fn with_settings(settings: Settings) -> Self {
        let untitled = settings.language.strings().untitled;
        Self {
            editor: Editor::new(Document::new(untitled), None),
            canvas: Canvas::default(),
            saved_settings: settings.clone(),
            palette: settings.theme.palette(),
            settings,
            mode: Mode::Design,
            left_tab: LeftTab::Layers,
            layers: LayersPanel::default(),
            start_dialog: Some(StartDialog::default()),
            export_dialog: None,
            export: None,
            preview: None,
            notice: None,
            popups: Popups::default(),
            title: String::new(),
            page: None,
            copied_text: String::new(),
            may_close: false,
            keeper: None,
            has_copy_failed: false,
            recovery: None,
            find: None,
            help: None,
            updater: Updater::new(|| {}),
            chat: ChatPanel::default(),
            ai: AiAccess::new(|| {}),
            ai_dialog: None,
            added: Vec::new(),
        }
    }

    fn strings(&self) -> &'static Strings {
        self.settings.language.strings()
    }

    /// Shows a message at the bottom of the window for a while.
    fn notify(&mut self, ctx: &Context, text: impl Into<String>, is_error: bool) {
        self.notice = Some(Notice::new(ctx, text.into(), is_error));
    }

    /// Everything in the window. Returns the commands to run.
    fn contents(&mut self, ui: &mut Ui) -> Vec<Command> {
        motion::set_reduced(ui.ctx(), self.settings.reduce_motion);
        self.palette = self.settings.theme.apply(ui.ctx());
        let mut commands = Vec::new();
        self.handle_input(ui.ctx(), &mut commands);
        widgets::use_folded(ui.ctx(), &self.settings.folded);
        self.panels(ui, &mut commands);
        widgets::read_folded(ui.ctx(), &mut self.settings.folded);
        self.show_ai_changes(ui.ctx());
        self.dialogs(ui.ctx(), &mut commands);
        let palette = self.palette;
        self.notice
            .take_if(|notice| !notice.show(ui.ctx(), &palette));
        self.popups.animate(ui.ctx());
        commands
    }

    fn dialogs(&mut self, ctx: &Context, commands: &mut Vec<Command>) {
        let (strings, palette) = (self.strings(), self.palette);
        if self.recovery.is_some() {
            self.show_recovery_dialog(ctx);
        } else if let Some(dialog) = &mut self.start_dialog {
            let before = self.editor.document().artboards.len();
            // Other projects are only of interest before the work begins.
            let recent = match (self.editor.path(), before) {
                (None, 0) => self.settings.recent.as_slice(),
                _ => &[],
            };
            let editor = &mut self.editor;
            if !dialog.show(ctx, editor, recent, commands, strings) {
                self.start_dialog = None;
            }
            if self.editor.document().artboards.len() != before {
                self.zoom_to_fit();
            }
        }
        if let Some(find) = &mut self.find
            && !find.show(ctx, &mut self.editor, commands, strings)
        {
            self.find = None;
        }
        if let Some(help) = &self.help
            && !help.show(ctx, &self.updater, strings)
        {
            self.help = None;
        }
        if self.recovery.is_none() {
            update_card::show(ctx, &self.updater, strings);
        }
        self.show_ai_dialog(ctx);
        self.show_export_dialog(ctx);
        self.poll_export(ctx);
        if let Some(preview) = &mut self.preview
            && !preview.show(ctx, self.editor.document(), strings, &palette)
        {
            self.preview = None;
        }
    }

    fn zoom_to_fit(&mut self) {
        let boards = self.editor.boards();
        if let Some(area) = Bounds::union_all(boards.iter().map(|board| board.bounds)) {
            self.canvas.show_area(area);
        }
    }

    /// Brings things in line that depend on what happened during the frame.
    fn finish_frame(&mut self, ctx: &Context) {
        if self.page != self.editor.component() {
            self.page = self.editor.component();
            self.canvas.leave_page(&mut self.editor);
            self.zoom_to_fit();
            ctx.request_repaint();
        }
        let mark = if self.editor.is_dirty() { "● " } else { "" };
        let title = format!("{mark}{} - Oxanva", self.project_name());
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// The file name without its extension.
    fn project_name(&self) -> String {
        let path = self.editor.path();
        let stem = path.and_then(|path| path.file_stem());
        stem.map_or(self.strings().untitled.to_owned(), |stem| {
            stem.to_string_lossy().into_owned()
        })
    }

    fn save_settings(&mut self, ctx: &Context) {
        if self.settings == self.saved_settings {
            return;
        }
        // Remember the attempt, so that a failure is reported only once.
        self.saved_settings = self.settings.clone();
        if let Err(error) = self.settings.save() {
            log::error!("cannot save the settings: {error}");
            self.notify(ctx, self.strings().settings_failed, true);
        }
    }
}

impl eframe::App for App {
    /// Also runs while the window is minimized.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.answer_ai(ctx);
        self.keep_copy(ctx, Instant::now());
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let commands = self.contents(ui);
        if !commands.is_empty() {
            ctx.request_repaint();
        }
        for command in commands {
            if !self.run_command(&ctx, command) {
                self.run_file_command(&ctx, command, frame);
            }
        }
        self.handle_dropped_files(&ctx, frame);
        self.install_update(&ctx, frame);
        self.handle_close(&ctx, frame);
        self.finish_frame(&ctx);
        self.update_live(&ctx);
        self.save_settings(&ctx);
    }
}

#[cfg(test)]
mod tests;
