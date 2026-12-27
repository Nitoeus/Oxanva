//! Choosing the AI of the assistant and connecting other AI programs.

use eframe::egui::{Context, Id, Modal, ScrollArea};

use crate::ai::connect::{self, Program};
use crate::ui::controls::segments_sized;
use crate::ui::widgets::{dialog_frame, dialog_title};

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

    /// Returns `false` once the dialog was closed.
    pub fn show(&mut self, ctx: &Context, shared: &mut AiShared<'_>) -> bool {
        let mut is_closed = false;
        let modal = Modal::new(Id::unique("ai")).frame(dialog_frame(ctx));
        let modal = modal.show(ctx, |ui| {
            let window = ui.ctx().content_rect();
            ui.set_width((window.width() - 90.0).clamp(280.0, 440.0));
            let texts = shared.strings.ai();
            is_closed = dialog_title(ui, texts.title, shared.strings.close);
            let tabs = [
                (AiTab::Assistant, texts.tab),
                (AiTab::Programs, texts.programs),
            ];
            let width = ui.available_width();
            segments_sized(ui, &mut self.tab, &tabs, width);
            let height = (window.height() - 220.0).clamp(120.0, 460.0);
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
