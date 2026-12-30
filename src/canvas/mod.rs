//! The infinite canvas: navigation, drawing tools and direct manipulation.

mod cache;
mod eyedropper;
mod hit;
mod input;
mod marks;
mod navigate;
mod overlay;
mod path_edit;
mod rulers;
mod snap;
mod text_edit;
mod transform;
mod view;
mod wires;

pub use cache::{Look, NodeCache};
pub use transform::normalized_angle;
use view::Flight;
pub use view::{Projection, View};
pub use wires::{add_link, default_action};

use std::sync::Arc;

use eframe::egui::{CursorIcon, Key, Pos2, Rect, Response, Sense, Ui, Vec2};
use serde::{Deserialize, Serialize};

use crate::editor::Editor;
use crate::i18n::Strings;
use crate::model::{Artboard, Bounds, Contour, Document, Id};
use crate::ui::theme::Palette;

use input::Drag;
use marks::Marks;
use path_edit::PathEdit;
use snap::Hint;
use text_edit::TextEditing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Line,
    Pen,
    Text,
    Eyedropper,
    Artboard,
    Hand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Design,
    Prototype,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewOptions {
    pub grid: bool,
    pub grid_size: f32,
    pub rulers: bool,
    pub snapping: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            grid: false,
            grid_size: 8.0,
            rulers: true,
            snapping: true,
        }
    }
}

/// What the canvas works on during one frame.
pub struct Stage<'a> {
    pub editor: &'a mut Editor,
    pub options: &'a ViewOptions,
    pub mode: Mode,
    pub palette: Palette,
    pub strings: &'static Strings,
}

/// Seconds without a view change after which pictures are painted sharp again.
const SETTLE_TIME: f64 = 0.12;

pub struct Canvas {
    pub view: View,
    tool: Tool,
    cache: NodeCache,
    drag: Option<Drag>,
    hints: Vec<Hint>,
    /// Points of the path that the pen is drawing, in canvas coordinates.
    pen: Option<Contour>,
    path_edit: Option<PathEdit>,
    text_edit: Option<TextEditing>,
    /// The color button that the eyedropper works for.
    picking_for: Option<eframe::egui::Id>,
    /// Content to bring into view as soon as the size of the area is known.
    fit: Option<Bounds>,
    flight: Option<Flight>,
    last_view_change: f64,
    /// Screen area of the last frame.
    size: Vec2,
    projection: Option<Projection>,
    marks: Marks,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            view: View::default(),
            tool: Tool::Select,
            cache: NodeCache::default(),
            drag: None,
            hints: Vec::new(),
            pen: None,
            path_edit: None,
            text_edit: None,
            picking_for: None,
            fit: None,
            flight: None,
            last_view_change: f64::MIN,
            size: Vec2::ZERO,
            projection: None,
            marks: Marks::default(),
        }
    }
}

impl Canvas {
    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn set_tool(&mut self, tool: Tool, editor: &mut Editor) {
        self.finish_pen(editor, false);
        self.finish_text(editor);
        self.path_edit = None;
        self.picking_for = None;
        self.tool = tool;
    }

    /// Whether text on the canvas is being typed.
    pub fn is_typing(&self) -> bool {
        self.text_edit.is_some()
    }

    pub fn is_editing_path(&self) -> bool {
        self.path_edit.is_some()
    }

    /// Stops tools that work on items of the page that was shown before.
    pub fn leave_page(&mut self, editor: &mut Editor) {
        self.pen = None;
        self.path_edit = None;
        self.text_edit = None;
        editor.set_letters(None);
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The canvas point under a screen position, if that is on the canvas.
    pub fn point_at(&self, position: Pos2) -> Option<[f32; 2]> {
        let projection = self.projection.filter(|p| p.area.contains(position))?;
        Some(projection.to_canvas(position))
    }

    /// Where the canvas was in the last frame.
    pub fn area(&self) -> Option<Rect> {
        self.projection.map(|projection| projection.area)
    }

    /// Outlines artboards and nodes for a moment, because an AI changed them.
    pub fn mark(&mut self, ids: Vec<Id>, now: f64) {
        self.marks.add(ids, now);
    }

    #[cfg(test)]
    pub fn marked(&self) -> Vec<Id> {
        self.marks.ids()
    }

    /// Forgets everything that belongs to the project that was open before.
    pub fn reset(&mut self, editor: &Editor) {
        *self = Self::default();
        let boards = editor.boards();
        self.fit = Bounds::union_all(boards.iter().map(|board| board.bounds));
    }

    /// Keys that mean something special while a tool is busy. Returns whether
    /// the key was used.
    pub fn handle_key(&mut self, key: Key, editor: &mut Editor) -> bool {
        match key {
            Key::Escape if self.drag.is_some() => {
                self.drag = None;
                self.hints.clear();
                editor.cancel_gesture();
            }
            Key::Escape | Key::Enter if self.pen.is_some() => self.finish_pen(editor, false),
            Key::Escape | Key::Enter if self.path_edit.is_some() => self.path_edit = None,
            Key::Escape if self.tool != Tool::Select => self.set_tool(Tool::Select, editor),
            Key::Enter if self.edit_single(editor) => {}
            Key::Delete | Key::Backspace if self.pen.is_some() => self.remove_last_pen_point(),
            Key::Delete | Key::Backspace if self.path_edit.is_some() => {
                self.remove_path_point(editor);
            }
            _ => return false,
        }
        true
    }

    /// Undo first takes back points of a path that is still being drawn.
    pub fn undo_inside_tool(&mut self) -> bool {
        let is_drawing = self.pen.is_some();
        self.remove_last_pen_point();
        is_drawing
    }

    pub fn show(&mut self, ui: &mut Ui, mut stage: Stage<'_>) -> Response {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        self.size = response.rect.size();
        self.answer_request(ui, stage.editor);
        self.fly(ui);
        self.navigate(ui, &response);
        let points = ui.ctx().pixels_per_point();
        let projection = self.view.projection(response.rect, points);
        self.projection = Some(projection);
        if stage.mode == Mode::Prototype && self.tool != Tool::Hand {
            self.tool = Tool::Select;
        }
        self.interact(ui, &response, &projection, &mut stage);

        painter.rect_filled(response.rect, 0.0, stage.palette.canvas);
        self.cache.begin_frame();
        let since_change = ui.input(|i| i.time) - self.last_view_change;
        let look = Look {
            moving: since_change < SETTLE_TIME || self.drag.is_some(),
            opacity: 1.0,
        };
        let (document, boards) = self.shown(stage.editor);
        for board in &boards {
            overlay::board_backdrop(&painter, &projection, board, &stage.palette);
            self.cache
                .draw_board(&painter, &projection, &document, board, look);
        }
        if self.cache.is_behind() {
            ui.ctx().request_repaint();
        } else if since_change < SETTLE_TIME {
            ui.ctx()
                .request_repaint_after_secs((SETTLE_TIME - since_change) as f32 + 0.01);
        }

        self.marks.paint(ui, &painter, &projection, &stage);
        self.paint_overlays(&painter, &projection, &stage, &response);
        self.paint_eyedropper(&painter, &projection, &stage, &response);
        self.show_text_editor(ui, &projection, &mut stage);
        if stage.options.rulers {
            rulers::show(
                &painter,
                &projection,
                &stage,
                self.pointer(&response, &projection),
            );
        }
        response
    }

    /// The document and its boards without the text that is being typed, which
    /// the text editor shows instead.
    fn shown(&self, editor: &Editor) -> (Document, Vec<Arc<Artboard>>) {
        let mut document = Document::clone(editor.document());
        let mut boards = editor.boards();
        if let Some(id) = self.text_edit.as_ref().map(TextEditing::node) {
            if let Some(node) = document.node_mut(id) {
                node.visible = false;
            }
            for board in &mut boards {
                if let Some(changed) = document.board(board.id) {
                    *board = Arc::clone(changed);
                }
            }
        }
        (document, boards)
    }

    fn pointer(&self, response: &Response, projection: &Projection) -> Option<[f32; 2]> {
        let position = response.interact_pointer_pos().or(response.hover_pos())?;
        Some(projection.to_canvas(position))
    }

    fn set_cursor(ui: &Ui, icon: CursorIcon) {
        ui.ctx().set_cursor_icon(icon);
    }

    /// Opens the text or path editor for the selected node.
    fn edit_single(&mut self, editor: &mut Editor) -> bool {
        let Some(id) = editor.single().map(|node| node.id) else {
            return false;
        };
        self.edit_node(id, editor)
    }

    /// Starts editing a text or path node in place.
    fn edit_node(&mut self, id: Id, editor: &mut Editor) -> bool {
        use crate::model::NodeKind;
        match editor.document().node(id).map(|node| &node.kind) {
            Some(NodeKind::Text(content)) => {
                self.text_edit = Some(TextEditing::new(id, content.text.clone()));
                true
            }
            Some(NodeKind::Path { .. }) => {
                self.path_edit = Some(PathEdit::new(id));
                true
            }
            _ => false,
        }
    }
}
