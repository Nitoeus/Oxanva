//! Lets AIs work in the open project: the chat and connected programs.

use std::sync::mpsc::Receiver;

use crate::ai::activity::Activity;
use crate::ai::live::LiveServer;
use crate::ai::tools::{Request, Toolbox};
use crate::ops::changes::changed;
use crate::ui::ai::{
    AiDialog, AiShared, ChangesAction, ChatAction, Project, StepsAction, changes_bar,
};

use super::*;

/// Where tool calls come from.
pub(super) struct AiAccess {
    pub(super) toolbox: Toolbox,
    requests: Receiver<Request>,
    /// What programs do through `live`.
    pub(super) activity: Activity,
    /// Open for programs on this computer.
    pub(super) live: Option<LiveServer>,
    /// What the user wanted when `live` was last changed.
    is_wanted: bool,
    changes: Option<Changes>,
}

/// What a connected program did since the user last changed something.
struct Changes {
    client: String,
    count: usize,
    before: Arc<Document>,
    after: Arc<Document>,
}

impl AiAccess {
    /// `wake` runs when a tool call waits for the window.
    pub(super) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let wake = Arc::new(wake);
        let news = Arc::clone(&wake);
        let (toolbox, requests) = Toolbox::for_window(move || wake());
        Self {
            toolbox,
            requests,
            activity: Activity::new(move || news()),
            live: None,
            is_wanted: false,
            changes: None,
        }
    }

    fn note(&mut self, client: &str, before: Arc<Document>, after: &Arc<Document>) {
        let known = self
            .changes
            .take_if(|changes| changes.client == client && Arc::ptr_eq(&changes.after, &before));
        let (count, before) = known.map_or((0, before), |known| (known.count, known.before));
        // The program can also take back what it did.
        self.changes = (!Arc::ptr_eq(&before, after)).then(|| Changes {
            client: client.to_owned(),
            count: count + 1,
            before,
            after: Arc::clone(after),
        });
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
            let client = request.client().map(str::to_owned);
            let before = Arc::clone(self.editor.document());
            request.answer(&mut self.editor);
            self.show_difference(ctx, client.as_deref(), before);
            if was_empty && !self.editor.document().artboards.is_empty() {
                self.start_dialog = None;
                self.zoom_to_fit();
            }
            ctx.request_repaint();
        }
    }

    /// Marks what an AI did to `before`. `client` is the program, unless it was
    /// the chat, which lists its steps itself.
    fn show_difference(&mut self, ctx: &Context, client: Option<&str>, before: Arc<Document>) {
        let after = self.editor.document();
        if Arc::ptr_eq(&before, after) {
            return;
        }
        let now = ctx.input(|input| input.time);
        self.canvas.mark(changed(&before, after), now);
        if let Some(client) = client {
            self.ai.note(client, before, after);
        }
    }

    /// Acts as if a program had just changed `before` into the open project.
    #[cfg(test)]
    pub(super) fn pretend_changes(&mut self, ctx: &Context, client: &str, before: Arc<Document>) {
        self.show_difference(ctx, Some(client), before);
    }

    /// Opens or closes the project for other programs, as the user wants it.
    pub(super) fn update_live(&mut self, ctx: &Context) {
        if let Some(time) = self.ai.activity.next_look() {
            ctx.request_repaint_after(time);
        }
        let is_wanted = self.settings.live;
        if self.ai.is_wanted == is_wanted {
            return;
        }
        self.ai.is_wanted = is_wanted;
        self.ai.live = None;
        if is_wanted {
            match LiveServer::start(self.ai.toolbox.clone(), self.ai.activity.clone()) {
                Ok(server) => self.ai.live = Some(server),
                Err(error) => {
                    log::error!("{error}");
                    self.notify(ctx, self.strings().ai_error(&error), true);
                }
            }
        }
        self.ai.activity.set_open(self.ai.live.is_some());
        ctx.request_repaint();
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

    /// Shows what a connected program changed, until the user goes on working.
    pub(super) fn show_ai_changes(&mut self, ctx: &Context) {
        let (Some(changes), Some(area)) = (&self.ai.changes, self.canvas.area()) else {
            return;
        };
        if !Arc::ptr_eq(&changes.after, self.editor.document()) {
            return;
        }
        let (client, count) = (&changes.client, changes.count);
        let Some(action) = changes_bar(ctx, self.strings(), client, count, area) else {
            return;
        };
        let before = Arc::clone(&changes.before);
        if action != ChangesAction::Show {
            self.ai.changes = None;
        }
        match action {
            ChangesAction::Undo => {
                self.run_chat_action(ChatAction::Steps(StepsAction::Undo(before)))
            }
            ChangesAction::Show => {
                self.run_chat_action(ChatAction::Steps(StepsAction::Show(before)))
            }
            ChangesAction::Keep => {}
        }
        ctx.request_repaint();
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
                activity: &self.ai.activity,
                server: self.ai.live.as_ref(),
                strings,
                palette: self.palette,
                messages: &mut messages,
            };
            let is_open = dialog.show(ctx, &mut shared);
            self.added = dialog.added();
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
