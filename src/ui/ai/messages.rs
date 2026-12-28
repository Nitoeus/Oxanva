//! What was said and done in a conversation, and how it looks.

use std::sync::Arc;

use eframe::egui::{Color32, CornerRadius, Frame, Label, Margin, RichText, Spinner, Stroke, Ui};

use crate::model::Document;
use crate::ui::fonts;
use crate::ui::icons::Icon;
use crate::ui::theme::RADIUS;
use crate::ui::widgets::card_frame;

use super::{AiShared, icon_row};

/// How many steps are listed. Long answers can have dozens.
const SHOWN_STEPS: usize = 6;

/// What an answer did to the project.
pub struct Steps {
    /// Names of the tools, without direct repetitions.
    pub tools: Vec<String>,
    pub before: Arc<Document>,
    /// The project after the answer. Missing while it is running.
    pub after: Option<Arc<Document>>,
}

pub enum Message {
    User(String),
    Assistant(String),
    Note(String),
    Problem(String),
    Steps(Steps),
}

/// What the user wants to do with the changes of an answer.
#[derive(Clone)]
pub enum StepsAction {
    /// Go back to this state.
    Undo(Arc<Document>),
    /// Look at what changed since this state.
    Show(Arc<Document>),
}

impl Message {
    pub fn show(
        &self,
        ui: &mut Ui,
        shared: &AiShared<'_>,
        document: &Arc<Document>,
    ) -> Option<StepsAction> {
        let palette = shared.palette;
        match self {
            Self::User(text) => {
                let corner = RADIUS + 3;
                let frame = Frame::new()
                    .fill(palette.select)
                    .stroke(Stroke::new(1.0, palette.select_edge))
                    .corner_radius(CornerRadius {
                        se: 3,
                        ..CornerRadius::same(corner)
                    })
                    .outer_margin(Margin {
                        left: 28,
                        ..Margin::ZERO
                    })
                    .inner_margin(Margin::symmetric(10, 8));
                let text = RichText::new(text).family(fonts::strong());
                bubble(ui, frame, text, palette.on_select);
            }
            Self::Assistant(text) => {
                let frame = Frame::new().inner_margin(Margin::symmetric(2, 4));
                bubble(ui, frame, RichText::new(text), palette.text);
            }
            Self::Note(text) => {
                let frame = Frame::new().inner_margin(Margin::symmetric(2, 2));
                bubble(ui, frame, RichText::new(text).small(), palette.muted);
            }
            Self::Problem(text) => {
                let frame = card_frame(&palette).inner_margin(10);
                bubble(ui, frame, RichText::new(text), palette.error);
            }
            Self::Steps(steps) => return steps.show(ui, shared, document),
        }
        None
    }
}

fn bubble(ui: &mut Ui, frame: Frame, text: RichText, color: Color32) {
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(Label::new(text.color(color)).wrap().selectable(true));
    });
}

impl Steps {
    fn show(
        &self,
        ui: &mut Ui,
        shared: &AiShared<'_>,
        document: &Arc<Document>,
    ) -> Option<StepsAction> {
        let (strings, texts, palette) = (shared.strings, shared.strings.ai(), shared.palette);
        let mut action = None;
        card_frame(&palette).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new(texts.steps).family(fonts::strong()));
            let hidden = self.tools.len().saturating_sub(SHOWN_STEPS);
            if hidden > 0 {
                ui.label(RichText::new(format!("+{hidden}")).small().weak());
            }
            for (index, tool) in self.tools.iter().enumerate().skip(hidden) {
                let is_running = self.after.is_none() && index + 1 == self.tools.len();
                if is_running {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        ui.add(Spinner::new().size(13.0));
                        ui.weak(strings.ai_tool(tool, false));
                    });
                } else {
                    let text = strings.ai_tool(tool, true);
                    icon_row(ui, Icon::Check, palette.guide, text, palette.text);
                }
            }
            // Later changes of the user must not be lost.
            let is_latest = self
                .after
                .as_ref()
                .is_some_and(|after| Arc::ptr_eq(after, document));
            if is_latest && !Arc::ptr_eq(&self.before, document) {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    if ui.button(texts.undo_answer).clicked() {
                        action = Some(StepsAction::Undo(Arc::clone(&self.before)));
                    }
                    if ui.button(texts.show_changes).clicked() {
                        action = Some(StepsAction::Show(Arc::clone(&self.before)));
                    }
                });
            }
        });
        action
    }
}
