//! Turns pointer input into edits.

mod drag;

mod click;

use eframe::egui::{CursorIcon, Key, Modifiers, PointerButton, Pos2, Response, Ui};

use crate::model::{Bounds, Direction, Id, NodeKind, State};
use crate::ops::{self, resize};

use super::overlay::{self, Handle};
use super::snap::Snapper;
use super::transform::{self, Frame, ResizeDrag};
use super::{Canvas, Mode, Projection, Stage, Tool, hit, path_edit::PathDrag, rulers};

type Point = [f32; 2];

/// Screen distance within which things snap or count as hit.
const REACH: f32 = 6.0;
/// Size of a shape that is placed with a single click.
const CLICK_SIZE: f32 = 100.0;

/// What the pressed pointer is doing.
pub enum Drag {
    Pan,
    Marquee {
        from: Point,
        to: Point,
        /// Nodes that stay selected.
        keep: Vec<Id>,
    },
    Move {
        ids: Vec<Id>,
        from: Point,
        bounds: Bounds,
        snapper: Snapper,
    },
    Resize(ResizeDrag, Snapper),
    LineEnd {
        id: Id,
        fixed: Point,
        is_start: bool,
        snapper: Snapper,
    },
    Rotate {
        ids: Vec<Id>,
        center: Point,
        from: Point,
    },
    MoveBoard {
        id: Id,
        from: Point,
        bounds: Bounds,
    },
    ResizeBoard {
        id: Id,
        handle: [i8; 2],
        from: Point,
        bounds: Bounds,
    },
    Draw {
        tool: Tool,
        from: Point,
        to: Point,
    },
    Guide {
        /// The guide being moved, or `None` for a new one.
        existing: Option<(Id, usize)>,
        direction: Direction,
    },
    /// Pulling a prototype link out of a node.
    Connect {
        source: Id,
        to: Point,
    },
    Path(PathDrag),
    PenHandle,
}

impl Canvas {
    pub(super) fn interact(
        &mut self,
        ui: &Ui,
        response: &Response,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        let modifiers = ui.input(|i| i.modifiers);
        let space = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_down(Key::Space));
        if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
            // Take the keyboard away from text fields in the panels.
            ui.ctx().memory_mut(|memory| {
                if let Some(focused) = memory.focused() {
                    memory.surrender_focus(focused);
                }
            });
            if self.picking_for.is_none() {
                self.finish_text(stage.editor);
            }
        }
        if self.tool == Tool::Eyedropper {
            self.pick_color(ui, response, projection, stage);
            return;
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            self.drag = if space || self.tool == Tool::Hand {
                Some(Drag::Pan)
            } else {
                self.start_drag(origin, modifiers, projection, stage)
            };
        }
        if let Some(position) = response.interact_pointer_pos() {
            let point = projection.to_canvas(position);
            if response.dragged_by(PointerButton::Primary) {
                self.update_drag(point, position, modifiers, projection, stage);
            }
            if response.double_clicked() {
                self.double_click(point, projection, stage);
            } else if response.clicked() && !space {
                self.click(point, position, modifiers, projection, stage);
            }
        }
        if response.secondary_clicked()
            && let Some(position) = response.interact_pointer_pos()
        {
            Self::select_for_menu(projection.to_canvas(position), projection, stage.editor);
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.finish_drag(stage);
        }
        self.show_cursor(ui, response, projection, stage, space);
    }

    fn reach(projection: &Projection) -> f32 {
        REACH / projection.zoom
    }

    fn snapper(moving: &[Id], stage: &Stage<'_>, modifiers: Modifiers) -> Option<Snapper> {
        let board = stage.editor.board()?;
        let options = stage.options;
        Some(Snapper::new(
            stage.editor.document(),
            board,
            moving,
            options.grid.then_some(options.grid_size.max(1.0)),
            options.snapping && !modifiers.ctrl,
        ))
    }

    fn start_drag(
        &mut self,
        origin: Pos2,
        modifiers: Modifiers,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) -> Option<Drag> {
        let from = projection.to_canvas(origin);
        if stage.options.rulers
            && let Some(direction) = rulers::ruler_at(projection.area, origin)
        {
            return Some(Drag::Guide {
                existing: None,
                direction,
            });
        }
        match self.tool {
            Tool::Select => {}
            Tool::Hand => return Some(Drag::Pan),
            Tool::Pen => {
                self.press_pen(from, projection, stage.editor);
                return Some(Drag::PenHandle);
            }
            tool => {
                let to = from;
                return Some(Drag::Draw { tool, from, to });
            }
        }
        if let Some(drag) = self.press_path(origin, projection, stage.editor) {
            return Some(Drag::Path(drag));
        }
        self.start_selection_drag(origin, from, modifiers, projection, stage)
    }

    fn start_selection_drag(
        &mut self,
        origin: Pos2,
        from: Point,
        modifiers: Modifiers,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) -> Option<Drag> {
        let editor = &mut *stage.editor;
        let is_design = stage.mode == Mode::Design;
        if !is_design && let Some(node) = editor.single() {
            let source = node.id;
            if super::wires::knob(editor.document(), source, projection)
                .is_some_and(|knob| knob.distance(origin) < 10.0)
            {
                return Some(Drag::Connect { source, to: from });
            }
        }
        if is_design && let Some(handle) = overlay::handle_at(editor, projection, origin) {
            return Self::start_handle_drag(handle, from, modifiers, stage);
        }
        if stage.options.rulers
            && is_design
            && let Some((board, index, direction)) = rulers::guide_at(editor, projection, origin)
        {
            return Some(Drag::Guide {
                existing: Some((board, index)),
                direction,
            });
        }

        let boards = editor.boards();
        let board = boards.iter().rev().find(|b| b.bounds.contains(from));
        let under = board.map_or(Vec::new(), |board| {
            hit::nodes_at(board, from, Self::reach(projection))
        });
        if !under.is_empty() && !modifiers.shift {
            if !under.iter().any(|id| editor.is_selected(*id)) {
                let picked = if modifiers.command {
                    under.last().copied()
                } else {
                    hit::pick(editor.document(), &under, editor.selection())
                };
                editor.select(picked.into_iter().collect());
            }
            let ids = editor.unlocked_selection();
            if !is_design || ids.is_empty() {
                return None;
            }
            let bounds = ops::canvas_union(editor.document(), &ids)?;
            let snapper = Self::snapper(&ids, stage, Modifiers::NONE)?;
            return Some(Drag::Move {
                ids,
                from,
                bounds,
                snapper,
            });
        }
        if let Some(board) = overlay::title_at(&boards, projection, origin) {
            editor.select_board(board.id);
            return is_design.then_some(Drag::MoveBoard {
                id: board.id,
                from,
                bounds: board.bounds,
            });
        }
        let keep = if modifiers.shift {
            editor.selection().to_vec()
        } else {
            editor.deselect();
            Vec::new()
        };
        if let Some(board) = board
            && keep.is_empty()
        {
            editor.select_board(board.id);
        }
        Some(Drag::Marquee {
            from,
            to: from,
            keep,
        })
    }

    fn start_handle_drag(
        handle: Handle,
        from: Point,
        modifiers: Modifiers,
        stage: &Stage<'_>,
    ) -> Option<Drag> {
        let editor = &stage.editor;
        let ids = editor.unlocked_selection();
        let handle = match handle {
            Handle::Rotate => {
                let center = Frame::of(editor.document(), &ids)?.center();
                return Some(Drag::Rotate { ids, center, from });
            }
            Handle::Resize(handle) => handle,
        };
        if editor.selection().is_empty() {
            let board = editor.board()?;
            return Some(Drag::ResizeBoard {
                id: board.id,
                handle,
                from,
                bounds: board.bounds,
            });
        }
        let frame = Frame::of(editor.document(), &ids)?;
        let snapper = Self::snapper(&ids, stage, modifiers)?;
        if let Some(node) = editor.single()
            && node.kind == NodeKind::Line
        {
            let is_start = handle[0] < 0;
            return Some(Drag::LineEnd {
                id: node.id,
                fixed: frame.handle([if is_start { 1 } else { -1 }, 0]),
                is_start,
                snapper,
            });
        }
        let drag = ResizeDrag {
            ids,
            handle,
            // Measured from the handle itself, so its edge lands on the grid.
            from: frame.handle(handle),
            frame,
        };
        Some(Drag::Resize(drag, snapper))
    }
}
