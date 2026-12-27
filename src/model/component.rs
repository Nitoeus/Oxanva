use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Artboard, Id, Paint};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Default,
    Hover,
    Pressed,
    Disabled,
    /// A variant that people name themselves.
    Custom(Id),
}

impl State {
    /// The states every component can have.
    pub const ALL: [Self; 4] = [Self::Default, Self::Hover, Self::Pressed, Self::Disabled];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentState {
    pub state: State,
    /// Only variants have a name of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Edited on the canvas like any other artboard.
    pub board: Arc<Artboard>,
}

/// A master component. The first state is always `State::Default`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: Id,
    pub name: String,
    pub states: Vec<ComponentState>,
}

impl Component {
    /// The artboard for `state`, or the default one if the state is not set up.
    pub fn board(&self, state: State) -> Option<&Arc<Artboard>> {
        self.states
            .iter()
            .find(|s| s.state == state)
            .or_else(|| self.states.first())
            .map(|s| &s.board)
    }

    pub fn has_state(&self, state: State) -> bool {
        self.states.iter().any(|s| s.state == state)
    }
}

/// What one instance changes compared to its master.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Override {
    /// Name of the node inside the master. States share names, so an override
    /// keeps working when the state changes.
    pub node: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub fill: Option<Paint>,
}
