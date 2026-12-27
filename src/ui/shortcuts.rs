//! Keyboard shortcuts for commands and tools.

use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};

use crate::canvas::Tool;
use crate::editor::Command;
use crate::i18n::Strings;
use crate::model::Axis;
use crate::ops::arrange::{Order, Side};

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);

/// Combinations with more modifiers come first, because egui ignores extra
/// ones when it compares.
const COMMANDS: [(Command, Modifiers, Key); 48] = [
    (Command::PasteStyle, CTRL_ALT, Key::V),
    (Command::SaveAs, CTRL_SHIFT, Key::S),
    (Command::NewArtboard, CTRL_SHIFT, Key::N),
    (Command::PlaceImage, CTRL_SHIFT, Key::K),
    (Command::Redo, CTRL_SHIFT, Key::Z),
    (Command::Ungroup, CTRL_SHIFT, Key::G),
    (Command::Mask, CTRL_SHIFT, Key::M),
    (Command::ToggleVisible, CTRL_SHIFT, Key::H),
    (Command::ToggleLocked, CTRL_SHIFT, Key::L),
    (Command::Order(Order::ToFront), CTRL_SHIFT, Key::ArrowUp),
    (Command::Order(Order::ToBack), CTRL_SHIFT, Key::ArrowDown),
    (Command::New, CTRL, Key::N),
    (Command::Open, CTRL, Key::O),
    (Command::Save, CTRL, Key::S),
    (Command::Export, CTRL, Key::E),
    (Command::Undo, CTRL, Key::Z),
    (Command::Redo, CTRL, Key::Y),
    (Command::Duplicate, CTRL, Key::D),
    (Command::SelectAll, CTRL, Key::A),
    (Command::Find, CTRL, Key::F),
    (Command::Group, CTRL, Key::G),
    (Command::RepeatGrid, CTRL, Key::R),
    (Command::CreateComponent, CTRL, Key::K),
    (Command::Order(Order::Forward), CTRL, Key::ArrowUp),
    (Command::Order(Order::Backward), CTRL, Key::ArrowDown),
    (Command::ZoomIn, CTRL, Key::Plus),
    (Command::ZoomOut, CTRL, Key::Minus),
    (Command::ZoomFit, CTRL, Key::Num0),
    (Command::ZoomActual, CTRL, Key::Num1),
    (Command::ZoomSelection, CTRL, Key::Num2),
    (Command::Stack, SHIFT, Key::A),
    (Command::ToggleGrid, SHIFT, Key::G),
    (Command::ToggleRulers, SHIFT, Key::R),
    (Command::ToggleSnapping, SHIFT, Key::S),
    (Command::Nudge([-10.0, 0.0]), SHIFT, Key::ArrowLeft),
    (Command::Nudge([10.0, 0.0]), SHIFT, Key::ArrowRight),
    (Command::Nudge([0.0, -10.0]), SHIFT, Key::ArrowUp),
    (Command::Nudge([0.0, 10.0]), SHIFT, Key::ArrowDown),
    (Command::Align(Axis::Horizontal, Side::Start), ALT, Key::A),
    (Command::Align(Axis::Horizontal, Side::End), ALT, Key::D),
    (Command::Align(Axis::Horizontal, Side::Center), ALT, Key::H),
    (Command::Align(Axis::Vertical, Side::Start), ALT, Key::W),
    (Command::Align(Axis::Vertical, Side::End), ALT, Key::S),
    (Command::Align(Axis::Vertical, Side::Center), ALT, Key::V),
    (Command::Preview, NONE, Key::F5),
    (Command::Shortcuts, NONE, Key::F1),
    (Command::Delete, NONE, Key::Delete),
    (Command::Delete, NONE, Key::Backspace),
];

const ARROWS: [(Key, [f32; 2]); 4] = [
    (Key::ArrowLeft, [-1.0, 0.0]),
    (Key::ArrowRight, [1.0, 0.0]),
    (Key::ArrowUp, [0.0, -1.0]),
    (Key::ArrowDown, [0.0, 1.0]),
];

pub const TOOLS: [(Tool, Key); 11] = [
    (Tool::Select, Key::V),
    (Tool::Rectangle, Key::R),
    (Tool::Ellipse, Key::E),
    (Tool::Polygon, Key::Y),
    (Tool::Star, Key::S),
    (Tool::Line, Key::L),
    (Tool::Pen, Key::P),
    (Tool::Text, Key::T),
    (Tool::Eyedropper, Key::I),
    (Tool::Artboard, Key::A),
    (Tool::Hand, Key::H),
];

/// The shortcut to show next to a command.
pub fn label(ctx: &Context, command: Command) -> String {
    let fixed = match command {
        Command::Cut => Some(Key::X),
        Command::Copy => Some(Key::C),
        Command::Paste => Some(Key::V),
        _ => None,
    };
    let listed = COMMANDS
        .iter()
        .find(|(listed, ..)| *listed == command)
        .map(|(_, modifiers, key)| KeyboardShortcut::new(*modifiers, *key));
    let shortcut = fixed.map(|key| KeyboardShortcut::new(CTRL, key));
    shortcut
        .or(listed)
        .map_or(String::new(), |shortcut| ctx.format_shortcut(&shortcut))
}

/// Names and keys of all tools and commands.
pub fn list(ctx: &Context, strings: &Strings) -> Vec<(&'static str, String)> {
    let tools = TOOLS.iter().map(|(tool, key)| {
        let shortcut = KeyboardShortcut::new(NONE, *key);
        (strings.tool(*tool), ctx.format_shortcut(&shortcut))
    });
    let mut rows: Vec<_> = tools.collect();
    let fixed = [Command::Cut, Command::Copy, Command::Paste];
    let listed = COMMANDS.iter().map(|(command, ..)| *command);
    for command in fixed.into_iter().chain(listed) {
        let row = (strings.command(command), label(ctx, command));
        // Some commands have two keys, and moving has one per direction.
        if !rows.contains(&row) && !matches!(command, Command::Nudge(_)) {
            rows.push(row);
        }
    }
    rows
}

/// Shortcuts that also work while a text field has the keyboard.
pub fn global(ctx: &Context) -> Option<Command> {
    const GLOBAL: [Command; 8] = [
        Command::SaveAs,
        Command::New,
        Command::Open,
        Command::Save,
        Command::Export,
        Command::Find,
        Command::Preview,
        Command::Shortcuts,
    ];
    pressed(ctx, |command| GLOBAL.contains(&command))
}

pub fn command(ctx: &Context) -> Option<Command> {
    pressed(ctx, |_| true).or_else(|| {
        let arrow = |key: Key| ctx.input_mut(|i| i.consume_key(NONE, key));
        let (_, distance) = ARROWS.into_iter().find(|(key, _)| arrow(*key))?;
        Some(Command::Nudge(distance))
    })
}

fn pressed(ctx: &Context, allowed: impl Fn(Command) -> bool) -> Option<Command> {
    ctx.input_mut(|input| {
        COMMANDS
            .iter()
            .filter(|(command, ..)| allowed(*command))
            .find(|(_, modifiers, key)| {
                input.consume_shortcut(&KeyboardShortcut::new(*modifiers, *key))
            })
            .map(|(command, ..)| *command)
    })
}

pub fn tool(ctx: &Context) -> Option<Tool> {
    ctx.input(|input| {
        let is_plain = input.modifiers.is_none();
        let tool = TOOLS.iter().find(|(_, key)| input.key_pressed(*key));
        tool.filter(|_| is_plain).map(|(tool, _)| *tool)
    })
}

/// What the system clipboard shortcuts ask for.
pub enum ClipboardRequest {
    Cut,
    Copy,
    /// The text on the system clipboard.
    Paste(String),
    PasteImage(std::sync::Arc<eframe::egui::ColorImage>),
}

pub fn clipboard(ctx: &Context) -> Option<ClipboardRequest> {
    ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::Cut => Some(ClipboardRequest::Cut),
            Event::Copy => Some(ClipboardRequest::Copy),
            Event::Paste(text) => Some(ClipboardRequest::Paste(text.clone())),
            Event::PasteImage(image) => Some(ClipboardRequest::PasteImage(image.clone())),
            _ => None,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(modifiers: Modifiers) -> u32 {
        u32::from(modifiers.command) + u32::from(modifiers.shift) + u32::from(modifiers.alt)
    }

    #[test]
    fn combinations_are_unique_and_the_longest_come_first() {
        for (index, (_, modifiers, key)) in COMMANDS.iter().enumerate() {
            for (_, earlier, earlier_key) in &COMMANDS[..index] {
                if key == earlier_key {
                    assert_ne!(modifiers, earlier, "{key:?} is used twice");
                    assert!(count(*earlier) >= count(*modifiers), "{key:?}");
                }
            }
        }
    }
}
