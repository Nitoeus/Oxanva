//! Panels, menus and dialogs around the canvas.

pub mod ai;
pub mod assets;
pub mod color_button;
pub mod controls;
pub mod export_dialog;
pub mod eyedropper;
pub mod find_panel;
pub mod fonts;
pub mod help_dialog;
pub mod icons;
pub mod inspector;
pub mod layers;
pub mod menu;
pub mod motion;
pub mod notice;
pub mod quick_bar;
pub mod recent;
pub mod recovery_dialog;
pub mod shortcuts;
pub mod start_dialog;
pub mod theme;
pub mod toolbar;
pub mod top_bar;
pub mod update_card;
pub mod widgets;

use std::path::PathBuf;

use crate::canvas::ViewOptions;
use crate::editor::{Command, Editor};
use crate::i18n::Strings;

use theme::Palette;

/// What every panel needs.
pub struct Shared<'a> {
    pub editor: &'a mut Editor,
    pub strings: &'static Strings,
    pub palette: Palette,
    pub view: ViewOptions,
    pub reduce_motion: bool,
    /// Whether the properties are shown.
    pub inspector: bool,
    /// Projects that were used last.
    pub recent: &'a [PathBuf],
    /// Commands to run once the panels are done.
    pub commands: &'a mut Vec<Command>,
}

impl Shared<'_> {
    /// Whether the setting that a command switches is on.
    pub fn is_on(&self, command: Command) -> bool {
        match command {
            Command::ToggleGrid => self.view.grid,
            Command::ToggleRulers => self.view.rulers,
            Command::ToggleSnapping => self.view.snapping,
            Command::ToggleMotion => self.reduce_motion,
            Command::ToggleInspector => self.inspector,
            _ => false,
        }
    }
}
