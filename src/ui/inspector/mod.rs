//! The properties of whatever is selected.

mod board;
mod content;
mod effects;
mod geometry;
mod layer_row;
mod layout;
mod links;
mod paint;
mod shape;
mod text;

use eframe::egui::{Id as UiId, Response, ScrollArea, Ui};

use crate::canvas::Mode;
use crate::editor::Command;
use crate::model::{Axis, Node};
use crate::ops::arrange::Side;
use crate::ops::polygon::BooleanOp;

use super::Shared;
use super::icons::Icon;
use super::widgets::{ICON_BUTTON, Number, icon_button, section};

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, mode: Mode, fonts: &[String]) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.add_space(4.0);
        if mode == Mode::Prototype {
            links::show(ui, shared);
            return;
        }
        let first = shared.editor.selection().first().copied();
        let node = first.and_then(|id| shared.editor.document().node(id).cloned());
        let Some(node) = node else {
            board::show(ui, shared);
            return;
        };
        arrange(ui, shared);
        geometry::show(ui, shared, &node);
        content::show(ui, shared, &node, fonts);
        layout::show(ui, shared, &node);
        paint::fills(ui, shared, &node);
        paint::strokes(ui, shared, &node);
        effects::show(ui, shared, &node);
    });
}

fn arrange(ui: &mut Ui, shared: &mut Shared<'_>) {
    use Axis::{Horizontal, Vertical};
    let align = [
        (Icon::AlignLeft, Command::Align(Horizontal, Side::Start)),
        (Icon::AlignCenter, Command::Align(Horizontal, Side::Center)),
        (Icon::AlignRight, Command::Align(Horizontal, Side::End)),
        (Icon::AlignTop, Command::Align(Vertical, Side::Start)),
        (Icon::AlignMiddle, Command::Align(Vertical, Side::Center)),
        (Icon::AlignBottom, Command::Align(Vertical, Side::End)),
    ];
    let combine = [
        (Icon::DistributeHorizontal, Command::Distribute(Horizontal)),
        (Icon::DistributeVertical, Command::Distribute(Vertical)),
        (Icon::Union, Command::Boolean(BooleanOp::Union)),
        (Icon::Subtract, Command::Boolean(BooleanOp::Subtract)),
        (Icon::Intersect, Command::Boolean(BooleanOp::Intersect)),
        (Icon::Exclude, Command::Boolean(BooleanOp::Exclude)),
    ];
    let title = shared.strings.arrange;
    section(ui, "arrange", title, |ui| {
        for row in [&align[..], &combine[..]] {
            ui.horizontal(|ui| {
                let free = ui.available_width() - 6.0 * ICON_BUTTON;
                ui.spacing_mut().item_spacing.x = (free / 5.0).clamp(0.0, 12.0);
                for (icon, command) in row {
                    let name = shared.strings.command(*command);
                    let enabled = shared.editor.is_available(*command);
                    if icon_button(ui, &shared.palette, *icon, name, false, enabled).clicked() {
                        shared.commands.push(*command);
                    }
                }
            });
        }
    });
}

/// Applies a change made with a widget. Dragging or typing in the same widget
/// joins into one undo step.
fn apply(shared: &mut Shared<'_>, response: &Response, name: &str, change: impl Fn(&mut Node)) {
    if response.changed() {
        let key = UiId::unique(("inspector", name)).value();
        shared.editor.change_selected(key, change);
    }
    if response.drag_stopped() || response.lost_focus() {
        shared.editor.stop_merging();
    }
}

/// A number field that changes every selected node.
fn number(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    field: Number<'_>,
    width: f32,
    value: f32,
    change: impl Fn(&mut Node, f32),
) {
    // Labels repeat between sections, so the position tells fields apart.
    let name = format!("{}{:?}", field.label, ui.next_auto_id());
    let mut edited = value;
    let response = field.show(ui, width, &mut edited);
    apply(shared, &response, &name, |node| change(node, edited));
}

/// Changes every selected node at once, for buttons and drop-downs.
fn set(shared: &mut Shared<'_>, change: impl Fn(&mut Node)) {
    shared.editor.edit_nodes(change);
}
