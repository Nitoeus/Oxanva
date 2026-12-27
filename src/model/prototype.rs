use serde::{Deserialize, Serialize};

use super::{Id, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamepadButton {
    A,
    B,
    X,
    Y,
    Up,
    Down,
    Left,
    Right,
    Start,
    Back,
}

impl GamepadButton {
    pub const ALL: [Self; 10] = [
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Start,
        Self::Back,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Click,
    Hover,
    /// Key name as shown in the interface, such as `Enter` or `A`.
    Key(String),
    Gamepad(GamepadButton),
    /// Milliseconds after the screen has appeared.
    After(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Shows another artboard.
    Navigate(Id),
    /// Shows another artboard on top of the current one.
    Overlay(Id),
    /// Closes the topmost overlay or returns to the previous artboard.
    Back,
    /// Switches the source, which must be a component instance.
    SetState(State),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    None,
    #[default]
    Fade,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    /// Moves items that have the same name on both artboards.
    AutoAnimate,
}

impl Transition {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Fade,
        Self::SlideLeft,
        Self::SlideRight,
        Self::SlideUp,
        Self::SlideDown,
        Self::AutoAnimate,
    ];
}

/// Something that happens in the prototype when a node is used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: Id,
    pub source: Id,
    pub trigger: Trigger,
    pub action: Action,
    pub transition: Transition,
    pub duration_ms: u32,
}
