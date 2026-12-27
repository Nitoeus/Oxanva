//! Runs the commands that change the document or the selection.

use crate::model::{Document, GroupLayout, Id, Node, NodeKind};
use crate::ops::clipboard::{Clipboard, CopiedStyle};
use crate::ops::{self, arrange, boolean, components, group};

use super::{Command, Editor};

/// How far copies land from their originals.
const COPY_OFFSET: f32 = 16.0;

impl Editor {
    /// Runs a command on the document. Returns `false` for commands that
    /// concern files or the view, which the caller has to handle.
    pub fn run(&mut self, command: Command) -> bool {
        let ids = self.selection.clone();
        let movable = self.unlocked_selection();
        match command {
            Command::Undo => {
                self.history.undo();
                self.keep_valid();
            }
            Command::Redo => {
                self.history.redo();
                self.keep_valid();
            }
            Command::Cut => {
                self.copy();
                self.edit(|document| ops::delete(document, &movable));
            }
            Command::Copy => self.copy(),
            Command::Paste => self.paste(),
            Command::PasteStyle => {
                if let Some(style) = self.copied_style.clone() {
                    self.edit(|document| {
                        for id in ids {
                            if let Some(node) = document.node_mut(id) {
                                style.paste(node);
                            }
                        }
                    });
                }
            }
            Command::Duplicate => {
                let offset = [COPY_OFFSET; 2];
                self.replace_selection(|d| Some(ops::duplicate(d, &ids, offset)));
            }
            Command::Delete => self.delete(),
            Command::SelectAll => self.select_all(),
            Command::Deselect => self.deselect(),
            Command::Group => self.select_result(|d| group::group(d, &ids)),
            Command::Ungroup => self.replace_selection(|d| {
                let released = group::ungroup(d, &ids);
                (!released.is_empty()).then_some(released)
            }),
            Command::Mask => self.select_result(|d| group::mask(d, &ids)),
            Command::Stack => self.stack(),
            Command::RepeatGrid => self.select_result(|d| group::repeat(d, &ids)),
            Command::ScrollArea => self.select_result(|d| group::scroll_area(d, &ids)),
            Command::CreateComponent => {
                // An instance of itself would never end, so masters nest only
                // through the assets panel.
                if self.component.is_none() {
                    self.select_result(|d| components::create(d, &ids));
                }
            }
            Command::Detach => {
                self.edit(|document| {
                    for id in ids {
                        components::detach(document, id);
                    }
                });
            }
            Command::Boolean(op) => self.select_result(|d| boolean::apply(d, &ids, op)),
            Command::Order(order) => {
                self.edit(|document| arrange::reorder(document, &ids, order));
            }
            Command::Align(axis, side) => {
                self.edit(|document| arrange::align(document, &movable, axis, side));
            }
            Command::Distribute(axis) => {
                self.edit(|document| arrange::distribute(document, &movable, axis));
            }
            Command::Nudge(distance) => {
                const NUDGE_KEY: u64 = 0x6E75_6467_6500;
                self.edit_merged(NUDGE_KEY, |document| {
                    for id in movable {
                        ops::move_by(document, id, distance);
                    }
                });
            }
            Command::ToggleVisible => {
                let visible = self.selected(|node| !node.visible);
                self.edit_nodes(|node| node.visible = visible);
            }
            Command::ToggleLocked => {
                let locked = self.selected(|node| !node.locked);
                self.edit_nodes(|node| node.locked = locked);
            }
            _ => return false,
        }
        true
    }

    fn selected(&self, test: impl Fn(&Node) -> bool) -> bool {
        self.selection
            .iter()
            .filter_map(|id| self.document().node(*id))
            .any(|node| test(node))
    }

    /// Changes every selected node as one undo step.
    pub fn edit_nodes(&mut self, change: impl Fn(&mut Node)) {
        let ids = self.selection.clone();
        self.edit(|document| {
            for id in ids {
                if let Some(node) = document.node_mut(id) {
                    change(node);
                }
            }
        });
    }

    fn copy(&mut self) {
        self.clipboard = Clipboard::copy(self.document(), &self.selection);
        self.pastes = 0;
        let first = self.selection.first();
        let first = first.and_then(|id| self.document().node(*id));
        self.copied_style = first.map(|node| CopiedStyle::copy(node));
    }

    fn paste(&mut self) {
        let Some(board) = self.board else {
            return;
        };
        self.pastes += 1;
        let offset = [COPY_OFFSET * self.pastes as f32; 2];
        let clipboard = self.clipboard.clone();
        let inside_component = self.component.is_some();
        self.replace_selection(|document| {
            let pasted = clipboard.paste(document, board, offset);
            // A component must not end up inside itself.
            if inside_component && components::nodes_would_loop(document, &pasted, board) {
                ops::delete(document, &pasted);
                return None;
            }
            Some(pasted)
        });
    }

    fn delete(&mut self) {
        let ids = self.unlocked_selection();
        if !self.selection.is_empty() {
            self.edit(|document| ops::delete(document, &ids));
        } else if let Some(board) = self.board
            && self.can_delete_board()
        {
            self.edit(|document| document.artboards.retain(|b| b.id != board));
        }
    }

    fn select_all(&mut self) {
        let siblings = match self.selection.first() {
            Some(id) => self.document().container_of(*id),
            None => self.board,
        };
        let children = siblings.and_then(|id| self.document().children(id));
        let ids: Vec<_> = children
            .unwrap_or_default()
            .iter()
            .filter(|node| node.visible && !node.locked)
            .map(|node| node.id)
            .collect();
        if !ids.is_empty() {
            self.select(ids);
        }
    }

    /// Stacks the selection; a single group becomes a stack itself.
    fn stack(&mut self) {
        let single_group = self.single().filter(|node| {
            matches!(
                node.kind,
                NodeKind::Group {
                    layout: GroupLayout::Free,
                    mask: false,
                    ..
                }
            )
        });
        let single_group = single_group.map(|node| node.id);
        let ids = self.selection.clone();
        self.select_result(|document| match single_group {
            Some(id) => {
                let children = group::ungroup(document, &[id]);
                group::stack(document, &children)
            }
            None => group::stack(document, &ids),
        });
    }

    fn select_result(&mut self, change: impl FnOnce(&mut Document) -> Option<Id>) {
        self.replace_selection(|document| change(document).map(|id| vec![id]));
    }

    /// Runs a change that returns the nodes to select afterwards.
    pub(super) fn replace_selection(
        &mut self,
        change: impl FnOnce(&mut Document) -> Option<Vec<Id>>,
    ) {
        if let Some(Some(ids)) = self.edit(change) {
            self.select(ids);
        }
    }
}
