//! Shared colors, styles and components.

mod styles;

use eframe::egui::{Rect, ScrollArea, Sense, TextStyle, Ui, Vec2, pos2, vec2};

use crate::model::Id;
use crate::ops::components;

use super::Shared;
use super::icons::Icon;
use super::theme::RADIUS;
use super::widgets::{clipped_text, section};
use super::{menu, motion};

/// A component being dragged onto the canvas.
pub struct DraggedComponent(pub Id);

/// Something the panel wants to happen outside of it.
pub enum AssetEvent {
    /// Show a component's states on the canvas.
    OpenComponent(Id),
}

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>) -> Option<AssetEvent> {
    let mut event = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let strings = shared.strings;
        section(ui, "colors", strings.colors, |ui| {
            styles::colors(ui, shared)
        });
        section(ui, "text_styles", strings.text_styles, |ui| {
            styles::text_styles(ui, shared);
        });
        section(ui, "effect_styles", strings.effect_styles, |ui| {
            styles::effect_styles(ui, shared);
        });
        section(ui, "components", strings.components, |ui| {
            event = component_list(ui, shared);
        });
    });
    event
}

fn component_list(ui: &mut Ui, shared: &mut Shared<'_>) -> Option<AssetEvent> {
    let strings = shared.strings;
    let palette = shared.palette;
    let document = shared.editor.document().clone();
    let mut event = None;
    if document.components.is_empty() {
        ui.weak(strings.components_hint);
    }
    for component in &document.components {
        let is_open = shared.editor.component() == Some(component.id);
        let size = vec2(ui.available_width(), 32.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = ui.scope_id().with(("component", component.id));
        let response = ui
            .interact(rect, id, Sense::click_and_drag())
            .on_hover_text(strings.component_tip);
        let hover = motion::hover(&response);
        let (fill, color) = if is_open {
            (palette.select, palette.on_select)
        } else {
            let fill = palette.control.lerp_to_gamma(palette.hover, hover);
            (fill, palette.text)
        };
        ui.painter().rect_filled(rect, RADIUS, fill);
        let icon = pos2(rect.left() + 17.0, rect.center().y);
        let icon = Rect::from_center_size(icon, Vec2::splat(15.0));
        Icon::Component.paint(ui.painter(), icon, palette.accent);
        let mut name = rect.shrink2(vec2(8.0, 0.0));
        name.min.x = icon.right() + 8.0;
        let font = TextStyle::Body.resolve(ui.style());
        clipped_text(ui, name, component.name.clone(), font, color);
        if response.drag_started() {
            response.dnd_set_drag_payload(DraggedComponent(component.id));
        }
        if response.double_clicked() {
            event = Some(AssetEvent::OpenComponent(component.id));
        } else if response.clicked() && shared.editor.component().is_none() {
            shared.editor.add_instance(component.id, None);
        }
        response.context_menu(|ui| {
            if menu::item(ui, Icon::Pen, strings.edit_component).clicked() {
                event = Some(AssetEvent::OpenComponent(component.id));
            }
            if menu::item(ui, Icon::Trash, strings.remove).clicked() {
                shared.editor.edit(|d| components::delete(d, component.id));
            }
        });
    }
    event
}
