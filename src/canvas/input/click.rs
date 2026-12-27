//! Clicks, double clicks and the pointer's look.

use crate::editor::Editor;

use super::*;

impl Canvas {
    pub(super) fn click(
        &mut self,
        point: Point,
        position: Pos2,
        modifiers: Modifiers,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        match self.tool {
            Tool::Hand => return,
            Tool::Pen => {
                self.press_pen(point, projection, stage.editor);
                self.close_pen_if_done(stage.editor);
                return;
            }
            Tool::Text => {
                self.draw(Tool::Text, point, point, stage);
                return;
            }
            Tool::Select => {}
            tool => {
                let from = point.map(f32::round);
                let across = if tool == Tool::Line { 0.0 } else { CLICK_SIZE };
                if tool != Tool::Artboard {
                    let to = [from[0] + CLICK_SIZE, from[1] + across];
                    self.draw(tool, from, to, stage);
                }
                return;
            }
        }
        if self.path_edit.is_some() {
            if self.click_path(position, projection, stage.editor) {
                return;
            }
            self.path_edit = None;
        }
        let editor = &mut *stage.editor;
        let boards = editor.boards();
        if let Some(board) = overlay::title_at(&boards, projection, position) {
            editor.select_board(board.id);
            return;
        }
        let Some(board) = boards.iter().rev().find(|b| b.bounds.contains(point)) else {
            if !modifiers.shift {
                editor.deselect();
            }
            return;
        };
        let under = hit::nodes_at(board, point, Self::reach(projection));
        let picked = if modifiers.command {
            under.last().copied()
        } else {
            hit::pick(editor.document(), &under, editor.selection())
        };
        match picked {
            Some(id) if modifiers.shift => editor.toggle(id),
            Some(id) => editor.select(vec![id]),
            None if !modifiers.shift => editor.select_board(board.id),
            None => {}
        }
    }

    /// A menu is about what is under the pointer, or about the whole selection
    /// when that is part of it.
    pub(super) fn select_for_menu(point: Point, projection: &Projection, editor: &mut Editor) {
        let boards = editor.boards();
        let Some(board) = boards.iter().rev().find(|b| b.bounds.contains(point)) else {
            return;
        };
        let under = hit::nodes_at(board, point, Self::reach(projection));
        if under.iter().any(|id| editor.is_selected(*id)) {
            return;
        }
        match hit::pick(editor.document(), &under, editor.selection()) {
            Some(id) => editor.select(vec![id]),
            None => editor.select_board(board.id),
        }
    }

    pub(super) fn double_click(
        &mut self,
        point: Point,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        let editor = &mut *stage.editor;
        if self.tool == Tool::Pen {
            self.finish_pen(editor, false);
            return;
        }
        if self.path_edit.is_some() || self.tool != Tool::Select {
            return;
        }
        let boards = editor.boards();
        let Some(board) = boards.iter().rev().find(|b| b.bounds.contains(point)) else {
            return;
        };
        let under = hit::nodes_at(board, point, Self::reach(projection));
        if let Some(deeper) = hit::pick_deeper(&under, editor.selection()) {
            editor.select(vec![deeper]);
            return;
        }
        let Some(node) = editor.single().cloned() else {
            return;
        };
        if let NodeKind::Instance {
            component, state, ..
        } = node.kind
        {
            // Show the master, at the state that was clicked.
            editor.open_component(Some(component));
            let document = editor.document();
            let master = document.component(component);
            let board = master.and_then(|c| c.board(state).or(c.board(State::Default)));
            if let Some(board) = board.cloned() {
                editor.select_board(board.id);
                self.show_area(board.bounds);
            }
        } else {
            self.edit_node(node.id, editor);
        }
    }

    pub(super) fn show_cursor(
        &self,
        ui: &Ui,
        response: &Response,
        projection: &Projection,
        stage: &Stage<'_>,
        space: bool,
    ) {
        let Some(position) = response.hover_pos() else {
            return;
        };
        let icon = match (&self.drag, self.tool) {
            (Some(Drag::Pan), _) => CursorIcon::Grabbing,
            (Some(Drag::Rotate { .. }), _) => CursorIcon::Alias,
            (Some(Drag::Resize(drag, _)), _) => {
                overlay::resize_cursor(drag.handle, drag.frame.rotation())
            }
            (Some(_), _) => return,
            (None, Tool::Hand) => CursorIcon::Grab,
            _ if space => CursorIcon::Grab,
            (None, Tool::Select) => {
                if stage.mode == Mode::Prototype {
                    return;
                }
                match overlay::handle_at(stage.editor, projection, position) {
                    Some(Handle::Rotate) => CursorIcon::Alias,
                    Some(Handle::Resize(handle)) => {
                        let frame = Frame::of(stage.editor.document(), stage.editor.selection());
                        let rotation = frame.map_or(0.0, |frame| frame.rotation());
                        overlay::resize_cursor(handle, rotation)
                    }
                    None => return,
                }
            }
            (None, Tool::Text) => CursorIcon::Text,
            (None, _) => CursorIcon::Crosshair,
        };
        Self::set_cursor(ui, icon);
    }
}
