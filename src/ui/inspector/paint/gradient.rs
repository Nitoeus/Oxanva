//! The colors of a gradient.

use eframe::egui::Ui;

use crate::model::{Gradient, GradientStop, Node, PaintSlot};
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::slider;
use crate::ui::icons::Icon;
use crate::ui::inspector::{apply, set};
use crate::ui::widgets::{Number, icon_button_sized};

pub fn of(node: &mut Node, slot: PaintSlot) -> Option<&mut Gradient> {
    slot.of(node).and_then(|fill| fill.paint.gradient_mut())
}

/// Size of the button that removes a stop.
const REMOVE: f32 = 22.0;

pub fn stops(ui: &mut Ui, shared: &mut Shared<'_>, slot: PaintSlot, gradient: &Gradient) {
    let strings = shared.strings;
    for (index, stop) in gradient.stops.iter().enumerate() {
        ui.horizontal(|ui| {
            let mut color = stop.color;
            let response = color_button(ui, strings, &mut color);
            apply(
                shared,
                &response,
                &format!("color-{slot:?}-{index}"),
                |node| {
                    if let Some(stop) = of(node, slot).and_then(|g| g.stops.get_mut(index)) {
                        stop.color = color;
                    }
                },
            );
            const VALUE: f32 = 54.0;
            let gaps = 2.0 * ui.spacing().item_spacing.x;
            let length = (ui.available_width() - VALUE - REMOVE - gaps).max(20.0);
            let mut position = stop.position;
            let response = slider(ui, length, &mut position);
            let mut percent = (position * 100.0).round();
            let field = Number::new("").suffix("%").range(0.0..=100.0).whole();
            let typed = field.show(ui, VALUE, &mut percent);
            if typed.changed() {
                position = percent / 100.0;
            }
            let response = response | typed;
            apply(
                shared,
                &response,
                &format!("stop-{slot:?}-{index}"),
                |node| {
                    if let Some(gradient) = of(node, slot) {
                        move_stop(gradient, index, position);
                    }
                },
            );
            let can_remove = gradient.stops.len() > 2;
            let icon = Icon::Trash;
            let palette = &shared.palette;
            if icon_button_sized(ui, palette, icon, strings.remove, false, can_remove, REMOVE)
                .clicked()
            {
                set(shared, |node| {
                    if let Some(gradient) = of(node, slot)
                        && index < gradient.stops.len()
                    {
                        gradient.stops.remove(index);
                    }
                });
            }
        });
    }
    if ui.button(strings.add_color).clicked() {
        set(shared, |node| {
            if let Some(gradient) = of(node, slot) {
                add_stop(gradient);
            }
        });
    }
}

/// Moves a stop, but not past its neighbors.
fn move_stop(gradient: &mut Gradient, index: usize, position: f32) {
    let lowest = index
        .checked_sub(1)
        .map_or(0.0, |previous| gradient.stops[previous].position);
    let highest = gradient.stops.get(index + 1).map_or(1.0, |s| s.position);
    if let Some(stop) = gradient.stops.get_mut(index) {
        stop.position = position.clamp(lowest, highest.max(lowest));
    }
}

/// Adds a stop in the middle of the widest gap.
fn add_stop(gradient: &mut Gradient) {
    let gaps = gradient.stops.windows(2).enumerate();
    let widest = gaps.max_by(|(_, a), (_, b)| {
        let gap = |pair: &[GradientStop]| pair[1].position - pair[0].position;
        gap(a).total_cmp(&gap(b))
    });
    let Some((index, pair)) = widest else {
        return;
    };
    let stop = GradientStop {
        position: (pair[0].position + pair[1].position) / 2.0,
        color: pair[0].color.lerp(pair[1].color, 0.5),
    };
    gradient.stops.insert(index + 1, stop);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Color;

    #[test]
    fn stops_stay_in_order() {
        let mut gradient = Gradient::between(Color::BLACK, Color::WHITE);
        add_stop(&mut gradient);
        assert_eq!(gradient.stops[1].position, 0.5);
        move_stop(&mut gradient, 1, 2.0);
        assert_eq!(gradient.stops[1].position, 1.0);
        move_stop(&mut gradient, 2, 0.1);
        assert_eq!(gradient.stops[2].position, 1.0);
        move_stop(&mut gradient, 0, -1.0);
        assert_eq!(gradient.stops[0].position, 0.0);
    }
}
