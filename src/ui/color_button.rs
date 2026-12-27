//! Buttons that show a color and open a picker.

use eframe::egui::color_picker::{Alpha, color_picker_hsva_2d};
use eframe::egui::{
    Color32, Id, Popup, PopupCloseBehavior, Rect, Response, Sense, Ui, Vec2, ecolor::Hsva, vec2,
};

use crate::i18n::Strings;
use crate::model::Color;

use super::icons::Icon;
use super::theme::RADIUS;
use super::widgets::{FIELD, named};
use super::{eyedropper, menu, motion};

pub const WIDTH: f32 = 36.0;

/// The response counts as changed when the color did.
pub fn color_button(ui: &mut Ui, strings: &'static Strings, color: &mut Color) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(WIDTH, FIELD), Sense::click());
    let inset = 1.0 - motion::hover(&response);
    paint_swatch(ui, rect.shrink(inset), *color);
    named(&response, strings.color, ui.is_enabled());
    if let Some(picked) = eyedropper::take_color(ui.ctx(), response.id) {
        *color = picked;
        response.mark_changed();
    }
    let popup = Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let is_changed = color_picker(ui, response.id, color);
            if menu::item(ui, Icon::Eyedropper, strings.pick_color).clicked() {
                eyedropper::request(ui.ctx(), response.id);
            }
            is_changed
        });
    if popup.is_some_and(|popup| popup.inner) {
        response.mark_changed();
    }
    response
}

/// The picker itself. Returns whether the color changed.
pub fn color_picker(ui: &mut Ui, id: Id, color: &mut Color) -> bool {
    // Gray has no hue and black no saturation, so remember what was chosen.
    let id = id.with("hsva");
    let known = ui.data(|data| data.get_temp::<(Color, Hsva)>(id));
    let known = known.filter(|(known, _)| known == color);
    let mut hsva = known.map_or(Hsva::from_srgba_unmultiplied(color.0), |(_, hsva)| hsva);
    ui.spacing_mut().slider_width = 220.0;
    let is_changed = color_picker_hsva_2d(ui, &mut hsva, Alpha::OnlyBlend);
    if is_changed {
        *color = Color(hsva.to_srgba_unmultiplied());
        ui.data_mut(|data| data.insert_temp(id, (*color, hsva)));
    }
    is_changed
}

pub fn color32(color: Color) -> Color32 {
    let [r, g, b, a] = color.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A rounded area in a color, with a checkered pattern shining through.
pub fn paint_swatch(ui: &Ui, rect: Rect, color: Color) {
    let painter = ui.painter();
    if color.0[3] < 255 {
        painter.rect_filled(rect, RADIUS, Color32::from_gray(200));
        let cell = rect.size() / vec2(6.0, 4.0);
        let (last_x, last_y) = (5, 3);
        for y in 0..=last_y {
            for x in 0..=last_x {
                // The corners are round.
                let is_corner = (x == 0 || x == last_x) && (y == 0 || y == last_y);
                if (x + y) % 2 == 1 && !is_corner {
                    let corner = rect.min + cell * vec2(x as f32, y as f32);
                    let size = Vec2::new(cell.x, cell.y);
                    let gray = Color32::from_gray(140);
                    painter.rect_filled(Rect::from_min_size(corner, size), 0.0, gray);
                }
            }
        }
    }
    painter.rect_filled(rect, RADIUS, color32(color));
}
