//! Named looks. Items that use one follow it when it changes.

use serde::{Deserialize, Serialize};

use super::{Color, Effect, Id, TextContent};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedColor {
    /// 0 in old files, until the document is checked.
    #[serde(default)]
    pub id: Id,
    pub name: String,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedTextStyle {
    #[serde(default)]
    pub id: Id,
    pub name: String,
    /// `text`, `auto_size` and the alignment are not part of the style.
    pub style: TextContent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedEffects {
    pub id: Id,
    pub name: String,
    pub effects: Vec<Effect>,
}
