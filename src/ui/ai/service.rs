//! The card that shows which AI answers and whether it can.

use eframe::egui::{
    Align2, FontId, Popup, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::ui::icons::Icon;
use crate::ui::theme::RADIUS;
use crate::ui::widgets::clipped_text;
use crate::ui::{fonts, menu, motion};

use super::AiShared;

const HEIGHT: f32 = 46.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Ready,
    Working,
    NeedsKey,
    NeedsModel,
}

/// Shows the card, which opens the list of all services.
pub fn card(ui: &mut Ui, shared: &mut AiShared<'_>, status: Status, width: f32) {
    let (texts, palette) = (shared.strings.ai(), shared.palette);
    let current = shared.settings.current();
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::click());
    let hover = motion::hover(&response);
    let fill = palette.card.lerp_to_gamma(palette.hover, 0.5 * hover);
    let edge = Stroke::new(1.0, palette.card_edge);
    let painter = ui.painter();
    painter.rect(rect, RADIUS + 1, fill, edge, StrokeKind::Inside);
    let middle = rect.center().y;
    let square = |x: f32, size: f32| Rect::from_center_size(pos2(x, middle), Vec2::splat(size));
    Icon::Sparkle.paint(painter, square(rect.left() + 20.0, 18.0), palette.accent);
    let chevron = square(rect.right() - 16.0, 14.0);
    let angle = std::f32::consts::FRAC_PI_2;
    Icon::ChevronRight.paint_turned(painter, chevron, palette.muted, angle);

    let left = rect.left() + 38.0;
    let line = |y: f32| Rect::from_min_max(pos2(left, y - 9.0), pos2(rect.right() - 28.0, y + 9.0));
    let font = FontId::new(13.0, fonts::strong());
    clipped_text(
        ui,
        line(middle - 8.0),
        current.name.clone(),
        font,
        palette.text,
    );
    let (color, text) = match status {
        Status::Ready => (palette.guide, texts.ready),
        Status::Working => (palette.accent, texts.working),
        Status::NeedsKey => (palette.muted, texts.needs_key),
        Status::NeedsModel => (palette.muted, texts.needs_model),
    };
    let painter = ui.painter();
    painter.circle_filled(pos2(left + 3.0, middle + 9.0), 3.0, color);
    let at = pos2(left + 11.0, middle + 9.0);
    painter.text(
        at,
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        color,
    );

    let enabled = ui.is_enabled();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, texts.provider);
        info.current_text_value = Some(current.name.clone());
        info
    });
    Popup::menu(&response).width(width).show(|ui| {
        for provider in shared.settings.all() {
            if menu::option(ui, provider.id == current.id, &provider.name).clicked() {
                shared.settings.provider = provider.id;
                ui.close();
            }
        }
    });
}
