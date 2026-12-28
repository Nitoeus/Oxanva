//! The open project with its history, selection and clipboard. Knows nothing
//! about windows or drawing.

mod command;
mod insert;
mod letters;
mod run;

pub use command::Command;
pub use insert::{DARK, SHAPE_FILL, adopt_drawing, set_path};
pub use letters::restyle;

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use crate::model::{Artboard, Document, History, Id, Node};
use crate::ops::clipboard::{Clipboard, CopiedStyle};
use crate::ops::{self, layout, styles};

pub struct Editor {
    history: History,
    /// The document as it is on disk, to tell whether there is unsaved work.
    saved: Arc<Document>,
    path: Option<PathBuf>,
    selection: Vec<Id>,
    /// The artboard that new items go to. It counts as selected while no node
    /// is.
    board: Option<Id>,
    /// The component whose states are shown instead of the artboards.
    component: Option<Id>,
    clipboard: Clipboard,
    copied_style: Option<CopiedStyle>,
    /// Letters that are selected while typing, with their text.
    letters: Option<(Id, Range<usize>)>,
    /// How often the clipboard was pasted, to place copies side by side.
    pastes: u32,
}

impl Editor {
    pub fn new(document: Document, path: Option<PathBuf>) -> Self {
        let mut document = document;
        settle(&mut document);
        let history = History::new(document);
        let present = history.present();
        Self {
            saved: Arc::clone(present),
            board: present.artboards.first().map(|board| board.id),
            path,
            selection: Vec::new(),
            component: None,
            clipboard: Clipboard::default(),
            copied_style: None,
            letters: None,
            pastes: 0,
            history,
        }
    }

    /// Opens work that is not in any file yet, although it may belong to one.
    pub fn unsaved(document: Document, path: Option<PathBuf>) -> Self {
        Self {
            saved: Arc::new(Document::new("")),
            ..Self::new(document, path)
        }
    }

    pub fn document(&self) -> &Arc<Document> {
        self.history.present()
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    pub fn is_dirty(&self) -> bool {
        !Arc::ptr_eq(&self.saved, self.document()) && self.saved != *self.document()
    }

    pub fn mark_saved(&mut self, path: PathBuf) {
        self.history.stop_merging();
        self.saved = Arc::clone(self.document());
        self.path = Some(path);
    }

    /// Changes the document as one undo step.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Document) -> T) -> Option<T> {
        let mut result = None;
        self.history.edit(|document| {
            result = Some(change(document));
            settle(document);
        });
        self.keep_valid();
        result
    }

    /// Like `edit`; changes with the same key join into one undo step.
    pub fn edit_merged(&mut self, key: u64, change: impl FnOnce(&mut Document)) {
        self.history.edit_merged(key, |document| {
            change(document);
            settle(document);
        });
        self.keep_valid();
    }

    pub fn stop_merging(&mut self) {
        self.history.stop_merging();
    }

    /// Shows a running drag. `change` starts from the state before the drag.
    pub fn update_gesture(&mut self, change: impl FnOnce(&mut Document)) {
        self.history.update_gesture(|document| {
            change(document);
            settle(document);
        });
    }

    pub fn end_gesture(&mut self) {
        self.history.end_gesture();
        self.keep_valid();
    }

    pub fn cancel_gesture(&mut self) {
        self.history.cancel_gesture();
        self.keep_valid();
    }

    /// Undoes everything that happened since `document`.
    pub fn undo_to(&mut self, document: &Arc<Document>) {
        if self.history.undo_to(document) {
            self.keep_valid();
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Selected nodes. Empty while an artboard is selected.
    pub fn selection(&self) -> &[Id] {
        &self.selection
    }

    pub fn is_selected(&self, id: Id) -> bool {
        self.selection.contains(&id)
    }

    /// The only selected node, if exactly one is.
    pub fn single(&self) -> Option<&Arc<Node>> {
        match self.selection.as_slice() {
            [id] => self.document().node(*id),
            _ => None,
        }
    }

    pub fn board(&self) -> Option<&Arc<Artboard>> {
        self.document().board(self.board?)
    }

    pub fn board_id(&self) -> Option<Id> {
        self.board
    }

    pub fn select(&mut self, ids: Vec<Id>) {
        self.history.stop_merging();
        if let Some(board) = ids.last().and_then(|id| self.document().board_of(*id)) {
            self.show_owner(board);
            self.board = Some(board);
        }
        self.selection = ids;
    }

    pub fn toggle(&mut self, id: Id) {
        let mut ids = self.selection.clone();
        if let Some(index) = ids.iter().position(|selected| *selected == id) {
            ids.remove(index);
        } else {
            // A node and its own group cannot be selected together.
            let document = self.document();
            ids.retain(|other| !document.is_inside(*other, id) && !document.is_inside(id, *other));
            ids.push(id);
        }
        self.select(ids);
    }

    pub fn select_board(&mut self, board: Id) {
        self.history.stop_merging();
        self.selection.clear();
        self.show_owner(board);
        self.board = Some(board);
    }

    pub fn deselect(&mut self) {
        self.history.stop_merging();
        self.selection.clear();
    }

    /// Switches to the page that contains an artboard.
    fn show_owner(&mut self, board: Id) {
        let owner = self
            .document()
            .components
            .iter()
            .find(|c| c.states.iter().any(|s| s.board.id == board));
        self.component = owner.map(|component| component.id);
    }

    pub fn component(&self) -> Option<Id> {
        self.component
    }

    /// Shows a component's states, or the artboards again with `None`.
    pub fn open_component(&mut self, component: Option<Id>) {
        self.component = component;
        self.selection.clear();
        self.board = self.boards().first().map(|board| board.id);
    }

    /// Artboards on the current page.
    pub fn boards(&self) -> Vec<Arc<Artboard>> {
        let document = self.document();
        match self.component.and_then(|id| document.component(id)) {
            Some(component) => component
                .states
                .iter()
                .map(|state| Arc::clone(&state.board))
                .collect(),
            None => document.artboards.clone(),
        }
    }

    /// Drops references to things that no longer exist, for example after undo.
    fn keep_valid(&mut self) {
        let document = Arc::clone(self.document());
        self.selection.retain(|id| document.node(*id).is_some());
        self.component = self
            .component
            .filter(|id| document.component(*id).is_some());
        let boards = self.boards();
        if !boards.iter().any(|board| Some(board.id) == self.board) {
            self.board = boards.first().map(|board| board.id);
        }
    }

    /// Changes every selected node; edits with the same key are merged.
    pub fn change_selected(&mut self, key: u64, change: impl Fn(&mut Node)) {
        let ids = self.selection.clone();
        self.edit_merged(key, |document| {
            for id in ids {
                if let Some(node) = document.node_mut(id) {
                    change(node);
                }
            }
        });
    }

    /// Selected nodes that may be moved or deleted.
    pub fn unlocked_selection(&self) -> Vec<Id> {
        let document = self.document();
        let ids = ops::outermost(document, &self.selection);
        ids.into_iter()
            .filter(|id| document.node(*id).is_some_and(|node| !node.locked))
            .collect()
    }
}

/// Brings everything that follows from other values up to date.
fn settle(document: &mut Document) {
    // Text styles decide how much room the layout needs.
    styles::resolve(document);
    layout::resolve(document);
    document.remove_dangling_references();
}

#[cfg(test)]
mod tests;
