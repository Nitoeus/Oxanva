//! Fills and strokes.

mod gradient;
mod stroke;

pub use stroke::strokes;

use eframe::egui::{Align2, Label, Sense, TextStyle, Ui, pos2, vec2};

use crate::editor::Command;
use crate::model::{BlendMode, Color, Fill, Gradient, Id, ImageFit, Node, Paint, PaintSlot};
use crate::ui::Shared;
use crate::ui::color_button::color_button;
use crate::ui::controls::{choice, drop_down};
use crate::ui::menu;
use crate::ui::widgets::{FIELD, Number, section, share};

use super::layer_row::layer_row;
use super::{apply, number, set};

#[derive(Clone, Copy, PartialEq)]
enum PaintKind {
    Solid,
    Linear,
    Radial,
    Angular,
    Diamond,
    Image,
}

impl PaintKind {
    const ALL: [Self; 6] = [
        Self::Solid,
        Self::Linear,
        Self::Radial,
        Self::Angular,
        Self::Diamond,
        Self::Image,
    ];

    fn of(paint: &Paint) -> Self {
        match paint {
            Paint::Solid(_) => Self::Solid,
            Paint::Linear(_) => Self::Linear,
            Paint::Radial(_) => Self::Radial,
            Paint::Angular(_) => Self::Angular,
            Paint::Diamond(_) => Self::Diamond,
            Paint::Image { .. } => Self::Image,
        }
    }
}

const NEW_FILL: Color = Color::rgb(0xD8D2D5);
/// Width of the field for the opacity.
const OPACITY: f32 = 60.0;

pub fn fills(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    if !node.has_fills() {
        return;
    }
    let strings = shared.strings;
    section(ui, "fill", strings.fill, |ui| {
        let count = node.fills.len();
        // The top layer comes first, as in the list of layers.
        for (index, fill) in node.fills.iter().enumerate().rev() {
            ui.push_id(("fill", index), |ui| {
                let slot = PaintSlot::Fill(index);
                let can_raise = index + 1 < count;
                let action = layer_row(ui, shared, fill.visible, can_raise, |ui, shared, width| {
                    kind(ui, shared, slot, fill, width);
                });
                if let Some(action) = action {
                    set(shared, |node| {
                        action.apply(&mut node.fills, index, |fill| &mut fill.visible);
                    });
                }
                details(ui, shared, slot, fill, index > 0);
            });
        }
        if ui.button(strings.add_fill).clicked() {
            set(shared, |node| {
                if node.has_fills() {
                    node.fills.push(Fill::solid(NEW_FILL));
                }
            });
        }
    });
}

fn set_fill(shared: &mut Shared<'_>, slot: PaintSlot, change: impl Fn(&mut Fill)) {
    set(shared, |node| {
        if let Some(fill) = slot.of(node) {
            change(fill);
        }
    });
}

fn kind(ui: &mut Ui, shared: &mut Shared<'_>, slot: PaintSlot, fill: &Fill, width: f32) {
    let strings = shared.strings;
    let mut kind = PaintKind::of(&fill.paint);
    let name = |kind| match kind {
        PaintKind::Solid => strings.solid,
        PaintKind::Linear => strings.linear,
        PaintKind::Radial => strings.radial,
        PaintKind::Angular => strings.angular,
        PaintKind::Diamond => strings.diamond,
        PaintKind::Image => strings.image,
    };
    if !choice(ui, "kind", width, &mut kind, &PaintKind::ALL, name) {
        return;
    }
    let images = &shared.editor.document().images;
    let image = images.last().map(|image| image.id);
    if kind == PaintKind::Image && image.is_none() {
        // The kind changes once a picture is chosen.
        shared.commands.push(Command::FillImage(slot));
        return;
    }
    set_fill(shared, slot, |fill| {
        fill.paint = converted(&fill.paint, kind, image);
        fill.style = None;
    });
}

/// Keeps as much of the old paint as the new kind can show.
fn converted(paint: &Paint, kind: PaintKind, image: Option<Id>) -> Paint {
    let gradient = || {
        let color = paint.main_color();
        let new = || Gradient::between(color, color.lerp(Color::BLACK, 0.4));
        paint.gradient().cloned().unwrap_or_else(new)
    };
    match kind {
        PaintKind::Solid => Paint::Solid(paint.main_color()),
        PaintKind::Linear => Paint::Linear(gradient()),
        PaintKind::Radial => Paint::Radial(gradient()),
        PaintKind::Angular => Paint::Angular(gradient()),
        PaintKind::Diamond => Paint::Diamond(gradient()),
        PaintKind::Image => image.map_or(paint.clone(), |image| Paint::Image {
            image,
            fit: ImageFit::Cover,
        }),
    }
}

fn details(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    slot: PaintSlot,
    fill: &Fill,
    has_paint_below: bool,
) {
    let strings = shared.strings;
    let half = share(ui, 2);
    match &fill.paint {
        Paint::Solid(color) => solid(ui, shared, slot, fill, *color),
        Paint::Linear(gradient) | Paint::Angular(gradient) => {
            ui.horizontal(|ui| {
                let field = Number::new(strings.angle).suffix("°");
                number(ui, shared, field, half, gradient.angle, |node, value| {
                    if let Some(gradient) = gradient::of(node, slot) {
                        gradient.angle = value.rem_euclid(360.0);
                    }
                });
                opacity(ui, shared, slot, fill, strings.opacity_short, half);
            });
            gradient::stops(ui, shared, slot, gradient);
        }
        Paint::Radial(gradient) | Paint::Diamond(gradient) => {
            let width = ui.available_width();
            opacity(ui, shared, slot, fill, strings.opacity_short, width);
            gradient::stops(ui, shared, slot, gradient);
        }
        Paint::Image { image, fit } => {
            picture(ui, shared, slot, *image);
            ui.horizontal(|ui| {
                let mut fit = *fit;
                let name = |fit| strings.image_fit(fit);
                if choice(ui, "fit", half, &mut fit, &ImageFit::ALL, name) {
                    set_fill(shared, slot, |fill| {
                        if let Paint::Image { fit: old, .. } = &mut fill.paint {
                            *old = fit;
                        }
                    });
                }
                opacity(ui, shared, slot, fill, strings.opacity_short, half);
            });
        }
    }
    if has_paint_below || fill.blend != BlendMode::Normal {
        blend(ui, shared, fill.blend, move |node, blend| {
            if let Some(fill) = slot.of(node) {
                fill.blend = blend;
            }
        });
    }
}

/// A row to choose how something mixes with what is below it.
pub fn blend(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    mut mode: BlendMode,
    change: impl Fn(&mut Node, BlendMode),
) {
    let strings = shared.strings;
    ui.horizontal(|ui| {
        let width = share(ui, 2);
        let (rect, _) = ui.allocate_exact_size(vec2(width, FIELD), Sense::hover());
        let place = pos2(rect.left() + 10.0, rect.center().y);
        let font = TextStyle::Body.resolve(ui.style());
        let color = shared.palette.muted;
        ui.painter()
            .text(place, Align2::LEFT_CENTER, strings.blend, font, color);
        let name = |mode| strings.blend_mode(mode);
        if choice(ui, "blend", width, &mut mode, &BlendMode::ALL, name) {
            set(shared, |node| change(node, mode));
        }
    });
}

fn opacity(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    slot: PaintSlot,
    fill: &Fill,
    label: &str,
    width: f32,
) {
    let field = Number::new(label).suffix("%").range(0.0..=100.0);
    number(ui, shared, field, width, fill.opacity * 100.0, |node, v| {
        if let Some(fill) = slot.of(node) {
            fill.opacity = v / 100.0;
        }
    });
}

fn solid(ui: &mut Ui, shared: &mut Shared<'_>, slot: PaintSlot, fill: &Fill, mut color: Color) {
    let strings = shared.strings;
    ui.horizontal(|ui| {
        let response = color_button(ui, strings, &mut color);
        apply(shared, &response, &format!("{slot:?}"), |node| {
            if let Some(fill) = slot.of(node) {
                fill.paint = Paint::Solid(color);
                fill.style = None;
            }
        });
        let width = ui.available_width() - OPACITY - ui.spacing().item_spacing.x;
        let document = shared.editor.document().clone();
        if document.colors.is_empty() {
            ui.add_sized(vec2(width, FIELD), Label::new(color.hex()));
        } else {
            let linked = document.colors.iter().find(|c| Some(c.id) == fill.style);
            let label = linked.map_or(color.hex(), |named| named.name.clone());
            drop_down("palette", width, &label).show_ui(ui, |ui| {
                if menu::option(ui, linked.is_none(), strings.no_style).clicked() {
                    set_fill(shared, slot, |fill| fill.style = None);
                }
                for named in &document.colors {
                    let is_current = Some(named.id) == fill.style;
                    if menu::option(ui, is_current, &named.name).clicked() {
                        set_fill(shared, slot, |fill| fill.style = Some(named.id));
                    }
                }
            });
        }
        opacity(ui, shared, slot, fill, "", OPACITY);
    });
}

fn picture(ui: &mut Ui, shared: &mut Shared<'_>, slot: PaintSlot, current: Id) {
    let strings = shared.strings;
    let document = shared.editor.document().clone();
    let name = document.image(current).map_or("", |image| &image.name);
    let width = ui.available_width();
    drop_down("picture", width, name).show_ui(ui, |ui| {
        for asset in &document.images {
            if menu::option(ui, asset.id == current, &asset.name).clicked() {
                set_fill(shared, slot, |fill| {
                    if let Paint::Image { image, .. } = &mut fill.paint {
                        *image = asset.id;
                    }
                });
            }
        }
        if menu::option(ui, false, strings.choose_picture).clicked() {
            shared.commands.push(Command::FillImage(slot));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_kind_keeps_the_color() {
        let red = Paint::Solid(Color::rgb(0xFF0000));
        let linear = converted(&red, PaintKind::Linear, None);
        assert_eq!(linear.main_color(), Color::rgb(0xFF0000));
        let diamond = converted(&linear, PaintKind::Diamond, None);
        assert_eq!(diamond.gradient(), linear.gradient());
        assert_eq!(converted(&diamond, PaintKind::Solid, None), red);
        assert_eq!(converted(&red, PaintKind::Image, None), red);
    }
}
