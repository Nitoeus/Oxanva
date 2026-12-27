//! The layer tree with search, renaming and drag and drop.

mod tree;

mod row;

use std::collections::HashSet;
use std::sync::Arc;

use eframe::egui::{
    Align, CursorIcon, Id as UiId, Key, Layout, Rect, Response, ScrollArea, Sense, Stroke,
    TextEdit, TextStyle, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::model::{Document, GroupLayout, Id, Node, NodeKind};
use crate::ops::components;

use super::Shared;
use super::icons::Icon;
use super::theme::RADIUS;
use super::widgets::{clipped_text, empty, icon_button_sized};
use super::{menu, motion};

use tree::find;

const ROW: f32 = 28.0;
const INDENT: f32 = 14.0;
const SEARCH: f32 = 30.0;

#[derive(Default)]
pub struct LayersPanel {
    search: String,
    /// Groups that show their children.
    expanded: HashSet<Id>,
    /// Artboards that hide theirs.
    collapsed: HashSet<Id>,
    renaming: Option<(Id, String)>,
    /// The selection that was last scrolled to.
    revealed: Vec<Id>,
}

struct Row {
    id: Id,
    depth: usize,
    /// `None` for artboards.
    node: Option<Arc<Node>>,
    name: String,
    /// `None` if there is nothing to expand.
    is_open: Option<bool>,
}

/// Nodes being dragged to another place in the tree.
struct Dragged(Vec<Id>);

#[derive(Clone, Copy)]
enum Drop {
    Above,
    Below,
    Into,
}

impl LayersPanel {
    pub fn show(&mut self, ui: &mut Ui, shared: &mut Shared<'_>) {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let width = ui.available_width() - 8.0;
            let margin = eframe::egui::Margin {
                left: 30,
                right: 8,
                top: 6,
                bottom: 6,
            };
            let search = TextEdit::singleline(&mut self.search)
                .hint_text(shared.strings.search_layers)
                .margin(margin);
            let rect = ui.add_sized(vec2(width, SEARCH), search).rect;
            let place = pos2(rect.left() + 17.0, rect.center().y);
            let place = Rect::from_center_size(place, Vec2::splat(14.0));
            Icon::Search.paint(ui.painter(), place, shared.palette.muted);
        });
        let scroll_to = self.reveal_selection(shared);
        let rows = self.rows(shared);
        if rows.is_empty() {
            empty(ui, Icon::Stack, shared.strings.no_layers);
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut area = ScrollArea::vertical().auto_shrink(false);
        if let Some(index) = scroll_to
            .and_then(|id| rows.iter().position(|row| row.id == id))
            .filter(|_| ui.available_height() > ROW * 3.0)
        {
            let target = index as f32 * ROW - ui.available_height() / 2.0;
            area = area.vertical_scroll_offset(target.max(0.0));
        }
        area.show_rows(ui, ROW, rows.len(), |ui, range| {
            highlight(ui, shared, &rows, range.start);
            for row in &rows[range] {
                self.row(ui, shared, row);
            }
        });
    }

    /// Opens the groups around a new selection and returns what to scroll to.
    fn reveal_selection(&mut self, shared: &Shared<'_>) -> Option<Id> {
        let editor = &shared.editor;
        if self.revealed == editor.selection() {
            return None;
        }
        self.revealed = editor.selection().to_vec();
        let id = *self.revealed.last()?;
        let mut container = editor.document().container_of(id);
        while let Some(parent) = container {
            self.collapsed.remove(&parent);
            self.expanded.insert(parent);
            container = editor.document().container_of(parent);
        }
        Some(id)
    }

    fn rows(&self, shared: &Shared<'_>) -> Vec<Row> {
        let editor = &shared.editor;
        let search = self.search.trim().to_lowercase();
        let mut rows = Vec::new();
        for board in editor.boards() {
            let is_open = !self.collapsed.contains(&board.id);
            let component = editor.component().and_then(|id| {
                let component = editor.document().component(id)?;
                component.states.iter().find(|s| s.board.id == board.id)
            });
            let name = component.map_or(board.name.clone(), |state| shared.strings.state_of(state));
            rows.push(Row {
                id: board.id,
                depth: 0,
                node: None,
                name,
                is_open: Some(is_open),
            });
            if !search.is_empty() {
                find(&board.nodes, &search, &mut rows);
            } else if is_open {
                self.add_rows(&board.nodes, 1, &mut rows);
            }
        }
        rows
    }

    fn add_rows(&self, nodes: &[Arc<Node>], depth: usize, rows: &mut Vec<Row>) {
        // The top item comes first, as on the canvas.
        for node in nodes.iter().rev() {
            let has_children = !node.children().is_empty();
            let is_open = self.expanded.contains(&node.id);
            rows.push(Row {
                id: node.id,
                depth,
                node: Some(Arc::clone(node)),
                name: node.name.clone(),
                is_open: has_children.then_some(is_open),
            });
            if has_children && is_open {
                self.add_rows(node.children(), depth + 1, rows);
            }
        }
    }
}

fn is_selected(shared: &Shared<'_>, row: &Row) -> bool {
    let editor = &shared.editor;
    match row.node {
        Some(_) => editor.is_selected(row.id),
        None => editor.selection().is_empty() && editor.board_id() == Some(row.id),
    }
}

fn row_background(row: Rect) -> Rect {
    row.shrink2(vec2(6.0, 1.0))
}

/// Paints what is behind the selected rows. For a single one, it slides there
/// from the one before.
fn highlight(ui: &Ui, shared: &Shared<'_>, rows: &[Row], first: usize) {
    let color = shared.palette.select;
    // The rows that are not visible count too, so that the way is right.
    let origin = ui.max_rect().min - vec2(0.0, first as f32 * ROW);
    let size = vec2(ui.available_width(), ROW);
    let mut selected = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| is_selected(shared, row))
        .map(|(index, row)| {
            let place = pos2(0.0, index as f32 * ROW);
            (row.id, row_background(Rect::from_min_size(place, size)))
        });
    let (Some((id, place)), next) = (selected.next(), selected.next()) else {
        return;
    };
    let origin = origin.to_vec2();
    let moving = motion::slide(ui.ctx(), UiId::unique("selected layer"), id, place);
    let shown = if next.is_none() { moving } else { place };
    for place in std::iter::once(shown)
        .chain(next.map(|(_, place)| place))
        .chain(selected.map(|(_, place)| place))
    {
        let place = place.translate(origin);
        if ui.is_rect_visible(place) {
            ui.painter().rect_filled(place, RADIUS, color);
        }
    }
}

fn node_icon(node: &Node) -> Icon {
    match &node.kind {
        NodeKind::Rectangle { .. } => Icon::Rectangle,
        NodeKind::Ellipse { .. } => Icon::Ellipse,
        NodeKind::Star { .. } => Icon::Star,
        NodeKind::Polygon { .. } => Icon::Polygon,
        NodeKind::Line => Icon::Line,
        NodeKind::Path { .. } => Icon::Pen,
        NodeKind::Text(_) => Icon::Text,
        NodeKind::Image(_) => Icon::Image,
        NodeKind::Instance { .. } => Icon::Instance,
        NodeKind::Group { mask: true, .. } if node.scroll.is_on() => Icon::ScrollArea,
        NodeKind::Group { mask: true, .. } => Icon::Mask,
        NodeKind::Group { layout, .. } => match layout {
            GroupLayout::Free => Icon::Group,
            GroupLayout::Stack { .. } => Icon::Stack,
            GroupLayout::Repeat { .. } => Icon::Repeat,
        },
    }
}

#[cfg(test)]
mod tests;
