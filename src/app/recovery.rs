//! Safety copies of the open project and what a crash has left behind.

use std::time::Instant;

use crate::io::project;
use crate::io::recovery::{self, Keeper, Leftover};
use crate::ui::recovery_dialog::{Answer, RecoveryDialog};

use super::*;

impl App {
    /// Starts to keep copies in a folder and offers what is already there.
    pub(super) fn start_recovery(&mut self, ctx: &Context, folder: PathBuf) {
        match recovery::leftovers(&folder) {
            Ok(found) if !found.is_empty() => self.recovery = Some(RecoveryDialog::new(found)),
            Ok(_) => {}
            Err(error) => log::error!("cannot look for unsaved work: {error}"),
        }
        match Keeper::new(folder, Arc::clone(self.editor.document())) {
            Ok(keeper) => self.keeper = Some(keeper),
            Err(error) => {
                log::error!("cannot keep safety copies: {error}");
                self.notify(ctx, self.strings().copy_failed, true);
            }
        }
    }

    pub(super) fn keep_copy(&mut self, ctx: &Context, now: Instant) {
        let Some(keeper) = &mut self.keeper else {
            return;
        };
        let editor = &self.editor;
        let original = editor.path().map(PathBuf::as_path);
        let outcome = keeper.update(now, editor.document(), original, || editor.is_dirty());
        if let Some(wait) = outcome.wait {
            ctx.request_repaint_after(wait);
        }
        let Some(error) = outcome.error else {
            return;
        };
        log::error!("cannot write the safety copy: {error}");
        // It is tried again and again, but saying it once is enough.
        if !std::mem::replace(&mut self.has_copy_failed, true) {
            self.notify(ctx, self.strings().copy_failed, true);
        }
    }

    /// The open project is as it should be, so its copy can go.
    pub(super) fn drop_copy(&mut self) {
        if let Some(keeper) = &mut self.keeper {
            keeper.settle(self.editor.document());
        }
    }

    pub(super) fn show_recovery_dialog(&mut self, ctx: &Context) {
        let strings = self.strings();
        let Some(dialog) = &mut self.recovery else {
            return;
        };
        match dialog.show(ctx, strings) {
            Answer::None => {}
            // What is left will be offered at the next start.
            Answer::Later => self.recovery = None,
            Answer::Restore(leftover) => {
                self.recovery = None;
                self.restore(ctx, leftover);
            }
        }
    }

    pub(super) fn restore(&mut self, ctx: &Context, leftover: Leftover) {
        let path = leftover.slot.project();
        match project::load(&path) {
            Ok(document) => {
                self.show_project(Editor::unsaved(document, leftover.original));
                if let Some(keeper) = &mut self.keeper {
                    keeper.adopt(leftover.slot);
                }
                self.notify(ctx, self.strings().restored, false);
            }
            Err(error) => {
                log::error!("cannot restore {}: {error}", path.display());
                self.notify(ctx, self.strings().open_failed, true);
            }
        }
    }
}
