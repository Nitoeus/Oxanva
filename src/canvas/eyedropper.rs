//! Picking colors from artboards.

use eframe::egui::{Align2, CursorIcon, Painter, Pos2, Rect, Response, Ui, Vec2, vec2};

use crate::editor::Editor;
use crate::model::Color;
use crate::ui::color_button::color32;
use crate::ui::eyedropper;

use super::{Canvas, Projection, Stage, Tool};

impl Canvas {
    /// Switches to the tool when a color button has asked for it.
    pub(super) fn answer_request(&mut self, ui: &Ui, editor: &mut Editor) {
        if let Some(button) = eyedropper::take_request(ui.ctx()) {
            if self.is_typing() {
                // The color may be for the selected letters.
                self.tool = Tool::Eyedropper;
            } else {
                self.set_tool(Tool::Eyedropper, editor);
            }
            self.picking_for = Some(button);
        }
    }

    fn color_under(
        &self,
        editor: &Editor,
        projection: &Projection,
        position: Pos2,
    ) -> Option<Color> {
        let point = projection.to_canvas(position);
        let scale = projection.scale();
        self.cache
            .color_at(editor.document(), &editor.boards(), point, scale)
    }

    pub(super) fn pick_color(
        &mut self,
        ui: &Ui,
        response: &Response,
        projection: &Projection,
        stage: &mut Stage<'_>,
    ) {
        if response.hovered() {
            Self::set_cursor(ui, CursorIcon::Crosshair);
        }
        let is_done = response.clicked() || response.drag_stopped();
        let Some(position) = response.interact_pointer_pos().filter(|_| is_done) else {
            return;
        };
        let Some(color) = self.color_under(stage.editor, projection, position) else {
            return;
        };
        let editor = &mut *stage.editor;
        if let Some(button) = self.picking_for.take() {
            eyedropper::deliver(ui.ctx(), button, color);
        } else if editor.selection().is_empty() {
            ui.ctx().copy_text(color.hex());
        } else {
            editor.set_color(color, None);
        }
        self.tool = Tool::Select;
    }

    /// Shows the color under the pointer next to it.
    pub(super) fn paint_eyedropper(
        &self,
        painter: &Painter,
        projection: &Projection,
        stage: &Stage<'_>,
        response: &Response,
    ) {
        let position = response
            .hover_pos()
            .filter(|_| self.tool == Tool::Eyedropper);
        let Some(position) = position else {
            return;
        };
        let Some(color) = self.color_under(stage.editor, projection, position) else {
            return;
        };
        let palette = &stage.palette;
        let card = Rect::from_min_size(position + vec2(16.0, 16.0), vec2(96.0, 32.0));
        painter.rect_filled(card, 8.0, palette.panel);
        let swatch = Rect::from_min_size(card.min + vec2(6.0, 6.0), Vec2::splat(20.0));
        painter.rect_filled(swatch, 5.0, color32(color));
        let font = eframe::egui::FontId::monospace(12.0);
        let at = swatch.right_center() + vec2(8.0, 0.0);
        painter.text(at, Align2::LEFT_CENTER, color.hex(), font, palette.text);
    }
}
