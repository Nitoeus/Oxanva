//! Where text sits in its box.

use eframe::egui::Ui;

use crate::model::{TextAlign, TextContent, VerticalAlign};
use crate::ui::Shared;
use crate::ui::icons::Icon;
use crate::ui::widgets::{ICON_BUTTON, icon_button};

use super::super::set;
use super::content_of;

pub fn show(ui: &mut Ui, shared: &mut Shared<'_>, content: &TextContent) {
    let strings = shared.strings;
    // A box that follows its text leaves no room to spread or move it.
    let has_room = !content.auto_size;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let palette = shared.palette;
        for (icon, name, align) in [
            (Icon::TextLeft, strings.align_left, TextAlign::Left),
            (Icon::TextCenter, strings.align_middle, TextAlign::Center),
            (Icon::TextRight, strings.align_right, TextAlign::Right),
            (Icon::TextJustify, strings.justify, TextAlign::Justify),
        ] {
            let is_on = content.align == align;
            let enabled = has_room || align != TextAlign::Justify;
            if icon_button(ui, &palette, icon, name, is_on, enabled).clicked() {
                set(shared, |node| {
                    if let Some(content) = content_of(node) {
                        content.align = align;
                    }
                });
            }
        }
        let rest = 3.0 * ICON_BUTTON + 2.0 * 2.0;
        ui.add_space((ui.available_width() - rest).max(0.0));
        for (icon, name, vertical) in [
            (Icon::AlignTop, strings.top, VerticalAlign::Top),
            (
                Icon::AlignMiddle,
                strings.align_middle,
                VerticalAlign::Middle,
            ),
            (Icon::AlignBottom, strings.bottom, VerticalAlign::Bottom),
        ] {
            let is_on = has_room && content.vertical == vertical;
            if icon_button(ui, &palette, icon, name, is_on, has_room).clicked() {
                set(shared, |node| {
                    if let Some(content) = content_of(node) {
                        content.vertical = vertical;
                    }
                });
            }
        }
    });
}
