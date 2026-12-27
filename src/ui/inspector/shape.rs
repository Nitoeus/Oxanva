//! Settings that only some shapes have.

use eframe::egui::Ui;

use crate::model::{ArcShape, Node, NodeKind};
use crate::ui::Shared;
use crate::ui::icons::Icon;
use crate::ui::motion::unfold;
use crate::ui::widgets::{FIELD, Number, icon_button_sized, share};

use super::number;

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    let strings = shared.strings;
    match node.kind {
        NodeKind::Rectangle {
            corner_radii,
            smoothing,
        } => corners(ui, shared, corner_radii, smoothing),
        NodeKind::Ellipse { arc } => ellipse(ui, shared, arc),
        NodeKind::Polygon { sides } => {
            let width = ui.available_width();
            let field = Number::new(strings.sides).range(3.0..=100.0).whole();
            number(ui, shared, field, width, sides as f32, |n, v| {
                if let NodeKind::Polygon { sides } = &mut n.kind {
                    *sides = v.round() as u32;
                }
            });
        }
        NodeKind::Star { points, inner } => {
            let width = share(ui, 2);
            ui.horizontal(|ui| {
                let field = Number::new(strings.points).range(3.0..=100.0).whole();
                number(ui, shared, field, width, points as f32, |n, v| {
                    if let NodeKind::Star { points, .. } = &mut n.kind {
                        *points = v.round() as u32;
                    }
                });
                let field = Number::new(strings.inner_size)
                    .suffix("%")
                    .range(1.0..=100.0);
                number(ui, shared, field, width, inner * 100.0, |n, v| {
                    if let NodeKind::Star { inner, .. } = &mut n.kind {
                        *inner = v / 100.0;
                    }
                });
            });
        }
        _ => {}
    }
}

fn corners(ui: &mut Ui, shared: &mut Shared<'_>, corner_radii: [f32; 4], smoothing: f32) {
    let strings = shared.strings;
    let id = ui.scope_id().with("separate corners");
    let is_even = corner_radii.iter().all(|r| *r == corner_radii[0]);
    let is_open = ui.data(|d| d.get_temp(id)).unwrap_or(false) || !is_even;
    let button = FIELD;
    ui.horizontal(|ui| {
        let width = ui.available_width() - button - ui.spacing().item_spacing.x;
        let field = Number::new(strings.corner_radius).range(0.0..=10_000.0);
        number(ui, shared, field, width, corner_radii[0], |n, v| {
            if let NodeKind::Rectangle { corner_radii, .. } = &mut n.kind {
                *corner_radii = [v; 4];
            }
        });
        let icon = if is_open { Icon::Unlock } else { Icon::Lock };
        let tooltip = strings.separate_corners;
        let palette = &shared.palette;
        if icon_button_sized(ui, palette, icon, tooltip, false, is_even, button).clicked() {
            ui.data_mut(|d| d.insert_temp(id, !is_open));
        }
    });
    unfold(ui, "corners", is_open, |ui| {
        let width = share(ui, 4);
        ui.horizontal(|ui| {
            for (index, value) in corner_radii.into_iter().enumerate() {
                let field = Number::new("").range(0.0..=10_000.0);
                number(ui, shared, field, width, value, move |n, v| {
                    if let NodeKind::Rectangle { corner_radii, .. } = &mut n.kind {
                        corner_radii[index] = v;
                    }
                });
            }
        });
    });
    unfold(ui, "smoothing", corner_radii != [0.0; 4], |ui| {
        let width = ui.available_width();
        let field = Number::new(strings.smoothing)
            .suffix("%")
            .range(0.0..=100.0);
        number(ui, shared, field, width, smoothing * 100.0, |n, v| {
            if let NodeKind::Rectangle { smoothing, .. } = &mut n.kind {
                *smoothing = v / 100.0;
            }
        });
    });
}

fn ellipse(ui: &mut Ui, shared: &mut Shared<'_>, arc: ArcShape) {
    fn change(node: &mut Node, change: impl Fn(&mut ArcShape)) {
        if let NodeKind::Ellipse { arc } = &mut node.kind {
            change(arc);
        }
    }
    let strings = shared.strings;
    let width = share(ui, 2);
    ui.horizontal(|ui| {
        let field = Number::new(strings.arc_start).suffix("°");
        number(ui, shared, field, width, arc.start, |node, v| {
            change(node, |arc| arc.start = v.rem_euclid(360.0));
        });
        let field = Number::new(strings.arc_sweep)
            .suffix("°")
            .range(1.0..=360.0);
        number(ui, shared, field, width, arc.sweep, |node, v| {
            change(node, |arc| arc.sweep = v);
        });
    });
    let field = Number::new(strings.arc_hole).suffix("%").range(0.0..=99.0);
    let width = ui.available_width();
    number(ui, shared, field, width, arc.hole * 100.0, |node, v| {
        change(node, |arc| arc.hole = v / 100.0);
    });
}
