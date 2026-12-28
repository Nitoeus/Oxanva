//! The most common commands, right next to what is selected.

use eframe::egui::{Align2, Area, Context, Frame, Id, Order, Rect, pos2, vec2};

use crate::editor::Command;

use super::Shared;
use super::icons::Icon;
use super::widgets::{ICON_BUTTON, icon_button};

const BUTTONS: [(Icon, Command); 4] = [
    (Icon::Duplicate, Command::Duplicate),
    (Icon::Component, Command::CreateComponent),
    (Icon::FitSelection, Command::ZoomSelection),
    (Icon::Trash, Command::Delete),
];
const PADDING: f32 = 4.0;
/// Room below the selection for its handles and its size.
const BELOW: f32 = 46.0;
const ABOVE: f32 = 26.0;

/// Shows the bar below `selection`, or above it if there is no room.
pub fn show(ctx: &Context, shared: &mut Shared<'_>, selection: Rect, area: Rect) {
    let count = BUTTONS.len() as f32;
    let height = ICON_BUTTON + 2.0 * PADDING;
    let width = count * ICON_BUTTON + (count + 1.0) * PADDING;
    let free = area.shrink(8.0);
    if !area.intersects(selection) || free.width() < width || free.height() < height {
        return;
    }
    let below = selection.bottom() + BELOW;
    let above = selection.top() - ABOVE - height;
    let y = if below + height <= free.bottom() || above < free.top() {
        below.clamp(free.top(), free.bottom() - height)
    } else {
        above
    };
    let half = width / 2.0;
    let x = selection.center().x;
    let x = x.clamp(free.left() + half, free.right() - half);

    let visuals = &ctx.global_style().visuals;
    let frame = Frame::new()
        .fill(shared.palette.raised)
        .stroke(visuals.window_stroke)
        .shadow(visuals.popup_shadow)
        .corner_radius(10)
        .inner_margin(PADDING);
    let bar = Area::new(Id::unique("quick bar"))
        .order(Order::Middle)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(x.round(), y.round()));
    bar.show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(PADDING, 0.0);
                for (icon, command) in BUTTONS {
                    let name = shared.strings.command(command);
                    let enabled = shared.editor.is_available(command);
                    if icon_button(ui, &shared.palette, icon, name, false, enabled).clicked() {
                        shared.commands.push(command);
                    }
                }
            });
        });
    });
}
