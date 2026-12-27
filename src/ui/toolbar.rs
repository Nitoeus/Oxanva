//! The tools on the left edge.

use eframe::egui::{Sense, Shape, Ui, Vec2};

use crate::canvas::Tool;
use crate::editor::Command;
use crate::i18n::Strings;

use super::icons::Icon;
use super::motion;
use super::shortcuts::TOOLS;
use super::theme::{Palette, RADIUS};
use super::widgets::{icon_button_sized, named, paint_button_icon};

pub const WIDTH: f32 = 48.0;
const BUTTON: f32 = 34.0;

fn icon(tool: Tool) -> Icon {
    match tool {
        Tool::Select => Icon::Select,
        Tool::Rectangle => Icon::Rectangle,
        Tool::Ellipse => Icon::Ellipse,
        Tool::Polygon => Icon::Polygon,
        Tool::Star => Icon::Star,
        Tool::Line => Icon::Line,
        Tool::Pen => Icon::Pen,
        Tool::Text => Icon::Text,
        Tool::Eyedropper => Icon::Eyedropper,
        Tool::Artboard => Icon::Artboard,
        Tool::Hand => Icon::Hand,
    }
}

/// Returns the tool that was clicked.
pub fn show(
    ui: &mut Ui,
    palette: &Palette,
    strings: &'static Strings,
    active: Tool,
    can_draw: bool,
    commands: &mut Vec<Command>,
) -> Option<Tool> {
    let mut clicked = None;
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        // The highlight goes below the icons, but its place is known later.
        let highlight = ui.painter().add(Shape::Noop);
        let origin = ui.max_rect().min.to_vec2();
        for (index, (tool, key)) in TOOLS.into_iter().enumerate() {
            let enabled = can_draw || matches!(tool, Tool::Select | Tool::Artboard | Tool::Hand);
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), sense);
            if response.clicked() {
                clicked = Some(tool);
            }
            let is_active = tool == active;
            if is_active {
                let id = ui.scope_id().with("active tool");
                let target = rect.translate(-origin);
                let place = motion::slide(ui.ctx(), id, index as u64, target).translate(origin);
                let shape = Shape::rect_filled(place, RADIUS + 1, palette.select);
                ui.painter().set(highlight, shape);
            }
            let id = response.id.with("active");
            let select = motion::toggle(ui.ctx(), id, is_active, motion::NORMAL);
            let hover = if enabled {
                motion::hover(&response)
            } else {
                0.0
            };
            let fill = palette.hover.gamma_multiply(hover * (1.0 - select));
            ui.painter().rect_filled(rect, RADIUS + 1, fill);
            paint_button_icon(ui, palette, icon(tool), rect, [hover, select], enabled);
            let name = strings.tool(tool);
            named(&response, name, enabled);
            response.on_hover_text(format!("{name} ({})", key.name()));
        }
        let name = strings.place_image;
        if icon_button_sized(ui, palette, Icon::Image, name, false, can_draw, BUTTON).clicked() {
            commands.push(Command::PlaceImage);
        }
    });
    clicked
}
