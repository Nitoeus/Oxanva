//! Switches, segments, drop-downs and buttons with text.

use std::sync::Arc;

use eframe::egui::{
    Color32, ComboBox, Galley, Rect, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};

use super::icons::Icon;
use super::menu;
use super::motion;
use super::theme::{Palette, RADIUS};
use super::widgets::{FIELD, named};

const TRACK: Vec2 = vec2(30.0, 18.0);
/// Between the edge of the segments and the highlighted one.
const INSET: f32 = 3.0;

fn layout(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = TextStyle::Button.resolve(ui.style());
    let painter = ui.painter();
    painter.layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER)
}

fn centered(ui: &Ui, rect: Rect, galley: Arc<Galley>, color: Color32) {
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, color);
}

/// The button for the main thing to do.
pub fn primary_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = layout(ui, label);
    let size = vec2(galley.size().x + 28.0, 30.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let (fill, color) = if enabled {
        let hover = motion::hover(&response);
        let fill = palette.accent.lerp_to_gamma(palette.text, 0.18 * hover);
        (fill, palette.on_accent)
    } else {
        (palette.control, palette.muted.gamma_multiply(0.6))
    };
    ui.painter().rect_filled(rect, RADIUS, fill);
    centered(ui, rect, galley, color);
    named(&response, label, enabled);
    response
}

/// A switch with its name behind it.
pub fn switch(ui: &mut Ui, is_on: &mut bool, label: &str) -> Response {
    let galley = layout(ui, label);
    let size = vec2(TRACK.x + 8.0 + galley.size().x, FIELD);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let track = Rect::from_min_size(rect.left_center() - vec2(0.0, TRACK.y / 2.0), TRACK);
    let name_at = pos2(track.right() + 8.0, rect.center().y - galley.size().y / 2.0);
    ui.painter()
        .galley(name_at, galley, Palette::of(ui.ctx()).text);
    flip(ui, response, track, is_on, label)
}

/// A row with a name and a switch at its right end.
pub fn switch_row(ui: &mut Ui, is_on: &mut bool, label: &str) -> Response {
    let size = vec2(ui.available_width(), FIELD);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let corner = pos2(rect.right() - TRACK.x, rect.center().y - TRACK.y / 2.0);
    let track = Rect::from_min_size(corner, TRACK);
    let galley = layout(ui, label);
    let name_at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let palette = Palette::of(ui.ctx());
    ui.painter().galley(name_at, galley, palette.text);
    flip(ui, response, track, is_on, label)
}

fn flip(ui: &Ui, mut response: Response, track: Rect, is_on: &mut bool, label: &str) -> Response {
    if response.clicked() {
        *is_on = !*is_on;
        response.mark_changed();
    }
    let palette = Palette::of(ui.ctx());
    let t = motion::toggle(ui.ctx(), response.id.with("on"), *is_on, motion::NORMAL);
    let hover = motion::hover(&response);
    let off = palette
        .hover
        .lerp_to_gamma(palette.muted, 0.25 + 0.2 * hover);
    let painter = ui.painter();
    let round = track.height() / 2.0;
    painter.rect_filled(track, round, off.lerp_to_gamma(palette.accent, t));
    let travel = track.width() - track.height();
    let knob = pos2(track.left() + round + travel * t, track.center().y);
    let color = palette.panel.lerp_to_gamma(palette.on_accent, t);
    painter.circle_filled(knob, round - 3.0, color);
    let (enabled, is_on) = (ui.is_enabled(), *is_on);
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, is_on, label));
    response
}

/// A value between 0 and 1 on a line.
pub fn slider(ui: &mut Ui, width: f32, value: &mut f32) -> Response {
    const KNOB: f32 = 6.0;
    let size = vec2(width, FIELD);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let line = rect.shrink2(vec2(KNOB, rect.height() / 2.0 - 2.0));
    if let Some(pointer) = response.interact_pointer_pos() {
        let new = ((pointer.x - line.left()) / line.width()).clamp(0.0, 1.0);
        if new != *value {
            *value = new;
            response.mark_changed();
        }
    }
    let palette = Palette::of(ui.ctx());
    let knob = pos2(line.left() + line.width() * *value, line.center().y);
    let painter = ui.painter();
    painter.rect_filled(line, 2.0, palette.hover);
    let grown = KNOB + motion::hover(&response);
    painter.circle_filled(knob, grown, palette.accent);
    let (enabled, value) = (ui.is_enabled(), f64::from(*value));
    response.widget_info(|| WidgetInfo::slider(enabled, value, ""));
    response
}

/// A small button that stays on or off.
pub fn chip(ui: &mut Ui, is_on: bool, label: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = layout(ui, label);
    let size = vec2(galley.size().x + 24.0, FIELD);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let t = motion::toggle(ui.ctx(), response.id.with("on"), is_on, motion::NORMAL);
    let resting = palette
        .control
        .lerp_to_gamma(palette.hover, motion::hover(&response));
    let fill = resting.lerp_to_gamma(palette.select, t);
    let color = palette.text.lerp_to_gamma(palette.on_select, t);
    ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
    centered(ui, rect, galley, color);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, is_on, label));
    response
}

/// A button with an icon in a color of its own.
pub fn icon_chip(ui: &mut Ui, icon: Icon, color: Color32, label: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = layout(ui, label);
    let size = vec2(galley.size().x + 38.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = palette
        .card
        .lerp_to_gamma(palette.hover, motion::hover(&response));
    let edge = Stroke::new(1.0, palette.card_edge);
    let painter = ui.painter();
    painter.rect(rect, RADIUS, fill, edge, StrokeKind::Inside);
    let place = rect.left_center() + vec2(16.0, 0.0);
    icon.paint(
        painter,
        Rect::from_center_size(place, Vec2::splat(15.0)),
        color,
    );
    let at = pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, palette.text);
    named(&response, label, ui.is_enabled());
    response
}

/// A drop-down that is as wide as given and cuts off longer names.
pub fn drop_down<'a>(id: &str, width: f32, selected: &str) -> ComboBox<'a> {
    ComboBox::from_id_salt(id)
        .width(width)
        .height(340.0)
        .truncate()
        .selected_text(selected.to_owned())
        .icon(|ui, rect, _, is_open| {
            let id = ui.next_auto_id().with("chevron");
            let t = motion::toggle(ui.ctx(), id, is_open, motion::NORMAL);
            let color = Palette::of(ui.ctx()).muted;
            let angle = t * std::f32::consts::PI + std::f32::consts::FRAC_PI_2;
            Icon::ChevronRight.paint_turned(ui.painter(), rect, color, angle);
        })
}

/// A drop-down for a few fixed choices. Returns whether the choice changed.
pub fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    id: &str,
    width: f32,
    value: &mut T,
    options: &[T],
    name: impl Fn(T) -> &'static str,
) -> bool {
    let before = *value;
    drop_down(id, width, name(*value)).show_ui(ui, |ui| {
        for option in options {
            menu::option_value(ui, value, *option, name(*option));
        }
    });
    *value != before
}

/// Buttons joined into one control. Returns whether the choice changed.
pub fn segments<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    segments_sized(ui, value, options, 0.0)
}

/// Segments that are at least as wide as given.
pub fn segments_sized<T: Copy + PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str)],
    min_width: f32,
) -> bool {
    let palette = Palette::of(ui.ctx());
    let before = *value;
    let names: Vec<_> = options.iter().map(|(_, name)| layout(ui, name)).collect();
    // Less room around the names keeps them within a narrow panel.
    let text: f32 = names.iter().map(|name| name.size().x).sum();
    let room = (min_width - text - 2.0 * INSET) / options.len() as f32;
    let padding = if min_width > 0.0 {
        room.clamp(6.0, 22.0)
    } else {
        22.0
    };
    let natural = text + padding * options.len() as f32;
    let extra = (min_width - natural - 2.0 * INSET).max(0.0) / options.len() as f32;

    let id = ui.next_auto_id().with("segments");
    let size = vec2(
        natural + extra * options.len() as f32 + 2.0 * INSET,
        FIELD + 2.0,
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, RADIUS + 1, palette.control);

    let mut cells = Vec::new();
    let mut x = rect.left() + INSET;
    for (index, ((option, label), name)) in options.iter().zip(&names).enumerate() {
        let width = name.size().x + padding + extra;
        let cell = Rect::from_min_size(
            pos2(x, rect.top() + INSET),
            vec2(width, rect.height() - 2.0 * INSET),
        );
        x += width;
        let response = ui.interact(cell, id.with(index), Sense::click());
        if response.clicked() {
            *value = *option;
        }
        named(&response, label, ui.is_enabled());
        cells.push((cell, response));
    }
    let selected = options.iter().position(|(option, _)| option == value);
    if let Some(index) = selected {
        let target = cells[index].0.translate(-rect.min.to_vec2());
        let pill = motion::slide(ui.ctx(), id, index as u64, target);
        let pill = pill.translate(rect.min.to_vec2());
        ui.painter().rect_filled(pill, RADIUS - 1, palette.select);
    }
    for (index, ((cell, response), name)) in cells.into_iter().zip(names).enumerate() {
        let is_selected = selected == Some(index);
        let t = motion::toggle(
            ui.ctx(),
            id.with((index, "on")),
            is_selected,
            motion::NORMAL,
        );
        let resting = palette
            .muted
            .lerp_to_gamma(palette.text, motion::hover(&response));
        centered(ui, cell, name, resting.lerp_to_gamma(palette.on_select, t));
    }
    *value != before
}
