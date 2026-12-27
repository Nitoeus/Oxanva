//! One row of the layer tree.

use super::tree::drop_nodes;
use super::*;

impl LayersPanel {
    pub(super) fn row(&mut self, ui: &mut Ui, shared: &mut Shared<'_>, row: &Row) {
        let palette = shared.palette;
        let size = vec2(ui.available_width(), ROW);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let is_selected = is_selected(shared, row);
        let inner = row_background(rect);
        let id = UiId::unique(("layer", row.id));
        let is_hovered = response.hovered() && !is_selected;
        let hover = motion::toggle(ui.ctx(), id, is_hovered, motion::QUICK);
        let fill = palette.hover.gamma_multiply(0.7 * hover);
        ui.painter().rect_filled(inner, RADIUS, fill);
        let select = motion::toggle(ui.ctx(), id.with("on"), is_selected, motion::NORMAL);
        let color = palette.text.lerp_to_gamma(palette.on_select, select);
        let weak = palette.muted.lerp_to_gamma(palette.on_select, select);
        let is_faded = row.node.as_ref().is_some_and(|node| !node.visible);
        let fade = if is_faded { 0.5 } else { 1.0 };
        let (color, weak) = (color.gamma_multiply(fade), weak.gamma_multiply(fade));

        let mut x = inner.left() + 4.0 + row.depth as f32 * INDENT;
        let small =
            |x: f32| Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0));
        if let Some(is_open) = row.is_open {
            let toggle = small(x);
            let turn = motion::toggle(ui.ctx(), id.with("open"), is_open, motion::NORMAL);
            let angle = turn * std::f32::consts::FRAC_PI_2;
            Icon::ChevronRight.paint_turned(ui.painter(), toggle, weak, angle);
            let id = ui.scope_id().with(("toggle", row.id));
            if ui
                .interact(toggle.expand(3.0), id, Sense::click())
                .clicked()
            {
                let set = if row.node.is_some() {
                    &mut self.expanded
                } else {
                    &mut self.collapsed
                };
                if !set.remove(&row.id) {
                    set.insert(row.id);
                }
            }
        }
        x += 16.0;
        let icon = row.node.as_ref().map_or(Icon::Artboard, |n| node_icon(n));
        icon.paint(ui.painter(), small(x), weak);
        x += 20.0;

        let buttons = if row.node.is_some() { 48.0 } else { 0.0 };
        let mut name_rect = inner;
        name_rect.min.x = x;
        name_rect.max.x -= buttons;
        if self.renaming.as_ref().is_some_and(|(id, _)| *id == row.id) {
            self.rename_field(ui, shared, name_rect);
        } else {
            let font = TextStyle::Body.resolve(ui.style());
            clipped_text(ui, name_rect, row.name.replace('\n', " "), font, color);
        }
        if let Some(node) = &row.node {
            let show = response.contains_pointer() || node.locked || !node.visible;
            let mut links = shared.editor.document().links.iter();
            if links.any(|link| link.source == node.id) && !show {
                let place = small(inner.right() - 20.0);
                Icon::Link.paint(ui.painter(), place, color.gamma_multiply(0.7));
            }
            if show {
                Self::row_buttons(ui, shared, node, inner);
            }
        }
        self.row_input(ui, shared, row, &response, rect);
    }

    pub(super) fn row_buttons(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node, rect: Rect) {
        let builder = UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center));
        let palette = shared.palette;
        let strings = shared.strings;
        ui.scope_builder(builder, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let icon = if node.visible {
                Icon::Eye
            } else {
                Icon::EyeOff
            };
            let id = node.id;
            if icon_button_sized(ui, &palette, icon, strings.show_hide, false, true, 22.0).clicked()
            {
                shared.editor.edit(|document| {
                    if let Some(node) = document.node_mut(id) {
                        node.visible = !node.visible;
                    }
                });
            }
            let icon = if node.locked {
                Icon::Lock
            } else {
                Icon::Unlock
            };
            if icon_button_sized(ui, &palette, icon, strings.lock_unlock, false, true, 22.0)
                .clicked()
            {
                shared.editor.edit(|document| {
                    if let Some(node) = document.node_mut(id) {
                        node.locked = !node.locked;
                    }
                });
            }
        });
    }

    pub(super) fn rename_field(&mut self, ui: &mut Ui, shared: &mut Shared<'_>, rect: Rect) {
        let Some((id, name)) = &mut self.renaming else {
            return;
        };
        let response = ui.put(rect, TextEdit::singleline(name).margin(vec2(4.0, 2.0)));
        if !response.has_focus() && !response.lost_focus() {
            response.request_focus();
        }
        if response.lost_focus() {
            let (id, name) = (*id, name.trim().to_owned());
            let is_cancelled = ui.input(|i| i.key_pressed(Key::Escape));
            if !is_cancelled && !name.is_empty() {
                rename(shared, id, name);
            }
            self.renaming = None;
        }
    }

    pub(super) fn row_input(
        &mut self,
        ui: &Ui,
        shared: &mut Shared<'_>,
        row: &Row,
        response: &Response,
        rect: Rect,
    ) {
        let editor = &mut *shared.editor;
        if response.double_clicked() {
            self.renaming = Some((row.id, row.name.clone()));
        } else if response.clicked() || response.secondary_clicked() {
            let is_menu = response.secondary_clicked();
            let modifiers = ui.input(|i| i.modifiers);
            if row.node.is_none() {
                editor.select_board(row.id);
            } else if modifiers.command || modifiers.shift {
                editor.toggle(row.id);
            } else if !(is_menu && editor.is_selected(row.id)) {
                editor.select(vec![row.id]);
            }
            // Do not scroll to what was just clicked.
            self.revealed = editor.selection().to_vec();
        }
        if row.node.is_some() {
            response.context_menu(|ui| menu::commands(ui, shared, &menu::ITEM));
        }

        let editor = &mut *shared.editor;
        if row.node.is_some() && response.drag_started() {
            let ids = if editor.is_selected(row.id) {
                editor.selection().to_vec()
            } else {
                vec![row.id]
            };
            response.dnd_set_drag_payload(Dragged(ids));
        }
        if response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let can_contain = match &row.node {
            None => true,
            Some(node) => matches!(node.kind, NodeKind::Group { .. }),
        };
        let part = (pointer.y - rect.top()) / rect.height();
        let place = match (&row.node, can_contain) {
            (None, _) => Drop::Into,
            (_, true) if (0.3..0.7).contains(&part) => Drop::Into,
            _ if part < 0.5 => Drop::Above,
            _ => Drop::Below,
        };
        if response.dnd_hover_payload::<Dragged>().is_some() {
            let stroke = Stroke::new(2.0, shared.palette.accent);
            let painter = ui.painter();
            match place {
                Drop::Above => painter.hline(rect.x_range(), rect.top() + 1.0, stroke),
                Drop::Below => painter.hline(rect.x_range(), rect.bottom() - 1.0, stroke),
                Drop::Into => {
                    let kind = eframe::egui::StrokeKind::Inside;
                    painter.rect_stroke(rect, RADIUS, stroke, kind)
                }
            };
        }
        if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
            let ids = dragged.0.clone();
            shared
                .editor
                .edit(|document| drop_nodes(document, &ids, row.id, place));
        }
    }
}

pub(super) fn rename(shared: &mut Shared<'_>, id: Id, name: String) {
    shared.editor.edit(|document| {
        if let Some(node) = document.node_mut(id) {
            node.name = name;
        } else if let Some(board) = document.board_mut(id) {
            board.name = name;
        }
    });
}
