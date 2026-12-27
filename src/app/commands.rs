//! Commands that concern the view, the dialogs or the whole app.

use super::*;

impl App {
    /// Runs commands that do not need the window itself. Returns `false` for
    /// the others.
    pub(super) fn run_command(&mut self, ctx: &Context, command: Command) -> bool {
        if !self.editor.is_available(command) {
            return true;
        }
        // Dialogs and the preview need the keyboard.
        if let Command::New
        | Command::Open
        | Command::NewArtboard
        | Command::Export
        | Command::Find
        | Command::About
        | Command::Shortcuts
        | Command::AiSettings
        | Command::Preview = command
        {
            self.canvas.leave_text(&mut self.editor);
        }
        match command {
            Command::Undo if self.canvas.undo_inside_tool() => {}
            Command::ZoomIn => self.canvas.zoom_by(1.25),
            Command::ZoomOut => self.canvas.zoom_by(0.8),
            Command::ZoomActual => self.canvas.zoom_to(1.0),
            Command::ZoomFit => self.zoom_to_fit(),
            Command::ZoomSelection => {
                let ids = self.editor.selection();
                if let Some(area) = ops::canvas_union(self.editor.document(), ids) {
                    self.canvas.show_area(area);
                }
            }
            Command::ToggleGrid => self.settings.view.grid ^= true,
            Command::ToggleRulers => self.settings.view.rulers ^= true,
            Command::ToggleSnapping => self.settings.view.snapping ^= true,
            Command::ToggleInspector => self.settings.inspector ^= true,
            Command::ToggleMotion => self.settings.reduce_motion ^= true,
            Command::ClearRecent => self.settings.recent.clear(),
            Command::About => self.help = Some(HelpDialog::about(ctx)),
            Command::AiSettings => self.ai_dialog = Some(AiDialog::new(AiTab::Assistant)),
            Command::Shortcuts => self.help = Some(HelpDialog::Shortcuts),
            Command::Find => self.find.get_or_insert_default().focus(),
            Command::NewArtboard => self.start_dialog = Some(StartDialog::default()),
            Command::Preview => {
                let board = match self.editor.component() {
                    Some(_) => None,
                    None => self.editor.document().start.or(self.editor.board_id()),
                };
                self.preview = Preview::new(self.editor.document(), board);
                if self.preview.is_none() {
                    self.notify(ctx, self.strings().preview_empty, true);
                }
            }
            Command::Export => {
                if self.editor.boards().is_empty() {
                    self.notify(ctx, self.strings().needs_artboard, true);
                } else if self.export.is_none() {
                    self.export_dialog = Some(ExportDialog::new(&self.editor));
                }
            }
            command => {
                if !self.editor.run(command) {
                    return false;
                }
                if matches!(command, Command::Copy | Command::Cut) {
                    self.remember_copy(ctx);
                }
            }
        }
        true
    }
}
