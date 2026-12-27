//! Position, size and constraints.

use eframe::egui::Ui;

use crate::canvas::normalized_angle;
use crate::model::{Anchor, Bounds, Node, NodeKind};
use crate::ops::resize;
use crate::ui::Shared;
use crate::ui::controls::{choice, switch_row};
use crate::ui::widgets::{Number, section, share};

use super::{number, paint, set, shape};

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    let strings = shared.strings;
    section(ui, "transform", strings.transform, |ui| {
        let width = share(ui, 2);
        let bounds = node.bounds;
        ui.horizontal(|ui| {
            number(ui, shared, Number::new("X"), width, bounds.x, |n, v| {
                n.bounds.x = v;
            });
            number(ui, shared, Number::new("Y"), width, bounds.y, |n, v| {
                n.bounds.y = v;
            });
        });
        let size = |label| Number::new(label).range(0.0..=100_000.0);
        ui.horizontal(|ui| {
            number(ui, shared, size("W"), width, bounds.width, |n, v| {
                stop_auto_size(n);
                resize::set_bounds(
                    n,
                    Bounds {
                        width: v,
                        ..n.bounds
                    },
                );
            });
            number(ui, shared, size("H"), width, bounds.height, |n, v| {
                stop_auto_size(n);
                resize::set_bounds(
                    n,
                    Bounds {
                        height: v,
                        ..n.bounds
                    },
                );
            });
        });
        ui.horizontal(|ui| {
            let field = Number::new(strings.rotation_short).suffix("°");
            number(ui, shared, field, width, node.rotation, |n, v| {
                n.rotation = normalized_angle(v);
            });
            let field = Number::new(strings.opacity_short)
                .suffix("%")
                .range(0.0..=100.0);
            number(ui, shared, field, width, node.opacity * 100.0, |n, v| {
                n.opacity = v / 100.0;
            });
        });
        paint::blend(ui, shared, node.blend, |node, blend| node.blend = blend);
        shape::show(ui, shared, node);
    });

    section(ui, "constraints", strings.constraints, |ui| {
        let width = share(ui, 2);
        ui.horizontal(|ui| {
            let mut constraints = node.constraints;
            let name = |anchor| strings.horizontal_anchor(anchor);
            let value = &mut constraints.horizontal;
            if choice(ui, "anchor-x", width, value, &Anchor::ALL, name) {
                set(shared, |n| {
                    n.constraints.horizontal = constraints.horizontal
                });
            }
            let name = |anchor| strings.vertical_anchor(anchor);
            let value = &mut constraints.vertical;
            if choice(ui, "anchor-y", width, value, &Anchor::ALL, name) {
                set(shared, |n| n.constraints.vertical = constraints.vertical);
            }
        });
        // Only whole artboards scroll, so nodes inside groups follow those.
        let document = shared.editor.document();
        let board = document.container_of(node.id);
        let scrolls = board
            .and_then(|id| document.board(id))
            .is_some_and(|board| board.viewport.is_some());
        let mut is_fixed = node.fixed;
        if scrolls && switch_row(ui, &mut is_fixed, strings.fixed_on_scroll).changed() {
            set(shared, |n| n.fixed = is_fixed);
        }
    });
}

fn stop_auto_size(node: &mut Node) {
    if let NodeKind::Text(content) = &mut node.kind {
        content.auto_size = false;
    }
}
