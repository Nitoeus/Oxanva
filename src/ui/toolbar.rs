//! The tools on the left edge.

use eframe::egui::{Align2, FontId, Response, Sense, Shape, Ui, Vec2, pos2, vec2};

use crate::canvas::Tool;
use crate::editor::Command;
use crate::i18n::Strings;

use super::icons::Icon;
use super::motion;
use super::shortcuts::TOOLS;
use super::theme::{Palette, RADIUS};
use super::widgets::{named, paint_button_icon};

const BUTTON: f32 = 34.0;
const LABELED_BUTTON: f32 = 46.0;
const GAP: f32 = 3.0;
/// Height of a window with enough room for the names.
pub const LABELED_HEIGHT: f32 = 712.0;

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

/// The size of one button and how much of it the icon gets.
#[derive(Clone, Copy)]
struct Look {
    size: Vec2,
    is_labeled: bool,
}

/// How wide the bar is with or without names below the icons.
pub const fn width(is_labeled: bool) -> f32 {
    if is_labeled { 76.0 } else { 48.0 }
}

/// A button on the bar. `select` is how much it is highlighted.
fn button(
    ui: &Ui,
    response: &Response,
    look: Look,
    icon: Icon,
    label: &str,
    select: f32,
    enabled: bool,
) {
    let palette = Palette::of(ui.ctx());
    let hover = if enabled {
        motion::hover(response)
    } else {
        0.0
    };
    let rect = response.rect;
    let fill = palette.hover.gamma_multiply(hover * (1.0 - select));
    ui.painter().rect_filled(rect, RADIUS + 1, fill);
    let mut place = rect;
    if look.is_labeled {
        place.max.y = rect.top() + 28.0;
        let color = match enabled {
            true => palette
                .muted
                .lerp_to_gamma(palette.text, 0.35 + 0.65 * hover)
                .lerp_to_gamma(palette.on_select, select),
            false => palette.muted.gamma_multiply(0.45),
        };
        let at = pos2(rect.center().x, rect.bottom() - 11.0);
        let font = FontId::proportional(10.5);
        ui.painter()
            .text(at, Align2::CENTER_CENTER, label, font, color);
    }
    paint_button_icon(ui, &palette, icon, place, [hover, select], enabled);
}

/// Returns the tool that was clicked.
pub fn show(
    ui: &mut Ui,
    strings: &'static Strings,
    active: Tool,
    can_draw: bool,
    is_labeled: bool,
    commands: &mut Vec<Command>,
) -> Option<Tool> {
    let mut clicked = None;
    let size = if is_labeled {
        vec2(width(true) - 8.0, LABELED_BUTTON)
    } else {
        // A low window still has to show every tool.
        let count = TOOLS.len() as f32 + 1.0;
        let room = (ui.available_height() + GAP) / count - GAP;
        Vec2::splat(room.floor().clamp(24.0, BUTTON))
    };
    let look = Look { size, is_labeled };
    let sense = |enabled| {
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        }
    };
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        // The highlight goes below the icons, but its place is known later.
        let highlight = ui.painter().add(Shape::Noop);
        let origin = ui.max_rect().min.to_vec2();
        for (index, (tool, key)) in TOOLS.into_iter().enumerate() {
            let enabled = can_draw || matches!(tool, Tool::Select | Tool::Artboard | Tool::Hand);
            let (rect, response) = ui.allocate_exact_size(look.size, sense(enabled));
            if response.clicked() {
                clicked = Some(tool);
            }
            let is_active = tool == active;
            if is_active {
                let id = ui.scope_id().with("active tool");
                let target = rect.translate(-origin);
                let place = motion::slide(ui.ctx(), id, index as u64, target).translate(origin);
                let color = Palette::of(ui.ctx()).select;
                let shape = Shape::rect_filled(place, RADIUS + 1, color);
                ui.painter().set(highlight, shape);
            }
            let id = response.id.with("active");
            let select = motion::toggle(ui.ctx(), id, is_active, motion::NORMAL);
            let name = strings.tool(tool);
            button(ui, &response, look, icon(tool), name, select, enabled);
            named(&response, name, enabled);
            response.on_hover_text(format!("{name} ({})", key.name()));
        }
        let name = strings.place_image;
        let (_, response) = ui.allocate_exact_size(look.size, sense(can_draw));
        let label = strings.image;
        button(ui, &response, look, Icon::Image, label, 0.0, can_draw);
        named(&response, name, can_draw);
        if response.on_hover_text(name).clicked() {
            commands.push(Command::PlaceImage);
        }
    });
    clicked
}
