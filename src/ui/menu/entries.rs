//! The commands in every menu and their icons.

use crate::editor::Command;
use crate::model::Axis;
use crate::ops::arrange::{Order, Side};
use crate::ops::polygon::BooleanOp;
use crate::ui::icons::Icon;

/// `None` separates groups.
pub type Entry = Option<Command>;

pub const FILE: [Entry; 9] = [
    Some(Command::New),
    Some(Command::NewArtboard),
    Some(Command::Open),
    None,
    Some(Command::Save),
    Some(Command::SaveAs),
    None,
    Some(Command::PlaceImage),
    Some(Command::Export),
];

pub const EDIT: [Entry; 14] = [
    Some(Command::Undo),
    Some(Command::Redo),
    None,
    Some(Command::Cut),
    Some(Command::Copy),
    Some(Command::Paste),
    Some(Command::PasteStyle),
    Some(Command::Duplicate),
    Some(Command::Delete),
    None,
    Some(Command::SelectAll),
    Some(Command::Deselect),
    None,
    Some(Command::Find),
];

pub const ARRANGE: [Entry; 25] = [
    Some(Command::Group),
    Some(Command::Ungroup),
    Some(Command::Mask),
    Some(Command::Stack),
    Some(Command::RepeatGrid),
    Some(Command::ScrollArea),
    None,
    Some(Command::CreateComponent),
    Some(Command::Detach),
    None,
    Some(Command::Order(Order::ToFront)),
    Some(Command::Order(Order::Forward)),
    Some(Command::Order(Order::Backward)),
    Some(Command::Order(Order::ToBack)),
    None,
    Some(Command::Boolean(BooleanOp::Union)),
    Some(Command::Boolean(BooleanOp::Subtract)),
    Some(Command::Boolean(BooleanOp::Intersect)),
    Some(Command::Boolean(BooleanOp::Exclude)),
    None,
    Some(Command::Align(Axis::Horizontal, Side::Center)),
    Some(Command::Align(Axis::Vertical, Side::Center)),
    None,
    Some(Command::ToggleVisible),
    Some(Command::ToggleLocked),
];

/// Shown when an item is clicked with the right button.
pub const ITEM: [Entry; 22] = [
    Some(Command::Cut),
    Some(Command::Copy),
    Some(Command::Paste),
    Some(Command::PasteStyle),
    Some(Command::Duplicate),
    Some(Command::Delete),
    None,
    Some(Command::Group),
    Some(Command::Ungroup),
    Some(Command::Mask),
    Some(Command::Stack),
    Some(Command::RepeatGrid),
    Some(Command::ScrollArea),
    None,
    Some(Command::CreateComponent),
    Some(Command::Detach),
    None,
    Some(Command::Order(Order::ToFront)),
    Some(Command::Order(Order::ToBack)),
    None,
    Some(Command::ToggleVisible),
    Some(Command::ToggleLocked),
];

pub const VIEW: [Entry; 12] = [
    Some(Command::ZoomIn),
    Some(Command::ZoomOut),
    Some(Command::ZoomActual),
    Some(Command::ZoomFit),
    Some(Command::ZoomSelection),
    None,
    Some(Command::ToggleGrid),
    Some(Command::ToggleRulers),
    Some(Command::ToggleSnapping),
    Some(Command::ToggleInspector),
    None,
    Some(Command::ToggleMotion),
];

pub const HELP: [Entry; 3] = [
    Some(Command::AiSettings),
    Some(Command::Shortcuts),
    Some(Command::About),
];

/// Behind the zoom level.
pub const ZOOM: [Entry; 5] = [
    Some(Command::ZoomIn),
    Some(Command::ZoomOut),
    Some(Command::ZoomActual),
    Some(Command::ZoomFit),
    Some(Command::ZoomSelection),
];

pub fn icon(command: Command) -> Option<Icon> {
    Some(match command {
        Command::New => Icon::File,
        Command::NewArtboard => Icon::Artboard,
        Command::Open => Icon::Folder,
        Command::OpenRecent(_) => Icon::File,
        Command::ClearRecent => Icon::Close,
        Command::Save | Command::SaveAs => Icon::Save,
        Command::Export => Icon::Export,
        Command::PlaceImage | Command::FillImage(_) => Icon::Image,
        Command::Preview => Icon::Play,
        Command::About => Icon::Info,
        Command::Shortcuts => Icon::Keyboard,
        Command::Undo => Icon::Undo,
        Command::Redo => Icon::Redo,
        Command::Cut => Icon::Cut,
        Command::Copy => Icon::Copy,
        Command::Paste => Icon::Paste,
        Command::PasteStyle => Icon::Brush,
        Command::Duplicate => Icon::Duplicate,
        Command::Delete => Icon::Trash,
        Command::SelectAll => Icon::SelectAll,
        Command::Deselect => Icon::Close,
        Command::Find => Icon::Search,
        Command::Group => Icon::Group,
        Command::Ungroup => Icon::Ungroup,
        Command::Mask => Icon::Mask,
        Command::Stack => Icon::Stack,
        Command::RepeatGrid => Icon::Repeat,
        Command::ScrollArea => Icon::ScrollArea,
        Command::CreateComponent => Icon::Component,
        Command::Detach => Icon::Detach,
        Command::Boolean(BooleanOp::Union) => Icon::Union,
        Command::Boolean(BooleanOp::Subtract) => Icon::Subtract,
        Command::Boolean(BooleanOp::Intersect) => Icon::Intersect,
        Command::Boolean(BooleanOp::Exclude) => Icon::Exclude,
        Command::Order(Order::ToFront) => Icon::ToFront,
        Command::Order(Order::Forward) => Icon::Forward,
        Command::Order(Order::Backward) => Icon::Backward,
        Command::Order(Order::ToBack) => Icon::ToBack,
        Command::Align(Axis::Horizontal, Side::Start) => Icon::AlignLeft,
        Command::Align(Axis::Horizontal, Side::Center) => Icon::AlignCenter,
        Command::Align(Axis::Horizontal, Side::End) => Icon::AlignRight,
        Command::Align(Axis::Vertical, Side::Start) => Icon::AlignTop,
        Command::Align(Axis::Vertical, Side::Center) => Icon::AlignMiddle,
        Command::Align(Axis::Vertical, Side::End) => Icon::AlignBottom,
        Command::Distribute(Axis::Horizontal) => Icon::DistributeHorizontal,
        Command::Distribute(Axis::Vertical) => Icon::DistributeVertical,
        Command::ToggleVisible => Icon::Eye,
        Command::ToggleLocked => Icon::Lock,
        Command::ZoomIn => Icon::ZoomIn,
        Command::ZoomOut => Icon::ZoomOut,
        Command::ZoomActual => Icon::Actual,
        Command::ZoomFit => Icon::Fit,
        Command::ZoomSelection => Icon::FitSelection,
        Command::ToggleGrid => Icon::Grid,
        Command::ToggleRulers => Icon::Ruler,
        Command::ToggleSnapping => Icon::Magnet,
        Command::ToggleMotion => Icon::Motion,
        Command::ToggleInspector => Icon::Sidebar,
        Command::AiSettings => Icon::Sparkle,
        Command::Nudge(_) => return None,
    })
}
