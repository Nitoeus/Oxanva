//! Lets AIs work in the open project: the chat and connected programs.

use std::sync::mpsc::Receiver;

use crate::ai::live::LiveServer;
use crate::ai::tools::{Request, Toolbox};
use crate::ui::ai::{AiDialog, AiShared, ChatAction, Project, StepsAction};

use super::*;

/// Where tool calls come from.
pub(super) struct AiAccess {
    pub(super) toolbox: Toolbox,
    requests: Receiver<Request>,
    /// Open for programs on this computer.
    live: Option<LiveServer>,
    /// What the user wanted when `live` was last changed.
    is_wanted: bool,
}

impl AiAccess {
    /// `wake` runs when a tool call waits for the window.
    pub(super) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (toolbox, requests) = Toolbox::for_window(wake);
        Self {
            toolbox,
            requests,
            live: None,
            is_wanted: false,
        }
    }
}

impl App {
    /// Runs the waiting tool calls. A drag starts from the document as it was,
    /// so nothing may change it in the meantime.
    pub(super) fn answer_ai(&mut self, ctx: &Context) {
        if self.canvas.is_dragging() {
            return;
        }
        while let Ok(request) = self.ai.requests.try_recv() {
            let was_empty = self.editor.document().artboards.is_empty();
            request.answer(&mut self.editor);
            if was_empty && !self.editor.document().artboards.is_empty() {
                self.start_dialog = None;
                self.zoom_to_fit();
            }
            ctx.request_repaint();
        }
    }

    /// Opens or closes the project for other programs, as the user wants it.
    pub(super) fn update_live(&mut self, ctx: &Context) {
        let is_wanted = self.settings.live;
        if self.ai.is_wanted == is_wanted {
            return;
        }
        self.ai.is_wanted = is_wanted;
        self.ai.live = None;
        if is_wanted {
            match LiveServer::start(self.ai.toolbox.clone()) {
                Ok(server) => self.ai.live = Some(server),
                Err(error) => {
                    log::error!("{error}");
                    self.notify(ctx, self.strings().ai_error(&error), true);
                }
            }
        }
    }

    /// Does what the user chose in the conversation.
    pub(super) fn run_chat_action(&mut self, action: ChatAction) {
        match action {
            ChatAction::OpenSettings(tab) => self.ai_dialog = Some(AiDialog::new(tab)),
            ChatAction::Steps(StepsAction::Undo(before)) => self.editor.undo_to(&before),
            ChatAction::Steps(StepsAction::Show(before)) => {
                let boards = self.editor.boards();
                let changed = boards.iter().filter(|board| {
                    let old = before.board(board.id);
                    old.is_none_or(|old| old != *board)
                });
                match Bounds::union_all(changed.map(|board| board.bounds)) {
                    Some(area) => self.canvas.show_area(area),
                    // Something was removed, or it is on another page.
                    None => self.zoom_to_fit(),
                }
            }
        }
    }

    /// What the conversation has to know about the project.
    pub(super) fn chat_project(&self) -> Project {
        let selected = match self.editor.selection() {
            [] => self.editor.board().map(|board| board.name.clone()),
            [_] => self.editor.single().map(|node| node.name.clone()),
            ids => Some(ids.len().to_string()),
        };
        Project {
            document: Arc::clone(self.editor.document()),
            selected,
        }
    }

    pub(super) fn show_ai_dialog(&mut self, ctx: &Context) {
        let strings = self.strings();
        let mut messages = Vec::new();
        self.ai_dialog.take_if(|dialog: &mut AiDialog| {
            let mut shared = AiShared {
                settings: &mut self.settings.ai,
                live: &mut self.settings.live,
                strings,
                palette: self.palette,
                messages: &mut messages,
            };
            let is_open = dialog.show(ctx, &mut shared);
            self.connected = dialog.connected();
            !is_open
        });
        self.report(ctx, messages);
    }

    pub(super) fn report(&mut self, ctx: &Context, messages: Vec<(String, bool)>) {
        for (text, is_error) in messages {
            self.notify(ctx, text, is_error);
        }
    }
}
