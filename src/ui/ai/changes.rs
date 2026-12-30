//! A bar on the canvas after a connected program changed the project.

use eframe::egui::{Align2, Area, Context, Frame, Id, Label, Order, Rect, vec2};

use crate::i18n::Strings;
use crate::ui::icons::Icon;
use crate::ui::theme::{Palette, RADIUS};
use crate::ui::widgets::icon_button;

/// Below the rulers.
const TOP: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChangesAction {
    Undo,
    Show,
    Keep,
}

/// Shows who made how many changes, at the top of the canvas in `area`.
pub fn changes_bar(
    ctx: &Context,
    strings: &Strings,
    client: &str,
    count: usize,
    area: Rect,
) -> Option<ChangesAction> {
    let (texts, palette) = (strings.ai(), Palette::of(ctx));
    let mut action = None;
    let bar = Area::new(Id::unique("ai changes"))
        .order(Order::Middle)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(area.center_top() + vec2(0.0, TOP));
    bar.show(ctx, |ui| {
        let frame = Frame::new()
            .fill(palette.raised)
            .shadow(ui.visuals().popup_shadow)
            .corner_radius(RADIUS + 4)
            .inner_margin(vec2(10.0, 6.0));
        frame.show(ui, |ui| {
            ui.set_max_width((area.width() - 40.0).max(120.0));
            ui.horizontal(|ui| {
                let name = super::status::display_name(strings, client);
                let text = texts.changes_by.replace("{name}", &name);
                let text = text.replace("{count}", &count.to_string());
                ui.add(Label::new(text).truncate());
                if ui.button(texts.show_changes).clicked() {
                    action = Some(ChangesAction::Show);
                }
                if ui.button(texts.undo_all).clicked() {
                    action = Some(ChangesAction::Undo);
                }
                if icon_button(ui, &palette, Icon::Check, texts.keep_changes, false, true).clicked()
                {
                    action = Some(ChangesAction::Keep);
                }
            });
        });
    });
    action
}
