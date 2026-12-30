//! Where the user writes to the AI.

use eframe::egui::{
    Align, Frame, Id, Key, Label, Layout, Modifiers, RichText, Role, ScrollArea, Spinner, Stroke,
    TextEdit, Ui, WidgetInfo, vec2,
};

use crate::ui::controls::primary_button;
use crate::ui::theme::PANEL_RADIUS;

use super::AiShared;

pub enum Wish {
    Send,
    Stop,
}

/// Shows the field for `input` and what the message will refer to.
pub fn show(
    ui: &mut Ui,
    shared: &AiShared<'_>,
    input: &mut String,
    selected: Option<&str>,
    is_busy: bool,
) -> Option<Wish> {
    let (texts, palette) = (shared.strings.ai(), shared.palette);
    let is_ready = !input.trim().is_empty();
    let mut wish = None;
    // Enter sends, Shift+Enter starts a new line.
    let id = Id::unique("chat input");
    let is_focused = ui.memory(|memory| memory.has_focus(id));
    if is_focused
        && !is_busy
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
        && is_ready
    {
        wish = Some(Wish::Send);
    }
    // Only shows where the keys go.
    let edge = if is_focused {
        Stroke::new(1.0, palette.accent.gamma_multiply(0.5))
    } else {
        Stroke::NONE
    };
    let frame = Frame::new()
        .fill(palette.field)
        .stroke(edge)
        .corner_radius(PANEL_RADIUS)
        .inner_margin(8);
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let area = ScrollArea::vertical()
            .id_salt("chat input area")
            .max_height(140.0);
        area.show(ui, |ui| {
            let field = TextEdit::multiline(input)
                .id(id)
                .hint_text(texts.hint)
                .frame(Frame::NONE)
                .desired_rows(2)
                .desired_width(f32::INFINITY);
            let response = ui.add(field);
            let enabled = ui.is_enabled();
            response
                .widget_info(|| WidgetInfo::labeled(Role::MultilineTextInput, enabled, texts.hint));
        });
        let size = vec2(ui.available_width(), 30.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            if is_busy {
                if ui.button(texts.stop).clicked() {
                    wish = Some(Wish::Stop);
                }
                ui.add(Spinner::new().size(16.0));
            } else if primary_button(ui, texts.send, is_ready).clicked() {
                wish = Some(Wish::Send);
            }
            if let Some(selected) = selected {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = texts.selected.replace("{name}", selected);
                    ui.add(Label::new(RichText::new(text).small().weak()).truncate());
                });
            }
        });
    });
    wish
}
