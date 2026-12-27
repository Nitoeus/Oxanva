//! The outlines of an item.

use eframe::egui::Ui;

use crate::model::{Color, LineEnd, Node, PaintSlot, Stroke, StrokeAlign, StrokeCap, StrokeJoin};
use crate::render::shapes;
use crate::ui::Shared;
use crate::ui::controls::{choice, switch_row};
use crate::ui::inspector::layer_row::layer_row;
use crate::ui::inspector::{number, set};
use crate::ui::motion::unfold;
use crate::ui::widgets::{Number, section, share};

const NEW_STROKE: Color = Color::rgb(0x2A2025);

pub fn strokes(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    if !node.has_strokes() {
        return;
    }
    let strings = shared.strings;
    section(ui, "stroke", strings.stroke, |ui| {
        let count = node.strokes.len();
        for (index, stroke) in node.strokes.iter().enumerate().rev() {
            ui.push_id(("stroke", index), |ui| {
                let slot = PaintSlot::Stroke(index);
                let fill = &stroke.fill;
                let can_raise = index + 1 < count;
                let action = layer_row(ui, shared, fill.visible, can_raise, |ui, shared, width| {
                    super::kind(ui, shared, slot, fill, width);
                });
                if let Some(action) = action {
                    set(shared, |node| {
                        action.apply(&mut node.strokes, index, |stroke| &mut stroke.fill.visible);
                    });
                }
                super::details(ui, shared, slot, fill, true);
                line(ui, shared, index, stroke);
                if !shapes::is_closed(node) {
                    ends(ui, shared, index, stroke);
                }
            });
        }
        if ui.button(strings.add_stroke).clicked() {
            set(shared, |node| {
                if node.has_strokes() {
                    node.strokes.push(Stroke::new(NEW_STROKE, 2.0));
                }
            });
        }
    });
}

fn set_stroke(shared: &mut Shared<'_>, index: usize, change: impl Fn(&mut Stroke)) {
    set(shared, |node| {
        if let Some(stroke) = node.strokes.get_mut(index) {
            change(stroke);
        }
    });
}

/// Arrows and the like at both ends of an open line.
fn ends(ui: &mut Ui, shared: &mut Shared<'_>, index: usize, stroke: &Stroke) {
    let strings = shared.strings;
    let half = share(ui, 2);
    ui.horizontal(|ui| {
        type End = fn(&mut Stroke) -> &mut LineEnd;
        let sides: [(&str, &str, LineEnd, End); 2] = [
            ("line-start", strings.line_start, stroke.start, |s| {
                &mut s.start
            }),
            ("line-end", strings.line_end, stroke.end, |s| &mut s.end),
        ];
        for (id, label, mut end, part) in sides {
            let name = |end| match end {
                LineEnd::None => label,
                end => strings.line_end_name(end),
            };
            if choice(ui, id, half, &mut end, &LineEnd::ALL, name) {
                set_stroke(shared, index, |stroke| *part(stroke) = end);
            }
        }
    });
}

/// Width, place and shape of the line.
fn line(ui: &mut Ui, shared: &mut Shared<'_>, index: usize, stroke: &Stroke) {
    let strings = shared.strings;
    let half = share(ui, 2);
    ui.horizontal(|ui| {
        let field = Number::new(strings.width).range(0.0..=1000.0).speed(0.1);
        number(ui, shared, field, half, stroke.width, |node, value| {
            if let Some(stroke) = node.strokes.get_mut(index) {
                stroke.width = value;
            }
        });
        let mut align = stroke.align;
        let name = |align| strings.stroke_align(align);
        if choice(ui, "align", half, &mut align, &StrokeAlign::ALL, name) {
            set_stroke(shared, index, |stroke| stroke.align = align);
        }
    });
    ui.horizontal(|ui| {
        let mut cap = stroke.cap;
        let name = |cap| strings.stroke_cap(cap);
        if choice(ui, "cap", half, &mut cap, &StrokeCap::ALL, name) {
            set_stroke(shared, index, |stroke| stroke.cap = cap);
        }
        let mut join = stroke.join;
        let name = |join| strings.stroke_join(join);
        if choice(ui, "join", half, &mut join, &StrokeJoin::ALL, name) {
            set_stroke(shared, index, |stroke| stroke.join = join);
        }
    });
    let mut is_dashed = stroke.dash.is_some();
    if switch_row(ui, &mut is_dashed, strings.dashed).changed() {
        set_stroke(shared, index, |stroke| {
            let length = (stroke.width * 3.0).max(4.0);
            stroke.dash = is_dashed.then_some([length, length]);
        });
    }
    unfold(ui, "dash", is_dashed, |ui| {
        let Some(dash) = stroke.dash else {
            return;
        };
        ui.horizontal(|ui| {
            for (part, label) in [strings.dash, strings.gap].into_iter().enumerate() {
                let field = Number::new(label).range(0.1..=1000.0);
                number(ui, shared, field, half, dash[part], move |node, value| {
                    let stroke = node.strokes.get_mut(index);
                    if let Some(dash) = stroke.and_then(|stroke| stroke.dash.as_mut()) {
                        dash[part] = value;
                    }
                });
            }
        });
    });
}
