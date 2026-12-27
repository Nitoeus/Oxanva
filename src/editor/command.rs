//! What the app can be told to do, and when it makes sense.

use crate::model::{Axis, NodeKind, PaintSlot};
use crate::ops::arrange::{Order, Side};
use crate::ops::polygon::BooleanOp;

use super::Editor;

/// Everything that menus, buttons and shortcuts can trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    New,
    NewArtboard,
    Open,
    /// Opens a project by its place in the list of recent ones.
    OpenRecent(usize),
    ClearRecent,
    Save,
    SaveAs,
    Export,
    PlaceImage,
    /// Chooses a picture file to paint with.
    FillImage(PaintSlot),
    Preview,
    About,
    Shortcuts,
    /// Opens the settings of the assistant and connected programs.
    AiSettings,

    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteStyle,
    Duplicate,
    Delete,
    SelectAll,
    Deselect,
    Find,

    Group,
    Ungroup,
    Mask,
    Stack,
    RepeatGrid,
    ScrollArea,
    CreateComponent,
    Detach,
    Boolean(BooleanOp),
    Order(Order),
    Align(Axis, Side),
    Distribute(Axis),
    Nudge([f32; 2]),
    ToggleVisible,
    ToggleLocked,

    ZoomIn,
    ZoomOut,
    ZoomActual,
    ZoomFit,
    ZoomSelection,
    ToggleGrid,
    ToggleRulers,
    ToggleSnapping,
    ToggleMotion,
    ToggleInspector,
}

impl Editor {
    /// Whether the command would do anything right now.
    pub fn is_available(&self, command: Command) -> bool {
        let count = self.selection.len();
        match command {
            Command::Undo => self.can_undo(),
            Command::Redo => self.can_redo(),
            Command::Paste => !self.clipboard.is_empty(),
            Command::PasteStyle => self.copied_style.is_some() && count > 0,
            Command::Delete => count > 0 || self.can_delete_board(),
            Command::Cut
            | Command::Copy
            | Command::Duplicate
            | Command::Group
            | Command::Stack
            | Command::RepeatGrid
            | Command::ScrollArea
            | Command::FillImage(_)
            | Command::CreateComponent
            | Command::Order(_)
            | Command::Align(..)
            | Command::Nudge(_)
            | Command::ToggleVisible
            | Command::ToggleLocked
            | Command::ZoomSelection => count > 0,
            Command::Ungroup => self.selected_kinds(|k| matches!(k, NodeKind::Group { .. })),
            Command::Detach => self.selected_kinds(|k| matches!(k, NodeKind::Instance { .. })),
            Command::Mask | Command::Boolean(_) => count > 1,
            Command::Distribute(_) => count > 2,
            Command::Find => !self.document().artboards.is_empty(),
            _ => true,
        }
    }

    fn selected_kinds(&self, test: impl Fn(&NodeKind) -> bool) -> bool {
        self.selection
            .iter()
            .filter_map(|id| self.document().node(*id))
            .any(|node| test(&node.kind))
    }

    pub(super) fn can_delete_board(&self) -> bool {
        self.component.is_none() && self.board.is_some()
    }
}
