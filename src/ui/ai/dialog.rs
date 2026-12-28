//! Choosing the AI of the assistant and connecting other AI programs.

use eframe::egui::{
    Align2, Context, FontId, Id, Modal, Rect, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};

use crate::ai::connect::{self, Program};
use crate::ui::icons::Icon;
use crate::ui::theme::{Palette, RADIUS};
use crate::ui::widgets::{dialog_frame, dialog_title, share};
use crate::ui::{fonts, motion};

use super::AiShared;
use super::assistant::Assistant;
use super::programs::Programs;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AiTab {
    Assistant,
    Programs,
}

pub struct AiDialog {
    tab: AiTab,
    assistant: Assistant,
    programs: Programs,
}

impl AiDialog {
    pub fn new(tab: AiTab) -> Self {
        Self::with_programs(tab, connect::find())
    }

    pub fn with_programs(tab: AiTab, programs: Vec<Program>) -> Self {
        Self {
            tab,
            assistant: Assistant::default(),
            programs: Programs::new(programs),
        }
    }

    /// Names of the programs that can use Oxanva.
    pub fn connected(&self) -> Vec<&'static str> {
        self.programs.connected()
    }

    /// Returns `false` once the dialog was closed.
    pub fn show(&mut self, ctx: &Context, shared: &mut AiShared<'_>) -> bool {
        let mut is_closed = false;
        let modal = Modal::new(Id::unique("ai")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| {
            let window = ui.ctx().content_rect();
            ui.set_width((window.width() - 90.0).clamp(280.0, 480.0));
            let texts = shared.strings.ai();
            is_closed = dialog_title(ui, texts.title, shared.strings.close);
            ui.weak(texts.question);
            ui.horizontal(|ui| {
                let width = share(ui, 2);
                let program = [texts.own_program, texts.own_program_hint];
                let chat = [texts.in_app, texts.in_app_hint];
                for (tab, icon, names) in [
                    (AiTab::Programs, Icon::Plug, program),
                    (AiTab::Assistant, Icon::Chat, chat),
                ] {
                    if way(ui, width, icon, names, self.tab == tab) {
                        self.tab = tab;
                    }
                }
            });
            let height = (window.height() - 260.0).clamp(120.0, 440.0);
            let area = ScrollArea::vertical()
                .id_salt(self.tab as u8)
                .max_height(height)
                .min_scrolled_height(height);
            area.show(ui, |ui| match self.tab {
                AiTab::Assistant => self.assistant.show(ui, shared),
                AiTab::Programs => self.programs.show(ui, shared),
            });
        });
        !is_closed && !modal.should_close()
    }
}

/// One of the ways to use an AI. Returns whether it was clicked.
fn way(ui: &mut Ui, width: f32, icon: Icon, names: [&str; 2], is_selected: bool) -> bool {
    const PADDING: f32 = 11.0;
    let [title, detail] = names;
    let palette = Palette::of(ui.ctx());
    let painter = ui.painter();
    let room = width - 2.0 * PADDING;
    let font = FontId::new(13.0, fonts::strong());
    let name = painter.layout(title.to_owned(), font, palette.text, room - 22.0);
    let small = FontId::proportional(11.5);
    let detail = painter.layout(detail.to_owned(), small, palette.muted, room);
    // Two lines each, so that both cards have the same height.
    let below = name.size().y.max(18.0) + 4.0;
    let height = 2.0 * PADDING + below + detail.size().y.max(32.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    let id = response.id.with("on");
    let t = motion::toggle(ui.ctx(), id, is_selected, motion::NORMAL);
    let hover = 0.4 * motion::hover(&response);
    let fill = palette.card.lerp_to_gamma(palette.hover, hover);
    let fill = fill.lerp_to_gamma(palette.select, t);
    let edge = palette.select_edge.lerp_to_gamma(palette.accent, 0.35);
    let edge = Stroke::new(1.0, palette.card_edge.lerp_to_gamma(edge, t));
    let painter = ui.painter();
    painter.rect(rect, RADIUS + 1, fill, edge, StrokeKind::Inside);
    let color = palette.text.lerp_to_gamma(palette.on_select, t);
    let weak = palette.muted.lerp_to_gamma(palette.on_select, t);
    let at = rect.min + Vec2::splat(PADDING);
    let place = Rect::from_center_size(at + vec2(8.0, 9.0), Vec2::splat(16.0));
    icon.paint(painter, place, color);
    painter.galley_with_override_text_color(at + vec2(24.0, 0.0), name, color);
    painter.galley_with_override_text_color(pos2(at.x, at.y + below), detail, weak);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, is_selected, title));
    response.clicked()
}

/// A line between two rows of a card.
pub fn divider(ui: &mut Ui) {
    let color = Palette::of(ui.ctx()).border.gamma_multiply(0.6);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

/// The title of a part that opens and closes. Returns whether it was clicked.
pub fn fold(ui: &mut Ui, is_open: bool, label: &str) -> bool {
    let palette = Palette::of(ui.ctx());
    let size = vec2(ui.available_width(), 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let id = response.id.with("open");
    let turn = motion::toggle(ui.ctx(), id, is_open, motion::NORMAL);
    let hover = motion::hover(&response);
    let color = palette.muted.lerp_to_gamma(palette.text, hover);
    let place = rect.left_center() + vec2(10.0, 0.0);
    let place = Rect::from_center_size(place, Vec2::splat(14.0));
    let painter = ui.painter();
    let angle = turn * std::f32::consts::FRAC_PI_2;
    Icon::ChevronRight.paint_turned(painter, place, color, angle);
    let at = rect.left_center() + vec2(28.0, 0.0);
    let font = FontId::proportional(12.0);
    painter.text(at, Align2::LEFT_CENTER, label, font, color);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, is_open, label));
    response.clicked()
}
