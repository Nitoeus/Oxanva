//! Stacks, repeat grids and scroll areas.

use eframe::egui::Ui;

use crate::model::{Direction, GroupLayout, Node, NodeKind, Scroll, TextAlign};
use crate::ui::Shared;
use crate::ui::controls::choice;
use crate::ui::widgets::{Number, section, share};

use super::{number, set};

#[derive(Clone, Copy, PartialEq)]
enum LayoutKind {
    Free,
    Stack,
    Repeat,
}

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, node: &Node) {
    let NodeKind::Group { layout, mask, .. } = &node.kind else {
        return;
    };
    let strings = shared.strings;
    if *mask {
        section(ui, "scrolling", strings.scrolling, |ui| {
            let mut scroll = node.scroll;
            let width = ui.available_width();
            let name = |scroll| strings.scroll(scroll);
            if choice(ui, "scroll", width, &mut scroll, &Scroll::ALL, name) {
                set(shared, |node| {
                    if matches!(node.kind, NodeKind::Group { mask: true, .. }) {
                        node.scroll = scroll;
                    }
                });
            }
        });
        return;
    }
    section(ui, "layout", strings.layout, |ui| {
        let mut kind = match layout {
            GroupLayout::Free => LayoutKind::Free,
            GroupLayout::Stack { .. } => LayoutKind::Stack,
            GroupLayout::Repeat { .. } => LayoutKind::Repeat,
        };
        let options = [LayoutKind::Free, LayoutKind::Stack, LayoutKind::Repeat];
        let name = |kind| match kind {
            LayoutKind::Free => strings.layout_free,
            LayoutKind::Stack => strings.layout_stack,
            LayoutKind::Repeat => strings.layout_repeat,
        };
        let width = ui.available_width();
        if choice(ui, "layout-kind", width, &mut kind, &options, name) {
            let new = match kind {
                LayoutKind::Free => GroupLayout::Free,
                LayoutKind::Stack => GroupLayout::Stack {
                    direction: if node.bounds.width >= node.bounds.height {
                        Direction::Horizontal
                    } else {
                        Direction::Vertical
                    },
                    gap: 16.0,
                    padding: 0.0,
                    align: TextAlign::Left,
                },
                LayoutKind::Repeat => GroupLayout::Repeat {
                    columns: 3,
                    rows: 1,
                    gap: [16.0; 2],
                    cell: node.size(),
                },
            };
            set(shared, |node| {
                if let Some(layout) = layout_of(node) {
                    *layout = new;
                }
            });
        }
        match *layout {
            GroupLayout::Free => {}
            GroupLayout::Stack {
                direction,
                gap,
                padding,
                align,
            } => stack(ui, shared, direction, [gap, padding], align),
            GroupLayout::Repeat {
                columns, rows, gap, ..
            } => repeat(ui, shared, [columns, rows], gap),
        }
    });
}

fn layout_of(node: &mut Node) -> Option<&mut GroupLayout> {
    match &mut node.kind {
        NodeKind::Group { layout, .. } => Some(layout),
        _ => None,
    }
}

fn stack(
    ui: &mut Ui,
    shared: &mut Shared<'_>,
    mut new_direction: Direction,
    [gap, padding]: [f32; 2],
    mut new_align: TextAlign,
) {
    let strings = shared.strings;
    let width = share(ui, 2);
    ui.horizontal(|ui| {
        let options = [Direction::Horizontal, Direction::Vertical];
        let name = |direction| match direction {
            Direction::Horizontal => strings.horizontal,
            Direction::Vertical => strings.vertical,
        };
        let value = &mut new_direction;
        if choice(ui, "stack-direction", width, value, &options, name) {
            set(shared, |node| {
                if let Some(GroupLayout::Stack { direction, .. }) = layout_of(node) {
                    *direction = new_direction;
                }
            });
        }
        let name = |align| match align {
            TextAlign::Left | TextAlign::Justify => strings.align_start,
            TextAlign::Center => strings.align_middle,
            TextAlign::Right => strings.align_end,
        };
        let value = &mut new_align;
        if choice(ui, "stack-align", width, value, &TextAlign::ENDS, name) {
            set(shared, |node| {
                if let Some(GroupLayout::Stack { align, .. }) = layout_of(node) {
                    *align = new_align;
                }
            });
        }
    });
    ui.horizontal(|ui| {
        let field = Number::new(strings.gap).range(-1000.0..=10_000.0);
        number(ui, shared, field, width, gap, |node, value| {
            if let Some(GroupLayout::Stack { gap, .. }) = layout_of(node) {
                *gap = value;
            }
        });
        let field = Number::new(strings.padding).range(0.0..=10_000.0);
        number(ui, shared, field, width, padding, |node, value| {
            if let Some(GroupLayout::Stack { padding, .. }) = layout_of(node) {
                *padding = value;
            }
        });
    });
}

fn repeat(ui: &mut Ui, shared: &mut Shared<'_>, counts: [u32; 2], gaps: [f32; 2]) {
    let strings = shared.strings;
    let width = share(ui, 2);
    ui.horizontal(|ui| {
        for (index, label) in [strings.columns, strings.rows].into_iter().enumerate() {
            let field = Number::new(label).range(1.0..=100.0).whole();
            let value = counts[index] as f32;
            number(ui, shared, field, width, value, move |node, value| {
                if let Some(GroupLayout::Repeat { columns, rows, .. }) = layout_of(node) {
                    *[columns, rows][index] = value.round() as u32;
                }
            });
        }
    });
    ui.horizontal(|ui| {
        for (index, axis) in ["X", "Y"].into_iter().enumerate() {
            let label = format!("{} {axis}", strings.gap);
            let field = Number::new(&label).range(-1000.0..=10_000.0);
            number(ui, shared, field, width, gaps[index], move |node, value| {
                if let Some(GroupLayout::Repeat { gap, .. }) = layout_of(node) {
                    gap[index] = value;
                }
            });
        }
    });
}
